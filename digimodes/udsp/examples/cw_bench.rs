//! CW decoders against keyed carriers in noise: character error rate (edit distance) by SNR and speed.
//! `cargo run --release -p udsp --example cw_bench`. SNR: key-down carrier against the noise in 500 Hz.
use udsp::cw;

pub struct Rng(u64);
impl Rng {
    pub fn new(s: u64) -> Self { Rng(s.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1) }
    fn u(&mut self) -> f64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; (self.0 >> 11) as f64 / (1u64 << 53) as f64 }
    pub fn noise(&mut self) -> f64 { self.g() }
    fn g(&mut self) -> f64 { (-2.0 * (self.u() + 1e-300).ln()).sqrt() * (2.0 * std::f64::consts::PI * self.u()).cos() }
}
/// A receiver's 500 Hz filter: two cascaded resonators round `fc`.
struct Bp { a1: f64, a2: f64, g: f64, z: [[f64; 2]; 2] }
impl Bp {
    fn new(fc: f64, bw: f64) -> Self { let r = (-std::f64::consts::PI * bw / 24000.0).exp(); Bp { a1: 2.0 * r * (2.0 * std::f64::consts::PI * fc / 24000.0).cos(), a2: -r * r, g: 1.0 - r, z: [[0.0; 2]; 2] } }
    fn step(&mut self, mut x: f64) -> f64 { for z in &mut self.z { let y = self.g * x + self.a1 * z[0] + self.a2 * z[1]; z[1] = z[0]; z[0] = y; x = y; } x }
}
#[derive(Clone, Copy)]
pub struct Case { pub wpm: f64, pub snr: f64, pub tone: f64, pub jitter: f64, pub fade: f64, pub seed: u64 }
pub fn synth(text: &str, c: Case) -> Vec<i16> {
    let mut r = Rng::new(c.seed);
    let dit = 1.2 / c.wpm;
    let mut k: Vec<(bool, f64)> = vec![(false, 1.5)];
    for w in text.split(' ') {
        for ch in w.bytes() {
            let mut p = [0u8; 6];
            let n = cw::pattern(ch, &mut p);
            for i in 0..n {
                k.push((true, dit * if p[i] == b'-' { 3.0 } else { 1.0 } * (1.0 + c.jitter * r.g())));
                k.push((false, dit * (1.0 + c.jitter * r.g())));
            }
            k.push((false, 2.0 * dit * (1.0 + c.jitter * r.g())));
        }
        k.push((false, 4.0 * dit * (1.0 + c.jitter * r.g())));
    }
    k.push((false, 1.5));
    let amp = 3000.0;
    // noise density for the SNR in 500 Hz: amp^2/2 / (N0 * 500), white over 12 kHz
    let sd = (amp * amp / 2.0 / 10f64.powf(c.snr / 10.0) / 500.0 * 12000.0).sqrt();
    let mut bp = Bp::new(700.0, 600.0);
    let (mut env, mut ph, mut t) = (0.0, 0.0, 0.0f64);
    let mut out = vec![];
    for (on, d) in k {
        for _ in 0..(d.max(0.005) * 24000.0) as usize {
            env += ((on as u8 as f64) - env) / 60.0;
            ph += 2.0 * std::f64::consts::PI * c.tone / 24000.0;
            let f = 1.0 - c.fade * (0.5 + 0.5 * (2.0 * std::f64::consts::PI * t * 0.2).sin());
            t += 1.0 / 24000.0;
            out.push(bp.step(amp * env * f * ph.sin() + sd * r.g()).clamp(-32000.0, 32000.0) as i16);
        }
    }
    out
}
pub fn dist(a: &[u8], b: &[u8]) -> usize {
    let mut p: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() { let mut d = p[0]; p[0] = i; for j in 1..=b.len() { let t = p[j]; p[j] = (d + (a[i - 1] != b[j - 1]) as usize).min(p[j] + 1).min(p[j - 1] + 1); d = t; } }
    p[b.len()]
}
const TEXT: &str = "CQ CQ DE IU2VTM IU2VTM K R UR RST 579 579 NAME FABIO QTH BRESCIA HW? DL1ABC DE IU2VTM TNX FER QSO 73 SK";
fn old(x: &[i16]) -> Vec<u8> { let mut d = cw::Decoder::new(24000); let mut o = vec![]; for b in x.chunks(240) { d.feed(b, &mut |c| if (32..128).contains(&c) { o.push(c) }); } d.finish(&mut |c| if (32..128).contains(&c) { o.push(c) }); o }

pub fn new(x: &[i16]) -> Vec<u8> { let mut d = Box::new(udsp::cwhf::Decoder::new(24000)); let mut o = vec![]; for b in x.chunks(240) { d.feed(b, &mut |c| if (32..128).contains(&c) { o.push(c) }); } d.finish(&mut |c| if (32..128).contains(&c) { o.push(c) }); o }
/// One figure for tuning: the mean error over speeds between the grid's, levels, hands and fading; and false text.
fn score() {
    let (mut hi, mut lo, mut n) = (0.0, 0.0, 0.0);
    for wpm in [11.0, 14.0, 16.0, 19.0, 22.0, 27.0, 32.0, 38.0] { for (jitter, fade, tone) in [(0.0, 0.0, 700.0), (0.12, 0.0, 655.0), (0.08, 0.6, 790.0)] { for seed in 11..14 {
        let e = |snr| { let o = new(&synth(TEXT, Case { wpm, snr, tone, jitter, fade, seed })); (100.0 * dist(TEXT.as_bytes(), String::from_utf8_lossy(&o).trim().as_bytes()) as f64 / TEXT.len() as f64).min(100.0) };
        hi += e(15.0) + e(6.0); lo += e(1.0) + e(-2.0); n += 2.0;
    } } }
    let mut f = 0; for s in 0..10 { let mut r = Rng::new(s + 99); let mut bp = Bp::new(700.0, 600.0); let x: Vec<i16> = (0..24000 * 60).map(|_| bp.step(8000.0 * r.g()) as i16).collect(); f += new(&x).len(); }
    println!("forti {:.1} %  deboli {:.1} %  falsi {f}", hi / n, lo / n);
}
fn main() {
    if std::env::args().nth(1).as_deref() == Some("score") { return score(); }
    println!("RAM: {} B", core::mem::size_of::<udsp::cwhf::Decoder>());
    println!("{}", String::from_utf8_lossy(&new(&synth(TEXT, Case { wpm: 20.0, snr: 10.0, tone: 700.0, jitter: 0.0, fade: 0.0, seed: 1 }))));
    let decs: &[(&str, fn(&[i16]) -> Vec<u8>)] = &[("nuovo", new)];
    for (label, jitter, fade, off) in [("macchina", 0.0, 0.0, 0.0), ("a mano 12%", 0.12, 0.0, 40.0), ("fading 75%", 0.05, 0.75, -60.0)] {
        for (name, f) in decs {
            println!("\n{label}: {name}  (errori % per WPM 12 18 25 35)");
            for snr in [20.0, 10.0, 6.0, 3.0, 0.0, -3.0] {
                print!("  {snr:>4} dB:");
                for wpm in [12.0, 18.0, 25.0, 35.0] {
                    let (mut e, mut n) = (0, 0);
                    for seed in 1..=4 { let o = f(&synth(TEXT, Case { wpm, snr, tone: 700.0 + off, jitter, fade, seed })); e += dist(TEXT.as_bytes(), String::from_utf8_lossy(&o).trim().as_bytes()); n += TEXT.len(); }
                    print!(" {:>4}", 100 * e / n);
                }
                println!();
            }
        }
    }
    for (name, f) in decs { let mut n = 0; for s in 0..10 { let mut r = Rng::new(s + 99); let mut bp = Bp::new(700.0, 600.0); let x: Vec<i16> = (0..24000 * 60).map(|_| bp.step(8000.0 * r.g()) as i16).collect(); n += f(&x).len(); } println!("{name}: caratteri falsi in 10 minuti di solo rumore: {n}"); }
}
