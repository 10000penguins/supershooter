//! Alien ships, their weapons, and the list of waves.

use crate::game::{FLOOR, W};
use crate::vec2::{Vec2, v};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Kind {
    /// Single aimed bolts.
    Dart,
    /// Wide spreads.
    Fan,
    /// Falling bombs that burst into shrapnel.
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
    /// Locks on, then dives at the hero itself.
    Stalker,
    /// Leaves mines hanging in the air.
    Sower,
    /// Slow orbs that split into rings of bolts.
    Splitter,
    /// Raises a shield that protects the ships around it.
    Warden,
    /// Bosses: a core that takes turns with several weapons, armoured for as
    /// long as any of its modules survive.
    Mothership,
    Dreadnought,
    Overlord,
}
use Kind::*;

/// The ships of each wave. Beating the last one wins the game. Bosses come
/// every fifth wave and bring the modules listed in `modules`.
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
    &[(Mothership, 1), (Dart, 2)],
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
        5 => &[(Fan, -54.0, 20.0), (Fan, 54.0, 20.0)],
        10 => &[(Hive, -58.0, 12.0), (Hive, 58.0, 12.0), (Lancer, 0.0, 52.0)],
        15 => &[(Lancer, -78.0, 14.0), (Lancer, 78.0, 14.0), (Spinner, -34.0, 56.0), (Tractor, 34.0, 56.0)],
        20 => &[
            (Hive, -80.0, 8.0), (Hive, 80.0, 8.0), (Weaver, -46.0, 52.0), (Weaver, 46.0, 52.0),
            (Warden, 0.0, 64.0),
        ],
        25 => &[
            (Splitter, -80.0, 8.0), (Splitter, 80.0, 8.0), (Lancer, -46.0, 52.0), (Lancer, 46.0, 52.0),
            (Sower, 0.0, 64.0),
        ],
        30 => &[
            (Lancer, -140.0, -14.0), (Lancer, 140.0, -14.0), (Hive, -98.0, 26.0), (Hive, 98.0, 26.0),
            (Splitter, -58.0, 62.0), (Weaver, 58.0, 62.0), (Tractor, -20.0, 84.0), (Spinner, 22.0, 84.0),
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
    /// Bursts when its fuse runs out or it lands.
    Bomb,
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
            ShotKind::Bomb => 8.0,
            ShotKind::Missile => 6.0,
            ShotKind::Orb => 11.0,
            ShotKind::Mine => 9.0,
        }
    }

    pub fn damage(&self) -> u32 {
        match self.kind {
            ShotKind::Bolt | ShotKind::Snake => 7,
            ShotKind::Bomb | ShotKind::Missile | ShotKind::Orb | ShotKind::Mine => 14,
        }
    }

    /// Whether the hero's bullets can destroy it.
    pub fn fragile(&self) -> bool {
        matches!(self.kind, ShotKind::Missile | ShotKind::Mine)
    }

    /// Whether it goes off, rather than just vanishing, at the end of its fuse.
    pub fn explodes(&self) -> bool {
        !matches!(self.kind, ShotKind::Bolt | ShotKind::Snake)
    }

    /// The bolts it leaves when it goes off.
    pub fn burst(&self, shots: &mut Vec<Shot>) {
        match self.kind {
            // The first bolt would go straight down; leave that gap.
            ShotKind::Bomb => ring(self.at, FRAC_PI_2, 10, 1, 2.4, shots),
            ShotKind::Orb => ring(self.at, self.velocity.angle(), 12, 0, 2.6, shots),
            ShotKind::Mine => ring(self.at, 0.0, 6, 0, 2.2, shots),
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
                self.velocity = self.velocity * 0.97;
                if (target - self.at).len() < 55.0 {
                    self.fuse = self.fuse.min(25);
                }
            }
            ShotKind::Bomb => self.velocity.y += 0.05,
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

pub struct Ship {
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
    /// A boss that has lost all its modules attacks faster.
    pub rage: bool,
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

    pub fn beam(&self) -> Option<Beam> {
        let t = self.armed()?;
        match self.kind {
            Lancer => laser_cycle(t % 230),
            Mothership if boss_phase(t) == 3 => laser_cycle(t % 240),
            Tractor if t % 260 >= 110 => Some(Beam::Tractor),
            _ => None,
        }
    }

    /// Radius of the shield it is holding up, if any.
    pub fn shield(&self) -> Option<f32> {
        let t = self.armed()?;
        (self.kind == Warden && (90..210).contains(&(t % 270))).then_some(80.0)
    }

    /// How far through its dive a Stalker is, 0.0..1.0.
    pub fn dive(&self) -> Option<f32> {
        let t = self.armed()? % 250;
        (self.kind == Stalker && t >= 130).then(|| (t - 130) as f32 / 120.0)
    }

    /// Has chosen its target: neither turns nor moves until it is done.
    pub fn locked(&self) -> bool {
        self.beam().is_some() || self.winding_up() || self.dive().is_some()
    }

    /// A Stalker about to dive.
    pub fn winding_up(&self) -> bool {
        self.kind == Stalker && self.armed().is_some_and(|t| (95..130).contains(&(t % 250)))
    }

    /// Half the width of the beam in pixels.
    pub fn beam_reach(&self) -> f32 {
        match self.kind {
            Tractor => 38.0,
            Mothership => 26.0,
            _ => 9.0,
        }
    }

    /// How far `p` is to the side of the beam's centre line (positive is right
    /// for a beam pointing down), or `None` if `p` is behind the ship.
    pub fn beam_offset(&self, p: Vec2) -> Option<f32> {
        let direction = Vec2::from_angle(self.aim);
        let d = p - self.at;
        (d.dot(direction) > 0.0).then(|| d.dot(v(direction.y, -direction.x)))
    }

    /// Where the beam ends: at the floor, or well off the screen.
    pub fn beam_end(&self) -> Vec2 {
        let direction = Vec2::from_angle(self.aim);
        let to_floor = if direction.y > 0.0 { (FLOOR - self.at.y) / direction.y } else { f32::MAX };
        self.at + direction * to_floor.clamp(0.0, 900.0)
    }

    /// `boss` is where the boss is, for its modules. `hold` stops it moving.
    pub fn step(&mut self, target: Vec2, boss: Option<Vec2>, hold: bool) {
        self.age += 1;
        self.flash = self.flash.saturating_sub(1);
        if self.age >= 0 && !self.locked() && !hold {
            self.sway += if self.is_boss() { 0.01 } else { 0.02 };
            // The fleet keeps creeping down.
            self.home.y = (self.home.y + 0.04).min(if self.is_boss() { 130.0 } else { 230.0 });
            if matches!(self.kind, Lancer | Tractor | Stalker) {
                let off = (target - self.at).angle() - self.aim;
                let off = (off + PI).rem_euclid(TAU) - PI;
                self.aim += (off * 0.1).clamp(-0.05, 0.05);
            }
        }
        if let (Some(place), Some(boss)) = (self.mount, boss) {
            self.at = boss + place;
            return;
        }
        if self.age < 0 {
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
        if let Some(part) = self.dive() {
            // There and back again, down to the ground at most.
            let reach = (self.beam_end() - self.at).len().min(480.0) - 12.0;
            self.at += Vec2::from_angle(self.aim) * (reach * (part * PI).sin());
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
            Bomber if t % 140 == 70 => shots.push(bomb(muzzle, target)),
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
            Sower if t % 120 == 50 => {
                for x in [-1.0, 1.0] {
                    let velocity = v(x * (1.5 + (t % 7) as f32 * 0.6), 3.5 + (t % 5) as f32 * 1.1);
                    shots.push(Shot { kind: ShotKind::Mine, at: muzzle, velocity, fuse: 420 });
                }
            }
            Splitter if t % 160 == 60 => shots.push(orb(muzzle, aim)),
            Warden if t % 90 == 40 => fan(muzzle, FRAC_PI_2, speed * 0.8, 2 + more, shots),
            // The phases of bosses must match `beam`, so use the plain clock.
            Mothership => match boss_phase(armed) {
                0 if armed.is_multiple_of(55) => fan(muzzle, aim, speed, 7, shots),
                1 if armed.is_multiple_of(9) => spiral(self.at, armed, speed * 0.8, 3, shots),
                2 if armed.is_multiple_of(80) => {
                    shots.push(bomb(muzzle, target));
                    shots.push(missile(muzzle, -2.5));
                    shots.push(missile(muzzle, 2.5));
                }
                _ => {}
            },
            Dreadnought => {
                let quick = |calm: u32| if self.rage { calm * 2 / 3 } else { calm };
                match boss_phase(armed) {
                    0 | 2 if armed.is_multiple_of(quick(75)) => curtain(armed, speed * 0.75, shots),
                    1 if armed.is_multiple_of(quick(24)) => fan(muzzle, aim, speed * 1.2, 3, shots),
                    3 if armed.is_multiple_of(quick(60)) => {
                        ring(self.at, armed as f32, 20, 0, speed * 0.8, shots);
                    }
                    _ => {}
                }
            }
            Overlord => {
                let quick = |calm: u32| if self.rage { calm * 2 / 3 } else { calm };
                match boss_phase(armed) {
                    0 if armed.is_multiple_of(quick(12)) => {
                        spiral(self.at, armed, speed * 0.7, 3, shots);
                    }
                    1 if armed.is_multiple_of(quick(80)) => curtain(armed, speed * 0.75, shots),
                    2 if armed.is_multiple_of(quick(75)) => {
                        fan(muzzle, aim, speed, 9, shots);
                        shots.push(orb(muzzle, aim));
                    }
                    3 if armed.is_multiple_of(quick(66)) => {
                        ring(self.at, armed as f32, 24, 0, speed * 0.75, shots);
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
}

fn boss_phase(t: u32) -> u32 {
    t / 240 % 4
}

fn laser_cycle(t: u32) -> Option<Beam> {
    match t {
        100..160 => Some(Beam::LaserWarning),
        160..200 => Some(Beam::Laser),
        _ => None,
    }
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

fn bomb(at: Vec2, target: Vec2) -> Shot {
    let vx = ((target.x - at.x) / 80.0).clamp(-2.5, 2.5);
    Shot { kind: ShotKind::Bomb, at, velocity: v(vx, 0.5), fuse: 85 }
}

fn missile(at: Vec2, vx: f32) -> Shot {
    Shot { kind: ShotKind::Missile, at, velocity: v(vx, -0.5), fuse: 300 }
}

fn orb(at: Vec2, aim: f32) -> Shot {
    Shot { kind: ShotKind::Orb, at, velocity: Vec2::from_angle(aim) * 2.4, fuse: 75 }
}

/// Bolts in all directions, leaving out the first `gap`.
fn ring(at: Vec2, from: f32, count: u32, gap: u32, speed: f32, shots: &mut Vec<Shot>) {
    for i in gap..count {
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
            Mothership => 170,
            Dreadnought => 300,
            Overlord => 550,
        };
        let hp = (base as f32 * (1.0 + 0.7 * pressure(wave))) as u32;
        let at = v(-300.0, -300.0);
        Ship {
            kind, at, hp, max_hp: hp, age: -(delay as i32) * 25, flash: 0, home, sway: delay as f32,
            aim: FRAC_PI_2, mount: None, dents: 0, rage: false,
        }
    };

    let mut ships = vec![];
    let mut first_row = 65.0;
    if matches!(kinds[0], Mothership | Dreadnought | Overlord) {
        ships.push(ship(kinds.remove(0), v(W / 2.0, 95.0), 0));
        for (i, &(kind, x, y)) in modules(wave).iter().enumerate() {
            // Taking turns: their clocks are a second and a half apart.
            let mut module = ship(kind, v(W / 2.0 + x, 95.0), i * 4);
            module.mount = Some(v(x, y));
            ships.push(module);
        }
        first_row = 175.0;
    }
    let total = kinds.len();
    for (i, kind) in kinds.into_iter().enumerate() {
        let (row, col) = (i / PER_ROW, i % PER_ROW);
        let in_row = (total - row * PER_ROW).min(PER_ROW);
        let x = W * (col as f32 + 1.0) / (in_row as f32 + 1.0);
        ships.push(ship(kind, v(x, first_row + row as f32 * 60.0), i + 1));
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
        // Every rhythm in which bosses send them.
        for every in [50, 53, 75, 80] {
            let holes: Vec<f32> = (0..12).map(|i| hole(i * every)).collect();
            let moves = holes.windows(2).filter(|h| (h[0] - h[1]).abs() > 60.0).count();
            assert!(moves >= 8, "every {every}: {holes:?}");
        }
    }
}
