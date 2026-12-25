//! The HF station guide: the broadcast and utility stations on the air now, by frequency, from the season's schedules
//! ([`ferrite_core::hf_stations`]: EiBi's, in Dipole's catalogue). The idea and the data are Dipole's (Mariano Dupont);
//! this screen is our own, two large lines a station.
//!
//! Keys: ▲▼ and the knob choose, OK tunes it (the list stays), ◀▶ the next broadcast band, \* everything in the
//! schedules or only what is on the air, BACK to HF mode.

use super::hf;
use super::shared::*;
use super::{Cx, Hints, View};
use crate::chan::ChannelStore;
use crate::hints;
use crate::keys::{KeyEvent, Press};
use crate::{App, Screen};
use ferrite_core::freq::Freq10;
use ferrite_core::hf_stations::Catalogue;
use ferrite_core::keys::Key;
use ferrite_core::msg::LiveAll;
use ferrite_ui::panel::Panel;
use ferrite_ui::text::{Buf, Zero};
use ufmt::uwrite;

/// Stations a page.
pub(crate) const ROWS: usize = 5;
/// The broadcast bands' starts, 10 Hz units (120 to 11 m).
const BANDS: [Freq10; 14] = [
    230_000, 320_000, 390_000, 475_000, 590_000, 720_000, 940_000, 1_160_000, 1_357_000, 1_510_000, 1_748_000, 1_890_000, 2_145_000,
    2_560_000,
];

/// The page shown: its rows in the catalogue, the one chosen, and the minute it was made in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Page {
    pub rows: [u16; ROWS],
    pub n: u8,
    pub sel: u8,
    pub all: bool,
    minute: u32,
}

impl Page {
    pub const NEW: Page = Page { rows: [0; ROWS], n: 0, sel: 0, all: false, minute: 0 };
}

/// One station as shown.
pub(crate) struct Row {
    pub freq: Buf<12>,
    pub name: Buf<48>,
    pub language: Buf<12>,
    pub time: Buf<16>,
    pub tuned: bool,
}

/// What the page can show: the time when it can say what is on the air, else None (no clock, or another season: every
/// station is listed then).
fn on_air(app: &App, c: Catalogue) -> Option<u32> {
    app.sat_now().filter(|t| (c.begin..c.end).contains(t))
}

pub(crate) fn heading(app: &App) -> &'static [u8] {
    match Catalogue::open() {
        None => b"No schedules",
        Some(_) if app.radio.guide.all => b"All stations",
        Some(c) => match (on_air(app, c), app.sat_now()) {
            (Some(_), _) => b"On the air now",
            (None, None) => b"All: no clock yet",
            (None, _) => b"All: old schedules",
        },
    }
}

/// The first row from `i` on (or back from it) that the page may show.
fn seek(c: Catalogue, utc: Option<u32>, mut i: i32, dir: i32) -> Option<u16> {
    let minute = utc.map(|t| (t % 86_400 / 60) as u16);
    while (0..c.count as i32).contains(&i) {
        let r = i as u16;
        // the hours first: one read, and most rows end there
        let near = minute.is_none_or(|m| c.window(r).is_some_and(|(s, e)| if s < e { (s..e).contains(&m) } else { m >= s || m < e }));
        if near && (utc.is_none() || c.entry(r).is_some_and(|e| c.scheduled(e, utc) == Some(true))) {
            return Some(r);
        }
        i += dir;
    }
    None
}

/// The page from row `top` on, the first chosen; one short of rows starts earlier.
fn fill(app: &mut App, top: u16) {
    let minute = app.sat_now().map_or(0, |t| t / 60);
    let Some(c) = Catalogue::open() else {
        app.radio.guide = Page { all: app.radio.guide.all, minute, ..Page::NEW };
        return;
    };
    let utc = if app.radio.guide.all { None } else { on_air(app, c) };
    let mut g = Page { all: app.radio.guide.all, minute, ..Page::NEW };
    let mut i = top as i32;
    while let Some(r) = seek(c, utc, i, 1).filter(|_| (g.n as usize) < ROWS) {
        g.rows[g.n as usize] = r;
        g.n += 1;
        i = r as i32 + 1;
    }
    let mut i = if g.n > 0 { g.rows[0] as i32 } else { top as i32 } - 1;
    while let Some(r) = seek(c, utc, i, -1).filter(|_| (g.n as usize) < ROWS) {
        g.rows.copy_within(..ROWS - 1, 1);
        g.rows[0] = r;
        (g.n, g.sel) = (g.n + 1, g.sel + 1);
        i = r as i32 - 1;
    }
    g.sel = g.sel.min(g.n.saturating_sub(1));
    app.radio.guide = g;
}

fn step(app: &mut App, d: i32) {
    for _ in 0..d.unsigned_abs().min(20) {
        let g = app.radio.guide;
        let to = g.sel as i32 + d.signum();
        if (0..g.n as i32).contains(&to) {
            app.radio.guide.sel = to as u8;
            continue;
        }
        let Some(c) = Catalogue::open().filter(|_| g.n > 0) else { return };
        let utc = if g.all { None } else { on_air(app, c) };
        let g = &mut app.radio.guide;
        if d > 0 {
            let last = g.n as usize - 1;
            let Some(r) = seek(c, utc, g.rows[last] as i32 + 1, 1) else { return };
            g.rows.copy_within(1.., 0);
            g.rows[last] = r;
        } else {
            let Some(r) = seek(c, utc, g.rows[0] as i32 - 1, -1) else { return };
            g.rows.copy_within(..ROWS - 1, 1);
            g.rows[0] = r;
        }
    }
}

/// A UTC minute of the day as the local time.
fn local(m: u16, tz: u8, b: &mut Buf<16>) {
    let m = crate::gpsdata::local_clock(m as u32 % 1440 * 60, tz).0;
    let _ = uwrite!(b, "{}:{}", Zero((m / 60) as u32, 2), Zero((m % 60) as u32, 2));
}

/// Row `i` of the page, as text.
pub(crate) fn row(app: &App, i: usize) -> Option<Row> {
    let c = Catalogue::open()?;
    let g = &app.radio.guide;
    let e = c.entry(*g.rows[..g.n as usize].get(i)?)?;
    fn text<const N: usize>(c: Catalogue, table: usize, id: u16) -> Buf<N> {
        let mut b = [0; N];
        let n = c.text(table, id, &mut b);
        Buf::from(&b[..n])
    }
    let mut freq = Buf::new();
    let _ = uwrite!(freq, "{}", e.freq / 100);
    if e.freq % 100 != 0 {
        let _ = uwrite!(freq, ".{}", e.freq % 100 / 10);
    }
    let mut time = Buf::new();
    if e.start == e.end % 1440 {
        time.push(b"24 h");
    } else {
        if g.all || on_air(app, c).is_none() {
            local(e.start, app.set.tz, &mut time);
            time.push(b"-");
        } else {
            time.push(b"to ");
        }
        local(e.end, app.set.tz, &mut time);
    }
    let code: Buf<12> = text(c, 1, e.language);
    // (two languages: the first)
    let first = code.as_bytes().split(|&c| c == b',').next().unwrap_or(b"");
    let language: &[u8] = match first {
        b"E" => b"English",
        b"I" => b"Italian",
        b"S" => b"Spanish",
        b"P" => b"Portug.",
        b"F" => b"French",
        b"D" => b"German",
        b"M" => b"Chinese",
        b"R" => b"Russian",
        b"A" => b"Arabic",
        b"J" => b"Japan.",
        b"K" => b"Korean",
        b"RO" => b"Roman.",
        b"TU" => b"Turkish",
        b"-CW" => b"CW",
        _ => match c.mode(e) {
            hf::USB => b"USB",
            hf::LSB => b"LSB",
            hf::CW => b"CW",
            _ => b"",
        },
    };
    let (f, m) = (app.set.hf.freq, app.set.hf.mode);
    Some(Row { freq, name: text(c, 0, e.name), language: Buf::from(language), time, tuned: e.freq == f && c.mode(e) == m })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Stations;

/// From HF mode: the page starts at its frequency.
pub(crate) fn open(app: &mut App) {
    let f = app.set.hf.freq;
    fill(app, Catalogue::open().map_or(0, |c| c.nearest(f)));
    app.open_screen(Screen::Stations(Stations));
}

// The drawing, one file per UI (ui/UI-LAYERS.md). Its contract: `draw`.
super::layout!("hfguide");

impl View for Stations {
    fn name(self) -> &'static str {
        "HF stations"
    }

    fn title(self, _: &App, b: &mut Buf<10>) {
        b.set(b"HF");
    }

    fn own_arrows(self) -> bool {
        true
    }

    fn key(self, app: &mut App, e: KeyEvent, _: &impl ChannelStore) {
        use Press::*;
        let g = app.radio.guide;
        let chosen = Catalogue::open().filter(|_| g.n > 0).and_then(|c| Some((c, c.entry(g.rows[g.sel as usize])?)));
        match (e.key, e.press) {
            (Key::Up | Key::Down, Short | Repeat) => step(app, if e.key == Key::Up { -1 } else { 1 }),
            (Key::Left | Key::Right, Short | Repeat) => {
                let Some((c, at)) = chosen else { return };
                let utc = if g.all { None } else { on_air(app, c) };
                let to = if e.key == Key::Right {
                    BANDS.iter().find(|&&b| b > at.freq)
                } else {
                    // back to this band's start, then to the one before
                    BANDS.iter().rev().find(|&&b| b <= at.freq && seek(c, utc, c.nearest(b) as i32, 1).is_some_and(|r| r < g.rows[0]))
                };
                fill(app, to.map_or(if e.key == Key::Right { c.count - 1 } else { 0 }, |&b| c.nearest(b)));
            }
            (Key::Menu, Short) => {
                if let Some((c, at)) = chosen {
                    hf::tune_recent(app, at.freq, c.mode(at));
                }
            }
            (Key::Star, Short) => {
                app.radio.guide.all = !g.all;
                fill(app, if g.n > 0 { g.rows[g.sel as usize] } else { 0 });
            }
            (Key::Exit, Short) => app.back(),
            _ => {}
        }
    }

    fn knob(self, app: &mut App, d: i32, _: &impl ChannelStore) {
        step(app, d);
    }

    fn ptt(self, app: &mut App, down: bool) {
        if down {
            app.show_toast(b"Station guide", b"receive only", false);
        }
    }

    fn tick(self, app: &mut App, live: &LiveAll) {
        hf::patch_wait(app, live);
        // what is on the air changes with the minute: the page again, from the same row, the same one chosen
        let g = app.radio.guide;
        if app.sat_now().map_or(0, |t| t / 60) != g.minute {
            let chosen = g.rows[g.sel as usize];
            fill(app, g.rows[0]);
            let n = app.radio.guide.n as usize;
            let at = app.radio.guide.rows[..n].iter().position(|&r| r >= chosen).unwrap_or(n.saturating_sub(1));
            app.radio.guide.sel = at as u8;
        }
    }

    fn render(self, app: &mut App, lcd: &mut impl Panel, cx: &Cx<impl ChannelStore>) {
        layout::draw(app, lcd, cx.live);
    }

    fn hints(self, app: &App) -> Hints {
        if app.radio.guide.all {
            hints!("OK" "Tune", LR "Band", "*" "On air")
        } else {
            hints!("OK" "Tune", LR "Band", "*" "All")
        }
    }
}
