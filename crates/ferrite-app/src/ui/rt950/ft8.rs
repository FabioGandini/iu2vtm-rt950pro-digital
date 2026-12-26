//! The FT8 and FT4 screen's drawing: the monitor (dial, period bar, waterfall, what was heard, where the chosen
//! station is) and its settings, in the biggest text a line of FT8 has room for. Drawn a row at a time on the panel:
//! no band buffer on the stack while the decoder runs.

use crate::ft8::{self, Heard, Item};
use crate::screens::ft8::*;
use crate::screens::lists::mhz_text;
use crate::App;
use ferrite_core::country;
use ferrite_core::ft8qso::{parse_rx_text, AutoLevel};
use ferrite_core::msg::{Ft8Mode, LiveAll};
use ferrite_core::sat::look::point16;
use ferrite_ui::assets::*;
use ferrite_ui::fonts::{HINT_H, SBAR_H};
use ferrite_ui::gfx::*;
use ferrite_ui::panel::Panel;
use ferrite_ui::text::Buf;
use ferrite_ui::widgets::fit;
use ufmt::uwrite;

/// The head's baseline, under the status bar.
const HEAD_Y: i32 = 28 + SBAR_H / 2;
/// The head is above the period bar (y 45-48), the waterfall (scrolled by the panel) under it.
const WF_Y: i32 = 48;
const WF_H: i32 = 32;
const LIST_Y: i32 = 80;
const ROW_H: i32 = 27;
/// Under the list, to the hint bar: where the chosen station is.
const WHERE_Y: i32 = LIST_Y + ROWS as i32 * ROW_H;
/// A settings row's.
const OPT_H: i32 = 34;

pub(crate) fn draw(s: Ft8, app: &mut App, lcd: &mut impl Panel, all: &LiveAll, data: &dyn crate::data::Data) {
    // The monitor and its settings are the two pages; moving between the settings' rows doesn't clear.
    app.page(lcd, s.opt != 0);
    if s.opt != 0 {
        return draw_opts(s, app, lcd, data);
    }
    let clock = app.sat_now().is_some();
    let (sec, ms) = ft8::utc_clock(app, data);
    let proto = s.mode.proto();
    // fifteen steps to a period in every mode
    let step = if clock { (proto.at(sec, ms).1 * 15 / proto.slot_ms) as u8 } else { 0 };
    let tx = s.tx || ft8::tx_live(all);
    let live = data.ft8();
    let (n, ver) = live.map_or((0, 0), |l| (l.len(), l.version()));
    let patch = ft8::patch_pct(all);
    if app.dirty(R_TOP, Mix::new().h(&s.band).h(&(s.mode as u8)).h(&s.lsb).h(&s.win).h(&patch).h(&tx).h(&ver).get()) {
        draw_head(lcd, s, patch, live, tx);
    }
    if app.dirty(R_NOTE, Mix::new().h(&step).h(&tx).get()) {
        let w = i32::from(step) * 16;
        lcd.fill(0, 45, w, 3, if tx { RED } else { GREEN });
        lcd.fill(w, 45, 240 - w, 3, LINE);
    }
    if app.dirty(R_LINE, 1) {
        lcd.fill(0, WF_Y, 240, WF_H, BLACK);
    }
    if app.dirty(R_ROW, Mix::new().h(&s.cur.sel).h(&s.cur.top).h(&n).h(&ver).h(&clock).get()) {
        draw_rows(lcd, s, live, n, clock);
    }
    let me = ft8::effective_grid4(app, data);
    if app.dirty(R_HELP, Mix::new().h(&s.cur.sel).h(&n).h(&ver).h(&me).h(&app.set.units).get()) {
        draw_where(lcd, live.and_then(|l| l.at(s.cur.sel).map(|i| (l, i))), me, app.set.units);
    }
}

/// The chosen station's country, and from the square it gave (in this line or an earlier one) how far and which way.
fn draw_where(lcd: &mut dyn Panel, at: Option<(&ft8::Ft8Live, Item)>, me: Option<[u8; 4]>, units: u8) {
    lcd.fill(0, WHERE_Y, 240, 320 - HINT_H - WHERE_Y, BG);
    let Some((live, Item::Heard(h))) = at else { return };
    let Some(c) = h.country() else { return };
    let mut way = Buf::<16>::new();
    let call = parse_rx_text(b"", h.text(), 0, 0).call_de;
    if let Some((km, deg)) = me.zip(live.grid_of(call.as_bytes())).and_then(|(a, b)| country::path(&a, &b)) {
        let (d, u) = match units {
            1 => (km * 1000 / 1609, "mi"),
            2 => (km * 1000 / 1852, "nm"),
            _ => (km, "km"),
        };
        // in the station's own square, or yours, there is no way to point
        let _ = if km == 0 { uwrite!(way, "0 {}", u) } else { uwrite!(way, "{} {} {}", d, u, point16(deg)) };
    }
    let rw = text4_width(way.as_bytes(), &UI_15B);
    let room = 224 - if rw == 0 { 0 } else { rw + 8 };
    let font = if text4_width(c.name.as_bytes(), &UI_15B) <= room { &UI_15B } else { &UI_12B };
    lcd.text4(8, WHERE_Y + 21, fit(c.name.as_bytes(), font, room), font, AMBER, BG);
    lcd.text4(232 - rw, WHERE_Y + 21, way.as_bytes(), &UI_15B, TEXT, BG);
}

/// The dial and the band; the mode, or what is about to be sent.
fn draw_head(lcd: &mut dyn Panel, s: Ft8, patch: Option<u8>, live: Option<&ft8::Ft8Live>, tx: bool) {
    lcd.fill(0, SBAR_H, 240, 45 - SBAR_H, BG);
    let mut left = Buf::<28>::new();
    if let Some(pct) = patch {
        let _ = uwrite!(left, "SSB patch {}%", pct);
    } else {
        let (freq, name) = ft8::dial(&s);
        let mut f = Buf::<16>::new();
        mhz_text(freq, &mut f);
        left.push(f.as_bytes());
        left.push(b" ");
        left.push(name.as_bytes());
        if s.lsb {
            left.push(b" L");
        }
    }
    let mut right = Buf::<16>::new();
    let armed = live.is_some_and(|l| l.arm_badge(&mut right));
    if tx {
        right.set(b"TX");
    } else if !armed {
        right.set(s.mode.proto().name.as_bytes());
        match s.mode {
            Ft8Mode::Wide => right.push(b" W"),
            Ft8Mode::Zoom => right.push(b" Z"),
            _ => {}
        }
        if matches!(s.mode, Ft8Mode::Wide | Ft8Mode::Zoom) {
            let _ = uwrite!(right, "{}", ft8::center_hz(s.mode, s.win) / 100);
        }
        if let Some(l) = live.map(|l| l.auto_level()).filter(|&l| l != AutoLevel::Off) {
            right.push(b" ");
            right.push(l.short().as_bytes());
        }
    }
    let c = if tx { RED } else if armed { AMBER } else { BLUE };
    let rw = text4_width(right.as_bytes(), &UI_15B);
    lcd.text4(8, HEAD_Y, fit(left.as_bytes(), &UI_15B, 216 - rw), &UI_15B, TEXT, BG);
    lcd.text4(232 - rw, HEAD_Y, right.as_bytes(), &UI_15B, c, BG);
}

fn draw_rows(lcd: &mut dyn Panel, s: Ft8, live: Option<&ft8::Ft8Live>, n: u16, clock: bool) {
    for row in 0..ROWS {
        let y = LIST_Y + i32::from(row) * ROW_H;
        let i = s.cur.top.saturating_add(row);
        let sel = i == s.cur.sel;
        match live.filter(|_| i < n).and_then(|l| l.at(i)) {
            Some(Item::Heard(h)) => heard(lcd, y, &h, sel),
            Some(Item::Title(t, len)) => line(lcd, y, &t[..len as usize], b"", b"", SUB, BG, sel),
            Some(Item::Tx { text, len, .. }) => line(lcd, y, &text[..len as usize], b"", b"TX", AMBER, BG, sel),
            None if n == 0 && row == 0 => {
                let t: &[u8] = if clock { b"Listening..." } else { b"Waiting for the time" };
                lcd.fill(0, y, 240, ROW_H, BG);
                lcd.text4(8, y + 19, t, &UI_15B, SUB, BG);
            }
            None => lcd.fill(0, y, 240, ROW_H, BG),
        }
    }
}

/// To you on green; a station not worked yet in white, one worked on this band in grey.
fn heard(lcd: &mut dyn Panel, y: i32, h: &Heard, sel: bool) {
    let (fg, bg) = if h.to_me {
        (BLUE_FG, GREEN)
    } else if h.call_worked {
        (SUB, BG)
    } else {
        (TEXT, BG)
    };
    let mut snr = Buf::<8>::new();
    let v = h.snr.clamp(-99, 99);
    let _ = uwrite!(snr, "{}{}", if v < 0 { "-" } else { "+" }, v.unsigned_abs());
    let code = h.country().map_or("", |c| c.code);
    line(lcd, y, h.text(), code.as_bytes(), snr.as_bytes(), fg, bg, sel);
}

/// A row: its text, the country's code where there is room for it, what it ends with, and under the highlight a bar of the row's own colour.
fn line(lcd: &mut dyn Panel, y: i32, text: &[u8], code: &[u8], end: &[u8], fg: u16, bg: u16, sel: bool) {
    let (f, b) = if sel { (BLUE_FG, BLUE) } else { (fg, bg) };
    lcd.fill(0, y, 240, ROW_H - 1, b);
    lcd.fill(0, y + ROW_H - 1, 240, 1, LINE);
    if sel {
        lcd.fill(0, y, 3, ROW_H - 1, if bg == BG { fg } else { bg });
    }
    let ew = if end.is_empty() { 0 } else { text4_width(end, &UI_15B) + 8 };
    let room = 226 - ew;
    // the longest messages (two compound calls) in the smaller text rather than cut
    let font = if text4_width(text, &UI_15B) <= room { &UI_15B } else { &UI_12B };
    lcd.text4(8, y + 19, fit(text, font, room), font, f, b);
    lcd.text4(240 - ew, y + 19, end, &UI_15B, f, b);
    // in a column of its own, left of the widest report
    let x = 232 - text4_width(b"-15", &UI_15B) - 8 - text4_width(code, &UI_15B);
    if !code.is_empty() && 8 + text4_width(text, &UI_15B) + 6 <= x {
        let c = if !sel && fg == TEXT { AMBER } else { f };
        lcd.text4(x, y + 19, code, &UI_15B, c, b);
    }
}

#[inline(never)]
fn draw_opts(s: Ft8, app: &mut App, lcd: &mut dyn Panel, data: &dyn crate::data::Data) {
    let mut vals = [Buf::<16>::new(); OPT_ROWS.len()];
    if !app.set.ft8_grid.is_empty() {
        vals[0].set(app.set.ft8_grid.as_bytes());
    } else if let Some(g) = ft8::effective_grid4(app, data) {
        vals[0].push(b"GPS ");
        vals[0].push(&g);
    } else {
        vals[0].set(b"None");
    }
    let _ = uwrite!(vals[1], "{} Hz", app.set.ft8_tx_hz);
    vals[2].set(if app.set.ft8_hold_tx { b"On" } else { b"Off" });
    vals[3].set(POWER_NAMES[app.set.ft8_power as usize % POWER_NAMES.len()].as_bytes());
    let _ = uwrite!(vals[4], "{}", data.ft8_qsos());
    let row = |lcd: &mut dyn Panel, i: usize, num: u8, name: &[u8], val: &[u8], sel: bool| {
        let y = 23 + OPT_H * i as i32;
        let (fg, sub, bg) = if sel { (BLUE_FG, BLUE_FG, BLUE) } else { (TEXT, SUB, BG) };
        lcd.fill(0, y, 240, OPT_H - 1, bg);
        lcd.fill(0, y + OPT_H - 1, 240, 1, LINE);
        lcd.text4(8, y + 22, &[b'0' + num], &UI_15B, sub, bg);
        lcd.text4(28, y + 22, name, &UI_15B, fg, bg);
        lcd.text4(232 - text4_width(val, &UI_15B), y + 22, val, &UI_15B, sub, bg);
    };
    let at = usize::from(s.opt.saturating_sub(1)) % OPT_ROWS.len();
    for (i, v) in vals.iter().enumerate() {
        if app.dirty(R_ROW + i, Mix::new().h(&(i == at)).h(&v.as_bytes()).get()) {
            row(lcd, i, i as u8 + 1, OPT_ROWS[i].0.as_bytes(), v.as_bytes(), i == at);
        }
    }
    let end = OPT_ROWS.len();
    if app.dirty(R_ROW + end, 1) {
        row(lcd, end, 0, b"Full menu", b">", false);
    }
    if app.dirty(R_HELP, Mix::new().h(&s.opt).get()) {
        let y = 23 + OPT_H * (end as i32 + 1);
        lcd.fill(0, y, 240, 320 - HINT_H - y, BG);
        lcd.text4(8, y + 28, OPT_ROWS[at].1.as_bytes(), &UI_15B, SUB, BG);
    }
}
