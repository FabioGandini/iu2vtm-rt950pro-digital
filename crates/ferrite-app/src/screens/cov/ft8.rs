//! FT8 and FT4 (MENU 0 3 9): their pages.

use crate::keys::*;
use crate::screens::nav::Dest;
use ferrite_core::keys::Key;
use ferrite_core::uft8::{self, encode_message};

/// The pages as they are drawn, for a look: `FT8_SHOTS=dir cargo test -p ferrite-app ft8_shots -- --ignored`.
#[test]
#[ignore = "writes pictures"]
fn ft8_shots() {
    let dir = std::env::var("FT8_SHOTS").expect("FT8_SHOTS");
    let mut t = super::T::ready();
    t.app.radio.tx_built = true;
    t.app.set.set_callsign(b"IU2VTM");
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
        for (text, hz, snr) in [("CQ Q1ABC JO62", 9_000, -9), ("CQ POTA Q4XYZ IN80", 12_000, 3), ("Q3ABC Q5DEF -12", 15_000, -15), ("IU2VTM Q7XYZ JN18", 18_000, -7), ("CQ Q9DEF IO91", 21_000, -18)] {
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
