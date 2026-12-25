//! FT4: 7.5 s periods, 105 symbols of 48 ms, 4-GFSK at 20.833 Hz, the same LDPC(174, 91) payload as FT8.
//!
//! [`encode_tones_ft4`] makes the frame. [`Ft4Receiver`] is a batch receiver for one period, made for Ferrite's
//! 13 KiB decoder slot. It keeps the period's audio, not its spectrum: 6 kHz samples of 2 bits, scaled to the level
//! of the last block (a loss of about half a dB in noise, and a click can't swamp what follows). So the search and the
//! decode can use any frequency and start time, and combine symbols in phase. Both run in short steps after the
//! capture, for a caller that gives them time slices; the FFT, the symbols and the LDPC decoder share one scratch.

use crate::constants::PAYLOAD_BITS;
use crate::encode::encode_payload_bits;
use crate::ldpc::Ldpc;
use crate::waterfall::WaterfallHit;
use udsp::fft::{cfft, real_power};
use udsp::log::log2_q8;
use udsp::trig::cos_sin;

/// Symbols in one transmission, the two ramp symbols included.
pub const FT4_NN: usize = 105;
/// One period, milliseconds.
pub const FT4_SLOT_MS: u32 = 7_500;
/// The payload is mixed with this before the CRC, so a run of zeros (a CQ) has no steady carrier.
const RVEC: [u8; 10] = [0x4A, 0x5E, 0x89, 0xB4, 0xB0, 0x8A, 0x79, 0x55, 0xBE, 0x28];
/// The four sync groups, at symbols 1, 34, 67 and 100.
const SYNC: [[u8; 4]; 4] = [[0, 1, 3, 2], [1, 0, 2, 3], [2, 3, 1, 0], [3, 2, 0, 1]];
const SYNC_AT: [usize; 4] = [1, 34, 67, 100];
const GRAY2: [u8; 4] = [0, 1, 3, 2];

/// `(group, index)` if symbol `k` is a sync symbol.
fn sync_at(k: usize) -> Option<(usize, usize)> {
    let g = k.checked_sub(1)?;
    (g % 33 < 4 && g / 33 < 4).then_some((g / 33, g % 33))
}

fn mix(payload: &[u8; 10]) -> [u8; 10] {
    let mut p: [u8; 10] = core::array::from_fn(|i| payload[i] ^ RVEC[i]);
    p[9] &= 0xFF << (80 - PAYLOAD_BITS);
    p
}

/// The 105 tones (0-3) of `payload`; the first and last are the ramps (tone 0).
pub fn encode_tones_ft4(payload: &[u8; 10], tones: &mut [u8; FT4_NN]) {
    let mut bits = [0u8; 174];
    encode_payload_bits(&mix(payload), &mut bits);
    let mut b = 0;
    for (k, t) in tones.iter_mut().enumerate() {
        *t = if k == 0 || k == FT4_NN - 1 {
            0
        } else if let Some((g, i)) = sync_at(k) {
            SYNC[g][i]
        } else {
            b += 2;
            GRAY2[usize::from(bits[b - 2] << 1 | bits[b - 1])]
        };
    }
}

/// The stored audio's rate; one symbol is 288 samples.
const RATE: u32 = 6_000;
const SYM: usize = 288;
/// The start-time search step: half a symbol.
const HOP: usize = SYM / 2;
/// 6.36 s: the 103 symbols a decode needs and 1.4 s of start times.
pub const FT4_SAMPLES: usize = SYM * FT4_KEEP + (STARTS - 1) * HOP;
const FT4_KEEP: usize = FT4_NN - 2;
const STARTS: usize = 60;
/// Samples 6 kHz audio is scaled over.
const BLOCK: usize = 96;
/// The low-pass ahead of the 4:1 step (flat to 2.6 kHz, 45 dB down from 3.6 kHz), its first half, Q15.
static TAPS: [i16; 32] = [
    -19, -28, -22, -1, 30, 54, 49, 6, -63, -117, -110, -21, 120, 232, 223, 56,
    -209, -422, -419, -130, 342, 741, 773, 288, -576, -1389, -1584, -726, 1232, 3856, 6349, 7866,
];

const FFT_M: usize = 256;
const FFT_N: usize = 2 * FFT_M;
/// Tone 0 is searched from 199 to 2,520 Hz in steps of 11.7 Hz.
const FIRST: usize = 17;
const BINS: usize = 199;
/// The four tones in steps of the FFT's bins, nearest.
const TONE_BIN: [usize; 4] = [0, 2, 4, 5];
/// Tone spacing as a phase step per sample.
const TONE_STEP: u32 = (1u64 << 32).div_ceil(SYM as u64) as u32;
const CANDS: usize = 20;
const TAGS: usize = 16;
/// The least coarse sync score worth a closer look: 16 cells, each up to 7 (10 dB over the other tones).
const MIN_SCORE: i8 = 10;
const ITERS: u8 = 25;

#[derive(Clone, Copy)]
struct Cand {
    score: i8,
    /// Tone 0's FFT bin over [`FIRST`].
    bin: u16,
    /// In [`HOP`]s.
    start: u8,
}

/// What the decode of one candidate needs, in the FFT's memory.
struct Work {
    /// The 103 symbols against the four tones, in phase with one oscillator.
    sym: [[[i16; 2]; 4]; FT4_KEEP],
    ldpc: Ldpc,
}

/// The search's memory: the FFT's, and the sync scores of the start times it is part of the way through.
#[derive(Clone, Copy)]
#[repr(C)]
struct Search {
    fft: [i16; FFT_N],
    score: [[i8; BINS]; WIDTH],
}
/// One spectrum counts for 4 start times, 2 apart.
const WIDTH: usize = 7;

#[repr(C, align(4))]
union Scratch {
    fft: [i16; FFT_N],
    search: Search,
    work: core::mem::ManuallyDrop<Work>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    Capture,
    /// The next spectrum time to search.
    Search(u8),
    /// The next candidate to decode.
    Decode(u8),
    Done,
}

/// One period's receiver.
pub struct Ft4Receiver {
    /// The audio, four samples a byte: 0-3 is -3, -1, 1, 3.
    audio: [u8; FT4_SAMPLES.div_ceil(4)],
    scratch: Scratch,
    delay: [i16; 64],
    cands: [Cand; CANDS],
    tags: [u16; TAGS],
    /// The block's sum of magnitudes, and the level (from the last one) that parts a small sample from a large one.
    sum: u32,
    split: i16,
    n: u16,
    at: u8,
    found: u8,
    invert: bool,
    phase: Phase,
}

pub const FT4_BYTES: usize = core::mem::size_of::<Ft4Receiver>();
const _: () = assert!(FT4_BYTES <= 13 * 1024 - 32);

impl Default for Ft4Receiver {
    fn default() -> Self {
        Self::new()
    }
}

impl Ft4Receiver {
    pub const fn new() -> Self {
        Self {
            audio: [0; FT4_SAMPLES.div_ceil(4)],
            scratch: Scratch { fft: [0; FFT_N] },
            delay: [0; 64],
            cands: [NO_CAND; CANDS],
            tags: [0; TAGS],
            sum: 0,
            split: 0,
            n: 0,
            at: 0,
            found: 0,
            invert: false,
            phase: Phase::Capture,
        }
    }

    /// Ready for a new period, in place. The level is kept: the next period starts with it.
    pub fn reset_in_place(&mut self) {
        (self.sum, self.n, self.at, self.found) = (0, 0, 0, 0);
        self.phase = Phase::Capture;
    }

    /// The sidebands swapped (a zero-IF receiver on LSB): tone 0 is the highest.
    pub fn set_invert_tones(&mut self, invert: bool) {
        self.invert = invert;
    }

    /// Audio captured so far, ms.
    pub fn captured_ms(&self) -> u32 {
        u32::from(self.n) * 1_000 / RATE
    }

    /// The period is captured: nothing more is taken until [`Ft4Receiver::reset_in_place`].
    pub fn full(&self) -> bool {
        usize::from(self.n) >= FT4_SAMPLES
    }

    /// 24 kHz audio in.
    pub fn push_24k(&mut self, x: &[i16]) {
        for &x in x {
            if self.full() || self.phase != Phase::Capture {
                return;
            }
            self.delay[usize::from(self.at)] = x;
            self.at = (self.at + 1) % 64;
            if self.at.is_multiple_of(4) {
                let y = self.low_pass();
                self.sample(y);
            }
        }
    }

    #[inline]
    fn low_pass(&self) -> i32 {
        let at = usize::from(self.at);
        let y: i32 = TAPS.iter().enumerate().map(|(i, &t)| i32::from(t) * (i32::from(self.delay[(at + i) % 64]) + i32::from(self.delay[(at + 63 - i) % 64]))).sum();
        y >> 15
    }

    #[inline]
    fn sample(&mut self, y: i32) {
        let n = usize::from(self.n);
        let big = y.abs() > i32::from(self.split);
        let code = match (y < 0, big) {
            (true, true) => 0u8,
            (true, false) => 1,
            (false, false) => 2,
            (false, true) => 3,
        };
        let sh = 2 * (n % 4);
        let b = &mut self.audio[n / 4];
        *b = *b & !(3 << sh) | code << sh;
        self.n += 1;
        self.sum += y.unsigned_abs();
        if (n + 1).is_multiple_of(BLOCK) {
            // the best split for noise is about its standard deviation, 1.23 times the mean magnitude
            let split = (self.sum * 5 / (4 * BLOCK as u32)).min(32_767) as i16;
            // half the way: a syllable of AGC doesn't step it
            self.split = if n < BLOCK { split } else { ((i32::from(self.split) + i32::from(split)) / 2) as i16 };
            self.sum = 0;
            if (n + 1).is_multiple_of(6 * BLOCK) {
                self.show(n + 1);
            }
        }
    }

    #[inline(always)]
    fn get(&self, i: usize) -> i32 {
        // past the end reads as the last byte: callers stay inside, whatever the start they try
        let b = self.audio[(i / 4).min(self.audio.len() - 1)];
        2 * i32::from(b >> (2 * (i % 4)) & 3) - 3
    }

    /// `len` samples from `from`, padded with zeros, into the FFT and through it.
    fn spectrum(&mut self, from: usize, len: usize) {
        // SAFETY: integers only, and every one is written here before it is read.
        let z = unsafe { &mut *core::ptr::addr_of_mut!(self.scratch).cast::<[i16; FFT_N]>() };
        for (i, v) in z.iter_mut().enumerate() {
            *v = if i < len {
                let b = self.audio[((from + i) / 4).min(self.audio.len() - 1)];
                (2 * i16::from(b >> (2 * ((from + i) % 4)) & 3) - 3) * 2_048
            } else {
                0
            };
        }
        cfft(z, FFT_M);
    }

    /// The spectrum of the last 96 ms for the waterfall on screen.
    #[inline(never)]
    fn show(&mut self, n: usize) {
        self.spectrum(n - FFT_N, FFT_N);
        let mut p = [0i16; 216];
        // SAFETY: the FFT's, written just above.
        let z = unsafe { &self.scratch.fft };
        real_power(z, FFT_M, 17, 1, p.len(), |k, e| p[k - 17] = log2_q8(e.max(1)) as i16);
        let mut s = p;
        let floor = i32::from(*s.select_nth_unstable(p.len() / 2).1);
        let rel: [u8; 216] = core::array::from_fn(|i| ((i32::from(p[i]) - floor) / 43 - 4).clamp(0, 255) as u8);
        crate::wfdisp::emit_spectrum(&rel, 0, 199_219, 11_719);
    }

    /// The capture is over: search and decode what it holds, a step at a time.
    pub fn start_decode(&mut self) {
        self.cands = [NO_CAND; CANDS];
        self.found = 0;
        self.phase = if usize::from(self.n) < SYM * FT4_KEEP { Phase::Done } else { Phase::Search(0) };
        // SAFETY: integers only.
        unsafe { (*core::ptr::addr_of_mut!(self.scratch).cast::<Search>()).score = [[0; BINS]; WIDTH] };
    }

    /// One start time searched or one candidate tried; false once there is nothing left.
    #[inline(never)]
    pub fn decode_step(&mut self, mut emit: impl FnMut(WaterfallHit)) -> bool {
        match self.phase {
            Phase::Capture | Phase::Done => return false,
            Phase::Search(s) => {
                self.search(usize::from(s));
                self.phase = if usize::from(s) + 1 < self.starts() + 6 { Phase::Search(s + 1) } else { Phase::Decode(0) };
            }
            Phase::Decode(i) => {
                let c = self.cands[usize::from(i)];
                if c.score < MIN_SCORE {
                    self.phase = Phase::Done;
                    return false;
                }
                if let Some(h) = self.try_cand(c) {
                    emit(h);
                }
                self.phase = if usize::from(i) + 1 < CANDS { Phase::Decode(i + 1) } else { Phase::Done };
            }
        }
        self.phase != Phase::Done
    }

    fn starts(&self) -> usize {
        (usize::from(self.n) - SYM * FT4_KEEP) / HOP + 1
    }

    /// The spectra of half symbol `w` of each sync group: every frequency's sync cells there, for the start times that
    /// have them (each group is 4 symbols, so 4 starts, 2 apart). The start that is complete goes to the list.
    #[inline(never)]
    fn search(&mut self, w: usize) {
        let starts = self.starts();
        for (g, tones) in SYNC.iter().enumerate() {
            self.spectrum(w * HOP + SYM * (SYNC_AT[g] - 1), SYM);
            let mut p = [0u8; BINS + 5];
            // SAFETY: the search's memory from `start_decode` on, the FFT's part written just above.
            let m = unsafe { &mut *core::ptr::addr_of_mut!(self.scratch).cast::<Search>() };
            // steps of 1.4 dB
            real_power(&m.fft, FFT_M, FIRST, 1, p.len(), |k, e| p[k - FIRST] = (log2_q8(e.max(1)) / 120).clamp(0, 255) as u8);
            // each tone over the best of the others, for every frequency
            for (i, &t) in tones.iter().enumerate() {
                let Some(start) = w.checked_sub(2 * i).filter(|&s| s < starts) else { continue };
                let t = usize::from(if self.invert { 3 - t } else { t });
                let d = TONE_BIN[t];
                let o: [usize; 3] = core::array::from_fn(|j| TONE_BIN[(t + 1 + j) % 4]);
                for (b, s) in m.score[start % WIDTH].iter_mut().enumerate() {
                    let others = p[b + o[0]].max(p[b + o[1]]).max(p[b + o[2]]);
                    // no one cell decides: at most 10 dB from each
                    *s += (i16::from(p[b + d]) - i16::from(others)).clamp(-7, 7) as i8;
                }
            }
        }
        let Some(start) = w.checked_sub(6) else { return };
        for b in 0..BINS {
            // SAFETY: as above.
            let row = unsafe { &(*core::ptr::addr_of!(self.scratch).cast::<Search>()).score[start % WIDTH] };
            let s = row[b];
            if s >= MIN_SCORE && (b == 0 || s >= row[b - 1]) && (b + 1 == BINS || s > row[b + 1]) {
                self.keep(Cand { score: s, bin: b as u16, start: start as u8 });
            }
        }
        // SAFETY: as above.
        unsafe { (*core::ptr::addr_of_mut!(self.scratch).cast::<Search>()).score[start % WIDTH] = [0; BINS] };
    }

    /// Into the list, best first; one candidate for each few hertz and few milliseconds.
    fn keep(&mut self, c: Cand) {
        if c.score <= self.cands[CANDS - 1].score {
            return;
        }
        let near = |o: &Cand| o.score > 0 && o.bin.abs_diff(c.bin) <= 1 && o.start.abs_diff(c.start) <= 1;
        let mut n = CANDS - 1;
        if let Some(i) = self.cands.iter().position(near) {
            if self.cands[i].score >= c.score {
                return;
            }
            n = i;
        }
        while n > 0 && self.cands[n - 1].score < c.score {
            self.cands[n] = self.cands[n - 1];
            n -= 1;
        }
        self.cands[n] = c;
    }

    /// One symbol from sample `from` against an oscillator (tone 1's) at `phase`, `step` a sample, summed over every
    /// [`DOWN`] samples: what is within a few tones of it, at 500 Hz.
    #[inline(never)]
    fn down(&self, from: usize, mut phase: u32, step: u32, out: &mut Down) {
        let mut i = from;
        for o in out.iter_mut() {
            let (mut re, mut im) = (0i32, 0i32);
            for _ in 0..DOWN {
                let (c, s) = cos_sin((phase >> 20) as usize);
                let x = self.get(i);
                re += x * c;
                im -= x * s;
                phase = phase.wrapping_add(step);
                i += 1;
            }
            *o = [(re >> 6) as i16, (im >> 6) as i16];
        }
    }

    /// The oscillator step of tone `t` over tone 0 at `base`.
    #[inline]
    fn tone_step(&self, base: u32, t: usize) -> u32 {
        let d = TONE_STEP.wrapping_mul(t as u32);
        if self.invert { base.wrapping_sub(d) } else { base.wrapping_add(d) }
    }

    /// How well the sync groups fit at a start and each of `N` frequencies `df` apart around `base`: each group added
    /// in phase.
    #[inline(never)]
    fn fit<const N: usize>(&self, base: u32, df: i32, start: usize) -> [u32; N] {
        let mut sum = [0u32; N];
        let mid = self.tone_step(base, 1);
        for (g, tones) in SYNC.iter().enumerate() {
            let mut a = [[0i32; 2]; N];
            for (i, &t) in tones.iter().enumerate() {
                let mut y = [[0i16; 2]; POINTS];
                self.down(start + SYM * (SYNC_AT[g] - 1 + i), mid.wrapping_mul((SYM * i) as u32), mid, &mut y);
                for (n, a) in a.iter_mut().enumerate() {
                    let off = (df * (n as i32 - N as i32 / 2)) as u32;
                    let step = self.tone_step(off, usize::from(t)).wrapping_sub(self.tone_step(0, 1));
                    let c = turn(&y, step, off.wrapping_mul((SYM * i) as u32));
                    *a = [a[0] + c[0], a[1] + c[1]];
                }
            }
            for (s, a) in sum.iter_mut().zip(&a) {
                *s += ((i64::from(a[0]) * i64::from(a[0]) + i64::from(a[1]) * i64::from(a[1])) >> 13) as u32;
            }
        }
        sum
    }

    #[inline(never)]
    fn try_cand(&mut self, c: Cand) -> Option<WaterfallHit> {
        let low = (u64::from(c.bin) + FIRST as u64) * (1 << 32) / FFT_N as u64;
        let mut base = low as u32;
        if self.invert {
            base = base.wrapping_add(3 * TONE_STEP);
        }
        let mut start = usize::from(c.start) * HOP;
        // the start to 1 ms, the frequency to about 0.6 Hz
        let last = usize::from(self.n) - SYM * FT4_KEEP;
        let near = |s: usize, d: i32| (s as i32 + d).clamp(0, last as i32) as usize;
        let mut best = (0, start, base);
        for d in [-48, 0, 48] {
            let s = near(start, d);
            for (j, f) in self.fit::<5>(base, STEP_HZ * 4, s).into_iter().enumerate() {
                if f > best.0 {
                    best = (f, s, base.wrapping_add_signed((j as i32 - 2) * STEP_HZ * 4));
                }
            }
        }
        for (dt, df) in [(16, STEP_HZ * 3 / 2), (6, STEP_HZ * 3 / 5)] {
            (_, start, base) = best;
            for d in [-dt, 0, dt] {
                let s = near(start, d);
                for (j, f) in self.fit::<3>(base, df, s).into_iter().enumerate() {
                    if f > best.0 {
                        best = (f, s, base.wrapping_add_signed((j as i32 - 1) * df));
                    }
                }
            }
        }
        (_, start, base) = best;
        // every symbol against every tone, in phase from the first to the last
        let mid = self.tone_step(base, 1);
        for k in 0..FT4_KEEP {
            let mut y = [[0i16; 2]; POINTS];
            self.down(start + SYM * k, mid.wrapping_mul((SYM * k) as u32), mid, &mut y);
            for t in 0..4 {
                // the tones are whole turns apart at every symbol's edge
                let c = turn(&y, self.tone_step(0, t).wrapping_sub(self.tone_step(0, 1)), 0);
                // SAFETY: the capture is over: the scratch is the decode's, integers only.
                unsafe { (*core::ptr::addr_of_mut!(self.scratch).cast::<Work>()).sym[k][t] = c.map(|v| (v >> 6) as i16) };
            }
        }
        // SAFETY: as above; `sym` is written in full, and `Ldpc::decode` writes its state before it reads it.
        let w = unsafe { &mut *core::ptr::addr_of_mut!(self.scratch).cast::<Work>() };
        let mut hard = 0;
        for (g, tones) in SYNC.iter().enumerate() {
            for (i, &t) in tones.iter().enumerate() {
                let m = w.sym[SYNC_AT[g] - 1 + i].map(power);
                hard += m.iter().all(|&p| p <= m[usize::from(t)]) as u32;
            }
        }
        if hard < 6 {
            return None;
        }
        let mut llr = [0i8; 174];
        let payload = [1usize, 2, 4].into_iter().find_map(|n| {
            soft(&w.sym, n, &mut llr);
            w.ldpc.decode(&llr, ITERS)
        })?;
        let payload = mix(&payload);
        let snr = snr_db(&w.sym, &payload);
        let tag = crate::crc::crc14_payload(&payload) | 0x8000;
        if self.tags[..usize::from(self.found).min(TAGS)].contains(&tag) {
            return None;
        }
        self.tags[usize::from(self.found) % TAGS] = tag;
        self.found = self.found.saturating_add(1);
        Some(WaterfallHit {
            payload,
            freq_hz_tenths: ((u64::from(base) * u64::from(10 * RATE) + (1 << 31)) >> 32) as u16,
            // in FT8's 80 ms hops, as every hit: the ramp symbol starts 48 ms before the first sync symbol
            start_hop: (start as i32 * 1_000 / RATE as i32 - 48 + 40).div_euclid(80) as i16,
            sync_score: i16::from(c.score),
            snr_db: snr,
        })
    }
}

/// Samples to a point of [`Ft4Receiver::down`], and points to a symbol.
const DOWN: usize = 12;
const POINTS: usize = SYM / DOWN;
type Down = [[i16; 2]; POINTS];
/// 1 Hz as an oscillator step.
const STEP_HZ: i32 = ((1u64 << 32) / RATE as u64) as i32;

/// A symbol's points added after turning them back by `step` a sample, from `phase`.
#[inline(never)]
fn turn(y: &Down, step: u32, phase: u32) -> [i32; 2] {
    let (mut re, mut im) = (0i32, 0i32);
    // the middle of the first point
    let mut ph = phase.wrapping_add((step as i32 / 2 * (DOWN as i32 - 1)) as u32);
    for &[a, b] in y {
        let (c, s) = cos_sin((ph >> 20) as usize);
        let (a, b) = (i32::from(a), i32::from(b));
        re += (a * c + b * s) >> 15;
        im += (b * c - a * s) >> 15;
        ph = ph.wrapping_add(step.wrapping_mul(DOWN as u32));
    }
    [re, im]
}

const NO_CAND: Cand = Cand { score: 0, bin: 0, start: 0 };

#[inline]
fn power(c: [i16; 2]) -> i32 {
    i32::from(c[0]) * i32::from(c[0]) + i32::from(c[1]) * i32::from(c[1])
}

/// An integer square root's worth: the magnitude, within 4 %.
#[inline]
fn magnitude(re: i32, im: i32) -> i32 {
    let (a, b) = (re.abs().max(im.abs()), re.abs().min(im.abs()));
    (a * 15 / 16 + b * 15 / 32).max(a)
}

/// The 174 soft bits, `n` data symbols (1, 2 or 4) taken together in phase; positive favours a 0.
#[inline(never)]
fn soft(sym: &[[[i16; 2]; 4]; FT4_KEEP], n: usize, llr: &mut [i8; 174]) {
    // the three data blocks of 29: the last group of a block starts early enough to be whole, so it covers some
    // symbols again
    let mut raw = [0i16; 174];
    for block in 0..3 {
        let first = SYNC_AT[block] - 1 + 4;
        let mut at = 0;
        while at < 29 {
            let from = at.min(29 - n);
            // best magnitude with each bit 0 and 1
            let mut best = [[0i32; 2]; 8];
            for v in 0..1usize << (2 * n) {
                let (mut re, mut im) = (0i32, 0i32);
                for j in 0..n {
                    let two = v >> (2 * (n - 1 - j)) & 3;
                    let c = sym[first + from + j][usize::from(GRAY2[two])];
                    re += i32::from(c[0]);
                    im += i32::from(c[1]);
                }
                let m = magnitude(re, im);
                for (b, best) in best.iter_mut().take(2 * n).enumerate() {
                    let side = v >> (2 * n - 1 - b) & 1;
                    best[side] = best[side].max(m);
                }
            }
            for (b, best) in best.iter().take(2 * n).enumerate() {
                if from + b / 2 >= at {
                    raw[block * 58 + 2 * from + b] = (best[0] - best[1]).clamp(-32_000, 32_000) as i16;
                }
            }
            at = from + n;
        }
    }
    let sum: i32 = raw.iter().map(|&v| i32::from(v.unsigned_abs())).sum::<i32>().max(1);
    for (l, &v) in llr.iter_mut().zip(&raw) {
        *l = (i64::from(v) * 174 * 24 / i64::from(sum)).clamp(-110, 110) as i8;
    }
}

/// The SNR in 2.5 kHz, from the decoded frame's own tones against the others.
#[inline(never)]
fn snr_db(sym: &[[[i16; 2]; 4]; FT4_KEEP], payload: &[u8; 10]) -> i8 {
    let mut tones = [0u8; FT4_NN];
    encode_tones_ft4(payload, &mut tones);
    let (mut sig, mut noise) = (0u64, 0u64);
    for (s, &t) in sym.iter().zip(&tones[1..]) {
        for (i, &c) in s.iter().enumerate() {
            // the tones beside the sent one hold some of its energy
            if i == usize::from(t) {
                sig += power(c) as u64;
            } else if i.abs_diff(usize::from(t)) > 1 {
                noise += power(c) as u64;
            }
        }
    }
    // on average 1.5 of 4 tones are two or more away
    let noise = (noise * 2 / 3).max(1);
    let snr = (log2_q8(sig.saturating_sub(noise).max(1)) - log2_q8(noise)) * 3 / 256;
    (snr - 21).clamp(-24, 24) as i8
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use crate::{decode_message, encode_message, CallHashTable};
    use std::string::{String, ToString};
    use std::vec::Vec;

    struct Air {
        x: Vec<f64>,
        rng: u64,
    }

    impl Air {
        fn new() -> Air {
            Air { x: std::vec![0.0; 24_000 * 13 / 2], rng: 0x2545_F491_4F6C_DD1D }
        }

        /// `text` at `hz`, its ramp from `t0` s, `a` high.
        fn say(&mut self, text: &str, hz: f64, t0: f64, a: f64, lsb: bool) {
            let mut t = [0u8; FT4_NN];
            encode_tones_ft4(&encode_message(text, &mut CallHashTable::<16>::new()).unwrap(), &mut t);
            let (mut ph, n0) = (0.0f64, (t0 * 24_000.0) as usize);
            for i in 0..FT4_NN * 1_152 {
                let up = t[i / 1_152] as f64 / 0.048;
                ph += std::f64::consts::TAU * (hz + if lsb { -up } else { up }) / 24_000.0;
                if let Some(v) = self.x.get_mut(n0 + i) {
                    *v += a * ph.sin();
                }
            }
        }

        /// What the receiver makes of it with noise `sd` high.
        fn read(&mut self, sd: f64, lsb: bool) -> Vec<(String, u16, i8, i16)> {
            let mut rx = Ft4Receiver::new();
            rx.set_invert_tones(lsb);
            let pcm: Vec<i16> = self
                .x
                .iter()
                .map(|v| {
                    let g: f64 = (0..12)
                        .map(|_| {
                            self.rng ^= self.rng << 13;
                            self.rng ^= self.rng >> 7;
                            self.rng ^= self.rng << 17;
                            (self.rng >> 11) as f64 / (1u64 << 53) as f64
                        })
                        .sum();
                    (v + (g - 6.0) * sd) as i16
                })
                .collect();
            pcm.chunks(192).for_each(|c| rx.push_24k(c));
            assert!(rx.full());
            rx.start_decode();
            let mut out = Vec::new();
            let mut hash = CallHashTable::<16>::new();
            while rx.decode_step(|h| {
                out.push((decode_message(&h.payload, &mut hash).unwrap().as_str().to_string(), h.freq_hz_tenths / 10, h.snr_db, h.start_hop))
            }) {}
            out
        }
    }

    /// The frames of ft8_lib (kgoba/ft8_lib's `ft4_encode`, Dec 24, 2026) for the same messages.
    #[test]
    fn frames_as_ft8_lib() {
        for (text, want) in [
            ("CQ IU2VTM JN45", "001321033112330313100210023320321210230103120131321312022121101301223103200130313113312112331012320232010"),
            ("K1ABC IU2VTM -12", "001321002230213332300210023320321210230330112231303222133110122300123101013011110311322303000123211132010"),
        ] {
            let mut t = [0u8; FT4_NN];
            encode_tones_ft4(&encode_message(text, &mut CallHashTable::<16>::new()).unwrap(), &mut t);
            assert_eq!(t.map(|t| (b'0' + t) as char).iter().collect::<String>(), want, "{text}");
        }
    }

    /// Several stations at once, one of them 30 dB over another, off the bins and early and late: every one, once.
    #[test]
    fn a_busy_period() {
        let mut air = Air::new();
        air.say("CQ IU2VTM JN45", 431.0, 0.5, 6_000.0, false);
        air.say("K1ABC G4ABC -12", 905.7, 0.1, 1_200.0, false);
        air.say("G4ABC K1ABC R-07", 1_310.2, 0.95, 1_200.0, false);
        air.say("CQ DL1ABC JO62", 2_287.9, 0.6, 900.0, false);
        let mut got = air.read(250.0, false);
        got.sort_by_key(|g| g.1);
        let texts: Vec<&str> = got.iter().map(|g| g.0.as_str()).collect();
        assert_eq!(texts, ["CQ IU2VTM JN45", "K1ABC G4ABC -12", "G4ABC K1ABC R-07", "CQ DL1ABC JO62"]);
        for (g, hz) in got.iter().zip([431, 906, 1_310, 2_288]) {
            assert!(g.1.abs_diff(hz) <= 1, "{g:?}");
        }
        assert_eq!((got[0].3, got[1].3), (6, 1), "in 80 ms hops from the capture's start");
        assert!(got[0].2 > got[3].2 + 8, "{got:?}");
    }

    /// The sidebands swapped: tone 0 on top.
    #[test]
    fn lsb() {
        let mut air = Air::new();
        air.say("CQ IU2VTM JN45", 1_500.0, 0.5, 1_000.0, true);
        assert_eq!(air.read(300.0, true).iter().map(|g| (g.0.as_str(), g.1)).collect::<Vec<_>>(), [("CQ IU2VTM JN45", 1_500)]);
        assert!(air.read(300.0, false).is_empty());
    }

    /// Weak: 9 of 10 at -14 dB in 2.5 kHz. Noise alone gives nothing.
    #[test]
    fn sensitivity_and_no_false_decodes() {
        let sd = 1_000.0f64;
        let a = (2.0 * sd * sd * 2_500.0 / 12_000.0 * 10f64.powf(-1.4)).sqrt();
        let n = (0..10)
            .filter(|i| {
                let mut air = Air::new();
                air.rng += *i as u64 * 0x9E37_79B9;
                air.say("CQ IU2VTM JN45", 400.0 + 187.3 * *i as f64, 0.3 + 0.07 * *i as f64, a, false);
                air.read(sd, false).len() == 1
            })
            .count();
        assert!(n >= 9, "{n} of 10");
        for i in 0..8 {
            let mut air = Air::new();
            air.rng += i * 0x9E37_79B9;
            assert!(air.read(sd, false).is_empty());
        }
    }
}
