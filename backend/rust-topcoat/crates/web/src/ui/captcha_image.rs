//! Draws the sum of a [`app_domain::captcha`] as a PNG, anew for each form:
//! every sign gets its own place, size, tilt and colour, with lines and dots
//! over it.

use app_domain::captcha::Sum;
use uuid::Uuid;

pub const WIDTH: u16 = 220;
pub const HEIGHT: u16 = 70;

/// 5×7 dots each, one byte per row, the left dot in the highest of 5 bits.
fn glyph(sign: char) -> [u8; 7] {
    match sign {
        '0' => [0x0e, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0e],
        '1' => [0x04, 0x0c, 0x04, 0x04, 0x04, 0x04, 0x0e],
        '2' => [0x0e, 0x11, 0x01, 0x06, 0x08, 0x10, 0x1f],
        '3' => [0x0e, 0x11, 0x01, 0x06, 0x01, 0x11, 0x0e],
        '4' => [0x02, 0x06, 0x0a, 0x12, 0x1f, 0x02, 0x02],
        '5' => [0x1f, 0x10, 0x1e, 0x01, 0x01, 0x11, 0x0e],
        '6' => [0x06, 0x08, 0x10, 0x1e, 0x11, 0x11, 0x0e],
        '7' => [0x1f, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08],
        '8' => [0x0e, 0x11, 0x11, 0x0e, 0x11, 0x11, 0x0e],
        '9' => [0x0e, 0x11, 0x11, 0x0f, 0x01, 0x02, 0x0c],
        '+' => [0x00, 0x04, 0x04, 0x1f, 0x04, 0x04, 0x00],
        '-' => [0x00, 0x00, 0x00, 0x1f, 0x00, 0x00, 0x00],
        '=' => [0x00, 0x00, 0x1f, 0x00, 0x1f, 0x00, 0x00],
        '?' => [0x0e, 0x11, 0x01, 0x02, 0x04, 0x00, 0x04],
        _ => [0; 7],
    }
}

/// How much of the dot grid covers a point, with soft edges between dots.
fn coverage(rows: [u8; 7], x: f32, y: f32) -> f32 {
    let dot = |column: i32, row: i32| -> f32 {
        let inside = (0..5).contains(&column) && (0..7).contains(&row);
        let set = inside && rows[row.unsigned_abs() as usize] >> (4 - column) & 1 == 1;
        if set { 1.0 } else { 0.0 }
    };
    #[allow(clippy::cast_possible_truncation, reason = "a few dots")]
    let (column, row) = ((x - 0.5).floor() as i32, (y - 0.5).floor() as i32);
    let (dx, dy) = (x - 0.5 - x_of(column), y - 0.5 - x_of(row));
    let top = dot(column, row) * (1.0 - dx) + dot(column + 1, row) * dx;
    let bottom = dot(column, row + 1) * (1.0 - dx) + dot(column + 1, row + 1) * dx;
    let value = top * (1.0 - dy) + bottom * dy;
    // A steep step makes a shape with an edge, not a blur; below the half, so
    // dots that only touch at a corner still join.
    ((value - 0.28) * 6.0).clamp(0.0, 1.0)
}

#[allow(clippy::cast_precision_loss, reason = "a few dots")]
fn x_of(index: i32) -> f32 {
    index as f32
}

/// Random numbers for the look; the sum itself is made elsewhere.
struct Dice(u64);

impl Dice {
    fn new() -> Self {
        Self(Uuid::new_v4().as_u64_pair().0)
    }

    /// Between `from` and `to`.
    fn roll(&mut self, from: f32, to: f32) -> f32 {
        // SplitMix64.
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        let part = u16::try_from((z ^ (z >> 31)) >> 48).unwrap_or(0);
        from + (to - from) * f32::from(part) / f32::from(u16::MAX)
    }

    fn colour(&mut self, from: f32, to: f32) -> [f32; 3] {
        [
            self.roll(from, to),
            self.roll(from, to),
            self.roll(from, to),
        ]
    }
}

struct Canvas(Vec<[f32; 3]>);

impl Canvas {
    fn paint(&mut self, x: u16, y: u16, colour: [f32; 3], amount: f32) {
        let index = usize::from(y) * usize::from(WIDTH) + usize::from(x);
        for (pixel, colour) in self.0[index].iter_mut().zip(colour) {
            *pixel += (colour - *pixel) * amount;
        }
    }

    fn each(&mut self, colour: [f32; 3], amount: impl Fn(f32, f32) -> f32) {
        for y in 0..HEIGHT {
            for x in 0..WIDTH {
                let amount = amount(f32::from(x), f32::from(y));
                if amount > 0.0 {
                    self.paint(x, y, colour, amount);
                }
            }
        }
    }

    fn png(&self) -> Result<Vec<u8>, png::EncodingError> {
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "colours are between 0 and 255"
        )]
        let bytes: Vec<u8> = self.0.iter().flatten().map(|part| *part as u8).collect();
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, WIDTH.into(), HEIGHT.into());
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header()?;
        writer.write_image_data(&bytes)?;
        writer.finish()?;
        Ok(out)
    }
}

/// A new picture of `sum`; never the same twice.
pub fn draw(sum: Sum) -> Result<Vec<u8>, png::EncodingError> {
    let mut dice = Dice::new();
    let paper = dice.colour(228.0, 250.0);
    let mut canvas = Canvas(vec![paper; usize::from(WIDTH) * usize::from(HEIGHT)]);

    let mut centre = 26.0;
    for sign in sum.text().chars() {
        let rows = glyph(sign);
        let size = dice.roll(4.6, 6.2);
        let (sin, cos) = dice.roll(-0.35, 0.35).sin_cos();
        let (cx, cy) = (centre + dice.roll(-4.0, 4.0), 35.0 + dice.roll(-7.0, 7.0));
        let ink = dice.colour(0.0, 110.0);
        canvas.each(ink, |x, y| {
            let (dx, dy) = ((x - cx) / size, (y - cy) / size);
            coverage(rows, dx * cos + dy * sin + 2.5, dy * cos - dx * sin + 3.5)
        });
        centre += 42.0;
    }
    for _ in 0..4 {
        let (height, swing) = (dice.roll(12.0, 58.0), dice.roll(4.0, 14.0));
        let (length, shift) = (dice.roll(18.0, 45.0), dice.roll(0.0, 6.0));
        let colour = dice.colour(110.0, 200.0);
        canvas.each(colour, |x, y| {
            let line = height + swing * (x / length + shift).sin();
            (1.4 - (y - line).abs()).clamp(0.0, 0.75)
        });
    }
    for _ in 0..90 {
        let (x, y) = (dice.roll(1.0, 218.0), dice.roll(1.0, 68.0));
        let colour = dice.colour(60.0, 200.0);
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "inside the picture"
        )]
        canvas.paint(x as u16, y as u16, colour, 0.8);
    }
    canvas.png()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SUM: Sum = Sum {
        left: 4,
        right: 3,
        minus: false,
    };

    #[test]
    fn the_same_sum_never_looks_the_same() {
        let (one, two) = (draw(SUM).unwrap(), draw(SUM).unwrap());
        assert!(one.starts_with(b"\x89PNG"));
        assert_ne!(one, two);
        assert!(one.len() < 40_000, "{} bytes", one.len());
    }

    /// `cargo test -p app-web --lib save_examples -- --ignored`, then look at
    /// `target/captcha-*.png`.
    #[test]
    #[ignore = "writes files to look at"]
    fn save_examples() {
        for (number, (left, right, minus)) in
            [(4, 3, false), (9, 6, true), (8, 5, false), (7, 2, true)]
                .into_iter()
                .enumerate()
        {
            let picture = draw(Sum { left, right, minus }).unwrap();
            let target = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target");
            std::fs::write(format!("{target}/captcha-{number}.png"), picture).unwrap();
        }
    }

    #[test]
    fn every_sign_can_be_drawn() {
        for sign in "0123456789+-=?".chars() {
            assert_ne!(glyph(sign), [0; 7], "{sign}");
        }
    }
}
