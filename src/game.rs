//! Game rules only: no SDL in here, so it can be unit tested anywhere.
//! `Game::step` advances the world by exactly 1/60 s.

use std::f32::consts::{PI, TAU};

pub const W: f32 = 640.0;
pub const H: f32 = 480.0;

const PLAYER_SPEED: f32 = 4.0;
const FOCUS_SPEED: f32 = 1.8;
pub const PLAYER_HIT_RADIUS: f32 = 3.0;
pub const BULLET_RADIUS: f32 = 6.0;
pub const BOSS_RADIUS: f32 = 26.0;
const START_LIVES: u32 = 3;
const INVULNERABLE_FRAMES: u32 = 120;
const PATTERN_FRAMES: u32 = 360;
const MAX_BULLETS: usize = 1500;

#[derive(Clone, Copy, Default)]
pub struct Input {
    /// Movement, each in -1.0..=1.0.
    pub dx: f32,
    pub dy: f32,
    /// Held: move slowly for precise dodging.
    pub focus: bool,
    /// True only on the frame Start was pressed.
    pub start: bool,
}

pub struct Bullet {
    pub x: f32,
    pub y: f32,
    vx: f32,
    vy: f32,
}

impl Bullet {
    fn step(&mut self) {
        self.x += self.vx;
        self.y += self.vy;
    }

    fn on_screen(&self) -> bool {
        let m = BULLET_RADIUS * 2.0;
        self.x > -m && self.x < W + m && self.y > -m && self.y < H + m
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum State {
    Playing,
    Paused,
    GameOver,
}

pub struct Game {
    pub state: State,
    pub x: f32,
    pub y: f32,
    pub lives: u32,
    pub invulnerable: u32,
    pub score: u32,
    pub level: u32,
    pub boss_x: f32,
    pub boss_y: f32,
    pub boss_hp: u32,
    pub shots: Vec<Bullet>,
    pub bullets: Vec<Bullet>,
    frame: u32,
}

impl Game {
    pub fn new() -> Self {
        Game {
            state: State::Playing,
            x: W / 2.0,
            y: H - 60.0,
            lives: START_LIVES,
            invulnerable: INVULNERABLE_FRAMES,
            score: 0,
            level: 1,
            boss_x: W / 2.0,
            boss_y: 90.0,
            boss_hp: Self::max_hp(1),
            shots: Vec::new(),
            bullets: Vec::with_capacity(MAX_BULLETS),
            frame: 0,
        }
    }

    pub fn max_hp(level: u32) -> u32 {
        200 + 100 * level
    }

    pub fn step(&mut self, input: Input) {
        if input.start {
            match self.state {
                State::Playing => self.state = State::Paused,
                State::Paused => self.state = State::Playing,
                State::GameOver => *self = Game::new(),
            }
        }
        if self.state != State::Playing {
            return;
        }

        self.frame += 1;
        self.move_player(input);
        self.boss_x = W / 2.0 + (self.frame as f32 * 0.012).sin() * 200.0;
        self.fire_pattern();

        for b in self.shots.iter_mut().chain(&mut self.bullets) {
            b.step();
        }
        self.shots.retain(Bullet::on_screen);
        self.bullets.retain(Bullet::on_screen);

        self.hit_boss();
        self.hit_player();
    }

    fn move_player(&mut self, input: Input) {
        // Keep diagonals from being faster than straight lines.
        let len = input.dx.hypot(input.dy).max(1.0);
        let speed = if input.focus { FOCUS_SPEED } else { PLAYER_SPEED };
        self.x = (self.x + input.dx / len * speed).clamp(12.0, W - 12.0);
        self.y = (self.y + input.dy / len * speed).clamp(12.0, H - 12.0);

        // The ship always fires.
        if self.frame.is_multiple_of(5) {
            for side in [-7.0, 7.0] {
                self.shots.push(Bullet { x: self.x + side, y: self.y - 14.0, vx: 0.0, vy: -11.0 });
            }
        }
    }

    /// Add new enemy patterns here.
    fn fire_pattern(&mut self) {
        let t = self.frame;
        let speed = 1.8 + 0.2 * self.level.min(8) as f32;
        match (t / PATTERN_FRAMES) % 3 {
            // Spiral with four rotating arms.
            0 if t.is_multiple_of(4) => {
                for arm in 0..4 {
                    self.shoot(t as f32 * 0.045 + arm as f32 * TAU / 4.0, speed);
                }
            }
            // Fans aimed at the player.
            1 if t.is_multiple_of(35) => {
                let aim = (self.y - self.boss_y).atan2(self.x - self.boss_x);
                for i in -4..=4 {
                    self.shoot(aim + i as f32 * PI / 18.0, speed * 1.3);
                }
            }
            // Full rings, each slightly rotated.
            2 if t.is_multiple_of(40) => {
                for i in 0..28 {
                    self.shoot(t as f32 * 0.01 + i as f32 * TAU / 28.0, speed);
                }
            }
            _ => {}
        }
    }

    fn shoot(&mut self, angle: f32, speed: f32) {
        if self.bullets.len() < MAX_BULLETS {
            let (sin, cos) = angle.sin_cos();
            self.bullets.push(Bullet { x: self.boss_x, y: self.boss_y, vx: cos * speed, vy: sin * speed });
        }
    }

    fn hit_boss(&mut self) {
        let (bx, by) = (self.boss_x, self.boss_y);
        let before = self.shots.len();
        self.shots.retain(|s| (s.x - bx).hypot(s.y - by) > BOSS_RADIUS);
        let hits = (before - self.shots.len()) as u32;
        self.score += hits * 10;
        self.boss_hp = self.boss_hp.saturating_sub(hits);
        if self.boss_hp == 0 {
            self.score += 1000 * self.level;
            self.level += 1;
            self.boss_hp = Self::max_hp(self.level);
            self.bullets.clear();
        }
    }

    fn hit_player(&mut self) {
        if self.invulnerable > 0 {
            self.invulnerable -= 1;
            return;
        }
        let reach = PLAYER_HIT_RADIUS + BULLET_RADIUS * 0.7;
        let (x, y) = (self.x, self.y);
        let hit = self.bullets.iter().any(|b| (b.x - x).hypot(b.y - y) < reach)
            || (self.boss_x - x).hypot(self.boss_y - y) < BOSS_RADIUS + PLAYER_HIT_RADIUS;
        if hit {
            self.lives -= 1;
            self.bullets.clear();
            self.invulnerable = INVULNERABLE_FRAMES;
            if self.lives == 0 {
                self.state = State::GameOver;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const START: Input = Input { dx: 0.0, dy: 0.0, focus: false, start: true };

    #[test]
    fn hit_costs_a_life_then_game_over_then_restart() {
        let mut g = Game::new();
        for left in (0..START_LIVES).rev() {
            g.invulnerable = 0;
            g.bullets.push(Bullet { x: g.x, y: g.y, vx: 0.0, vy: 0.0 });
            g.step(Input::default());
            assert_eq!(g.lives, left);
        }
        assert_eq!(g.state, State::GameOver);
        g.step(START);
        assert_eq!((g.state, g.lives), (State::Playing, START_LIVES));
    }

    #[test]
    fn pause_freezes_the_world() {
        let mut g = Game::new();
        g.step(START);
        let x = g.x;
        g.step(Input { dx: 1.0, ..Default::default() });
        assert_eq!((g.state, g.x), (State::Paused, x));
    }

    #[test]
    fn player_stays_on_screen_and_diagonal_is_not_faster() {
        let mut g = Game::new();
        let (x, y) = (g.x, g.y);
        g.step(Input { dx: 1.0, dy: -1.0, ..Default::default() });
        assert!(((g.x - x).hypot(g.y - y) - PLAYER_SPEED).abs() < 0.01);
        for _ in 0..500 {
            g.step(Input { dx: 1.0, dy: 1.0, ..Default::default() });
        }
        assert!(g.x <= W && g.y <= H);
    }

    #[test]
    fn beating_the_boss_advances_the_level() {
        let mut g = Game::new();
        g.boss_hp = 1;
        g.shots.push(Bullet { x: g.boss_x, y: g.boss_y, vx: 0.0, vy: 0.0 });
        g.step(Input::default());
        assert_eq!((g.level, g.boss_hp), (2, Game::max_hp(2)));
    }

    #[test]
    fn long_run_keeps_bullets_bounded() {
        let mut g = Game::new();
        for _ in 0..20_000 {
            g.invulnerable = 2;
            g.step(Input::default());
            assert!(g.bullets.len() <= MAX_BULLETS);
        }
        assert!(g.level > 1);
    }
}
