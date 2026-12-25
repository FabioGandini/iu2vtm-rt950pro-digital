//! The HF station guide (HF mode, V/M held, or V/M in AM).

use super::T;
use crate::screens::hfguide::{heading, row};
use crate::screens::nav::Dest;
use crate::Screen;
use ferrite_core::hf_stations::Catalogue;
use ferrite_core::keys::{Key, PTT_A};
use ferrite_core::msg::{ModeLive, RadioCmd};

/// Friday, Dec 4, 2026, 19:06 UTC.
fn evening() -> u32 {
    ferrite_core::gps::unix_time(41226, 190600).unwrap()
}

fn ready(freq: u32, utc: Option<u32>) -> T {
    let mut t = T::ready();
    t.dev.selftest.ssb_patch = true;
    (t.app.set.hf.freq, t.app.set.hf.mode) = (freq, 2);
    t.live.mode = ModeLive::Hf { freq, rssi: -90, snr: 10, si4732: true, loading: 255 };
    t.open(Dest::HfMode);
    t.wait(4_000);
    t.app.sat.utc = utc.map(|u| (u, t.app.now));
    t.tap(Key::VfoMem);
    assert!(matches!(t.app.screen(), Screen::Stations(_)), "{:?}", t.app.screen());
    t
}

fn freqs(t: &T) -> std::vec::Vec<u32> {
    let c = Catalogue::open().unwrap();
    t.app.radio.guide.rows[..t.app.radio.guide.n as usize].iter().map(|&r| c.entry(r).unwrap().freq).collect()
}

#[test]
fn only_what_is_on_the_air_from_here_up() {
    let mut t = ready(590_000, Some(evening()));
    assert_eq!(heading(&t.app), b"On the air now");
    let c = Catalogue::open().unwrap();
    let check = |t: &T| {
        let g = t.app.radio.guide;
        assert_eq!(g.n as usize, g.rows.len());
        assert!(g.rows.windows(2).all(|w| w[0] < w[1]), "in order");
        let now = t.app.sat_now();
        assert!(g.rows.iter().all(|&r| c.scheduled(c.entry(r).unwrap(), now) == Some(true)));
        // none passed over between them
        let all = (g.rows[0]..=g.rows[4]).filter(|&r| c.scheduled(c.entry(r).unwrap(), now) == Some(true)).count();
        assert_eq!(all, 5);
    };
    check(&t);
    assert!(freqs(&t)[0] >= 590_000);
    for _ in 0..30 {
        t.tap(Key::Down);
        check(&t);
    }
    let top = t.app.radio.guide.rows[0];
    for _ in 0..30 {
        t.tap(Key::Up);
    }
    check(&t);
    assert!(t.app.radio.guide.rows[0] < top);
}

#[test]
fn ok_tunes_and_the_list_stays() {
    let mut t = ready(590_000, Some(evening()));
    t.tap(Key::Down);
    t.tap(Key::Down);
    let want = freqs(&t)[2];
    t.tap(Key::Menu);
    assert_eq!((t.app.set.hf.freq, t.app.set.hf.mode), (want, 2));
    assert!(matches!(t.app.screen(), Screen::Stations(_)));
    assert!(row(&t.app, 2).unwrap().tuned);
    // a band up and back
    t.tap(Key::Right);
    assert!(freqs(&t)[0] >= 720_000, "{:?}", freqs(&t));
    t.tap(Key::Left);
    assert!((590_000..720_000).contains(&freqs(&t)[0]), "{:?}", freqs(&t));
    t.tap(Key::Exit);
    assert!(matches!(t.app.screen(), Screen::Hf(_)));
    assert_eq!(t.app.set.hf.freq, want);
}

/// Both ends of the list, by the knob and by bands, never leave it empty or lost.
#[test]
fn the_ends_hold() {
    let mut t = ready(590_000, Some(evening()));
    for k in [Key::Right, Key::Left] {
        for _ in 0..20 {
            t.tap(k);
            assert_eq!(t.app.radio.guide.n, 5);
        }
        for _ in 0..12 {
            t.tap(if k == Key::Right { Key::Down } else { Key::Up });
        }
        assert_eq!(t.app.radio.guide.n, 5);
    }
    assert_eq!(t.app.radio.guide.sel, 0);
}

#[test]
fn without_a_clock_or_in_another_season_everything_is_listed() {
    let mut t = ready(590_000, None);
    assert_eq!(heading(&t.app), b"All: no clock yet");
    assert_eq!(t.app.radio.guide.n, 5);
    let r = row(&t.app, 0).unwrap();
    assert!(r.time.as_bytes() == b"24 h" || r.time.as_bytes().contains(&b'-'), "its hours, not an end");
    let c = Catalogue::open().unwrap();
    t.app.sat.utc = Some((c.end + 86_400, t.app.now));
    t.wait(100);
    assert_eq!((heading(&t.app), t.app.radio.guide.n), (&b"All: old schedules"[..], 5));
    t.app.sat.utc = Some((evening(), t.app.now));
    t.wait(100);
    assert_eq!(heading(&t.app), b"On the air now");
    t.tap(Key::Star);
    assert_eq!(heading(&t.app), b"All stations");
}

#[test]
fn ptt_sends_nothing() {
    let mut t = ready(2_700_000, Some(evening()));
    while t.app.out.pop().is_some() {}
    let now = t.app.now;
    t.app.key_down(Key::Ptt(PTT_A), now, &t.s);
    while let Some(c) = t.app.out.pop() {
        assert!(!matches!(c, RadioCmd::Transmit { .. } | RadioCmd::TxPlan { .. }), "{c:?}");
    }
    assert!(t.toast().contains("receive only"));
}

/// `GUIDE_SHOTS=dir cargo test -p ferrite-app guide_shots -- --ignored`.
#[test]
#[ignore = "writes pictures"]
fn guide_shots() {
    let dir = std::env::var("GUIDE_SHOTS").expect("GUIDE_SHOTS");
    let mut t = ready(594_000, Some(evening()));
    let shot = |t: &mut T, name: &str| {
        t.wait(4_000);
        let mut b = std::format!("P6 240 320 255\n").into_bytes();
        for &p in &t.fb.px {
            b.extend([(p >> 11 << 3) as u8, (p >> 5 << 2) as u8, (p << 3) as u8]);
        }
        std::fs::write(std::format!("{dir}/{name}.ppm"), b).unwrap();
    };
    t.tap(Key::Down);
    t.tap(Key::Menu);
    t.tap(Key::Down);
    shot(&mut t, "stazioni");
    t.tap(Key::Star);
    shot(&mut t, "tutte");
}
