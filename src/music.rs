//! "Your Call Is Important To Us", for small orchestra and kazoo.
//!
//! One original 16-bar tune in F. The same tune is played at every stage of the
//! wait, by people who are coping less and less well.

use crate::synth::{Inst, Inst::*, Mixer, Note, Rng};

#[derive(Clone, Copy, PartialEq, PartialOrd, Debug)]
pub enum Mood {
    Calm,
    Restless,
    Desperate,
    Delirious,
}

impl Mood {
    /// Which mood you are in after waiting this many seconds.
    pub fn after(secs: f32) -> Mood {
        match secs {
            s if s < 60.0 => Mood::Calm,
            s if s < 180.0 => Mood::Restless,
            s if s < 600.0 => Mood::Desperate,
            _ => Mood::Delirious,
        }
    }
}

struct Bar {
    bass: i32,
    chord: [i32; 4],
    /// (beat, length in beats, midi note)
    tune: &'static [(f32, f32, i32)],
}

#[rustfmt::skip]
const SONG: [Bar; 16] = [
    Bar { bass: 41, chord: [57, 60, 64, 67], tune: &[(0.0, 0.5, 72), (0.5, 0.5, 69), (1.0, 1.5, 79), (2.5, 0.5, 77), (3.0, 1.0, 76)] },
    Bar { bass: 38, chord: [57, 60, 64, 65], tune: &[(0.0, 2.5, 72), (3.0, 0.5, 74), (3.5, 0.5, 72)] },
    Bar { bass: 46, chord: [57, 60, 62, 65], tune: &[(0.0, 0.5, 69), (0.5, 0.5, 70), (1.0, 1.5, 77), (2.5, 0.5, 74), (3.0, 1.0, 72)] },
    Bar { bass: 36, chord: [58, 62, 65, 67], tune: &[(0.0, 3.0, 74)] },
    Bar { bass: 45, chord: [55, 60, 64, 67], tune: &[(0.0, 0.5, 76), (0.5, 0.5, 72), (1.0, 1.5, 79), (2.5, 0.5, 76), (3.0, 1.0, 72)] },
    Bar { bass: 38, chord: [54, 60, 63, 69], tune: &[(0.0, 1.5, 75), (1.5, 0.5, 74), (2.0, 1.0, 72), (3.0, 1.0, 69)] },
    Bar { bass: 43, chord: [58, 62, 65, 69], tune: &[(0.0, 0.5, 70), (0.5, 0.5, 74), (1.0, 1.0, 77), (2.0, 1.5, 81), (3.5, 0.5, 79)] },
    Bar { bass: 36, chord: [58, 62, 64, 69], tune: &[(0.0, 1.0, 76), (1.0, 0.5, 74), (1.5, 1.5, 72)] },
    Bar { bass: 46, chord: [57, 62, 65, 69], tune: &[(1.0, 0.5, 74), (1.5, 0.5, 77), (2.0, 2.0, 81)] },
    Bar { bass: 46, chord: [55, 58, 61, 65], tune: &[(0.0, 0.5, 79), (0.5, 0.5, 77), (1.0, 2.5, 73)] },
    Bar { bass: 45, chord: [55, 60, 64, 67], tune: &[(1.0, 0.5, 72), (1.5, 0.5, 76), (2.0, 2.0, 79)] },
    Bar { bass: 44, chord: [59, 62, 65, 68], tune: &[(0.0, 0.5, 77), (0.5, 0.5, 74), (1.0, 2.5, 71)] },
    Bar { bass: 43, chord: [58, 62, 65, 69], tune: &[(0.0, 0.5, 70), (0.5, 0.5, 74), (1.0, 0.5, 77), (1.5, 0.5, 81), (2.0, 2.0, 79)] },
    Bar { bass: 36, chord: [58, 62, 65, 67], tune: &[(0.0, 1.0, 77), (1.0, 1.0, 74), (2.0, 1.0, 70), (3.0, 1.0, 67)] },
    Bar { bass: 41, chord: [57, 60, 64, 67], tune: &[(0.0, 0.5, 69), (0.5, 0.5, 72), (1.0, 3.0, 76)] },
    Bar { bass: 36, chord: [55, 58, 64, 70], tune: &[(2.0, 0.5, 67), (2.5, 0.5, 70)] },
];

/// The same tune with the sun gone in.
fn darken(midi: i32, bar: usize) -> i32 {
    let dominant = matches!(bar, 3 | 7 | 13 | 15);
    match midi % 12 {
        9 | 2 => midi - 1,
        4 if !dominant => midi - 1,
        _ => midi,
    }
}

pub struct Band {
    mix: Mixer,
    rng: Rng,
    /// Where the next bar starts, in tape time.
    next_bar: f64,
    bar: usize,
    mood: Mood,
    bars_in_mood: usize,
    /// Every hold line is in a slightly different key.
    key: i32,
}

impl Band {
    pub fn new(sr: f32, seed: u32, key: i32) -> Self {
        Band {
            mix: Mixer::new(sr),
            rng: Rng::new(seed),
            next_bar: 0.05,
            bar: 0,
            mood: Mood::Calm,
            bars_in_mood: 0,
            key,
        }
    }

    /// Two soft notes: somebody is about to tell you something.
    pub fn chime(&mut self) {
        let now = self.mix.now;
        let k = self.key as f32;
        self.mix.play(now, Note::new(Chime, 81.0 + k, 0.5, 0.20).pan(-0.2));
        self.mix.play(now + 0.26, Note::new(Chime, 77.0 + k, 0.9, 0.20).pan(0.2));
    }

    /// Fills `out` with interleaved stereo.
    pub fn render(&mut self, out: &mut [f32], mood: Mood) {
        for frame in out.chunks_exact_mut(2) {
            if self.mix.now >= self.next_bar - 0.04 {
                self.compose(mood);
            }
            let (l, r) = self.mix.next();
            frame[0] = l;
            frame[1] = r;
        }
    }

    fn compose(&mut self, mood: Mood) {
        if mood != self.mood {
            self.mood = mood;
            self.bars_in_mood = 0;
            // Every new low starts at the top of the tune.
            self.bar = 0;
        }
        let i = self.bar % 16;
        let chorus = self.bar / 16;
        match mood {
            Mood::Calm => self.calm(i, chorus),
            Mood::Restless => self.restless(i, chorus),
            Mood::Desperate => self.desperate(i),
            Mood::Delirious => self.delirious(i),
        }
        self.bar += 1;
        self.bars_in_mood += 1;
    }

    fn finish_bar(&mut self, beat: f64) {
        self.next_bar += beat * 4.0;
    }

    /// Notes land a few milliseconds off, as if by people.
    fn put(&mut self, beat: f64, at: f32, note: Note) {
        // Lazy swing: the off-beats arrive slightly late.
        let swing = if (at.fract() - 0.5).abs() < 0.01 { 0.06 } else { 0.0 };
        let human = (self.rng.bi() * 0.005) as f64;
        self.mix.play(self.next_bar + (at + swing) as f64 * beat + human, note);
    }

    fn bossa(&mut self, i: usize, b: f64, level: f32) {
        let (bar, s) = (&SONG[i], b as f32);
        let k = self.key;
        let root = (bar.bass + k) as f32;
        let fifth = if i == 11 { root + 6.0 } else { root + 7.0 };
        for (at, len, n) in [(0.0, 1.3, root), (1.5, 0.4, fifth), (2.0, 1.3, fifth), (3.5, 0.4, root)] {
            self.put(b, at, Note::new(Bass, n, len * s, 0.34 * level));
        }
        let hits: &[(f32, f32)] = if i.is_multiple_of(2) {
            &[(0.0, 1.2), (1.5, 1.0), (3.0, 0.8)]
        } else {
            &[(0.5, 1.2), (2.0, 0.9), (3.5, 0.45)]
        };
        for &(at, len) in hits {
            for (j, n) in bar.chord.iter().enumerate() {
                let vel = 0.105 * level * (0.9 + 0.2 * self.rng.unit());
                self.put(b, at, Note::new(Keys, (n + k) as f32, len * s, vel).pan(j as f32 * 0.24 - 0.36));
            }
        }
        for e in 0..8 {
            let accent = if e % 2 == 1 { 0.13 } else { 0.07 };
            self.put(b, e as f32 * 0.5, Note::new(Shaker, 0.0, 0.1, accent * level).pan(0.45));
        }
        let clave: &[f32] = if i.is_multiple_of(2) { &[0.0, 1.5, 3.0] } else { &[1.0, 2.5] };
        for &at in clave {
            self.put(b, at, Note::new(Rim, 0.0, 0.1, 0.055 * level).pan(-0.45));
        }
    }

    fn calm(&mut self, i: usize, chorus: usize) {
        self.mix.wow = 0.06;
        self.mix.band = (80.0, 7500.0);
        let b = 60.0 / 100.0;
        self.bossa(i, b, 1.0);
        let (lead, vel): (Inst, f32) = if chorus.is_multiple_of(2) { (Vibes, 0.30) } else { (Flute, 0.19) };
        for &(at, len, n) in SONG[i].tune {
            let n = Note::new(lead, (n + self.key) as f32, len * b as f32, vel).pan(0.12);
            self.put(b, at, n);
        }
        if i >= 8 {
            for &n in &SONG[i].chord[1..] {
                let n = Note::new(Strings, (n + 12 + self.key) as f32, 3.8 * b as f32, 0.028).pan(-0.3);
                self.put(b, 0.0, n);
            }
        }
        self.finish_bar(b);
    }

    fn restless(&mut self, i: usize, chorus: usize) {
        self.mix.wow = 0.3;
        self.mix.band = (140.0, 5200.0);
        // The band would like to go home, and speeds up a little every bar.
        let b = 60.0 / (112.0 + (self.bars_in_mood as f64 * 0.8).min(26.0));
        let s = b as f32;
        self.bossa(i, b, 0.95);
        // Somebody has noticed the clock.
        for q in 0..4 {
            let pitch = if q % 2 == 0 { 93.0 } else { 88.0 };
            self.put(b, q as f32, Note::new(Tick, pitch, 0.1, 0.16).pan(0.0));
        }
        for &(at, len, n) in SONG[i].tune {
            // Now and then a finger slips onto the next key and hurries back.
            let n = (n + self.key) as f32;
            if len >= 1.0 && self.rng.chance(0.22) {
                self.put(b, at, Note::new(Vibes, n + 1.0, 0.14 * s, 0.28).pan(0.12));
                self.put(b, at + 0.16, Note::new(Vibes, n, (len - 0.16) * s, 0.28).pan(0.12));
            } else {
                self.put(b, at, Note::new(Vibes, n, len * s, 0.28).pan(0.12));
            }
            let high = if chorus.is_multiple_of(2) { 0.0 } else { 12.0 };
            self.put(b, at, Note::new(Flute, n + high, len * s * 0.8, 0.10).pan(-0.25));
        }
        self.finish_bar(b);
    }

    fn desperate(&mut self, i: usize) {
        self.mix.wow = 0.55;
        self.mix.band = (230.0, 3900.0);
        self.mix.gain = 1.15;
        // Up a key every four bars. It is the only idea they have left.
        let lift = (self.bars_in_mood / 4 % 7) as i32;
        let k = self.key + lift;
        let b = 60.0 / (152.0 + lift as f64 * 5.0);
        let s = b as f32;
        let bar = &SONG[i];
        let root = (darken(bar.bass, i) + k) as f32;
        for e in 0..8 {
            let n = root + if e % 2 == 1 { 12.0 } else { 0.0 };
            self.put(b, e as f32 * 0.5, Note::new(Bass, n, 0.38 * s, 0.34));
            self.put(b, e as f32 * 0.5, Note::new(Tick, if e % 2 == 0 { 95.0 } else { 90.0 }, 0.1, 0.12));
        }
        for (j, &n) in bar.chord.iter().enumerate() {
            let n = (darken(n, i) + k) as f32;
            let pan = j as f32 * 0.4 - 0.6;
            self.put(b, 0.0, Note::new(Tremolo, n + 12.0, 3.9 * s, 0.075).pan(pan));
            for at in [1.0, 2.5, 3.0] {
                self.put(b, at, Note::new(Keys, n, 0.25 * s, 0.13).pan(-pan));
            }
        }
        for &(at, len, n) in bar.tune {
            let mut n = (darken(n, i) + k) as f32;
            if self.rng.chance(0.14) {
                n += if self.rng.chance(0.5) { 1.0 } else { -1.0 };
            }
            self.put(b, at, Note::new(Brass, n, len * s * 0.85, 0.22).pan(0.15));
            self.put(b, at, Note::new(Vibes, n + 12.0, len * s, 0.15).pan(-0.2));
        }
        if i % 4 == 3 {
            // The last bar before each key change: drums, and strings climbing the wall.
            for e in 0..8 {
                self.put(b, e as f32 * 0.5, Note::new(Tom, 50.0 - e as f32, 0.3, 0.16 + 0.02 * e as f32));
            }
            self.put(b, 0.0, Note::new(Strings, 65.0 + k as f32, 4.0 * s, 0.11).to(78.0 + k as f32));
        } else if i % 4 == 0 {
            self.put(b, 0.0, Note::new(Cymbal, 0.0, 1.2, 0.16).pan(-0.3));
            self.put(b, 0.0, Note::new(Tom, 41.0, 0.4, 0.36));
        }
        self.finish_bar(b);
    }

    fn delirious(&mut self, i: usize) {
        self.mix.wow = 1.0;
        self.mix.band = (200.0, 4600.0);
        self.mix.gain = 1.3;
        // Cheerful again, and that is the worrying part.
        let b = 60.0 / (104.0 + 14.0 * self.rng.bi() as f64);
        let s = b as f32;
        let bar = &SONG[i];
        let k = self.key as f32;
        for (at, up) in [(0.0, 0.0), (2.0, if i == 11 { -6.0 } else { -5.0 })] {
            self.put(b, at, Note::new(Tuba, bar.bass as f32 + k + up, 0.6 * s, 0.34));
        }
        for at in [1.0, 3.0] {
            for (j, &n) in bar.chord.iter().enumerate() {
                let sour = self.rng.bi() * 0.18;
                let n = n as f32 + k + sour;
                self.put(b, at, Note::new(Keys, n, 0.35 * s, 0.13).pan(j as f32 * 0.3 - 0.45));
            }
        }
        for &(at, len, n) in bar.tune {
            let sour = 0.25 * self.rng.bi() - 0.12;
            let mut n = n as f32 + k + sour;
            if self.rng.chance(0.08) {
                n += 2.0;
            }
            self.put(b, at, Note::new(Kazoo, n - 12.0, len * s * 0.92, 0.27));
        }
        if self.rng.chance(0.3) {
            self.put(b, 3.5, Note::new(Tick, 98.0, 0.1, 0.2).pan(0.7));
        }
        // Another phone is ringing somewhere. Nobody gets it.
        if i % 8 == 5 {
            for trill in 0..16 {
                let n = Note::new(Line, if trill % 2 == 0 { 86.0 } else { 90.0 }, 0.045, 0.045).pan(-0.75);
                self.mix.play(self.next_bar + trill as f64 * 0.05, n);
            }
        }
        // The tape machine is tired too.
        if i % 8 == 7 {
            self.mix.sag_until = self.next_bar + 3.2 * b;
        }
        self.finish_bar(b);
    }
}

/// How a call ends. Interleaved stereo.
pub fn ending(ok: bool, sr: f32) -> Vec<f32> {
    let mut m = Mixer::new(sr);
    m.band = (60.0, 9000.0);
    if ok {
        // The first notes of the hold tune, now played by people who believe in it.
        for (at, dur, n) in [(0.0, 0.13, 72), (0.16, 0.13, 69), (0.32, 0.30, 72)] {
            for (up, pan) in [(0, 0.2), (-12, -0.2), (-5, 0.0)] {
                m.play(at, Note::new(Brass, (n + up) as f32, dur, 0.20).pan(pan));
            }
        }
        m.play(0.32, Note::new(Tom, 36.0, 0.3, 0.25));
        m.play(0.48, Note::new(Tom, 36.0, 0.3, 0.30));
        let t = 0.68;
        for (j, n) in [53, 60, 65, 69, 72, 77].into_iter().enumerate() {
            let pan = j as f32 * 0.28 - 0.7;
            m.play(t, Note::new(Brass, n as f32, 1.5, 0.17).pan(pan));
            m.play(t, Note::new(Strings, n as f32 + 12.0, 1.7, 0.05).pan(-pan));
        }
        for (j, n) in [77, 81, 84, 89].into_iter().enumerate() {
            m.play(t + 0.07 * j as f64, Note::new(Vibes, n as f32, 1.6, 0.13).pan(0.4));
        }
        m.play(t, Note::new(Tuba, 41.0, 1.5, 0.30));
        m.play(t, Note::new(Tom, 41.0, 0.8, 0.45));
        m.play(t, Note::new(Cymbal, 0.0, 1.8, 0.24).pan(-0.2));
    } else {
        for (at, dur, n, to) in [
            (0.00, 0.34, 58.0, 57.8),
            (0.44, 0.34, 57.0, 56.8),
            (0.88, 0.34, 56.0, 55.8),
            (1.32, 1.55, 55.0, 51.5),
        ] {
            m.play(at, Note::new(Trombone, n, dur, 0.55).to(to));
            m.play(at, Note::new(Tuba, n - 19.0, dur, 0.16).to(to - 19.0));
        }
        // Click. They have hung up on you.
        m.play(3.15, Note::new(Rim, 0.0, 0.1, 0.35));
        for beep in 0..3 {
            for n in [69.0, 65.0] {
                m.play(3.45 + beep as f64 * 0.5, Note::new(Line, n, 0.25, 0.055));
            }
        }
    }
    let mut out = Vec::new();
    while !m.silent() {
        let (l, r) = m.next();
        out.extend([l, r]);
    }
    // Let the room finish.
    for _ in 0..(sr * 0.6) as usize {
        let (l, r) = m.next();
        out.extend([l, r]);
    }
    out
}
