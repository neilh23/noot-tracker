use noot_dsp::approach;
use noot_module_api::*;

pub const KIND: usize = 0;
pub const CUTOFF: usize = 1;
pub const RESONANCE: usize = 2;

/// In the order that `noot_dsp::Filter` gives its parts.
const KINDS: [Str; 3] = [Str::new("low pass"), Str::new("band pass"), Str::new("high pass")];
/// The cutoff moves towards where it is set in steps of this many frames.
const STEP: usize = 8;

/// Lets through what is below a frequency, around it, or above it.
pub struct Filter {
    rate: f32,
    sides: [noot_dsp::Filter; 2],
    /// The cutoff now. 0 until the first sound.
    cutoff: f32,
    glide: f32,
}

impl Module for Filter {
    const DESCRIPTOR: Descriptor = Descriptor::new("noot.filter", "Filter")
        .inputs(&[Port::stereo("in")])
        .outputs(&[Port::stereo("out")])
        .params(&[
            Param::switch("kind", &KINDS, 0),
            Param::new("cutoff", "Hz", 20.0, 20_000.0, 1000.0).exponential(),
            Param::new("resonance", "", 0.0, 1.0, 0.2),
        ]);
    const HELP: Help = Help::new(
        "Takes part of the sound away: the high end, the low end, or all but a band.",
        &[
            Str::new(
                "Low pass keeps what is below the cutoff, high pass what is above it, and band pass what is around it.",
            ),
            Str::new("Where the filter works."),
            Str::new("How much the filter rings at its cutoff."),
        ],
    );

    const LISTING: noot_module_api::Listing = noot_module_api::Listing::new(noot_module_api::group::EQ_AND_FILTER);

    fn new() -> Self {
        Self { rate: 0.0, sides: Default::default(), cutoff: 0.0, glide: 0.0 }
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.rate = sample_rate as f32;
        self.glide = approach(20.0, self.rate / STEP as f32);
    }

    fn process(&mut self, p: &mut Process) {
        let part = p.params[KIND].round() as usize;
        if self.cutoff == 0.0 {
            self.cutoff = p.params[CUTOFF];
        }
        let (input, output) = (p.inputs.port(0), p.outputs.port(0));
        for start in (0..p.frames).step_by(STEP) {
            self.cutoff += (p.params[CUTOFF] - self.cutoff) * self.glide;
            for (side, filter) in self.sides.iter_mut().enumerate() {
                filter.set(self.cutoff, p.params[RESONANCE], self.rate);
                for i in start..(start + STEP).min(p.frames) {
                    output[side * p.frames + i] = filter.next(input[side * p.frames + i])[part];
                }
            }
        }
    }
}
