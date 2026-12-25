//! FT8 transmit frame packing and 15 s slot truncation math.
//!
//! An FT8 frame is 79 tones (`0..7`), nominal start `+0.500 s` into a 15 s UTC slot, `160 ms` (`160_000 µs`) per
//! symbol, ending at `+13.140 s`. A key-up inside `0..5.000 s` either waits for `+0.500 s` (`< 0.500 s`) or skips
//! already-elapsed symbols so the remaining tail still ends at `+13.140 s`.

/// Symbols in one FT8 transmission.
pub const FT8_TONES: usize = 79;
/// Bytes needed to pack 79 three-bit tones (`8` tones per `3` bytes × `10` groups = `30` bytes = `6 × 5`).
pub const FT8_PACKED_BYTES: usize = 30;
/// Chunks of 5 bytes sent over [`crate::msg::RadioCmd::Ft8Tones`].
pub const FT8_CHUNKS: usize = 6;
/// Nominal TX start after the 15 s UTC slot boundary, milliseconds (`0.500 s`).
pub const FT8_NOM_START_MS: u16 = 500;
/// Nominal TX start in microseconds.
pub const FT8_NOM_START_US: u64 = 500_000;
/// Latest elapsed slot time at which a truncated FT8 transmission may still begin, milliseconds (`5.000 s`).
pub const FT8_MAX_START_MS: u16 = 5_000;
/// Latest elapsed slot time in microseconds.
pub const FT8_MAX_START_US: u64 = 5_000_000;
/// One FT8 symbol period in microseconds (`160.000 ms`).
pub const FT8_SYM_US: u64 = 160_000;
/// Nominal end of symbol 78 from the 15 s UTC slot boundary, milliseconds (`13.140 s`).
pub const FT8_END_MS: u16 = 13_140;
/// Nominal end of symbol 78 in microseconds (`500_000 + 79 * 160_000`).
pub const FT8_END_US: u64 = FT8_NOM_START_US + (FT8_TONES as u64) * FT8_SYM_US;
/// Tone spacing in millihertz (`6.250 Hz`).
pub const FT8_STEP_MHZ: u64 = 6_250;
/// Fixed audio offset for the minimal TX PoC, Hz.
pub const FT8_AUDIO_HZ: u16 = 1_500;
/// Fixed message for the minimal TX PoC.
pub const FT8_POC_TEXT: &str = "CQ BG7NZL OL63";

/// A mode's period and frame: what the transmitter and the period logic need of it.
#[derive(Debug, PartialEq, Eq)]
pub struct Proto {
    pub name: &'static str,
    pub slot_ms: u32,
    /// The latest start, and the frame's end, in the period.
    pub max_start_ms: u16,
    pub end_ms: u16,
    pub tones: u8,
    pub sym_us: u32,
    /// Tone spacing, millihertz.
    pub step_mhz: u32,
}

pub static FT8: Proto = Proto {
    name: "FT8",
    slot_ms: 15_000,
    max_start_ms: FT8_MAX_START_MS,
    end_ms: FT8_END_MS,
    tones: FT8_TONES as u8,
    sym_us: FT8_SYM_US as u32,
    step_mhz: FT8_STEP_MHZ as u32,
};

/// 105 tones (the ramps too) of 48 ms at 20.833 Hz, from +0.5 s. A late start loses its first sync group, no more.
pub static FT4: Proto = Proto {
    name: "FT4",
    slot_ms: 7_500,
    max_start_ms: 900,
    end_ms: 5_540,
    tones: 105,
    sym_us: 48_000,
    step_mhz: 20_833,
};

/// [`crate::msg::RadioCmd::Ft8Tx`]'s `power` with this set sends FT4: 105 tones of two bits.
pub const POWER_FT4: u8 = 0x80;

impl Proto {
    /// The period UTC `sec` and `ms` is in, counted from 1970, and how far into it, ms. Even ones are the first.
    pub const fn at(&self, sec: u32, ms: u16) -> (u32, u32) {
        let into = (sec % 15) * 1_000 + ms as u32;
        let n = 15_000 / self.slot_ms;
        (sec / 15 * n + into / self.slot_ms, into % self.slot_ms)
    }

    /// The UTC second period `slot` starts in.
    pub const fn start_s(&self, slot: u32) -> u32 {
        let n = 15_000 / self.slot_ms;
        slot / n * 15 + slot % n * self.slot_ms / 1_000
    }

    /// The first symbol of a frame begun `elapsed_us` into the period, and when the next one is due, µs into it.
    pub const fn start_symbol(&self, elapsed_us: u64) -> Option<(u8, u64)> {
        if elapsed_us >= self.max_start_ms as u64 * 1_000 {
            return None;
        }
        let k = elapsed_us.saturating_sub(FT8_NOM_START_US) / self.sym_us as u64;
        Some((k as u8, self.edge_us(k as u8 + 1)))
    }

    /// When symbol `k` starts, µs into the period.
    pub const fn edge_us(&self, k: u8) -> u64 {
        FT8_NOM_START_US + k as u64 * self.sym_us as u64
    }

    /// Tone `k` of the packed frame ([`pack_tones`], [`pack_tones_ft4`]); 0 past its end.
    pub fn tone(&self, buf: &[u8; FT8_PACKED_BYTES], k: u8) -> u8 {
        if self.slot_ms != FT4.slot_ms {
            return unpack_tone(buf, k as usize);
        }
        let k = usize::from(k);
        if k < FT4.tones as usize { buf[k / 4] >> (2 * (k % 4)) & 3 } else { 0 }
    }
}

/// Pack FT4's 105 tones (0-3), four to a byte, into the six [`crate::msg::RadioCmd::Ft8Tones`] chunks.
pub fn pack_tones_ft4(tones: &[u8; FT4.tones as usize]) -> [[u8; 5]; FT8_CHUNKS] {
    let mut out = [[0u8; 5]; FT8_CHUNKS];
    for (k, &t) in tones.iter().enumerate() {
        out[k / 20][k / 4 % 5] |= (t & 3) << (2 * (k % 4));
    }
    out
}

/// Pack 79 tones (`0..7`) into six 5-byte [`crate::msg::RadioCmd::Ft8Tones`] chunks (8 tones per 24-bit group).
pub fn pack_tones(tones: &[u8; FT8_TONES]) -> [[u8; 5]; FT8_CHUNKS] {
    let mut raw = [0u8; FT8_PACKED_BYTES];
    let mut g = 0usize;
    while g < 10 {
        let base = g * 8;
        let mut w = 0u32;
        let mut j = 0usize;
        while j < 8 {
            let idx = base + j;
            if idx < FT8_TONES {
                w |= ((tones[idx] & 7) as u32) << (j * 3);
            }
            j += 1;
        }
        raw[g * 3] = w as u8;
        raw[g * 3 + 1] = (w >> 8) as u8;
        raw[g * 3 + 2] = (w >> 16) as u8;
        g += 1;
    }
    let mut out = [[0u8; 5]; FT8_CHUNKS];
    let mut c = 0usize;
    while c < FT8_CHUNKS {
        let mut k = 0usize;
        while k < 5 {
            out[c][k] = raw[c * 5 + k];
            k += 1;
        }
        c += 1;
    }
    out
}

/// Store one 5-byte chunk into the Radio task's 30-byte packed tone buffer.
pub fn set_chunk(buf: &mut [u8; FT8_PACKED_BYTES], chunk: u8, packed: &[u8; 5]) {
    let c = chunk as usize;
    if c < FT8_CHUNKS {
        let at = c * 5;
        buf[at..at + 5].copy_from_slice(packed);
    }
}

/// Read tone `sym` (`0..79`) from the 30-byte packed buffer (`0` if out of range).
pub const fn unpack_tone(buf: &[u8; FT8_PACKED_BYTES], sym: usize) -> u8 {
    if sym >= FT8_TONES {
        return 0;
    }
    let g = (sym / 8) * 3;
    let shift = (sym & 7) * 3;
    let w = (buf[g] as u32) | ((buf[g + 1] as u32) << 8) | ((buf[g + 2] as u32) << 16);
    ((w >> shift) & 7) as u8
}

/// Initial symbol `(k0, next_edge_us)` for a transmission starting `elapsed_us` into the 15 s slot.
///
/// `next_edge_us` is relative to `slot_t0_us`: symbol `k0 + 1` starts at `slot_t0_us + next_edge_us`, keeping
/// symbol 78's end pinned to `slot_t0_us + 13_140_000` (`13.14 s`). Returns `None` if past the 5.0 s start window.
pub const fn start_symbol(elapsed_us: u64) -> Option<(u8, u64)> {
    if elapsed_us >= FT8_MAX_START_US {
        return None;
    }
    let k0 = if elapsed_us <= FT8_NOM_START_US {
        0usize
    } else {
        ((elapsed_us - FT8_NOM_START_US) / FT8_SYM_US) as usize
    };
    if k0 >= FT8_TONES {
        return None;
    }
    let next_edge_us = FT8_NOM_START_US + (k0 as u64 + 1) * FT8_SYM_US;
    Some((k0 as u8, next_edge_us))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pack_and_unpack_roundtrip_79_tones() {
        let mut tones = [0u8; FT8_TONES];
        for (i, t) in tones.iter_mut().enumerate() {
            *t = ((i * 5 + 3) % 8) as u8;
        }
        let chunks = pack_tones(&tones);
        let mut buf = [0u8; FT8_PACKED_BYTES];
        for (i, c) in chunks.iter().enumerate() {
            set_chunk(&mut buf, i as u8, c);
        }
        for (i, &want) in tones.iter().enumerate() {
            assert_eq!(unpack_tone(&buf, i), want, "sym {i}");
        }
        assert_eq!(unpack_tone(&buf, FT8_TONES), 0);
    }

    /// FT4's frame packs into the same bytes, and its periods are the halves of FT8's.
    #[test]
    fn ft4_frame_and_periods() {
        let mut tones = [0u8; 105];
        for (i, t) in tones.iter_mut().enumerate() {
            *t = ((i * 7 + 1) % 4) as u8;
        }
        let mut buf = [0u8; FT8_PACKED_BYTES];
        for (i, c) in pack_tones_ft4(&tones).iter().enumerate() {
            set_chunk(&mut buf, i as u8, c);
        }
        for (i, &t) in tones.iter().enumerate() {
            assert_eq!(FT4.tone(&buf, i as u8), t, "{i}");
        }
        assert_eq!(FT4.tone(&buf, 105), 0);
        assert_eq!((FT4.edge_us(105), FT8.edge_us(79)), (5_540_000, FT8_END_US));
        assert_eq!((FT4.at(30, 0), FT4.at(37, 499), FT4.at(37, 500), FT4.at(44, 999)), ((4, 0), (4, 7_499), (5, 0), (5, 7_499)));
        assert_eq!((FT4.start_s(4), FT4.start_s(5), FT8.start_s(2)), (30, 37, 30));
        assert_eq!((FT8.at(1_800_000_014, 250), FT8.at(29, 999)), ((120_000_000, 14_250), (1, 14_999)));
        for us in [0, 499_999, 500_000, 700_000, 2_150_000, 4_999_000, 5_000_000] {
            assert_eq!(FT8.start_symbol(us), start_symbol(us), "{us}");
        }
        assert_eq!((FT4.start_symbol(0), FT4.start_symbol(700_000), FT4.start_symbol(900_000)), (Some((0, 548_000)), Some((4, 740_000)), None));
    }

    #[test]
    fn truncation_aligns_tail_to_13_14s() {
        assert_eq!(start_symbol(0), Some((0, 660_000)));
        assert_eq!(start_symbol(500_000), Some((0, 660_000)));
        assert_eq!(start_symbol(659_999), Some((0, 660_000)));
        assert_eq!(start_symbol(660_000), Some((1, 820_000)));
        // 2.15 s into slot -> 1.65 s past +0.5 s -> symbol 10 (1.60..1.76 s), next edge at 0.5 + 1.76 = 2.26 s.
        let (k0, next_us) = start_symbol(2_150_000).unwrap();
        assert_eq!((k0, next_us), (10, 2_260_000));
        let remaining_after_k0 = (FT8_TONES - 1 - k0 as usize) as u64;
        assert_eq!(next_us + remaining_after_k0 * FT8_SYM_US, FT8_END_US);
        // 4.999 s into slot -> symbol 28, still accepted; 5.000 s -> refused.
        let (klast, next_last) = start_symbol(4_999_000).unwrap();
        assert_eq!(klast, 28);
        assert_eq!(next_last + (FT8_TONES - 1 - klast as usize) as u64 * FT8_SYM_US, FT8_END_US);
        assert_eq!(start_symbol(5_000_000), None);
    }
}
