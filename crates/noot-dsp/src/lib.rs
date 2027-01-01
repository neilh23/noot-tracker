//! The small sound-making parts that modules are built from. All of it is real-time code.

use std::f32::consts::{LN_2, PI, SQRT_2, TAU};

mod bars;
pub mod bowed;
pub mod found;
mod ladder;
pub mod piano;
pub mod sing;
pub mod stretch;
mod string;
mod strongest;
pub mod voice;
pub mod wavetable;
pub mod wind;
pub use bars::{Bar, MIDDLE_C, OVERTONES, Overtone, Strike};
pub use ladder::Ladder;
pub use string::{Pluck, PluckedString};
pub use strongest::Strongest;

/// The bottom of a volume control, in dB. This and anything below it is silence.
pub const SILENT_DB: f32 = -60.0;

pub fn db_to_gain(db: f32) -> f32 {
    if db <= SILENT_DB { 0.0 } else { 10f32.powf(db / 20.0) }
}

/// How long a note that is cut takes to fall silent, in ms: too short to hear as a fade, and
/// long enough not to click. A module with a reason for another time has its own.
pub const CUT_MS: f32 = 4.0;
/// How long a sounding note takes to move to a new place between the sides, in ms.
pub const PAN_MS: f32 = 5.0;

/// The share of the remaining distance covered in one frame, to be all but there after `ms`.
pub fn approach(ms: f32, rate: f32) -> f32 {
    1.0 - (-4.6 / (ms.max(0.01) * 0.001 * rate)).exp()
}

/// Where a voice is between left and right. It moves smoothly when it is moved.
#[derive(Clone, Copy)]
pub struct Place {
    sides: [f32; 2],
    to: [f32; 2],
    /// It has not sounded yet, so it can start anywhere.
    fresh: bool,
}

impl Default for Place {
    /// The middle, where a new note starts.
    fn default() -> Self {
        Self { sides: [1.0; 2], to: [1.0; 2], fresh: true }
    }
}

impl Place {
    /// Moves to `pan`: -1 is the left only, 0 both sides in full and 1 the right only.
    pub fn move_to(&mut self, pan: f32) {
        self.to = [1.0 - pan, 1.0 + pan].map(|side| side.clamp(0.0, 1.0));
        if self.fresh {
            self.sides = self.to;
        }
    }

    /// The level of each side for the next frame. `glide` is from `approach`.
    pub fn next(&mut self, glide: f32) -> [f32; 2] {
        self.fresh = false;
        for (side, to) in self.sides.iter_mut().zip(self.to) {
            *side += (to - *side) * glide;
        }
        self.sides
    }
}

/// How far the pitch is from 1, as a ratio, for a number of semitones in the 12-note tuning.
pub fn semitones(n: f32) -> f32 {
    2f32.powf(n / 12.0)
}

#[derive(Clone, Copy, PartialEq)]
pub enum Wave {
    Saw,
    Square,
    Triangle,
    Sine,
}

impl Wave {
    /// The wave for a switch position.
    pub fn from_switch(position: f32) -> Self {
        [Wave::Saw, Wave::Square, Wave::Triangle, Wave::Sine][(position as usize).min(3)]
    }
}

/// An oscillator. The edges of the saw and the square are rounded just enough to keep
/// false tones out (polyBLEP).
#[derive(Clone, Copy, Default)]
pub struct Osc {
    phase: f32,
}

impl Osc {
    /// The next sample, from -1 to 1. `step` is the frequency divided by the sample rate.
    pub fn next(&mut self, wave: Wave, step: f32) -> f32 {
        let t = self.phase;
        self.phase = (t + step).fract();
        match wave {
            Wave::Sine => (t * TAU).sin(),
            Wave::Triangle => 4.0 * (t - 0.5).abs() - 1.0,
            Wave::Saw => 2.0 * t - 1.0 - edge(t, step),
            Wave::Square => (if t < 0.5 { 1.0 } else { -1.0 }) + edge(t, step) - edge((t + 0.5).fract(), step),
        }
    }
}

/// The correction to a jump from -1 to 1 at phase 0, which rounds it just enough to keep
/// false tones out. `t` is the phase, from 0 to 1, and `step` how far it moves each frame.
pub fn edge(t: f32, step: f32) -> f32 {
    if t < step {
        let x = t / step;
        2.0 * x - x * x - 1.0
    } else if t > 1.0 - step {
        let x = (t - 1.0) / step;
        x * x + 2.0 * x + 1.0
    } else {
        0.0
    }
}

/// The times of an envelope, worked out once per chunk.
#[derive(Clone, Copy)]
pub struct Shape {
    attack: f32,
    decay: f32,
    sustain: f32,
    release: f32,
}

impl Shape {
    pub fn new(attack_ms: f32, decay_ms: f32, sustain: f32, release_ms: f32, rate: f32) -> Self {
        Self {
            attack: 1.0 / (attack_ms.max(0.01) * 0.001 * rate),
            decay: approach(decay_ms, rate),
            sustain,
            release: approach(release_ms, rate),
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq)]
enum Stage {
    #[default]
    Idle,
    Attack,
    Decay,
    Release,
}

/// Attack, decay, sustain, release.
#[derive(Clone, Copy, Default)]
pub struct Envelope {
    level: f32,
    stage: Stage,
}

impl Envelope {
    pub fn on(&mut self) {
        self.stage = Stage::Attack;
    }

    pub fn off(&mut self) {
        if self.stage != Stage::Idle {
            self.stage = Stage::Release;
        }
    }

    /// True once a released note has died away.
    pub fn idle(&self) -> bool {
        self.stage == Stage::Idle
    }

    pub fn next(&mut self, shape: &Shape) -> f32 {
        match self.stage {
            Stage::Idle => {}
            Stage::Attack => {
                self.level += shape.attack;
                if self.level >= 1.0 {
                    (self.level, self.stage) = (1.0, Stage::Decay);
                }
            }
            Stage::Decay => self.level += (shape.sustain - self.level) * shape.decay,
            Stage::Release => {
                self.level -= self.level * shape.release;
                if self.level < 1e-4 {
                    (self.level, self.stage) = (0.0, Stage::Idle);
                }
            }
        }
        self.level
    }
}

/// A filter that stays steady while its cutoff is moved (a state variable filter). It gives
/// what is below the cutoff, what is around it and what is above it, all at once.
#[derive(Clone, Copy, Default)]
pub struct Filter {
    a: f32,
    b: f32,
    g: f32,
    k: f32,
}

/// The parts of the sound that `Filter::next` gives.
pub const LOW: usize = 0;
pub const BAND: usize = 1;
pub const HIGH: usize = 2;

impl Filter {
    /// `resonance` runs from 0 (none) to 1 (ringing at the cutoff).
    pub fn set(&mut self, cutoff_hz: f32, resonance: f32, rate: f32) {
        self.g = (PI * (cutoff_hz / rate).clamp(0.0001, 0.49)).tan();
        self.k = 2.0 - 1.9 * resonance.clamp(0.0, 1.0);
    }

    /// As `set`, for a band that is `wide_hz` wide around the cutoff. It can be far narrower
    /// than `set` makes it, and it then rings for a long time.
    pub fn narrow(&mut self, cutoff_hz: f32, wide_hz: f32, rate: f32) {
        self.g = (PI * (cutoff_hz / rate).clamp(0.0001, 0.49)).tan();
        self.k = wide_hz / cutoff_hz;
    }

    /// The low, band and high parts of the sound. The band is as loud at the cutoff as the
    /// sound that went in, whatever the resonance.
    pub fn next(&mut self, x: f32) -> [f32; 3] {
        let a1 = 1.0 / (1.0 + self.g * (self.g + self.k));
        let a2 = self.g * a1;
        let v3 = x - self.b;
        let v1 = a1 * self.a + a2 * v3;
        let v2 = self.b + a2 * self.a + self.g * a2 * v3;
        self.a = 2.0 * v1 - self.a;
        self.b = 2.0 * v2 - self.b;
        [v2, self.k * v1, x - self.k * v1 - v2]
    }
}

/// One band of an equaliser: it lifts or lowers the sound around one frequency, and leaves
/// the rest as it was (a biquad filter).
#[derive(Clone, Copy)]
pub struct Band {
    b: [f32; 3],
    a: [f32; 2],
    z: [f32; 2],
}

impl Default for Band {
    /// A band that changes nothing.
    fn default() -> Self {
        Self { b: [1.0, 0.0, 0.0], a: [0.0; 2], z: [0.0; 2] }
    }
}

impl Band {
    /// Everything below `hz` by `db`.
    pub fn low_shelf(&mut self, hz: f32, db: f32, rate: f32) {
        self.shelf(hz, db, rate, 1.0);
    }

    /// Everything above `hz` by `db`.
    pub fn high_shelf(&mut self, hz: f32, db: f32, rate: f32) {
        self.shelf(hz, db, rate, -1.0);
    }

    /// A high shelf is a low shelf turned round: `side` is 1 for low and -1 for high.
    fn shelf(&mut self, hz: f32, db: f32, rate: f32, side: f32) {
        let a = 10f32.powf(db / 40.0);
        let w = TAU * (hz / rate).clamp(0.0001, 0.49);
        let (cos, beta) = (side * w.cos(), a.sqrt() * w.sin() * SQRT_2);
        let (more, less) = (a + 1.0, a - 1.0);
        self.set(
            [a * (more - less * cos + beta), side * 2.0 * a * (less - more * cos), a * (more - less * cos - beta)],
            [more + less * cos + beta, side * -2.0 * (less + more * cos), more + less * cos - beta],
        );
    }

    /// A bell `octaves` wide around `hz`, `db` high at its middle.
    pub fn bell(&mut self, hz: f32, db: f32, octaves: f32, rate: f32) {
        let a = 10f32.powf(db / 40.0);
        let w = TAU * (hz / rate).clamp(0.0001, 0.49);
        let alpha = w.sin() * (LN_2 / 2.0 * octaves * w / w.sin()).sinh();
        self.set(
            [1.0 + alpha * a, -2.0 * w.cos(), 1.0 - alpha * a],
            [1.0 + alpha / a, -2.0 * w.cos(), 1.0 - alpha / a],
        );
    }

    fn set(&mut self, b: [f32; 3], a: [f32; 3]) {
        self.b = b.map(|b| b / a[0]);
        self.a = [a[1] / a[0], a[2] / a[0]];
    }

    pub fn next(&mut self, x: f32) -> f32 {
        let y = self.b[0] * x + self.z[0];
        self.z[0] = self.b[1] * x - self.a[0] * y + self.z[1];
        self.z[1] = self.b[2] * x - self.a[1] * y;
        y
    }

    /// How much louder or quieter the band makes a steady tone of `hz`, in dB. This is for
    /// drawing the curve of an equaliser.
    pub fn lifts(&self, hz: f32, rate: f32) -> f32 {
        let w = TAU * (hz / rate).clamp(0.0, 0.5);
        let size = |c: [f32; 3]| {
            let (re, im) = (c[0] + c[1] * w.cos() + c[2] * (2.0 * w).cos(), c[1] * w.sin() + c[2] * (2.0 * w).sin());
            (re * re + im * im).sqrt()
        };
        20.0 * (size(self.b) / size([1.0, self.a[0], self.a[1]])).max(1e-6).log10()
    }
}

/// The last stretch of a sound, kept so that it can be heard again later.
#[derive(Default)]
pub struct DelayLine {
    kept: Box<[f32]>,
    /// Where the next frame goes.
    at: usize,
}

impl DelayLine {
    /// Room for `frames` of sound. This allocates, so it is for setting up and not for playing.
    #[allow(clippy::disallowed_macros)]
    pub fn new(frames: usize) -> Self {
        Self { kept: vec![0.0; frames.max(2)].into(), at: 0 }
    }

    /// Forgets everything that was written.
    pub fn clear(&mut self) {
        self.kept.fill(0.0);
    }

    pub fn write(&mut self, x: f32) {
        self.kept[self.at] = x;
        self.at = (self.at + 1) % self.kept.len();
    }

    /// What was written `ago` frames back. 1 is the newest.
    pub fn tap(&self, ago: usize) -> f32 {
        let len = self.kept.len();
        self.kept[(self.at + len - ago.clamp(1, len)) % len]
    }

    /// As `tap`, for a place between two frames.
    pub fn read(&self, ago: f32) -> f32 {
        let whole = ago as usize;
        let t = ago - whole as f32;
        self.tap(whole) * (1.0 - t) + self.tap(whole + 1) * t
    }
}

/// Plays a sound back at another pitch as it comes in. Two readers go through the last
/// stretch of the sound faster or slower than it was written. Each fades out before it
/// meets the writer and fades in again at the far end, and the two take turns, so there is
/// never a click.
#[derive(Default)]
pub struct Shifter {
    line: DelayLine,
    /// How long the stretch is that the readers go through, in frames.
    stretch: f32,
    /// Where the first reader is in the stretch, from 0 to 1. The second is half way round.
    phase: f32,
}

impl Shifter {
    /// `frames` is the stretch the readers go through: 50 ms is a good length. This
    /// allocates, so it is for setting up and not for playing.
    pub fn new(frames: usize) -> Self {
        Self { line: DelayLine::new(frames + 3), stretch: frames as f32, phase: 0.5 }
    }

    /// Forgets the sound that went through it.
    pub fn clear(&mut self) {
        self.line.clear();
    }

    /// The next frame. `ratio` is how much higher the pitch comes out: 2 is an octave up.
    pub fn next(&mut self, x: f32, ratio: f32) -> f32 {
        self.line.write(x);
        let moves = (1.0 - ratio) / self.stretch;
        if moves.abs() * self.stretch > 1e-4 {
            self.phase = (self.phase + moves).rem_euclid(1.0);
        } else if (self.phase - 0.5).abs() > 0.01 / self.stretch {
            // The pitch is left as it is. The readers creep round to where one of them is
            // at its loudest and the other silent, so that the two do not blur the sound.
            self.phase += (0.5 - self.phase).signum() * 0.01 / self.stretch;
        }
        let mut out = 0.0;
        for reader in [self.phase, (self.phase + 0.5).fract()] {
            let level = 1.0 - (2.0 * reader - 1.0).abs();
            out += self.line.read(1.0 + reader * self.stretch) * level;
        }
        out
    }
}

/// How many times the sample rate an `Oversampler` runs at.
pub const TIMES: usize = 4;
/// The length of the filter of an `Oversampler`. One more than a multiple of `2 * TIMES`,
/// so that the sound is late by a whole number of frames.
const TAPS: usize = 97;

/// Runs a shape that bends the sound at four times the sample rate, so that the overtones
/// it adds above the top of what can be heard are taken off, and do not fold back down as
/// false tones (aliasing).
pub struct Oversampler {
    /// A low-pass at the top of the hearing range, for the fast rate.
    filter: Box<[f32]>,
    /// The last frames that came in, each written twice, so that the newest are side by side.
    slow: Box<[f32]>,
    slow_at: usize,
    /// The same for the bent sound at the fast rate.
    fast: Box<[f32]>,
    fast_at: usize,
}

/// The modified Bessel function that the Kaiser window is made from.
fn bessel(x: f64) -> f64 {
    let (mut sum, mut term) = (1.0, 1.0);
    for k in 1..30 {
        term *= (x / 2.0 / k as f64).powi(2);
        sum += term;
    }
    sum
}

impl Default for Oversampler {
    fn default() -> Self {
        Self::new()
    }
}

impl Oversampler {
    /// How many frames late the sound comes out.
    pub const LATE: usize = (TAPS - 1) / TIMES;
    const KEPT: usize = TAPS.div_ceil(TIMES);

    /// This allocates, so it is for setting up and not for playing.
    #[allow(clippy::disallowed_macros, clippy::disallowed_methods)]
    pub fn new() -> Self {
        // The share of the fast rate at which the filter is half way down: just under the
        // top of the slow rate.
        let cutoff = 0.479 / TIMES as f64;
        let middle = (TAPS - 1) as f64 / 2.0;
        let filter = (0..TAPS)
            .map(|k| {
                let t = k as f64 - middle;
                let sinc = if t == 0.0 {
                    1.0
                } else {
                    (std::f64::consts::TAU * cutoff * t).sin() / (std::f64::consts::TAU * cutoff * t)
                };
                let window = bessel(8.0 * (1.0 - (t / middle).powi(2)).sqrt()) / bessel(8.0);
                (2.0 * cutoff * sinc * window) as f32
            })
            .collect();
        Self {
            filter,
            slow: vec![0.0; 2 * Self::KEPT].into(),
            slow_at: 0,
            fast: vec![0.0; 2 * TAPS].into(),
            fast_at: 0,
        }
    }

    /// The next frame. `bend` is given each of the four fast frames that this one becomes.
    pub fn next(&mut self, x: f32, mut bend: impl FnMut(f32) -> f32) -> f32 {
        (self.slow[self.slow_at], self.slow[self.slow_at + Self::KEPT]) = (x, x);
        self.slow_at = (self.slow_at + 1) % Self::KEPT;
        // Oldest first.
        let newest = &self.slow[self.slow_at..self.slow_at + Self::KEPT];
        let mut out = 0.0;
        for part in 0..TIMES {
            // Between the frames that came in there is nothing: the filter fills the gaps.
            let taps = self.filter.iter().skip(part).step_by(TIMES);
            let up: f32 = taps.zip(newest.iter().rev()).map(|(tap, was)| tap * was).sum();
            let bent = bend(up * TIMES as f32);
            (self.fast[self.fast_at], self.fast[self.fast_at + TAPS]) = (bent, bent);
            self.fast_at = (self.fast_at + 1) % TAPS;
            // One fast frame in four is kept: the one that falls on a frame of the slow rate.
            if part == 0 {
                let newest = &self.fast[self.fast_at..self.fast_at + TAPS];
                out = self.filter.iter().zip(newest).map(|(tap, was)| tap * was).sum();
            }
        }
        out
    }

    /// Only the second half of `next`: four frames of a sound that was made at the fast rate
    /// become one, with what is above the top of the slow rate taken off.
    pub fn down(&mut self, fast: [f32; TIMES]) -> f32 {
        let mut out = 0.0;
        for (part, x) in fast.into_iter().enumerate() {
            (self.fast[self.fast_at], self.fast[self.fast_at + TAPS]) = (x, x);
            self.fast_at = (self.fast_at + 1) % TAPS;
            if part == 0 {
                let newest = &self.fast[self.fast_at..self.fast_at + TAPS];
                out = self.filter.iter().zip(newest).map(|(tap, was)| tap * was).sum();
            }
        }
        out
    }

    /// Forgets the sound that is still in it.
    pub fn clear(&mut self) {
        self.slow.fill(0.0);
        self.fast.fill(0.0);
    }
}

/// The curve of a soft clip, and the area under it: `tanh` and `ln(cosh)`.
fn soft(x: f64) -> f64 {
    x.tanh()
}

fn under_soft(x: f64) -> f64 {
    x.abs() + (-2.0 * x.abs()).exp().ln_1p() - std::f64::consts::LN_2
}

/// A soft clip that rounds the peaks of the sound off towards 1 and -1. It works from the
/// area under its curve between this frame and the last, and not from the one point this
/// frame is at, which keeps false tones down (anti-derivative anti-aliasing). `lean` moves
/// the middle of the curve, so that one side of the wave is rounded sooner than the other.
/// A quiet sound comes through as it was, however far the curve leans.
#[derive(Clone, Copy, Default)]
pub struct SoftClip {
    was: f64,
}

impl SoftClip {
    pub fn next(&mut self, x: f32, lean: f32) -> f32 {
        let (x, lean) = (x as f64, lean as f64);
        let moved = x - self.was;
        let out = if moved.abs() > 1e-6 {
            (under_soft(x + lean) - under_soft(self.was + lean)) / moved
        } else {
            soft((x + self.was) / 2.0 + lean)
        };
        self.was = x;
        ((out - soft(lean)) / (1.0 - soft(lean).powi(2))) as f32
    }
}

/// The value between `y[1]` and `y[2]`, `t` of the way along, on a smooth curve through
/// all four points. Used to play a sample at another speed.
pub fn between(y: [f32; 4], t: f32) -> f32 {
    let c1 = 0.5 * (y[2] - y[0]);
    let c2 = y[0] - 2.5 * y[1] + 2.0 * y[2] - 0.5 * y[3];
    let c3 = 0.5 * (y[3] - y[0]) + 1.5 * (y[1] - y[2]);
    ((c3 * t + c2) * t + c1) * t + y[1]
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f32 = 48_000.0;

    #[test]
    fn decibels_become_gain_and_the_bottom_of_the_range_is_silence() {
        assert_eq!(db_to_gain(0.0), 1.0);
        assert!((db_to_gain(-6.0) - 0.501).abs() < 0.001);
        assert!((db_to_gain(6.0) - 1.995).abs() < 0.001);
        assert_eq!(db_to_gain(SILENT_DB), 0.0);
        assert_eq!(db_to_gain(-100.0), 0.0);
    }

    /// How many times a second the wave rises through zero.
    fn frequency(wave: Wave, hz: f32) -> usize {
        let mut osc = Osc::default();
        let sound: Vec<f32> = (0..RATE as usize).map(|_| osc.next(wave, hz / RATE)).collect();
        sound.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count()
    }

    #[test]
    fn every_wave_repeats_at_the_frequency_asked_for() {
        for wave in [Wave::Saw, Wave::Square, Wave::Triangle, Wave::Sine] {
            assert!(frequency(wave, 440.0).abs_diff(440) <= 1);
        }
    }

    #[test]
    fn waves_stay_within_range() {
        for wave in [Wave::Saw, Wave::Square, Wave::Triangle, Wave::Sine] {
            let mut osc = Osc::default();
            assert!((0..10_000).all(|_| osc.next(wave, 1000.0 / RATE).abs() <= 1.0001));
        }
    }

    #[test]
    fn an_envelope_rises_falls_to_its_sustain_level_and_dies_away_when_let_go() {
        let shape = Shape::new(10.0, 100.0, 0.5, 200.0, RATE);
        let mut envelope = Envelope::default();
        let run = |envelope: &mut Envelope, ms: usize| (0..ms * 48).map(|_| envelope.next(&shape)).last().unwrap();
        assert_eq!(run(&mut envelope, 50), 0.0, "nothing before the note");

        envelope.on();
        assert!((run(&mut envelope, 5) - 0.5).abs() < 0.01, "half way up after half the attack time");
        assert!(run(&mut envelope, 6) > 0.95, "at the top after the attack");
        assert!((run(&mut envelope, 150) - 0.5).abs() < 0.01, "then down to the sustain level, and it stays there");
        assert!((run(&mut envelope, 500) - 0.5).abs() < 0.001);

        envelope.off();
        assert!(run(&mut envelope, 200) < 0.01, "all but gone after the release time");
        run(&mut envelope, 400);
        assert!(envelope.idle());
    }

    /// The loudest a sine of `hz` comes out of something, once it has settled. `hz` must
    /// not divide the rate by a small number, or no frame falls on the top of the wave.
    fn loudest(hz: f32, mut through: impl FnMut(f32) -> f32) -> f32 {
        let mut osc = Osc::default();
        let sound: Vec<f32> = (0..9600).map(|_| through(osc.next(Wave::Sine, hz / RATE))).collect();
        sound[4800..].iter().fold(0.0, |peak, s| peak.max(s.abs()))
    }

    /// The loudest one part of the filter lets a sine of `hz` through.
    fn passed(part: usize, hz: f32, cutoff: f32, resonance: f32) -> f32 {
        let mut filter = Filter::default();
        filter.set(cutoff, resonance, RATE);
        loudest(hz, |x| filter.next(x)[part])
    }

    #[test]
    fn the_low_part_is_what_is_below_the_cutoff() {
        assert!((passed(LOW, 100.0, 1000.0, 0.0) - 1.0).abs() < 0.05);
        assert!(passed(LOW, 7000.0, 1000.0, 0.0) < 0.03);
    }

    #[test]
    fn the_high_part_is_what_is_above_the_cutoff() {
        assert!(passed(HIGH, 100.0, 1000.0, 0.0) < 0.03);
        assert!((passed(HIGH, 7000.0, 1000.0, 0.0) - 1.0).abs() < 0.05);
    }

    #[test]
    fn the_band_part_is_what_is_around_the_cutoff() {
        assert!((passed(BAND, 1000.0, 1000.0, 0.5) - 1.0).abs() < 0.05);
        assert!(passed(BAND, 100.0, 1000.0, 0.5) < 0.2);
        assert!(passed(BAND, 7000.0, 1000.0, 0.5) < 0.2);
    }

    #[test]
    fn a_narrow_band_is_as_wide_as_it_is_set_and_as_loud_at_its_middle_as_what_went_in() {
        let through = |hz: f32| {
            let mut filter = Filter::default();
            filter.narrow(997.0, 30.0, RATE);
            let mut osc = Osc::default();
            // It rings for a long time, so it takes long to settle.
            let sound: Vec<f32> = (0..48_000).map(|_| filter.next(osc.next(Wave::Sine, hz / RATE))[BAND]).collect();
            sound[24_000..].iter().fold(0.0, |peak: f32, s| peak.max(s.abs()))
        };
        assert!((through(997.0) - 1.0).abs() < 0.01, "{}", through(997.0));
        // Half the width from the middle, the sound is 3 dB down.
        assert!((through(982.0) - 0.707).abs() < 0.02 && (through(1012.0) - 0.707).abs() < 0.02);
        assert!(through(1100.0) < 0.17);
    }

    #[test]
    fn the_strongest_tones_of_a_sound_are_found_the_loudest_first_and_placed_to_a_tenth_of_a_hz() {
        let mut tones = Strongest::new(RATE);
        for i in 0..4096 {
            let turn = |hz: f32| (std::f32::consts::TAU * hz * i as f32 / RATE).sin();
            tones.hear(0.5 * turn(331.3) + 0.25 * turn(440.0) + 0.1 * turn(1003.7));
        }
        let mut found = [(0.0, 0.0); 3];
        assert_eq!(tones.some(60.0, 2000.0, &mut found), 3);
        for ((hz, level), (is_hz, is_level)) in found.into_iter().zip([(331.3, 0.5), (440.0, 0.25), (1003.7, 0.1)]) {
            assert!((hz - is_hz).abs() < 0.1, "{hz} for {is_hz}");
            // A tone that falls between two parts of the spectrum reads up to 1.5 dB low.
            assert!(level <= is_level * 1.01 && level > is_level * 0.84, "{level} for {is_level}");
        }
        // With room for more, what comes after the three is far quieter: it is what spills over.
        let mut found = [(0.0, 0.0); 8];
        let count = tones.some(60.0, 2000.0, &mut found);
        assert!(found[3..count].iter().all(|(_, level)| *level < 0.02), "{found:?}");
        // Between two frequencies that hold one of the tones, that one is found.
        assert_eq!(tones.some(400.0, 500.0, &mut found), 1);
        assert_eq!(tones.find(400.0, 500.0), Some(found[0].0));

        // In silence there is no tone.
        (0..4096).for_each(|_| _ = tones.hear(0.0));
        assert_eq!(tones.some(60.0, 2000.0, &mut found), 0);
        assert_eq!(tones.find(60.0, 2000.0), None);
    }

    #[test]
    fn resonance_lifts_what_is_at_the_cutoff() {
        assert!(passed(LOW, 1000.0, 1000.0, 0.9) > 3.0 * passed(LOW, 1000.0, 1000.0, 0.0));
    }

    /// How much louder or quieter a band makes a sine of `hz`, in dB.
    fn lifted(mut band: Band, hz: f32) -> f32 {
        20.0 * loudest(hz, |x| band.next(x)).log10()
    }

    #[test]
    fn a_band_that_was_never_set_changes_nothing() {
        assert_eq!(lifted(Band::default(), 440.0), 0.0);
    }

    #[test]
    fn a_bell_lifts_what_is_at_its_middle_and_leaves_what_is_far_from_it() {
        let mut band = Band::default();
        band.bell(1000.0, 12.0, 1.0, RATE);
        assert!((lifted(band, 1000.0) - 12.0).abs() < 0.1);
        assert!(lifted(band, 100.0).abs() < 0.5);
        assert!(lifted(band, 10_000.0).abs() < 0.5);

        band.bell(1000.0, -12.0, 1.0, RATE);
        assert!((lifted(band, 1000.0) + 12.0).abs() < 0.1, "a cut is the same shape the other way up");
    }

    #[test]
    fn a_narrow_bell_reaches_less_far_than_a_wide_one() {
        let (mut narrow, mut wide) = (Band::default(), Band::default());
        narrow.bell(1000.0, 12.0, 0.3, RATE);
        wide.bell(1000.0, 12.0, 3.0, RATE);
        assert!(lifted(narrow, 2000.0) < 1.0);
        assert!(lifted(wide, 2000.0) > 6.0);
    }

    #[test]
    fn a_shelf_lifts_everything_on_its_side_of_its_frequency() {
        let (mut low, mut high) = (Band::default(), Band::default());
        low.low_shelf(200.0, 6.0, RATE);
        assert!((lifted(low, 40.0) - 6.0).abs() < 0.3);
        assert!(lifted(low, 4000.0).abs() < 0.3);

        high.high_shelf(4000.0, -9.0, RATE);
        assert!(lifted(high, 200.0).abs() < 0.3);
        assert!((lifted(high, 15_000.0) + 9.0).abs() < 0.3);
    }

    #[test]
    fn a_delay_line_gives_back_what_went_in_so_many_frames_ago() {
        let mut line = DelayLine::new(8);
        (1..=5).for_each(|x| line.write(x as f32));
        assert_eq!(line.tap(1), 5.0, "1 frame ago is the newest");
        assert_eq!(line.tap(4), 2.0);
        assert_eq!(line.read(2.5), 3.5, "half way between the frames 2 and 3 ago");

        (6..=20).for_each(|x| line.write(x as f32));
        assert_eq!(line.tap(8), 13.0, "it keeps as much as it has room for, and no more");
    }

    #[test]
    fn the_curve_of_a_band_is_how_far_it_lifts_a_tone_at_each_frequency() {
        let mut band = Band::default();
        assert_eq!(band.lifts(1000.0, RATE), 0.0, "a band that was never set is flat");
        band.bell(1000.0, 9.0, 1.0, RATE);
        for hz in [100.0, 700.0, 1000.0, 2000.0, 10_000.0] {
            assert!((band.lifts(hz, RATE) - lifted(band, hz)).abs() < 0.1, "at {hz} Hz");
        }
        band.low_shelf(300.0, -6.0, RATE);
        assert!((band.lifts(50.0, RATE) + 6.0).abs() < 0.3 && band.lifts(5000.0, RATE).abs() < 0.3);
    }

    /// How many times a second a sound rises through zero, over its second half.
    fn pitch_of(sound: &[f32]) -> f32 {
        let half = &sound[sound.len() / 2..];
        half.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count() as f32 * RATE / half.len() as f32
    }

    fn shifted(hz: f32, ratio: f32) -> Vec<f32> {
        let (mut osc, mut shifter) = (Osc::default(), Shifter::new(2400));
        (0..48_000).map(|_| shifter.next(osc.next(Wave::Sine, hz / RATE), ratio)).collect()
    }

    #[test]
    fn a_shifter_plays_a_tone_back_higher_or_lower_by_its_ratio() {
        assert!((pitch_of(&shifted(440.0, 2.0)) - 880.0).abs() < 10.0, "an octave up");
        assert!((pitch_of(&shifted(440.0, 0.5)) - 220.0).abs() < 5.0, "an octave down");
        assert!((pitch_of(&shifted(440.0, 1.5)) - 660.0).abs() < 10.0, "a fifth up");
    }

    #[test]
    fn a_shifter_keeps_the_sound_about_as_loud_and_never_clicks() {
        let sound = shifted(440.0, 1.26);
        let loudest = sound[24_000..].iter().fold(0.0, |peak: f32, s| peak.max(s.abs()));
        assert!((0.9..1.3).contains(&loudest), "it peaked at {loudest}");
        // A tone of 554 Hz at full level moves by 0.073 from one frame to the next at most.
        let jump = sound.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
        assert!(jump < 0.15, "the biggest step from one frame to the next was {jump}");
    }

    #[test]
    fn a_shifter_that_leaves_the_pitch_alone_settles_to_the_sound_as_it_came_in() {
        let (mut osc, mut shifter) = (Osc::default(), Shifter::new(2400));
        let came_in: Vec<f32> = (0..48_000).map(|_| osc.next(Wave::Sine, 440.0 / RATE)).collect();
        let out: Vec<f32> = came_in.iter().map(|x| shifter.next(*x, 1.0)).collect();
        // Late by half the stretch the readers go through.
        assert!((0..1000).all(|i| (out[40_000 + i] - came_in[40_000 + i - 1200]).abs() < 0.001));
    }

    /// How loud the part of a sound is that is a steady tone of `hz`.
    fn level_at(sound: &[f32], hz: f32) -> f32 {
        let turn = |i: usize| TAU * hz * i as f32 / RATE;
        let (mut sin, mut cos) = (0.0, 0.0);
        for (i, x) in sound.iter().enumerate() {
            sin += x * turn(i).sin();
            cos += x * turn(i).cos();
        }
        2.0 * (sin * sin + cos * cos).sqrt() / sound.len() as f32
    }

    #[test]
    fn an_oversampler_that_bends_nothing_gives_the_sound_back_a_little_late() {
        let mut over = Oversampler::new();
        let mut osc = Osc::default();
        let came_in: Vec<f32> = (0..4800).map(|_| osc.next(Wave::Sine, 1000.0 / RATE)).collect();
        let out: Vec<f32> = came_in.iter().map(|x| over.next(*x, |x| x)).collect();
        let late = Oversampler::LATE;
        assert_eq!(late, 24);
        assert!((200..4800).all(|i| (out[i] - came_in[i - late]).abs() < 0.002));
        let high = loudest(15_000.0, |x| over.next(x, |x| x));
        assert!((high - 1.0).abs() < 0.03, "a tone of 15 kHz comes through as loud as it went in: {high}");
    }

    /// A tone of 7 kHz pushed hard into a soft clip. Its overtones are at 21, 35, 49 kHz
    /// and so on. At 48 kHz, those above 24 kHz fold back: to 13 kHz and to 1 kHz, where
    /// the sound has nothing of its own.
    fn clipped(mut clip: impl FnMut(f32) -> f32) -> Vec<f32> {
        let mut osc = Osc::default();
        (0..48_000).map(|_| clip(osc.next(Wave::Sine, 7000.0 / RATE))).collect()
    }

    #[test]
    fn a_soft_clip_run_at_the_fast_rate_adds_next_to_no_false_tones() {
        let plain = clipped(|x| (30.0 * x).tanh());
        let (mut over, mut clip) = (Oversampler::new(), SoftClip::default());
        let clean = clipped(|x| over.next(x, |x| clip.next(30.0 * x, 0.0)));

        assert!(
            (level_at(&clean[4800..], 7000.0) - level_at(&plain[4800..], 7000.0)).abs() < 0.05,
            "the tone is there"
        );
        assert!(
            (level_at(&clean[4800..], 21_000.0) - level_at(&plain[4800..], 21_000.0)).abs() < 0.08,
            "and its overtone"
        );
        for false_tone in [1000.0, 13_000.0] {
            let (plain, clean) = (level_at(&plain[4800..], false_tone), level_at(&clean[4800..], false_tone));
            assert!(plain > 0.05, "plain clipping folds an overtone back to {false_tone} Hz: {plain}");
            assert!(clean < 0.003, "at the fast rate there is next to nothing at {false_tone} Hz: {clean}");
        }
    }

    #[test]
    fn a_soft_clip_leaves_a_quiet_sound_as_it_was_and_holds_a_loud_one_under_1() {
        let mut clip = SoftClip::default();
        let quiet = loudest(441.0, |x| clip.next(0.01 * x, 0.0));
        assert!((quiet - 0.01).abs() < 0.0001);
        let loud = loudest(441.0, |x| clip.next(20.0 * x, 0.0));
        assert!((0.99..=1.0).contains(&loud), "{loud}");
    }

    #[test]
    fn a_soft_clip_that_leans_rounds_one_side_of_the_wave_off_sooner() {
        let mut clip = SoftClip::default();
        let mut osc = Osc::default();
        let sound: Vec<f32> = (0..9600).map(|_| clip.next(2.0 * osc.next(Wave::Sine, 441.0 / RATE), 0.5)).collect();
        let (top, bottom) = sound.iter().fold((0f32, 0f32), |(top, bottom), x| (top.max(*x), bottom.min(*x)));
        assert!(top < 0.7 && bottom < -1.6, "it reached {top} and {bottom}");
        let quiet = loudest(441.0, |x| clip.next(0.01 * x, 0.5));
        assert!((quiet - 0.01).abs() < 0.0002, "a quiet sound is left as it was: {quiet}");
    }

    #[test]
    fn a_point_between_samples_lies_on_a_smooth_curve_through_them() {
        let line = [1.0, 2.0, 3.0, 4.0];
        assert_eq!(between(line, 0.0), 2.0);
        assert_eq!(between(line, 0.5), 2.5);
        assert!((between(line, 0.999) - 3.0).abs() < 0.01);
    }
}
