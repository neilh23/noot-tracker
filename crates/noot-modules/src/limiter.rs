use noot_dsp::{DelayLine, approach, db_to_gain};
use noot_module_api::*;

pub const CEILING: usize = 0;
pub const RELEASE: usize = 1;

/// How far it looks ahead, in milliseconds. Its output is this late.
pub const AHEAD_MS: f32 = 5.0;

/// Holds the sound under a ceiling. It looks a few milliseconds ahead, so that it has
/// already turned the sound down when a peak arrives, and the peak keeps its shape.
pub struct Limiter {
    rate: f32,
    /// How many frames it looks ahead.
    ahead: usize,
    left: DelayLine,
    right: DelayLine,
    /// The gain the sound coming in asks for: taken up at once, let go of slowly.
    eased: f32,
    lowest: Lowest,
    /// The lowest gain asked for, over each of the last `ahead + 1` frames, and their sum.
    /// The gain used is their average, which has always reached what a peak asked for by
    /// the time the peak comes out.
    recent: Box<[f32]>,
    at: usize,
    sum: f32,
}

/// The lowest of the last so many values, for each new value in turn.
struct Lowest {
    /// The values that could still come to be the lowest, oldest first, each with the
    /// number of its turn. A value is dropped when a later one is as low, because it can
    /// never be the lowest again.
    kept: Box<[(u64, f32)]>,
    first: usize,
    len: usize,
    turn: u64,
}

impl Lowest {
    #[allow(clippy::disallowed_macros)]
    fn over(values: usize) -> Self {
        Self { kept: vec![(0, 1.0); values].into(), first: 0, len: 0, turn: 0 }
    }

    fn next(&mut self, value: f32) -> f32 {
        let size = self.kept.len();
        while self.len > 0 && self.kept[(self.first + self.len - 1) % size].1 >= value {
            self.len -= 1;
        }
        if self.len > 0 && self.kept[self.first].0 + size as u64 <= self.turn {
            (self.first, self.len) = ((self.first + 1) % size, self.len - 1);
        }
        self.kept[(self.first + self.len) % size] = (self.turn, value);
        (self.len, self.turn) = (self.len + 1, self.turn + 1);
        self.kept[self.first].1
    }
}

impl Module for Limiter {
    const DESCRIPTOR: Descriptor = Descriptor::new("noot.limiter", "Limiter")
        .inputs(&[Port::stereo("in")])
        .outputs(&[Port::stereo("out")])
        .params(&[
            Param::new("ceiling", "dB", -24.0, 0.0, -1.0),
            Param::new("release", "ms", 10.0, 1000.0, 100.0).exponential(),
        ]);
    const HELP: Help = Help::new(
        "Keeps the sound under a ceiling, whatever comes in. It looks ahead to do that cleanly, so what comes out is a little late, and the program lines the other paths up with it.",
        &[Str::new("The level nothing gets above."), Str::new("How quickly it lets go after a peak.")],
    );

    const LISTING: noot_module_api::Listing = noot_module_api::Listing::new(noot_module_api::group::DYNAMICS);

    fn new() -> Self {
        Self {
            rate: 0.0,
            ahead: 0,
            left: DelayLine::default(),
            right: DelayLine::default(),
            eased: 1.0,
            lowest: Lowest::over(1),
            recent: Box::default(),
            at: 0,
            sum: 0.0,
        }
    }

    #[allow(clippy::disallowed_macros)]
    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.rate = sample_rate as f32;
        self.ahead = (AHEAD_MS * self.rate / 1000.0).round() as usize;
        (self.left, self.right) = (DelayLine::new(self.ahead + 2), DelayLine::new(self.ahead + 2));
        self.lowest = Lowest::over(self.ahead + 1);
        self.recent = vec![1.0; self.ahead + 1].into();
        self.sum = self.recent.len() as f32;
    }

    fn process(&mut self, p: &mut Process) {
        let (ceiling, release) = (db_to_gain(p.params[CEILING]), approach(p.params[RELEASE], self.rate));
        let (input, output) = (p.inputs.port(0), p.outputs.port(0));
        for i in 0..p.frames {
            // Both sides are turned down together, by the louder of the two.
            let (left, right) = (input[i], input[p.frames + i]);
            let loud = left.abs().max(right.abs());
            let asked = if loud > ceiling { ceiling / loud } else { 1.0 };
            self.eased = asked.min(self.eased + (1.0 - self.eased) * release);
            let held = self.lowest.next(self.eased);
            self.sum += held - self.recent[self.at];
            self.recent[self.at] = held;
            self.at += 1;
            if self.at == self.recent.len() {
                // Added up afresh each time round, so that small errors do not build up.
                (self.at, self.sum) = (0, self.recent.iter().sum());
            }
            let gain = (self.sum / self.recent.len() as f32).min(1.0);
            self.left.write(left);
            self.right.write(right);
            let late = |line: &DelayLine| (line.tap(self.ahead + 1) * gain).clamp(-ceiling, ceiling);
            (output[i], output[p.frames + i]) = (late(&self.left), late(&self.right));
        }
    }

    fn latency(&self) -> usize {
        self.ahead
    }
}
