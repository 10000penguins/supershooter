//! The hero: points joined by fixed-length bones (Verlet physics), plus weak
//! "muscles" that hold the pose. Movement swings the arms, and the arms aim.

use crate::game::{FLOOR, W};
use crate::vec2::{Vec2, v};

pub const HEAD: usize = 0;
pub const NECK: usize = 1;
pub const HIP: usize = 2;
pub const ELBOWS: [usize; 2] = [3, 4];
pub const HANDS: [usize; 2] = [5, 6];
const KNEES: [usize; 2] = [7, 8];
const FEET: [usize; 2] = [9, 10];
const JOINTS: usize = 11;

/// (joint, joint, length)
pub const BONES: [(usize, usize, f32); 10] = [
    (HEAD, NECK, 14.0),
    (NECK, HIP, 30.0),
    (NECK, 3, 17.0),
    (NECK, 4, 17.0),
    (3, 5, 17.0),
    (4, 6, 17.0),
    (HIP, 7, 18.0),
    (HIP, 8, 18.0),
    (7, 9, 18.0),
    (8, 10, 18.0),
];
pub const HEAD_RADIUS: f32 = 9.0;
const LIMB_RADIUS: f32 = 2.5;

const SPEED: f32 = 4.2;
const BRACED_SPEED: f32 = 2.2;
const GRAVITY: f32 = 0.3;

pub struct Ragdoll {
    pub joints: [Vec2; JOINTS],
    previous: [Vec2; JOINTS],
    /// The point the neck hangs from; this is what the player steers.
    anchor: Vec2,
    pub velocity: Vec2,
}

impl Ragdoll {
    pub fn new(at: Vec2) -> Self {
        let offsets = [
            v(0.0, -14.0), v(0.0, 0.0), v(0.0, 30.0),
            v(-12.0, -12.0), v(12.0, -12.0), v(-16.0, -28.0), v(16.0, -28.0),
            v(-6.0, 47.0), v(6.0, 47.0), v(-8.0, 65.0), v(8.0, 65.0),
        ];
        let joints = offsets.map(|o| at + o);
        Ragdoll { joints, previous: joints, anchor: at, velocity: Vec2::default() }
    }

    /// `steer` has length 0..=1. A limp ragdoll has no muscles and just falls.
    pub fn step(&mut self, steer: Vec2, braced: bool, limp: bool) {
        for i in 0..JOINTS {
            let arm = ELBOWS.contains(&i) || HANDS.contains(&i);
            let drag = if limp { 0.99 } else if arm && braced { 0.6 } else { 0.95 };
            let motion = (self.joints[i] - self.previous[i]) * drag;
            self.previous[i] = self.joints[i];
            self.joints[i] += motion + v(0.0, GRAVITY);
        }
        if !limp {
            let speed = if braced { BRACED_SPEED } else { SPEED };
            self.velocity += (steer * speed - self.velocity) * 0.16;
            self.anchor += self.velocity;
            self.anchor.x = self.anchor.x.clamp(20.0, W - 20.0);
            self.anchor.y = self.anchor.y.clamp(70.0, FLOOR - 66.0);
            self.flex(braced);
        }
        for _ in 0..10 {
            for (a, b, length) in BONES {
                // The torso is heavy: limbs follow it more than they drag it.
                let weight = |i| if i == NECK || i == HIP { 0.2 } else { 1.0 };
                let (wa, wb) = (weight(a), weight(b));
                let d = self.joints[b] - self.joints[a];
                let fix = d.unit() * ((d.len() - length) / (wa + wb));
                self.joints[a] += fix * wa;
                self.joints[b] -= fix * wb;
            }
            for (i, j) in self.joints.iter_mut().enumerate() {
                j.x = j.x.clamp(4.0, W - 4.0);
                if j.y > FLOOR {
                    j.y = FLOOR;
                    // Floor friction.
                    self.previous[i].x += (j.x - self.previous[i].x) * 0.1;
                }
            }
        }
    }

    fn flex(&mut self, braced: bool) {
        self.pull(NECK, self.anchor, 0.5);
        let neck = self.joints[NECK];
        self.pull(HEAD, neck + v(0.0, -14.0), 0.25);
        self.pull(HIP, neck + v(0.0, 30.0), 0.04);
        for (side, sign) in [(0, -1.0), (1, 1.0)] {
            // Loose arms are held up just enough to flop about.
            let (strength, lean) = if braced { (0.4, 0.0) } else { (0.06, 0.25) };
            let shoulder = neck + v(sign * 9.0, -14.0);
            self.pull(ELBOWS[side], shoulder, strength);
            self.pull(HANDS[side], shoulder + v(sign * 17.0 * lean, -17.0), strength);
            // Barely enough to keep the legs apart.
            let hip = self.joints[HIP];
            self.pull(KNEES[side], hip + v(sign * 8.0, 16.0), 0.03);
            self.pull(FEET[side], hip + v(sign * 12.0, 33.0), 0.03);
        }
    }

    fn pull(&mut self, joint: usize, target: Vec2, strength: f32) {
        let d = target - self.joints[joint];
        self.joints[joint] += d * strength;
    }

    /// Where each arm's shots leave, and in which direction.
    pub fn muzzles(&self) -> [(Vec2, Vec2); 2] {
        [0, 1].map(|s| {
            let hand = self.joints[HANDS[s]];
            (hand, (hand - self.joints[ELBOWS[s]]).unit())
        })
    }

    /// Changes one joint's speed.
    pub fn kick(&mut self, joint: usize, by: Vec2) {
        self.previous[joint] -= by;
    }

    /// Knocks the whole body, and the struck joint hardest.
    pub fn knock(&mut self, joint: usize, by: Vec2) {
        self.velocity += by * 0.5;
        self.kick(joint, by * 2.0);
    }

    /// The joint nearest to a circle that touches the body, if it does.
    pub fn touched_by(&self, at: Vec2, radius: f32) -> Option<usize> {
        if (at - self.joints[HEAD]).len() < HEAD_RADIUS + radius {
            return Some(HEAD);
        }
        let j = &self.joints;
        BONES
            .iter()
            .find(|(a, b, _)| at.distance_to_segment(j[*a], j[*b]) < LIMB_RADIUS + radius)
            .map(|&(a, b, _)| if (at - j[a]).len() < (at - j[b]).len() { a } else { b })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn worst_stretch(r: &Ragdoll) -> f32 {
        BONES.iter().map(|&(a, b, l)| ((r.joints[a] - r.joints[b]).len() / l - 1.0).abs()).fold(0.0, f32::max)
    }

    #[test]
    fn hovers_in_place_with_arms_up() {
        for braced in [false, true] {
            let mut r = Ragdoll::new(v(320.0, 300.0));
            for _ in 0..600 {
                r.step(Vec2::default(), braced, false);
            }
            assert!((r.joints[NECK] - v(320.0, 300.0)).len() < 8.0);
            for (_, dir) in r.muzzles() {
                assert!(dir.y < -0.85, "braced {braced}: {dir:?}");
            }
        }
    }

    #[test]
    fn moving_swings_loose_arms_more_than_braced_ones() {
        let swing = |braced| {
            let mut r = Ragdoll::new(v(320.0, 300.0));
            let mut most: f32 = 0.0;
            for t in 0..400 {
                let dx = if t / 25 % 2 == 0 { 1.0 } else { -1.0 };
                r.step(v(dx, 0.0), braced, false);
                most = r.muzzles().iter().fold(most, |m, (_, d)| m.max(d.x.abs()));
            }
            most
        };
        let (loose, braced) = (swing(false), swing(true));
        assert!(loose > 0.45 && braced < loose * 0.7, "loose {loose}, braced {braced}");
    }

    #[test]
    fn survives_violence() {
        let mut r = Ragdoll::new(v(320.0, 300.0));
        for t in 0..3000usize {
            r.knock(t % JOINTS, Vec2::from_angle(t as f32) * 8.0);
            r.step(Vec2::from_angle(t as f32 * 0.03), false, t > 1500);
            for j in r.joints {
                assert!((0.0..=W).contains(&j.x) && j.y <= FLOOR + 0.01 && j.y > -400.0, "{j:?}");
            }
        }
        for _ in 0..600 {
            r.step(Vec2::default(), false, true);
        }
        assert!(worst_stretch(&r) < 0.1);
        assert!(r.joints.iter().all(|j| j.y > FLOOR - 40.0), "a limp body ends up on the floor");
    }
}
