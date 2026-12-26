//! FT8 monitor, `ft8d`-aligned QSO control, and settings page (MENU 0 3 9).
//!
//! - `PTT1` (`PTT_A`): toggle CQ Even/Odd matching the current slot's parity (Auto → RES, 12 repeats).
//! - `PTT2` (`PTT_B`): cycle Auto level (`OFF → RES → FULL → PRE → OFF`).
//! - Short `OK`: select highlighted decoded row to start a manual sticky QSO (`on_user_message`).
//! - Long `OK`: open FT8 settings (`Grid`, `TX offset`, `Hold offset`, `Power`, `Records`).

use super::lists::Cursor;
use super::shared::*;
use super::text::TextFor;
use super::{Cx, Hints, View};
use crate::chan::ChannelStore;
use crate::hints;
use crate::ft8;
use crate::keys::{KeyEvent, Press};
use crate::{App, Screen};
use ferrite_core::ft8qso::{TX_DELTA_MAX_HZ, TX_DELTA_MIN_HZ};
use ferrite_core::keys::{Key, PTT_A, PTT_B};
use ferrite_core::msg::{Ft8Mode, RadioCmd};
use ferrite_ui::panel::Panel;
use ferrite_ui::text::Buf;

/// Rows of the decoded list a page shows.
pub(crate) const ROWS: u16 = 7;

pub(crate) const OPT_ROWS: [(&str, &str); 5] = [
    ("Grid", "Your square. Empty: GPS."),
    ("TX offset", "Audio tone, 100-2600 Hz."),
    ("Hold offset", "Off: the caller's tone."),
    ("Power", "Sends from 18 MHz up."),
    ("Records", "The contacts saved."),
];

/// TX-9 names for [`crate::settings::Settings::ft8_power`].
pub(crate) const POWER_NAMES: [&str; 3] = ["Low", "Mid", "High"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Ft8 {
    /// Index into [`ft8::BANDS`]. 20 m until ◀▶ moves it.
    pub band: u8,
    pub mode: Ft8Mode,
    pub lsb: bool,
    /// Index into [`ft8::windows`] for the current mode.
    pub win: u8,
    pub seq: u8,
    /// Last UTC slot (`unix / 15`) the screen has seen.
    pub slot: u32,
    /// `slot` has been recorded, so the next change is a boundary.
    pub primed: bool,
    /// An FT8 frame was launched in `slot` and has not yet finished or been cancelled.
    pub tx: bool,
    /// `0` = live monitor; `1..=5` = FT8 settings page row (fills the struct's alignment pad: 16 B total).
    pub opt: u8,
    pub cur: Cursor,
}

impl Ft8 {
    pub const fn new() -> Self {
        Self {
            band: ft8::BAND_DEFAULT,
            mode: Ft8Mode::Stream,
            lsb: false,
            win: ft8::WIDE_DEFAULT,
            seq: 1,
            slot: 0,
            primed: false,
            tx: false,
            opt: 0,
            cur: Cursor { sel: 0, top: 0 },
        }
    }
}

/// Refused while transmitting or repeating. A running scan stops so it cannot walk the receiver off the dial.
pub fn open(app: &mut App) -> Screen {
    if app.radio.keyed.is_some() || app.radio.mode == super::activity::Mode::Xb {
        app.show_toast(b"FT8", if app.radio.keyed.is_some() { b"not keyed" } else { b"stop repeater first" }, false);
        return app.screen;
    }
    stop_scans(app);
    Screen::Ft8(Ft8::new())
}

fn stop_scans(app: &mut App) {
    for s in 0..crate::SLOTS as u8 {
        if app.scan_mask & 1 << s != 0 {
            app.out.push(RadioCmd::Scan { slot: s, on: false });
            app.scan_mask &= !(1 << s);
        }
    }
}

/// Retune FT8 receive to the screen's dial and sideband when FT8 mode is running.
pub(crate) fn send_rx(app: &mut App) {
    if app.radio.mode != super::activity::Mode::Ft8 {
        return;
    }
    let Some(s) = ft8::view(app) else { return };
    let (freq, _) = ft8::dial(&s);
    app.out.push(RadioCmd::Ft8Rx { freq, lsb: s.lsb });
    app.radio.lease_at = app.now;
}

fn put(app: &mut App, s: Ft8) {
    app.screen = Screen::Ft8(s);
}

/// `PTT1` (`PTT_A`) toggles CQ Even/Odd for the current slot parity; `PTT2` (`PTT_B`) cycles Auto `OFF/RES/FULL/PRE`.
pub(crate) fn on_ptt(s: Ft8, app: &mut App, ptt: u8, down: bool, data: &dyn crate::data::Data) {
    if !down || s.opt != 0 || app.qmenu.is_some() || app.remote_tx_refused() {
        return;
    }
    match ptt {
        PTT_A => ft8::on_ptt_a(s, app, data),
        PTT_B => ft8::on_ptt_b(app, data),
        _ => {}
    }
}

fn on_key(s: Ft8, app: &mut App, e: KeyEvent, st: &impl ChannelStore) {
    use Press::*;
    let data = st.data();
    if s.opt != 0 {
        on_opt_key(s, app, e, st);
        return;
    }
    match (e.key, e.press) {
        (Key::Up | Key::Down, Short | Repeat) => on_knob(s, app, if e.key == Key::Up { -1 } else { 1 }, data),
        (Key::Left | Key::Right, Short | Repeat) => {
            if s.tx {
                app.out.push(RadioCmd::Ft8Tx { elapsed_ms: 0, audio_hz: 0, power: 0 });
            }
            if let Some(live) = data.ft8() {
                live.cancel_all();
            }
            let d = if e.key == Key::Left { -1 } else { 1 };
            let band = (s.band as i32 + d).rem_euclid(ft8::BANDS.len() as i32) as u8;
            // Every band starts on USB. The decoder slot resets with the dial.
            put(app, Ft8 { band, lsb: false, tx: false, ..s });
            ft8::bump_seq(app, data);
            ft8::retitle(app, data);
            send_rx(app);
        }
        (Key::Menu, Short) => {
            ft8::on_click_row(s, app, data);
        }
        // FT8 or FT4: each has its own dial on the band, and its own periods
        (Key::Hash, Short) => {
            if s.tx {
                app.out.push(RadioCmd::Ft8Tx { elapsed_ms: 0, audio_hz: 0, power: 0 });
            }
            if let Some(live) = data.ft8() {
                live.cancel_all();
            }
            let mode = if s.mode == Ft8Mode::Ft4 { Ft8Mode::Stream } else { Ft8Mode::Ft4 };
            put(app, Ft8 { mode, tx: false, primed: false, ..s });
            ft8::bump_seq(app, data);
            ft8::retitle(app, data);
            send_rx(app);
        }
        // FT8's decoder: the whole band as it comes, or a part of it searched deeper
        (Key::Digit(1), Short) if s.mode != Ft8Mode::Ft4 => {
            let mode = match s.mode {
                Ft8Mode::Stream => Ft8Mode::Wide,
                Ft8Mode::Wide => Ft8Mode::Zoom,
                _ => Ft8Mode::Stream,
            };
            let win = match mode {
                Ft8Mode::Stream => s.win,
                other => ft8::window_default(other),
            };
            put(app, Ft8 { mode, win, ..s });
            ft8::bump_seq(app, data);
        }
        (Key::Star, Short) => {
            if matches!(s.mode, Ft8Mode::Stream | Ft8Mode::Ft4) {
                app.show_toast(b"FT8", b"Full band", false);
            } else {
                let n = ft8::windows(s.mode).len() as u8;
                let win = (s.win + 1) % n;
                put(app, Ft8 { win, ..s });
                ft8::bump_seq(app, data);
            }
        }
        (Key::Star, Long) => {
            put(app, Ft8 { lsb: !s.lsb, ..s });
            ft8::bump_seq(app, data);
            send_rx(app);
        }
        (Key::Digit(0), Short) => {
            if let Some(live) = data.ft8() {
                live.clear();
                if !s.tx {
                    live.cancel_all();
                }
            }
            put(app, Ft8 { cur: Cursor::default(), ..s });
            ft8::bump_seq(app, data);
        }
        (Key::Exit, Short) => {
            if s.tx {
                app.out.push(RadioCmd::Ft8Tx { elapsed_ms: 0, audio_hz: 0, power: 0 });
                if let Some(live) = data.ft8() {
                    live.cancel_all();
                }
                put(app, Ft8 { tx: false, ..s });
                ft8::bump_seq(app, data);
            } else if data.ft8().is_some_and(|l| l.has_pending_or_target()) {
                if let Some(live) = data.ft8() {
                    live.cancel_all();
                }
                app.show_toast(b"FT8", b"Stopped", false);
            } else {
                app.back();
            }
        }
        _ => {}
    }
}

fn on_opt_key(s: Ft8, app: &mut App, e: KeyEvent, st: &impl ChannelStore) {
    use Press::*;
    let n = OPT_ROWS.len() as u8;
    match (e.key, e.press) {
        (Key::Up, Short | Repeat) => put(app, Ft8 { opt: if s.opt > 1 { s.opt - 1 } else { n }, ..s }),
        (Key::Down, Short | Repeat) => put(app, Ft8 { opt: if s.opt < n { s.opt + 1 } else { 1 }, ..s }),
        (Key::Left | Key::Right, Short | Repeat) => {
            opt_step(app, s.opt, if e.key == Key::Right { 1 } else { -1 });
        }
        (Key::Digit(0), Short) => {
            put(app, Ft8 { opt: 0, ..s });
            app.open(super::nav::Dest::Advanced);
        }
        (Key::Digit(d), Short) if d >= 1 && d <= n => put(app, Ft8 { opt: d, ..s }),
        (Key::Hash, Short) => match s.opt {
            1 => {
                app.set.ft8_grid = crate::settings::Text::EMPTY;
                app.show_toast(b"FT8 grid", b"Auto (GPS)", false);
            }
            2 => app.set.ft8_tx_hz = 1500,
            3 => app.set.ft8_hold_tx = false,
            4 => app.set.ft8_power = 0,
            _ => {}
        },
        (Key::Menu, Short) => match s.opt {
            1 => {
                app.text = TextFor::GridFt8.current(app, st);
                app.open_screen(Screen::Text(super::text::Text::new(TextFor::GridFt8)));
            }
            2 => opt_step(app, 2, 1),
            3 => app.set.ft8_hold_tx = !app.set.ft8_hold_tx,
            4 => opt_step(app, 4, 1),
            5 => {
                let next = super::ft8_rec::open(app);
                app.open_screen(next);
            }
            _ => {}
        },
        (Key::Exit, Short) => put(app, Ft8 { opt: 0, ..s }),
        _ => {}
    }
}

fn opt_step(app: &mut App, row: u8, d: i32) {
    match row {
        2 => {
            let v = (i32::from(app.set.ft8_tx_hz) + d * 50).clamp(i32::from(TX_DELTA_MIN_HZ), i32::from(TX_DELTA_MAX_HZ));
            app.set.ft8_tx_hz = v as u16;
        }
        3 => app.set.ft8_hold_tx = !app.set.ft8_hold_tx,
        4 => {
            let n = POWER_NAMES.len() as i32;
            app.set.ft8_power = (i32::from(app.set.ft8_power.min(2)) + d).rem_euclid(n) as u8;
        }
        _ => {}
    }
}

fn on_knob(s: Ft8, app: &mut App, d: i32, data: &dyn crate::data::Data) {
    if s.opt != 0 {
        let n = OPT_ROWS.len() as i32;
        let next = ((s.opt as i32 - 1 + d).rem_euclid(n) + 1) as u8;
        put(app, Ft8 { opt: next, ..s });
        return;
    }
    let n = data.ft8().map_or(0, |l| l.len());
    if n == 0 {
        return;
    }
    let cur = s.cur.step(d, n, ROWS, &|_| true);
    put(app, Ft8 { cur, ..s });
}

// The drawing, one file per UI (ui/UI-LAYERS.md). Its contract: `draw` (the monitor, and with `opt` the settings page).
super::layout!("ft8");

impl View for Ft8 {
    fn name(self) -> &'static str {
        "FT8"
    }

    fn title(self, _: &App, b: &mut Buf<10>) {
        b.set(b"FT8");
    }

    fn own_arrows(self) -> bool {
        true
    }

    /// MENU-25: hold OK opens FT8 settings (`opt = 1`) unless transmitting.
    fn options(self, app: &mut App) -> bool {
        if self.opt != 0 {
            return true;
        }
        if self.tx {
            app.show_toast(b"FT8", b"In progress", false);
            return true;
        }
        put(app, Ft8 { opt: 1, ..self });
        true
    }

    fn key(self, app: &mut App, e: KeyEvent, st: &impl ChannelStore) {
        on_key(self, app, e, st);
    }

    fn knob(self, app: &mut App, d: i32, st: &impl ChannelStore) {
        on_knob(self, app, d, st.data());
    }

    fn ptt(self, _app: &mut App, _down: bool) {}

    fn render(self, app: &mut App, lcd: &mut impl Panel, cx: &Cx<impl ChannelStore>) {
        layout::draw(self, app, lcd, cx.live, cx.store.data());
    }

    fn hints(self, _: &App) -> Hints {
        if self.opt != 0 {
            hints!("OK" "Edit", "#" "Reset", "BACK" "Close")
        } else {
            hints!(LR "Band", "OK" "Reply", "#" "FT8/FT4")
        }
    }
}
