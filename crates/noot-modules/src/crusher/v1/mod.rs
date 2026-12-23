use noot_dsp::approach;
use noot_module_api::*;

pub const BITS: usize = 0;
pub const RATE: usize = 1;
pub const MIX: usize = 2;

/// Makes a sound rough and digital: it is kept to a few steps of loudness, and held still
/// for a few frames at a time, as an early sampler would.
pub struct Crusher {
    rate: f32,
    /// What each side is held at, and how far on the time for the next reading is: at 1 it
    /// is taken.
    held: [f32; 2],
    due: f32,
    mix: f32,
    glide: f32,
}

impl Module for Crusher {
    const DESCRIPTOR: Descriptor = Descriptor::new("noot.crusher", "Bit crusher")
        .inputs(&[Port::stereo("in")])
        .outputs(&[Port::stereo("out")])
        .params(&[
            Param::new("bits", "", 1.0, 16.0, 8.0),
            Param::new("rate", "Hz", 200.0, 48_000.0, 48_000.0).exponential(),
            Param::new("mix", "", 0.0, 1.0, 1.0),
        ]);
    const HELP: Help = Help::new(
        "Makes a sound rough and digital, like an early sampler or a games console.",
        &[
            Str::new("How many bits each reading of the sound has. Fewer is rougher and noisier."),
            Str::new("How many readings of the sound are taken in a second. Fewer is duller, with a metallic ring."),
            Str::new("The balance of the sound and the crushed sound: 0 is only the sound."),
        ],
    );

    const LISTING: noot_module_api::Listing = noot_module_api::Listing::new(noot_module_api::group::DRIVE);

    fn new() -> Self {
        Self { rate: 0.0, held: [0.0; 2], due: 1.0, mix: -1.0, glide: 0.0 }
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.rate = sample_rate as f32;
        self.glide = approach(20.0, self.rate);
    }

    fn process(&mut self, p: &mut Process) {
        if self.mix < 0.0 {
            self.mix = p.params[MIX];
        }
        // The steps of loudness on each side of silence.
        let steps = 2f32.powf(p.params[BITS] - 1.0);
        let every = (p.params[RATE] / self.rate).min(1.0);
        let (input, output) = (p.inputs.port(0), p.outputs.port(0));
        for i in 0..p.frames {
            self.mix += (p.params[MIX] - self.mix) * self.glide;
            let dry = [input[i], input[p.frames + i]];
            self.due += every;
            if self.due >= 1.0 {
                self.due -= 1.0;
                self.held = dry.map(|x| (x * steps).round() / steps);
            }
            // Written so that all of one is exactly that one.
            for side in 0..2 {
                output[side * p.frames + i] = dry[side] * (1.0 - self.mix) + self.held[side] * self.mix;
            }
        }
    }
}
