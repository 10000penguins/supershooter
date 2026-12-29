//! The screens around the game: title, name entry and high scores.

use crate::audio::Sfx;
use crate::game::{Game, Input, State};
use crate::platform::Controls;
use crate::scores::{Scores, TOP, VERSION};
use crate::vec2::v;

pub const MENU: [&str; 3] = ["PLAY", "HIGH SCORES", "QUIT"];
/// Letters to choose from when entering a name.
const LETTERS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789 ";
/// Frames before a finished game can be left, so nobody skips it by accident.
pub const OVER_FRAMES: u32 = 60;

pub enum Screen {
    Title { item: usize },
    Playing,
    Entry { cursor: usize },
    /// `page` counts versions. `player` 0 is everyone, then come the players
    /// of that version. `new` is the line to highlight.
    Scores { page: usize, player: usize, new: Option<usize> },
}

pub struct App {
    pub screen: Screen,
    pub game: Game,
    pub scores: Scores,
    /// The name last entered, or being entered.
    pub name: [u8; 3],
    pub frame: u32,
    pub quit: bool,
    /// Effects to play for the latest step.
    pub sounds: Vec<Sfx>,
    buttons: Buttons,
}

/// What was newly pressed this frame. Directions repeat while held.
#[derive(Default)]
struct Pressed {
    x: i32,
    y: i32,
    confirm: bool,
    back: bool,
    start: bool,
}

struct Buttons {
    last: Controls,
    held_for: u32,
}

impl Buttons {
    fn update(&mut self, now: Controls) -> Pressed {
        let direction = |c: &Controls| {
            let sign = |v: f32| (v > 0.5) as i32 - (v < -0.5) as i32;
            // Either stick, or on the PC either set of keys, works in menus.
            (sign(c.dx + c.aim_x), sign(c.dy + c.aim_y))
        };
        let (x, y) = direction(&now);
        self.held_for = if (x, y) == direction(&self.last) { self.held_for + 1 } else { 0 };
        let moved = self.held_for == 0 || (self.held_for >= 20 && self.held_for.is_multiple_of(5));
        let pressed = Pressed {
            x: if moved { x } else { 0 },
            y: if moved { y } else { 0 },
            confirm: (now.confirm && !self.last.confirm) || (now.start && !self.last.start),
            back: now.back && !self.last.back,
            start: now.start && !self.last.start,
        };
        self.last = now;
        pressed
    }
}

impl App {
    pub fn new(scores: Scores) -> Self {
        // Treat everything as held at first, so that the button that launched
        // the game does not also press something in it.
        let held = Controls { confirm: true, back: true, start: true, ..Default::default() };
        App {
            screen: Screen::Title { item: 0 },
            game: demo(),
            scores,
            name: *b"AAA",
            frame: 0,
            quit: false,
            sounds: vec![],
            buttons: Buttons { last: held, held_for: 0 },
        }
    }

    pub fn step(&mut self, c: Controls) {
        self.frame += 1;
        self.sounds.clear();
        let p = self.buttons.update(c);
        let mut click = p.confirm || p.back || p.x != 0 || p.y != 0;
        match &mut self.screen {
            Screen::Title { item } => {
                click = p.confirm || p.y != 0;
                *item = (*item as i32 + p.y).rem_euclid(MENU.len() as i32) as usize;
                if p.confirm {
                    match *item {
                        0 => self.play(),
                        1 => self.screen = Screen::Scores { page: 0, player: 0, new: None },
                        _ => self.quit = true,
                    }
                }
            }
            Screen::Playing => {
                click = false;
                let over = self.game.over_for >= OVER_FRAMES;
                let give_up = self.game.state == State::Paused && p.back;
                self.game.step(Input {
                    dx: c.dx, dy: c.dy, aim: v(c.aim_x, c.aim_y), brace: c.brace, start: p.start,
                });
                self.sounds.append(&mut self.game.sounds);
                if give_up || (over && p.confirm) {
                    if self.game.score > 0 {
                        self.screen = Screen::Entry { cursor: 0 };
                    } else if give_up {
                        self.title();
                    } else {
                        self.screen = Screen::Scores { page: 0, player: 0, new: None };
                    }
                }
            }
            // B on the first letter: do not save.
            Screen::Entry { cursor: 0 } if p.back => self.title(),
            Screen::Entry { cursor } => {
                let letter = &mut self.name[*cursor];
                let at = LETTERS.iter().position(|l| l == letter).unwrap_or(0) as i32;
                *letter = LETTERS[(at + p.y).rem_euclid(LETTERS.len() as i32) as usize];
                let step = p.x + (p.confirm && !p.start) as i32 - p.back as i32;
                let done = p.start || (p.confirm && *cursor == self.name.len() - 1);
                *cursor = (*cursor as i32 + step).clamp(0, self.name.len() as i32 - 1) as usize;
                if done {
                    let reached = if self.game.state == State::Won { "WON".into() } else { self.game.wave.to_string() };
                    let name = String::from_utf8_lossy(&self.name).into_owned();
                    let (rank, own_rank) = self.scores.add(&name, self.game.score, reached);
                    // Show it among everyone's scores, or else among the player's own.
                    let own = self.scores.players(VERSION).iter().position(|&n| n == name).map_or(0, |i| i + 1);
                    let (player, new) = if rank < TOP { (0, rank) } else { (own, own_rank) };
                    self.screen = Screen::Scores { page: 0, player, new: Some(new) };
                }
            }
            Screen::Scores { page, player, new } => {
                let versions = self.scores.versions();
                let before = (*page, *player);
                let mut players = self.scores.players(&versions[*page]);
                if p.x != 0 {
                    *page = (*page as i32 + p.x).rem_euclid(versions.len() as i32) as usize;
                    // Stay with the same player, if they played that version too.
                    let name = player.checked_sub(1).map(|i| players[i]);
                    players = self.scores.players(&versions[*page]);
                    *player = players.iter().position(|&n| Some(n) == name).map_or(0, |i| i + 1);
                }
                *player = (*player as i32 + p.y).rem_euclid(players.len() as i32 + 1) as usize;
                let moved = (*page, *player) != before;
                if moved {
                    *new = None;
                }
                click = p.confirm || p.back || moved;
                if p.confirm || p.back {
                    self.title();
                }
            }
        }
        if matches!(self.screen, Screen::Title { .. }) {
            // The hero shows off behind the menu.
            let t = self.frame as f32;
            let (dx, dy) = ((t * 0.045).sin(), (t * 0.031).cos() * 0.5);
            self.game.step(Input { dx, dy, ..Default::default() });
        }
        if click {
            self.sounds.push(Sfx::Pause);
        }
    }

    fn play(&mut self) {
        self.game = Game::new();
        self.game.best = self.scores.best();
        self.screen = Screen::Playing;
    }

    fn title(&mut self) {
        self.game = demo();
        self.screen = Screen::Title { item: 0 };
    }

    /// How loud the music should be.
    pub fn music(&self) -> f32 {
        match (&self.screen, self.game.state) {
            (Screen::Playing, State::Paused) => 0.25,
            (Screen::Playing, State::GameOver) => 0.5,
            (Screen::Playing, _) => 1.0,
            _ => 0.6,
        }
    }

    /// Title of the page of the score board that is showing.
    pub fn version(&self, page: usize) -> String {
        self.scores.versions().get(page).cloned().unwrap_or_else(|| VERSION.into())
    }

    /// Whose scores are showing; `None` means everyone's.
    pub fn player(&self, page: usize, player: usize) -> Option<&str> {
        self.scores.players(&self.version(page)).get(player.checked_sub(1)?).copied()
    }
}

fn demo() -> Game {
    let mut game = Game::new();
    game.demo = true;
    game
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::MAX_HEALTH;

    const NONE: Controls = Controls {
        dx: 0.0, dy: 0.0, aim_x: 0.0, aim_y: 0.0, brace: false, start: false, confirm: false, back: false, quit: false,
    };
    const A: Controls = Controls { confirm: true, brace: true, ..NONE };
    const B: Controls = Controls { back: true, brace: true, ..NONE };
    const START: Controls = Controls { start: true, ..NONE };
    const UP: Controls = Controls { dy: -1.0, ..NONE };
    const DOWN: Controls = Controls { dy: 1.0, ..NONE };
    const RIGHT: Controls = Controls { dx: 1.0, ..NONE };

    fn app(name: &str) -> App {
        let path = std::env::temp_dir().join(format!("supershooter-app-{}-{name}.txt", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let mut a = App::new(Scores::load_from(&path));
        a.step(NONE);
        a
    }

    fn press(a: &mut App, c: Controls) {
        a.step(c);
        a.step(NONE);
    }

    fn lose_with(a: &mut App, score: u32) {
        a.game.score = score;
        a.game.state = State::GameOver;
        press(a, A);
        assert!(matches!(a.screen, Screen::Playing), "cannot skip the end at once");
        for _ in 0..OVER_FRAMES {
            a.step(NONE);
        }
        press(a, A);
    }

    #[test]
    fn play_lose_enter_name_see_scores() {
        let mut a = app("flow");
        press(&mut a, A);
        assert!(matches!(a.screen, Screen::Playing));
        assert!(!a.game.demo && a.game.health == MAX_HEALTH);
        lose_with(&mut a, 1234);
        assert!(matches!(a.screen, Screen::Entry { cursor: 0 }));
        press(&mut a, DOWN); // B
        press(&mut a, A);
        press(&mut a, UP); // wraps round to the space
        press(&mut a, UP); // 9
        press(&mut a, RIGHT);
        press(&mut a, A);
        assert!(matches!(a.screen, Screen::Scores { page: 0, player: 0, new: Some(0) }));
        let e = a.scores.list(VERSION, None)[0].clone();
        assert_eq!((e.name.as_str(), e.score, e.reached.as_str()), ("B9A", 1234, "1"));
        press(&mut a, B);
        assert!(matches!(a.screen, Screen::Title { .. }) && a.game.demo);

        // The next game knows the score to beat and remembers the name.
        press(&mut a, START);
        assert_eq!((a.game.best, &a.name), (1234, b"B9A"));
        lose_with(&mut a, 0);
        assert!(matches!(a.screen, Screen::Scores { new: None, .. }), "zero points: no entry");
    }

    #[test]
    fn score_board_cycles_through_every_player() {
        let mut a = app("players");
        for i in 1..=10 {
            a.scores.add("PRO", 1000 * i, "9".into());
        }
        a.scores.add("TWO", 500, "4".into());
        // A score outside the top ten is saved too, and shown on the player's own page.
        a.name = *b"NEW";
        press(&mut a, A);
        lose_with(&mut a, 70);
        press(&mut a, START);
        assert!(matches!(a.screen, Screen::Scores { page: 0, player: 3, new: Some(0) }));
        let shown = |a: &App| match a.screen {
            Screen::Scores { page, player, .. } => a.player(page, player).map(str::to_string),
            _ => panic!(),
        };
        let mut seen = vec![];
        for _ in 0..5 {
            seen.push(shown(&a));
            press(&mut a, DOWN);
        }
        let name = |n: &str| Some(n.to_string());
        assert_eq!(seen, [name("NEW"), None, name("PRO"), name("TWO"), name("NEW")]);
        press(&mut a, UP);
        assert_eq!(shown(&a), name("NEW"));
        press(&mut a, RIGHT);
        assert_eq!(shown(&a), name("NEW"), "there is only one version");
        press(&mut a, B);

        press(&mut a, START);
        lose_with(&mut a, 60);
        press(&mut a, B);
        assert!(matches!(a.screen, Screen::Title { .. }), "not saved");
        assert_eq!(a.scores.list(VERSION, Some("NEW")).len(), 1);
    }

    #[test]
    fn menu_and_giving_up() {
        let mut a = app("menu");
        press(&mut a, DOWN);
        press(&mut a, A);
        assert!(matches!(a.screen, Screen::Scores { .. }));
        press(&mut a, A);
        press(&mut a, A);
        a.step(B);
        assert!(matches!(a.screen, Screen::Playing), "B only leaves when paused");
        press(&mut a, START);
        assert_eq!(a.game.state, State::Paused);
        press(&mut a, B);
        assert!(matches!(a.screen, Screen::Title { .. }));
        press(&mut a, UP);
        press(&mut a, A);
        assert!(a.quit);
    }

    #[test]
    fn button_held_since_launch_does_nothing_and_directions_repeat() {
        let mut a = App::new(Scores::load_from(std::path::Path::new("/nonexistent/scores.txt")));
        for _ in 0..30 {
            a.step(Controls { start: true, ..A });
        }
        assert!(matches!(a.screen, Screen::Title { item: 0 }));
        a.screen = Screen::Entry { cursor: 0 };
        for _ in 0..41 {
            a.step(DOWN);
        }
        assert_eq!(a.name[0], b'G', "one step at once, then one every five frames");
    }
}
