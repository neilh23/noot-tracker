use noot_dsp::{DelayLine, approach};
use noot_module_api::*;
use std::f32::consts::TAU;

pub const RATE: usize = 0;
pub const DEPTH: usize = 1;
pub const DELAY: usize = 2;
pub const FEEDBACK: usize = 3;
pub const SPREAD: usize = 4;
pub const MIX: usize = 5;

const LONGEST_MS: f32 = 10.0;

/// A copy of the sound a very short time late, by a time that sweeps: the two cancel at a
/// row of pitches that moves up and down, the sound of a jet passing.
pub struct Flanger {
    rate: f32,
    lines: [DelayLine; 2],
    /// Where the sweep is in its turn, from 0 to 1.
    phase: f32,
    /// The longest the copy is late, in frames. 0 until the first sound.
    longest: f32,
    mix: f32,
    glide: f32,
}

impl Module for Flanger {
    const DESCRIPTOR: Descriptor = Descriptor::new("noot.flanger", "Flanger")
        .inputs(&[Port::stereo("in")])
        .outputs(&[Port::stereo("out")])
        .params(&[
            Param::new("rate", "Hz", 0.02, 10.0, 0.25).exponential(),
            Param::new("depth", "", 0.0, 1.0, 0.8),
            Param::new("delay", "ms", 0.2, LONGEST_MS, 2.5).exponential(),
            Param::new("feedback", "", -0.95, 0.95, 0.5),
            Param::new("spread", "", 0.0, 1.0, 0.0),
            Param::new("mix", "", 0.0, 1.0, 0.5),
        ]);
    const HELP: Help = Help::new(
        "A sweeping, hollow sound like a jet passing: a copy of the sound a very short time late is mixed with \
         it, and the time sweeps.",
        &[
            Str::new("How fast the sweep goes back and forth."),
            Str::new("How far the sweep goes: at 1, from the delay time down to nothing."),
            Str::new("The longest the copy is late. Longer is a lower, deeper sweep."),
            Str::new("How much of the copy is fed back in, which sharpens the sweep. Below 0 it is hollower."),
            Str::new("How far apart the two sides sweep: 0 is together, 1 is opposite ways."),
            Str::new("The balance of the sound and its copy. The sweep is deepest at a half."),
        ],
    );

    const LISTING: noot_module_api::Listing = noot_module_api::Listing::new(noot_module_api::group::MODULATION);

    fn new() -> Self {
        Self { rate: 0.0, lines: Default::default(), phase: 0.0, longest: 0.0, mix: 0.0, glide: 0.0 }
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.rate = sample_rate as f32;
        let room = (LONGEST_MS * 0.001 * self.rate) as usize + 4;
        self.lines = [DelayLine::new(room), DelayLine::new(room)];
        self.glide = approach(50.0, self.rate);
    }

    fn process(&mut self, p: &mut Process) {
        // Multiplied first, so that a whole number of milliseconds is a whole number of frames.
        let longest = p.params[DELAY] * self.rate / 1000.0;
        if self.longest == 0.0 {
            (self.longest, self.mix) = (longest, p.params[MIX]);
        }
        let (step, apart) = (p.params[RATE] / self.rate, p.params[SPREAD] * 0.5);
        let (input, output) = (p.inputs.port(0), p.outputs.port(0));
        for i in 0..p.frames {
            self.longest += (longest - self.longest) * self.glide;
            self.mix += (p.params[MIX] - self.mix) * self.glide;
            self.phase = (self.phase + step).fract();
            for side in 0..2 {
                let dry = input[side * p.frames + i];
                // From 0 at the top of the sweep to 1 at the bottom.
                let swept = 0.5 - 0.5 * (TAU * (self.phase + side as f32 * apart)).cos();
                let copy = self.lines[side].read((self.longest * (1.0 - p.params[DEPTH] * swept)).max(1.0));
                self.lines[side].write(dry + copy * p.params[FEEDBACK]);
                output[side * p.frames + i] = dry + (copy - dry) * self.mix;
            }
        }
    }
}
