//! The hero: points joined by fixed-length bones (Verlet physics), plus weak
//! "muscles" that hold the pose. Movement swings the arms, and the arms aim.

use crate::game::{FLOOR, W};
use crate::vec2::{Vec2, v};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

pub const HEAD: usize = 0;
pub const NECK: usize = 1;
pub const HIP: usize = 2;
pub const ELBOWS: [usize; 2] = [3, 4];
pub const HANDS: [usize; 2] = [5, 6];
const KNEES: [usize; 2] = [7, 8];
const FEET: [usize; 2] = [9, 10];
const JOINTS: usize = 11;

// Body proportions in pixels. Everything else follows from these.
const NECK_LEN: f32 = 9.0;
const TORSO: f32 = 14.0;
const ARM: f32 = 9.5; // upper arm; the forearm is the same
const LEG: f32 = 9.0; // thigh; the shin is the same

/// (joint, joint, length)
pub const BONES: [(usize, usize, f32); 10] = [
    (HEAD, NECK, NECK_LEN),
    (NECK, HIP, TORSO),
    (NECK, 3, ARM),
    (NECK, 4, ARM),
    (3, 5, ARM),
    (4, 6, ARM),
    (HIP, 7, LEG),
    (HIP, 8, LEG),
    (7, 9, LEG),
    (8, 10, LEG),
];
pub const HEAD_RADIUS: f32 = 6.5;
const LIMB_RADIUS: f32 = 2.0;

const SPEED: f32 = 6.2;
const BRACED_SPEED: f32 = 3.4;
const GRAVITY: f32 = 0.25;
/// Muscle strength of the arms when not bracing: lower is floppier, but below
/// about 0.025 they can no longer hold themselves up.
const LOOSE: f32 = 0.15;
/// Muscle strength of the body and legs.
const BODY: f32 = 0.09;
/// How long limbs keep bouncing: 1.0 would be for ever.
const SPRING: f32 = 0.982;
/// How strongly a change of speed throws the body back.
const TRAIL: f32 = 1.5;
/// How quickly he straightens up again while moving on; 0.07 is about a second.
const RECOVER: f32 = 0.07;
/// Fastest the body swings round, in radians per frame.
const SWING: f32 = 0.24;
/// Neck height above the floor when standing on slightly spread legs.
const STANDING: f32 = TORSO + LEG * 1.8;

/// Joints that may not come closer than this, so that he bends but does not
/// fold in on himself: (joint, joint, smallest distance).
const LIMITS: [(usize, usize, f32); 7] = [
    (HEAD, HIP, (NECK_LEN + TORSO) * 0.85),
    (NECK, 7, (TORSO + LEG) * 0.75),
    (NECK, 8, (TORSO + LEG) * 0.75),
    (HIP, 9, LEG * 1.5),
    (HIP, 10, LEG * 1.5),
    (NECK, 9, (TORSO + LEG * 2.0) * 0.65),
    (NECK, 10, (TORSO + LEG * 2.0) * 0.65),
];

pub struct Ragdoll {
    pub joints: [Vec2; JOINTS],
    previous: [Vec2; JOINTS],
    /// The point the neck hangs from; this is what the player steers.
    anchor: Vec2,
    pub velocity: Vec2,
    /// Angle from the neck to the feet that the muscles aim for.
    heading: f32,
    /// The movement he has got used to. Only what differs from it bends him.
    settled: Vec2,
}

impl Ragdoll {
    pub fn new(at: Vec2) -> Self {
        let offsets = [
            v(0.0, -NECK_LEN), v(0.0, 0.0), v(0.0, TORSO),
            v(-6.0, -7.0), v(6.0, -7.0), v(-7.0, -16.0), v(7.0, -16.0),
            v(-3.0, TORSO + LEG), v(3.0, TORSO + LEG), v(-4.0, TORSO + LEG * 2.0), v(4.0, TORSO + LEG * 2.0),
        ];
        let joints = offsets.map(|o| at + o);
        Ragdoll { joints, previous: joints, anchor: at, velocity: Vec2::default(), heading: FRAC_PI_2, settled: Vec2::default() }
    }

    /// `steer` has length 0..=1. A limp ragdoll has no muscles and just falls.
    pub fn step(&mut self, steer: Vec2, braced: bool, limp: bool) {
        for i in 0..JOINTS {
            let arm = ELBOWS.contains(&i) || HANDS.contains(&i);
            let drag = if limp { 0.99 } else if arm && braced { 0.6 } else if arm { 0.94 } else { SPRING };
            let motion = (self.joints[i] - self.previous[i]) * drag;
            self.previous[i] = self.joints[i];
            self.joints[i] += motion + v(0.0, GRAVITY);
        }
        if !limp {
            let speed = if braced { BRACED_SPEED } else { SPEED };
            self.velocity += (steer * speed - self.velocity) * 0.2;
            let from = self.anchor;
            self.anchor += self.velocity;
            self.anchor.x = self.anchor.x.clamp(20.0, W - 20.0);
            self.anchor.y = self.anchor.y.clamp(70.0, FLOOR - 3.0);
            // Pushing against an edge is not movement.
            self.velocity = self.anchor - from;
            // Standing: unless pushed down, the legs lift him to full height.
            let height = FLOOR - self.anchor.y;
            if steer.y <= 0.0 && height < STANDING && self.on_his_feet() {
                self.anchor.y -= (STANDING - height) * 0.08;
            }
            // He gets used to stopping sooner than to moving.
            let rate = if self.velocity.len() < self.settled.len() { RECOVER * 3.0 } else { RECOVER };
            self.settled += (self.velocity - self.settled) * rate;
            self.flex(braced);
        }
        for _ in 0..10 {
            let bones = BONES.map(|b| (b, false));
            let limits = LIMITS.map(|l| (l, true));
            for ((a, b, length), only_push) in limits.into_iter().chain(bones) {
                // The torso is heavy: limbs follow it more than they drag it.
                let weight = |i| if i == NECK || i == HIP { 0.2 } else { 1.0 };
                let (wa, wb) = (weight(a), weight(b));
                let d = self.joints[b] - self.joints[a];
                if only_push && d.len() >= length {
                    continue;
                }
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

    fn on_his_feet(&self) -> bool {
        let body = self.joints[HIP] - self.joints[NECK];
        body.y > body.x.abs() * 1.5 && FEET.iter().any(|&f| self.joints[f].y > FLOOR - 2.0)
    }

    fn flex(&mut self, braced: bool) {
        self.pull(NECK, self.anchor, 0.5);
        let neck = self.joints[NECK];
        // Setting off throws the body out behind him: legs above him in a dive, to
        // the right when flying left. Then he straightens up again.
        let surge = self.velocity - self.settled;
        let wanted = (v(0.0, 1.0) - surge * TRAIL).angle();
        let turn = (wanted - self.heading + PI).rem_euclid(TAU) - PI;
        self.heading += turn.clamp(-SWING, SWING);
        let along = Vec2::from_angle(self.heading);
        let across = v(along.y, -along.x);
        self.pull(HEAD, neck - along * NECK_LEN, 0.2);
        self.pull(HIP, neck + along * TORSO, BODY);
        let hip = self.joints[HIP];

        for (i, sign) in [(0, -1.0), (1, 1.0)] {
            let (strength, lean) = if braced { (0.4, 0.0) } else { (LOOSE, 0.25) };
            let elbow = neck + v(sign * ARM * 0.85, -ARM * 0.55);
            self.pull(ELBOWS[i], elbow, strength);
            self.pull(HANDS[i], elbow + v(sign * ARM * lean, -ARM), strength);
            // Slightly apart, so that they do not look like one leg.
            let apart = across * (sign * 5.0);
            self.pull(KNEES[i], hip + along * LEG + apart, BODY * 0.6);
            self.pull(FEET[i], hip + along * (LEG * 2.0) + apart * 1.8, BODY * 0.4);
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

    #[test]
    fn crumples_against_the_floor_and_recovers() {
        for (direction, braced) in [(-1.0, false), (0.0, false), (1.0, false), (1.0, true)] {
            let mut r = Ragdoll::new(v(320.0, 300.0));
            for _ in 0..20 {
                r.step(v(direction, 0.0), braced, false);
            }
            for _ in 0..240 {
                r.step(v(0.0, 1.0), braced, false);
            }
            assert!(r.joints.iter().all(|j| j.y <= FLOOR + 0.01));
            // A crouch when dropping straight down, flatter when moving.
            let standing = TORSO + LEG * 2.0;
            assert!(r.joints[NECK].y > FLOOR - standing * 0.5, "gives way: {:?}", r.joints[NECK]);
            assert!(worst_stretch(&r) < 0.15, "stretched by {}", worst_stretch(&r));
            let before = r.joints;
            r.step(v(0.0, 1.0), braced, false);
            let shake = (0..JOINTS).map(|i| (r.joints[i] - before[i]).len()).fold(0.0, f32::max);
            assert!(shake < 0.5, "jitters by {shake}");

            for _ in 0..60 {
                r.step(v(0.0, -1.0), braced, false);
            }
            for _ in 0..300 {
                r.step(Vec2::default(), braced, false);
            }
            assert!(r.joints[HIP].y > r.joints[NECK].y + TORSO * 0.8, "upright again");
        }
    }

    impl Ragdoll {
        fn shift(&mut self, by: Vec2) {
            self.anchor += by;
            for j in self.joints.iter_mut().chain(&mut self.previous) {
                *j += by;
            }
        }
    }

    fn body_angle(r: &Ragdoll) -> f32 {
        let feet = (r.joints[FEET[0]] + r.joints[FEET[1]]) * 0.5 - r.joints[NECK];
        feet.x.atan2(feet.y).to_degrees()
    }

    #[test]
    fn legs_trail_at_first_then_straighten_up() {
        for step in 0..8 {
            let direction = Vec2::from_angle(step as f32 * TAU / 8.0);
            let mut r = Ragdoll::new(v(320.0, 250.0));
            let mut best = -1.0f32;
            for t in 0..100 {
                // Undo the travel, so that he never reaches an edge.
                r.shift(r.velocity * -1.0);
                r.step(direction, false, false);
                let feet = (r.joints[FEET[0]] + r.joints[FEET[1]]) * 0.5 - r.joints[NECK];
                if t < 30 {
                    best = best.max(-feet.unit().dot(direction));
                }
            }
            println!("moving {direction:.1?}: best match {best:.2}, later {:.0} degrees", body_angle(&r));
            assert!(best > 0.75, "moving {direction:?}: trails by {best}");
            assert!(body_angle(&r).abs() < 25.0, "moving {direction:?}: ends at {}", body_angle(&r));
        }
    }

    #[test]
    fn springs_back_past_the_middle_when_stopping() {
        let mut r = Ragdoll::new(v(320.0, 250.0));
        for _ in 0..12 {
            r.step(v(1.0, 0.0), false, false);
        }
        let mut angles = vec![];
        for _ in 0..240 {
            r.step(Vec2::default(), false, false);
            angles.push(body_angle(&r));
        }
        let swings = angles.windows(2).filter(|w| (w[0] > 0.0) != (w[1] > 0.0)).count();
        let (most, least) = angles.iter().fold((0.0f32, 0.0f32), |(a, b), &x| (a.max(x), b.min(x)));
        println!("after stopping: {least:.0} to {most:.0} degrees, {swings} swings, ends at {:.1}", angles[239]);
        assert!(swings >= 2 && most > 10.0);
        assert!(angles[239].abs() < 5.0);
    }

    #[test]
    fn stands_on_spread_legs_when_lowered_gently() {
        let mut r = Ragdoll::new(v(320.0, 380.0));
        while r.joints[NECK].y < FLOOR - STANDING * 0.8 {
            r.step(v(0.0, 0.35), false, false);
        }
        for _ in 0..200 {
            r.step(Vec2::default(), false, false);
        }
        let height = FLOOR - r.joints[NECK].y;
        let stance = (r.joints[FEET[0]].x - r.joints[FEET[1]].x).abs();
        println!("stands {height:.0} px tall of {STANDING}, feet {stance:.0} px apart");
        assert!((height - STANDING).abs() < 4.0, "height {height}");
        assert!(FEET.iter().all(|&f| r.joints[f].y > FLOOR - 3.0), "both feet down");
        assert!(stance > 8.0, "stance {stance}");
    }

    #[test]
    fn arms_do_not_cross_at_rest() {
        let mut r = Ragdoll::new(v(320.0, 250.0));
        for _ in 0..300 {
            r.step(Vec2::default(), false, false);
        }
        let [(left, a), (right, b)] = r.muzzles();
        assert!(right.x - left.x > ARM && a.x < -0.05 && b.x > 0.05, "{a:?} {b:?}");
    }

    #[test]
    fn does_not_fold_up_when_weaving() {
        let mut r = Ragdoll::new(v(320.0, 250.0));
        let mut shortest = f32::MAX;
        for t in 0..2400 {
            let there = if t / 25 % 2 == 0 { 1.0 } else { -1.0 };
            let steer = if t < 1200 { v(there, 0.0) } else { v(0.0, there) };
            r.step(steer, false, false);
            for foot in FEET {
                shortest = shortest.min((r.joints[foot] - r.joints[NECK]).len());
            }
        }
        let straight = TORSO + LEG * 2.0;
        println!("shortest neck to foot: {:.0}%", shortest / straight * 100.0);
        assert!(shortest > straight * 0.6);
    }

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
        println!("swing: loose {loose:.2}, braced {braced:.2}");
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
