//! A string that is plucked, worked out from a model and not from a recording. The sound
//! goes round a loop that is as long as one turn of the note, and it loses a little each
//! time round (Karplus-Strong, with its usual additions).

use crate::DelayLine;
use std::f32::consts::PI;
use std::f64::consts::TAU;

/// The filters in a row that make a string stiff.
const STAGES: usize = 4;
/// The string is quiet when it is below this.
const QUIET: f32 = 1e-4;

/// How a string is plucked. Each setting goes from 0 to 1 but `at`.
#[derive(Clone, Copy)]
pub struct Pluck {
    /// Where along the string: from near 0, at its end, to 0.5, in its middle.
    pub at: f32,
    /// What plucks it: from 0, the soft pad of a finger, to 1, a hard pick.
    pub pick: f32,
    /// How quickly the brightness dies away.
    pub damping: f32,
    /// How stiff the string is. The overtones of a stiff string are sharp.
    pub stiffness: f32,
}

/// One filter of the kind that holds a sound back without making any of it louder or
/// quieter (an all-pass filter). How long it holds a tone back depends on how high the tone is.
#[derive(Clone, Copy, Default)]
pub(crate) struct Hold {
    pub(crate) a: f32,
    pub(crate) x: f32,
    pub(crate) y: f32,
}

impl Hold {
    pub(crate) fn with(a: f64) -> Self {
        Self { a: a as f32, ..Self::default() }
    }

    pub(crate) fn next(&mut self, x: f32) -> f32 {
        self.y = self.a * (x - self.y) + self.x;
        self.x = x;
        self.y
    }

    /// How many frames a tone is held back, that turns through `w` in a frame.
    pub(crate) fn frames(a: f64, w: f64) -> f64 {
        2.0 * ((1.0 - a) / (1.0 + a) * (w / 2.0).tan()).atan() / w
    }

    /// The filter that holds such a tone back by `frames`.
    pub(crate) fn of(frames: f64, w: f64) -> f64 {
        ((1.0 - frames) * w / 2.0).sin() / ((1.0 + frames) * w / 2.0).sin()
    }
}

#[derive(Default)]
pub struct PluckedString {
    rate: f32,
    lowest: f32,
    line: DelayLine,
    /// How many whole frames back the loop reads. The rest of its length is in the filters.
    back: usize,
    tune: Hold,
    stiff: [Hold; STAGES],
    /// The filter that takes a little of the highs each time round, and what it holds.
    pole: f32,
    low: f32,
    /// How much the filter takes of the note itself.
    kept: f32,
    /// What is left of the sound after one turn of the loop.
    gain: f32,
    hz: f32,
    /// The pluck goes into the loop over the first turn: its place in that, its length, the
    /// length of the slope of its edges, and where its second edge is.
    turn: f32,
    slope: f32,
    edge: f32,
    from: f32,
    at: usize,
    level: f32,
    /// The loudest the string has been lately.
    peak: f32,
    fall: f32,
}

impl PluckedString {
    /// A string for notes down to `lowest_hz`. This allocates, so it is for setting up and
    /// not for playing.
    pub fn new(rate: f32, lowest_hz: f32) -> Self {
        let line = DelayLine::new((rate / lowest_hz) as usize + 2);
        let fall = (-1.0 / (0.05 * rate)).exp();
        Self { rate, lowest: lowest_hz, line, fall, ..Self::default() }
    }

    /// Plucks the string, which then sounds at `hz`. What it was doing is forgotten.
    pub fn pluck(&mut self, hz: f32, level: f32, pluck: &Pluck) {
        let hz = hz.clamp(self.lowest, self.rate / 8.0);
        let (rate, turn) = (self.rate as f64, (self.rate / hz) as f64);
        let w = TAU * hz as f64 / rate;

        // The highs are lost above a frequency that is so many times the note.
        let above = hz as f64 * 4.0 * 50f64.powf(1.0 - pluck.damping.clamp(0.0, 1.0) as f64);
        let pole = (-TAU * above.min(0.45 * rate) / rate).exp();
        let lost = (pole * w.sin()).atan2(1.0 - pole * w.cos()) / w;
        self.kept = ((1.0 - pole) / (1.0 - 2.0 * pole * w.cos() + pole * pole).sqrt()) as f32;
        self.pole = pole as f32;

        // A stiff string holds its low tones back longer than its high ones, by a share of
        // the turn, so the same setting does the same to a low note and to a high one.
        let stiffness = pluck.stiffness.clamp(0.0, 1.0) as f64;
        let each = 1.0 + stiffness * (0.45 * turn - STAGES as f64 - 2.0).max(0.0) / STAGES as f64;
        let a = -(each - 1.0) / (each + 1.0);
        let held = STAGES as f64 * Hold::frames(a, w);
        self.stiff = [Hold { a: a as f32, ..Hold::default() }; STAGES];

        // What is left of the turn is the line, and a filter for the part of a frame.
        let rest = turn - lost - held;
        self.back = (rest - 0.5) as usize;
        self.tune = Hold { a: Hold::of(rest - self.back as f64, w) as f32, ..Hold::default() };

        self.line.clear();
        self.low = 0.0;
        self.hz = hz;
        self.turn = turn as f32;
        self.edge = pluck.at.clamp(0.02, 0.5) * self.turn;
        // A soft finger lets go slowly, a hard pick at once.
        let slope = self.turn * 0.2 * 0.04f32.powf(pluck.pick.clamp(0.0, 1.0));
        self.slope = slope.clamp(1.5, self.turn - self.edge);
        // The first turn starts where the shape of the pluck goes through zero.
        let share = self.edge / self.turn;
        self.from = self.slope / PI * (1.0 - 2.0 * share).acos();
        self.at = 0;
        self.level = level;
        self.peak = level;
    }

    /// How long the note itself takes to die away (to fall by 60 dB), in seconds.
    pub fn ring(&mut self, seconds: f32) {
        self.gain = (10f32.powf(-3.0 / (seconds.max(0.001) * self.hz.max(1.0))) / self.kept.max(1e-6)).min(1.0);
    }

    /// The shape of the pluck at a place in the first turn: the string is pulled to one
    /// side between the place it is plucked and its end. The whole shape adds up to nothing.
    fn shape(&self, at: f32) -> f32 {
        let rise = |t: f32| 0.5 - 0.5 * (PI * (t / self.slope).clamp(0.0, 1.0)).cos();
        let t = (at + self.from) % self.turn;
        rise(t) - rise(t - self.edge) - self.edge / self.turn
    }

    /// The next frame of the sound of the string.
    pub fn frame(&mut self) -> f32 {
        let mut round = self.tune.next(self.line.tap(self.back));
        for hold in &mut self.stiff {
            round = hold.next(round);
        }
        self.low += (1.0 - self.pole) * (round - self.low);
        let mut sound = self.low * self.gain;
        if (self.at as f32) < self.turn {
            sound += self.level * self.shape(self.at as f32);
            self.at += 1;
        }
        self.line.write(sound);
        self.peak = (self.peak * self.fall).max(sound.abs());
        sound
    }

    /// The string has all but stopped moving.
    pub fn quiet(&self) -> bool {
        self.peak < QUIET
    }
}
