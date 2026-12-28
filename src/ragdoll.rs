//! The hero: points joined by fixed-length bones (Verlet physics). The player
//! steers his neck. Weak "muscles" keep the body in shape but not upright, so
//! he somersaults with his own momentum, and what touches the ground pushes
//! back. Only the arms ignore all that: they point where the player aims.

use crate::game::{FLOOR, W};
use crate::vec2::{Vec2, v};
use std::f32::consts::{PI, TAU};

pub const HEAD: usize = 0;
pub const NECK: usize = 1;
pub const HIP: usize = 2;
pub const ELBOWS: [usize; 2] = [3, 4];
pub const HANDS: [usize; 2] = [5, 6];
const FEET: [usize; 2] = [9, 10];
const JOINTS: usize = 11;

/// Scales the whole hero, and his physics so that he moves the same way.
pub const SIZE: f32 = 2.0 / 3.0;

// Body proportions in pixels. Everything else follows from these.
const NECK_LEN: f32 = 7.5 * SIZE;
const TORSO: f32 = 14.0 * SIZE;
const ARM: f32 = 9.5 * SIZE; // upper arm; the forearm is the same
const LEG: f32 = 9.0 * SIZE; // thigh; the shin is the same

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
pub const HEAD_RADIUS: f32 = 4.5 * SIZE;
const LIMB_RADIUS: f32 = 2.0 * SIZE;

const SPEED: f32 = 6.2;
const BRACED_SPEED: f32 = 3.4;
const GRAVITY: f32 = 0.25 * SIZE;
/// Gravity on the body. Low, so that he can go right over the top.
const BODY_GRAVITY: f32 = 0.1 * SIZE;
/// Muscle strength of the arms when not bracing: lower is floppier, but below
/// about 0.025 they can no longer hold themselves up.
const LOOSE: f32 = 0.15;
/// How far each arm is from the middle.
const SHOULDER: f32 = 3.0 * SIZE;
/// How far each forearm leans outwards; 0.0 makes the arms parallel.
const SPREAD: f32 = 0.4 * SIZE;
/// Both arms wave from side to side together, unless bracing: how far, in
/// radians, in the air and when standing, and how many frames a wave takes.
const AIR_WAVE: f32 = 0.275;
const STANDING_WAVE: f32 = 0.55;
/// How much of the wave is left while the player aims.
const AIMED_WAVE: f32 = 0.3;
const WAVE_FRAMES: f32 = 100.0;
/// Frames for which he still counts as standing after his feet leave the
/// ground, so that small bounces do not matter.
const FOOTING_FRAMES: u32 = 30;
/// How quickly the wave changes between its two widths.
const FOOTING_EASE: f32 = 0.025;
/// How firmly the body and legs keep their shape.
const BODY: f32 = 0.12;
/// How long he keeps spinning and bouncing: 1.0 would be for ever.
const SPRING: f32 = 0.985;
/// How strongly rushing towards his own feet (or head) tips him over.
const TIP: f32 = 0.6;
/// How much of its speed a limb keeps when it bounces off the ground.
const BOUNCE: f32 = 0.6;
/// How much of the ground's push reaches his flight, 0.0..=1.0.
const GROUND_PUSH: f32 = 0.5;
/// Neck height above the floor when standing on slightly spread legs.
const STANDING: f32 = TORSO + LEG * 1.8;

/// Shape of the body as seen from the neck, when upright.
const POSE: [(usize, Vec2); 6] = [
    (HEAD, v(0.0, -NECK_LEN)),
    (HIP, v(0.0, TORSO)),
    (7, v(-5.0 * SIZE, TORSO + LEG * 0.85)),
    (8, v(5.0 * SIZE, TORSO + LEG * 0.85)),
    (9, v(-9.0 * SIZE, TORSO + LEG * 1.75)),
    (10, v(9.0 * SIZE, TORSO + LEG * 1.75)),
];

/// Joints that may not come closer than this, so that he bends but does not
/// fold in on himself: (joint, joint, smallest distance).
const LIMITS: [(usize, usize, f32); 9] = [
    (NECK, 5, ARM * 1.9),
    (NECK, 6, ARM * 1.9),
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
    /// Rotation of the body: 0 is upright, positive is clockwise. Counts whole
    /// turns, so it keeps growing while he somersaults.
    pub rotation: f32,
    /// Change of `rotation` in the last step.
    pub spin: f32,
    /// Direction to point the arms in; zero means upwards, waving.
    pub aim: Vec2,
    /// Where the arms point apart from the wave: 0 is up, positive clockwise.
    arms: f32,
    /// Follows whether he is aiming smoothly, 0.0..=1.0.
    focus: f32,
    /// Position in the arm wave, 0.0..1.0.
    wave: f32,
    /// Frames left in which he counts as standing.
    footing: u32,
    /// Follows `footing` smoothly: 0.0 in the air, 1.0 standing.
    grounded: f32,
}

impl Ragdoll {
    pub fn new(at: Vec2) -> Self {
        let offsets = [
            v(0.0, -NECK_LEN), v(0.0, 0.0), v(0.0, TORSO),
            v(-3.0, -ARM * 0.9), v(3.0, -ARM * 0.9), v(-4.0, -ARM * 1.9), v(4.0, -ARM * 1.9),
            v(-2.0, TORSO + LEG), v(2.0, TORSO + LEG), v(-3.0, TORSO + LEG * 2.0), v(3.0, TORSO + LEG * 2.0),
        ];
        let joints = offsets.map(|o| at + o);
        Ragdoll {
            joints, previous: joints, anchor: at, velocity: Vec2::default(), rotation: 0.0, spin: 0.0,
            aim: Vec2::default(), arms: 0.0, focus: 0.0, wave: 0.0, footing: 0, grounded: 0.0,
        }
    }

    /// `steer` has length 0..=1. A limp ragdoll has no muscles and just falls.
    pub fn step(&mut self, steer: Vec2, braced: bool, limp: bool) {
        for i in 0..JOINTS {
            let arm = ELBOWS.contains(&i) || HANDS.contains(&i);
            let drag = if limp { 0.99 } else if arm && braced { 0.6 } else if arm { 0.94 } else { SPRING };
            let motion = (self.joints[i] - self.previous[i]) * drag;
            self.previous[i] = self.joints[i];
            self.joints[i] += motion + v(0.0, if arm || limp { GRAVITY } else { BODY_GRAVITY });
        }
        if !limp {
            let speed = if braced { BRACED_SPEED } else { SPEED };
            let before = self.velocity;
            self.velocity += (steer * speed - self.velocity) * 0.2;
            let from = self.anchor;
            self.anchor += self.velocity;
            self.anchor.x = self.anchor.x.clamp(20.0, W - 20.0);
            self.anchor.y = self.anchor.y.clamp(70.0, FLOOR - 3.0 * SIZE);
            // Pushing against an edge is not movement.
            self.velocity = self.anchor - from;
            // The same acceleration would whirl a smaller body round faster. So
            // part of the movement just carries him along, all but the limbs
            // on the ground, and only the rest acts on him.
            let carried = self.velocity * (1.0 - SIZE);
            for i in 0..JOINTS {
                if self.joints[i].y < FLOOR - 0.5 {
                    self.joints[i] += carried;
                    self.previous[i] += carried;
                }
            }
            // Standing: unless pushed down, the legs lift him to full height.
            let height = FLOOR - self.anchor.y;
            if steer.y <= 0.0 && height < STANDING && self.on_his_feet() {
                self.anchor.y -= (STANDING - height) * 0.15;
            }
            if !braced && !self.on_the_ground() {
                self.tip(self.velocity - before);
            }
            self.flex(braced);
        }
        let impacts: [f32; JOINTS] = std::array::from_fn(|i| self.joints[i].y - self.previous[i].y);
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
                    // Floor friction: a foot that touches down nearly sticks.
                    self.previous[i].x += (j.x - self.previous[i].x) * 0.2;
                }
            }
        }
        // Landing hard kicks a limb back up, which turns the whole body.
        for (i, impact) in impacts.into_iter().enumerate() {
            if self.joints[i].y > FLOOR - 0.5 && impact > 1.5 * SIZE {
                self.previous[i].y = self.joints[i].y + impact * BOUNCE;
            }
        }
        if !limp && self.on_the_ground() {
            // He goes where the ground lets him, not just where he steers: a
            // planted leg can hold him up, slow him down or vault him over.
            let mut push = (self.joints[NECK] - self.anchor) * GROUND_PUSH;
            push.y = push.y.min(0.0); // the ground never pulls
            self.anchor += push;
            self.velocity += push * 0.5;
        }
    }

    fn on_the_ground(&self) -> bool {
        POSE.iter().any(|&(i, _)| self.joints[i].y > FLOOR - 0.5)
    }

    fn on_his_feet(&self) -> bool {
        let body = self.joints[HIP] - self.joints[NECK];
        body.y > body.x.abs() * 1.5 && FEET.iter().any(|&f| self.joints[f].y > FLOOR - 2.0)
    }

    /// Speeding up swings the body by itself, except straight along its axis.
    /// Real bodies are never that perfectly balanced, so tip him over, unless
    /// he moves gently or braces himself.
    fn tip(&mut self, surge: Vec2) {
        let down = Vec2::from_angle(self.rotation + PI / 2.0);
        let into = (surge.dot(down) - 0.5).max(0.0);
        let direction = if self.spin < 0.0 { -1.0 } else { 1.0 };
        for (i, offset) in POSE {
            let across = offset.rotated(self.rotation + PI / 2.0);
            self.kick(i, across * (direction * into * TIP * SIZE / TORSO));
        }
    }

    fn flex(&mut self, braced: bool) {
        self.pull(NECK, self.anchor, 0.5);
        let neck = self.joints[NECK];

        // Find the rotation at which the pose fits the body best, then pull
        // gently towards that. This holds the shape without stopping the spin.
        let (mut cos, mut sin) = (0.0, 0.0);
        for (i, offset) in POSE {
            let d = self.joints[i] - neck;
            cos += offset.dot(d);
            sin += offset.x * d.y - offset.y * d.x;
        }
        let turn = sin.atan2(cos) - self.rotation;
        self.spin = (turn + PI).rem_euclid(TAU) - PI;
        self.rotation += self.spin;
        for (i, offset) in POSE {
            self.pull(i, neck + offset.rotated(self.rotation), BODY);
        }

        self.footing = if self.on_his_feet() { FOOTING_FRAMES } else { self.footing.saturating_sub(1) };
        let standing = if self.footing > 0 { 1.0 } else { 0.0 };
        self.grounded += (standing - self.grounded) * FOOTING_EASE;
        // Swing round to the aim quickly, and back up more gently.
        let aiming = self.aim.len() > 0.1;
        self.focus += (if aiming { 1.0 } else { 0.0 } - self.focus) * 0.15;
        let (wanted, ease) = if aiming { (self.aim.x.atan2(-self.aim.y), 0.25) } else { (0.0, 0.08) };
        let off = (wanted - self.arms + PI).rem_euclid(TAU) - PI;
        self.arms = (self.arms + off * ease + PI).rem_euclid(TAU) - PI;

        let calm = 1.0 - (1.0 - AIMED_WAVE) * self.focus;
        let width = (AIR_WAVE + (STANDING_WAVE - AIR_WAVE) * self.grounded) * calm;
        self.wave = (self.wave + 1.0 / WAVE_FRAMES).fract();
        let sway = if braced { 0.0 } else { (self.wave * TAU).sin() * width } + self.arms;
        for (i, sign) in [(0, -1.0), (1, 1.0)] {
            // Straight out from the shoulders and spread only slightly, so that
            // both can hit one ship.
            let strength = if braced { 0.4 } else { LOOSE + 0.1 * self.focus };
            // The weight of raised arms bends them inwards a little; make up for it.
            let lean = if braced { 0.0 } else { SPREAD + 0.7 * SIZE * sway.cos().max(0.0) };
            let elbow = neck + v(sign * SHOULDER, -ARM * 0.95).rotated(sway);
            self.pull(ELBOWS[i], elbow, strength);
            self.pull(HANDS[i], elbow + v(sign * lean, -ARM).rotated(sway), strength);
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
            // Average over a second how far the most restless joint of the body moves
            // per frame. The arms are meant to move.
            let mut shake = 0.0;
            for _ in 0..60 {
                let before = r.joints;
                r.step(v(0.0, 1.0), braced, false);
                shake += POSE.iter().map(|&(i, _)| (r.joints[i] - before[i]).len()).fold(0.0, f32::max) / 60.0;
            }
            println!("pressed down after moving {direction}, braced {braced}: shakes by {shake:.2} px");
            assert!(shake < 0.5, "jitters by {shake}");

            for _ in 0..60 {
                r.step(v(0.0, -1.0), braced, false);
            }
            for _ in 0..1200 {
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

    #[test]
    fn setting_off_throws_the_body_round_in_every_direction() {
        for step in 0..8 {
            let direction = Vec2::from_angle(step as f32 * TAU / 8.0);
            let mut r = Ragdoll::new(v(320.0, 250.0));
            let mut most = 0.0f32;
            for _ in 0..120 {
                // Undo the travel, so that he never reaches an edge.
                r.shift(r.velocity * -1.0);
                r.step(direction, false, false);
                most = most.max(r.rotation.abs());
            }
            println!("moving {direction:.1?}: turns up to {:.0} degrees", most.to_degrees());
            // Upwards just pulls him straight.
            assert!(direction.y < -0.9 || most > 1.0, "moving {direction:?}: {most}");
        }
    }

    #[test]
    fn changing_direction_makes_him_somersault_and_rest_calms_him() {
        let mut r = Ragdoll::new(v(320.0, 250.0));
        let (mut turned, mut fastest) = (0.0, 0.0f32);
        for t in 0..600 {
            r.step(v(if t / 40 % 2 == 0 { 1.0 } else { -1.0 }, 0.0), false, false);
            turned += r.spin.abs();
            fastest = fastest.max(r.spin.abs());
        }
        println!("turned {:.1} times in 10 s, at most {:.0} degrees per frame", turned / TAU, fastest.to_degrees());
        assert!(turned / TAU > 3.0 && fastest < 1.0);
        let mut frames = 0;
        while r.spin.abs() > 0.01 || r.rotation.cos() < 0.95 {
            r.step(Vec2::default(), false, false);
            frames += 1;
            assert!(frames < 60 * 20, "never calms down");
        }
        println!("calm after {:.1} s", frames as f32 / 60.0);
    }

    #[test]
    fn a_leg_on_the_ground_changes_his_flight() {
        // Somersault, then come down so that a leg catches the ground mid-spin.
        // Fly the same path high up for comparison, from many starting points.
        let mut changes = vec![];
        for start in 0..20 {
            let height = 70.0 + start as f32 * 4.0;
            let mut low = Ragdoll::new(v(150.0, FLOOR - height));
            let mut high = Ragdoll::new(v(150.0, FLOOR - height - 200.0));
            let mut since_contact = 0;
            for t in 0..120 {
                let steer = if t < 15 { v(1.0, 0.0) } else { v(0.4, 0.6) };
                low.step(steer, false, false);
                high.step(steer, false, false);
                since_contact += (since_contact > 0 || low.on_the_ground()) as u32;
                if since_contact == 20 {
                    changes.push((low.rotation - high.rotation).abs().to_degrees());
                }
            }
        }
        changes.sort_by(f32::total_cmp);
        println!("a third of a second after touching down, rotation has changed by {changes:.0?}");
        assert_eq!(changes.len(), 20, "every flight lands");
        assert!(changes[10] > 45.0, "typically {} degrees", changes[10]);
    }

    #[test]
    fn stands_on_spread_legs_when_lowered_gently_or_braced() {
        for (steer, braced) in [(0.35, false), (1.0, true)] {
            let mut r = Ragdoll::new(v(320.0, 380.0));
            while r.joints[NECK].y < FLOOR - STANDING * 0.8 {
                r.step(v(0.0, steer), braced, false);
            }
            for _ in 0..200 {
                r.step(Vec2::default(), false, false);
            }
            let height = FLOOR - r.joints[NECK].y;
            let stance = (r.joints[FEET[0]].x - r.joints[FEET[1]].x).abs();
            println!("stands {height:.0} px tall of {STANDING}, feet {stance:.0} px apart");
            assert!((height - STANDING).abs() < 4.0 * SIZE, "height {height}");
            assert!(FEET.iter().all(|&f| r.joints[f].y > FLOOR - 3.0), "both feet down");
            assert!(stance > 8.0 * SIZE, "stance {stance}");
        }
    }

    #[test]
    fn arms_wave_together_without_crossing_and_brace_stops_them() {
        for braced in [false, true] {
            let mut r = Ragdoll::new(v(320.0, 250.0));
            let (mut left_most, mut right_most, mut apart) = (0.0f32, 0.0f32, 0.0f32);
            for t in 0..600 {
                r.step(Vec2::default(), braced, false);
                if t < 100 {
                    continue;
                }
                let [(left, a), (right, b)] = r.muzzles();
                assert!(right.x > left.x + ARM * 0.6, "hands cross");
                let (a, b) = (a.x.atan2(-a.y).to_degrees(), b.x.atan2(-b.y).to_degrees());
                left_most = left_most.min((a + b) / 2.0);
                right_most = right_most.max((a + b) / 2.0);
                apart = apart.max((a - b).abs());
            }
            println!("braced {braced}: aim waves {left_most:.0} to {right_most:.0} degrees, arms within {apart:.0}");
            assert!(apart < 25.0, "arms point {apart} degrees apart");
            if braced {
                assert!(right_most - left_most < 5.0);
            } else {
                assert!((-20.0..-8.0).contains(&left_most) && (8.0..20.0).contains(&right_most));
            }
        }
    }

    #[test]
    fn arms_follow_the_aim_and_return_upwards() {
        for braced in [false, true] {
            for i in 0..16 {
                let aim = Vec2::from_angle(i as f32 * TAU / 16.0);
                let mut r = Ragdoll::new(v(320.0, 250.0));
                let worst = |r: &Ragdoll, d: Vec2| r.muzzles().iter().map(|m| m.1.dot(d)).fold(1.0, f32::min);
                r.aim = aim;
                for t in 0..200 {
                    r.step(Vec2::default(), braced, false);
                    assert!(t < 40 || worst(&r, aim) > 0.9, "braced {braced}, {aim:?}: {}", worst(&r, aim));
                }
                r.aim = Vec2::default();
                for _ in 0..120 {
                    r.step(Vec2::default(), braced, false);
                }
                assert!(worst(&r, v(0.0, -1.0)) > 0.85, "back up");
            }
        }
    }

    #[test]
    fn arms_wave_wider_when_standing_and_change_smoothly() {
        let mut r = Ragdoll::new(v(320.0, 380.0));
        while FLOOR - r.joints[NECK].y > STANDING * 0.8 {
            r.step(v(0.0, 0.35), false, false);
        }
        let mut widest = 0.0f32;
        let mut before = r.grounded;
        let mut smooth = |r: &Ragdoll| {
            assert!((r.grounded - before).abs() <= FOOTING_EASE);
            before = r.grounded;
        };
        for t in 0..500 {
            r.step(Vec2::default(), false, false);
            smooth(&r);
            if t > 300 {
                let [(_, a), (_, b)] = r.muzzles();
                widest = widest.max((a.x + b.x).atan2(-a.y - b.y).to_degrees().abs());
            }
        }
        println!("standing: aim waves {widest:.0} degrees to either side");
        assert!(widest > 20.0 && r.grounded > 0.95);
        // Lift off: little changes during a hop, but it does in flight.
        for t in 0..300 {
            r.step(v(0.0, if t < 40 { -0.6 } else { 0.0 }), false, false);
            smooth(&r);
            assert!(t > 25 || r.grounded > 0.9, "a hop does not count as flying");
        }
        assert!(r.grounded < 0.05);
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
                assert!(dir.y < if braced { -0.95 } else { -0.7 }, "braced {braced}: {dir:?}");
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
