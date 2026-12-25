//! Morse from an HF receiver in CW (a carrier beaten to about 700 Hz): weak, faded and hand-sent signals, where
//! [`crate::cw`], made for a repeater's strong ID, hears nothing.
//!
//! - **Front:** 24 kHz (or any multiple of 8) to 8 kHz, mixed down from 700 Hz and summed by 8: a 1 kHz complex
//!   signal, +-250 Hz round the pitch.
//! - **Tone:** a 64-point transform every 32 ms, its powers averaged about 1.5 s: the strongest bin, interpolated,
//!   is the carrier; the bins beside it give the noise, its recent peak the key-down level. The signal waits
//!   [`DELAY`] ms for this, so a call's first letters are read with the right tone and level.
//! - **Keying and timing together:** for each of [`SPEEDS`] speeds, the most likely string of dots, dashes and gaps
//!   is found by dynamic programming in fifths of a dot. An element's score is its log-likelihood against noise
//!   from the coherent sum over the whole element, so nothing is decided sample by sample; lengths have a spread,
//!   so a hand's timing is taken; a pattern that is no character costs. The speed whose string explains the
//!   signal best is the one read.
//! - **Out:** an element is given out once [`DEPTH`] more have come after it, or after a long gap.

use crate::cw::MORSE;

/// Ms (samples at 1 kHz) the signal waits for the tone and level.
pub const DELAY: usize = 800;
/// Speeds tried: 10 to 41 WPM, each 1.26 times the last (an element a quarter off still fits its neighbour).
pub const SPEEDS: usize = 7;
/// A dot, ms, for each speed.
static DOT_MS: [f32; SPEEDS] = [116.0, 92.0, 73.0, 58.0, 46.0, 36.5, 29.0];
/// Steps a dot, and steps kept (the longest element or gap looked back over, and a margin).
const PER_DOT: usize = 5;
const RING: usize = 32;
/// Elements held back before one is given out (of the 14 a history holds).
const DEPTH: u8 = 11;
/// Set in what is given out for the speed, not a character.
pub const WPM: u8 = 0x80;
const FFT: usize = 64;
const HOP: usize = 32;
/// Blocks' levels kept (1.9 s), and how fast one counts less, a block.
const LV: usize = 60;
const FALL: f32 = 0.96;
/// Bins either side of the pitch.
const SIDE: usize = 15;
const BINS: usize = 2 * SIDE + 1;
/// Elements: two bits each in a history.
const DOT: u32 = 0;
const DASH: u32 = 1;
const CHAR: u32 = 2;
const WORD: u32 = 3;

/// Lengths looked at (steps) and what each costs: a dot, a dash, the gap inside a character, between characters.
static L_DOT: [(u8, f32); 5] = [(3, 1.6), (4, 0.4), (5, 0.0), (6, 0.4), (7, 1.6)];
static L_DASH: [(u8, f32); 6] = [(11, 1.4), (13, 0.35), (15, 0.0), (17, 0.35), (19, 1.4), (22, 3.6)];
static L_GAP1: [(u8, f32); 6] = [(2, 3.0), (3, 1.4), (4, 0.35), (5, 0.0), (6, 0.35), (8, 2.6)];
static L_GAP3: [(u8, f32); 7] = [(10, 2.2), (12, 0.7), (14, 0.1), (16, 0.1), (18, 0.5), (21, 1.4), (24, 2.6)];
/// A word gap from this many steps on.
const L_WORD: u8 = 27;
const C_WORD: f32 = 1.2;
/// What every mark costs: a dash is not three short marks, nor noise a string of dots.
const C_MARK: f32 = 2.5;
const CAP: f32 = 20.0;
/// What a pattern that is no character costs.
const C_BAD: f32 = 5.0;
/// The evidence (log-likelihood a second, averaged) from which text is given out.
const OPEN: f32 = 22.0;

#[derive(Clone, Copy)]
struct C(f32, f32);

/// A string so far: its score and last 14 elements (the newest lowest), with their count modulo 16 on top.
#[derive(Clone, Copy)]
struct Path {
    s: f32,
    h: u32,
}

impl Path {
    const NONE: Path = Path { s: -1.0e9, h: 0 };
    fn add(self, e: u32, s: f32) -> Path {
        let n = (self.h >> 28).wrapping_add(1) << 28;
        Path { s, h: n | (self.h << 2 & 0x0FFF_FFFF) | e }
    }
}

struct Speed {
    /// The signal's running sum at each step.
    sum: [C; RING],
    mark: [Path; RING],
    gap: [Path; RING],
    word: Path,
    /// The step in progress: samples taken, and the fraction owed.
    left: f32,
    /// Evidence a second (averaged), and the best score at the last step.
    rate: f32,
    last: f32,
    t: u8,
    /// The count (modulo 16) of the elements given out.
    out: u8,
}

impl Speed {
    fn best(&self) -> Path {
        let t = self.t as usize;
        let (m, g) = (self.mark[t], self.gap[t]);
        if m.s > g.s { m } else { g }
    }
}

pub struct Decoder {
    step: u8,
    k: u8,
    n: u8,
    acc: i32,
    osc: C,
    box_: C,
    /// The 1 kHz signal, waiting ([`DELAY`]).
    line: [[i16; 2]; DELAY],
    at: u16,
    hop: u8,
    pw: [f32; BINS],
    /// The carrier: its bin (fraction), 0.0 centre; the key-down power; the noise power in a sample; none yet.
    bin: f32,
    peak: f32,
    lv: [f32; LV],
    noise: f32,
    drift: C,
    turn: C,
    rot: C,
    sum: C,
    sp: [Speed; SPEEDS],
    on: u8,
    pat: u16,
    spaced: bool,
    fill: u16,
    /// The speed last given out.
    told: u8,
    pitch: u8,
}

/// How far from 700 Hz the carrier is, Hz, from what [`Decoder::feed`] gives out under a space.
pub fn off_pitch(c: u8) -> i16 {
    (c as i16 - 16) * (1000 / FFT as i16)
}

fn sqrt(x: f32) -> f32 {
    if x <= 0.0 {
        return 0.0;
    }
    #[cfg(target_arch = "arm")]
    {
        let r: f32;
        // SAFETY: a register-only FPU instruction.
        unsafe { core::arch::asm!("vsqrt.f32 {}, {}", out(sreg) r, in(sreg) x, options(pure, nomem, nostack)) };
        r
    }
    #[cfg(not(target_arch = "arm"))]
    {
        let mut y = f32::from_bits((x.to_bits() >> 1) + 0x1FBD_1DF5);
        for _ in 0..3 {
            y = 0.5 * (y + x / y);
        }
        y
    }
}

/// e^(i 2 pi x), x in turns, for |x| up to a half (Taylor on an eighth, doubled three times).
fn cis(x: f32) -> C {
    let a = x * core::f32::consts::TAU / 8.0;
    let a2 = a * a;
    let mut c = C(1.0 - a2 / 2.0 + a2 * a2 / 24.0, a - a * a2 / 6.0 + a * a2 * a2 / 120.0);
    for _ in 0..3 {
        c = mul(c, c);
    }
    c
}

/// The angle of `c` in turns, -0.5 to 0.5 (to about 0.002).
fn turn_of(c: C) -> f32 {
    let (x, y) = (c.0.abs(), c.1.abs());
    let m = x.max(y);
    if m == 0.0 {
        return 0.0;
    }
    let q = x.min(y) / m;
    let a = q * (0.125 + 0.0434 * (1.0 - q));
    let a = if y > x { 0.25 - a } else { a };
    let a = if c.0 < 0.0 { 0.5 - a } else { a };
    if c.1 < 0.0 { -a } else { a }
}

fn mul(a: C, b: C) -> C {
    C(a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0)
}

/// Kept at length 1.
fn norm(c: C) -> C {
    let g = 1.5 - 0.5 * (c.0 * c.0 + c.1 * c.1);
    C(c.0 * g, c.1 * g)
}

impl Decoder {
    /// A decoder for audio at `rate_hz`, a multiple of 8 kHz.
    pub fn new(rate_hz: u32) -> Self {
        let mut s = core::mem::MaybeUninit::uninit();
        Decoder::init(&mut s, rate_hz);
        // SAFETY: `init` leaves a whole one.
        unsafe { s.assume_init() }
    }

    /// [`Decoder::new`] where it lives: its 9 KB never cross the stack, nor sit in the flash.
    pub fn init(s: &mut core::mem::MaybeUninit<Self>, rate_hz: u32) {
        // SAFETY: a type of plain numbers, all of them good as zero bits.
        let d = unsafe {
            s.as_mut_ptr().write_bytes(0, 1);
            s.assume_init_mut()
        };
        d.step = (rate_hz / 8000) as u8;
        (d.osc, d.turn, d.rot) = (C(1.0, 0.0), C(1.0, 0.0), C(1.0, 0.0));
        (d.on, d.pat, d.spaced) = (3, 1, true);
        for sp in &mut d.sp {
            sp.mark.fill(Path::NONE);
            sp.gap.fill(Path::NONE);
            sp.word = Path { s: 0.0, h: WORD };
        }
    }

    /// The carrier's pitch, Hz.
    pub fn tone_hz(&self) -> u32 {
        (700.0 + self.bin * (1000.0 / FFT as f32)) as u32
    }

    /// The speed read, WPM; None while there is no Morse.
    pub fn wpm(&self) -> Option<u32> {
        let i = self.on as usize;
        (self.sp[i].rate >= OPEN).then(|| (1200.0 / DOT_MS[i]) as u32)
    }

    /// A block of samples; each character (A-Z, 0-9, punctuation, b' ' between words) to `out`, and the speed when it
    /// changes ([`WPM`] and the words a minute) and the pitch ([`off_pitch`], bytes under a space).
    pub fn feed(&mut self, x: &[i16], out: &mut dyn FnMut(u8)) {
        // 700 Hz of 8 kHz: 0.0875 turns a sample, backwards
        const W: C = C(0.852_640_16, -0.522_498_56);
        for &s in x {
            self.acc += s as i32;
            self.k += 1;
            if self.k < self.step {
                continue;
            }
            let v = self.acc as f32 / self.step as f32;
            self.acc = 0;
            self.k = 0;
            self.box_.0 += v * self.osc.0;
            self.box_.1 += v * self.osc.1;
            self.osc = mul(self.osc, W);
            self.n += 1;
            if self.n == 8 {
                self.n = 0;
                self.osc = norm(self.osc);
                let z = core::mem::replace(&mut self.box_, C(0.0, 0.0));
                self.sample([(z.0 / 8.0) as i16, (z.1 / 8.0) as i16], out);
            }
        }
    }

    /// The string ends: what is held is given out.
    pub fn finish(&mut self, out: &mut dyn FnMut(u8)) {
        for _ in 0..DELAY + 1500 {
            self.sample([0, 0], out);
        }
        let rate = self.step as u32 * 8000;
        // SAFETY: a Decoder is a good MaybeUninit of itself, and `init` leaves a whole one.
        Decoder::init(unsafe { &mut *(self as *mut Self).cast() }, rate);
    }

    fn sample(&mut self, z: [i16; 2], out: &mut dyn FnMut(u8)) {
        let old = core::mem::replace(&mut self.line[self.at as usize], z);
        self.at = if self.at as usize + 1 == DELAY { 0 } else { self.at + 1 };
        self.hop += 1;
        if self.hop as usize == HOP {
            self.hop = 0;
            self.tone();
        }
        self.rot = mul(self.rot, self.turn);
        let r = mul(C(old[0] as f32, old[1] as f32), self.rot);
        self.sum.0 += r.0;
        self.sum.1 += r.1;
        for i in 0..SPEEDS {
            self.sp[i].left += 1.0;
            if self.sp[i].left * PER_DOT as f32 >= DOT_MS[i] {
                self.sp[i].left -= DOT_MS[i] / PER_DOT as f32;
                self.advance(i, out);
            }
        }
    }

    /// The carrier, its level and the noise, from the newest 64 ms.
    #[inline(never)]
    fn tone(&mut self) {
        self.rot = norm(self.rot);
        let mut now = [0.0f32; BINS];
        let start = (self.at as usize + DELAY - FFT) % DELAY;
        for (b, p) in now.iter_mut().enumerate() {
            let w = cis(-(b as f32 - SIDE as f32) / FFT as f32);
            let (mut o, mut s) = (C(1.0, 0.0), C(0.0, 0.0));
            let mut j = start;
            for _ in 0..FFT {
                let z = self.line[j];
                let v = mul(C(z[0] as f32, z[1] as f32), o);
                s = C(s.0 + v.0, s.1 + v.1);
                o = mul(o, w);
                j = if j + 1 == DELAY { 0 } else { j + 1 };
            }
            *p = (s.0 * s.0 + s.1 * s.1) / (FFT * FFT) as f32;
        }
        self.fill = self.fill.saturating_add(1);
        let a = if self.fill < 40 { 1.0 / self.fill as f32 } else { 0.025 };
        for (p, n) in self.pw.iter_mut().zip(&now) {
            *p += (n - *p) * a;
        }
        let top = (1..BINS - 1).fold(1, |m, i| if self.pw[i] > self.pw[m] { i } else { m });
        let cur = (self.bin + SIDE as f32 + 0.5) as usize;
        // a new carrier only when clearly stronger than the one read
        let c = if top.abs_diff(cur) <= 1 || self.pw[top] > 1.6 * self.pw[cur.min(BINS - 1)] || self.fill < 24 { top } else { cur.clamp(1, BINS - 2) };
        // its frequency from the turn between the block's halves at that bin (averaged about 1 s, strong blocks most):
        // half a turn a bin, so the bin's own parity comes off first
        let w = cis(-(c as f32 - SIDE as f32) / FFT as f32);
        let mut half = [C(0.0, 0.0); 2];
        let (mut o, mut j) = (C(1.0, 0.0), start);
        for n in 0..FFT {
            let z = self.line[j];
            let v = mul(C(z[0] as f32, z[1] as f32), o);
            let h = &mut half[n / (FFT / 2)];
            *h = C(h.0 + v.0, h.1 + v.1);
            o = mul(o, w);
            j = if j + 1 == DELAY { 0 } else { j + 1 };
        }
        let odd = if c % 2 == SIDE % 2 { 1.0 } else { -1.0 };
        let r = mul(half[1], C(half[0].0, -half[0].1));
        self.drift = C(self.drift.0 * 0.97 + r.0 * odd, self.drift.1 * 0.97 + r.1 * odd);
        let to = c as f32 - SIDE as f32 + turn_of(C(self.drift.0 * odd, self.drift.1 * odd)) * 2.0;
        self.bin += (to - self.bin) * if (to - self.bin).abs() > 1.0 { 1.0 } else { 0.3 };
        self.turn = cis(-self.bin / FFT as f32);
        // the key-down power where the signal is being read ([`DELAY`] ago): the strongest block around it, the
        // farther off the less it counts, so a fade is followed both ways
        self.lv.copy_within(1.., 0);
        self.lv[LV - 1] = now[c].max(now[c - 1]).max(now[c + 1]);
        let mid = LV - 1 - (DELAY - FFT / 2) / HOP;
        let (mut p, mut w) = (0.0f32, 1.0f32);
        for d in 0..=mid {
            let ahead = self.lv.get(mid + d).copied().unwrap_or(0.0);
            p = p.max(w * ahead.max(self.lv[mid - d]));
            w *= FALL;
        }
        self.peak = p;
        // the noise beside it, falling faster than it rises (keying spreads into these bins)
        let (mut s, mut n) = (0.0, 0.0);
        for (i, v) in now.iter().enumerate() {
            if (4..=9).contains(&i.abs_diff(c)) {
                s += v;
                n += 1.0;
            }
        }
        let q = s / n * FFT as f32;
        self.noise += (q - self.noise) * if self.fill < 8 { 0.5 } else if q < self.noise { 0.12 } else { 0.03 };
    }

    /// One step (a fifth of a dot) at speed `i`.
    #[inline(never)]
    fn advance(&mut self, i: usize, out: &mut dyn FnMut(u8)) {
        let sps = DOT_MS[i] / PER_DOT as f32;
        let a2 = self.peak * 0.85;
        // no more than CAP for a 48 ms dot: a mark at half the level still counts as one (the same at every speed,
        // or their evidence couldn't be compared)
        let nz = self.noise.max(a2 * 48.0 / CAP).max(4.0);
        let (gain, cost) = (2.0 * sqrt(a2) / nz, a2 / nz * sps);
        let sp = &mut self.sp[i];
        let t = (sp.t as usize + 1) % RING;
        sp.t = t as u8;
        sp.sum[t] = self.sum;
        let now = self.sum;
        let mut m = Path::NONE;
        let marks = L_DOT.iter().map(|l| (DOT, l)).chain(L_DASH.iter().map(|l| (DASH, l)));
        for (e, &(d, c)) in marks {
            let j = (t + RING - d as usize) % RING;
            let g = sp.gap[j];
            let z = C(now.0 - sp.sum[j].0, now.1 - sp.sum[j].1);
            let x = gain * sqrt(z.0 * z.0 + z.1 * z.1);
            // ln I0(x), nearly
            let s = g.s + x * x / (x + 3.2) - cost * d as f32 - c - C_MARK;
            if s > m.s {
                m = g.add(e, s);
            }
        }
        sp.mark[t] = m;
        let mut g = Path::NONE;
        for &(d, c) in &L_GAP1 {
            let p = sp.mark[(t + RING - d as usize) % RING];
            if p.s - c > g.s {
                g = Path { s: p.s - c, h: p.h }; // inside a character: nothing added
            }
        }
        for &(d, c) in &L_GAP3 {
            let p = sp.mark[(t + RING - d as usize) % RING];
            if p.s - c > g.s {
                let s = p.s - c - bad(p.h);
                if s > g.s {
                    g = p.add(CHAR, s);
                }
            }
        }
        let p = sp.mark[(t + RING - L_WORD as usize) % RING];
        let s = p.s - C_WORD - bad(p.h);
        if s > sp.word.s {
            sp.word = p.add(WORD, s);
        }
        if sp.word.s > g.s {
            g = sp.word;
        }
        sp.gap[t] = g;
        let b = sp.best();
        let secs = DOT_MS[i] / (PER_DOT as f32 * 1000.0);
        sp.rate += ((b.s - sp.last) / secs - sp.rate) * secs / 2.5;
        sp.last = b.s;
        if b.s > 2000.0 {
            for p in sp.mark.iter_mut().chain(sp.gap.iter_mut()) {
                p.s -= b.s;
            }
            sp.word.s -= b.s;
            sp.last = 0.0;
        }
        self.give(i, b, out);
    }

    /// The elements old enough at speed `i`, given out when it is the speed read.
    fn give(&mut self, i: usize, b: Path, out: &mut dyn FnMut(u8)) {
        let n = (b.h >> 28) as u8;
        let ended = b.h & 3 == WORD;
        let keep = if ended { 0 } else { DEPTH };
        if i != self.on as usize {
            let (cur, new) = (self.sp[self.on as usize].rate, self.sp[i].rate);
            if new > OPEN && new > 1.04 * cur + 1.0 {
                // the held elements are this speed's from now on
                let held = (self.sp[self.on as usize].best().h >> 28) as u8;
                let left = held.wrapping_sub(self.sp[self.on as usize].out) & 15;
                self.sp[i].out = n.wrapping_sub(left.min(13)) & 15;
                self.on = i as u8;
            } else {
                self.sp[i].out = n.wrapping_sub(keep.min(13)) & 15;
                return;
            }
        }
        let open = self.sp[i].rate >= OPEN;
        loop {
            let held = n.wrapping_sub(self.sp[i].out) & 15;
            if held <= keep || held > 14 {
                if held > 14 {
                    self.sp[i].out = n.wrapping_sub(keep) & 15; // the string changed under it by one
                }
                return;
            }
            let e = b.h >> (2 * (held as u32 - 1)) & 3;
            self.sp[i].out = self.sp[i].out.wrapping_add(1) & 15;
            self.element(e, open, out);
        }
    }

    fn element(&mut self, e: u32, open: bool, out: &mut dyn FnMut(u8)) {
        if e <= DASH {
            if self.pat < 1 << 7 {
                self.pat = self.pat << 1 | e as u16;
            }
            return;
        }
        let c = MORSE.get(self.pat as usize).copied().unwrap_or(0);
        self.pat = 1;
        if open && c != 0 {
            let w = self.wpm().unwrap_or(0) as u8;
            if w != self.told {
                self.told = w;
                out(WPM | w);
            }
            let p = (16.5 + self.bin) as u8;
            if p != self.pitch {
                self.pitch = p;
                out(p);
            }
            out(c);
            self.spaced = false;
        }
        if e == WORD && !self.spaced {
            out(b' ');
            self.spaced = true;
        }
    }
}

/// What the character just ended costs: nothing when it is one.
fn bad(h: u32) -> f32 {
    let (mut v, mut n) = (0u32, 0);
    let mut x = h;
    while n < 8 && x & 3 <= DASH {
        v |= (x & 1) << n;
        n += 1;
        x >>= 2;
    }
    if n == 0 || n >= 7 || MORSE[(1usize << n | v as usize) & 127] == 0 { C_BAD } else { 0.0 }
}
