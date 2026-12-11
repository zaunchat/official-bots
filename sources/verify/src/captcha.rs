//! The picture challenge: a short code of letters and digits that are hard to mistake for one
//! another, drawn by the bot itself into a small grayscale PNG with each character tilted and
//! shifted, the whole picture warped, and lines and dots across it. No host calls; tested
//! natively.

use zaun_bot::Rng;

use crate::png;

/// The characters a code uses: none that look alike (no 0/O/Q, 1/I/L, 2/Z, 5/S, 6/G, 8/B, U/V).
pub const ALPHABET: &str = "ACDEFHJKMNPRTWXY3479";

/// The picture's size, in pixels.
pub const WIDTH: u32 = 200;
pub const HEIGHT: u32 = 70;

/// How many characters a code has: more while the community is under a raid.
#[must_use]
pub const fn length(strict: bool) -> usize {
    if strict { 6 } else { 5 }
}

/// A new code of `len` characters from [`ALPHABET`].
#[must_use]
pub fn code(rng: &mut Rng, len: usize) -> String {
    let chars: Vec<char> = ALPHABET.chars().collect();
    (0..len).filter_map(|_| rng.pick(&chars).copied()).collect()
}

/// What a member typed, as it is compared: capitals, without spaces or dashes.
#[must_use]
pub fn normalize(typed: &str) -> String {
    typed
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .flat_map(char::to_uppercase)
        .collect()
}

/// Whether `typed` is `code`.
#[must_use]
pub fn matches(code: &str, typed: &str) -> bool {
    normalize(typed) == normalize(code)
}

/// A 5×7 bitmap of `c`: seven rows, the left pixel in bit 4.
fn glyph(c: char) -> [u8; 7] {
    match c {
        'A' => [0x0e, 0x11, 0x11, 0x1f, 0x11, 0x11, 0x11],
        'C' => [0x0f, 0x10, 0x10, 0x10, 0x10, 0x10, 0x0f],
        'D' => [0x1e, 0x11, 0x11, 0x11, 0x11, 0x11, 0x1e],
        'E' => [0x1f, 0x10, 0x10, 0x1e, 0x10, 0x10, 0x1f],
        'F' => [0x1f, 0x10, 0x10, 0x1e, 0x10, 0x10, 0x10],
        'H' => [0x11, 0x11, 0x11, 0x1f, 0x11, 0x11, 0x11],
        'J' => [0x07, 0x02, 0x02, 0x02, 0x02, 0x12, 0x0c],
        'K' => [0x11, 0x12, 0x14, 0x18, 0x14, 0x12, 0x11],
        'M' => [0x11, 0x1b, 0x15, 0x15, 0x11, 0x11, 0x11],
        'N' => [0x11, 0x19, 0x15, 0x13, 0x11, 0x11, 0x11],
        'P' => [0x1e, 0x11, 0x11, 0x1e, 0x10, 0x10, 0x10],
        'R' => [0x1e, 0x11, 0x11, 0x1e, 0x14, 0x12, 0x11],
        'T' => [0x1f, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        'W' => [0x11, 0x11, 0x11, 0x15, 0x15, 0x15, 0x0a],
        'X' => [0x11, 0x11, 0x0a, 0x04, 0x0a, 0x11, 0x11],
        'Y' => [0x11, 0x11, 0x0a, 0x04, 0x04, 0x04, 0x04],
        '3' => [0x1e, 0x01, 0x01, 0x0e, 0x01, 0x01, 0x1e],
        '4' => [0x02, 0x06, 0x0a, 0x12, 0x1f, 0x02, 0x02],
        '7' => [0x1f, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08],
        '9' => [0x0e, 0x11, 0x11, 0x0f, 0x01, 0x01, 0x0e],
        _ => [0; 7],
    }
}

/// A float in `[lo, hi)` from `rng`.
fn uniform(rng: &mut Rng, lo: f64, hi: f64) -> f64 {
    #[allow(clippy::cast_precision_loss)]
    let x = (rng.next_u64() >> 11) as f64 / (1_u64 << 53) as f64;
    lo + (hi - lo) * x
}

/// A byte in `[lo, hi]` from `rng`.
fn shade(rng: &mut Rng, lo: u8, hi: u8) -> u8 {
    u8::try_from(rng.range(i64::from(lo), i64::from(hi))).unwrap_or(lo)
}

/// Whether glyph cell `(col, row)` is ink (outside the glyph: no).
fn cell_on(bits: &[u8; 7], col: i64, row: i64) -> bool {
    (0..5).contains(&col)
        && (0..7).contains(&row)
        && usize::try_from(row).is_ok_and(|r| bits[r] & (0x10 >> col) != 0)
}

/// Whether the point `(col, row)` of a glyph, in cell units, is ink: inside an inked cell, or
/// on the stroke between two inked cells that touch only at a corner, so a diagonal stays one
/// line when the glyph is tilted instead of breaking into squares.
#[allow(clippy::cast_possible_truncation)]
fn inked(bits: &[u8; 7], col: f64, row: f64) -> bool {
    if cell_on(bits, col.floor() as i64, row.floor() as i64) {
        return true;
    }
    // The 2×2 block of cells whose centres surround the point.
    let (c0, r0) = ((col - 0.5).floor(), (row - 0.5).floor());
    let (x, y) = (col - (c0 + 0.5), row - (r0 + 0.5));
    let (c, r) = (c0 as i64, r0 as i64);
    let reach = 0.45 * std::f64::consts::SQRT_2;
    (cell_on(bits, c, r) && cell_on(bits, c + 1, r + 1) && (x - y).abs() < reach)
        || (cell_on(bits, c + 1, r) && cell_on(bits, c, r + 1) && (x + y - 1.0).abs() < reach)
}

/// The pixels of `code`, row by row (`WIDTH` × `HEIGHT`, 0 black to 255 white).
#[must_use]
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    clippy::cast_possible_wrap
)]
pub fn pixels(code: &str, rng: &mut Rng) -> Vec<u8> {
    let (w, h) = (WIDTH as usize, HEIGHT as usize);
    let mut canvas: Vec<u8> = (0..w * h).map(|_| shade(rng, 225, 255)).collect();
    let chars: Vec<char> = code.chars().collect();
    let slot = (WIDTH as f64 - 20.0) / chars.len().max(1) as f64;
    let cell = 5.0;
    for (i, c) in chars.iter().enumerate() {
        let bits = glyph(*c);
        let cx = 10.0 + slot * (i as f64 + 0.5) + uniform(rng, -3.0, 3.0);
        let cy = HEIGHT as f64 / 2.0 + uniform(rng, -7.0, 7.0);
        let angle = uniform(rng, -0.4, 0.4);
        let shear = uniform(rng, -0.25, 0.25);
        let scale = uniform(rng, 0.9, 1.15);
        let ink = shade(rng, 15, 90);
        let (sin, cos) = angle.sin_cos();
        let reach = 24.0;
        let (x0, x1) = (
            (cx - reach).max(0.0) as usize,
            ((cx + reach) as usize).min(w),
        );
        let (y0, y1) = (
            (cy - reach).max(0.0) as usize,
            ((cy + reach) as usize).min(h),
        );
        for y in y0..y1 {
            for x in x0..x1 {
                let (dx, dy) = (x as f64 - cx, y as f64 - cy);
                let v = (-dx * sin + dy * cos) / scale;
                let u = (dx * cos + dy * sin) / scale + shear * v;
                let col = (u + 2.5 * cell) / cell;
                let row = (v + 3.5 * cell) / cell;
                if inked(&bits, col, row) {
                    canvas[y * w + x] = ink;
                }
            }
        }
    }
    // Lines across the text.
    for _ in 0..4 {
        let (mut x, mut y) = (
            uniform(rng, 0.0, 20.0),
            uniform(rng, 5.0, HEIGHT as f64 - 5.0),
        );
        let slope = uniform(rng, -0.35, 0.35);
        let wave = uniform(rng, 2.0, 8.0);
        let phase = uniform(rng, 0.0, std::f64::consts::TAU);
        let ink = shade(rng, 40, 120);
        while x < WIDTH as f64 - 2.0 {
            let yy = y + wave * (x / 23.0 + phase).sin();
            for t in 0..2 {
                let (px, py) = (x as usize, yy as isize + t);
                if py >= 0 && (py as usize) < h {
                    canvas[py as usize * w + px] = ink;
                }
            }
            x += 1.0;
            y += slope;
        }
    }
    // Specks.
    for _ in 0..700 {
        let i = rng.below((w * h) as u64) as usize;
        canvas[i] = shade(rng, 50, 200);
    }
    // The whole picture warped.
    let (p1, p2) = (
        uniform(rng, 0.0, std::f64::consts::TAU),
        uniform(rng, 0.0, std::f64::consts::TAU),
    );
    let (a1, a2) = (uniform(rng, 1.5, 3.5), uniform(rng, 1.0, 2.5));
    let mut out = vec![255_u8; w * h];
    for y in 0..h {
        for x in 0..w {
            let sx = x as f64 + a1 * (y as f64 / 7.0 + p1).sin();
            let sy = y as f64 + a2 * (x as f64 / 13.0 + p2).sin();
            let (sx, sy) = (sx.round() as isize, sy.round() as isize);
            if sx >= 0 && sy >= 0 && (sx as usize) < w && (sy as usize) < h {
                out[y * w + x] = canvas[sy as usize * w + sx as usize];
            }
        }
    }
    out
}

/// `code` drawn as a PNG.
#[must_use]
pub fn render(code: &str, rng: &mut Rng) -> Vec<u8> {
    png::grayscale(WIDTH, HEIGHT, &pixels(code, rng))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_use_only_the_clear_characters() {
        let mut rng = Rng::seeded(7);
        for _ in 0..200 {
            let c = code(&mut rng, 6);
            assert_eq!(c.chars().count(), 6);
            assert!(c.chars().all(|ch| ALPHABET.contains(ch)), "{c}");
        }
        for bad in [
            '0', 'O', '1', 'I', 'L', '5', 'S', '8', 'B', '2', 'Z', 'G', '6', 'U', 'V',
        ] {
            assert!(!ALPHABET.contains(bad), "{bad}");
        }
        // Every character of the alphabet has a glyph.
        assert!(ALPHABET.chars().all(|c| glyph(c) != [0; 7]));
        assert_eq!(length(false), 5);
        assert_eq!(length(true), 6);
    }

    #[test]
    fn diagonal_strokes_are_joined() {
        let x = glyph('X');
        // Between the cells (col 0, row 1) and (col 1, row 2) of an X, on the diagonal: ink.
        assert!(inked(&x, 1.0, 2.0));
        assert!(inked(&x, 0.9, 1.9));
        assert!(
            !cell_on(&x, 0, 2) && !cell_on(&x, 1, 1),
            "both corners are empty cells"
        );
        // Off it, in an empty cell: none.
        assert!(!inked(&x, 1.9, 0.2));
        // Two cells side by side are never joined across an empty corner.
        assert!(!inked(&glyph('T'), 0.5, 1.5));
    }

    #[test]
    fn answers_are_compared_loosely() {
        assert!(matches("AC3K9", "ac3k9"));
        assert!(matches("AC3K9", " AC 3-K9 "));
        assert!(!matches("AC3K9", "AC3K"));
        assert!(!matches("AC3K9", "AC3K99"));
    }

    #[test]
    fn the_picture_is_a_valid_small_png() {
        let png = render("AC3K9", &mut Rng::seeded(1));
        let (w, h, raw) = crate::png::tests::decode(&png);
        assert_eq!((w, h), (WIDTH, HEIGHT));
        assert!(png.len() < 16_000, "{} bytes", png.len());
        // There is ink: a fair share of dark pixels.
        let dark = raw.iter().filter(|p| **p < 100).count();
        assert!(dark > 400, "{dark} dark pixels");
    }

    #[test]
    fn different_codes_and_draws_differ() {
        let a = pixels("AC3K9", &mut Rng::seeded(1));
        let b = pixels("XYW74", &mut Rng::seeded(1));
        let c = pixels("AC3K9", &mut Rng::seeded(2));
        assert_ne!(a, b);
        assert_ne!(a, c);
        // The same code and seed draw the same picture.
        assert_eq!(a, pixels("AC3K9", &mut Rng::seeded(1)));
    }
}
