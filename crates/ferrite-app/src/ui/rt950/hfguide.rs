//! The station guide's drawing: a heading, then five stations of two lines each: the frequency (kHz) large with the
//! language and how long it stays on, and the name under it.

use crate::screens::cw::layout_cw as cw;
use crate::screens::hfguide::*;
use crate::App;
use ferrite_core::msg::LiveAll;
use ferrite_ui::assets::*;
use ferrite_ui::fonts::{HINT_H, SBAR_H};
use ferrite_ui::gfx::*;
use ferrite_ui::panel::Panel;
use ferrite_ui::text::Buf;
use ufmt::uwrite;

const LIST_Y: i32 = SBAR_H + 23;
const ROW_H: i32 = (320 - HINT_H - LIST_Y) / ROWS as i32;

pub(crate) fn draw(app: &mut App, lcd: &mut impl Panel, live: &LiveAll) {
    app.page(lcd, false);
    let loading = cw::loading(live);
    let h = heading(app);
    if app.dirty(R_TOP, Mix::new().h(&h).h(&loading).get()) {
        lcd.fill(0, SBAR_H, 240, LIST_Y - SBAR_H, BG);
        let mut b = Buf::<20>::new();
        match loading {
            Some(p) => {
                let _ = uwrite!(b, "SSB patch {}%", p);
            }
            None => b.set(h),
        }
        lcd.text4(8, SBAR_H + 16, b.as_bytes(), &UI_15B, SUB, BG);
        lcd.fill(0, LIST_Y - 1, 240, 1, LINE);
    }
    let g = app.radio.guide;
    let hf = (app.set.hf.freq, app.set.hf.mode);
    for i in 0..ROWS {
        let here = g.rows[..g.n as usize].get(i).copied();
        if app.dirty(R_ROW + i, Mix::new().h(&here).h(&(i == g.sel as usize)).h(&hf).h(&g.all).h(&app.set.tz).h(&h).get()) {
            station(lcd, LIST_Y + ROW_H * i as i32, row(app, i), i == g.sel as usize);
        }
    }
}

fn station(lcd: &mut dyn Panel, y: i32, r: Option<Row>, sel: bool) {
    // the one chosen as the lists show it, dark on the accent
    let on = sel && r.is_some();
    let (bg, ink, second) = if on { (BLUE, BLUE_FG, BLUE_FG) } else { (BG, TEXT, BLUE) };
    lcd.fill(0, y, 240, ROW_H, bg);
    let Some(r) = r else { return };
    // the station tuned in green, with a bar at its edge (a shape too, not the colour alone)
    let c = if r.tuned && !on { GREEN } else { ink };
    if r.tuned {
        lcd.fill(0, y + 2, 4, ROW_H - 4, GREEN);
    }
    let (a, b) = (y + 21, y + ROW_H - 7);
    lcd.text4(8, a, r.freq.as_bytes(), &UI_20B, c, bg);
    let x = 12 + text4_width(r.freq.as_bytes(), &UI_20B);
    let right = 234 - text4_width(r.time.as_bytes(), &UI_15B);
    lcd.text4(right, a, r.time.as_bytes(), &UI_15B, ink, bg);
    if x + text4_width(r.language.as_bytes(), &UI_15B) + 6 <= right {
        lcd.text4(x, a, r.language.as_bytes(), &UI_15B, second, bg);
    }
    let name = r.name.as_bytes();
    let n = (0..=name.len()).rev().find(|&n| text4_width(&name[..n], &UI_15B) <= 226).unwrap_or(0);
    lcd.text4(8, b, &name[..n], &UI_15B, ink, bg);
}
