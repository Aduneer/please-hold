//! The orchestra: every sound is computed here, there are no samples.

use std::f32::consts::{FRAC_PI_2, TAU};

pub fn hz(midi: f32) -> f32 {
    440.0 * 2f32.powf((midi - 69.0) / 12.0)
}

/// xorshift, plenty for noise and for deciding who plays the wrong note.
#[derive(Clone)]
pub struct Rng(u32);

impl Rng {
    pub fn new(seed: u32) -> Self {
        Rng(seed.wrapping_mul(0x9E37_79B9) | 1)
    }
    pub fn unit(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / (1u32 << 24) as f32
    }
    pub fn bi(&mut self) -> f32 {
        self.unit() * 2.0 - 1.0
    }
    pub fn below(&mut self, n: usize) -> usize {
        ((self.unit() * n as f32) as usize).min(n - 1)
    }
    pub fn chance(&mut self, p: f32) -> bool {
        self.unit() < p
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Inst {
    Keys,
    Vibes,
    Flute,
    Kazoo,
    Bass,
    Tuba,
    Strings,
    /// Strings played by someone who is shaking.
    Tremolo,
    Brass,
    Trombone,
    Shaker,
    Rim,
    Tick,
    Tom,
    Cymbal,
    /// The "bing" before an announcement. Not ducked, not detuned.
    Chime,
    /// Dial tones and ringing: a plain gated sine.
    Line,
}

#[derive(Clone, Copy)]
pub struct Note {
    pub inst: Inst,
    pub midi: f32,
    /// Pitch at the end of the note, for slides.
    pub to: f32,
    pub dur: f32,
    pub vel: f32,
    pub pan: f32,
}

impl Note {
    pub fn new(inst: Inst, midi: f32, dur: f32, vel: f32) -> Self {
        Note { inst, midi, to: midi, dur, vel, pan: 0.0 }
    }
    pub fn to(mut self, midi: f32) -> Self {
        self.to = midi;
        self
    }
    pub fn pan(mut self, pan: f32) -> Self {
        self.pan = pan;
        self
    }
}

struct Voice {
    n: Note,
    t: f32,
    ph: [f32; 3],
    lp: [f32; 3],
    rng: Rng,
    gain: (f32, f32),
}

/// Sawtooth without the worst of the digital fizz (polyBLEP).
fn saw(ph: &mut f32, step: f32) -> f32 {
    *ph = (*ph + step).fract();
    let p = *ph;
    let blep = if p < step {
        let x = p / step;
        x + x - x * x - 1.0
    } else if p > 1.0 - step {
        let x = (p - 1.0) / step;
        x * x + x + x + 1.0
    } else {
        0.0
    };
    2.0 * p - 1.0 - blep
}

fn low(state: &mut f32, x: f32, cutoff: f32, dt: f32) -> f32 {
    let w = TAU * cutoff * dt;
    *state += (x - *state) * (w / (1.0 + w));
    *state
}

impl Voice {
    fn new(n: Note, seed: u32) -> Self {
        let mut rng = Rng::new(seed);
        let a = (n.pan.clamp(-1.0, 1.0) + 1.0) * FRAC_PI_2 / 2.0;
        // Struck instruments start at phase zero so the attack stays clean.
        let ph = match n.inst {
            Inst::Strings | Inst::Tremolo => [rng.unit(), rng.unit(), rng.unit()],
            _ => [0.0; 3],
        };
        Voice { n, t: 0.0, ph, lp: [0.0; 3], rng, gain: (a.cos(), a.sin()) }
    }

    /// One sample, or `None` when the note has died away.
    fn next(&mut self, dt: f32) -> Option<f32> {
        use Inst::*;
        let n = self.n;
        let t = self.t;
        self.t += dt;

        let (attack, release) = match n.inst {
            Keys | Vibes | Bass | Chime => (0.004, 0.09),
            Tuba => (0.02, 0.05),
            Flute => (0.06, 0.07),
            Kazoo => (0.03, 0.04),
            Strings | Tremolo => (0.09, 0.16),
            Brass => (0.035, 0.12),
            Trombone => (0.05, 0.07),
            Line => (0.005, 0.005),
            Shaker | Rim | Tick | Tom | Cymbal => (0.0008, 0.05),
        };
        let off = t - n.dur;
        if off > release * 6.0 {
            return None;
        }
        let mut env = (t / attack).min(1.0);
        if off > 0.0 {
            env *= (-off / release).exp();
        }

        let glide = (t / n.dur).clamp(0.0, 1.0);
        let mut midi = n.midi + (n.to - n.midi) * glide;
        let late = ((t - 0.2) * 3.0).clamp(0.0, 1.0);
        midi += match n.inst {
            Flute => 0.13 * late * (TAU * 5.1 * t).sin(),
            Strings | Tremolo => 0.08 * late * (TAU * 5.6 * t).sin(),
            Brass => 0.10 * late * (TAU * 5.3 * t).sin(),
            Trombone => 0.45 * ((t - 0.35) * 2.0).clamp(0.0, 1.0) * (TAU * 5.0 * t).sin(),
            Kazoo => 0.35 * late * (TAU * 6.3 * t).sin() - 1.8 * (-t * 22.0).exp(),
            Tom => 9.0 * (-t * 26.0).exp(),
            _ => 0.0,
        };
        let step = hz(midi) * dt;
        let sin = |x: f32| (TAU * x).sin();

        let y = match n.inst {
            Keys => {
                self.ph[0] = (self.ph[0] + step).fract();
                let p = self.ph[0];
                let bite = (0.5 + 1.1 * n.vel) * (-t * 3.5).exp() + 0.12;
                let tine = 0.10 * n.vel * (-t * 16.0).exp() * sin(p * 14.0);
                let trem = 1.0 + 0.12 * (TAU * 4.3 * t).sin();
                ((TAU * p + bite * sin(p)).sin() + tine) * (-t * 1.5).exp() * trem
            }
            Vibes => {
                self.ph[0] = (self.ph[0] + step).fract();
                let p = self.ph[0];
                let trem = 0.82 + 0.18 * (TAU * 5.2 * t).cos();
                (sin(p) * (-t * 1.2).exp() + 0.28 * sin(p * 4.0) * (-t * 7.0).exp()) * trem
            }
            Flute => {
                self.ph[0] = (self.ph[0] + step).fract();
                let p = self.ph[0];
                let hiss = self.rng.bi();
                let breath = low(&mut self.lp[0], hiss, 2600.0, dt) * (0.05 + 0.2 * (-t * 25.0).exp());
                0.8 * sin(p) + 0.16 * sin(p * 2.0) + 0.05 * sin(p * 3.0) + breath
            }
            Kazoo => {
                let s = saw(&mut self.ph[0], step);
                let buzz = (s * 3.0).tanh();
                let a = low(&mut self.lp[0], buzz, 2300.0, dt);
                let b = low(&mut self.lp[1], a, 500.0, dt);
                (a - 0.75 * b) * 0.9
            }
            Bass => {
                self.ph[0] = (self.ph[0] + step).fract();
                let p = self.ph[0];
                (sin(p) + 0.45 * sin(p * 2.0) * (-t * 4.0).exp() + 0.12 * sin(p * 3.0) * (-t * 9.0).exp())
                    * (-t * 1.6).exp()
            }
            Tuba => {
                let s = saw(&mut self.ph[0], step);
                low(&mut self.lp[0], s, 260.0 + 500.0 * (-t * 9.0).exp(), dt) * 1.5
            }
            Strings | Tremolo => {
                let s = saw(&mut self.ph[0], step)
                    + saw(&mut self.ph[1], step * 1.0045)
                    + saw(&mut self.ph[2], step * 0.9958);
                let a = low(&mut self.lp[0], s, 2400.0, dt);
                let b = low(&mut self.lp[1], a, 3000.0, dt);
                let shake = if n.inst == Tremolo { 0.6 + 0.4 * (TAU * 10.5 * t).sin() } else { 1.0 };
                b * 0.38 * shake
            }
            Brass => {
                let s = saw(&mut self.ph[0], step) + 0.6 * saw(&mut self.ph[1], step * 1.003);
                let open = 500.0 + 3000.0 * n.vel * (t / 0.09).min(1.0) * (0.55 + 0.45 * (-t * 2.0).exp());
                let a = low(&mut self.lp[0], s, open, dt);
                low(&mut self.lp[1], a, open * 1.3, dt) * 0.65
            }
            Trombone => {
                // A plunger mute opening and closing: "wah".
                let s = saw(&mut self.ph[0], step) + 0.25 * saw(&mut self.ph[1], step * 1.002);
                let wah = (t / 0.16).min(1.0) * (-(t - 0.16).max(0.0) * 2.2).exp();
                let wobble = 1.0 + 0.35 * late * (TAU * 5.0 * t).sin();
                let open = (380.0 + 1900.0 * wah) * wobble;
                let a = low(&mut self.lp[0], s, open, dt);
                let b = low(&mut self.lp[1], a, open, dt);
                b * 0.95
            }
            Shaker => {
                let x = self.rng.bi();
                (x - low(&mut self.lp[0], x, 5200.0, dt)) * (-t * 42.0).exp()
            }
            Rim => ((TAU * 1720.0 * t).sin() + 0.5 * (TAU * 2510.0 * t).sin()) * (-t * 95.0).exp(),
            Tick => {
                let f = hz(n.midi);
                ((TAU * f * t).sin() + 0.4 * (TAU * f * 2.7 * t).sin()) * (-t * 70.0).exp()
            }
            Tom => {
                self.ph[0] = (self.ph[0] + step).fract();
                sin(self.ph[0]) * (-t * 7.0).exp() + 0.15 * self.rng.bi() * (-t * 60.0).exp()
            }
            Cymbal => {
                let x = self.rng.bi();
                (x - low(&mut self.lp[0], x, 6000.0, dt)) * (-t * 2.6).exp()
            }
            Chime => {
                self.ph[0] = (self.ph[0] + step).fract();
                let p = self.ph[0];
                (sin(p) + 0.3 * sin(p * 2.0) * (-t * 5.0).exp() + 0.12 * sin(p * 3.0) * (-t * 9.0).exp())
                    * (-t * 3.2).exp()
            }
            Line => {
                self.ph[0] = (self.ph[0] + step).fract();
                sin(self.ph[0])
            }
        };
        Some(y * env * n.vel)
    }

    fn reverb(&self) -> f32 {
        use Inst::*;
        match self.n.inst {
            Bass | Tuba | Tick | Tom | Line => 0.03,
            Shaker | Rim => 0.08,
            Keys | Kazoo => 0.18,
            Chime | Trombone => 0.25,
            _ => 0.32,
        }
    }
}

/// A small waiting room with hard walls.
struct Room {
    combs: Vec<(Vec<f32>, usize, f32)>,
    passes: Vec<(Vec<f32>, usize)>,
}

impl Room {
    fn new(sr: f32, spread: f32) -> Self {
        let len = |ms: f32| vec![0.0; ((ms + spread) * sr / 1000.0) as usize];
        Room {
            combs: [29.7, 37.1, 41.1, 43.7].map(|ms| (len(ms), 0, 0.0)).into(),
            passes: [5.0, 1.7].map(|ms| (len(ms), 0)).into(),
        }
    }
    fn run(&mut self, x: f32) -> f32 {
        let mut y = 0.0;
        for (buf, i, damp) in &mut self.combs {
            let d = buf[*i];
            *damp += (d - *damp) * 0.55;
            buf[*i] = x + *damp * 0.80;
            *i = (*i + 1) % buf.len();
            y += d;
        }
        y *= 0.3;
        for (buf, i) in &mut self.passes {
            let d = buf[*i];
            let v = y + d * 0.6;
            buf[*i] = v;
            y = d - v * 0.6;
            *i = (*i + 1) % buf.len();
        }
        y
    }
}

/// Everything after the instruments: tape machine, room, phone line.
pub struct Mixer {
    sr: f32,
    /// Position on the tape, in seconds. Runs unevenly when the tape does.
    pub now: f64,
    waiting: Vec<(f64, Note)>,
    voices: Vec<Voice>,
    rooms: [Room; 2],
    hp: [f32; 2],
    lp: [[f32; 2]; 2],
    duck: f32,
    wobble: f32,
    sag: f32,
    seed: u32,

    /// How worn the tape is, 0 to 1.
    pub wow: f32,
    /// While tape time is before this, the motor is dying.
    pub sag_until: f64,
    /// Phone line band: low cut and high cut in Hz.
    pub band: (f32, f32),
    pub gain: f32,
}

impl Mixer {
    pub fn new(sr: f32) -> Self {
        Mixer {
            sr,
            now: 0.0,
            waiting: Vec::new(),
            voices: Vec::new(),
            rooms: [Room::new(sr, 0.0), Room::new(sr, 1.3)],
            hp: [0.0; 2],
            lp: [[0.0; 2]; 2],
            duck: 1.0,
            wobble: 0.0,
            sag: 1.0,
            seed: 1,
            wow: 0.0,
            sag_until: 0.0,
            band: (90.0, 9000.0),
            gain: 0.85,
        }
    }

    pub fn play(&mut self, at: f64, note: Note) {
        self.waiting.push((at, note));
    }

    pub fn silent(&self) -> bool {
        self.waiting.is_empty() && self.voices.is_empty()
    }

    pub fn next(&mut self) -> (f32, f32) {
        let real = 1.0 / self.sr;
        self.wobble += real;
        let target = if self.now < self.sag_until { 0.62 } else { 1.0 };
        self.sag += (target - self.sag) * real * 2.6;
        let w = self.wobble;
        let speed = self.sag
            * (1.0 + self.wow * (0.022 * (TAU * 0.55 * w).sin() + 0.012 * (TAU * 1.37 * w).sin()
                + 0.003 * (TAU * 7.3 * w).sin()));
        let dt = real * speed;
        self.now += dt as f64;

        let (now, seed, voices) = (self.now, &mut self.seed, &mut self.voices);
        self.waiting.retain(|(at, note)| {
            let due = *at <= now;
            if due {
                *seed = seed.wrapping_add(1);
                voices.push(Voice::new(*note, *seed));
            }
            !due
        });

        let (mut l, mut r, mut send) = (0.0, 0.0, 0.0);
        let (mut bl, mut br) = (0.0, 0.0);
        self.voices.retain_mut(|v| {
            let chime = v.n.inst == Inst::Chime;
            match v.next(if chime { real } else { dt }) {
                None => false,
                Some(y) => {
                    if chime {
                        bl += y * v.gain.0;
                        br += y * v.gain.1;
                    } else {
                        l += y * v.gain.0;
                        r += y * v.gain.1;
                    }
                    send += y * v.reverb();
                    true
                }
            }
        });
        let chiming = self.voices.iter().any(|v| v.n.inst == Inst::Chime);
        let aim = if chiming { 0.4 } else { 1.0 };
        self.duck += (aim - self.duck) * real * if chiming { 18.0 } else { 2.5 };

        let mut out = [
            l * self.duck + bl + self.rooms[0].run(send),
            r * self.duck + br + self.rooms[1].run(send),
        ];
        for (i, x) in out.iter_mut().enumerate() {
            *x -= low(&mut self.hp[i], *x, self.band.0, real);
            let a = low(&mut self.lp[i][0], *x, self.band.1, real);
            let b = low(&mut self.lp[i][1], a, self.band.1, real);
            *x = (b * self.gain).tanh();
        }
        (out[0], out[1])
    }
}
