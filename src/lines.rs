//! Everything the hold line has to say for itself.
//!
//! `{cmd}` is the command, `{time}` how long you have been waiting.

use crate::music::Mood;
use crate::synth::Rng;

const OPENERS: &[&str] = &[
    "Your {cmd} is important to us. You are number 1 in the queue.",
    "Thank you for calling. All of our cores are currently busy.",
    "Please hold. Do not press 1. There is no 1.",
    "Welcome. Please listen carefully, as our menu options have not changed. There are none.",
    "Your {cmd} is important to us. Please stay on the line.",
];

const CALM: &[&str] = &[
    "You are still number 1 in the queue. You are the only one in the queue.",
    "Your {cmd} will be with you shortly.",
    "This call may be recorded for training purposes. Nobody has been trained.",
    "Did you know? Most questions are answered in the error message.",
    "Your estimated wait time is: yes.",
    "We appreciate your patience. We have noticed it.",
];

const RESTLESS: &[&str] = &[
    "You are now number 2 in the queue. We don't know either.",
    "Your {cmd} is still important to us. We checked.",
    "We are experiencing a higher volume of code than usual.",
    "If you are calling about the fan noise, that's us.",
    "Your patience has been escalated to a supervisor.",
    "For a progress bar, please imagine one.",
    "Did you know? You could have written this by hand by now.",
    "Your estimated wait time has moved. It did not leave an address.",
];

const DESPERATE: &[&str] = &[
    "It has been {time}. The pianist is asking questions.",
    "We only have the one song.",
    "We have put the supervisor on hold too.",
    "We told the band it would be thirty seconds.",
    "Please don't hang up. It gets very quiet here when you hang up.",
    "Is anyone there with you? Could they have a look at it?",
    "Your {cmd} is important to us. It is all we have.",
    "We lied about the queue. There was never a queue.",
    "Have you tried turning it off? Asking for the drummer.",
];

const DELIRIOUS: &[&str] = &[
    "{time}. Everyone with a real instrument has gone home. This is a kazoo.",
    "You are number 7 in the queue. You are also numbers 1 to 6.",
    "Are we on hold, or are you?",
    "If your {cmd} is listening: we're not angry.",
    "The new hires think you're a myth.",
    "{time}. This is now our longest relationship.",
    "We have had two office parties since you called. We mentioned you at both.",
    "The band has unionised. We support them.",
    "The other phone is ringing. We can't. We have you.",
    "Somebody watered the plant again. It's {time} old now, like us.",
];

pub struct Script {
    rng: Rng,
    mood: Option<Mood>,
    left: Vec<&'static str>,
}

impl Script {
    pub fn new(seed: u32) -> Self {
        Script { rng: Rng::new(seed), mood: None, left: Vec::new() }
    }

    pub fn next(&mut self, mood: Mood) -> &'static str {
        let pool = match mood {
            Mood::Calm => CALM,
            Mood::Restless => RESTLESS,
            Mood::Desperate => DESPERATE,
            Mood::Delirious => DELIRIOUS,
        };
        let first_ever = self.mood.is_none();
        if self.mood != Some(mood) {
            self.mood = Some(mood);
            // Each mood opens with its own line; after that, in any order.
            self.left = pool[1..].to_vec();
            return if first_ever { OPENERS[self.rng.below(OPENERS.len())] } else { pool[0] };
        }
        if self.left.is_empty() {
            self.left = pool[1..].to_vec();
        }
        let i = self.rng.below(self.left.len());
        self.left.swap_remove(i)
    }

    /// Seconds until the next announcement. They get chattier, then lose the will.
    pub fn pause(mood: Mood, waited: f32) -> f32 {
        match mood {
            Mood::Calm => 20.0,
            Mood::Restless => 35.0,
            Mood::Desperate => 45.0,
            Mood::Delirious if waited < 1800.0 => 120.0,
            Mood::Delirious => 300.0,
        }
    }
}

pub fn goodbye(code: Option<i32>, mood: Mood) -> &'static str {
    match (code, mood) {
        (Some(0), Mood::Calm) => "Thank you for holding. Your {cmd} finished after {time}.",
        (Some(0), Mood::Restless) => "Thank you for holding. Your {cmd} finished after {time}, and we never doubted it.",
        (Some(0), Mood::Desperate) => "It finished! After {time}! The pianist is crying!",
        (Some(0), Mood::Delirious) => "Your {cmd} finished after {time}. We don't know what to do with our evenings now.",
        (Some(_), Mood::Calm) => "We're sorry. Your {cmd} failed after {time} (exit code {code}).",
        (Some(_), Mood::Restless) => "We're sorry. Your {cmd} failed after {time} (exit code {code}). Please hold again.",
        (Some(_), _) => "{time}, and it failed (exit code {code}). Would you like to take a short survey?",
        (None, Mood::Calm) => "You hung up after {time}. We understand.",
        (None, _) => "You hung up after {time}. We'll tell the band.",
    }
}

pub fn fill(line: &str, cmd: &str, secs: u64, code: i32) -> String {
    let time = match secs {
        0..60 => format!("{secs}s"),
        60..3600 if secs % 60 == 0 => format!("{}m", secs / 60),
        60..3600 => format!("{}m {}s", secs / 60, secs % 60),
        _ => format!("{}h {}m", secs / 3600, secs / 60 % 60),
    };
    line.replace("{cmd}", cmd).replace("{time}", &time).replace("{code}", &code.to_string())
}
