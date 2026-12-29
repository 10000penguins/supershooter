//! Alien ships, their weapons, and the list of waves.

use crate::game::{FLOOR, H, W};
use crate::vec2::{Vec2, v};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Kind {
    /// Single aimed bolts.
    Dart,
    /// Wide spreads.
    Fan,
    /// Lobs three grenades, one after another. They only hurt if they hit.
    Bomber,
    /// Turns towards the hero, locks on, then fires a laser along that line.
    Lancer,
    /// Homing missiles, which can be shot down.
    Hive,
    /// Rotating spirals.
    Spinner,
    /// Turns towards the hero, locks on, then hauls in whatever is in its beam.
    Tractor,
    /// Bolts that snake from side to side.
    Weaver,
    /// Locks on, then dives at the hero itself, ricochets off the edges of the
    /// screen, and stays where it ends up.
    Stalker,
    /// Clutters the upper half of the screen around it with mines.
    Sower,
    /// Slow orbs that split into rings of bolts.
    Splitter,
    /// Projects a shield onto another ship, but cannot protect itself.
    Warden,
    /// Only comes as a module: curtains of bolts with a hole to slip through.
    Loom,
    /// Bosses: a core with big lasers, one more on each later boss. It is
    /// armoured for as long as any of its modules survive. All other weapons are on the modules.
    Mothership,
    Dreadnought,
    Overlord,
}
use Kind::*;

/// The ships of each wave. Beating the last one wins the game. Bosses come
/// alone every fifth wave and bring the modules listed in `modules`.
/// After changing the balance, raise the version in Cargo.toml: every
/// version has its own high scores.
pub const WAVES: [&[(Kind, usize)]; 30] = [
    &[(Dart, 3)],
    &[(Dart, 3), (Fan, 1)],
    &[(Bomber, 2), (Dart, 2)],
    &[(Fan, 2), (Lancer, 2)],
    &[(Mothership, 1)],
    &[(Hive, 2), (Dart, 3)],
    &[(Tractor, 1), (Bomber, 3)],
    &[(Spinner, 2), (Lancer, 1)],
    &[(Fan, 3), (Hive, 2)],
    &[(Mothership, 1)],
    &[(Lancer, 4), (Dart, 2)],
    &[(Tractor, 2), (Fan, 2), (Spinner, 1)],
    &[(Weaver, 3), (Dart, 3)],
    &[(Stalker, 3), (Bomber, 2)],
    &[(Dreadnought, 1)],
    &[(Sower, 2), (Fan, 3)],
    &[(Splitter, 2), (Weaver, 2), (Dart, 2)],
    &[(Warden, 1), (Spinner, 3), (Lancer, 2)],
    &[(Stalker, 4), (Hive, 2)],
    &[(Dreadnought, 1)],
    &[(Weaver, 4), (Warden, 1), (Tractor, 1)],
    &[(Splitter, 3), (Lancer, 3)],
    &[(Sower, 3), (Stalker, 3), (Hive, 1)],
    &[(Bomber, 4), (Warden, 2), (Fan, 2)],
    &[(Dreadnought, 1)],
    &[(Splitter, 3), (Spinner, 3), (Tractor, 1)],
    &[(Stalker, 6), (Lancer, 2)],
    &[(Weaver, 4), (Warden, 2), (Splitter, 2)],
    &[(Lancer, 3), (Hive, 3), (Spinner, 2), (Sower, 2)],
    &[(Overlord, 1)],
];
pub const LAST_WAVE: u32 = WAVES.len() as u32;

/// What is bolted to the boss of a wave, and where.
fn modules(wave: u32) -> &'static [(Kind, f32, f32)] {
    match wave {
        5 => &[(Fan, -54.0, 20.0), (Fan, 54.0, 20.0), (Bomber, 0.0, 52.0)],
        10 => &[(Hive, -58.0, 12.0), (Hive, 58.0, 12.0), (Spinner, -26.0, 52.0), (Fan, 26.0, 52.0)],
        15 => &[
            (Lancer, -80.0, 8.0), (Lancer, 80.0, 8.0), (Spinner, -46.0, 52.0), (Tractor, 46.0, 52.0),
            (Loom, 0.0, 64.0),
        ],
        20 => &[
            (Hive, -84.0, -6.0), (Hive, 84.0, -6.0), (Weaver, -66.0, 40.0), (Weaver, 66.0, 40.0),
            (Warden, -24.0, 68.0), (Loom, 24.0, 68.0),
        ],
        25 => &[
            (Splitter, -84.0, -6.0), (Splitter, 84.0, -6.0), (Lancer, -66.0, 40.0), (Lancer, 66.0, 40.0),
            (Sower, -24.0, 68.0), (Loom, 24.0, 68.0),
        ],
        30 => &[
            (Lancer, -140.0, -14.0), (Lancer, 140.0, -14.0), (Hive, -98.0, 26.0), (Hive, 98.0, 26.0),
            (Splitter, -58.0, 62.0), (Weaver, 58.0, 62.0), (Tractor, -20.0, 84.0), (Spinner, 22.0, 84.0),
            (Loom, -98.0, -54.0), (Fan, 98.0, -54.0),
        ],
        _ => &[],
    }
}

/// Difficulty of a wave, from 0.0 for the first to 1.0 for the last.
pub fn pressure(wave: u32) -> f32 {
    ((wave - 1) as f32 / (LAST_WAVE - 1) as f32).min(1.0)
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum ShotKind {
    Bolt,
    /// Falls in an arc and fizzles out on the ground.
    Grenade,
    /// Follows the hero. Can be shot down.
    Missile,
    /// A bolt that snakes.
    Snake,
    /// Splits into a ring when its fuse runs out.
    Orb,
    /// Hangs in the air; bursts when the hero comes near. Can be shot down.
    Mine,
}

pub struct Shot {
    pub kind: ShotKind,
    pub at: Vec2,
    pub velocity: Vec2,
    pub fuse: u32,
}

impl Shot {
    pub fn bolt(at: Vec2, angle: f32, speed: f32) -> Shot {
        Shot { kind: ShotKind::Bolt, at, velocity: Vec2::from_angle(angle) * speed, fuse: 600 }
    }

    pub fn radius(&self) -> f32 {
        match self.kind {
            ShotKind::Bolt | ShotKind::Snake => 5.0,
            ShotKind::Grenade => 7.0,
            ShotKind::Missile => 6.0,
            ShotKind::Orb => 11.0,
            ShotKind::Mine => 9.0,
        }
    }

    pub fn damage(&self) -> u32 {
        match self.kind {
            ShotKind::Bolt | ShotKind::Snake => 7,
            ShotKind::Grenade | ShotKind::Missile | ShotKind::Orb | ShotKind::Mine => 14,
        }
    }

    /// Whether the hero's bullets can destroy it.
    pub fn fragile(&self) -> bool {
        matches!(self.kind, ShotKind::Missile | ShotKind::Mine)
    }

    /// Whether it goes off, rather than just vanishing, at the end of its fuse.
    pub fn explodes(&self) -> bool {
        !matches!(self.kind, ShotKind::Bolt | ShotKind::Snake | ShotKind::Grenade)
    }

    /// The bolts it leaves when it goes off.
    pub fn burst(&self, shots: &mut Vec<Shot>) {
        match self.kind {
            ShotKind::Orb => ring(self.at, self.velocity.angle(), 12, 2.6, shots),
            ShotKind::Mine => ring(self.at, 0.0, 6, 2.2, shots),
            _ => {}
        }
    }

    pub fn step(&mut self, target: Vec2) {
        match self.kind {
            ShotKind::Bolt | ShotKind::Orb => {}
            ShotKind::Snake => {
                let across = v(-self.velocity.y, self.velocity.x).unit();
                self.at += across * (self.fuse as f32 * 0.13).cos() * 3.0;
            }
            ShotKind::Mine => {
                self.velocity = self.velocity * MINE_DRAG;
                if (target - self.at).len() < 55.0 {
                    self.fuse = self.fuse.min(25);
                }
            }
            ShotKind::Grenade => self.velocity.y += GRENADE_GRAVITY,
            ShotKind::Missile => {
                let want = (target - self.at).unit() * 2.9;
                self.velocity += (want - self.velocity) * 0.03;
            }
        }
        self.at += self.velocity;
        self.fuse = self.fuse.saturating_sub(1);
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Beam {
    /// Harmless warning line.
    LaserWarning,
    Laser,
    Tractor,
}

/// Something that can send out a beam, and the beam it is sending, if any.
pub struct Ray {
    pub beam: Option<Beam>,
    pub from: Vec2,
    pub aim: f32,
    /// Half the width of the beam in pixels.
    pub reach: f32,
}

impl Ray {
    /// How far `p` is to the side of the beam's centre line (positive is right
    /// for a beam pointing down), or `None` if `p` is behind it.
    pub fn offset(&self, p: Vec2) -> Option<f32> {
        let direction = Vec2::from_angle(self.aim);
        let d = p - self.from;
        (d.dot(direction) > 0.0).then(|| d.dot(v(direction.y, -direction.x)))
    }

    pub fn hits(&self, p: Vec2) -> bool {
        self.offset(p).is_some_and(|off| off.abs() < self.reach)
    }

    /// Where the beam ends: at the floor, or well off the screen.
    pub fn end(&self) -> Vec2 {
        let direction = Vec2::from_angle(self.aim);
        let to_floor = if direction.y > 0.0 { (FLOOR - self.from.y) / direction.y } else { f32::MAX };
        self.from + direction * to_floor.clamp(0.0, 900.0)
    }
}

/// One of the big lasers of a boss.
struct Cannon {
    place: Vec2,
    aim: f32,
    /// Frames since it locked on. From `LASER_DONE` on it is idle, and aims.
    clock: u32,
}

pub struct Ship {
    /// Different for each ship of a wave.
    pub id: usize,
    pub kind: Kind,
    pub at: Vec2,
    pub hp: u32,
    pub max_hp: u32,
    /// Frames since it entered; negative while waiting its turn.
    pub age: i32,
    pub flash: u32,
    home: Vec2,
    sway: f32,
    /// Direction it points in. Only those that aim themselves turn.
    pub aim: f32,
    /// For a module: its place on the boss.
    pub mount: Option<Vec2>,
    /// Hits the armour of a boss has taken.
    pub dents: u32,
    /// A boss that has lost all its modules fires its lasers more often.
    pub rage: bool,
    cannons: Vec<Cannon>,
    /// Which cannon is next, and frames until it locks on.
    next_cannon: usize,
    next_in: u32,
    /// The `id` of the ship that a Warden is shielding.
    pub ward: Option<usize>,
    /// A Stalker that has left the formation, to rest wherever it lands.
    settled: bool,
    /// The corners of a Stalker's latest dive, chosen when it locks on.
    pub course: Vec<Vec2>,
}

impl Ship {
    pub fn radius(&self) -> f32 {
        match self.kind {
            Dart => 15.0,
            Mothership => 44.0,
            Dreadnought => 58.0,
            Overlord => 74.0,
            _ => 20.0,
        }
    }

    /// The part that hurts the hero when he touches it: centre and radius.
    /// Smaller than what his bullets hit. He can fly across the top of a boss,
    /// so there it is only a spot low in the core, and nothing on the modules.
    pub fn sting(&self) -> Option<(Vec2, f32)> {
        if self.mount.is_some() {
            None
        } else if self.is_boss() {
            Some((self.at + v(0.0, self.radius() * 0.4), self.radius() * 0.3))
        } else {
            Some((self.at, self.radius() * 0.8))
        }
    }

    pub fn is_boss(&self) -> bool {
        matches!(self.kind, Mothership | Dreadnought | Overlord)
    }

    pub fn points(&self) -> u32 {
        self.max_hp * 3
    }

    /// Frames since the ship was in position; `None` while still arriving.
    fn armed(&self) -> Option<u32> {
        u32::try_from(self.age - 80).ok()
    }

    /// Its beam, or for a boss the beam of each of its lasers.
    pub fn rays(&self) -> Vec<Ray> {
        if self.is_boss() {
            let ray = |c: &Cannon| Ray {
                beam: laser(c.clock as i32), from: self.at + c.place, aim: c.aim, reach: 26.0,
            };
            return self.cannons.iter().map(ray).collect();
        }
        let t = self.armed().map_or(-1, |t| t as i32);
        let (beam, reach) = match self.kind {
            Lancer => (laser(t % 230 - 100), 9.0),
            Tractor => ((t % 260 >= 110).then_some(Beam::Tractor), 38.0),
            _ => (None, 0.0),
        };
        vec![Ray { beam, from: self.at, aim: self.aim, reach }]
    }

    /// Whether a Warden has its shield up.
    fn projecting(&self) -> bool {
        self.kind == Warden && self.armed().is_some_and(|t| (90..210).contains(&(t % 270)))
    }

    /// How far through its dive a Stalker is, 0.0..1.0.
    pub fn dive(&self) -> Option<f32> {
        let t = self.armed()? % 250;
        (self.kind == Stalker && (130..190).contains(&t)).then(|| (t - 130) as f32 / 60.0)
    }

    /// Has chosen its target: neither turns nor moves until it is done.
    pub fn locked(&self) -> bool {
        self.winding_up() || self.dive().is_some() || self.rays().iter().any(|r| r.beam.is_some())
    }

    /// A Stalker about to dive.
    pub fn winding_up(&self) -> bool {
        self.kind == Stalker && self.armed().is_some_and(|t| (95..130).contains(&(t % 250)))
    }

    /// Where a Stalker is and which way it flies after `distance` of its course.
    fn on_course(&self, mut distance: f32) -> (Vec2, f32) {
        let mut end = (self.at, self.aim);
        for leg in self.course.windows(2) {
            let along = leg[1] - leg[0];
            let part = (distance / along.len()).min(1.0);
            end = (leg[0] + along * part, along.angle());
            distance -= along.len();
            if distance <= 0.0 {
                break;
            }
        }
        end
    }

    /// `boss` is where the boss is, for its modules. `hold` stops it moving, but not turning.
    pub fn step(&mut self, target: Vec2, boss: Option<Vec2>, hold: bool) {
        let was_winding_up = self.winding_up();
        self.age += 1;
        self.flash = self.flash.saturating_sub(1);
        if self.winding_up() && !was_winding_up {
            self.settled = true;
            let reach = ((target - self.at).len() * OVERSHOOT).max(SHORTEST_DIVE);
            self.course = ricochet(self.at, self.aim, reach);
        }
        if self.age >= 0 && !self.locked() {
            if !hold {
                self.sway += if self.is_boss() { 0.01 } else { 0.02 };
                // The fleet keeps creeping down.
                if !self.settled {
                    self.home.y = (self.home.y + 0.04).min(if self.is_boss() { 130.0 } else { 230.0 });
                }
            }
            if matches!(self.kind, Lancer | Tractor | Stalker) {
                turn(&mut self.aim, target - self.at);
            }
        }
        if self.armed().is_some() {
            self.step_cannons(target);
        }
        if let (Some(place), Some(boss)) = (self.mount, boss) {
            self.at = boss + place;
            return;
        }
        if self.age < 0 {
            return;
        }
        if self.settled {
            if let Some(part) = self.dive() {
                let length: f32 = self.course.windows(2).map(|leg| (leg[1] - leg[0]).len()).sum();
                (self.at, self.aim) = self.on_course(length * (part * FRAC_PI_2).sin());
            }
            return;
        }
        let entering = (1.0 - self.age as f32 / 80.0).max(0.0);
        let amplitude = match self.kind {
            Mothership => 150.0,
            Dreadnought => 110.0,
            Overlord => 50.0,
            _ => 34.0,
        };
        self.at = self.home
            + v(self.sway.sin() * amplitude, (self.sway * 1.7).cos() * 8.0 - entering * entering * 380.0);
    }

    fn step_cannons(&mut self, target: Vec2) {
        if self.cannons.is_empty() {
            return;
        }
        for c in &mut self.cannons {
            c.clock = (c.clock + 1).min(LASER_DONE);
            if c.clock == LASER_DONE {
                turn(&mut c.aim, target - (self.at + c.place));
            }
        }
        let every = if self.rage { RAGING_CANNON_EVERY } else { CANNON_EVERY };
        let gap = every / self.cannons.len() as u32;
        // Losing the last module also shortens the wait that has already begun.
        if self.rage {
            self.next_in = self.next_in.min(gap);
        }
        self.next_in = self.next_in.saturating_sub(1);
        if self.next_in == 0 {
            self.cannons[self.next_cannon].clock = 0;
            self.next_cannon = (self.next_cannon + 1) % self.cannons.len();
            self.next_in = gap;
        }
    }

    /// Fires whatever is due this frame. `pressure` is 0.0..=1.0.
    pub fn fire(&self, target: Vec2, pressure: f32, shots: &mut Vec<Shot>) {
        let Some(armed) = self.armed() else { return };
        let speed = 2.3 + 1.3 * pressure;
        let more = (pressure * 2.99) as i32; // 0, 1 or 2
        let muzzle = self.at + v(0.0, self.radius() * 0.6);
        let aim = (target - muzzle).angle();
        // Offset by position so that ships of one kind do not fire in unison.
        let t = armed + (self.home.x as u32) % 60;
        match self.kind {
            Dart if t % 85 == 60 => shots.push(Shot::bolt(muzzle, aim, speed * 1.3)),
            Fan if t % 130 == 80 => fan(muzzle, aim, speed, 5 + 2 * more, shots),
            Bomber if matches!(t % 140, 70 | 90 | 110) => shots.push(grenade(muzzle, target)),
            Hive if t % 170 == 60 => {
                for x in [-1.8, 1.8] {
                    shots.push(missile(muzzle, x));
                }
            }
            Spinner if t % 200 < 130 && t.is_multiple_of(9) => {
                spiral(self.at, t, speed * 0.8, 2, shots);
            }
            Weaver if t % 110 < 24 && t.is_multiple_of(6) => {
                shots.push(Shot { kind: ShotKind::Snake, ..Shot::bolt(muzzle, aim, speed) });
            }
            Sower if t % 60 == 50 => {
                let side = if t % 120 < 60 { -1.0 } else { 1.0 };
                shots.push(mine(muzzle, side, t + self.id as u32 * 37));
            }
            Splitter if t % 160 == 60 => shots.push(orb(muzzle, aim)),
            Warden if t % 90 == 40 => fan(muzzle, FRAC_PI_2, speed * 0.8, 2 + more, shots),
            // Half the time, to leave room for the other modules.
            Loom if t % 480 < 240 && t.is_multiple_of(75) => curtain(t, speed * 0.75, shots),
            _ => {}
        }
    }
}

/// Frames a laser warns, and then warns and fires.
const LASER_WARNING: u32 = 60;
const LASER_DONE: u32 = 100;
/// Frames from one shot of a big laser to its next, and the same once the boss
/// has lost its modules. The lasers of a boss take turns, evenly spread. Even six
/// of them never fire together, as each fires for only 40 frames.
const CANNON_EVERY: u32 = 960;
const RAGING_CANNON_EVERY: u32 = CANNON_EVERY / 2;

/// How far a Stalker dives, compared to the distance to the hero.
const OVERSHOOT: f32 = 1.2;
const SHORTEST_DIVE: f32 = 120.0;

/// The corners of a straight flight of `length` that bounces off the edges of
/// the screen and the ground, including its start and end.
fn ricochet(from: Vec2, aim: f32, mut length: f32) -> Vec<Vec2> {
    let (low, high) = (v(20.0, 40.0), v(W - 20.0, FLOOR - 14.0));
    let mut at = v(from.x.clamp(low.x, high.x), from.y.clamp(low.y, high.y));
    let mut direction = Vec2::from_angle(aim);
    let mut corners = vec![at];
    // Distance to the edge that lies ahead.
    let room = |at: f32, direction: f32, low: f32, high: f32| {
        let edge = if direction > 0.0 { high } else { low };
        if direction.abs() < 1e-4 { f32::MAX } else { ((edge - at) / direction).max(0.0) }
    };
    while length > 0.0 {
        let across = room(at.x, direction.x, low.x, high.x);
        let down = room(at.y, direction.y, low.y, high.y);
        let leg = across.min(down).min(length);
        at += direction * leg;
        length -= leg;
        // Already at an edge when setting off: no leg, just the bounce.
        if leg > 0.01 {
            corners.push(at);
        }
        if across <= leg {
            direction.x = -direction.x;
        }
        if down <= leg {
            direction.y = -direction.y;
        }
    }
    corners
}

/// Decides which ships the Wardens protect.
pub fn assign_shields(ships: &mut [Ship]) {
    for i in 0..ships.len() {
        if !ships[i].projecting() {
            ships[i].ward = None;
            continue;
        }
        if ships[i].ward.is_some_and(|id| ships.iter().any(|s| s.id == id)) {
            continue;
        }
        let from = ships[i].at;
        let distance = |s: &Ship| (s.at - from).len();
        ships[i].ward = ships
            .iter()
            .filter(|s| s.kind != Warden && !s.is_boss() && s.armed().is_some())
            .filter(|s| ships.iter().all(|other| other.ward != Some(s.id)))
            .min_by(|a, b| distance(a).total_cmp(&distance(b)))
            .map(|s| s.id);
    }
}

/// The state of a laser `t` frames after it locked on.
fn laser(t: i32) -> Option<Beam> {
    let t = u32::try_from(t).ok()?;
    match t {
        0..LASER_WARNING => Some(Beam::LaserWarning),
        LASER_WARNING..LASER_DONE => Some(Beam::Laser),
        _ => None,
    }
}

/// Turns `aim` a little towards the direction of `to`.
fn turn(aim: &mut f32, to: Vec2) {
    let off = (to.angle() - *aim + PI).rem_euclid(TAU) - PI;
    *aim += (off * 0.1).clamp(-0.05, 0.05);
}

fn fan(at: Vec2, aim: f32, speed: f32, count: i32, shots: &mut Vec<Shot>) {
    for i in 0..count {
        shots.push(Shot::bolt(at, aim + (i - count / 2) as f32 * 0.22, speed));
    }
}

fn spiral(at: Vec2, t: u32, speed: f32, arms: u32, shots: &mut Vec<Shot>) {
    for arm in 0..arms {
        shots.push(Shot::bolt(at, t as f32 * 0.035 + arm as f32 * TAU / arms as f32, speed));
    }
}

const GRENADE_GRAVITY: f32 = 0.05;

/// Lobbed so that it comes down on the target.
fn grenade(at: Vec2, target: Vec2) -> Shot {
    const TOSS: f32 = 1.5;
    let drop = (target.y - at.y).max(0.0);
    let flight = (TOSS + (TOSS * TOSS + 2.0 * GRENADE_GRAVITY * drop).sqrt()) / GRENADE_GRAVITY;
    let vx = ((target.x - at.x) / flight).clamp(-4.0, 4.0);
    Shot { kind: ShotKind::Grenade, at, velocity: v(vx, -TOSS), fuse: 600 }
}

const MINE_DRAG: f32 = 0.97;

/// Thrown to the left (`side` -1.0) or right (1.0), near or far, but never to
/// below the middle of the screen. The same `seed` always gives the same throw.
fn mine(at: Vec2, side: f32, seed: u32) -> Shot {
    // Looks random, 0.0..1.0.
    let random = |n: f32| ((seed as f32 + side * 0.3) * n).sin() * 0.5 + 0.5;
    let distance = 40.0 + 130.0 * random(1.7);
    let to = at + v(side * distance, 0.0).rotated((random(2.9) - 0.3) * 2.0 * side);
    let to = v(to.x.clamp(20.0, W - 20.0), to.y.clamp(35.0, H / 2.0 - 5.0));
    // Drag brings it to rest exactly there.
    let velocity = (to - at) * ((1.0 - MINE_DRAG) / MINE_DRAG);
    Shot { kind: ShotKind::Mine, at, velocity, fuse: 600 }
}

fn missile(at: Vec2, vx: f32) -> Shot {
    Shot { kind: ShotKind::Missile, at, velocity: v(vx, -0.5), fuse: 300 }
}

fn orb(at: Vec2, aim: f32) -> Shot {
    Shot { kind: ShotKind::Orb, at, velocity: Vec2::from_angle(aim) * 2.4, fuse: 75 }
}

/// Bolts in all directions.
fn ring(at: Vec2, from: f32, count: u32, speed: f32, shots: &mut Vec<Shot>) {
    for i in 0..count {
        shots.push(Shot::bolt(at, from + i as f32 * TAU / count as f32, speed));
    }
}

/// A row of bolts across the whole screen, with a hole to slip through.
fn curtain(t: u32, speed: f32, shots: &mut Vec<Shot>) {
    const COUNT: u32 = 20;
    // Somewhere else each time, with a few bolts always on either side.
    let hole = 1 + (((t as f32 * 1.7).sin() * 0.5 + 0.5) * (COUNT - 6) as f32) as u32;
    for i in (0..COUNT).filter(|i| !(hole..hole + 4).contains(i)) {
        let at = v((i as f32 + 0.5) * W / COUNT as f32, 0.0);
        shots.push(Shot::bolt(at, FRAC_PI_2, speed));
    }
}

pub fn spawn(wave: u32) -> Vec<Ship> {
    const PER_ROW: usize = 5;
    let list = WAVES[(wave.min(LAST_WAVE) - 1) as usize];
    let mut kinds: Vec<Kind> = list.iter().flat_map(|&(kind, n)| std::iter::repeat_n(kind, n)).collect();

    let ship = |kind, home, delay: usize| {
        let base = match kind {
            Dart => 24,
            Stalker => 36,
            Fan | Bomber => 42,
            Weaver => 48,
            Lancer | Hive | Tractor | Sower => 52,
            Splitter | Spinner => 60,
            Warden => 70,
            Loom => 56,
            Mothership => 170,
            Dreadnought => 300,
            Overlord => 550,
        };
        let hp = (base as f32 * (1.0 + 0.7 * pressure(wave))) as u32;
        let at = v(-300.0, -300.0);
        Ship {
            kind, at, hp, max_hp: hp, age: -(delay as i32) * 25, flash: 0, home, sway: delay as f32,
            aim: FRAC_PI_2, mount: None, dents: 0, rage: false, cannons: vec![], next_cannon: 0, next_in: 240, ward: None, settled: false, course: vec![], id: 0,
        }
    };

    let mut ships = vec![];
    if matches!(kinds[0], Mothership | Dreadnought | Overlord) {
        let mut boss = ship(kinds.remove(0), v(W / 2.0, 95.0), 0);
        // One more on every boss, taking turns.
        let count = wave / 5;
        let spacing = boss.radius() * 1.6 / count as f32;
        for i in 0..count {
            let place = v((i as f32 - (count - 1) as f32 / 2.0) * spacing, boss.radius() * 0.2);
            boss.cannons.push(Cannon { place, aim: FRAC_PI_2, clock: LASER_DONE });
        }
        ships.push(boss);
        for (i, &(kind, x, y)) in modules(wave).iter().enumerate() {
            // Taking turns: their clocks are a second and a half apart.
            let mut module = ship(kind, v(W / 2.0 + x, 95.0), i * 4);
            module.mount = Some(v(x, y));
            ships.push(module);
        }
    }
    let total = kinds.len();
    for (i, kind) in kinds.into_iter().enumerate() {
        let (row, col) = (i / PER_ROW, i % PER_ROW);
        let in_row = (total - row * PER_ROW).min(PER_ROW);
        let x = W * (col as f32 + 1.0) / (in_row as f32 + 1.0);
        ships.push(ship(kind, v(x, 65.0 + row as f32 * 60.0), i + 1));
    }
    for (id, ship) in ships.iter_mut().enumerate() {
        ship.id = id;
    }
    ships
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curtains_always_have_a_hole_that_moves() {
        let hole = |t| {
            let mut shots = vec![];
            curtain(t, 2.0, &mut shots);
            let gap = shots.windows(2).find(|s| s[1].at.x - s[0].at.x > 150.0);
            gap.expect("a hole wide enough for the hero")[0].at.x
        };
        // A Loom sends four at a time.
        for salvo in 0..10 {
            let first = u32::div_ceil(salvo * 480, 75);
            let holes: Vec<f32> = (first..first + 4).map(|i| hole(i * 75)).collect();
            let moves = holes.windows(2).filter(|h| (h[0] - h[1]).abs() > 60.0).count();
            assert!(moves >= 2, "{holes:?}");
        }
    }
}
