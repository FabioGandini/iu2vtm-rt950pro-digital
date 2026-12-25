//! The CW screen's drawing: the frequency, the speeds and the station, what was read in the largest text there is, and
//! the keys' messages as big boxes.

use crate::screens::cw::*;
use crate::App;
use ferrite_core::msg::{LiveAll, ModeLive};
use ferrite_ui::assets::*;
use ferrite_ui::fonts::{HINT_H, SBAR_H};
use ferrite_ui::gfx::*;
use ferrite_ui::panel::Panel;
use ferrite_ui::text::Buf;
use ufmt::uwrite;

/// The head, the second line and the text, each under the one before, from the status bar down.
const HEAD_Y: i32 = SBAR_H + 21;
const LINE_TOP: i32 = SBAR_H + 27;
const LINE_Y: i32 = LINE_TOP + 16;
const TEXT_Y: i32 = LINE_TOP + 23;
pub(crate) const TEXT_H: i32 = 27;
const LINES: usize = 5;
/// The messages' boxes: two rows of three.
const BOX_Y: i32 = TEXT_Y + TEXT_H * LINES as i32 + 3;
const BOX_H: i32 = (320 - HINT_H - BOX_Y - 2) / 2;

pub(crate) fn draw(app: &mut App, lcd: &mut impl Panel, live: &LiveAll) {
    app.page(lcd, false);
    let tx = live.tx.keyed;
    let loading = loading(live);
    let c = app.radio.cw;
    let set = (app.set.cw_wpm, app.set.cw_paddles, app.set.cw_power);
    if app.dirty(R_TOP, Mix::new().h(&app.set.hf.freq).h(&tx).h(&loading).h(&app.set.cw_power).get()) {
        let right = if tx { (&b"TX"[..], RED) } else { (POWER[app.set.cw_power as usize % 3].as_bytes(), SUB) };
        head(lcd, app.set.hf.freq, loading, right);
    }
    if app.dirty(R_NOTE, Mix::new().h(&c.wpm).h(&c.off).h(&set).get()) {
        speeds(lcd, &c, set);
    }
    if app.dirty(R_LINE, Mix::new().h(&c.ver).get()) {
        text::<LINES>(lcd, TEXT_Y, &c.text[..c.n as usize]);
    }
    if app.dirty(R_ROW, Mix::new().h(&c.sending).h(&c.to.as_bytes()).h(&c.off).get()) {
        boxes(lcd, &c);
    }
}

/// The SSB patch on its way in, percent.
pub(crate) fn loading(live: &LiveAll) -> Option<u8> {
    match live.mode {
        ModeLive::Hf { loading, .. } if loading < 100 => Some(loading),
        _ => None,
    }
}

/// The frequency to 10 Hz, or the patch's load, and a word on the right in its colour.
pub(crate) fn head(lcd: &mut dyn Panel, freq: u32, loading: Option<u8>, (r, c): (&[u8], u16)) {
    lcd.fill(0, SBAR_H, 240, LINE_TOP - SBAR_H, BG);
    let mut l = Buf::<20>::new();
    match loading {
        Some(p) => {
            let _ = uwrite!(l, "SSB patch {}%", p);
        }
        None => {
            // to 10 Hz: a carrier is tuned closer than a kHz
            let _ = uwrite!(l, "{}.", freq / 100_000);
            let k = freq % 100_000;
            for d in [10_000, 1_000, 100, 10, 1] {
                l.push(&[b'0' + (k / d % 10) as u8]);
            }
        }
    }
    lcd.text4(8, HEAD_Y, l.as_bytes(), &UI_20B, TEXT, BG);
    lcd.text4(232 - text4_width(r, &UI_15B), HEAD_Y, r, &UI_15B, c, BG);
}

fn speeds(lcd: &mut dyn Panel, c: &CwUi, set: (u8, bool, u8)) {
    lcd.fill(0, LINE_TOP, 240, TEXT_Y - 1 - LINE_TOP, BG);
    lcd.fill(0, TEXT_Y - 1, 240, 1, LINE);
    let mut l = Buf::<20>::new();
    let _ = uwrite!(l, "{} WPM {}", set.0, if set.1 { "pad" } else { "key" });
    lcd.text4(8, LINE_Y, l.as_bytes(), &UI_15B, TEXT, BG);
    let mut r = Buf::<20>::new();
    if c.wpm != 0 {
        let _ = uwrite!(r, "RX {}", c.wpm);
    }
    if c.off.abs() >= 30 {
        let _ = uwrite!(r, " {}{} Hz", if c.off > 0 { "+" } else { "" }, c.off);
    }
    lcd.text4(232 - text4_width(r.as_bytes(), &UI_15B), LINE_Y, r.as_bytes(), &UI_15B, if c.off.abs() >= 30 { AMBER } else { GREEN }, BG);
}

/// The text's last `N` lines from `top` down, broken at line ends and at spaces where a word fits a line.
pub(crate) fn text<const N: usize>(lcd: &mut dyn Panel, top: i32, t: &[u8]) {
    let mut at = [(0usize, 0usize); N];
    let mut n = 0;
    let mut i = 0;
    while i < t.len() {
        let mut e = i;
        let mut sp = 0;
        while e < t.len() && t[e] != b'\n' && text4_width(&t[i..=e], &UI_20B) <= 226 {
            if t[e] == b' ' {
                sp = e + 1;
            }
            e += 1;
        }
        let nl = t.get(e) == Some(&b'\n');
        if e < t.len() && !nl && sp > i {
            e = sp;
        }
        if n == N {
            at.copy_within(1.., 0);
            n -= 1;
        }
        let e = if nl { e } else { e.max(i + 1) };
        at[n] = (i, e);
        n += 1;
        i = e + nl as usize;
    }
    for (k, &(a, b)) in at.iter().enumerate() {
        let y = top + TEXT_H * k as i32;
        lcd.fill(0, y, 240, TEXT_H, BG);
        if k < n {
            lcd.text4(8, y + 21, &t[a..b], &UI_20B, TEXT, BG);
        } else if t.is_empty() && k == 0 {
            lcd.text4(8, y + 21, b"Listening...", &UI_15B, SUB, BG);
        }
    }
}

fn boxes(lcd: &mut dyn Panel, c: &CwUi) {
    for i in 0..6u8 {
        let (x, y) = (i32::from(i % 3) * 80, BOX_Y + i32::from(i / 3) * BOX_H);
        let on = c.sending == i + 1;
        // a message with nobody to send it to is grey; tuning on waits for a signal off the pitch
        let live = match i {
            0 | 5 => true,
            4 => c.off.abs() >= 10,
            _ => !c.to.is_empty(),
        };
        let bg = if on { RED } else { SURFACE };
        lcd.fill(x, y, 80, BOX_H, BG);
        lcd.fill_r(x + 2, y + 2, 76, BOX_H - 4, 4, bg);
        let num = [b'1' + i, b' '];
        let name: &[u8] = match i {
            0..=3 => MESSAGES[i as usize].as_bytes(),
            4 => b"Zero",
            _ => b"Stn",
        };
        let fg = if on { BLUE_FG } else if live { TEXT } else { DIM };
        let w = text4_width(&num, &UI_15B);
        let x0 = x + (80 - w - text4_width(name, &UI_15B)) / 2;
        let base = if i == 5 && !c.to.is_empty() { y + 16 } else { y + BOX_H / 2 + 6 };
        lcd.text4(x0, base, &num, &UI_15B, if on { BLUE_FG } else { BLUE }, bg);
        lcd.text4(x0 + w, base, name, &UI_15B, fg, bg);
        if i == 5 && !c.to.is_empty() {
            let t = c.to.as_bytes();
            let f = if text4_width(t, &UI_15B) <= 72 { &UI_15B } else { &UI_12B };
            lcd.text4(x + (80 - text4_width(t, f)) / 2, y + BOX_H - 5, t, f, GREEN, bg);
        }
    }
}
