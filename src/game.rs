//! Game rules only: no screen or input devices, so it can be tested anywhere.
//! `Game::step` advances the world by exactly 1/60 s.

use crate::aliens::{self, Beam, Kind, Ship, Shot, ShotKind};
use crate::audio::Sfx;
use crate::ragdoll::{HANDS, NECK, Ragdoll};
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

#[derive(Clone, Copy, Default)]
pub struct Input {
    /// Movement, each in -1.0..=1.0.
    pub dx: f32,
    pub dy: f32,
    /// Held: stiffen the arms to aim straight up, and move slower.
    pub brace: bool,
    /// True only on the frame Start was pressed.
    pub start: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum State {
    Playing,
    Paused,
    GameOver,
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
    pub frame: u32,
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
            frame: 0,
            sounds: Vec::new(),
        }
    }

    pub fn step(&mut self, input: Input) {
        self.sounds.clear();
        if input.start {
            match self.state {
                State::Playing => self.state = State::Paused,
                State::Paused => self.state = State::Playing,
                State::GameOver => *self = Game::new(),
            }
            self.sound(Sfx::Pause);
        }
        if self.state == State::Paused {
            return;
        }
        let alive = self.state == State::Playing;

        self.frame += 1;
        self.safe = self.safe.saturating_sub(1);
        let mut steer = v(input.dx, input.dy);
        if steer.len() > 1.0 {
            steer = steer.unit();
        }
        self.hero.step(steer, input.brace, !alive);
        if alive {
            self.shoot();
            self.advance_wave();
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
            self.hero.kick(hand, direction * -0.3);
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
            self.sound(Sfx::WaveClear);
            self.score += 100 * self.wave;
            self.wave += 1;
            self.banner = BANNER_FRAMES;
            self.health = (self.health + WAVE_HEAL).min(MAX_HEALTH);
            self.shots.clear();
        }
    }

    fn step_ships(&mut self, alive: bool) {
        let tier = aliens::tier(self.wave);
        let mut ships = std::mem::take(&mut self.ships);
        for ship in &mut ships {
            let beam_before = ship.beam();
            ship.step(self.hero.joints[NECK]);
            if !alive {
                continue;
            }
            if ship.beam() != beam_before {
                match ship.beam() {
                    Some(Beam::LaserWarning) => self.sound(Sfx::LaserWarning),
                    Some(Beam::Laser) => self.sound(Sfx::Laser),
                    Some(Beam::Tractor) => self.sound(Sfx::Tractor),
                    None => {}
                }
            }
            let hero = self.hero.joints[NECK];
            let shots_before = self.shots.len();
            ship.fire(hero, tier, &mut self.shots);
            if let Some(shot) = self.shots.get(shots_before) {
                let missile = shot.kind == ShotKind::Missile;
                self.sound(if missile { Sfx::Missile } else { Sfx::AlienShot });
            }
            match ship.beam() {
                Some(Beam::Laser) => {
                    let reach = ship.beam_reach();
                    let struck = (0..self.hero.joints.len()).find(|&i| {
                        ship.beam_offset(self.hero.joints[i]).is_some_and(|off| off.abs() < reach)
                    });
                    if let Some(joint) = struck {
                        self.hurt(20, joint, Vec2::from_angle(ship.aim) * 5.0);
                    }
                }
                Some(Beam::Tractor) => {
                    // Lifts every limb in the beam, and so drags the hero along.
                    for i in 0..self.hero.joints.len() {
                        let j = self.hero.joints[i];
                        if ship.beam_offset(j).is_some_and(|off| off.abs() < ship.beam_reach()) {
                            self.hero.kick(i, v(0.0, -0.45));
                            self.hero.velocity.y -= 0.045;
                        }
                    }
                }
                _ => {}
            }
            if let Some(joint) = self.hero.touched_by(ship.at, ship.radius() * 0.8) {
                self.hurt(12, joint, (hero - ship.at).unit() * 6.0);
            }
        }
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
            if s.kind != ShotKind::Bolt && (s.fuse == 0 || s.at.y > FLOOR) {
                self.burst(s.at, 14, 0xffb060);
                self.sound(Sfx::BombBurst);
                if s.kind == ShotKind::Bomb {
                    aliens::burst(s.at, &mut shrapnel);
                }
                return false;
            }
            s.fuse > 0 && s.at.y < FLOOR && s.at.y > -60.0 && s.at.x > -30.0 && s.at.x < W + 30.0
        });
        shots.append(&mut shrapnel);
        self.shots = shots;
    }

    fn step_bullets(&mut self) {
        let mut bullets = std::mem::take(&mut self.bullets);
        bullets.retain_mut(|b| {
            b.velocity.y += BULLET_GRAVITY;
            b.at += b.velocity;
            if let Some(ship) = self.ships.iter_mut().find(|s| (s.at - b.at).len() < s.radius() + 2.0) {
                ship.hp = ship.hp.saturating_sub(1);
                ship.flash = 4;
                return false;
            }
            // Missiles can be shot down.
            let missile = self
                .shots
                .iter()
                .position(|s| s.kind == ShotKind::Missile && (s.at - b.at).len() < s.radius() + 5.0);
            if let Some(i) = missile {
                let s = self.shots.swap_remove(i);
                self.score += 20;
                self.sound(Sfx::BombBurst);
                self.burst(s.at, 8, 0xffb060);
                return false;
            }
            b.at.x > -10.0 && b.at.x < W + 10.0 && b.at.y > -10.0 && b.at.y < FLOOR
        });
        self.bullets = bullets;

        let mut ships = std::mem::take(&mut self.ships);
        ships.retain(|s| {
            if s.hp == 0 {
                self.score += s.points();
                self.sound(if s.kind == Kind::Mothership { Sfx::BossExplode } else { Sfx::Explode });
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
        self.health = self.health.saturating_sub(damage);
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
    use crate::aliens::WAVES;
    use std::collections::HashSet;

    const START: Input = Input { dx: 0.0, dy: 0.0, brace: false, start: true };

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
        for s in g.ships.iter().filter(|_| dodge) {
            let Some(off) = s.beam_offset(me) else { continue };
            if matches!(s.beam(), Some(Beam::Laser | Beam::LaserWarning)) && off.abs() < s.beam_reach() + 40.0 {
                dx = if off > 0.0 { 1.0 } else { -1.0 };
            }
        }
        Input { dx, dy: if me.y < 370.0 { 0.5 } else { 0.0 }, brace: (g.frame / 60).is_multiple_of(2), start: false }
    }

    #[test]
    fn every_wave_can_be_beaten() {
        for wave in 1..=WAVES.len() as u32 + 5 {
            let mut g = Game::at_wave(wave);
            let mut frames = 0;
            while g.wave == wave {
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
            while g.state == State::Playing && g.wave < 60 {
                let brace = (g.frame / (30 + i * 7)).is_multiple_of(2);
                g.step(Input { brace, ..bot(&g, true) });
            }
            assert!(g.wave < 60, "it should not be endless");
            total += g.wave;
        }
        let average = total as f32 / BOTS as f32;
        println!("bots reach wave {average:.1} on average");
        assert!((2.5..12.0).contains(&average), "bots reach wave {average} on average");
    }

    #[test]
    fn standing_still_is_deadly_and_start_restarts() {
        let mut g = Game::at_wave(2);
        for _ in 0..60 * 180 {
            g.step(Input::default());
        }
        assert_eq!(g.state, State::GameOver);
        g.step(START);
        assert_eq!((g.state, g.wave, g.health), (State::Playing, 1, MAX_HEALTH));
    }

    #[test]
    fn every_kind_of_ship_uses_its_own_weapon() {
        let kinds: HashSet<Kind> = WAVES.iter().flat_map(|w| w.iter().map(|&(k, _)| k)).collect();
        assert_eq!(kinds.len(), 8);
        for wave in 1..=WAVES.len() as u32 {
            for mut ship in aliens::spawn(wave) {
                let (mut shots, mut beamed) = (Vec::new(), false);
                for _ in 0..1200 {
                    ship.step(v(320.0, 380.0));
                    ship.fire(v(320.0, 380.0), 0, &mut shots);
                    beamed |= ship.beam().is_some();
                }
                assert!(beamed || !shots.is_empty(), "{:?} never attacks", ship.kind);
                assert!((0.0..=W).contains(&ship.at.x) && ship.at.y > 0.0, "{:?} left the screen", ship.kind);
            }
        }
    }

    #[test]
    fn lancer_aims_at_the_hero_then_freezes_until_it_has_fired() {
        let mut ship = aliens::spawn(4).into_iter().find(|s| s.kind == Kind::Lancer).unwrap();
        let hero = v(80.0, 400.0);
        while ship.beam().is_none() {
            ship.step(hero);
        }
        assert!(ship.beam_offset(hero).unwrap().abs() < 15.0, "aimed at the hero");
        let (at, aim) = (ship.at, ship.aim);
        let mut fired = false;
        // The hero runs away, but the ship has already chosen.
        while ship.beam().is_some() {
            assert_eq!((ship.at, ship.aim), (at, aim));
            fired |= ship.beam() == Some(Beam::Laser);
            ship.step(v(600.0, 300.0));
        }
        assert!(fired);
        for _ in 0..60 {
            ship.step(v(600.0, 300.0));
        }
        assert!(ship.aim < aim - 0.3 && ship.at != at, "moves and aims again");
    }

    #[test]
    fn tractor_beam_lifts_the_hero() {
        let height = |with_beam: bool| {
            let mut g = Game::at_wave(7);
            g.banner = 0;
            g.ships = aliens::spawn(7);
            g.ships.retain(|s| s.kind == Kind::Tractor);
            for _ in 0..400 {
                g.health = MAX_HEALTH;
                g.ships[0].hp = 1000;
                g.step(Input::default());
                if with_beam && g.ships[0].beam().is_some() {
                    g.ships[0].at.x = g.hero.joints[NECK].x;
                    return (0..60).fold(g.hero.joints[NECK].y, |_, _| {
                        let x = g.hero.joints[NECK].x;
                        g.hero.velocity.x += (g.ships[0].at.x - x) * 0.05;
                        g.step(Input::default());
                        g.hero.joints[NECK].y
                    });
                }
            }
            g.hero.joints[NECK].y
        };
        assert!(height(true) < height(false) - 15.0);
    }

    #[test]
    fn every_sound_is_used() {
        let mut heard = HashSet::new();
        let mut listen = |g: &Game| heard.extend(g.sounds.iter().map(|&s| s as usize));
        for wave in 1..=WAVES.len() as u32 {
            let mut g = Game::at_wave(wave);
            while g.wave == wave {
                g.health = MAX_HEALTH;
                g.step(bot(&g, false));
                listen(&g);
            }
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
