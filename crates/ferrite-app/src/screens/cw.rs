//! CW on HF mode's frequency (HF mode in CW, then V/M or PTT): the Morse read in large text, and Morse sent, by hand
//! or as ready messages.
//!
//! Keys: 1 CQ, 2 call the station, 3 its report, 4 goodbye, 5 tunes onto the signal, 6 or OK types the station's
//! callsign (else the last one read after "DE"), 0 clears; ◀▶ the speed sent, ▲▼ and the knob the frequency, \* a
//! straight key or paddles (PTT dots, the side PTT dashes), # the power, SIDE1 the band. PTT is the key; it stops a
//! message going out, as BACK does.

use super::hf;
use super::shared::*;
use super::text::TextFor;
use super::{transmit, Cx, Hints, View};
use crate::chan::ChannelStore;
use crate::hints;
use crate::keys::{KeyEvent, Press};
use crate::{App, Screen};
use ferrite_core::cwkey::{self, Kind, DASH, DOT, WPM_MAX, WPM_MIN};
use ferrite_core::keys::{Key, PTT_A};
use ferrite_core::msg::{LiveAll, RadioCmd, CW_WPM};
use ferrite_core::txplan::{self, Refusal};
use ferrite_ui::panel::Panel;
use ferrite_ui::text::Buf;

/// Characters read kept: what the screen shows and a little more.
pub(crate) const KEPT: usize = 110;
/// The messages, in their keys' order.
pub(crate) const MESSAGES: [&str; 4] = ["CQ", "Call", "RST", "73"];
pub(crate) const POWER: [&str; 3] = ["Low", "Mid", "High"];

/// What the CW screen shows of the band.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CwUi {
    /// (also the RTTY screen's, which shows more)
    pub text: [u8; super::rtty::KEPT],
    pub n: u8,
    /// The speed read (WPM), and how far off the pitch it is (Hz).
    pub wpm: u8,
    pub off: i16,
    /// The station called, and whether it was typed (what is read doesn't change it then).
    pub to: Buf<10>,
    typed: bool,
    /// The message going out (its key; 0 none).
    pub sending: u8,
    /// A key-up asked for and not answered yet.
    asked: bool,
    /// Changes with all of the above.
    pub ver: u8,
}

impl CwUi {
    pub const NEW: CwUi = CwUi { text: [0; super::rtty::KEPT], n: 0, wpm: 0, off: 0, to: Buf::new(), typed: false, sending: 0, asked: false, ver: 0 };

    /// The station called, typed (empty: whoever is read again).
    pub(crate) fn call(&mut self, t: &[u8]) {
        self.to = Buf::from(t);
        self.typed = !t.is_empty();
        self.ver = self.ver.wrapping_add(1);
    }

    fn push(&mut self, c: u8) {
        if self.n as usize == KEPT {
            // a quarter goes at once, so the lines don't move with every letter
            self.text.copy_within(KEPT / 4.., 0);
            self.n -= (KEPT / 4) as u8;
        }
        self.text[self.n as usize] = c;
        self.n += 1;
    }

    /// The last callsign read after "DE", other than our own.
    fn caller(&self, own: &[u8]) -> Option<Buf<10>> {
        let mut last: &[u8] = b"";
        let mut found = None;
        // (the last word may still be coming in: only once a space has ended it)
        let end = self.text[..self.n as usize].iter().rposition(|&c| c == b' ')?;
        for w in self.text[..end].split(|&c| c == b' ').filter(|w| !w.is_empty()) {
            if last == b"DE" && w != own && ferrite_core::cwrx::callsign(w).is_some() {
                found = Some(Buf::from(w));
            }
            last = w;
        }
        found
    }
}

impl App {
    /// What the HF receiver's CW decoder gave out (`udsp::cwhf`): a character, its speed or its pitch.
    pub fn cw_heard(&mut self, c: u8) {
        if matches!(self.screen, Screen::Rtty(_)) {
            return self.rtty_heard(c); // the two share the way here; only one of them listens
        }
        let own = self.set.callsign;
        let u = &mut self.radio.cw;
        match c {
            CW_WPM.. => u.wpm = c & !CW_WPM,
            0..=31 => u.off = ferrite_core::udsp::cwhf::off_pitch(c),
            _ => {
                u.push(c);
                if c == b' ' && !u.typed {
                    if let Some(t) = u.caller(own.as_bytes()) {
                        u.to = t;
                    }
                }
            }
        }
        u.ver = u.ver.wrapping_add(1);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Cw;

/// From HF mode, in CW.
pub(crate) fn open(app: &mut App) {
    app.radio.rtty.n = 0; // its text's room is this screen's
    app.radio.cw.sending = 0;
    app.radio.cw.asked = false;
    app.open_screen(Screen::Cw(Cw));
}

/// A message's text, in the letters the key sends.
pub(crate) fn message(i: u8, own: &[u8], to: &[u8]) -> Buf<{ cwkey::TEXT }> {
    let mut b = Buf::new();
    let parts: &[&[u8]] = match i {
        1 => &[b"CQ CQ DE ", own, b" ", own, b" K"],
        2 => &[to, b" DE ", own, b" ", own, b" K"],
        3 => &[to, b" DE ", own, b" UR 5NN 5NN K"],
        _ => &[to, b" DE ", own, b" TU 73 SK"],
    };
    parts.iter().for_each(|p| b.push(p));
    b
}

/// The checks every key-up here makes: true when it may go.
fn may_send(app: &mut App) -> bool {
    if app.qmenu.is_some() || app.remote_tx_refused() {
        return false;
    }
    if app.set.hf.freq < hf::CHIP1_FROM {
        app.show_toast(b"CW", b"sends from 18 MHz", false);
        return false;
    }
    if let Some(r) = transmit::key_refusal(app, transmit::HF_SLOT).filter(|&r| r != Refusal::ReceiveOnlyHere) {
        transmit::refuse(app, transmit::HF_SLOT, r);
        return false;
    }
    true
}

fn key_up(app: &mut App, kind: Kind, len: u8, first: u8) {
    let region = txplan::Region::ALL.iter().position(|&r| r == app.set.tx_region()).unwrap_or(0) as u8;
    app.out.push(RadioCmd::TxPlan { tx: app.set.hf.freq, region, extend: app.set.extend_tx, confirmed: false });
    app.out.push(RadioCmd::CwTx { kind, len, wpm: app.set.cw_wpm, power: app.set.cw_power, first });
    app.radio.cw.asked = true;
    crate::ft8::filter_note(app, app.set.hf.freq);
}

fn send(app: &mut App, i: u8) {
    if app.set.callsign.is_empty() {
        return app.show_toast(b"CW", b"Set callsign", false);
    }
    if i > 1 && app.radio.cw.to.is_empty() {
        return app.show_toast(b"No station", b"OK types one", false);
    }
    if !may_send(app) {
        return;
    }
    let t = message(i, app.set.callsign.as_bytes(), app.radio.cw.to.as_bytes());
    for (k, c) in t.as_bytes().chunks(5).enumerate() {
        let mut text = [0; 5];
        text[..c.len()].copy_from_slice(c);
        app.out.push(RadioCmd::CwText { chunk: k as u8, text });
    }
    key_up(app, Kind::Text, t.as_bytes().len() as u8, 0);
    app.radio.cw.sending = i;
}

fn stop(app: &mut App) {
    app.out.push(RadioCmd::CwStop);
    app.radio.cw.sending = 0;
}

/// A PTT pressed: the key (the Radio task reads it from here on), or the end of a message.
pub(crate) fn on_ptt(app: &mut App, ptt: u8) {
    if app.radio.cw.sending != 0 {
        return stop(app);
    }
    if app.radio.cw_tx || !may_send(app) {
        return;
    }
    let first = if ptt == PTT_A { DOT } else { DASH };
    key_up(app, if app.set.cw_paddles { Kind::Paddles } else { Kind::Straight }, 0, first);
}

fn tune(app: &mut App, d: i32) {
    if app.radio.cw_tx {
        return;
    }
    let f = (app.set.hf.freq as i32 + d).min(hf::SSB_TOP as i32 - 1).max(15_000);
    hf::tune_to(app, f as u32, Some(hf::CW));
}

// The drawing, one file per UI (ui/UI-LAYERS.md). Its contract: `draw`.
super::layout!("cw");

impl View for Cw {
    fn name(self) -> &'static str {
        "CW"
    }

    fn title(self, _: &App, b: &mut Buf<10>) {
        b.set(b"CW");
    }

    fn own_arrows(self) -> bool {
        true
    }

    fn own_side1(self) -> bool {
        true
    }

    fn key(self, app: &mut App, e: KeyEvent, st: &impl ChannelStore) {
        use Press::*;
        match (e.key, e.press) {
            (Key::Digit(d @ 1..=4), Short) if !app.radio.cw_tx => send(app, d),
            (Key::Digit(5), Short) => {
                let off = app.radio.cw.off as i32 / 10;
                tune(app, off);
                app.radio.cw.off = 0;
            }
            (Key::Digit(6) | Key::Menu, Short) if !app.radio.cw_tx => {
                app.text = TextFor::CwCall.current(app, st);
                app.open_screen(Screen::Text(super::text::Text::new(TextFor::CwCall)));
            }
            (Key::Digit(0), Short) => app.radio.cw = CwUi { ver: app.radio.cw.ver.wrapping_add(1), sending: app.radio.cw.sending, asked: app.radio.cw.asked, ..CwUi::NEW },
            (Key::Left | Key::Right, Short | Repeat) => {
                let d = if e.key == Key::Right { 1 } else { -1 };
                app.set.cw_wpm = (app.set.cw_wpm as i32 + d).clamp(WPM_MIN as i32, WPM_MAX as i32) as u8;
            }
            (Key::Up | Key::Down, Short | Repeat) => tune(app, if e.key == Key::Up { 10 } else { -10 }),
            (Key::Star, Short) => {
                app.set.cw_paddles = !app.set.cw_paddles;
                let on = app.set.cw_paddles;
                app.show_toast(if on { b"Paddles" } else { b"Straight key" }, if on { b"PTT dot, side dash" } else { b"PTT" }, false);
            }
            (Key::Hash, Short) => app.set.cw_power = (app.set.cw_power + 1) % 3,
            (Key::Side(1), Short | Long) if !app.radio.cw_tx => {
                let h = app.set.hf;
                let (f, m, rest) = h.side1_vfo(h.next_band(e.press == Short), app.set.region);
                hf::tune_vfo(app, f, Some(m), Some(rest));
            }
            (Key::Exit, Short) if app.radio.cw_tx || app.radio.cw.sending != 0 => stop(app),
            (Key::Exit, Short) => app.back(),
            _ => {}
        }
    }

    fn knob(self, app: &mut App, d: i32, _: &impl ChannelStore) {
        // 10 Hz a click: a carrier is tuned to within the filter
        tune(app, d);
    }

    /// The key's own path ([`on_ptt`]).
    fn ptt(self, _: &mut App, _: bool) {}

    fn tick(self, app: &mut App, live: &LiveAll) {
        hf::patch_wait(app, live);
        let on = live.tx.keyed;
        if app.radio.cw_tx && !on {
            app.radio.cw.sending = 0; // the over is finished
        }
        if live.tx.refusals != app.radio.cw_refusals {
            // refused by the Radio task: the reason, once
            if app.radio.cw.sending != 0 || app.radio.cw.asked || app.radio.cw_tx {
                app.radio.cw.sending = 0;
                match live.tx.refused {
                    // one frequency for both here: only the relay's guard can say this (SAFE-22)
                    Some(Refusal::RelayMismatch) => app.show_toast(b"CW", b"relay: wait 1 min", false),
                    Some(r) => transmit::refuse(app, transmit::HF_SLOT, r),
                    None => {}
                }
            }
            app.radio.cw.asked = false;
            app.radio.cw_refusals = live.tx.refusals;
        }
        if on {
            app.radio.cw.asked = false;
        }
        app.radio.cw_tx = on;
    }

    fn render(self, app: &mut App, lcd: &mut impl Panel, cx: &Cx<impl ChannelStore>) {
        layout::draw(app, lcd, cx.live);
    }

    fn hints(self, app: &App) -> Hints {
        if app.radio.cw_tx || app.radio.cw.sending != 0 {
            hints!("BACK" "Stop")
        } else {
            hints!("Knob" "Tune", LR "WPM", "PTT" "Key")
        }
    }
}
