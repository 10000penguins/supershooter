//! Draws the game.

use crate::aliens::{Beam, Kind, Ship, ShotKind};
use crate::canvas::Canvas;
use crate::game::{FLOOR, Game, H, MAX_HEALTH, State, W};
use crate::ragdoll::{BONES, HANDS, HEAD, HEAD_RADIUS, NECK};
use crate::vec2::{Vec2, v};

const SKY: u32 = 0x0b1220;
const SKIN: u32 = 0xf4ead0;
const GLOVE: u32 = 0xff8a3c;
const WHITE: u32 = 0xffffff;

pub fn draw(c: &mut Canvas, g: &Game) {
    c.clear(SKY);
    for i in 0..40u32 {
        let (x, y) = ((i * 197 % 640) as f32, (i * 113 % 440) as f32);
        c.rect(x, y, 2.0, 2.0, if i % 3 == 0 { 0x5a6c90 } else { 0x2c3a58 });
    }
    c.rect(W / 2.0, (FLOOR + H) / 2.0 + 2.0, W, H - FLOOR, 0x2a3b34);
    c.rect(W / 2.0, FLOOR + 3.0, W, 2.0, 0x5f8a6c);

    for s in &g.ships {
        beam(c, s, g.frame);
    }
    for s in &g.ships {
        ship(c, s);
    }
    for b in &g.bullets {
        c.line(b.at, b.at - b.velocity * 0.4, 2.0, 0xffe45c);
    }
    hero(c, g);
    for s in &g.shots {
        match s.kind {
            ShotKind::Bolt => {
                c.circle(s.at.x, s.at.y, 5.0, 0xff4f7a);
                c.circle(s.at.x, s.at.y, 2.5, WHITE);
            }
            ShotKind::Bomb => {
                c.circle(s.at.x, s.at.y, 8.0, 0x8a94a8);
                let blink = s.fuse / 6 % 2 == 0;
                c.circle(s.at.x, s.at.y, 4.0, if blink { 0xff5030 } else { 0x402020 });
            }
            ShotKind::Missile => {
                let d = s.velocity.unit();
                c.line(s.at - d * 8.0, s.at - d * 15.0, 4.0, 0xffa030);
                c.line(s.at + d * 7.0, s.at - d * 7.0, 6.0, 0xb48cff);
            }
        }
    }
    for s in &g.sparks {
        c.rect(s.at.x, s.at.y, 3.0, 3.0, s.color);
    }
    hud(c, g);
}

fn hero(c: &mut Canvas, g: &Game) {
    let j = &g.hero.joints;
    let hurt = g.state == State::Playing && g.safe / 5 % 2 == 1;
    let color = if hurt { 0xff6a5a } else { SKIN };
    for (a, b, _) in BONES {
        c.line(j[a], j[b], 3.5, color);
    }
    // Scarf ends trail behind the neck.
    let trail = v(-g.hero.velocity.x * 2.2, 7.0 - g.hero.velocity.y * 1.2);
    c.line(j[NECK], j[NECK] + trail + v(-2.0, 0.0), 3.0, 0x35c4b5);
    c.line(j[NECK], j[NECK] + trail + v(3.0, 2.0), 2.5, 0x279488);

    let head = j[HEAD];
    c.circle(head.x, head.y, HEAD_RADIUS, color);
    // Goggles lie across the face, so they tilt with the head.
    let up = (head - j[NECK]).unit();
    let side = v(-up.y, up.x) * 2.0;
    if g.state == State::GameOver {
        for eye in [head + side, head - side] {
            c.line(eye + v(-2.0, -2.0), eye + v(2.0, 2.0), 1.5, SKY);
            c.line(eye + v(-2.0, 2.0), eye + v(2.0, -2.0), 1.5, SKY);
        }
    } else {
        c.line(head + side, head - side, 3.6, 0x27405e);
        c.circle(head.x + side.x, head.y + side.y, 1.1, 0x9be8ff);
        c.circle(head.x - side.x, head.y - side.y, 1.1, 0x9be8ff);
    }
    for hand in HANDS {
        c.circle(j[hand].x, j[hand].y, 3.0, GLOVE);
    }
}

fn beam(c: &mut Canvas, s: &Ship, frame: u32) {
    let (x, top) = (s.at.x, s.at.y);
    let (middle, height) = ((top + FLOOR) / 2.0, (FLOOR - top).max(0.0));
    let width = s.beam_reach() * 2.0;
    match s.beam() {
        Some(Beam::LaserWarning) if (frame / 4).is_multiple_of(2) => c.beam(s.at, s.beam_end(), 2.0, 0xff5050),
        Some(Beam::Laser) => {
            c.beam(s.at, s.beam_end(), width, 0xd02840);
            c.beam(s.at, s.beam_end(), width * 0.5, 0xffd0d0);
        }
        Some(Beam::Tractor) => {
            for i in 0..12 {
                let t = (i as f32 * 40.0 - frame as f32 * 2.0).rem_euclid(480.0);
                if t < height {
                    c.rect(x, top + t, width, 3.0, 0x4fd07a);
                }
            }
            for side in [-1.0, 1.0] {
                c.rect(x + side * width / 2.0, middle, 2.0, height, 0x2f7a4a);
            }
        }
        _ => {}
    }
}

fn ship(c: &mut Canvas, s: &Ship) {
    let hue = |color| if s.flash > 0 { WHITE } else { color };
    let p = |x: f32, y: f32| s.at + v(x, y);
    let mut line = |a: Vec2, b: Vec2, w: f32, color| c.line(a, b, w, hue(color));
    match s.kind {
        Kind::Dart => {
            line(p(-14.0, -10.0), p(0.0, 12.0), 6.0, 0x58b4ff);
            line(p(14.0, -10.0), p(0.0, 12.0), 6.0, 0x58b4ff);
            line(p(0.0, -8.0), p(0.0, 8.0), 8.0, 0xd8f0ff);
        }
        Kind::Fan => {
            for x in [-18.0, -9.0, 0.0, 9.0, 18.0_f32] {
                line(p(0.0, -12.0), p(x, 13.0 - x.abs() * 0.5), 5.0, 0xffb03c);
            }
            line(p(-6.0, -12.0), p(6.0, -12.0), 10.0, 0xffe0a0);
        }
        Kind::Bomber => {
            line(p(-12.0, 0.0), p(12.0, 0.0), 24.0, 0x7d8a58);
            line(p(-20.0, -10.0), p(20.0, -10.0), 5.0, 0xb4c480);
            line(p(0.0, 6.0), p(0.0, 10.0), 12.0, 0x20281a);
        }
        Kind::Lancer => {
            // Drawn pointing along its aim.
            let ahead = Vec2::from_angle(s.aim);
            let p = |x: f32, y: f32| s.at + ahead * y + v(ahead.y, -ahead.x) * x;
            line(p(0.0, -18.0), p(0.0, 18.0), 9.0, 0xe04858);
            line(p(-18.0, -10.0), p(0.0, -2.0), 6.0, 0x98283c);
            line(p(18.0, -10.0), p(0.0, -2.0), 6.0, 0x98283c);
            line(p(0.0, 14.0), p(0.0, 20.0), 4.0, 0xffd0d0);
        }
        Kind::Hive => {
            for (x, y) in [(0.0, -10.0), (-10.0, -4.0), (10.0, -4.0), (-10.0, 8.0), (10.0, 8.0), (0.0, 13.0)] {
                line(p(x, y), p(x, y), 14.0, 0x9468e8);
                line(p(x, y), p(x, y), 6.0, 0x2c1850);
            }
        }
        Kind::Spinner => {
            for i in 0..3 {
                let d = Vec2::from_angle(s.age as f32 * 0.08 + i as f32 * 2.094);
                line(s.at, s.at + d * 19.0, 7.0, 0xff6ad0);
            }
            line(s.at, s.at, 15.0, 0xffd8f4);
        }
        Kind::Tractor => {
            line(p(-15.0, -4.0), p(-15.0, 16.0), 7.0, 0x48b870);
            line(p(15.0, -4.0), p(15.0, 16.0), 7.0, 0x48b870);
            line(p(-15.0, -8.0), p(15.0, -8.0), 13.0, 0x2f7a4a);
            line(p(0.0, -8.0), p(0.0, -8.0), 9.0, 0xd0ffe0);
        }
        Kind::Mothership => {
            line(p(-34.0, 6.0), p(34.0, 6.0), 26.0, 0x5a4a90);
            line(p(-18.0, -14.0), p(18.0, -14.0), 34.0, 0x7c68c0);
            line(p(-40.0, 0.0), p(-46.0, 28.0), 9.0, 0x8f7cd8);
            line(p(40.0, 0.0), p(46.0, 28.0), 9.0, 0x8f7cd8);
            line(p(0.0, 14.0), p(0.0, 26.0), 18.0, 0x30264e);
            for i in -2..=2 {
                let lit = (s.age / 8 + i).rem_euclid(5) == 0;
                line(p(i as f32 * 14.0, 6.0), p(i as f32 * 14.0, 6.0), 7.0, if lit { 0xfff080 } else { 0x9a5c3c });
            }
            let width = 90.0 * s.hp as f32 / s.max_hp as f32;
            c.rect(s.at.x, s.at.y - 42.0, 90.0, 5.0, 0x30264e);
            c.rect(s.at.x - (90.0 - width) / 2.0, s.at.y - 42.0, width, 5.0, 0xff5078);
        }
    }
}

fn hud(c: &mut Canvas, g: &Game) {
    let width = 150.0 * g.health as f32 / MAX_HEALTH as f32;
    c.rect(87.0, H - 9.0, 154.0, 12.0, 0x101810);
    c.rect(12.0 + width / 2.0, H - 9.0, width, 8.0, if g.health > 30 { 0x58d878 } else { 0xff5040 });
    c.text(&g.score.to_string(), W - 10.0, H - 15.0, 2.0, 1.0, WHITE);
    let wave = format!("WAVE {}", g.wave);
    c.text(&wave, W / 2.0, H - 15.0, 2.0, 0.5, WHITE);

    match g.state {
        State::Playing if g.banner > 0 => c.text(&wave, W / 2.0, 150.0, 8.0, 0.5, 0xffe45c),
        State::Playing => {}
        State::Paused => {
            c.tint(0x000000, 150);
            c.text("PAUSED", W / 2.0, 200.0, 8.0, 0.5, WHITE);
        }
        State::GameOver => {
            c.text("GAME OVER", W / 2.0, 170.0, 8.0, 0.5, 0xff6a5a);
            c.text("PRESS START", W / 2.0, 230.0, 4.0, 0.5, WHITE);
        }
    }
}
