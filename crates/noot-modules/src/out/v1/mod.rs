use noot_dsp::{approach, db_to_gain};
use noot_module_api::*;

/// The way out to the sound card: what comes in goes out, at the volume set.
pub struct Out {
    gain: f32,
    glide: f32,
}

pub const VOLUME: usize = 0;

impl Module for Out {
    const DESCRIPTOR: Descriptor = Descriptor::new("noot.out", "Sound card out")
        .inputs(&[Port::stereo("in")])
        .outputs(&[Port::stereo("out")])
        .params(&[Param::new("volume", "dB", -60.0, 6.0, 0.0)]);
    const HELP: Help = Help::new(
        "Sends what comes into it to the sound card. Every project has one.",
        &[Str::new("How loud the whole project is.")],
    );

    const LISTING: noot_module_api::Listing = noot_module_api::Listing::new(noot_module_api::group::OUTPUT);

    fn new() -> Self {
        Self { gain: 1.0, glide: 0.0 }
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.glide = approach(20.0, sample_rate as f32);
    }

    fn process(&mut self, p: &mut Process) {
        let target = db_to_gain(p.params[VOLUME]);
        let (input, output) = (p.inputs.port(0), p.outputs.port(0));
        for i in 0..p.frames {
            self.gain += (target - self.gain) * self.glide;
            output[i] = input[i] * self.gain;
            output[p.frames + i] = input[p.frames + i] * self.gain;
        }
    }
}
