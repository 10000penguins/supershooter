//! A 640x480 software canvas. Colours are 0xRRGGBB.

use crate::game::{H, W};

pub const WIDTH: usize = W as usize;
pub const HEIGHT: usize = H as usize;

pub struct Canvas {
    pub pixels: Vec<u32>,
}

impl Canvas {
    pub fn new() -> Self {
        Canvas { pixels: vec![0; WIDTH * HEIGHT] }
    }

    pub fn clear(&mut self, color: u32) {
        self.pixels.fill(color);
    }

    /// Rectangle centred on (x, y); parts off the canvas are clipped.
    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: u32) {
        let (left, right) = span(x, w, WIDTH);
        let (top, bottom) = span(y, h, HEIGHT);
        for row in top..bottom {
            self.pixels[row * WIDTH..][left..right].fill(color);
        }
    }

    /// Filled circle with a soft edge.
    pub fn circle(&mut self, x: f32, y: f32, r: f32, color: u32) {
        let (left, right) = span(x, r * 2.0 + 2.0, WIDTH);
        let (top, bottom) = span(y, r * 2.0 + 2.0, HEIGHT);
        for row in top..bottom {
            let dy = row as f32 + 0.5 - y;
            for col in left..right {
                let dx = col as f32 + 0.5 - x;
                let cover = (r + 0.5 - (dx * dx + dy * dy).sqrt()).clamp(0.0, 1.0);
                let p = &mut self.pixels[row * WIDTH + col];
                *p = mix(*p, color, (cover * 256.0) as u32);
            }
        }
    }

    /// Blends the whole canvas towards `color`; `amount` is 0..=256.
    pub fn tint(&mut self, color: u32, amount: u32) {
        for p in &mut self.pixels {
            *p = mix(*p, color, amount);
        }
    }

    /// Number whose top right corner is at (right, top), in a 3x5 pixel font.
    pub fn number(&mut self, n: u32, right: f32, top: f32, color: u32) {
        const DIGITS: [u16; 10] = [
            0b111_101_101_101_111, 0b010_110_010_010_111, 0b111_001_111_100_111, 0b111_001_111_001_111,
            0b101_101_111_001_001, 0b111_100_111_001_111, 0b111_100_111_101_111, 0b111_001_001_001_001,
            0b111_101_111_101_111, 0b111_101_111_001_111,
        ];
        const PX: f32 = 3.0;
        for (i, digit) in n.to_string().bytes().rev().enumerate() {
            let left = right - (i as f32 * 4.0 + 3.0) * PX;
            for bit in 0..15 {
                if (DIGITS[(digit - b'0') as usize] >> (14 - bit)) & 1 == 1 {
                    let (col, row) = ((bit % 3) as f32 + 0.5, (bit / 3) as f32 + 0.5);
                    self.rect(left + col * PX, top + row * PX, PX, PX, color);
                }
            }
        }
    }

    pub fn save_ppm(&self, path: &str) -> std::io::Result<()> {
        let mut out = format!("P6 {WIDTH} {HEIGHT} 255\n").into_bytes();
        for p in &self.pixels {
            out.extend_from_slice(&p.to_be_bytes()[1..]);
        }
        std::fs::write(path, out)
    }
}

/// Pixel range covered by `size` centred on `center`, clipped to 0..limit.
fn span(center: f32, size: f32, limit: usize) -> (usize, usize) {
    let start = (center - size / 2.0).round();
    // Float to usize conversion turns negatives into 0.
    ((start as usize).min(limit), ((start + size).round() as usize).min(limit))
}

fn mix(from: u32, to: u32, amount: u32) -> u32 {
    let channel = |shift: u32| {
        let (a, b) = ((from >> shift) & 255, (to >> shift) & 255);
        ((a * (256 - amount) + b * amount) >> 8) << shift
    };
    channel(16) | channel(8) | channel(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shapes_are_clipped_at_every_edge() {
        let mut c = Canvas::new();
        for (x, y) in [(0.0, 0.0), (W, H), (-50.0, 20.0), (W + 50.0, H + 50.0), (20.0, -50.0)] {
            c.circle(x, y, 20.0, 0xffffff);
            c.rect(x, y, 30.0, 30.0, 0xff0000);
        }
        assert_eq!(c.pixels[0], 0xff0000);
        assert_eq!(c.pixels[WIDTH * HEIGHT - 1], 0xff0000);
        assert_eq!(c.pixels[WIDTH * 200 + 300], 0);
    }

    #[test]
    fn mix_reaches_both_ends() {
        assert_eq!(mix(0x123456, 0xabcdef, 0), 0x123456);
        assert_eq!(mix(0x123456, 0xabcdef, 256), 0xabcdef);
    }
}
