//! The RTTY screen (HF mode in USB or LSB, V/M).

use super::T;
use crate::screens::nav::Dest;
use crate::Screen;
use ferrite_core::keys::{Key, PTT_A};
use ferrite_core::msg::{ModeLive, RadioCmd};

fn ready(freq: u32, mode: u8) -> T {
    let mut t = T::ready();
    t.app.radio.tx_built = true;
    t.dev.selftest.ssb_patch = true;
    t.app.set.set_callsign(b"IU2VTM");
    (t.app.set.hf.freq, t.app.set.hf.mode, t.app.set.hf.bw) = (freq, mode, 2);
    t.live.mode = ModeLive::Hf { freq, rssi: -90, snr: 10, si4732: true, loading: 255 };
    t.open(Dest::HfMode);
    t.wait(4_000);
    t.tap(Key::VfoMem);
    assert!(matches!(t.app.screen(), Screen::Rtty(_)), "{:?}", t.app.screen());
    t.wait(50);
    t
}

fn hear(t: &mut T, s: &[u8]) {
    s.iter().for_each(|&c| t.app.cw_heard(c));
    t.wait(50);
}

fn sent(t: &mut T) -> std::vec::Vec<RadioCmd> {
    let mut v = std::vec::Vec::new();
    while let Some(c) = t.app.out.pop() {
        v.push(c);
    }
    v
}

fn told(t: &mut T) -> std::vec::Vec<Option<u8>> {
    sent(t).into_iter().filter_map(|c| if let RadioCmd::RttyRx(s) = c { Some(s) } else { None }).collect()
}

fn text(t: &T) -> &[u8] {
    &t.app.radio.cw.text[..t.app.radio.rtty.n as usize]
}

#[test]
fn the_receiver_is_told_once_and_let_go() {
    let mut t = ready(1_408_000, 3);
    assert_eq!(told(&mut t), [Some(0)]);
    assert_eq!(t.app.set.hf.bw, 0, "both tones get through");
    t.wait(500);
    assert_eq!(told(&mut t), []);
    t.tap(Key::Left);
    assert_eq!(told(&mut t), [Some(7)]);
    t.tap(Key::Right);
    t.tap(Key::Right);
    assert_eq!(told(&mut t).last(), Some(&Some(1)));
    t.tap(Key::Exit);
    assert!(matches!(t.app.screen(), Screen::Hf(_)), "back to HF mode");
    assert_eq!(told(&mut t), [None]);
}

#[test]
fn text_and_state() {
    let mut t = ready(1_408_000, 4);
    assert_eq!((t.app.radio.rtty.state().0, t.app.radio.rtty.line().as_bytes()), (&b"Searching"[..], &b"Auto"[..]));
    hear(&mut t, &[0x91, 0xA3, 0xB1, 0xC0 | 41, 0x83]);
    assert_eq!((t.app.radio.rtty.state(), t.app.radio.rtty.line().as_bytes()), ((&b"RTTY"[..], true), &b"50/450 rev"[..]));
    hear(&mut t, b"\r\nRYRY\r\r\nCQ DE Q1ABC\x07");
    assert_eq!(text(&t), b"RYRY\nCQ DE Q1ABC", "one line's end each, and nothing that doesn't print");
    t.tap(Key::Menu);
    hear(&mut t, b"LOST");
    assert_eq!(text(&t), b"RYRY\nCQ DE Q1ABC", "held");
    t.tap(Key::Menu);
    for _ in 0..90 {
        hear(&mut t, b"PARIS ");
    }
    assert!(text(&t).ends_with(b"PARIS ") && text(&t).len() > 100);
    t.tap(Key::Digit(0));
    assert!(text(&t).is_empty());
}

#[test]
fn tunes_and_turns_the_tones_over() {
    let mut t = ready(1_408_000, 3);
    t.tap(Key::Up);
    assert_eq!((t.app.set.hf.freq, t.app.set.hf.mode), (1_408_010, 3));
    t.tap(Key::Star);
    assert_eq!((t.app.set.hf.mode, t.app.set.hf.freq), (4, 1_408_010));
    assert!(matches!(t.app.screen(), Screen::Rtty(_)));
    t.tap(Key::Star);
    assert_eq!(t.app.set.hf.mode, 3);
}

/// Receive only: no PTT keys anything from here, whichever band.
#[test]
fn never_transmits() {
    for f in [1_408_000, 2_808_000] {
        let mut t = ready(f, 3);
        let _ = sent(&mut t);
        let now = t.app.now;
        t.app.key_down(Key::Ptt(PTT_A), now, &t.s);
        let v = sent(&mut t);
        assert!(!v.iter().any(|c| matches!(c, RadioCmd::TxPlan { .. } | RadioCmd::Transmit { .. } | RadioCmd::CwTx { .. })), "{v:?}");
        assert!(t.toast().contains("receive only"), "{}", t.toast());
    }
}

/// The pages as they are drawn, for a look: `RTTY_SHOTS=dir cargo test -p ferrite-app rtty_shots -- --ignored`.
#[test]
#[ignore = "writes pictures"]
fn rtty_shots() {
    let dir = std::env::var("RTTY_SHOTS").expect("RTTY_SHOTS");
    let mut t = ready(1_408_550, 4);
    let shot = |t: &mut T, name: &str| {
        t.wait(4_000);
        let mut b = std::format!("P6 240 320 255\n").into_bytes();
        for &p in &t.fb.px {
            b.extend([(p >> 11 << 3) as u8, (p >> 5 << 2) as u8, (p << 3) as u8]);
        }
        std::fs::write(std::format!("{dir}/{name}.ppm"), b).unwrap();
    };
    shot(&mut t, "vuoto");
    hear(&mut t, &[0x90, 0xA0, 0xB0, 0x83]);
    hear(&mut t, b"RYRYRYRY\r\nCQ CQ CQ DE Q1ABC Q1ABC\r\nPSE K\r\nQ1ABC DE IU2VTM IU2VTM\r\nUR RST 599 599\r\nNAME FABIO QTH COLOGNE");
    shot(&mut t, "riceve");
}
