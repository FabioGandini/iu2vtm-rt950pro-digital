//! BOOT-18 (decision 321): the boot animation's pixels, drawn by the radio from the logo's two masks and the
//! wordmark's font, no stored frames. The timing and colours are worked out once a frame in [`crate::boot`]; this is
//! the per-pixel part, in the fast flash (memory.x `.fast_ui`).
//!
//! The 14 bars of the logo (VTM Digital's spectrum; the code calls them windings, as the animation it comes from
//! did) are one mask, each in its own column of 8 px, left to right.
use crate::font4::Font4;
use crate::logo::{Rows, RING, WIND};
use crate::gfx::{blend, text_row, RleAt};
use crate::panel::{Panel, W};

/// The logo's masks are this square (112 px); its centre is the middle.
pub const SIZE: i32 = 112;
/// The bars, left to right.
pub const WINDINGS: usize = 14;

/// The halo's strength round the logo (0-255) by r²/16 from the centre, r in px: rising from 12 to 22 px (inside
/// the ring), full to 40 (the ring and the windings' inner half), then falling to nothing at the masks' edge (56):
/// the halo never shows the square's edge.
static GLOW: [u8; 197] = glow_table();

const fn glow_table() -> [u8; 197] {
    let mut t = [0u8; 197];
    let mut k = 0;
    while k < t.len() {
        let r16 = ((k as u32) * 16 * 256).isqrt(); // r in 1/16 px
        t[k] = if r16 < 12 * 16 {
            0
        } else if r16 < 22 * 16 {
            ((r16 - 12 * 16) * 255 / (10 * 16)) as u8
        } else if r16 <= 40 * 16 {
            255
        } else if r16 < 56 * 16 {
            let d = 56 * 16 - r16; // 0 at the edge, 256 at 40 px
            (d * d * 255 / (256 * 256)) as u8
        } else {
            0
        };
        k += 1;
    }
    t
}

/// The bar (still "winding" in the names) a pixel `dx` half pixels from the centre belongs to: 14 columns of 8 px.
pub fn winding(dx: i32, _dy: i32) -> usize {
    (((dx + SIZE) >> 4).max(0) as usize).min(WINDINGS - 1)
}

/// One frame's logo: the ground, the ring's colour (its alpha already in it), each winding's colour and alpha
/// (0-15), the halo's colours by level and its strength (0-15; 0 none).
pub struct Logo {
    pub bg: u16,
    pub ring: u16,
    pub wind: [(u16, u8); WINDINGS],
    pub halo: [u16; 16],
    pub peak: u8,
}

/// Draws the logo at (x, y) as `l` has it: every pixel of the 112 px square once, a row at a time. With the
/// still's colours (no halo, full alphas) the pixels are [`crate::gfx::Gfx::mask4`]'s.
#[inline(never)]
pub fn logo(lcd: &mut dyn Panel, x: i32, y: i32, l: &Logo) {
    lcd.window(x, y, x + SIZE - 1, y + SIZE - 1);
    lcd.mask_hint(x, y, x + SIZE - 1, y + SIZE - 1, l.ring);
    if lcd.text_only() {
        return;
    }
    // the masks streamed from the logo part (UPD-23): about 2.5 KB read a drawing
    let (mut r1, mut r2) = (Rows::new(RING), Rows::new(WIND));
    let (mut a1, mut a2) = ([0u8; SIZE as usize], [0u8; SIZE as usize]);
    let mut line = [0u16; SIZE as usize];
    for row in 0..SIZE {
        r1.next_row(&mut a1);
        r2.next_row(&mut a2);
        let dy = 2 * row + 1 - SIZE;
        let mut run = None; // the winding of the run of winding pixels under way
        for (col, px) in line.iter_mut().enumerate() {
            let dx = 2 * col as i32 + 1 - SIZE;
            let mut c = l.bg;
            if l.peak != 0 {
                if let Some(&g) = GLOW.get(((dx * dx + dy * dy) >> 6) as usize) {
                    c = l.halo[((g as u32 * l.peak as u32 + 128) >> 8) as usize];
                }
            }
            if a1[col] != 0 {
                c = blend(c, l.ring, a1[col]);
            }
            let a = a2[col];
            if a == 0 {
                run = None;
            } else {
                let k = *run.get_or_insert_with(|| winding(dx, dy));
                let (wc, wa) = l.wind[k];
                // a x wa / 15, exact at wa = 15
                c = blend(c, wc, ((a as u32 * wa as u32 * 17 + 128) >> 8) as u8);
            }
            *px = c;
        }
        lcd.push_buf(&line);
    }
}

/// One frame's wordmark: the text's colour and alpha (0-15) over the ground, and its halo: colours by level, the
/// strength (0-15; 0 none), the core box it is full over (x0, x1, y0, y1) and how far past it it fades (px).
pub struct Name {
    pub bg: u16,
    pub fg: u16,
    pub alpha: u8,
    pub halo: [u16; 16],
    pub peak: u8,
    pub core: (i32, i32, i32, i32),
    pub reach: i32,
}

/// Coverage as it is: [`text_row`] gives each pixel's ink 0-15.
static IDENT: [u16; 16] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];

/// Draws the wordmark `s` (pen at `x`, on `baseline`) into the box x0..x1, y0..y1 as `n` has it: every pixel of
/// the box once, a row at a time. With no halo and full alpha the text's pixels are
/// [`crate::gfx::Gfx::text4`]'s and the rest is the ground.
#[allow(clippy::too_many_arguments)]
#[inline(never)]
pub fn name(lcd: &mut dyn Panel, s: &[u8], f: &'static Font4, x: i32, baseline: i32, (x0, x1, y0, y1): (i32, i32, i32, i32), n: &Name) {
    let (x0, x1) = (x0.max(0), x1.min(W));
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    lcd.window(x0, y0, x1 - 1, y1 - 1);
    lcd.text_style(f, n.fg, n.bg);
    lcd.text_hint(x0, y0, x1 - 1, y1 - 1, s);
    if lcd.text_only() {
        return;
    }
    let w = (x1 - x0) as usize;
    let (cx0, cx1, cy0, cy1) = n.core;
    let r2 = n.reach * n.reach;
    let mut at = RleAt::default();
    let mut line = [0u16; W as usize];
    for row in y0..y1 {
        text_row(&mut line[..w], &IDENT, s, f, x, x0, baseline, row, &mut at, None);
        let ddy = (cy0 - row).max(row - cy1).max(0);
        for (i, px) in line[..w].iter_mut().enumerate() {
            let mut c = n.bg;
            if n.peak != 0 {
                let col = x0 + i as i32;
                let ddx = (cx0 - col).max(col - cx1).max(0);
                let d2 = ddx * ddx + ddy * ddy;
                if d2 < r2 {
                    let k = (r2 - d2) * 255 / r2; // squared: soft at the edge
                    let g = (k * k / 255) as u32;
                    c = n.halo[((g * n.peak as u32 + 128) >> 8) as usize];
                }
            }
            let a = *px as u32;
            *px = if a == 0 { c } else { blend(c, n.fg, ((a * n.alpha as u32 * 17 + 128) >> 8) as u8) };
        }
        lcd.push_buf(&line[..w]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::LOGO112_WIND_RAW;

    /// BOOT-18.1: no bar leaves its column (the drawing finds a pixel's bar once per run), and each has pixels.
    #[test]
    fn each_bar_stays_in_its_column() {
        let mut count = [0usize; WINDINGS];
        for i in 0..(SIZE * SIZE) as usize {
            let a = if i.is_multiple_of(2) { LOGO112_WIND_RAW[i / 2] >> 4 } else { LOGO112_WIND_RAW[i / 2] & 15 };
            let (row, col) = (i as i32 / SIZE, i as i32 % SIZE);
            if a != 0 {
                assert!(col % 8 != 0 && col % 8 != 7, "({col}, {row}): the gap between two bars");
                assert_eq!(winding(2 * col + 1 - SIZE, 2 * row + 1 - SIZE), (col / 8) as usize);
                count[(col / 8) as usize] += 1;
            }
        }
        assert!(count.iter().all(|&n| n > 40), "{count:?}");
    }

    /// The halo is 0 at the masks' edge and beyond, full on the ring.
    #[test]
    fn the_halo_stays_inside_the_square() {
        assert_eq!(GLOW[(56 * 56) / 16], 0);
        assert_eq!(GLOW[(30 * 30) / 16], 255);
        assert_eq!(GLOW[(5 * 5) / 16], 0);
        assert!(GLOW[(48 * 48) / 16] > 0 && GLOW[(48 * 48) / 16] < 255);
    }
}
