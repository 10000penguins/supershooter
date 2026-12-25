mod aliens;
mod audio;
mod canvas;
mod game;
#[cfg(any(target_arch = "aarch64", all(test, target_os = "linux")))]
#[cfg_attr(not(target_arch = "aarch64"), allow(dead_code))] // PC builds only test it.
mod handheld;
#[cfg(not(target_arch = "aarch64"))]
mod desktop;
mod platform;
mod ragdoll;
mod scene;
mod vec2;

#[cfg(not(target_arch = "aarch64"))]
use desktop::Platform;
#[cfg(target_arch = "aarch64")]
use handheld::Platform;

use audio::Audio;
use canvas::Canvas;
use game::{Game, Input};
use scene::draw;
use std::time::{Duration, Instant};

const FRAME: Duration = Duration::from_nanos(1_000_000_000 / 60);

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] => play(),
        // Needs no screen or controls: a quick check that the program works.
        ["--screenshot", path] => screenshot(path, 1, 300),
        ["--screenshot", path, wave, frames] => match (wave.parse(), frames.parse()) {
            (Ok(wave), Ok(frames)) => screenshot(path, wave, frames),
            _ => Err("WAVE and FRAMES must be numbers".into()),
        },
        ["--sounds"] => sounds(),
        _ => Err("usage: supershooter [--screenshot FILE.ppm [WAVE FRAMES] | --sounds]".into()),
    }
}

fn play() -> Result<(), String> {
    let mut platform = Platform::new()?;
    let audio = Audio::new();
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
        game.step(Input { dx: c.dx, dy: c.dy, brace: c.brace, start });
        for &sfx in &game.sounds {
            audio.play(sfx);
        }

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

/// Plays every effect in turn.
fn sounds() -> Result<(), String> {
    let audio = Audio::new();
    std::thread::sleep(Duration::from_millis(300));
    for sfx in audio::ALL {
        println!("{sfx:?}");
        audio.play(sfx);
        std::thread::sleep(Duration::from_millis(1300));
    }
    Ok(())
}

/// Plays `frames` frames of a wave, weaving from side to side.
fn screenshot(path: &str, wave: u32, frames: u32) -> Result<(), String> {
    let mut canvas = Canvas::new();
    let mut game = Game::at_wave(wave);
    let begin = Instant::now();
    for t in 0..frames {
        let dx = if t / 40 % 2 == 0 { 1.0 } else { -1.0 };
        game.step(Input { dx, ..Default::default() });
        draw(&mut canvas, &game);
    }
    println!("{frames} frames, {:.2} ms each", begin.elapsed().as_secs_f32() * 1000.0 / frames.max(1) as f32);
    canvas.save_ppm(path).map_err(|e| format!("{path}: {e}"))
}
