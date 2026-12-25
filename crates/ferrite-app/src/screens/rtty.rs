//! RTTY on HF mode's frequency (HF mode in USB or LSB, then V/M): Baudot and ASCII text read by Dipole's receiver
//! (Mariano Dupont; [`ferrite_core::rtty`]), in large text. Receive only.
//!
//! Keys: the knob and ▲▼ tune (10 and 100 Hz), ◀▶ the setup (automatic, or a known speed and shift), \* USB or LSB (the
//! tones the other way up), OK holds the text still, 0 clears it, SIDE1 the band.

use super::hf;
use super::shared::*;
use super::{Cx, Hints, View};
use crate::chan::ChannelStore;
use crate::hints;
use crate::keys::{KeyEvent, Press};
use crate::{App, Screen};
use ferrite_core::keys::Key;
use ferrite_core::msg::{LiveAll, RadioCmd};
use ferrite_core::rtty::{Status, BAUD, SETUPS, SHIFT};
use ferrite_ui::panel::Panel;
use ferrite_ui::text::Buf;
use ufmt::uwrite;

/// Characters kept: what the screen shows. They are in the CW screen's room ([`super::cw::CwUi::text`]): only one of the
/// two is open, and opening either lets go of what the other had read.
pub(crate) const KEPT: usize = 144;

/// What the RTTY screen shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RttyUi {
    pub n: u8,
    /// [`SETUPS`]' number; the text held still.
    pub setup: u8,
    pub paused: bool,
    /// What the automatic receiver found: its state, speed and shift (their tables' numbers), alphabet x 2 + reversed.
    pub status: Status,
    pub baud: u8,
    pub shift: u8,
    pub format: u8,
    /// What the Radio task was told last.
    told: Option<u8>,
    /// Changes with the text.
    pub ver: u8,
}

impl RttyUi {
    pub const NEW: Self =
        Self { n: 0, setup: 0, paused: false, status: Status::Searching, baud: 0, shift: 0, format: 0, told: None, ver: 0 };

    /// A character printed; a line's end once however it is sent (CR LF, LF, several of them).
    fn push(&mut self, text: &mut [u8; KEPT], c: u8) {
        let c = match c {
            b'\r' | b'\n' => b'\n',
            32..=126 => c,
            _ => return,
        };
        let last = self.n.checked_sub(1).map(|i| text[i as usize]);
        if c == b'\n' && matches!(last, None | Some(b'\n')) {
            return;
        }
        if self.n as usize == KEPT {
            // a quarter at once, so the shown text doesn't move with every character
            text.copy_within(KEPT / 4.., 0);
            self.n -= (KEPT / 4) as u8;
        }
        text[self.n as usize] = c;
        self.n += 1;
        self.ver = self.ver.wrapping_add(1);
    }

    /// The line under the frequency: what the receiver is doing, or the format it reads.
    pub(crate) fn line(&self) -> Buf<28> {
        let mut b = Buf::new();
        if self.setup != 0 {
            b.push(SETUPS[self.setup as usize % SETUPS.len()].as_bytes());
        } else if matches!(self.status, Status::Possible | Status::Locked) {
            let bd = BAUD[self.baud as usize % BAUD.len()];
            let _ = uwrite!(b, "{}/{}", bd / 1000, SHIFT[self.shift as usize % SHIFT.len()]);
            b.push(match self.format >> 1 { 1 => b" ASCII7", 2 => b" ASCII8", _ => b"" });
            b.push(if self.format & 1 != 0 { b" rev" } else { b"" });
        } else {
            b.push(b"Auto");
        }
        b
    }

    pub(crate) fn state(&self) -> (&'static [u8], bool) {
        if self.paused {
            return (b"Held", false);
        }
        match self.status {
            _ if self.setup != 0 => (b"Listening", false),
            Status::Locked => (b"RTTY", true),
            Status::Possible => (b"RTTY?", false),
            Status::Tones => (b"Two tones", false),
            _ => (b"Searching", false),
        }
    }
}

impl App {
    /// A byte from the RTTY receiver ([`ferrite_core::rtty::pack`]).
    pub(crate) fn rtty_heard(&mut self, c: u8) {
        let u = &mut self.radio.rtty;
        if u.paused {
            return;
        }
        match c {
            0xC0.. => {} // the tone: the receiver follows it by itself
            0xB0.. => u.format = c & 7,
            0xA0.. => u.shift = c & 7,
            0x90.. => u.baud = c & 7,
            0x80.. => u.status = Status::from_event(c as u16),
            _ => u.push(&mut self.radio.cw.text, c),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Rtty;

/// From HF mode, in USB or LSB.
pub(crate) fn open(app: &mut App) {
    app.radio.cw.n = 0;
    let u = &mut app.radio.rtty;
    (u.paused, u.status, u.told) = (false, Status::Searching, None);
    if app.set.hf.bw >= 2 {
        app.set.hf.bw = 0; // both tones have to get through: not the CW filters
        app.send_si_opts();
    }
    app.open_screen(Screen::Rtty(Rtty));
}

/// The receiver as the screen wants it: told once, and again when the setup or the hold changes.
pub(crate) fn tell(app: &mut App) {
    let u = &mut app.radio.rtty;
    let on = matches!(app.screen, Screen::Rtty(_));
    if !on && u.told.is_none() {
        return;
    }
    let want = if on { u.setup + 1 } else { 0 };
    if u.told != Some(want) {
        u.told = on.then_some(want);
        app.out.push(RadioCmd::RttyRx(on.then_some(u.setup)));
    }
}

fn tune(app: &mut App, d: i32) {
    let f = (app.set.hf.freq as i32 + d).clamp(15_000, hf::SSB_TOP as i32 - 1);
    let m = app.set.hf.mode;
    hf::tune_to(app, f as u32, Some(m));
}

// The drawing, one file per UI (ui/UI-LAYERS.md). Its contract: `draw`.
super::layout!("rtty");

impl View for Rtty {
    fn name(self) -> &'static str {
        "RTTY"
    }

    fn title(self, _: &App, b: &mut Buf<10>) {
        b.set(b"RTTY");
    }

    fn own_arrows(self) -> bool {
        true
    }

    fn own_side1(self) -> bool {
        true
    }

    fn key(self, app: &mut App, e: KeyEvent, _: &impl ChannelStore) {
        use Press::*;
        match (e.key, e.press) {
            (Key::Left | Key::Right, Short) => {
                let u = &mut app.radio.rtty;
                let n = SETUPS.len() as i32;
                u.setup = (u.setup as i32 + if e.key == Key::Right { 1 } else { -1 }).rem_euclid(n) as u8;
                u.status = Status::Searching;
            }
            (Key::Up | Key::Down, Short | Repeat) => tune(app, if e.key == Key::Up { 10 } else { -10 }),
            (Key::Star, Short) => {
                let m = if app.set.hf.mode == hf::USB { hf::LSB } else { hf::USB };
                let f = app.set.hf.freq;
                hf::tune_to(app, f, Some(m));
            }
            (Key::Menu, Short) => app.radio.rtty.paused = !app.radio.rtty.paused,
            (Key::Digit(0), Short) => {
                let u = &mut app.radio.rtty;
                (u.n, u.ver) = (0, u.ver.wrapping_add(1));
            }
            (Key::Side(1), Short | Long) => {
                let h = app.set.hf;
                let (f, m, rest) = h.side1_vfo(h.next_band(e.press == Short), app.set.region);
                hf::tune_vfo(app, f, Some(m), Some(rest));
            }
            (Key::Exit, Short) => app.back(),
            _ => {}
        }
    }

    fn knob(self, app: &mut App, d: i32, _: &impl ChannelStore) {
        tune(app, d);
    }

    fn ptt(self, app: &mut App, down: bool) {
        if down {
            app.show_toast(b"RTTY", b"receive only", false);
        }
    }

    fn tick(self, app: &mut App, live: &LiveAll) {
        hf::patch_wait(app, live);
    }

    fn render(self, app: &mut App, lcd: &mut impl Panel, cx: &Cx<impl ChannelStore>) {
        layout::draw(app, lcd, cx.live);
    }

    fn hints(self, app: &App) -> Hints {
        if app.radio.rtty.paused {
            hints!("OK" "Go on", "0" "Clear")
        } else {
            hints!("OK" "Hold", LR "Setup", "*" "Side")
        }
    }
}
