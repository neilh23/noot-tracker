//! An example of an effect of your own: a tremolo. See docs/WRITING_A_MODULE.md.

use noot_module_api::*;

// The settings, in the order they are listed below. A project keeps them by these numbers.
pub const RATE: usize = 0;
pub const DEPTH: usize = 1;

pub struct Tremolo {
    sample_rate: f32,
    /// How far round it is, from 0 to 1.
    turn: f32,
}

impl Module for Tremolo {
    // The id is what a project remembers the module by. It never changes, and is like no other.
    const DESCRIPTOR: Descriptor = Descriptor::new("example.tremolo", "Tremolo")
        .inputs(&[Port::stereo("in")])
        .outputs(&[Port::stereo("out")])
        .params(&[Param::new("rate", "Hz", 0.1, 20.0, 5.0).exponential(), Param::new("depth", "", 0.0, 1.0, 0.5)]);
    const HELP: Help = Help::new(
        "Turns a sound up and down, over and over.",
        &[Str::new("How many times a second."), Str::new("How far down it goes. All the way up, it goes silent.")],
    );
    const LISTING: Listing = Listing::new(group::MODULATION);

    fn new() -> Self {
        Self { sample_rate: 48_000.0, turn: 0.0 }
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.sample_rate = sample_rate as f32;
    }

    // The audio thread runs this. It must not wait for anything, nor ask for memory.
    fn process(&mut self, p: &mut Process) {
        let (input, output) = (p.inputs.port(0), p.outputs.port(0));
        for i in 0..p.frames {
            let down = 0.5 - 0.5 * (self.turn * std::f32::consts::TAU).cos();
            let gain = 1.0 - down * p.params[DEPTH];
            // All of the left side comes first, and then all of the right.
            output[i] = input[i] * gain;
            output[p.frames + i] = input[p.frames + i] * gain;
            self.turn = (self.turn + p.params[RATE] / self.sample_rate).fract();
        }
    }
}

noot_module_api::export!(Tremolo);
