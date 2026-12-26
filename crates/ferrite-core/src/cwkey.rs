//! CW sent from HF mode: when the carrier is on. A straight key, two paddles (iambic, squeeze: the two in turn),
//! or a text. Times are absolute (us): a step that comes late doesn't lengthen what follows.

/// How it is keyed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The PTT is the key.
    Straight,
    /// PTT A sends dots, the side PTT dashes.
    Paddles,
    /// A text.
    Text,
}

pub const WPM_MIN: u8 = 5;
pub const WPM_MAX: u8 = 40;
/// A text's length at most.
pub const TEXT: usize = 40;
/// The paddles.
pub const DOT: u8 = 1;
pub const DASH: u8 = 2;
/// The transmitter stays up this long after the last element by hand: the band relay moves twice for each
/// over, and its guard allows ten moves a minute (SAFE-22).
pub const HANG_US: u64 = 1_500_000;
/// The hang for an over that starts with `left` relay switches still free in the guard's minute: longer as they run
/// out, so short pauses stay in one over and the next ones aren't refused.
pub const fn hang_us(left: usize) -> u64 {
    match left {
        0..=3 => 8_000_000,
        4 | 5 => 5_000_000,
        6 | 7 => 3_000_000,
        _ => HANG_US,
    }
}
/// A key held down longer than this, or the same paddle, is a stuck one.
pub const STUCK_US: u64 = 10_000_000;
/// How often a hand's key is looked at.
const POLL_US: u64 = 1_000;

/// The drive over a mark's edges, in 256ths, a step each millisecond: a raised cosine, 5 ms, so the keying stays
/// within a few hundred Hz (a square edge is heard kHz away, as clicks).
pub const RAMP: [u16; 5] = [25, 88, 168, 231, 256];

/// What to do now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step {
    pub on: bool,
    /// Look again at this time.
    pub due: u64,
    /// The over is finished: off the air.
    pub done: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Keyer {
    kind: Kind,
    dit: u32,
    on: bool,
    /// The element or gap in progress ends (paddles, text); a straight key's last change.
    until: u64,
    /// Off the air at this time unless keyed again, and how long that is after an element.
    hang: u64,
    hang_us: u64,
    /// Paddles: as they are now since this time.
    since: u64,
    /// Paddles: pressed and not sent yet, and the last sent.
    mem: u8,
    last: u8,
    held: u8,
    /// Text: the character, and its next element.
    i: u8,
    j: u8,
}

impl Keyer {
    /// `first`: the paddle whose press started it (it may be up again by now).
    /// `hang_us`: [`hang_us`]'s.
    pub fn new(kind: Kind, wpm: u8, first: u8, hang_us: u64, now: u64) -> Self {
        let dit = 1_200_000 / wpm.clamp(WPM_MIN, WPM_MAX) as u32;
        Keyer { kind, dit, on: false, until: now, hang: now + hang_us, hang_us, since: now, mem: first & 3, last: 0, held: 0, i: 0, j: 0 }
    }

    /// The state at `now`, with the keys as they are (`pressed`: [`DOT`], [`DASH`]; any is a straight key's).
    pub fn step(&mut self, now: u64, pressed: u8, text: &[u8]) -> Step {
        let done = match self.kind {
            Kind::Straight => self.straight(now, pressed != 0),
            Kind::Paddles => self.paddles(now, pressed & 3),
            Kind::Text => self.text(now, text),
        };
        let due = match self.kind {
            Kind::Text => self.until,
            _ => now + POLL_US,
        };
        Step { on: self.on && !done, due, done }
    }

    fn straight(&mut self, now: u64, down: bool) -> bool {
        if down != self.on {
            self.on = down;
            self.until = now;
        }
        if down {
            self.hang = now + self.hang_us;
            return now - self.until > STUCK_US;
        }
        now >= self.hang
    }

    fn paddles(&mut self, now: u64, pressed: u8) -> bool {
        // the other paddle touched during an element is sent after it (both let go: nothing more, "mode A")
        if self.on {
            self.mem |= pressed & !self.held & !self.last;
        }
        if pressed != self.held {
            self.since = now;
        }
        self.held = pressed;
        if pressed != 0 && now - self.since > STUCK_US {
            return true;
        }
        if now < self.until {
            return false;
        }
        if self.on {
            self.on = false;
            self.until += self.dit as u64;
            self.hang = now + self.hang_us;
            return false;
        }
        let want = self.mem | pressed;
        let e = match want {
            0 => return now >= self.hang,
            3 if self.last == 0 && self.mem != 3 && self.mem != 0 => self.mem, // the one that came first
            3 if self.last == DOT => DASH,
            3 => DOT,
            one => one,
        };
        self.mem = 0;
        self.last = e;
        self.on = true;
        // on time after the gap; from now when nothing was being sent
        let from = if now - self.until < self.dit as u64 / 4 { self.until } else { now };
        self.until = from + self.dit as u64 * if e == DASH { 3 } else { 1 };
        false
    }

    fn text(&mut self, now: u64, text: &[u8]) -> bool {
        while now >= self.until {
            let dit = self.dit as u64;
            let Some(&c) = text.get(self.i as usize) else {
                self.on = false;
                return true;
            };
            let mut p = [0u8; 6];
            let n = udsp::cw::pattern(c, &mut p);
            if self.on {
                self.on = false;
                self.j += 1;
                if (self.j as usize) < n {
                    self.until += dit;
                } else {
                    (self.i, self.j) = (self.i + 1, 0);
                    self.until += 3 * dit;
                }
            } else if n == 0 {
                self.i += 1;
                self.until += if c == b' ' { 4 * dit } else { 0 }; // with the three after a character
            } else {
                self.on = true;
                self.until += if p[self.j as usize] == b'-' { 3 * dit } else { dit };
            }
        }
        false
    }
}

/// The amateur and CB frequencies (10 Hz units) where this radio's own output filter, made for 28-64 MHz, lets too
/// much of the second harmonic out: a low-pass filter goes between it and the antenna. Measured by the RAD950
/// project on an RT-950 Pro: -14 dBc on 17 m, -28 on 15 m, -29 on 12 m, -42 on 10 m. 27 MHz was not measured: included as a precaution.
pub fn needs_filter(f: u32) -> bool {
    (1_800_000..2_800_000).contains(&f)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::vec::Vec;

    /// (on, us) runs of an over, looked at when asked to.
    fn run(mut k: Keyer, text: &[u8], keys: impl Fn(u64) -> u8) -> Vec<(bool, u64)> {
        let (mut now, mut out, mut from, mut was) = (0, Vec::new(), 0, false);
        loop {
            let s = k.step(now, keys(now), text);
            if s.on != was || s.done {
                out.push((was, now - from));
                (was, from) = (s.on, now);
            }
            if s.done {
                return out;
            }
            assert!(s.due > now, "always ahead");
            now = s.due;
        }
    }

    #[test]
    fn text_timing_is_paris() {
        let k = Keyer::new(Kind::Text, 20, 0, HANG_US, 0);
        // a word and its gap are 50 dots of 60 ms
        let r = run(k, b"PARIS ", |_| 0);
        assert_eq!(r.iter().map(|x| x.1).sum::<u64>(), 50 * 60_000);
        assert_eq!(&r[1..5], [(true, 60_000), (false, 60_000), (true, 180_000), (false, 60_000)]);
        // read back by the decoder's table: "?" and "/" are there, what CW can't send is skipped
        assert_eq!(run(k, b"?", |_| 0).iter().filter(|x| x.0).count(), 6);
        assert_eq!(run(k, b"E_E", |_| 0), run(k, b"EE", |_| 0));
        assert_eq!(run(k, b"", |_| 0), [(false, 0)]);
    }

    #[test]
    fn late_steps_do_not_stretch_it() {
        let mut k = Keyer::new(Kind::Text, 40, 0, HANG_US, 0);
        let mut now = 0;
        loop {
            let s = k.step(now, 0, b"PARIS ");
            if s.done {
                break;
            }
            now = s.due + 700;
        }
        assert!(now < 50 * 30_000 + 1_000, "{now}");
    }

    #[test]
    fn a_straight_key_is_the_hand() {
        let k = Keyer::new(Kind::Straight, 20, 0, HANG_US, 0);
        let r = run(k, b"", |t| (20_000..120_000).contains(&t) as u8);
        assert_eq!(r, [(false, 20_000), (true, 100_000), (false, HANG_US - 1_000)]);
        // stuck down: off the air by itself
        let r = run(k, b"", |_| 1);
        assert!(r.iter().map(|x| x.1).sum::<u64>() <= STUCK_US + 2_000);
    }

    #[test]
    fn paddles() {
        let marks = |r: &[(bool, u64)]| r.iter().filter(|x| x.0).map(|x| (x.1 + 30_000) / 60_000).collect::<Vec<_>>();
        // held: a string of them; a tap that was over before the transmitter was up still counts
        assert_eq!(marks(&run(Keyer::new(Kind::Paddles, 20, DASH, HANG_US, 0), b"", |_| 0)), [3]);
        assert_eq!(marks(&run(Keyer::new(Kind::Paddles, 20, DOT, HANG_US, 0), b"", |t| if t < 200_000 { DOT } else { 0 })), [1, 1]);
        // squeezed: in turn, from the one pressed first (C: dash dot dash dot)
        let r = run(Keyer::new(Kind::Paddles, 20, DASH, HANG_US, 0), b"", |t| if t < 620_000 { 3 } else { 0 });
        assert_eq!(marks(&r), [3, 1, 3, 1]);
        // the gaps are a dot
        assert!(r[2].1.abs_diff(60_000) <= 1_000 && r[4].1.abs_diff(60_000) <= 1_000, "{r:?}");
    }

    #[test]
    fn stuck_paddles_go_off_the_air() {
        for held in [DOT, DASH, DOT | DASH] {
            let r = run(Keyer::new(Kind::Paddles, 20, held, HANG_US, 0), b"", |_| held);
            let total = r.iter().map(|x| x.1).sum::<u64>();
            assert!((STUCK_US..STUCK_US + 5_000).contains(&total), "{held}: {total}");
        }
        // changed now and then, it is being sent with: 30 s of it go out
        let r = run(Keyer::new(Kind::Paddles, 20, DOT, HANG_US, 0), b"", |t| if t > 30_000_000 { 0 } else if t / 4_000_000 % 2 == 0 { DOT } else { DASH });
        assert!(r.iter().map(|x| x.1).sum::<u64>() > 30_000_000);
    }

    #[test]
    fn the_hang_grows_as_the_relay_runs_out() {
        assert_eq!([10, 8, 7, 6, 5, 4, 3, 2].map(hang_us), [1_500_000, 1_500_000, 3_000_000, 3_000_000, 5_000_000, 5_000_000, 8_000_000, 8_000_000]);
        // a pause of 2.5 s ends an over with the relay fresh, not once half of its switches are used
        let pause = |left| {
            let keys = |t: u64| (t < 100_000 || (2_600_000..2_700_000).contains(&t)) as u8;
            run(Keyer::new(Kind::Straight, 20, 0, hang_us(left), 0), b"", keys).iter().filter(|x| x.0).count()
        };
        assert_eq!((pause(10), pause(6)), (1, 2));
    }

    #[test]
    fn filter_bands() {
        assert_eq!([1_807_400, 2_107_400, 2_491_500, 2_718_500, 2_807_400, 5_031_300].map(needs_filter), [true, true, true, true, false, false]);
    }
}
