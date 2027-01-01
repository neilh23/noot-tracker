use noot_dsp::{DelayLine, Oversampler, SoftClip, approach, db_to_gain};
use noot_module_api::*;
use std::f32::consts::TAU;

pub const DRIVE: usize = 0;
pub const HIGH_CUT: usize = 1;
pub const LEVEL: usize = 2;

/// How far the curve leans: one side of the wave is rounded off sooner than the other, as
/// a valve does it.
const LEAN: f32 = 0.35;
/// With the drive right up, what is below this does not go into the clipping, in Hz. It
/// is where the pedals this is after keep the bass out.
const LESS_BASS_HZ: f32 = 720.0;

struct Side {
    over: Oversampler,
    clip: SoftClip,
    /// The bass that is kept out of the clipping.
    bass: f32,
    /// That bass, held back for as long as the clipping takes, so that the two stay in step.
    kept: DelayLine,
    toned: f32,
    /// The steady push to one side that an uneven clip leaves, to be taken off.
    steady: f32,
}

impl Default for Side {
    fn default() -> Self {
        Self {
            over: Oversampler::new(),
            clip: SoftClip::default(),
            bass: 0.0,
            kept: DelayLine::new(Oversampler::LATE),
            toned: 0.0,
            steady: 0.0,
        }
    }
}

/// The soft, uneven clipping of a valve amplifier that is pushed hard. A quiet sound comes
/// through nearly clean and a loud one is driven, so it answers to how hard it is played.
pub struct Overdrive {
    rate: f32,
    sides: [Side; 2],
    drive: f32,
    level: f32,
    glide: f32,
}

impl Module for Overdrive {
    const DESCRIPTOR: Descriptor = Descriptor::new("noot.overdrive", "Overdrive")
        .inputs(&[Port::stereo("in")])
        .outputs(&[Port::stereo("out")])
        .params(&[
            Param::new("drive", "", 0.0, 1.0, 0.4),
            Param::new("high cut", "Hz", 500.0, 16_000.0, 4000.0).exponential(),
            Param::new("volume", "dB", -36.0, 6.0, -6.0),
        ]);
    const HELP: Help = Help::new(
        "The soft clipping of a valve amplifier pushed hard. A quiet sound stays nearly clean and a loud one is \
         driven, so it answers to how hard it is played. It adds none of the fizz that plain clipping does.",
        &[
            Str::new(
                "How hard the sound is pushed. Turned up, less of the bass is driven and the middle stands out, as \
                 with the overdrive pedals of guitarists.",
            ),
            Str::new("Takes the high end off what comes out."),
            Str::new("How loud what comes out is."),
        ],
    );

    const LISTING: noot_module_api::Listing = noot_module_api::Listing::new(noot_module_api::group::DRIVE);

    fn new() -> Self {
        Self { rate: 0.0, sides: Default::default(), drive: -1.0, level: 0.0, glide: 0.0 }
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.rate = sample_rate as f32;
        self.glide = approach(20.0, self.rate);
    }

    fn process(&mut self, p: &mut Process) {
        let level = db_to_gain(p.params[LEVEL]);
        if self.drive < 0.0 {
            // Nothing has been played yet, so there is nothing to glide from.
            (self.drive, self.level) = (p.params[DRIVE], level);
        }
        let keep = |hz: f32| 1.0 - (-TAU * hz / self.rate).exp();
        let (tone, steady) = (keep(p.params[HIGH_CUT]), keep(10.0));
        let (input, output) = (p.inputs.port(0), p.outputs.port(0));
        for i in 0..p.frames {
            self.drive += (p.params[DRIVE] - self.drive) * self.glide;
            self.level += (level - self.level) * self.glide;
            // From 3 dB to 40 dB, and from all of the bass to none of it below 720 Hz.
            let push = db_to_gain(3.0 + 37.0 * self.drive);
            let less_bass = keep(30.0 * (LESS_BASS_HZ / 30.0).powf(self.drive));
            for (side, at) in self.sides.iter_mut().zip([i, p.frames + i]) {
                side.bass += (input[at] - side.bass) * less_bass;
                let clip = &mut side.clip;
                let driven = side.over.next(input[at] - side.bass, |x| clip.next(x * push, LEAN));
                // The bass that was kept out goes round the clipping, as it was.
                let whole = driven + side.kept.tap(Oversampler::LATE);
                side.kept.write(side.bass);
                side.steady += (whole - side.steady) * steady;
                side.toned += (whole - side.steady - side.toned) * tone;
                output[at] = side.toned * self.level;
            }
        }
    }

    fn latency(&self) -> usize {
        Oversampler::LATE
    }
}
