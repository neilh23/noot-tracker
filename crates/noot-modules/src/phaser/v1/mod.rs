use noot_dsp::approach;
use noot_module_api::*;
use std::f32::consts::{PI, TAU};

pub const RATE: usize = 0;
pub const DEPTH: usize = 1;
pub const CENTRE: usize = 2;
pub const FEEDBACK: usize = 3;
pub const SPREAD: usize = 4;
pub const MIX: usize = 5;

/// How many stages the sound goes through. Each pair makes one notch.
const STAGES: usize = 4;
/// The sweep moves in steps of this many frames.
const STEP: usize = 8;

/// A copy of the sound with its waves shifted, by an amount that sweeps: mixed with the
/// sound, notches open in it and move up and down.
pub struct Phaser {
    rate: f32,
    /// What each stage of each side last took in and gave out.
    stages: [[(f32, f32); STAGES]; 2],
    /// What came out of the last stage of each side, to be fed back in.
    last: [f32; 2],
    /// Where the sweep is in its turn, from 0 to 1.
    phase: f32,
    mix: f32,
    glide: f32,
}

impl Module for Phaser {
    const DESCRIPTOR: Descriptor = Descriptor::new("noot.phaser", "Phaser")
        .inputs(&[Port::stereo("in")])
        .outputs(&[Port::stereo("out")])
        .params(&[
            Param::new("rate", "Hz", 0.02, 10.0, 0.4).exponential(),
            Param::new("depth", "octaves", 0.0, 4.0, 2.0),
            Param::new("centre", "Hz", 100.0, 5000.0, 800.0).exponential(),
            Param::new("feedback", "", 0.0, 0.95, 0.4),
            Param::new("spread", "", 0.0, 1.0, 0.0),
            Param::new("mix", "", 0.0, 1.0, 0.5),
        ]);
    const HELP: Help = Help::new(
        "A slow, swirling sweep: two notches are cut in the sound and move up and down together.",
        &[
            Str::new("How fast the notches sweep up and down."),
            Str::new("How far they sweep, in octaves."),
            Str::new("The middle of the sweep."),
            Str::new("How much of what comes out is fed back in, which makes the sweep ring."),
            Str::new("How far apart the two sides sweep: 0 is together, 1 is opposite ways."),
            Str::new("The balance of the sound and its shifted copy. The notches are deepest at a half."),
        ],
    );

    const LISTING: noot_module_api::Listing = noot_module_api::Listing::new(noot_module_api::group::MODULATION);

    fn new() -> Self {
        Self { rate: 0.0, stages: Default::default(), last: [0.0; 2], phase: 0.0, mix: -1.0, glide: 0.0 }
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.rate = sample_rate as f32;
        self.glide = approach(50.0, self.rate);
    }

    fn process(&mut self, p: &mut Process) {
        if self.mix < 0.0 {
            self.mix = p.params[MIX];
        }
        let (step, apart) = (p.params[RATE] / self.rate, p.params[SPREAD] * 0.5);
        let (input, output) = (p.inputs.port(0), p.outputs.port(0));
        for start in (0..p.frames).step_by(STEP) {
            let end = (start + STEP).min(p.frames);
            self.phase = (self.phase + step * (end - start) as f32).fract();
            for side in 0..2 {
                let swept = (TAU * (self.phase + side as f32 * apart)).sin();
                let hz = p.params[CENTRE] * 2f32.powf(p.params[DEPTH] * 0.5 * swept);
                let turn = (PI * hz.min(self.rate * 0.45) / self.rate).tan();
                let shift = (turn - 1.0) / (turn + 1.0);
                let mut mix = self.mix;
                for i in start..end {
                    mix += (p.params[MIX] - mix) * self.glide;
                    let dry = input[side * p.frames + i];
                    let mut x = dry + self.last[side] * p.params[FEEDBACK];
                    for (was_in, was_out) in self.stages[side].iter_mut() {
                        let y = shift * x + *was_in - shift * *was_out;
                        (*was_in, *was_out) = (x, y);
                        x = y;
                    }
                    self.last[side] = x;
                    output[side * p.frames + i] = dry + (x - dry) * mix;
                }
                if side == 1 {
                    self.mix = mix;
                }
            }
        }
    }
}
