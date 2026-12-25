//! The soundtrack: an original techno loop, synthesized live, sample by sample.
//! 32 bars at 132 beats per minute: a groove, a build, a break without drums,
//! and the full thing with a melody. To change the tune, edit the tables.

use std::f32::consts::{PI, TAU};

const RATE: f32 = 48_000.0;
/// Samples per sixteenth note.
const STEP: usize = (48_000.0 * 60.0 / 132.0 / 4.0) as usize;
const BARS: usize = 32;
const LOW_E: f32 = 82.41;
/// No note.
const REST: i32 = -99;

/// Bar by bar: root note in semitones above low E, and the chord on it.
const CHORDS: [(i32, [i32; 4]); 8] = [
    (0, MINOR), (0, MINOR), (-4, MAJOR), (-2, MAJOR),
    (0, MINOR), (3, MAJOR), (-4, MAJOR), (-2, MAJOR),
];
const MINOR: [i32; 4] = [0, 3, 7, 12];
const MAJOR: [i32; 4] = [0, 4, 7, 12];

/// Semitones above the root, one per sixteenth.
const BASS: [i32; 16] = [REST, 0, 12, 0, REST, 0, 0, 12, REST, 0, 12, 0, REST, 12, 7, 12];
/// Which chord note to play, one per sixteenth.
const ARPEGGIO: [usize; 16] = [0, 2, 3, 1, 2, 0, 3, 2, 1, 3, 0, 2, 3, 1, 2, 3];
/// Two bars in semitones above E; played in the last section.
const MELODY: [i32; 32] = [
    7, REST, REST, 10, REST, REST, 12, REST, 10, REST, 7, REST, 5, REST, 7, REST,
    3, REST, REST, 5, REST, REST, 7, REST, REST, REST, 10, REST, 7, REST, 5, REST,
];

pub struct Music {
    at: usize,
    bass: Voice,
    arpeggio: Voice,
    melody: Voice,
    filter: (f32, f32),
    random: u32,
    last_noise: f32,
    echo: Vec<f32>,
}

#[derive(Default)]
struct Voice {
    phase: f32,
    /// Cycles per sample; zero while resting.
    pitch: f32,
    /// Seconds since the note began.
    age: f32,
}

impl Voice {
    fn start(&mut self, semitones: Option<i32>) {
        if let Some(n) = semitones {
            *self = Voice { phase: 0.0, pitch: LOW_E * 2f32.powf(n as f32 / 12.0) / RATE, age: 0.0 };
        }
    }

    /// Advances one sample; returns the position in the wave and the loudness.
    fn next(&mut self, decay: f32) -> (f32, f32) {
        self.phase = (self.phase + self.pitch).fract();
        self.age += 1.0 / RATE;
        let playing = (self.pitch > 0.0) as i32 as f32;
        (self.phase, playing * (self.age * 400.0).min(1.0) * (-self.age * decay).exp())
    }
}

fn square(phase: f32) -> f32 {
    if phase < 0.5 { 1.0 } else { -1.0 }
}

impl Music {
    pub fn new() -> Self {
        Music {
            at: 0,
            bass: Voice::default(),
            arpeggio: Voice::default(),
            melody: Voice::default(),
            filter: (0.0, 0.0),
            random: 0x1234_5679,
            last_noise: 0.0,
            echo: vec![0.0; STEP * 3],
        }
    }

    /// Whole loop, in samples.
    pub const LENGTH: usize = STEP * 16 * BARS;

    pub fn next(&mut self) -> f32 {
        let (step, within) = (self.at / STEP, self.at % STEP);
        let (bar, sixteenth) = (step / 16, step % 16);
        let in_break = (16..20).contains(&bar);
        if within == 0 {
            let (root, chord) = CHORDS[bar % 8];
            let some = |n: i32| (n != REST).then_some(n);
            self.bass.start(some(BASS[sixteenth]).map(|n| root + n));
            if bar >= 8 {
                self.arpeggio.start(Some(root + 24 + chord[ARPEGGIO[sixteenth]]));
            }
            if bar >= 20 {
                self.melody.start(some(MELODY[step % 32]).map(|n| n + 24));
            }
        }

        // Seconds since the last sixteenth and since the last beat.
        let t = within as f32 / RATE;
        let beat = ((sixteenth % 4) * STEP + within) as f32 / RATE;
        self.random ^= self.random << 13;
        self.random ^= self.random >> 17;
        self.random ^= self.random << 5;
        let noise = self.random as f32 / u32::MAX as f32 * 2.0 - 1.0;
        let hiss = (noise - self.last_noise) * 0.5;
        self.last_noise = noise;

        let mut drums = 0.0;
        // Everything else ducks under the kick, which makes the track pump.
        let mut duck = 1.0;
        if !in_break {
            let sweep = 55.0 * beat + 150.0 / 30.0 * (1.0 - (-30.0 * beat).exp());
            let fade = ((STEP * 4) as f32 / RATE - beat).min(0.01) * 100.0;
            drums += ((sweep * TAU).sin() * 2.0).tanh() * (-beat * 8.0).exp() * fade * 0.9;
            duck = 1.0 - 0.7 * (-beat * 12.0).exp();
        }
        if bar >= 4 {
            let offbeat = sixteenth % 4 == 2;
            let (loud, decay) = if offbeat { (0.45, 22.0) } else { (0.14, 80.0) };
            drums += hiss * loud * (-t * decay).exp();
        }
        if bar >= 8 && !in_break && sixteenth % 8 == 4 {
            drums += (noise * 0.6 + hiss) * 0.4 * (-t * 18.0).exp();
        }
        // A rising snare roll out of the break.
        if bar == 19 {
            drums += noise * 0.03 * sixteenth as f32 * (-t * 30.0).exp();
        }

        // Acid bass: a saw through a resonant low-pass that slowly opens.
        let (phase, loud) = self.bass.next(7.0);
        let open = 0.5 - 0.5 * (self.at as f32 / (STEP * 16 * 8) as f32 * TAU).cos();
        let cutoff = 350.0 + 1100.0 * open + 1600.0 * loud * loud;
        let f = 2.0 * (PI * cutoff / RATE).sin();
        let (low, band) = &mut self.filter;
        *low += f * *band;
        *band += f * ((phase * 2.0 - 1.0) * loud - *low - 0.35 * *band);
        let bass = (*low * 1.6).tanh() * 0.5;

        let (phase, loud) = self.arpeggio.next(11.0);
        let mut lead = square(phase) * loud * if in_break { 0.2 } else { 0.13 };
        let (phase, loud) = self.melody.next(5.0);
        lead += ((phase * TAU).sin() + 0.4 * square(phase)) * loud * 0.2;
        let echo = &mut self.echo[self.at % (STEP * 3)];
        lead += *echo * 0.4;
        *echo = lead;

        self.at = (self.at + 1) % Self::LENGTH;
        drums * 0.6 + (bass + lead) * duck * 0.75
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stays_in_range_and_never_goes_silent_or_harsh() {
        let mut music = Music::new();
        let bar = STEP * 16;
        for n in 0..BARS * 2 {
            let samples: Vec<f32> = (0..bar).map(|_| music.next()).collect();
            let peak = samples.iter().fold(0.0f32, |m, s| m.max(s.abs()));
            let rms = (samples.iter().map(|s| s * s).sum::<f32>() / bar as f32).sqrt();
            assert!(peak < 1.3 && peak.is_finite(), "bar {n}: peak {peak}");
            assert!((0.05..0.45).contains(&rms), "bar {n}: loudness {rms}");
        }
        assert_eq!(music.at, 0, "loops exactly");
    }
}
