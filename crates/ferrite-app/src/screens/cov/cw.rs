//! The CW screen (HF mode in CW, V/M or PTT).

use super::T;
use crate::screens::cw::{message, CwUi};
use crate::screens::nav::Dest;
use crate::Screen;
use ferrite_core::cwkey::{Kind, DASH, DOT};
use ferrite_core::keys::{Key, PTT_A, PTT_B};
use ferrite_core::msg::{ModeLive, RadioCmd, CW_WPM};

fn ready(freq: u32) -> T {
    let mut t = T::ready();
    t.app.radio.tx_built = true;
    t.app.radio.ssb_patch = true;
    t.app.set.set_callsign(b"IU2VTM");
    (t.app.set.hf.freq, t.app.set.hf.mode) = (freq, 5);
    t.live.mode = ModeLive::Hf { freq, rssi: -90, snr: 10, si4732: true, loading: 255 };
    t.open(Dest::HfMode);
    t.wait(4_000);
    t.tap(Key::VfoMem);
    assert!(matches!(t.app.screen(), Screen::Cw(_)), "{:?}", t.app.screen());
    t
}

fn hear(t: &mut T, s: &str) {
    s.bytes().for_each(|c| t.app.cw_heard(c));
    t.wait(50);
}

fn sent(t: &mut T) -> std::vec::Vec<RadioCmd> {
    let mut v = std::vec::Vec::new();
    while let Some(c) = t.app.out.pop() {
        v.push(c);
    }
    v.retain(|c| matches!(c, RadioCmd::CwText { .. } | RadioCmd::CwTx { .. } | RadioCmd::CwStop | RadioCmd::TxPlan { .. }));
    v
}

#[test]
fn messages_name_the_station_read() {
    let mut t = ready(2_803_000);
    hear(&mut t, "CQ CQ DE DL1ABC DL1ABC K ");
    assert_eq!(t.app.radio.cw.to.as_bytes(), b"DL1ABC");
    // our own call sent back to us isn't the station; a word still coming in isn't one yet
    hear(&mut t, "IU2VTM DE IU2VTM DE F5XY");
    assert_eq!(t.app.radio.cw.to.as_bytes(), b"DL1ABC");
    hear(&mut t, "Z ");
    assert_eq!(t.app.radio.cw.to.as_bytes(), b"F5XYZ");
    assert_eq!(message(1, b"IU2VTM", b"").as_bytes(), b"CQ CQ DE IU2VTM IU2VTM K");
    assert_eq!(message(2, b"IU2VTM", b"DL1ABC").as_bytes(), b"DL1ABC DE IU2VTM IU2VTM K");
    // the longest calls there are still fit
    assert!((1..=4).all(|i| message(i, b"IU2VTM/QRP", b"DL/IU2VTM/").as_bytes().ends_with(if i == 4 { b"SK" } else { b" K" })));
    let _ = sent(&mut t);
    t.tap(Key::Digit(2));
    let v = sent(&mut t);
    assert!(matches!(v[0], RadioCmd::CwText { chunk: 0, text } if &text == b"F5XYZ"));
    assert!(matches!(v[v.len() - 2], RadioCmd::TxPlan { tx: 2_803_000, .. }));
    assert!(matches!(v[v.len() - 1], RadioCmd::CwTx { kind: Kind::Text, len: 24, wpm: 18, power: 0, .. }), "{v:?}");
    // PTT ends it
    { let now = t.app.now; t.app.key_down(Key::Ptt(PTT_A), now, &t.s); }
    assert_eq!(sent(&mut t), [RadioCmd::CwStop]);
}

#[test]
fn ptt_is_the_key() {
    let mut t = ready(2_803_000);
    let _ = sent(&mut t);
    { let now = t.app.now; t.app.key_down(Key::Ptt(PTT_A), now, &t.s); }
    assert!(matches!(sent(&mut t)[..], [RadioCmd::TxPlan { .. }, RadioCmd::CwTx { kind: Kind::Straight, first: DOT, .. }]));
    { let now = t.app.now; t.app.key_up(Key::Ptt(PTT_A), now, &t.s); }
    // on the air the PTT is the Radio task's: nothing more is asked, and the frequency stays
    t.live.tx.keyed = true;
    t.wait(50);
    { let now = t.app.now; t.app.key_down(Key::Ptt(PTT_A), now, &t.s); }
    t.tap(Key::Up);
    assert!(sent(&mut t).is_empty() && t.app.set.hf.freq == 2_803_000);
    { let now = t.app.now; t.app.key_up(Key::Ptt(PTT_A), now, &t.s); }
    t.tap(Key::Exit);
    assert_eq!(sent(&mut t), [RadioCmd::CwStop]);
    t.live.tx.keyed = false;
    t.wait(50);
    t.tap(Key::Star);
    { let now = t.app.now; t.app.key_down(Key::Ptt(PTT_B), now, &t.s); }
    assert!(matches!(sent(&mut t)[..], [RadioCmd::TxPlan { .. }, RadioCmd::CwTx { kind: Kind::Paddles, first: DASH, .. }]));
}

#[test]
fn a_refused_key_says_why() {
    use ferrite_core::txplan::Refusal;
    let mut t = ready(2_803_000);
    t.live.tx.refused = Some(Refusal::RelayMismatch);
    t.live.tx.refusals = 1; // nothing asked for here: nothing said
    t.wait(50);
    assert!(!t.toast().contains("relay"), "{}", t.toast());
    { let now = t.app.now; t.app.key_down(Key::Ptt(PTT_A), now, &t.s); }
    t.live.tx.refusals = 2;
    t.wait(50);
    assert!(t.toast().contains("relay"), "{}", t.toast());
    assert!(matches!(t.app.screen(), Screen::Cw(_)));
}

#[test]
fn never_below_18_mhz() {
    let mut t = ready(703_000);
    let _ = sent(&mut t);
    t.tap(Key::Digit(1));
    { let now = t.app.now; t.app.key_down(Key::Ptt(PTT_A), now, &t.s); }
    assert!(sent(&mut t).is_empty());
    assert!(t.toast().contains("18 MHz"), "{}", t.toast());
}

#[test]
fn the_filter_is_asked_for() {
    let mut t = ready(2_106_000);
    t.tap(Key::Digit(1));
    assert!(t.toast().contains("Low-pass filter"), "{}", t.toast());
    let mut t = ready(2_803_000);
    t.tap(Key::Digit(1));
    assert!(!t.toast().contains("filter"), "{}", t.toast());
}

#[test]
fn tuning_and_text() {
    let mut t = ready(2_803_000);
    t.app.cw_heard(CW_WPM | 22);
    t.app.cw_heard(20); // four bins up
    assert_eq!((t.app.radio.cw.wpm, t.app.radio.cw.off), (22, 60));
    t.tap(Key::Digit(5));
    assert_eq!(t.app.set.hf.freq, 2_803_006, "onto the signal");
    t.tap(Key::Right);
    assert_eq!(t.app.set.cw_wpm, 19);
    for _ in 0..40 {
        hear(&mut t, "PARIS ");
    }
    assert!(t.app.radio.cw.text[..t.app.radio.cw.n as usize].ends_with(b"PARIS "));
    t.tap(Key::Digit(0));
    assert_eq!(t.app.radio.cw.n, 0);
    t.tap(Key::Exit);
    assert!(matches!(t.app.screen(), Screen::Hf(_)), "back to HF mode");
    assert_eq!(CwUi::NEW.sending, 0);
}

/// The pages as they are drawn, for a look: `CW_SHOTS=dir cargo test -p ferrite-app cw_shots -- --ignored`.
#[test]
#[ignore = "writes pictures"]
fn cw_shots() {
    let dir = std::env::var("CW_SHOTS").expect("CW_SHOTS");
    let shot = |t: &T, name: &str| {
        let mut b = std::format!("P6 240 320 255\n").into_bytes();
        for &p in &t.fb.px {
            b.extend([(p >> 11 << 3) as u8, (p >> 5 << 2) as u8, (p << 3) as u8]);
        }
        std::fs::write(std::format!("{dir}/{name}.ppm"), b).unwrap();
    };
    let mut t = ready(2_803_000);
    t.wait(3_000);
    shot(&t, "vuoto");
    t.app.cw_heard(CW_WPM | 22);
    t.app.cw_heard(19);
    hear(&mut t, "CQ CQ CQ DE Q1ABC Q1ABC Q1ABC K CQ CQ DE Q1ABC Q1ABC K ");
    t.wait(3_000);
    shot(&t, "riceve");
    t.tap(Key::Digit(2));
    t.live.tx.keyed = true;
    t.wait(3_000);
    shot(&t, "trasmette");
}
