use std::ops::{Add, AddAssign, Mul, Sub, SubAssign};

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

pub const fn v(x: f32, y: f32) -> Vec2 {
    Vec2 { x, y }
}

impl Vec2 {
    pub fn from_angle(a: f32) -> Vec2 {
        v(a.cos(), a.sin())
    }

    pub fn angle(self) -> f32 {
        self.y.atan2(self.x)
    }

    /// Turned clockwise (y points down) by an angle.
    pub fn rotated(self, angle: f32) -> Vec2 {
        let (sin, cos) = angle.sin_cos();
        v(self.x * cos - self.y * sin, self.x * sin + self.y * cos)
    }

    pub fn len(self) -> f32 {
        self.x.hypot(self.y)
    }

    pub fn dot(self, o: Vec2) -> f32 {
        self.x * o.x + self.y * o.y
    }

    /// Length 1, or zero for a zero vector.
    pub fn unit(self) -> Vec2 {
        let len = self.len();
        if len > 0.0 { self * (1.0 / len) } else { self }
    }

    /// Distance from this point to the line segment a-b.
    pub fn distance_to_segment(self, a: Vec2, b: Vec2) -> f32 {
        let ab = b - a;
        let t = ((self - a).dot(ab) / ab.dot(ab).max(1e-6)).clamp(0.0, 1.0);
        (self - (a + ab * t)).len()
    }
}

impl Add for Vec2 {
    type Output = Vec2;
    fn add(self, o: Vec2) -> Vec2 {
        v(self.x + o.x, self.y + o.y)
    }
}

impl Sub for Vec2 {
    type Output = Vec2;
    fn sub(self, o: Vec2) -> Vec2 {
        v(self.x - o.x, self.y - o.y)
    }
}

impl Mul<f32> for Vec2 {
    type Output = Vec2;
    fn mul(self, k: f32) -> Vec2 {
        v(self.x * k, self.y * k)
    }
}

impl AddAssign for Vec2 {
    fn add_assign(&mut self, o: Vec2) {
        *self = *self + o;
    }
}

impl SubAssign for Vec2 {
    fn sub_assign(&mut self, o: Vec2) {
        *self = *self - o;
    }
}
