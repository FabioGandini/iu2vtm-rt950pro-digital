//! Persistent FT8 QSO records screen: newest-first list and 9-field detail view.

use super::lists::Cursor;
use super::shared::*;
use super::{Cx, Hints, View};
use crate::chan::ChannelStore;
use crate::hints;
use crate::keys::{KeyEvent, Press};
use crate::{App, Screen};
use ferrite_core::ft8qso::{band_id, NO_RST};
use ferrite_core::keys::Key;
use ferrite_ui::panel::Panel;
use ferrite_ui::text::Buf;
use ufmt::uwrite;

pub(crate) const ROWS: u16 = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Ft8Records {
    pub cur: Cursor,
    pub detail: bool,
}

impl Ft8Records {
    pub const fn new() -> Self {
        Self { cur: Cursor { sel: 0, top: 0 }, detail: false }
    }
}

pub fn open(_app: &mut App) -> Screen {
    Screen::Ft8Records(Ft8Records::new())
}

fn put(app: &mut App, s: Ft8Records) {
    app.screen = Screen::Ft8Records(s);
}

pub(crate) fn stage_label(stage: u8) -> &'static str {
    match stage {
        1 => "TX1 CQ",
        2 => "TX2 Grid",
        3 => "TX3 Report",
        4 => "TX4 R-report",
        5 => "TX5 RR73",
        6 => "TX6 73",
        _ => "?",
    }
}

pub(crate) fn band_name(freq: u32) -> &'static str {
    match band_id(freq) {
        160 => "160m",
        80 => "80m",
        60 => "60m",
        40 => "40m",
        30 => "30m",
        20 => "20m",
        17 => "17m",
        15 => "15m",
        12 => "12m",
        10 => "10m",
        6 => "6m",
        2 => "2m",
        125 => "1.25m",
        70 => "70cm",
        _ => "",
    }
}

/// Format Unix UTC seconds into `YYYY-MM-DD HH:MM:SS` (Howard Hinnant's integer civil algorithm).
pub(crate) fn fmt_utc(sec: u32, out: &mut Buf<24>) {
    out.clear();
    let days = (sec / 86_400) as i64 + 719_468;
    let era = if days >= 0 { days } else { days - 146_096 } / 146_097;
    let doe = (days - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = (y + i64::from(m <= 2)) as u32;
    let tod = sec % 86_400;
    let hh = tod / 3_600;
    let mm = (tod % 3_600) / 60;
    let ss = tod % 60;
    let _ = uwrite!(
        out,
        "{}-{}{}-{}{} {}{}:{}{}:{}{}",
        y,
        m / 10,
        m % 10,
        d / 10,
        d % 10,
        hh / 10,
        hh % 10,
        mm / 10,
        mm % 10,
        ss / 10,
        ss % 10
    );
}

pub(crate) fn fmt_short_utc(sec: u32, out: &mut Buf<16>) {
    let mut full = Buf::<24>::new();
    fmt_utc(sec, &mut full);
    out.clear();
    // "YYYY-MM-DD HH:MM:SS" -> "MM-DD HH:MM"
    let b = full.as_bytes();
    if b.len() >= 16 {
        out.push(&b[5..16]);
    }
}

pub(crate) fn fmt_rst(v: i8, out: &mut Buf<12>) {
    out.clear();
    if v == NO_RST {
        out.set(b"--");
        return;
    }
    out.push(if v < 0 { b"-" } else { b"+" });
    let a = v.unsigned_abs();
    if a < 10 {
        out.push(b"0");
    }
    let _ = uwrite!(out, "{}", a);
}

pub(crate) fn fmt_grid(g: [u8; 4], out: &mut Buf<8>) {
    out.clear();
    if g == [0; 4] {
        out.set(b"--");
    } else {
        out.push(&g);
    }
}

fn on_key(s: Ft8Records, app: &mut App, e: KeyEvent, st: &impl ChannelStore) {
    use Press::*;
    let n = st.data().ft8_qsos();
    match (e.key, e.press) {
        (Key::Up | Key::Down, Short | Repeat) if !s.detail => {
            on_knob(s, app, if e.key == Key::Up { -1 } else { 1 }, st);
        }
        (Key::Left | Key::Right, Short | Repeat) if s.detail && n > 0 => {
            let d = if e.key == Key::Left { -1 } else { 1 };
            let cur = s.cur.step(d, n, ROWS, &|_| true);
            put(app, Ft8Records { cur, ..s });
        }
        (Key::Menu, Short) if !s.detail && n > 0 => {
            put(app, Ft8Records { detail: true, ..s });
        }
        (Key::Exit, Short) => {
            if s.detail {
                put(app, Ft8Records { detail: false, ..s });
            } else {
                app.back();
            }
        }
        _ => {}
    }
}

fn on_knob(s: Ft8Records, app: &mut App, d: i32, st: &impl ChannelStore) {
    let n = st.data().ft8_qsos();
    if n == 0 {
        return;
    }
    let cur = s.cur.step(d, n, ROWS, &|_| true);
    put(app, Ft8Records { cur, ..s });
}

// The drawing, one file per UI (ui/UI-LAYERS.md). Its contract: `draw` (the list and one record).
super::layout!("ft8_rec");

impl View for Ft8Records {
    fn name(self) -> &'static str {
        "FT8 Records"
    }

    fn title(self, _: &App, b: &mut Buf<10>) {
        b.set(b"QSO");
    }

    fn own_arrows(self) -> bool {
        self.detail
    }

    fn key(self, app: &mut App, e: KeyEvent, st: &impl ChannelStore) {
        on_key(self, app, e, st);
    }

    fn knob(self, app: &mut App, d: i32, st: &impl ChannelStore) {
        on_knob(self, app, d, st);
    }

    fn ptt(self, _app: &mut App, _down: bool) {}

    fn render(self, app: &mut App, lcd: &mut impl Panel, cx: &Cx<impl ChannelStore>) {
        layout::draw(self, app, lcd, cx.store);
    }

    fn hints(self, _: &App) -> Hints {
        if self.detail {
            hints!(LR "Prev/Next", "BACK" "List")
        } else {
            hints!("OK" "Detail", "BACK" "Settings")
        }
    }
}
