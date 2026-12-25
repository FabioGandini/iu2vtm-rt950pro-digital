//! FT4 with other programs: `ft4_wav tones TEXT`, `ft4_wav gen TEXT HZ OUT.wav` and `ft4_wav read IN.wav` (12 kHz, 16 bit, mono).
use uft8::*;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mut hash = CallHashTable::<16>::new();
    match a[1].as_str() {
        "tones" | "gen" => {
            let p = encode_message(&a[2], &mut hash).unwrap();
            let mut t = [0u8; FT4_NN];
            encode_tones_ft4(&p, &mut t);
            if a[1] == "tones" {
                println!("{}", t.iter().map(|t| (b'0' + t) as char).collect::<String>());
                println!("{}", p.iter().map(|b| format!("{b:02X}")).collect::<String>());
                return;
            }
            let hz: f64 = a[3].parse().unwrap();
            let mut ph = 0.0f64;
            let mut pcm = vec![0i16; 12_000 * 15 / 2];
            for i in 0..105 * 576 {
                ph += std::f64::consts::TAU * (hz + t[i / 576] as f64 / 0.048) / 12_000.0;
                pcm[6_000 + i] = (8_000.0 * ph.sin()) as i16;
            }
            let n = pcm.len() as u32 * 2;
            let mut w = Vec::new();
            w.extend(b"RIFF");
            w.extend((36 + n).to_le_bytes());
            w.extend(b"WAVEfmt ");
            w.extend(16u32.to_le_bytes());
            w.extend([1u8, 0, 1, 0]);
            w.extend(12_000u32.to_le_bytes());
            w.extend(24_000u32.to_le_bytes());
            w.extend([2u8, 0, 16, 0]);
            w.extend(b"data");
            w.extend(n.to_le_bytes());
            pcm.iter().for_each(|s| w.extend(s.to_le_bytes()));
            std::fs::write(&a[4], w).unwrap();
        }
        _ => {
            let w = std::fs::read(&a[2]).unwrap();
            let mut rx = Ft4Receiver::new();
            // 12 kHz to the radio's 24: each sample twice
            for s in w[44..].chunks_exact(2) {
                let s = i16::from_le_bytes([s[0], s[1]]);
                rx.push_24k(&[s, s]);
            }
            rx.start_decode();
            while rx.decode_step(|h| {
                let m = decode_message(&h.payload, &mut hash).map(|m| m.as_str().to_string()).unwrap_or_default();
                println!("{} dB {} Hz {m}", h.snr_db, h.freq_hz_tenths / 10);
            }) {}
        }
    }
}
