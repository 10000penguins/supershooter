//! PC test window with keyboard controls.

use crate::canvas::{Canvas, HEIGHT, WIDTH};
use crate::platform::Controls;
use minifb::{Key, Window, WindowOptions};

pub struct Platform {
    window: Window,
}

impl Platform {
    pub fn new() -> Result<Self, String> {
        let window = Window::new("Supershooter", WIDTH, HEIGHT, WindowOptions::default())
            .map_err(|e| e.to_string())?;
        Ok(Platform { window })
    }

    pub fn controls(&mut self) -> Controls {
        let key = |k| self.window.is_key_down(k);
        let axis = |neg, pos| key(pos) as i32 as f32 - key(neg) as i32 as f32;
        Controls {
            dx: axis(Key::A, Key::D),
            dy: axis(Key::W, Key::S),
            aim_x: axis(Key::Left, Key::Right),
            aim_y: axis(Key::Up, Key::Down),
            brace: key(Key::LeftShift),
            start: key(Key::Enter),
            confirm: key(Key::Space),
            back: key(Key::Backspace),
            quit: key(Key::Escape) || !self.window.is_open(),
        }
    }

    pub fn present(&mut self, canvas: &Canvas) -> Result<(), String> {
        self.window.update_with_buffer(&canvas.pixels, WIDTH, HEIGHT).map_err(|e| e.to_string())
    }
}
