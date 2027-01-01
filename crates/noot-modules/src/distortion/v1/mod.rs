use noot_dsp::{approach, db_to_gain};
use noot_module_api::*;
use std::f32::consts::TAU;

/// How much louder the drive makes the sound at the top of its knob.
pub const FULL_DRIVE_DB: f32 = 48.0;

pub const DRIVE: usize = 0;
pub const KIND: usize = 1;
pub const HIGH_CUT: usize = 2;
pub const VOLUME: usize = 3;
pub const MIX: usize = 4;

const KINDS: [Str; 3] = [Str::new("soft"), Str::new("hard"), Str::new("fold")];

/// Pushes the sound against a ceiling, which flattens its peaks and adds overtones.
pub struct Distortion {
    rate: f32,
    /// Each side's sound with its top taken off. A gentle filter, so that it never swings
    /// past the ceiling.
    dull: [f32; 2],
    drive: f32,
    volume: f32,
    mix: f32,
    glide: f32,
}

/// What each kind does to a sound that has been pushed up to `x`. None lets it past 1.
fn bend(kind: usize, x: f32) -> f32 {
    match kind {
        // Rounds the peaks off.
        0 => x.tanh(),
        // Cuts them flat.
        1 => x.clamp(-1.0, 1.0),
        // Turns them back on themselves.
        _ => 1.0 - 4.0 * (((x + 1.0) / 4.0).rem_euclid(1.0) - 0.5).abs(),
    }
}

impl Module for Distortion {
    const DESCRIPTOR: Descriptor = Descriptor::new("noot.distortion", "Distortion")
        .inputs(&[Port::stereo("in")])
        .outputs(&[Port::stereo("out")])
        .params(&[
            Param::new("drive", "", 0.0, 1.0, 0.25),
            Param::switch("type", &KINDS, 0),
            Param::new("high cut", "Hz", 200.0, 20_000.0, 20_000.0).exponential(),
            Param::new("volume", "dB", -36.0, 6.0, -6.0),
            Param::new("mix", "", 0.0, 1.0, 1.0),
        ]);
    const HELP: Help = Help::new(
        "Pushes the sound into a shape that clips it, for grit and for edge.",
        &[
            Str::new("How hard the sound is pushed into the shape: from not at all to 48 dB louder."),
            Str::new("Soft rounds the peaks off, hard cuts them flat, and fold bends them back on themselves."),
            Str::new("Takes the high end off what comes out."),
            Str::new("How loud what comes out is. Drive makes it louder: this brings it back."),
            Str::new("The balance of the clean sound and the driven one: 1 is only the driven one."),
        ],
    );

    const LISTING: noot_module_api::Listing = noot_module_api::Listing::new(noot_module_api::group::DRIVE);

    fn new() -> Self {
        Self { rate: 0.0, dull: [0.0; 2], drive: 1.0, volume: 1.0, mix: 1.0, glide: 0.0 }
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.rate = sample_rate as f32;
        self.glide = approach(20.0, self.rate);
    }

    fn process(&mut self, p: &mut Process) {
        let (drive, volume) = (db_to_gain(FULL_DRIVE_DB * p.params[DRIVE]), db_to_gain(p.params[VOLUME]));
        let kind = p.params[KIND].round() as usize;
        let keep = 1.0 - (-TAU * p.params[HIGH_CUT] / self.rate).exp();
        let (input, output) = (p.inputs.port(0), p.outputs.port(0));
        for i in 0..p.frames {
            self.drive += (drive - self.drive) * self.glide;
            self.volume += (volume - self.volume) * self.glide;
            self.mix += (p.params[MIX] - self.mix) * self.glide;
            for side in 0..2 {
                let dry = input[side * p.frames + i];
                self.dull[side] += (bend(kind, dry * self.drive) - self.dull[side]) * keep;
                output[side * p.frames + i] = dry + (self.dull[side] * self.volume - dry) * self.mix;
            }
        }
    }
}
