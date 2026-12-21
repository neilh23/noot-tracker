//! Plays a sound faster or slower at its own pitch, or at another pitch at the same speed.
//!
//! The sound is played in short grains that fade into each other. Where the next grain should
//! start is known from the speed. It is moved a little from there, to where the sound is most
//! like what the last grain goes on with, so that the two join without a wobble.

use crate::between;

/// A grain fades in over this long, and then out over as long.
const FADE_MS: f64 = 20.0;
/// A grain starts at most this far from where the speed puts it.
const REACH_MS: f64 = 10.0;
/// The join is looked for in a rougher copy of the sound first, with at most this many values
/// in a fade, and then found to the frame.
const MOST: usize = 256;

/// One sound that is being played, left and right.
#[derive(Clone, Copy, Default)]
pub struct Stretch {
    /// How many frames a fade lasts.
    fade: u32,
    /// How many frames of this fade have been played.
    played: u32,
    /// Where the grain that fades in has got to, in frames of the sound, and the one that
    /// fades out. The first grain has none before it, and is whole from its first frame.
    now: f64,
    before: Option<f64>,
    started: bool,
}

impl Stretch {
    /// Finding where a grain goes is nearly all of the work. So that sounds which start
    /// together do not do it at the same moment, each leaves out another share of its first
    /// fade, from 0 up to 1.
    pub fn new(rate: f64, left_out: f64) -> Self {
        let fade = (FADE_MS * 0.001 * rate).round().max(1.0);
        Self { fade: fade as u32, played: (fade * left_out) as u32, ..Self::default() }
    }

    /// The next frame. `sound` gives a frame of the sound by its number, `step` is how many
    /// frames of it go by in a frame that is played (its pitch), `at` is where the sound should
    /// be now, and `speed` how fast that moves.
    pub fn next(&mut self, sound: impl Fn(i64) -> [f32; 2], step: f64, at: f64, speed: f64) -> [f32; 2] {
        if !self.started {
            (self.started, self.now) = (true, at);
        } else if self.played == self.fade {
            // It is in its place in the middle of the grain, where it is loudest.
            let wanted = at + self.fade as f64 * (speed - step);
            self.before = Some(self.now);
            self.now += join(&sound, self.now, wanted, self.fade as f64 * step);
            self.played = 0;
        }
        let mut out = read(&sound, self.now);
        if let Some(before) = &mut self.before {
            let along = (self.played as f32 + 0.5) / self.fade as f32;
            let share = 0.5 - 0.5 * (std::f32::consts::PI * along).cos();
            let old = read(&sound, *before);
            out = [0, 1].map(|side| old[side] + (out[side] - old[side]) * share);
            *before += step;
        }
        self.now += step;
        self.played += 1;
        out
    }
}

/// The sound between two of its frames.
pub fn read(sound: &impl Fn(i64) -> [f32; 2], at: f64) -> [f32; 2] {
    let (whole, part) = (at.floor(), at.fract() as f32);
    if part == 0.0 {
        return sound(whole as i64);
    }
    let around = [-1, 0, 1, 2].map(|d| sound(whole as i64 + d));
    [0, 1].map(|side| between(around.map(|frame| frame[side]), part))
}

/// How many frames on from `from` the sound goes on most like it does at `from`, near to the
/// place that is `wanted`. `fade` is how many frames of it are looked at.
fn join(sound: &impl Fn(i64) -> [f32; 2], from: f64, wanted: f64, fade: f64) -> f64 {
    let (base, middle) = (from.floor() as i64, (wanted - from).round() as i64);
    // Each value of the rough copy is this many frames of the sound.
    let rough = (fade / MOST as f64).ceil().max(1.0) as i64;
    let length = (fade as i64 / rough).clamp(1, MOST as i64) as usize;
    let reach = (fade * REACH_MS / FADE_MS) as i64 / rough;
    let mono = |at: i64| sound(at).iter().sum::<f32>();
    let copy = |at: i64| (0..rough).map(|n| mono(at + n)).sum::<f32>();

    let (mut like, mut there) = ([0.0; MOST], [0.0; 2 * MOST + 1]);
    let (like, there) = (&mut like[..length], &mut there[..length + 2 * reach as usize]);
    let first = base + middle - reach * rough;
    like.iter_mut().zip(0..).for_each(|(value, n)| *value = copy(base + n * rough));
    there.iter_mut().zip(0..).for_each(|(value, n)| *value = copy(first + n * rough));
    let near = there.windows(length).zip(-reach..).map(|(there, n)| (alike(like, there, n as f32 / reach as f32), n));
    let best = near.max_by(|a, b| a.0.total_cmp(&b.0)).map_or(0, |(_, n)| n * rough);

    // To the frame, round the best of those.
    like.iter_mut().zip(0..).for_each(|(value, n)| *value = mono(base + n * rough));
    let near = (best - rough..=best + rough).map(|off| {
        let there = &mut there[..length];
        there.iter_mut().zip(0..).for_each(|(value, n)| *value = mono(base + middle + off + n * rough));
        (alike(like, there, off as f32 / (reach * rough) as f32), off)
    });
    (middle + near.max_by(|a, b| a.0.total_cmp(&b.0)).map_or(0, |(_, off)| off)) as f64
}

/// How alike two stretches of sound are: at the most as much as the first is loud. `off` is how
/// far the second is from where it should be, as a share of the furthest it may be. That
/// counts against it, so that where there is nothing to choose by, the sound keeps its place.
fn alike(like: &[f32], there: &[f32], off: f32) -> f32 {
    let (mut both, mut own, mut loud) = (0.0, 1e-9, 0.0);
    for (a, b) in like.iter().zip(there) {
        both += a * b;
        own += b * b;
        loud += a * a;
    }
    both / f32::sqrt(own) - 0.2 * off * off * f32::sqrt(loud)
}
