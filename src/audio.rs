//! Music and sound effects: synthesized, mixed on a separate thread and
//! streamed to `aplay`, which the stock firmware includes. If anything about
//! audio fails, the game just carries on silently.

use crate::music::Music;
use std::f32::consts::TAU;
use std::io::Write;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::time::Duration;

/// The handheld's output accepts exactly this rate, in 16-bit stereo.
const RATE: u32 = 48_000;
/// Samples mixed at a time: 5 ms.
const CHUNK: usize = 240;
const VOLUME: f32 = 0.6;
const MUSIC_VOLUME: f32 = 0.45;
/// How many copies of one effect may sound at once.
const COPIES: usize = 3;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sfx {
    Explode,
    BossExplode,
    Hurt,
    GameOver,
    AlienShot,
    Missile,
    BombBurst,
    Ricochet,
    LaserWarning,
    Laser,
    Tractor,
    WaveStart,
    WaveClear,
    Pause,
    Win,
}
use Sfx::*;

pub const ALL: [Sfx; 15] = [
    Explode, BossExplode, Hurt, GameOver, AlienShot, Missile, BombBurst, Ricochet, LaserWarning, Laser,
    Tractor, WaveStart, WaveClear, Pause, Win,
];

#[derive(Clone, Copy)]
enum Wave {
    Sine,
    Square,
    Saw,
    /// Random steps; the pitch sets how rough it is.
    Noise,
}
use Wave::*;

/// One note sliding from one pitch (Hz) to another: (wave, seconds, from, to, volume).
type Note = (Wave, f32, f32, f32, f32);

/// The notes of each effect, played one after the other. Edit to taste.
fn notes(sfx: Sfx) -> &'static [Note] {
    match sfx {
        Explode => &[(Noise, 0.35, 5000.0, 400.0, 0.55)],
        BossExplode => &[(Noise, 0.25, 7000.0, 1500.0, 0.8), (Noise, 0.9, 3000.0, 200.0, 0.9)],
        Hurt => &[(Saw, 0.18, 520.0, 160.0, 0.5)],
        GameOver => &[
            (Square, 0.18, 440.0, 415.0, 0.3),
            (Square, 0.18, 349.0, 330.0, 0.3),
            (Square, 0.6, 262.0, 130.0, 0.35),
        ],
        AlienShot => &[(Sine, 0.09, 750.0, 350.0, 0.22)],
        Missile => &[(Noise, 0.3, 1500.0, 6000.0, 0.25)],
        BombBurst => &[(Noise, 0.28, 3000.0, 300.0, 0.5)],
        Ricochet => &[(Square, 0.03, 1900.0, 1500.0, 0.25), (Sine, 0.16, 1700.0, 700.0, 0.3)],
        LaserWarning => &[(Sine, 0.09, 1250.0, 1250.0, 0.25), (Sine, 0.09, 1250.0, 1250.0, 0.25)],
        Laser => &[(Saw, 0.6, 330.0, 240.0, 0.4)],
        Tractor => &[(Sine, 0.5, 300.0, 620.0, 0.25), (Sine, 0.5, 300.0, 620.0, 0.25)],
        WaveStart => &[(Square, 0.09, 392.0, 392.0, 0.25), (Square, 0.2, 587.0, 587.0, 0.25)],
        WaveClear => &[
            (Square, 0.08, 523.0, 523.0, 0.25),
            (Square, 0.08, 698.0, 698.0, 0.25),
            (Square, 0.25, 932.0, 932.0, 0.25),
        ],
        Win => &[
            (Square, 0.12, 659.0, 659.0, 0.3),
            (Square, 0.12, 784.0, 784.0, 0.3),
            (Square, 0.12, 659.0, 659.0, 0.3),
            (Square, 0.12, 988.0, 988.0, 0.3),
            (Square, 0.12, 880.0, 880.0, 0.3),
            (Square, 0.7, 1319.0, 1319.0, 0.35),
        ],
        Pause => &[(Sine, 0.08, 600.0, 600.0, 0.3)],
    }
}

fn render(sfx: Sfx) -> Vec<f32> {
    let mut out = Vec::new();
    let mut random = 0x2545_f491u32;
    for &(wave, seconds, from, to, volume) in notes(sfx) {
        let count = (seconds * RATE as f32) as usize;
        let (mut phase, mut held) = (0.0f32, 0.0f32);
        for i in 0..count {
            let t = i as f32 / count as f32;
            phase += from * (to / from).powf(t) / RATE as f32;
            if phase >= 1.0 {
                phase -= 1.0;
                random ^= random << 13;
                random ^= random >> 17;
                random ^= random << 5;
                held = random as f32 / u32::MAX as f32 * 2.0 - 1.0;
            }
            let value = match wave {
                Sine => (phase * TAU).sin(),
                Square => if phase < 0.5 { 1.0 } else { -1.0 },
                Saw => phase * 2.0 - 1.0,
                Noise => held,
            };
            // 2 ms fade in, to avoid a click, then die away.
            let attack = (i as f32 / (0.002 * RATE as f32)).min(1.0);
            out.push(value * volume * attack * (1.0 - t).powf(1.5));
        }
    }
    out
}

struct Mixer {
    /// Indexed by `Sfx as usize`.
    effects: Vec<Vec<f32>>,
    /// (effect, next sample)
    playing: Vec<(usize, usize)>,
    music: Music,
    /// Current and wanted loudness of the music, 0.0..=1.0.
    level: f32,
    wanted_level: f32,
}

enum Request {
    Effect(Sfx),
    MusicLevel(f32),
}

impl Mixer {
    fn new() -> Self {
        Mixer { effects: ALL.map(render).into(), playing: Vec::new(), music: Music::new(), level: 0.0, wanted_level: 0.0 }
    }

    fn start(&mut self, sfx: Sfx) {
        let id = sfx as usize;
        if self.playing.iter().filter(|p| p.0 == id).count() >= COPIES
            && let Some(oldest) = self.playing.iter().position(|p| p.0 == id)
        {
            self.playing.remove(oldest);
        }
        self.playing.push((id, 0));
    }

    /// The next samples as 16-bit stereo; silence if nothing is playing.
    fn mix(&mut self) -> [u8; CHUNK * 4] {
        let mut out = [0; CHUNK * 4];
        for frame in out.as_chunks_mut::<4>().0 {
            let mut sum = 0.0;
            for (id, at) in &mut self.playing {
                sum += self.effects[*id].get(*at).copied().unwrap_or(0.0);
                *at += 1;
            }
            sum *= VOLUME;
            // Change loudness gradually. At zero the music waits.
            self.level += (self.wanted_level - self.level).clamp(-0.0001, 0.0001);
            if self.level > 0.0 {
                sum += self.music.next() * self.level * MUSIC_VOLUME;
            }
            // tanh squashes loud moments instead of clipping them.
            let sample = ((sum.tanh() * i16::MAX as f32) as i16).to_le_bytes();
            *frame = [sample[0], sample[1], sample[0], sample[1]];
        }
        self.playing.retain(|&(id, at)| at < self.effects[id].len());
        out
    }
}

pub struct Audio {
    player: Option<(Child, Sender<Request>)>,
}

impl Audio {
    pub fn new() -> Self {
        let player = Self::start().map_err(|e| println!("no sound: aplay: {e}")).ok();
        Audio { player }
    }

    fn start() -> std::io::Result<(Child, Sender<Request>)> {
        let mut child = Command::new("aplay")
            .args(["-q", "-t", "raw", "-f", "S16_LE", "-c", "2", "-r", &RATE.to_string()])
            .args(["--buffer-time=50000", "--period-time=10000", "-"])
            .stdin(Stdio::piped())
            .spawn()?;
        let pipe = child.stdin.take().expect("stdin is piped");
        shorten(&pipe);
        let (sender, receiver) = channel();
        std::thread::spawn(move || stream(pipe, receiver));
        Ok((child, sender))
    }

    /// Never waits, whatever state the audio is in.
    pub fn play(&self, sfx: Sfx) {
        self.send(Request::Effect(sfx));
    }

    /// Fades the music to a loudness of 0.0 (off, as at first) to 1.0.
    pub fn music(&self, level: f32) {
        self.send(Request::MusicLevel(level));
    }

    fn send(&self, request: Request) {
        if let Some((_, sender)) = &self.player {
            let _ = sender.send(request);
        }
    }
}

impl Drop for Audio {
    fn drop(&mut self) {
        if let Some((mut child, sender)) = self.player.take() {
            // Ends the mixing thread, so that it does not see `aplay` vanish.
            drop(sender);
            std::thread::sleep(Duration::from_millis(30));
            let _ = child.kill();
            // Give it a moment, but never hang on a stuck audio driver.
            for _ in 0..20 {
                if !matches!(child.try_wait(), Ok(None)) {
                    return;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
        }
    }
}

/// Runs on its own thread. `aplay` sets the pace by how fast it reads.
fn stream(mut pipe: ChildStdin, requests: Receiver<Request>) {
    let mut mixer = Mixer::new();
    loop {
        loop {
            match requests.try_recv() {
                Ok(Request::Effect(sfx)) => mixer.start(sfx),
                Ok(Request::MusicLevel(level)) => mixer.wanted_level = level,
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return,
            }
        }
        if let Err(e) = pipe.write_all(&mixer.mix()) {
            println!("sound stopped: {e}");
            return;
        }
    }
}

/// A normal pipe holds a third of a second of sound, which would all be delay.
#[cfg(target_os = "linux")]
fn shorten(pipe: &ChildStdin) {
    use std::os::fd::AsRawFd;
    // SAFETY: plain fcntl on a descriptor we own; failing only means more delay.
    unsafe { libc::fcntl(pipe.as_raw_fd(), libc::F_SETPIPE_SZ, 4096) };
}

#[cfg(not(target_os = "linux"))]
fn shorten(_: &ChildStdin) {}

#[cfg(test)]
mod tests {
    use super::*;

    fn peak(bytes: &[u8]) -> i32 {
        bytes.as_chunks::<2>().0.iter().map(|b| (i16::from_le_bytes(*b) as i32).abs()).max().unwrap()
    }

    #[test]
    fn effects_are_audible_short_and_end_quietly() {
        for (i, sfx) in ALL.into_iter().enumerate() {
            assert_eq!(sfx as usize, i, "ALL must be in declaration order");
            let samples = render(sfx);
            let loudest = samples.iter().fold(0.0f32, |m, s| m.max(s.abs()));
            assert!((0.05..=1.0).contains(&loudest), "{sfx:?}: {loudest}");
            assert!(samples.len() < RATE as usize * 3 / 2, "{sfx:?} is too long");
            assert!(samples[0].abs() < 0.02 && samples.last().unwrap().abs() < 0.02, "{sfx:?} clicks");
        }
    }

    #[test]
    fn mixer_plays_then_returns_to_silence() {
        let mut m = Mixer::new();
        assert_eq!(peak(&m.mix()), 0);
        for _ in 0..50 {
            for sfx in ALL {
                m.start(sfx);
            }
        }
        assert_eq!(m.playing.len(), ALL.len() * COPIES);
        assert!(peak(&m.mix()) > 1000);
        for _ in 0..RATE as usize * 2 / CHUNK {
            m.mix();
        }
        assert!(m.playing.is_empty());
        assert_eq!(peak(&m.mix()), 0);
    }
}
