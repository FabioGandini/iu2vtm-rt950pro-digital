//! The RTTY screen's drawing: the frequency and the sideband, what the receiver is doing, and the text in the largest
//! font there is.

use crate::screens::cw::layout_cw as cw;
use crate::screens::hf;
use crate::screens::rtty::*;
use crate::App;
use ferrite_core::msg::LiveAll;
use ferrite_ui::assets::*;
use ferrite_ui::fonts::{HINT_H, SBAR_H};
use ferrite_ui::gfx::*;
use ferrite_ui::panel::Panel;

const LINE_TOP: i32 = SBAR_H + 27;
const LINE_Y: i32 = LINE_TOP + 16;
const TEXT_Y: i32 = LINE_TOP + 24;
const LINES: usize = ((320 - HINT_H - TEXT_Y) / cw::TEXT_H) as usize;

pub(crate) fn draw(app: &mut App, lcd: &mut impl Panel, live: &LiveAll) {
    app.page(lcd, false);
    let loading = cw::loading(live);
    let u = app.radio.rtty;
    if app.dirty(R_TOP, Mix::new().h(&app.set.hf.freq).h(&loading).h(&app.set.hf.mode).get()) {
        cw::head(lcd, app.set.hf.freq, loading, (if app.set.hf.mode == hf::USB { b"USB" } else { b"LSB" }, BLUE));
    }
    let (state, ok) = u.state();
    let l = u.line();
    if app.dirty(R_NOTE, Mix::new().h(&state).h(&l.as_bytes()).get()) {
        lcd.fill(0, LINE_TOP, 240, TEXT_Y - 1 - LINE_TOP, BG);
        lcd.fill(0, TEXT_Y - 1, 240, 1, LINE);
        lcd.text4(8, LINE_Y, l.as_bytes(), &UI_15B, TEXT, BG);
        lcd.text4(232 - text4_width(state, &UI_15B), LINE_Y, state, &UI_15B, if ok { GREEN } else { AMBER }, BG);
    }
    if app.dirty(R_LINE, Mix::new().h(&u.ver).get()) {
        cw::text::<LINES>(lcd, TEXT_Y, &app.radio.cw.text[..u.n as usize]);
    }
}
