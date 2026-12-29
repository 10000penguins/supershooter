//! Game rules only: no screen or input devices, so it can be tested anywhere.
//! `Game::step` advances the world by exactly 1/60 s.

use crate::aliens::{self, Beam, LAST_WAVE, Ship, Shot, ShotKind};
use crate::audio::Sfx;
use crate::ragdoll::{HANDS, NECK, Ragdoll, SIZE};
use crate::vec2::{Vec2, v};
use std::f32::consts::TAU;

pub const W: f32 = 640.0;
pub const H: f32 = 480.0;
pub const FLOOR: f32 = H - 22.0;
pub const MAX_HEALTH: u32 = 100;
pub const BANNER_FRAMES: u32 = 100;

const FIRE_INTERVAL: u32 = 2;
const BULLET_SPEED: f32 = 9.5;
/// Bends the streams of bullets into arcs.
const BULLET_GRAVITY: f32 = 0.06;
const SAFE_FRAMES: u32 = 45;
const WAVE_HEAL: u32 = 25;
const MAX_SPARKS: usize = 250;
/// Points lost for each point of damage.
const PENALTY: u32 = 5;
/// Space between a ship and the shield around it.
pub const SHIELD_GAP: f32 = 13.0;
/// Hits it takes to do one point of damage to a boss that still has modules.
const ARMOR: u32 = 4;

/// A number that floats up from where points were won or lost.
pub struct Popup {
    pub at: Vec2,
    pub points: i32,
    pub life: u32,
}

#[derive(Clone, Copy, Default)]
pub struct Input {
    /// Movement, each in -1.0..=1.0.
    pub dx: f32,
    pub dy: f32,
    /// Direction to point the arms in; zero lets them wave upwards.
    pub aim: Vec2,
    /// Held: stiffen the arms to aim steadily, and move slower.
    pub brace: bool,
    /// True only on the frame Start was pressed: pause or continue.
    pub start: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum State {
    Playing,
    Paused,
    GameOver,
    Won,
}

pub struct Bullet {
    pub at: Vec2,
    pub velocity: Vec2,
}

pub struct Spark {
    pub at: Vec2,
    velocity: Vec2,
    pub life: u32,
    pub color: u32,
}

pub struct Game {
    pub state: State,
    pub hero: Ragdoll,
    pub health: u32,
    /// Frames left in which the hero cannot be hurt again.
    pub safe: u32,
    pub score: u32,
    pub wave: u32,
    /// Counts down while "WAVE n" is shown; the ships come when it ends.
    pub banner: u32,
    pub ships: Vec<Ship>,
    pub shots: Vec<Shot>,
    pub bullets: Vec<Bullet>,
    pub sparks: Vec<Spark>,
    pub popups: Vec<Popup>,
    pub frame: u32,
    /// Frames since the game was won or lost.
    pub over_for: u32,
    /// The score to beat, to show next to the current one.
    pub best: u32,
    /// Just the hero, for the title screen.
    pub demo: bool,
    /// Effects to play for the latest step.
    pub sounds: Vec<Sfx>,
}

impl Game {
    pub fn new() -> Self {
        Self::at_wave(1)
    }

    pub fn at_wave(wave: u32) -> Self {
        Game {
            state: State::Playing,
            hero: Ragdoll::new(v(W / 2.0, 360.0)),
            health: MAX_HEALTH,
            safe: 0,
            score: 0,
            wave: wave.max(1),
            banner: BANNER_FRAMES,
            ships: Vec::new(),
            shots: Vec::new(),
            bullets: Vec::new(),
            sparks: Vec::new(),
            popups: Vec::new(),
            frame: 0,
            over_for: 0,
            best: 0,
            demo: false,
            sounds: Vec::new(),
        }
    }

    pub fn step(&mut self, input: Input) {
        self.sounds.clear();
        if input.start {
            match self.state {
                State::Playing => self.state = State::Paused,
                State::Paused => self.state = State::Playing,
                State::GameOver | State::Won => {}
            }
            if self.over_for == 0 {
                self.sound(Sfx::Pause);
            }
        }
        if self.state == State::Paused {
            return;
        }
        let alive = self.state != State::GameOver;
        if matches!(self.state, State::GameOver | State::Won) {
            self.over_for += 1;
        }

        self.frame += 1;
        self.safe = self.safe.saturating_sub(1);
        let mut steer = v(input.dx, input.dy);
        if steer.len() > 1.0 {
            steer = steer.unit();
        }
        self.hero.aim = input.aim;
        self.hero.step(steer, input.brace, !alive);
        if alive {
            self.shoot();
            if self.state == State::Playing && !self.demo {
                self.advance_wave();
            }
        }
        if self.state == State::Won && self.over_for % 25 == 1 {
            let n = self.over_for / 25;
            let at = v((60 + n * 197 % 520) as f32, (60 + n * 83 % 200) as f32);
            self.burst(at, 30, [0xffe45c, 0x7dffb0, 0xff6ad0, 0x58b4ff][n as usize % 4]);
        }
        self.step_ships(alive);
        self.step_shots();
        self.step_bullets();
        for s in &mut self.sparks {
            s.velocity.y += 0.08;
            s.at += s.velocity;
            s.life -= 1;
        }
        self.sparks.retain(|s| s.life > 0);
        for p in &mut self.popups {
            p.at.y -= 0.6;
            p.life -= 1;
        }
        self.popups.retain(|p| p.life > 0);
    }

    /// Wins or loses points. The score never drops below zero.
    fn award(&mut self, points: i32, at: Vec2) {
        self.score = self.score.saturating_add_signed(points);
        let at = v(at.x.clamp(30.0, W - 30.0), at.y.clamp(40.0, FLOOR - 20.0));
        self.popups.push(Popup { at, points, life: 50 });
    }

    /// Every shield that is up: the Warden and the ship it protects.
    pub fn shields(&self) -> impl Iterator<Item = (&Ship, &Ship)> {
        self.ships.iter().filter_map(|w| Some((w, self.ships.iter().find(|s| Some(s.id) == w.ward)?)))
    }

    fn sound(&mut self, sfx: Sfx) {
        if !self.sounds.contains(&sfx) {
            self.sounds.push(sfx);
        }
    }

    fn shoot(&mut self) {
        if !self.frame.is_multiple_of(FIRE_INTERVAL) {
            return;
        }
        for (hand, (at, direction)) in HANDS.into_iter().zip(self.hero.muzzles()) {
            self.bullets.push(Bullet { at, velocity: direction * BULLET_SPEED });
            self.hero.kick(hand, direction * (-0.3 * SIZE));
        }
    }

    fn advance_wave(&mut self) {
        if self.banner > 0 {
            if self.banner == BANNER_FRAMES / 2 {
                self.sound(Sfx::WaveStart);
            }
            self.banner -= 1;
            if self.banner == 0 {
                self.ships = aliens::spawn(self.wave);
            }
        } else if self.ships.is_empty() {
            self.award(100 * self.wave as i32, v(W / 2.0, 200.0));
            self.shots.clear();
            if self.wave == LAST_WAVE {
                self.award(50 * self.health as i32, v(W / 2.0, 240.0));
                self.state = State::Won;
                self.sound(Sfx::Win);
                return;
            }
            self.sound(Sfx::WaveClear);
            // Beating a boss is worth a longer rest.
            let heal = if self.wave.is_multiple_of(5) { WAVE_HEAL * 2 } else { WAVE_HEAL };
            self.health = (self.health + heal).min(MAX_HEALTH);
            self.wave += 1;
            self.banner = BANNER_FRAMES;
        }
    }

    fn step_ships(&mut self, alive: bool) {
        let pressure = aliens::pressure(self.wave);
        let mut ships = std::mem::take(&mut self.ships);
        let modules = ships.iter().filter(|s| s.mount.is_some()).count();
        // A boss keeps still while one of its modules has locked on.
        let hold = ships.iter().any(|s| s.mount.is_some() && s.locked());
        // The boss comes first in the list, so its modules follow without delay.
        let mut boss = None;
        for ship in &mut ships {
            let (rays_before, dive_before, aim_before) = (ship.rays(), ship.dive(), ship.aim);
            ship.step(self.hero.joints[NECK], boss, hold && ship.is_boss());
            if ship.is_boss() {
                boss = Some(ship.at);
                if modules == 0 && !ship.rage {
                    // The shield bursts.
                    ship.rage = true;
                    self.burst(ship.at, 60, 0xc8a0ff);
                    self.sound(Sfx::BombBurst);
                }
            }
            if !alive {
                continue;
            }
            match (dive_before, ship.dive()) {
                (None, Some(_)) => self.sound(Sfx::Missile),
                // It only turns in flight when it hits an edge.
                (Some(_), Some(_)) if ship.aim != aim_before => {
                    self.sound(Sfx::Ricochet);
                    self.burst(ship.at, 10, 0xffa030);
                }
                _ => {}
            }
            let rays = ship.rays();
            for (ray, before) in rays.iter().zip(rays_before) {
                match ray.beam.filter(|_| ray.beam != before.beam) {
                    Some(Beam::LaserWarning) => self.sound(Sfx::LaserWarning),
                    Some(Beam::Laser) => self.sound(Sfx::Laser),
                    Some(Beam::Tractor) => self.sound(Sfx::Tractor),
                    None => {}
                }
            }
            let hero = self.hero.joints[NECK];
            let shots_before = self.shots.len();
            ship.fire(hero, pressure, &mut self.shots);
            if let Some(shot) = self.shots.get(shots_before) {
                let missile = shot.kind == ShotKind::Missile;
                self.sound(if missile { Sfx::Missile } else { Sfx::AlienShot });
            }
            for ray in &rays {
                let ahead = Vec2::from_angle(ray.aim);
                match ray.beam {
                    Some(Beam::Laser) => {
                        if let Some(joint) = self.hero.joints.iter().position(|&j| ray.hits(j)) {
                            self.hurt(20, joint, ahead * 5.0);
                        }
                    }
                    Some(Beam::Tractor) => {
                        // Pulls every limb in the beam, and so drags the hero along.
                        for i in 0..self.hero.joints.len() {
                            if ray.hits(self.hero.joints[i]) {
                                self.hero.kick(i, ahead * -0.45);
                                self.hero.velocity += ahead * -0.045;
                            }
                        }
                    }
                    _ => {}
                }
            }
            if let Some((at, radius)) = ship.sting()
                && let Some(joint) = self.hero.touched_by(at, radius)
            {
                self.hurt(12, joint, (hero - at).unit() * 6.0);
            }
        }
        aliens::assign_shields(&mut ships);
        self.ships = ships;
    }

    fn step_shots(&mut self) {
        let hero = self.hero.joints[NECK];
        let mut shots = std::mem::take(&mut self.shots);
        let mut shrapnel = Vec::new();
        shots.retain_mut(|s| {
            s.step(hero);
            if let Some(joint) = self.hero.touched_by(s.at, s.radius() * 0.8) {
                self.hurt(s.damage(), joint, s.velocity.unit() * 4.0);
                self.burst(s.at, 6, 0xffb060);
                return false;
            }
            if s.explodes() && (s.fuse == 0 || s.at.y > FLOOR) {
                self.burst(s.at, 14, 0xffb060);
                self.sound(Sfx::BombBurst);
                s.burst(&mut shrapnel);
                return false;
            }
            if s.kind == ShotKind::Grenade && s.at.y >= FLOOR {
                self.burst(s.at, 5, 0x8a94a8);
            }
            s.fuse > 0 && s.at.y < FLOOR && s.at.y > -60.0 && s.at.x > -30.0 && s.at.x < W + 30.0
        });
        shots.append(&mut shrapnel);
        self.shots = shots;
    }

    fn step_bullets(&mut self) {
        let mut bullets = std::mem::take(&mut self.bullets);
        let shields: Vec<_> = self.shields().map(|(_, s)| (s.at, s.radius() + SHIELD_GAP)).collect();
        let armored = self.ships.iter().any(|s| s.mount.is_some());
        bullets.retain_mut(|b| {
            b.velocity.y += BULLET_GRAVITY;
            b.at += b.velocity;
            if shields.iter().any(|&(at, radius)| (at - b.at).len() < radius) {
                return false;
            }
            // Backwards, so that modules are hit before the boss behind them.
            if let Some(ship) = self.ships.iter_mut().rev().find(|s| (s.at - b.at).len() < s.radius() + 2.0) {
                ship.dents += 1;
                if !(armored && ship.is_boss()) || ship.dents.is_multiple_of(ARMOR) {
                    ship.hp = ship.hp.saturating_sub(1);
                    if ship.flash == 0 {
                        ship.flash = 9;
                    }
                }
                return false;
            }
            let target = self
                .shots
                .iter()
                .position(|s| s.fragile() && (s.at - b.at).len() < s.radius() + 5.0);
            if let Some(i) = target {
                let s = self.shots.swap_remove(i);
                // No points: a ship left alive would be an endless supply.
                self.sound(Sfx::BombBurst);
                self.burst(s.at, 8, 0xffb060);
                return false;
            }
            b.at.x > -10.0 && b.at.x < W + 10.0 && b.at.y > -10.0 && b.at.y < FLOOR
        });
        self.bullets = bullets;

        let mut ships = std::mem::take(&mut self.ships);
        // Modules go down with their boss, but only earn points if shot off.
        let boss_dead = ships.iter().any(|s| s.is_boss() && s.hp == 0);
        ships.retain(|s| {
            if boss_dead && s.mount.is_some() && s.hp > 0 {
                self.burst(s.at, 20, 0xffe08a);
                return false;
            }
            if s.hp == 0 {
                self.award(s.points() as i32, s.at);
                self.sound(if s.is_boss() { Sfx::BossExplode } else { Sfx::Explode });
                self.burst(s.at, s.radius() as u32, 0x7dffb0);
                self.burst(s.at, s.radius() as u32, 0xffe08a);
            }
            s.hp > 0
        });
        self.ships = ships;
    }

    fn hurt(&mut self, damage: u32, joint: usize, push: Vec2) {
        if self.safe > 0 || self.state != State::Playing {
            return;
        }
        let damage = (damage as f32 * (1.0 + 0.5 * aliens::pressure(self.wave))) as u32;
        self.health = self.health.saturating_sub(damage);
        self.award(-((damage * PENALTY) as i32), self.hero.joints[NECK]);
        self.safe = SAFE_FRAMES;
        self.hero.knock(joint, push);
        self.sound(Sfx::Hurt);
        if self.health == 0 {
            self.sound(Sfx::GameOver);
            self.state = State::GameOver;
            self.hero.knock(NECK, push + v(0.0, -4.0));
            self.burst(self.hero.joints[NECK], 24, 0xff6a5a);
        }
    }

    fn burst(&mut self, at: Vec2, count: u32, color: u32) {
        for i in 0..count {
            if self.sparks.len() >= MAX_SPARKS {
                return;
            }
            // Scrambled enough to look random, yet always repeatable.
            let n = (self.frame.wrapping_mul(31) + i * 17) % 23;
            let angle = i as f32 * TAU / count as f32 + n as f32 * 0.1;
            let velocity = Vec2::from_angle(angle) * (0.8 + n as f32 * 0.14);
            self.sparks.push(Spark { at, velocity, life: 18 + n, color });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::aliens::{Kind, WAVES};
    use std::collections::HashSet;

    const START: Input = Input { dx: 0.0, dy: 0.0, aim: v(0.0, 0.0), brace: false, start: true };

    /// Stays under the nearest ship; if `dodge`, sidesteps shots and lasers.
    fn bot(g: &Game, dodge: bool) -> Input {
        let me = g.hero.joints[NECK];
        let near = g.ships.iter().filter(|s| s.age > 0).min_by(|a, b| {
            (a.at.x - me.x).abs().total_cmp(&(b.at.x - me.x).abs())
        });
        let mut dx = near.map_or(0.0, |s| ((s.at.x - me.x) / 20.0).clamp(-1.0, 1.0));
        for s in g.shots.iter().filter(|_| dodge) {
            let d = me + v(0.0, 10.0) - s.at;
            if d.len() < 90.0 && s.velocity.dot(d) > 0.0 {
                dx = if d.x > 0.0 { 1.0 } else { -1.0 };
            }
        }
        for ray in g.ships.iter().filter(|_| dodge).flat_map(Ship::rays) {
            let Some(off) = ray.offset(me) else { continue };
            if matches!(ray.beam, Some(Beam::Laser | Beam::LaserWarning)) && off.abs() < ray.reach + 40.0 {
                dx = if off > 0.0 { 1.0 } else { -1.0 };
            }
        }
        // Straight up at what is above; otherwise right at it.
        let aim = near.map(|s| s.at - me).filter(|d| d.y > -150.0).unwrap_or_default();
        Input { dx, dy: if me.y < 370.0 { 0.5 } else { 0.0 }, aim, brace: (g.frame / 60).is_multiple_of(2), start: false }
    }

    #[test]
    fn every_wave_can_be_beaten() {
        for wave in 1..=LAST_WAVE {
            let mut g = Game::at_wave(wave);
            let mut frames = 0;
            while g.wave == wave && g.state == State::Playing {
                g.health = MAX_HEALTH;
                g.step(bot(&g, false));
                frames += 1;
                assert!(frames < 60 * 120, "wave {wave} takes over two minutes");
                assert!(g.shots.len() < 600 && g.sparks.len() <= MAX_SPARKS);
            }
            println!("wave {wave}: {:.0} s", frames as f32 / 60.0);
        }
    }

    #[test]
    fn difficulty_is_sane() {
        // One bot's luck says little, so average over different brace rhythms.
        const BOTS: u32 = 20;
        let mut total = 0;
        for i in 0..BOTS {
            let mut g = Game::new();
            while g.state == State::Playing {
                let brace = (g.frame / (30 + i * 7)).is_multiple_of(2);
                g.step(Input { brace, ..bot(&g, true) });
            }
            total += g.wave;
        }
        let average = total as f32 / BOTS as f32;
        println!("bots reach wave {average:.1} on average");
        assert!((2.5..12.0).contains(&average), "bots reach wave {average} on average");
    }

    #[test]
    fn standing_still_is_deadly() {
        let mut g = Game::at_wave(2);
        for _ in 0..60 * 180 {
            g.step(Input::default());
        }
        assert_eq!(g.state, State::GameOver);
        g.step(START);
        assert_eq!(g.state, State::GameOver, "leaving is up to the screens around the game");
    }

    #[test]
    fn every_kind_of_ship_uses_its_own_weapon() {
        let kinds: HashSet<Kind> = WAVES.iter().flat_map(|w| w.iter().map(|&(k, _)| k)).collect();
        assert_eq!(kinds.len(), 15);
        for wave in (5..=LAST_WAVE).step_by(5) {
            assert_eq!(WAVES[wave as usize - 1].len(), 1, "bosses come alone");
        }
        for wave in 1..=LAST_WAVE {
            for mut ship in aliens::spawn(wave) {
                let (mut shots, mut beamed) = (Vec::new(), false);
                for _ in 0..1200 {
                    ship.step(v(320.0, 380.0), Some(v(320.0, 95.0)), false);
                    ship.fire(v(320.0, 380.0), 0.0, &mut shots);
                    beamed |= ship.rays()[0].beam.is_some() || ship.dive().is_some();
                }
                assert!(beamed || !shots.is_empty(), "{:?} never attacks", ship.kind);
                assert!((0.0..=W).contains(&ship.at.x) && ship.at.y > 0.0, "{:?} left the screen", ship.kind);
            }
        }
    }

    fn beam(ship: &Ship) -> Option<Beam> {
        ship.rays()[0].beam
    }

    #[test]
    fn beam_ships_aim_at_the_hero_then_freeze_until_done() {
        for (wave, kind) in [(4, Kind::Lancer), (7, Kind::Tractor)] {
            let mut ship = aliens::spawn(wave).into_iter().find(|s| s.kind == kind).unwrap();
            let hero = v(80.0, 400.0);
            while beam(&ship).is_none() {
                ship.step(hero, None, false);
            }
            assert!(ship.rays()[0].offset(hero).unwrap().abs() < 15.0, "{kind:?} aimed at the hero");
            let (at, aim) = (ship.at, ship.aim);
            // The hero runs away, but the ship has already chosen.
            let mut frames = 0;
            while beam(&ship).is_some() {
                assert_eq!((ship.at, ship.aim), (at, aim));
                ship.step(v(600.0, 300.0), None, false);
                frames += 1;
            }
            assert!(frames >= 100);
            for _ in 0..60 {
                ship.step(v(600.0, 300.0), None, false);
            }
            assert!(ship.aim < aim - 0.3 && ship.at != at, "{kind:?} moves and aims again");
        }
    }

    #[test]
    fn tractor_beam_pulls_the_hero_towards_the_ship() {
        let distance = |with_beam: bool| {
            let mut g = Game::at_wave(7);
            g.banner = 0;
            g.ships = aliens::spawn(7);
            g.ships.retain(|s| s.kind == Kind::Tractor);
            g.hero = Ragdoll::new(v(120.0, 380.0));
            while beam(&g.ships[0]).is_none() {
                g.ships[0].hp = 1000;
                g.step(Input::default());
            }
            let ship = g.ships[0].at;
            if !with_beam {
                g.ships[0].at = v(-500.0, 0.0);
                g.ships[0].age = -10_000;
            }
            for _ in 0..60 {
                g.step(Input::default());
            }
            (g.hero.joints[NECK] - ship).len()
        };
        assert!(distance(true) < distance(false) - 15.0);
    }

    #[test]
    fn each_boss_has_one_more_laser_and_they_take_turns() {
        for wave in (5..=LAST_WAVE).step_by(5) {
            for rage in [false, true] {
                let mut boss = aliens::spawn(wave).swap_remove(0);
                boss.rage = rage;
                let count = boss.rays().len();
                assert_eq!(count, wave as usize / 5);
                let (hero, mut shots, mut starts) = (v(120.0, 400.0), vec![], vec![]);
                for t in 0..6000 {
                    let (before, at) = (boss.rays(), boss.at);
                    // Even while its modules hold it still, it keeps aiming.
                    boss.step(hero, None, wave == 10);
                    boss.fire(hero, 1.0, &mut shots);
                    for (old, new) in before.iter().zip(boss.rays()) {
                        if old.beam.is_none() && new.beam.is_some() {
                            assert!(new.offset(hero).unwrap().abs() < 15.0, "aimed");
                            assert_eq!(new.beam, Some(Beam::LaserWarning));
                            starts.push(t);
                        } else if old.beam.is_some() && new.beam.is_some() {
                            assert_eq!((boss.at, new.aim), (at, old.aim), "locked");
                        }
                    }
                }
                assert!(shots.is_empty());
                // Every laser fires each 16 s, or 8 s, and they are evenly spread.
                let gap = if rage { 480 } else { 960 } / count as i32;
                assert!(starts.len() > 5 && starts.windows(2).all(|s| s[1] - s[0] == gap), "{starts:?}");
            }
        }
    }

    #[test]
    fn stalkers_overshoot_ricochet_and_stay_where_they_land() {
        let mut ship = aliens::spawn(14).into_iter().find(|s| s.kind == Kind::Stalker).unwrap();
        let mut bounces = 0;
        for i in 0..40 {
            let hero = v(25.0 + (i * 197 % 590) as f32, 100.0 + (i * 131 % 350) as f32);
            while !ship.winding_up() {
                ship.step(hero, None, false);
            }
            let (start, goal) = (ship.at, *ship.course.last().unwrap());
            let length: f32 = ship.course.windows(2).map(|leg| (leg[1] - leg[0]).len()).sum();
            assert!((length - ((hero - start).len() * 1.2).max(120.0)).abs() < 1.0, "{length}");
            while ship.dive().is_none() {
                // Running away now does not help it aim.
                ship.step(v(300.0, 200.0), None, false);
                assert!((ship.at - start).len() < 1.0);
            }
            let mut nearest = f32::MAX;
            while ship.dive().is_some() {
                let (at, aim) = (ship.at, ship.aim);
                ship.step(hero, None, false);
                nearest = nearest.min(hero.distance_to_segment(at, ship.at));
                bounces += (ship.dive().is_some() && ship.aim != aim) as u32;
                assert!((ship.at - at).len() < 25.0, "no jumps");
                assert!((19.9..=W - 19.9).contains(&ship.at.x) && (39.9..FLOOR).contains(&ship.at.y));
            }
            assert!(nearest < 30.0, "missed by {nearest}");
            assert!((ship.at - goal).len() < 2.0);
            let landed = ship.at;
            // Then there is still time to turn to the next target.
            for _ in 0..60 {
                ship.step(hero, None, false);
                assert!((ship.at - landed).len() < 0.01, "rests");
            }
        }
        assert!(bounces > 10, "only {bounces} bounces");
    }

    /// A boss wave with everything in position.
    fn boss_fight(wave: u32) -> Game {
        let mut g = Game::at_wave(wave);
        g.banner = 0;
        g.ships = aliens::spawn(wave);
        for _ in 0..90 {
            g.health = MAX_HEALTH;
            g.step(Input { brace: true, ..Default::default() });
            g.bullets.clear();
        }
        g
    }

    #[test]
    fn boss_modules_ride_along_and_can_be_blown_off() {
        for wave in (5..=LAST_WAVE).step_by(5) {
            let mut g = boss_fight(wave);
            assert!(g.ships[0].is_boss());
            let modules = g.ships.iter().filter(|s| s.mount.is_some()).count();
            assert!(modules >= 2, "wave {wave}");
            for s in g.ships.iter().filter(|s| s.mount.is_some()) {
                assert_eq!(s.at, g.ships[0].at + s.mount.unwrap());
            }
            let count = g.ships.len();
            let score = g.score;
            g.ships[1].hp = 0;
            g.step(Input::default());
            assert_eq!(g.ships.len(), count - 1, "only that module is gone");
            assert!(g.score > score && !g.ships[0].rage);
            g.ships.retain(|s| s.mount.is_none());
            g.step(Input::default());
            assert!(g.ships[0].rage);
        }
    }

    #[test]
    fn hero_can_fly_over_a_boss_but_not_into_its_core() {
        for wave in (5..=LAST_WAVE).step_by(5) {
            let mut g = boss_fight(wave);
            let mut hero = Ragdoll::new(v(30.0, 70.0));
            let mut over = 0;
            for t in 0..1200 {
                let dx = if t / 120 % 2 == 0 { 1.0 } else { -1.0 };
                hero.step(v(dx, -1.0), false, false);
                g.step_ships(false);
                over += ((hero.joints[NECK] - g.ships[0].at).len() < g.ships[0].radius()) as u32;
                for (at, radius) in g.ships.iter().filter_map(Ship::sting) {
                    assert!(hero.touched_by(at, radius).is_none(), "wave {wave}, frame {t}");
                }
            }
            assert!(over > 20, "wave {wave}: did cross it");
            g.hero = Ragdoll::new(g.ships[0].at + v(0.0, g.ships[0].radius() * 0.4));
            (g.safe, g.health) = (0, MAX_HEALTH);
            g.step_ships(true);
            assert!(g.health < MAX_HEALTH);
        }
    }

    #[test]
    fn bosses_are_armored_until_their_modules_are_gone_and_take_them_down() {
        let mut g = boss_fight(15);
        let hit = |g: &mut Game| {
            let before = g.ships[0].hp;
            for _ in 0..40 {
                let at = g.ships[0].at + v(0.0, -30.0);
                g.bullets.push(Bullet { at, velocity: v(0.0, 0.0) });
            }
            g.step_bullets();
            before - g.ships[0].hp
        };
        assert_eq!(hit(&mut g), 40 / ARMOR);
        let modules: Vec<Ship> = g.ships.drain(1..).collect();
        assert_eq!(hit(&mut g), 40);
        g.ships.extend(modules);
        g.ships[0].hp = 0;
        g.step_bullets();
        assert!(g.ships.is_empty());
    }

    #[test]
    fn wardens_shield_another_ship_but_never_themselves() {
        let mut g = Game::at_wave(24);
        g.banner = 0;
        g.ships = aliens::spawn(24);
        let is_warden = |s: &Ship| s.kind == Kind::Warden;
        while g.shields().count() < 2 {
            g.health = MAX_HEALTH;
            g.step(Input::default());
            g.bullets.clear();
        }
        let wards: Vec<usize> = g.shields().map(|(w, s)| {
            assert!(is_warden(w) && !is_warden(s));
            s.id
        }).collect();
        assert_ne!(wards[0], wards[1]);
        g.shots.clear();
        let shoot = |g: &mut Game, id: usize| {
            let find = |g: &Game| g.ships.iter().position(|s| s.id == id).unwrap();
            let i = find(g);
            // Out of the way of the other bubbles.
            g.ships[i].at = v(320.0, 300.0);
            let hp = g.ships[i].hp;
            g.bullets = vec![Bullet { at: g.ships[i].at, velocity: v(0.0, 0.0) }];
            g.step_bullets();
            assert!(g.bullets.is_empty());
            hp - g.ships[find(g)].hp
        };
        assert_eq!(shoot(&mut g, wards[0]), 0);
        let warden = g.ships.iter().find(|s| is_warden(s)).unwrap().id;
        g.ships.iter_mut().find(|s| s.id == wards[0]).unwrap().at = v(100.0, 100.0);
        assert_eq!(shoot(&mut g, warden), 1);
        // With only Wardens left there is nobody to protect.
        g.ships.retain(is_warden);
        aliens::assign_shields(&mut g.ships);
        assert_eq!(g.shields().count(), 0);
    }

    #[test]
    fn shooting_down_projectiles_earns_nothing() {
        let mut g = Game::at_wave(6);
        g.shots = vec![Shot { kind: ShotKind::Missile, at: v(200.0, 200.0), velocity: v(0.0, 0.0), fuse: 300 }];
        g.bullets = vec![Bullet { at: v(200.0, 200.0), velocity: v(0.0, 0.0) }];
        g.step_bullets();
        assert!(g.shots.is_empty() && g.popups.is_empty());
        assert_eq!(g.score, 0);
    }

    #[test]
    fn grenades_reach_the_hero_and_never_burst() {
        let mut g = Game::at_wave(3);
        g.banner = 0;
        g.ships = aliens::spawn(3);
        g.ships.retain(|s| s.kind == Kind::Bomber);
        g.ships.truncate(1);
        // The hero moves on after each throw, and the next one follows him.
        let heroes = [v(150.0, 400.0), v(300.0, 380.0), v(500.0, 400.0)];
        let mut thrown = vec![];
        for t in 0..300 {
            let hero = heroes[thrown.len().min(2)];
            g.ships[0].step(hero, None, false);
            let before = g.shots.len();
            g.ships[0].fire(hero, 0.0, &mut g.shots);
            assert!(g.shots.len() <= before + 1, "one at a time");
            if g.shots.len() > before {
                thrown.push(t);
            }
            if thrown.len() == 3 {
                break;
            }
        }
        assert_eq!((thrown[1] - thrown[0], thrown[2] - thrown[1]), (20, 20));
        g.ships.clear();
        g.hero = Ragdoll::new(v(600.0, 100.0));
        let mut nearest = [f32::MAX; 3];
        for _ in 0..600 {
            g.step_shots();
            assert!(g.shots.len() <= 3, "nothing comes out of them");
            for (hero, near) in heroes.iter().zip(&mut nearest) {
                *near = g.shots.iter().map(|s| (s.at - *hero).len()).fold(*near, f32::min);
            }
        }
        assert!(g.shots.is_empty() && nearest.iter().all(|&n| n < 8.0), "missed by {nearest:?}");
    }

    #[test]
    fn mines_scatter_but_stay_in_the_upper_half() {
        for wave in [16, 23, 25] {
            let mut ship = aliens::spawn(wave).into_iter().find(|s| s.kind == Kind::Sower).unwrap();
            let hero = v(320.0, 440.0);
            let (mut shots, mut distances) = (vec![], vec![]);
            for _ in 0..6000 {
                let boss = Some(v(320.0, 130.0));
                ship.step(hero, boss, false);
                ship.fire(hero, 0.5, &mut shots);
                let thrown = ship.at;
                for mut mine in shots.drain(..) {
                    for _ in 0..400 {
                        mine.step(hero);
                    }
                    assert!(mine.at.y <= H / 2.0 && (15.0..W - 15.0).contains(&mine.at.x), "{:?}", mine.at);
                    distances.push((mine.at - thrown).len());
                }
            }
            distances.sort_by(f32::total_cmp);
            println!("wave {wave}: mines land {distances:.0?} px away");
            assert!(distances[distances.len() / 5] < 90.0 && distances[distances.len() * 4 / 5] > 120.0);
        }
    }

    #[test]
    fn hits_cost_points_but_never_below_zero() {
        let mut g = Game::new();
        g.score = 100;
        g.hurt(7, NECK, v(0.0, 0.0));
        assert_eq!((g.score, g.health), (100 - 7 * PENALTY, MAX_HEALTH - 7));
        g.hurt(7, NECK, v(0.0, 0.0));
        assert_eq!(g.score, 100 - 7 * PENALTY, "still safe from the last hit");
        g.safe = 0;
        g.hurt(50, NECK, v(0.0, 0.0));
        assert_eq!(g.score, 0);
    }

    #[test]
    fn beating_the_last_wave_wins() {
        let mut g = Game::at_wave(LAST_WAVE);
        g.banner = 0;
        g.step(Input::default());
        assert_eq!((g.state, g.wave), (State::Won, LAST_WAVE));
        assert_eq!(g.score, 100 * LAST_WAVE + 50 * MAX_HEALTH);
        assert!(g.sounds.contains(&Sfx::Win));
        for _ in 0..600 {
            g.step(Input::default());
        }
        assert_eq!(g.state, State::Won);
    }

    #[test]
    fn every_sound_is_used() {
        let mut heard = HashSet::new();
        let mut listen = |g: &Game| heard.extend(g.sounds.iter().map(|&s| s as usize));
        for wave in 1..=LAST_WAVE {
            let mut g = Game::at_wave(wave);
            while g.wave == wave && g.state == State::Playing {
                g.health = MAX_HEALTH;
                g.step(bot(&g, false));
                listen(&g);
            }
        }
        // Lying on the ground makes Stalkers hit it.
        let mut g = Game::at_wave(14);
        for _ in 0..600 {
            g.health = MAX_HEALTH;
            g.step(Input { dy: 1.0, ..Default::default() });
            g.bullets.clear();
            listen(&g);
        }
        let mut g = Game::at_wave(2);
        while g.state == State::Playing {
            g.step(Input::default());
            listen(&g);
        }
        g.step(START);
        listen(&g);
        for sfx in crate::audio::ALL {
            assert!(heard.contains(&(sfx as usize)), "{sfx:?} is never played");
        }
    }

    #[test]
    fn pause_freezes_the_world() {
        let mut g = Game::new();
        g.step(START);
        let joints = g.hero.joints;
        g.step(Input { dx: 1.0, ..Default::default() });
        assert_eq!((g.state, g.hero.joints), (State::Paused, joints));
    }
}
