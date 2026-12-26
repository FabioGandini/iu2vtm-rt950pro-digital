//! FT8 and FT4 (MENU 0 3 9): their pages.

use crate::screens::nav::Dest;
use ferrite_core::keys::Key;
use ferrite_core::uft8::{self, encode_message};

/// Made-up calls: CQs, one of them long, a report, and one to us.
const CALLS: [(&str, u16, i8); 6] = [
    ("CQ DL1ABC JO62", 9_000, -9),
    ("CQ EA4XYZ IN80", 12_000, 3),
    ("F4XYZ SP1ABC -12", 15_000, -15),
    ("CQ POTA G4XYZ IO91", 21_000, -18),
    ("CQ K1ABC FN42", 23_000, -20),
    ("IU2VTM JA1ABC PM95", 18_000, -7),
];

/// The pages as they are drawn, for a look: `FT8_SHOTS=dir cargo test -p ferrite-app ft8_shots -- --ignored`.
#[test]
#[ignore = "writes pictures"]
fn ft8_shots() {
    let dir = std::env::var("FT8_SHOTS").expect("FT8_SHOTS");
    let mut t = super::T::ready();
    t.app.radio.tx_built = true;
    t.app.set.set_callsign(b"IU2VTM");
    t.app.set.ft8_grid = crate::settings::Text(*b"JN45\0\0");
    t.open(Dest::Ft8);
    t.app.sat_clock(Some(1_800_000_000), false, None);
    t.wait(50);
    let shot = |t: &super::T, name: &str| {
        let mut b = std::format!("P6 240 320 255\n").into_bytes();
        for &p in &t.fb.px {
            b.extend([(p >> 11 << 3) as u8, (p >> 5 << 2) as u8, (p << 3) as u8]);
        }
        std::fs::write(std::format!("{dir}/{name}.ppm"), b).unwrap();
    };
    for _ in 0..3 {
        t.tap(Key::Right);
    }
    for ft4 in [false, true] {
        if ft4 {
            t.tap(Key::Hash);
        }
        t.tap(Key::Digit(0));
        t.wait(50);
        for (text, hz, snr) in CALLS {
            let p = encode_message(text, &mut uft8::NoHash).unwrap();
            t.app.ft8_heard(&t.s, &p, hz, snr, 6, 10);
        }
        t.tap(Key::Up);
        t.wait(3_000);
        shot(&t, if ft4 { "ft4" } else { "ft8" });
    }
    t.hold(Key::Menu);
    t.wait(50);
    shot(&t, "settings");
}

/// Hears `text` at -10 dB and leaves the cursor on it, the newest line.
fn hear(t: &mut super::T, text: &str, hz: u16) {
    let p = encode_message(text, &mut uft8::NoHash).unwrap();
    t.app.ft8_heard(&t.s, &p, hz, -10, 6, 10);
    t.wait(50);
}

fn ready() -> super::T {
    let mut t = super::T::ready();
    t.app.set.set_callsign(b"IU2VTM");
    t.app.set.ft8_grid = crate::settings::Text(*b"JN45\0\0");
    t.open(Dest::Ft8);
    t.app.sat_clock(Some(1_800_000_000), false, None);
    t.wait(50);
    t
}

/// Each station's country code on its row; the chosen one's country, distance and direction under the list.
#[test]
fn the_country_and_the_way() {
    let mut t = ready();
    hear(&mut t, "CQ DL1ABC JO62", 9_000);
    for s in ["DE", "Germany", "831 km NNE"] {
        t.shows(s);
    }
    // the cursor moves: the other station's
    hear(&mut t, "CQ EA4XYZ IN80", 12_000);
    for s in ["DE", "ES", "Spain", "1121 km WSW"] {
        t.shows(s);
    }
    t.tap(Key::Up);
    t.shows("831 km NNE");
    t.hides("Spain");
    // miles, with the radio's units
    t.app.set.units = 1;
    t.shows("516 mi NNE");
}

/// The square is the one a station gave, in this line or an earlier one; without it, the country alone.
#[test]
fn the_way_needs_its_square() {
    let mut t = ready();
    hear(&mut t, "F4XYZ SP1ABC -12", 9_000);
    t.shows("PL");
    t.shows("Poland");
    t.hides(" km");
    hear(&mut t, "CQ DL1ABC JO62", 12_000);
    hear(&mut t, "F4XYZ DL1ABC RR73", 12_000);
    t.shows("831 km NNE");
}

/// No country for a call the table doesn't know, for the period's title and for our own lines.
#[test]
fn no_country_is_no_code() {
    let mut t = ready();
    t.hides(" km");
    hear(&mut t, "CQ Q1ABC JO62", 9_000);
    t.shows("CQ Q1ABC JO62");
    t.hides(" km");
}
