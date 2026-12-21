use noot_dsp::{Shifter, approach, semitones};
use noot_module_api::*;

pub const SEMITONES: usize = 0;
pub const CENTS: usize = 1;
pub const MIX: usize = 2;

/// The stretch of sound that is played back at the new pitch, over and over, in ms.
const STRETCH_MS: f32 = 50.0;

/// Moves the pitch of what comes in, as it comes in.
pub struct Pitch {
    rate: f32,
    sides: [Shifter; 2],
    /// How far the pitch is moved now, in semitones. It slides to where it is set.
    moved: f32,
    mix: f32,
    started: bool,
    glide: f32,
}

impl Module for Pitch {
    const DESCRIPTOR: Descriptor = Descriptor::new("noot.pitch", "Pitch shifter")
        .inputs(&[Port::stereo("in")])
        .outputs(&[Port::stereo("out")])
        .params(&[
            Param::new("semitones", "semitones", -24.0, 24.0, 0.0),
            Param::new("cents", "cents", -100.0, 100.0, 0.0),
            Param::new("mix", "", 0.0, 1.0, 1.0),
        ]);
    const HELP: Help = Help::new(
        "Moves the pitch of the sound up or down, by as much as two octaves. The amount can be swept while the \
         sound plays. With the mix part of the way down, the moved sound sits beside the sound as it came in, \
         as a harmony.",
        &[
            Str::new("How far the pitch is moved, in semitones. 12 is an octave up."),
            Str::new("Moves the pitch a little further, in hundredths of a semitone."),
            Str::new("The balance of the sound as it came in and the moved sound: 1 is only the moved sound."),
        ],
    );

    const LISTING: noot_module_api::Listing = noot_module_api::Listing::new(noot_module_api::group::MODULATION);

    fn new() -> Self {
        Self { rate: 0.0, sides: Default::default(), moved: 0.0, mix: 0.0, started: false, glide: 0.0 }
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.rate = sample_rate as f32;
        let stretch = (STRETCH_MS * 0.001 * self.rate) as usize;
        self.sides = [Shifter::new(stretch), Shifter::new(stretch)];
        self.glide = approach(20.0, self.rate);
    }

    fn process(&mut self, p: &mut Process) {
        let moved = p.params[SEMITONES] + p.params[CENTS] / 100.0;
        if !self.started {
            // Nothing has been played yet, so there is nothing to slide from.
            (self.moved, self.mix, self.started) = (moved, p.params[MIX], true);
        }
        let (input, output) = (p.inputs.port(0), p.outputs.port(0));
        for i in 0..p.frames {
            self.moved += (moved - self.moved) * self.glide;
            self.mix += (p.params[MIX] - self.mix) * self.glide;
            // A setting that has all but arrived is taken as there, so that no pitch is left over.
            let ratio = if (moved - self.moved).abs() < 1e-3 { semitones(moved) } else { semitones(self.moved) };
            for (side, at) in self.sides.iter_mut().zip([i, p.frames + i]) {
                let shifted = side.next(input[at], ratio);
                output[at] = input[at] + (shifted - input[at]) * self.mix;
            }
        }
    }
}
