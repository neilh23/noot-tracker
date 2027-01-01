use noot_dsp::{DelayLine, Oversampler, approach, db_to_gain};
use noot_module_api::*;
use std::f32::consts::{FRAC_PI_2, TAU};

/// How much louder the drive makes the sound at the top of its knob.
pub const FULL_DRIVE_DB: f32 = 48.0;

pub const DRIVE: usize = 0;
pub const KIND: usize = 1;
pub const SHAPE: usize = 2;
pub const BIAS: usize = 3;
pub const HIGH_CUT: usize = 4;
pub const MIX: usize = 5;
pub const VOLUME: usize = 6;

/// The positions of "type".
pub const SOFT: usize = 0;
pub const FOLD: usize = 1;
pub const RECTIFY: usize = 2;
pub const HARMONIC: usize = 3;
pub const DEAD_ZONE: usize = 4;
const KINDS: [Str; 5] =
    [Str::new("soft"), Str::new("fold"), Str::new("rectify"), Str::new("harmonic"), Str::new("dead zone")];

/// The curve of each type: what comes out for a sound that stands at `x`. The ceiling is
/// at 1. `shape` is the thing that belongs to the type, from 0 to 1.
fn bend(kind: usize, shape: f32, x: f32) -> f32 {
    match kind {
        // Leans towards the ceiling. The bend is round at 0, and all but a flat cut at 1.
        SOFT => {
            let sharp = 2f32.powf(4.0 * shape);
            x / (1.0 + x.abs().powf(sharp)).powf(1.0 / sharp)
        }
        // Turns back from the ceiling, and again from the floor. The turns are sharp at 0
        // and round at 1.
        FOLD => {
            let sharp = 1.0 - 4.0 * (((x + 1.0) / 4.0).rem_euclid(1.0) - 0.5).abs();
            sharp + ((x * FRAC_PI_2).sin() - sharp) * shape
        }
        // The lower half of the wave is left at 0, taken away half way, and turned up at 1.
        RECTIFY => (if x < 0.0 { x * (1.0 - 2.0 * shape) } else { x }).tanh(),
        // A full-level tone comes out as one of its overtones, from the second at 0 to the
        // eighth at 1 (a Chebyshev polynomial).
        HARMONIC => {
            let x = x.clamp(-1.0, 1.0);
            let (mut before, mut now) = (1.0, x);
            for _ in 1..2 + (shape * 6.0).round() as usize {
                (before, now) = (now, 2.0 * x * now - before);
            }
            now
        }
        // Nothing comes through around silence: the zone is as wide as the shape says.
        _ => {
            let zone = 0.9 * shape;
            (x.signum() * (x.abs() - zone).max(0.0) / (1.0 - zone)).clamp(-1.0, 1.0)
        }
    }
}

struct Side {
    over: Oversampler,
    /// The sound as it came in, held back for as long as the bending takes.
    dry: DelayLine,
    /// The steady push to one side that an uneven curve leaves, to be taken off.
    steady: f32,
    dull: f32,
}

impl Default for Side {
    fn default() -> Self {
        Self { over: Oversampler::new(), dry: DelayLine::new(Oversampler::LATE), steady: 0.0, dull: 0.0 }
    }
}

/// Bends the wave of a sound along a curve, which adds overtones. It has five curves.
pub struct Waveshaper {
    rate: f32,
    sides: [Side; 2],
    /// The drive, the shape, the bias, the mix and the volume now. The drive is 0 until
    /// the first sound.
    drive: f32,
    shape: f32,
    bias: f32,
    mix: f32,
    volume: f32,
    glide: f32,
}

impl Module for Waveshaper {
    const DESCRIPTOR: Descriptor = Descriptor::new("noot.waveshaper", "Waveshaper")
        .inputs(&[Port::stereo("in")])
        .outputs(&[Port::stereo("out")])
        .params(&[
            Param::new("drive", "", 0.0, 1.0, 0.25),
            Param::switch("type", &KINDS, SOFT),
            Param::new("shape", "", 0.0, 1.0, 0.5),
            Param::new("bias", "", -1.0, 1.0, 0.0),
            Param::new("high cut", "Hz", 200.0, 20_000.0, 20_000.0).exponential(),
            Param::new("mix", "", 0.0, 1.0, 1.0),
            Param::new("volume", "dB", -36.0, 6.0, -6.0),
        ]);
    const HELP: Help = Help::new(
        "Bends the wave of a sound along a curve, which adds overtones to it. The type is the curve. The louder \
         the sound and the higher the drive, the more of the curve the sound reaches, so most types change a loud \
         sound more than a quiet one.",
        &[
            Str::new("How hard the sound is pushed into the curve: from not at all to 48 dB louder."),
            Str::new(
                "The curve. Soft leans towards a ceiling. Fold turns back from the ceiling. Rectify takes the lower \
                 half of the wave away or turns it up. Harmonic turns a full-level tone into one of its overtones. \
                 Dead zone lets nothing through that is quiet.",
            ),
            Str::new(
                "The thing that belongs to the type. Soft: how sharp the bend is, up to a flat cut. Fold: how round \
                 the turns are. Rectify: half way the lower half is gone, and right up it is turned up, which \
                 sounds an octave higher. Harmonic: which overtone, from the second to the eighth. Dead zone: how \
                 wide the zone is.",
            ),
            Str::new(
                "Moves the sound up or down the curve, so that the two halves of the wave are bent unevenly. That \
                 adds the even overtones, which most curves do not give by themselves.",
            ),
            Str::new("Takes the high end off what comes out."),
            Str::new("The balance of the clean sound and the bent one: 1 is only the bent one."),
            Str::new("How loud the bent sound is. Drive makes it louder: this brings it back."),
        ],
    );

    const LISTING: noot_module_api::Listing = noot_module_api::Listing::new(noot_module_api::group::DRIVE);

    fn new() -> Self {
        Self {
            rate: 0.0,
            sides: Default::default(),
            drive: 0.0,
            shape: 0.0,
            bias: 0.0,
            mix: 0.0,
            volume: 0.0,
            glide: 0.0,
        }
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.rate = sample_rate as f32;
        self.glide = approach(20.0, self.rate);
    }

    fn process(&mut self, p: &mut Process) {
        let (drive, volume) = (db_to_gain(FULL_DRIVE_DB * p.params[DRIVE]), db_to_gain(p.params[VOLUME]));
        if self.drive == 0.0 {
            // Nothing has been played yet, so there is nothing to glide from.
            (self.drive, self.volume, self.mix) = (drive, volume, p.params[MIX]);
            (self.shape, self.bias) = (p.params[SHAPE], p.params[BIAS]);
        }
        let kind = p.params[KIND].round() as usize;
        let keep = |hz: f32| 1.0 - (-TAU * hz / self.rate).exp();
        let (high_cut, steady) = (keep(p.params[HIGH_CUT]), keep(10.0));
        let (input, output) = (p.inputs.port(0), p.outputs.port(0));
        for i in 0..p.frames {
            self.drive += (drive - self.drive) * self.glide;
            self.volume += (volume - self.volume) * self.glide;
            self.mix += (p.params[MIX] - self.mix) * self.glide;
            self.shape += (p.params[SHAPE] - self.shape) * self.glide;
            self.bias += (p.params[BIAS] - self.bias) * self.glide;
            let (drive, shape, bias) = (self.drive, self.shape, self.bias);
            // Where the curve puts silence. It is taken off, so that silence stays silence.
            let rest = bend(kind, shape, bias);
            for (side, at) in self.sides.iter_mut().zip([i, p.frames + i]) {
                let bent = side.over.next(input[at], |x| bend(kind, shape, x * drive + bias) - rest);
                side.steady += (bent - side.steady) * steady;
                side.dull += (bent - side.steady - side.dull) * high_cut;
                let dry = side.dry.tap(Oversampler::LATE);
                side.dry.write(input[at]);
                output[at] = dry + (side.dull * self.volume - dry) * self.mix;
            }
        }
    }

    fn latency(&self) -> usize {
        Oversampler::LATE
    }
}
