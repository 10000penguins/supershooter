//! A 640x480 software canvas. Colours are 0xRRGGBB.

use crate::game::{H, W};
use crate::vec2::Vec2;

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

    /// Line with round, soft ends. With `a == b` it is a dot.
    pub fn line(&mut self, a: Vec2, b: Vec2, width: f32, color: u32) {
        let r = width / 2.0;
        let (w, h) = ((a.x - b.x).abs() + width + 2.0, (a.y - b.y).abs() + width + 2.0);
        let (left, right) = span((a.x + b.x) / 2.0, w, WIDTH);
        let (top, bottom) = span((a.y + b.y) / 2.0, h, HEIGHT);
        for row in top..bottom {
            let cover = |col: usize| {
                let at = Vec2 { x: col as f32 + 0.5, y: row as f32 + 0.5 };
                (r + 0.5 - at.distance_to_segment(a, b)).clamp(0.0, 1.0)
            };
            let pixels = &mut self.pixels[row * WIDTH..][..WIDTH];
            // Work inwards from both ends. The shape has no dents, so all that
            // lies between two fully covered pixels is covered too.
            let (mut first, mut last) = (left, right);
            while first < last {
                let part = cover(first);
                if part >= 1.0 {
                    break;
                }
                pixels[first] = mix(pixels[first], color, (part * 256.0) as u32);
                first += 1;
            }
            while first < last {
                let part = cover(last - 1);
                if part >= 1.0 {
                    break;
                }
                last -= 1;
                pixels[last] = mix(pixels[last], color, (part * 256.0) as u32);
            }
            pixels[first..last].fill(color);
        }
    }

    /// Long straight strip with hard edges and square ends. Much cheaper than
    /// `line` for something that crosses the whole screen.
    pub fn beam(&mut self, a: Vec2, b: Vec2, width: f32, color: u32) {
        let d = (b - a).unit();
        let length = (b - a).len();
        let top = (a.y.min(b.y) - width).clamp(0.0, H) as usize;
        let bottom = (a.y.max(b.y) + width + 1.0).clamp(0.0, H) as usize;
        for row in top..bottom {
            let y = row as f32 + 0.5 - a.y;
            // Both conditions are linear in x, so each gives a range of x:
            // 0 <= x*d.x + y*d.y <= length, and |x*d.y - y*d.x| <= width/2.
            let along = solve(d.x, y * d.y, 0.0, length);
            let across = solve(d.y, -y * d.x, -width / 2.0, width / 2.0);
            let left = (along.0.max(across.0) + a.x).round().clamp(0.0, W) as usize;
            let right = (along.1.min(across.1) + a.x).round().clamp(0.0, W) as usize;
            if left < right {
                self.pixels[row * WIDTH..][left..right].fill(color);
            }
        }
    }

    /// Text (A-Z, 0-9, and + - . : ! < >) in a 3x5 pixel font enlarged `scale`
    /// times. `align` says which part of the text is at `x`: 0.0 left,
    /// 0.5 middle, 1.0 right.
    pub fn text(&mut self, text: &str, x: f32, top: f32, scale: f32, align: f32, color: u32) {
        let width = (text.len() as f32 * 4.0 - 1.0) * scale;
        let left = (x - width * align).round();
        for (i, letter) in text.bytes().enumerate() {
            for (row, bits) in glyph(letter).iter().enumerate() {
                for col in 0..3 {
                    if bits & (4 >> col) != 0 {
                        let px = left + (i as f32 * 4.0 + col as f32 + 0.5) * scale;
                        self.rect(px, top + (row as f32 + 0.5) * scale, scale, scale, color);
                    }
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

/// Range of x for which `low <= x * k + c <= high`.
fn solve(k: f32, c: f32, low: f32, high: f32) -> (f32, f32) {
    if k.abs() < 1e-5 {
        return if (low..=high).contains(&c) { (-1e6, 1e6) } else { (1e6, -1e6) };
    }
    let (p, q) = ((low - c) / k, (high - c) / k);
    (p.min(q), p.max(q))
}

/// Five rows of three pixels, each row an octal digit.
fn glyph(letter: u8) -> &'static [u8; 5] {
    const DIGITS: [&[u8; 5]; 10] = [
        b"75557", b"26227", b"71747", b"71717", b"55711", b"74717", b"74757", b"71111", b"75757", b"75717",
    ];
    const LETTERS: [&[u8; 5]; 26] = [
        b"25755", b"65656", b"34443", b"65556", b"74647", b"74644", b"34553", b"55755", b"72227",
        b"11152", b"55655", b"44447", b"57755", b"65555", b"25552", b"65644", b"25563", b"65655",
        b"34216", b"72222", b"55557", b"55552", b"55775", b"55255", b"55222", b"71247",
    ];
    // ASCII digits keep their value in the low bits, so rows can be used as is.
    match letter {
        b'0'..=b'9' => DIGITS[(letter - b'0') as usize],
        b'A'..=b'Z' => LETTERS[(letter - b'A') as usize],
        b'+' => b"02720",
        b'-' => b"00700",
        b'.' => b"00002",
        b'!' => b"22202",
        b'<' => b"12421",
        b'>' => b"42124",
        b':' => b"02020",
        _ => b"00000",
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
    fn beam_covers_the_right_pixels_at_any_angle() {
        let a = Vec2 { x: 320.0, y: 240.0 };
        for step in 0..32 {
            let b = a + Vec2::from_angle(step as f32 * std::f32::consts::TAU / 32.0) * 150.0;
            let mut c = Canvas::new();
            c.beam(a, b, 12.0, 1);
            let area = c.pixels.iter().sum::<u32>() as f32;
            assert!((area / (150.0 * 12.0) - 1.0).abs() < 0.05, "step {step}: {area}");
            let middle = (a + b) * 0.5;
            assert_eq!(c.pixels[middle.y as usize * WIDTH + middle.x as usize], 1);
        }
    }

    #[test]
    fn mix_reaches_both_ends() {
        assert_eq!(mix(0x123456, 0xabcdef, 0), 0x123456);
        assert_eq!(mix(0x123456, 0xabcdef, 256), 0xabcdef);
    }
}
