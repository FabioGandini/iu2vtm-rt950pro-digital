//! `udsp::cwhf` against keyed carriers in a receiver's noise.
#[path = "../examples/cw_bench.rs"]
#[allow(dead_code)]
mod bench;
use bench::{dist, new, synth, Case, Rng};

const TEXT: &str = "CQ CQ DE IU2VTM IU2VTM K DL1ABC DE IU2VTM UR 579 579 NAME FABIO HW? 73 SK";

fn wrong(c: Case) -> usize {
    let got = new(&synth(TEXT, c));
    100 * dist(TEXT.as_bytes(), String::from_utf8_lossy(&got).trim().as_bytes()) / TEXT.len()
}

#[test]
fn reads_weak_fast_and_slow() {
    for (wpm, snr) in [(12.0, 3.0), (18.0, 6.0), (25.0, 6.0), (35.0, 10.0)] {
        let e = wrong(Case { wpm, snr, tone: 700.0, jitter: 0.0, fade: 0.0, seed: 3 });
        assert!(e <= 8, "{wpm} WPM at {snr} dB: {e} % wrong");
    }
}

#[test]
fn reads_a_hand_off_pitch_and_fading() {
    for (jitter, fade, tone) in [(0.12, 0.0, 650.0), (0.05, 0.6, 700.0), (0.08, 0.0, 800.0)] {
        let e = wrong(Case { wpm: 19.0, snr: 15.0, tone, jitter, fade, seed: 5 });
        assert!(e <= 10, "jitter {jitter} fade {fade} tone {tone}: {e} % wrong");
    }
}

#[test]
fn says_the_speed_and_the_pitch() {
    let mut d = Box::new(udsp::cwhf::Decoder::new(24_000));
    let (mut wpm, mut off) = (0, 0);
    let x = synth(TEXT, Case { wpm: 21.0, snr: 20.0, tone: 760.0, jitter: 0.0, fade: 0.0, seed: 1 });
    d.feed(&x, &mut |c| match c {
        udsp::cwhf::WPM.. => wpm = c & 0x7F,
        0..=31 => off = udsp::cwhf::off_pitch(c),
        _ => {}
    });
    assert!((18..=24).contains(&wpm), "{wpm}");
    assert!((50..=70).contains(&off), "{off}");
}

#[test]
fn noise_is_silence_nearly() {
    let mut r = Rng::new(7);
    let x: Vec<i16> = (0..24_000 * 120).map(|_| (r.noise() * 2000.0) as i16).collect();
    let n = new(&x).len();
    assert!(n <= 6, "{n} characters from two minutes of noise");
}
