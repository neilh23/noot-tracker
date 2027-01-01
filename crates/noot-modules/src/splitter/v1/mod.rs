use noot_dsp::{approach, db_to_gain};
use noot_module_api::*;

/// How many copies of the sound it puts out.
pub const OUTPUTS: usize = 4;
/// The level of the first output: those of the others follow it.
pub const VOLUME_1: usize = 0;

/// Puts one sound out four times, each copy at its own level.
pub struct Splitter {
    /// How loud each output is now. Not numbers until the first sound.
    now: [f32; OUTPUTS],
    glide: f32,
}

impl Module for Splitter {
    const DESCRIPTOR: Descriptor = Descriptor::new("noot.splitter", "Splitter")
        .inputs(&[Port::stereo("in")])
        .outputs(&[Port::stereo("out 1"), Port::stereo("out 2"), Port::stereo("out 3"), Port::stereo("out 4")])
        .params(&[
            Param::new("volume 1", "dB", -60.0, 6.0, 0.0),
            Param::new("volume 2", "dB", -60.0, 6.0, 0.0),
            Param::new("volume 3", "dB", -60.0, 6.0, 0.0),
            Param::new("volume 4", "dB", -60.0, 6.0, 0.0),
        ]);
    const HELP: Help = Help::new(
        "Puts one sound out four times, each copy at its own level. Drag a link from one of its four outputs.",
        &[
            Str::new("How loud the sound leaves output 1. All the way down it is silent."),
            Str::new("How loud the sound leaves output 2. All the way down it is silent."),
            Str::new("How loud the sound leaves output 3. All the way down it is silent."),
            Str::new("How loud the sound leaves output 4. All the way down it is silent."),
        ],
    );

    const LISTING: noot_module_api::Listing = noot_module_api::Listing::new(noot_module_api::group::UTILITY);

    fn new() -> Self {
        Self { now: [f32::NAN; OUTPUTS], glide: 0.0 }
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.glide = approach(20.0, sample_rate as f32);
    }

    fn process(&mut self, p: &mut Process) {
        let gain = |db: f32| if db <= -60.0 { 0.0 } else { db_to_gain(db) };
        if self.now[0].is_nan() {
            self.now = std::array::from_fn(|port| gain(p.params[port]));
        }
        let input = p.inputs.port(0);
        for port in 0..OUTPUTS {
            let (to, output) = (gain(p.params[port]), p.outputs.port(port));
            for i in 0..p.frames {
                self.now[port] += (to - self.now[port]) * self.glide;
                // A level that is all the way down gets there, and does not creep towards it for ever.
                if to == 0.0 && self.now[port] < 1e-6 {
                    self.now[port] = 0.0;
                }
                output[i] = input[i] * self.now[port];
                output[p.frames + i] = input[p.frames + i] * self.now[port];
            }
        }
    }
}
