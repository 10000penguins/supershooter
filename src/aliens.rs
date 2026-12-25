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
    /// A tractor beam that lifts the hero.
    Tractor,
    /// Boss: takes turns with the other weapons.
    Mothership,
}
use Kind::*;

/// Waves in order. After the last one the list repeats with tougher ships.
pub const WAVES: [&[(Kind, usize)]; 15] = [
    &[(Dart, 3)],
    &[(Dart, 3), (Fan, 1)],
    &[(Bomber, 2), (Dart, 2)],
    &[(Fan, 2), (Lancer, 2)],
    &[(Mothership, 1)],
    &[(Hive, 2), (Dart, 3)],
    &[(Tractor, 1), (Bomber, 3)],
    &[(Spinner, 2), (Lancer, 1)],
    &[(Fan, 3), (Hive, 2)],
    &[(Mothership, 1), (Dart, 4)],
    &[(Lancer, 4), (Dart, 2)],
    &[(Tractor, 2), (Fan, 2), (Spinner, 1)],
    &[(Bomber, 4), (Hive, 2)],
    &[(Spinner, 3), (Lancer, 2), (Tractor, 1)],
    &[(Mothership, 1), (Spinner, 1), (Hive, 2)],
];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum ShotKind {
    Bolt,
    /// Bursts when its fuse runs out or it lands.
    Bomb,
    Missile,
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
            ShotKind::Bolt => 5.0,
            ShotKind::Bomb => 8.0,
            ShotKind::Missile => 6.0,
        }
    }

    pub fn damage(&self) -> u32 {
        match self.kind {
            ShotKind::Bolt => 7,
            ShotKind::Bomb | ShotKind::Missile => 14,
        }
    }

    pub fn step(&mut self, target: Vec2) {
        match self.kind {
            ShotKind::Bolt => {}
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
    /// Direction the Lancer points in; the others always face down.
    pub aim: f32,
}

impl Ship {
    pub fn radius(&self) -> f32 {
        match self.kind {
            Dart => 15.0,
            Mothership => 44.0,
            _ => 20.0,
        }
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

    pub fn step(&mut self, target: Vec2) {
        self.age += 1;
        self.flash = self.flash.saturating_sub(1);
        if self.age < 0 {
            return;
        }
        // Hold still while beaming, so the warning is honest.
        if self.beam().is_none() || self.kind == Tractor {
            self.sway += if self.kind == Mothership { 0.01 } else { 0.02 };
            // The fleet keeps creeping down.
            self.home.y = (self.home.y + 0.04).min(230.0);
            if self.kind == Lancer {
                let off = (target - self.at).angle() - self.aim;
                let off = (off + PI).rem_euclid(TAU) - PI;
                self.aim += (off * 0.1).clamp(-0.05, 0.05);
            }
        }
        let entering = (1.0 - self.age as f32 / 80.0).max(0.0);
        let amplitude = if self.kind == Mothership { 150.0 } else { 34.0 };
        self.at = self.home
            + v(self.sway.sin() * amplitude, (self.sway * 1.7).cos() * 8.0 - entering * entering * 320.0);
    }

    /// Fires whatever is due this frame. `tier` raises the pressure.
    pub fn fire(&self, target: Vec2, tier: u32, shots: &mut Vec<Shot>) {
        let Some(t) = self.armed() else { return };
        let speed = 2.3 + 0.35 * tier.min(5) as f32;
        let muzzle = self.at + v(0.0, self.radius() * 0.6);
        let aim = (target - muzzle).angle();
        // Offset by position so that ships of one kind do not fire in unison.
        let t = t + (self.home.x as u32) % 60;
        match self.kind {
            Dart if t % 85 == 60 => shots.push(Shot::bolt(muzzle, aim, speed * 1.3)),
            Fan if t % 130 == 80 => fan(muzzle, aim, speed, 5, shots),
            Bomber if t % 140 == 70 => shots.push(bomb(muzzle, target)),
            Hive if t % 170 == 60 => {
                for x in [-1.8, 1.8] {
                    shots.push(missile(muzzle, x));
                }
            }
            Spinner if t % 200 < 130 && t.is_multiple_of(9) => {
                spiral(self.at, t, speed * 0.8, 2, shots);
            }
            Mothership => {
                // The boss phase must match `beam`, so use the plain clock.
                let t = self.age as u32 - 80;
                match boss_phase(t) {
                    0 if t.is_multiple_of(55) => fan(muzzle, aim, speed, 7, shots),
                    1 if t.is_multiple_of(9) => spiral(self.at, t, speed * 0.8, 3, shots),
                    2 if t.is_multiple_of(80) => {
                        shots.push(bomb(muzzle, target));
                        shots.push(missile(muzzle, -2.5));
                        shots.push(missile(muzzle, 2.5));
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

/// Shrapnel of a bomb: a ring with a gap pointing straight down.
pub fn burst(at: Vec2, shots: &mut Vec<Shot>) {
    for i in 1..10 {
        shots.push(Shot::bolt(at, FRAC_PI_2 + i as f32 * TAU / 10.0, 2.4));
    }
}

/// How often the wave list has been completed before `wave` (which starts at 1).
pub fn tier(wave: u32) -> u32 {
    (wave - 1) / WAVES.len() as u32
}

pub fn spawn(wave: u32) -> Vec<Ship> {
    const PER_ROW: usize = 5;
    let tier = tier(wave);
    let list = WAVES[(wave as usize - 1) % WAVES.len()];
    let mut kinds: Vec<Kind> = list.iter().flat_map(|&(kind, n)| std::iter::repeat_n(kind, n)).collect();
    let boss = (kinds[0] == Mothership).then(|| kinds.remove(0));
    let total = kinds.len();

    let ship = |kind, home, delay: usize| {
        let base = match kind {
            Dart => 24,
            Fan | Bomber => 42,
            Lancer | Hive | Tractor => 52,
            Spinner => 63,
            Mothership => 200 + 10 * wave,
        };
        let hp = base + base * tier / 2;
        let at = v(-100.0, -100.0);
        Ship { kind, at, hp, max_hp: hp, age: -(delay as i32) * 25, flash: 0, home, sway: delay as f32, aim: FRAC_PI_2 }
    };
    let mut ships: Vec<Ship> = boss.map(|k| ship(k, v(W / 2.0, 85.0), 0)).into_iter().collect();
    let first_row = if boss.is_some() { 165.0 } else { 65.0 };
    for (i, kind) in kinds.into_iter().enumerate() {
        let (row, col) = (i / PER_ROW, i % PER_ROW);
        let in_row = (total - row * PER_ROW).min(PER_ROW);
        let x = W * (col as f32 + 1.0) / (in_row as f32 + 1.0);
        ships.push(ship(kind, v(x, first_row + row as f32 * 60.0), i + 1));
    }
    ships
}
