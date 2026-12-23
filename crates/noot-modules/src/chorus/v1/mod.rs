use noot_dsp::{DelayLine, approach};
use noot_module_api::*;
use std::f32::consts::TAU;

pub const RATE: usize = 0;
pub const DEPTH: usize = 1;
pub const DELAY: usize = 2;
pub const SPREAD: usize = 3;
pub const MIX: usize = 4;

/// The longest the sound is held back: the top of the delay and of the depth together.
const LONGEST_MS: f32 = 50.0;

/// A copy of the sound a little late, by a time that drifts back and forth: with the sound
/// itself it is like several players at once.
pub struct Chorus {
    rate: f32,
    lines: [DelayLine; 2],
    /// Where the drift is in its turn, from 0 to 1.
    phase: f32,
    /// How late the copy is at the middle of the drift, and how far the drift goes, in frames.
    /// 0 until the first sound.
    middle: f32,
    depth: f32,
    mix: f32,
    glide: f32,
}

impl Module for Chorus {
    const DESCRIPTOR: Descriptor = Descriptor::new("noot.chorus", "Chorus")
        .inputs(&[Port::stereo("in")])
        .outputs(&[Port::stereo("out")])
        .params(&[
            Param::new("rate", "Hz", 0.05, 10.0, 0.8).exponential(),
            Param::new("depth", "ms", 0.0, 10.0, 3.0),
            Param::new("delay", "ms", 5.0, 40.0, 15.0),
            Param::new("spread", "", 0.0, 1.0, 0.5),
            Param::new("mix", "", 0.0, 1.0, 0.5),
        ]);
    const HELP: Help = Help::new(
        "Thickens a sound: a copy of it is played a little late, by a time that drifts, so that its pitch wavers \
         against the sound itself.",
        &[
            Str::new("How fast the copy drifts back and forth."),
            Str::new("How far it drifts: more wavers the pitch more."),
            Str::new("How late the copy is at the middle of its drift."),
            Str::new("How far apart the two sides drift: 0 is together, 1 is opposite ways. More is wider."),
            Str::new("The balance of the sound and its copy: 0 is only the sound, 1 only the copy."),
        ],
    );

    const LISTING: noot_module_api::Listing = noot_module_api::Listing::new(noot_module_api::group::MODULATION);

    fn new() -> Self {
        Self { rate: 0.0, lines: Default::default(), phase: 0.0, middle: 0.0, depth: 0.0, mix: 0.0, glide: 0.0 }
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.rate = sample_rate as f32;
        let room = (LONGEST_MS * 0.001 * self.rate) as usize + 4;
        self.lines = [DelayLine::new(room), DelayLine::new(room)];
        self.glide = approach(50.0, self.rate);
    }

    fn process(&mut self, p: &mut Process) {
        // Multiplied first, so that a whole number of milliseconds is a whole number of frames.
        let frames_of = |ms: f32| ms * self.rate / 1000.0;
        let (middle, depth) = (frames_of(p.params[DELAY]), frames_of(p.params[DEPTH]));
        if self.middle == 0.0 {
            (self.middle, self.depth, self.mix) = (middle, depth, p.params[MIX]);
        }
        let (step, apart) = (p.params[RATE] / self.rate, p.params[SPREAD] * 0.5);
        let (input, output) = (p.inputs.port(0), p.outputs.port(0));
        for i in 0..p.frames {
            self.middle += (middle - self.middle) * self.glide;
            self.depth += (depth - self.depth) * self.glide;
            self.mix += (p.params[MIX] - self.mix) * self.glide;
            self.phase = (self.phase + step).fract();
            for side in 0..2 {
                let dry = input[side * p.frames + i];
                let drift = (TAU * (self.phase + side as f32 * apart)).sin();
                let copy = self.lines[side].read((self.middle + self.depth * drift).max(1.0));
                self.lines[side].write(dry);
                output[side * p.frames + i] = dry + (copy - dry) * self.mix;
            }
        }
    }
}
