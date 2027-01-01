use noot_dsp::{approach, db_to_gain};
use noot_module_api::*;

/// How many sounds it mixes.
pub const INPUTS: usize = 4;
/// The level of the first input: those of the others follow it.
pub const VOLUME_1: usize = 0;
pub const VOLUME: usize = INPUTS;

/// Mixes four sounds into one, each at its own level.
pub struct Mixer {
    /// How loud each input and the mix are now. Not numbers until the first sound.
    now: [f32; INPUTS + 1],
    glide: f32,
}

impl Module for Mixer {
    const DESCRIPTOR: Descriptor = Descriptor::new("noot.mixer", "Mixer")
        .inputs(&[Port::stereo("in 1"), Port::stereo("in 2"), Port::stereo("in 3"), Port::stereo("in 4")])
        .outputs(&[Port::stereo("out")])
        .params(&[
            Param::new("volume 1", "dB", -60.0, 6.0, 0.0),
            Param::new("volume 2", "dB", -60.0, 6.0, 0.0),
            Param::new("volume 3", "dB", -60.0, 6.0, 0.0),
            Param::new("volume 4", "dB", -60.0, 6.0, 0.0),
            Param::new("volume", "dB", -60.0, 6.0, 0.0),
        ]);
    const HELP: Help = Help::new(
        "Mixes up to four sounds into one, each at its own level. Drop a link on one of its four inputs.",
        &[
            Str::new("How loud the sound at input 1 is in the mix. All the way down it is silent."),
            Str::new("How loud the sound at input 2 is in the mix. All the way down it is silent."),
            Str::new("How loud the sound at input 3 is in the mix. All the way down it is silent."),
            Str::new("How loud the sound at input 4 is in the mix. All the way down it is silent."),
            Str::new("How loud the mix is."),
        ],
    );

    const LISTING: noot_module_api::Listing = noot_module_api::Listing::new(noot_module_api::group::UTILITY);

    fn new() -> Self {
        Self { now: [f32::NAN; INPUTS + 1], glide: 0.0 }
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.glide = approach(20.0, sample_rate as f32);
    }

    fn process(&mut self, p: &mut Process) {
        let gain = |db: f32| if db <= -60.0 { 0.0 } else { db_to_gain(db) };
        let gains: [f32; INPUTS + 1] = std::array::from_fn(|i| gain(p.params[i]));
        if self.now[0].is_nan() {
            self.now = gains;
        }
        let output = p.outputs.port(0);
        for i in 0..p.frames {
            for (now, gain) in self.now.iter_mut().zip(gains) {
                *now += (gain - *now) * self.glide;
                // A level that is all the way down gets there, and does not creep towards it for ever.
                if gain == 0.0 && *now < 1e-6 {
                    *now = 0.0;
                }
            }
            let (mut left, mut right) = (0.0, 0.0);
            for (input, level) in self.now[..INPUTS].iter().enumerate() {
                let sound = p.inputs.port(input);
                left += sound[i] * level;
                right += sound[p.frames + i] * level;
            }
            output[i] = left * self.now[VOLUME];
            output[p.frames + i] = right * self.now[VOLUME];
        }
    }
}
