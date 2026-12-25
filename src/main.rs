mod canvas;
mod game;
#[cfg(any(target_arch = "aarch64", all(test, target_os = "linux")))]
#[cfg_attr(not(target_arch = "aarch64"), allow(dead_code))] // PC builds only test it.
mod handheld;
#[cfg(not(target_arch = "aarch64"))]
mod desktop;
mod platform;

#[cfg(not(target_arch = "aarch64"))]
use desktop::Platform;
#[cfg(target_arch = "aarch64")]
use handheld::Platform;

use canvas::Canvas;
use game::{BOSS_RADIUS, BULLET_RADIUS, Game, H, Input, PLAYER_HIT_RADIUS, State, W};
use std::time::{Duration, Instant};

const FRAME: Duration = Duration::from_nanos(1_000_000_000 / 60);

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] => play(),
        // Needs no screen or controls: a quick check that the program works.
        ["--screenshot", path] => screenshot(path),
        _ => Err("usage: supershooter [--screenshot FILE.ppm]".into()),
    }
}

fn play() -> Result<(), String> {
    let mut platform = Platform::new()?;
    let mut canvas = Canvas::new();
    let mut game = Game::new();
    let mut start_was_down = false;
    let mut frame_start = Instant::now();

    // One game step per frame. If a frame ever takes too long the game slows
    // down rather than skipping, so bullets never jump.
    loop {
        let c = platform.controls();
        if c.quit {
            return Ok(());
        }
        let start = c.start && !start_was_down;
        start_was_down = c.start;
        game.step(Input { dx: c.dx, dy: c.dy, focus: c.focus, start });

        draw(&mut canvas, &game);
        platform.present(&canvas)?;

        // Normally `present` has waited for the display. If it returned clearly
        // too early there is no vsync, so keep time ourselves.
        let spent = frame_start.elapsed();
        if spent < FRAME.mul_f32(0.9) {
            std::thread::sleep(FRAME - spent);
        }
        frame_start = Instant::now();
    }
}

fn screenshot(path: &str) -> Result<(), String> {
    let mut canvas = Canvas::new();
    let mut game = Game::new();
    let begin = Instant::now();
    for _ in 0..300 {
        game.step(Input::default());
        draw(&mut canvas, &game);
    }
    println!("300 frames, {:.2} ms each", begin.elapsed().as_secs_f32() * 1000.0 / 300.0);
    canvas.save_ppm(path).map_err(|e| format!("{path}: {e}"))
}

fn draw(c: &mut Canvas, g: &Game) {
    c.clear(0x0a0818);

    for s in &g.shots {
        c.rect(s.x, s.y, 3.0, 12.0, 0x78e6ff);
    }

    c.circle(g.boss_x, g.boss_y, BOSS_RADIUS, 0xc83cdc);
    c.circle(g.boss_x, g.boss_y, BOSS_RADIUS * 0.5, 0xffc85a);

    // Blink while invulnerable.
    if g.state != State::GameOver && (g.invulnerable / 6).is_multiple_of(2) {
        c.rect(g.x, g.y + 4.0, 24.0, 6.0, 0x5aa0ff);
        c.rect(g.x, g.y, 8.0, 24.0, 0x5aa0ff);
        c.circle(g.x, g.y, PLAYER_HIT_RADIUS, 0xffffff);
    }

    for b in &g.bullets {
        c.circle(b.x, b.y, BULLET_RADIUS, 0xff466e);
        c.circle(b.x, b.y, BULLET_RADIUS * 0.5, 0xffffff);
    }

    // Boss health, lives, score.
    let health = (W - 20.0) * g.boss_hp as f32 / Game::max_hp(g.level) as f32;
    c.rect(10.0 + health / 2.0, 10.0, health, 5.0, 0xff5078);
    for i in 0..g.lives {
        c.circle(18.0 + i as f32 * 16.0, H - 16.0, 6.0, 0x5aa0ff);
    }
    c.number(g.score, W - 12.0, H - 26.0, 0xffffff);

    match g.state {
        State::Playing => {}
        State::Paused => {
            c.tint(0x000000, 150);
            c.rect(W / 2.0 - 14.0, H / 2.0, 12.0, 50.0, 0xffffff);
            c.rect(W / 2.0 + 14.0, H / 2.0, 12.0, 50.0, 0xffffff);
        }
        State::GameOver => c.tint(0x780014, 150),
    }
}
