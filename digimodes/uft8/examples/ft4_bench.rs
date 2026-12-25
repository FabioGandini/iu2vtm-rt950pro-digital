//! FT4 sensitivity on synthetic audio: decode rate against SNR (2.5 kHz), random frequency and start time.
//! `cargo run --release -p uft8 --example ft4_bench [frames per step]`
use uft8::*;

pub struct Rng(u64);
impl Rng {
    pub fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    pub fn f(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
    fn gauss(&mut self) -> f64 {
        (-2.0 * (1.0 - self.f()).ln()).sqrt() * (std::f64::consts::TAU * self.f()).cos()
    }
}

/// Adds a GFSK (BT 1.0) frame at `hz`, tone 0, first symbol at `t0` s, amplitude `a`.
pub fn add(x: &mut [f64], tones: &[u8; FT4_NN], hz: f64, t0: f64, a: f64) {
    let rate = 24_000.0;
    let sym = 0.048 * rate;
    let n0 = (t0 * rate) as usize;
    let mut ph = 0.0f64;
    let erf = |z: f64| {
        let t = 1.0 / (1.0 + 0.5 * z.abs());
        let r = t * (-z * z - 1.26551223 + t * (1.00002368 + t * (0.37409196 + t * (0.09678418 + t * (-0.18628806 + t * (0.27886807 + t * (-1.13520398 + t * (1.48851587 + t * (-0.82215223 + t * 0.17087277))))))))).exp();
        if z >= 0.0 { 1.0 - r } else { r - 1.0 }
    };
    let pulse = |t: f64| 0.5 * (erf(5.336 * (t + 0.5)) - erf(5.336 * (t - 0.5)));
    for i in 0..(sym * FT4_NN as f64) as usize {
        let k = i as f64 / sym;
        let c = k as usize;
        let f: f64 = (c.saturating_sub(1)..(c + 2).min(FT4_NN)).map(|s| tones[s] as f64 * pulse(k - s as f64 - 0.5)).sum();
        ph += std::f64::consts::TAU * (hz + f / 0.048) / rate;
        if let Some(v) = x.get_mut(n0 + i) {
            *v += a * ph.sin();
        }
    }
}

fn main() {
    let n: usize = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(200);
    let mut r = Rng(0x9E3779B97F4A7C15);
    let mut hash = CallHashTable::<16>::new();
    println!("{} B; frames {n}", FT4_BYTES);
    for snr in [-18.0, -17.0, -16.0, -15.0, -14.0, -13.0, -12.0, -10.0, -5.0, 0.0, 10.0, 25.0f64] {
        let (mut ok, mut bad, mut serr, mut ferr) = (0, 0, 0.0, 0.0);
        for _ in 0..n {
            let g = format!("{}{}{}{}", (b'A' + (r.next() % 18) as u8) as char, (b'A' + (r.next() % 18) as u8) as char, r.next() % 10, r.next() % 10);
            let p = encode_std("CQ", "IU2VTM", &g, &mut hash).unwrap();
            let mut t = [0u8; FT4_NN];
            encode_tones_ft4(&p, &mut t);
            let sigma = 1_500.0;
            // noise power in 2,500 Hz of 12,000
            let a = (2.0 * sigma * sigma * 2_500.0 / 12_000.0 * 10f64.powf(snr / 10.0)).sqrt();
            let mut x = vec![0.0; (24_000.0 * 6.3) as usize];
            let hz = 320.0 + r.f() * 2_150.0;
            add(&mut x, &t, hz, 0.1 + r.f() * 0.8, a);
            let k = (28_000.0 / (a + 4.0 * sigma)).min(1.0);
            let pcm: Vec<i16> = x.iter().map(|v| ((v + r.gauss() * sigma) * k) as i16).collect();
            let mut rx = Ft4Receiver::new();
            pcm.chunks(192).for_each(|c| rx.push_24k(c));
            rx.start_decode();
            let mut got = false;
            while rx.decode_step(|h| {
                if h.payload == p {
                    got = true;
                    serr += h.snr_db as f64 - snr;
                    ferr += (h.freq_hz_tenths as f64 / 10.0 - hz).abs();
                } else {
                    bad += 1;
                }
            }) {}
            ok += got as usize;
        }
        println!("{snr:5} dB: {:5.1} %  false {bad}  SNR read {:+.1}  f err {:.1} Hz", 100.0 * ok as f64 / n as f64, serr / ok.max(1) as f64, ferr / ok.max(1) as f64);
    }
}
