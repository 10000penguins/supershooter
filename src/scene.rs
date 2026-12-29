//! Draws the game.

use crate::aliens::{Beam, Kind, Ray, Ship, ShotKind};
use crate::app::{App, MENU, OVER_FRAMES, Screen};
use crate::canvas::Canvas;
use crate::game::{FLOOR, Game, H, MAX_HEALTH, SHIELD_GAP, State, W};
use crate::ragdoll::{BONES, HANDS, HEAD, HEAD_RADIUS, NECK, SIZE};
use crate::scores::VERSION;
use crate::vec2::{Vec2, v};

const SKY: u32 = 0x0b1220;
const SKIN: u32 = 0xf4ead0;
const GLOVE: u32 = 0xff8a3c;
const WHITE: u32 = 0xffffff;
const GOLD: u32 = 0xffe45c;
const GREY: u32 = 0x8a94a8;

pub fn draw_app(c: &mut Canvas, app: &App) {
    let middle = W / 2.0;
    let blink = (app.frame / 25).is_multiple_of(2);
    match &app.screen {
        Screen::Playing => draw_game(c, &app.game),
        Screen::Title { item } => {
            world(c, &app.game);
            c.text("SUPERSHOOTER", middle + 4.0, 74.0, 11.0, 0.5, 0x8a3a20);
            c.text("SUPERSHOOTER", middle, 70.0, 11.0, 0.5, GOLD);
            for (i, line) in MENU.iter().enumerate() {
                let (chosen, y) = (i == *item, 190.0 + i as f32 * 36.0);
                c.text(line, middle, y, 5.0, 0.5, if chosen { WHITE } else { 0x5a6c90 });
                if chosen {
                    let side = line.len() as f32 * 10.0 + 24.0;
                    c.text(">", middle - side, y, 5.0, 0.5, GLOVE);
                    c.text("<", middle + side, y, 5.0, 0.5, GLOVE);
                }
            }
            c.text(&format!("VERSION {VERSION}"), 8.0, H - 15.0, 2.0, 0.0, GREY);
            c.text(&format!("BEST {}", app.scores.best()), W - 10.0, H - 15.0, 2.0, 1.0, GREY);
        }
        Screen::Entry { cursor } => {
            world(c, &app.game);
            c.tint(0x000000, 170);
            let title = if app.scores.is_high(app.game.score) { "NEW HIGH SCORE!" } else { "SAVE YOUR SCORE" };
            c.text(title, middle, 70.0, 7.0, 0.5, GOLD);
            c.text(&app.game.score.to_string(), middle, 125.0, 8.0, 0.5, WHITE);
            for (i, &letter) in app.name.iter().enumerate() {
                let x = middle + (i as f32 - 1.0) * 80.0;
                let chosen = i == *cursor;
                let color = if chosen { GOLD } else { WHITE };
                c.text(std::str::from_utf8(&[letter]).unwrap_or(" "), x, 220.0, 14.0, 0.5, color);
                if !chosen || blink {
                    c.rect(x, 302.0, 50.0, 5.0, color);
                }
            }
            c.text("UP DOWN: LETTER   LEFT RIGHT: MOVE", middle, 350.0, 3.0, 0.5, GREY);
            c.text("START: SAVE   B: DO NOT SAVE", middle, 375.0, 3.0, 0.5, GREY);
        }
        Screen::Scores { page, player, new } => {
            sky(c);
            c.text("HIGH SCORES", middle, 28.0, 8.0, 0.5, GOLD);
            let version = app.version(*page);
            let several = app.scores.versions().len() > 1;
            let name = app.player(*page, *player);
            let players = app.scores.players(&version).len();
            let left = if several { format!("< VERSION {version} >") } else { format!("VERSION {version}") };
            let right = match name {
                Some(name) => format!("{name}   {player} OF {players}"),
                None => "ALL PLAYERS".into(),
            };
            c.text(&left, 180.0, 82.0, 4.0, 0.5, GLOVE);
            c.text(&right, 460.0, 82.0, 4.0, 0.5, GLOVE);
            let row = |c: &mut Canvas, y, scale, color, cells: [&str; 4]| {
                for (cell, (x, align)) in cells.iter().zip([(110.0, 1.0), (140.0, 0.0), (400.0, 1.0), (540.0, 1.0)]) {
                    c.text(cell, x, y, scale, align, color);
                }
            };
            row(c, 118.0, 3.0, GREY, ["", "NAME", "SCORE", "WAVE"]);
            let list = app.scores.list(&version, name);
            for (i, e) in list.iter().enumerate() {
                let is_new = *new == Some(i);
                let color = if is_new && blink { GLOVE } else if i == 0 { GOLD } else { WHITE };
                let cells = [&(i + 1).to_string(), &e.name, &e.score.to_string(), &e.reached];
                row(c, 142.0 + i as f32 * 28.0, 4.0, color, cells.map(|s| s as &str));
            }
            if list.is_empty() {
                c.text("NO SCORES YET", middle, 240.0, 5.0, 0.5, GREY);
            }
            let versions = if several { "LEFT RIGHT: VERSION   " } else { "" };
            let help = format!("UP DOWN: PLAYER   {versions}A OR B: BACK");
            c.text(&help, middle, H - 17.0, 3.0, 0.5, GREY);
        }
    }
}

pub fn draw_game(c: &mut Canvas, g: &Game) {
    world(c, g);
    hud(c, g);
}

fn sky(c: &mut Canvas) {
    c.clear(SKY);
    for i in 0..40u32 {
        let (x, y) = ((i * 197 % 640) as f32, (i * 113 % 440) as f32);
        c.rect(x, y, 2.0, 2.0, if i % 3 == 0 { 0x5a6c90 } else { 0x2c3a58 });
    }
    c.rect(W / 2.0, (FLOOR + H) / 2.0 + 2.0, W, H - FLOOR, 0x2a3b34);
    c.rect(W / 2.0, FLOOR + 3.0, W, 2.0, 0x5f8a6c);
}

/// Everything but the numbers.
fn world(c: &mut Canvas, g: &Game) {
    sky(c);

    for s in &g.ships {
        for ray in s.rays() {
            beam(c, &ray, g.frame);
        }
        if s.winding_up() && (g.frame / 4).is_multiple_of(2) {
            for leg in s.course.windows(2) {
                c.beam(leg[0], leg[1], 2.0, 0xffa030);
            }
        }
    }
    let boss = g.ships.iter().find(|s| s.is_boss()).map(|s| s.at);
    for s in &g.ships {
        // Modules sit on arms sticking out of the boss.
        if let (Some(_), Some(boss)) = (s.mount, boss) {
            c.line(boss, s.at, 12.0, 0x3a4256);
        }
    }
    for s in &g.ships {
        if s.mount.is_some() {
            c.circle(s.at.x, s.at.y, s.radius() + 5.0, 0x4a5268);
        }
        ship(c, s);
        if s.is_boss() && !s.rage {
            // Its modules are drawn later, so they are outside the shield.
            shield(c, s.at, s.radius() + 5.0, g.frame, 0x9060e0);
        }
    }
    for (warden, s) in g.shields() {
        let radius = s.radius() + SHIELD_GAP;
        // Pulses run along the line, from the Warden to the bubble.
        let d = s.at - warden.at;
        let (ahead, length) = (d.unit(), (d.len() - radius).max(0.0));
        c.beam(warden.at, warden.at + ahead * length, 2.0, 0x3c90c8);
        let mut t = (g.frame % 12) as f32 * 2.0;
        while t < length {
            let at = warden.at + ahead * t;
            c.circle(at.x, at.y, 2.5, 0xd0f4ff);
            t += 24.0;
        }
        shield(c, s.at, radius, g.frame, 0x3c90c8);
    }
    for b in &g.bullets {
        c.line(b.at, b.at - b.velocity * 0.4, 2.0, 0xffe45c);
    }
    hero(c, g);
    for s in &g.shots {
        match s.kind {
            ShotKind::Bolt | ShotKind::Snake => {
                let color = if s.kind == ShotKind::Bolt { 0xff4f7a } else { 0x30d0c0 };
                c.circle(s.at.x, s.at.y, 5.0, color);
                c.circle(s.at.x, s.at.y, 2.5, WHITE);
            }
            ShotKind::Orb => {
                let pulse = (s.fuse as f32 * 0.4).sin();
                c.circle(s.at.x, s.at.y, 11.0 + pulse, 0xf08020);
                c.circle(s.at.x, s.at.y, 6.0 - pulse, 0xffe8a0);
            }
            ShotKind::Mine => {
                for i in 0..4 {
                    let d = Vec2::from_angle(s.fuse as f32 * 0.03 + i as f32 * 0.785) * 11.0;
                    c.line(s.at - d, s.at + d, 2.5, 0xa0a8b8);
                }
                c.circle(s.at.x, s.at.y, 7.0, 0x505a70);
                let lit = if s.fuse < 60 { s.fuse / 3 % 2 == 0 } else { s.fuse / 20 % 2 == 0 };
                c.circle(s.at.x, s.at.y, 3.0, if lit { 0xff4040 } else { 0x702020 });
            }
            ShotKind::Grenade => {
                c.circle(s.at.x, s.at.y, 7.0, 0x8a94a8);
                let blink = s.fuse / 6 % 2 == 0;
                c.circle(s.at.x, s.at.y, 3.5, if blink { 0xff5030 } else { 0x402020 });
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
    for p in &g.popups {
        let color = if p.points < 0 { 0xff6a5a } else { 0x7dffb0 };
        c.text(&format!("{:+}", p.points), p.at.x, p.at.y, 2.0, 0.5, color);
    }
}

/// A flickering bubble, drawn as a ring of short strokes.
fn shield(c: &mut Canvas, at: Vec2, radius: f32, frame: u32, color: u32) {
    const PARTS: u32 = 28;
    let point = |i: u32| at + Vec2::from_angle(i as f32 * std::f32::consts::TAU / PARTS as f32) * radius;
    for i in 0..PARTS {
        let bright = (i + frame / 4) % 7 < 2;
        c.line(point(i), point(i + 1), 3.0, if bright { 0xe0f0ff } else { color });
    }
}

fn hero(c: &mut Canvas, g: &Game) {
    let j = &g.hero.joints;
    let hurt = g.state == State::Playing && g.safe / 5 % 2 == 1;
    let color = if hurt { 0xff6a5a } else { SKIN };
    for (a, b, _) in BONES {
        c.line(j[a], j[b], 3.5 * SIZE, color);
    }
    // Scarf ends trail behind the neck.
    let trail = v(-g.hero.velocity.x * 2.2, 7.0 - g.hero.velocity.y * 1.2) * SIZE;
    c.line(j[NECK], j[NECK] + trail + v(-1.5, 0.0), 2.0, 0x35c4b5);
    c.line(j[NECK], j[NECK] + trail + v(2.0, 1.5), 1.8, 0x279488);

    let head = j[HEAD];
    c.circle(head.x, head.y, HEAD_RADIUS, color);
    // Goggles lie across the face, so they tilt with the head.
    let up = (head - j[NECK]).unit();
    let side = v(-up.y, up.x) * (2.0 * SIZE);
    if g.state == State::GameOver {
        for eye in [head + side, head - side] {
            c.line(eye + v(-1.3, -1.3), eye + v(1.3, 1.3), 1.0, SKY);
            c.line(eye + v(-1.3, 1.3), eye + v(1.3, -1.3), 1.0, SKY);
        }
    } else {
        c.line(head + side, head - side, 3.6 * SIZE, 0x27405e);
        c.circle(head.x + side.x, head.y + side.y, 1.1 * SIZE, 0x9be8ff);
        c.circle(head.x - side.x, head.y - side.y, 1.1 * SIZE, 0x9be8ff);
    }
    for hand in HANDS {
        c.circle(j[hand].x, j[hand].y, 3.0 * SIZE, GLOVE);
    }
}

fn beam(c: &mut Canvas, r: &Ray, frame: u32) {
    let (width, from, end) = (r.reach * 2.0, r.from, r.end());
    match r.beam {
        Some(Beam::LaserWarning) if (frame / 4).is_multiple_of(2) => c.beam(from, end, 2.0, 0xff5050),
        Some(Beam::Laser) => {
            c.beam(from, end, width, 0xd02840);
            c.beam(from, end, width * 0.5, 0xffd0d0);
        }
        Some(Beam::Tractor) => {
            // Rungs travel up the beam, towards the ship.
            let ahead = Vec2::from_angle(r.aim);
            let side = v(ahead.y, -ahead.x) * (width / 2.0);
            let length = (end - from).len();
            let mut t = 40.0 - (frame % 20) as f32 * 2.0;
            while t < length {
                let middle = from + ahead * t;
                c.beam(middle - side, middle + side, 3.0, 0x4fd07a);
                t += 40.0;
            }
            c.beam(from + side, end + side, 2.0, 0x2f7a4a);
            c.beam(from - side, end - side, 2.0, 0x2f7a4a);
        }
        _ => {}
    }
}

fn ship(c: &mut Canvas, s: &Ship) {
    let hue = |color| if s.flash > 6 { WHITE } else { color };
    // Drawn pointing along its aim, which is down for most. Bosses stay
    // level; only their cannons turn.
    let ahead = if s.is_boss() { v(0.0, 1.0) } else { Vec2::from_angle(s.aim) };
    let p = |x: f32, y: f32| s.at + ahead * y + v(ahead.y, -ahead.x) * x;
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
            for i in -2..=2 {
                let lit = (s.age / 8 + i).rem_euclid(5) == 0;
                line(p(i as f32 * 14.0, 6.0), p(i as f32 * 14.0, 6.0), 7.0, if lit { 0xfff080 } else { 0x9a5c3c });
            }
        }
        Kind::Weaver => {
            for (x, y) in [(-16.0, -6.0), (-6.0, 4.0), (6.0, -4.0), (16.0, 6.0)] {
                line(p(x, y), p(x, y), 13.0, 0x1f9c90);
            }
            line(p(-16.0, -6.0), p(-6.0, 4.0), 5.0, 0x30d0c0);
            line(p(-6.0, 4.0), p(6.0, -4.0), 5.0, 0x30d0c0);
            line(p(6.0, -4.0), p(16.0, 6.0), 5.0, 0x30d0c0);
            line(p(0.0, 0.0), p(0.0, 0.0), 6.0, 0xe0fffa);
        }
        Kind::Stalker => {
            line(p(0.0, 18.0), p(0.0, -10.0), 9.0, 0xffa030);
            line(p(0.0, 2.0), p(-17.0, -15.0), 5.0, 0xc05a18);
            line(p(0.0, 2.0), p(17.0, -15.0), 5.0, 0xc05a18);
            line(p(-4.0, 8.0), p(-4.0, 8.0), 4.0, 0x301000);
            line(p(4.0, 8.0), p(4.0, 8.0), 4.0, 0x301000);
        }
        Kind::Sower => {
            line(p(-16.0, -8.0), p(16.0, -8.0), 12.0, 0x5c6a88);
            for x in [-13.0, 0.0, 13.0] {
                line(p(x, -4.0), p(x, 10.0), 8.0, 0x8a98b8);
                line(p(x, 12.0), p(x, 12.0), 5.0, 0xff4040);
            }
        }
        Kind::Splitter => {
            line(p(-9.0, 0.0), p(-9.0, 0.0), 22.0, 0xb85a10);
            line(p(9.0, 0.0), p(9.0, 0.0), 22.0, 0xb85a10);
            line(p(0.0, -14.0), p(0.0, 14.0), 4.0, 0xffe8a0);
            line(p(-9.0, 0.0), p(-9.0, 0.0), 9.0, 0xf0a040);
            line(p(9.0, 0.0), p(9.0, 0.0), 9.0, 0xf0a040);
        }
        Kind::Warden => {
            line(p(0.0, -16.0), p(17.0, 0.0), 6.0, 0x3c90c8);
            line(p(17.0, 0.0), p(0.0, 16.0), 6.0, 0x3c90c8);
            line(p(0.0, 16.0), p(-17.0, 0.0), 6.0, 0x3c90c8);
            line(p(-17.0, 0.0), p(0.0, -16.0), 6.0, 0x3c90c8);
            line(p(0.0, 0.0), p(0.0, 0.0), 14.0, 0xd0f4ff);
        }
        Kind::Dreadnought => {
            line(p(-44.0, -6.0), p(44.0, -6.0), 40.0, 0x6a3440);
            line(p(-24.0, 16.0), p(24.0, 16.0), 44.0, 0x8c4450);
            line(p(-52.0, -26.0), p(-30.0, -40.0), 10.0, 0xb86470);
            line(p(52.0, -26.0), p(30.0, -40.0), 10.0, 0xb86470);
            for x in [-30.0, 0.0, 30.0] {
                line(p(x, -14.0), p(x, -14.0), 13.0, 0x2c1218);
                line(p(x, -14.0), p(x, -14.0), 6.0, if s.rage { 0xff5030 } else { 0xffc85a });
            }
        }
        Kind::Loom => {
            line(p(-17.0, -9.0), p(17.0, -9.0), 7.0, 0xb03060);
            line(p(-17.0, 11.0), p(17.0, 11.0), 7.0, 0xb03060);
            for x in [-14.0, -7.0, 0.0, 7.0, 14.0] {
                line(p(x, -8.0), p(x, 10.0), 2.5, 0xffb0c8);
            }
        }
        Kind::Overlord => {
            line(p(-50.0, -10.0), p(50.0, -10.0), 52.0, 0x2c5a4c);
            line(p(0.0, -20.0), p(0.0, 22.0), 88.0, 0x3a7a66);
            for side in [-1.0, 1.0] {
                line(p(side * 40.0, -40.0), p(side * 66.0, -64.0), 9.0, 0x62b89c);
                line(p(side * 66.0, -64.0), p(side * 54.0, -84.0), 7.0, 0x62b89c);
            }
            // One great eye that watches the hero, red with rage.
            let look = s.rays().first().map_or(0.0, |r| Vec2::from_angle(r.aim).x * 14.0);
            line(p(-16.0, -26.0), p(16.0, -26.0), 36.0, 0xe8f4e0);
            line(p(look, -24.0), p(look, -24.0), 24.0, if s.rage { 0xe02020 } else { 0xd09020 });
            line(p(look, -24.0), p(look, -24.0), 10.0, 0x101810);
        }
    }
    if s.is_boss() {
        let cannons = s.rays();
        let size = if cannons.len() == 1 { 1.4 } else { 1.0 };
        for ray in cannons {
            let aim = Vec2::from_angle(ray.aim) * size;
            let glow = if ray.beam.is_some() { 0xff5050 } else { 0x802838 };
            c.line(ray.from, ray.from + aim * 20.0, 15.0 * size, 0x1c1828);
            c.line(ray.from + aim * 20.0, ray.from + aim * 21.0, 8.0 * size, glow);
        }
        let (full, top) = (s.radius() * 2.2, (s.at.y - s.radius() - 14.0).max(5.0));
        let width = full * s.hp as f32 / s.max_hp as f32;
        c.rect(s.at.x, top, full + 4.0, 9.0, 0x30264e);
        c.rect(s.at.x - (full - width) / 2.0, top, width, 5.0, 0xff5078);
    }
}

fn hud(c: &mut Canvas, g: &Game) {
    let width = 150.0 * g.health as f32 / MAX_HEALTH as f32;
    c.rect(87.0, H - 9.0, 154.0, 12.0, 0x101810);
    c.rect(12.0 + width / 2.0, H - 9.0, width, 8.0, if g.health > 30 { 0x58d878 } else { 0xff5040 });
    c.text(&g.score.to_string(), W - 8.0, 8.0, 4.0, 1.0, if g.best > 0 && g.score > g.best { GOLD } else { WHITE });
    c.text(&format!("BEST {}", g.best.max(g.score)), W - 10.0, H - 15.0, 2.0, 1.0, GREY);
    let wave = format!("WAVE {}", g.wave);
    c.text(&wave, W / 2.0, H - 15.0, 2.0, 0.5, WHITE);

    match g.state {
        State::Playing if g.banner > 0 => c.text(&wave, W / 2.0, 150.0, 8.0, 0.5, 0xffe45c),
        State::Playing => {}
        State::Paused => {
            c.tint(0x000000, 150);
            c.text("PAUSED", W / 2.0, 170.0, 8.0, 0.5, WHITE);
            c.text("START: CONTINUE", W / 2.0, 235.0, 4.0, 0.5, GREY);
            c.text("B: GIVE UP", W / 2.0, 265.0, 4.0, 0.5, GREY);
        }
        State::GameOver => {
            c.text("GAME OVER", W / 2.0, 170.0, 8.0, 0.5, 0xff6a5a);
            c.text(&format!("SCORE {}", g.score), W / 2.0, 225.0, 5.0, 0.5, WHITE);
        }
        State::Won => {
            c.text("CONGRATULATIONS!", W / 2.0, 120.0, 9.0, 0.5, GOLD);
            c.text("YOU WON!", W / 2.0, 180.0, 8.0, 0.5, WHITE);
            c.text(&format!("SCORE {}", g.score), W / 2.0, 235.0, 5.0, 0.5, WHITE);
        }
    }
    if g.over_for >= OVER_FRAMES {
        c.text("PRESS START", W / 2.0, 275.0, 4.0, 0.5, GREY);
    }
}
