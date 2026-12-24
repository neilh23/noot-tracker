//! A compressor that cuts the sound into low, middle and high, and turns each down by itself.

use crate::compressor::turn_down;
use noot_dsp::{BAND, HIGH, LOW, approach};
use noot_module_api::*;

pub const LOW_SPLIT: usize = 0;
pub const HIGH_SPLIT: usize = 1;
pub const ATTACK: usize = 2;
pub const KNEE: usize = 3;
/// The first setting of the low band. The settings of the middle and the high band follow,
/// each in the same order.
pub const BANDS: usize = 4;
/// The settings of a band, counted from its first.
pub const THRESHOLD: usize = 0;
pub const RATIO: usize = 1;
pub const RELEASE: usize = 2;
pub const GAIN: usize = 3;
/// How many settings a band has.
pub const OF_A_BAND: usize = 4;

/// The resonance at which the filter of `noot_dsp` lets the same of every frequency through
/// when the two halves of a split are added up again: 2 - 1.9 of it is the root of 2.
const FLAT: f32 = (2.0 - std::f32::consts::SQRT_2) / 1.9;
/// How many frames go by between two steps of a split that is being moved.
const STEP: usize = 16;

/// Cuts a sound in two at a frequency, steeply: 24 dB an octave on each side.
#[derive(Clone, Copy, Default)]
struct Split([noot_dsp::Filter; 3]);

impl Split {
    fn set(&mut self, hz: f32, rate: f32) {
        self.0.iter_mut().for_each(|filter| filter.set(hz, FLAT, rate));
    }

    /// What is below and what is above.
    fn next(&mut self, x: f32) -> [f32; 2] {
        let parts = self.0[0].next(x);
        [self.0[1].next(parts[LOW])[LOW], self.0[2].next(parts[HIGH])[HIGH]]
    }
}

/// One side of the sound.
#[derive(Clone, Copy, Default)]
struct Side {
    low: Split,
    high: Split,
    /// Turns the low band as far as the second split turns the other two, so that the three
    /// add up to the sound that came in.
    in_step: noot_dsp::Filter,
}

impl Side {
    fn next(&mut self, x: f32) -> [f32; 3] {
        let [low, rest] = self.low.next(x);
        let [middle, high] = self.high.next(rest);
        [low - 2.0 * self.in_step.next(low)[BAND], middle, high]
    }
}

pub struct Multiband {
    rate: f32,
    sides: [Side; 2],
    /// Where the splits are now. 0 until the first sound.
    splits: [f32; 2],
    /// How far each band is turned down now, in dB.
    down: [f32; 3],
}

impl Multiband {
    fn set_splits(&mut self, splits: [f32; 2]) {
        self.splits = splits;
        for side in &mut self.sides {
            side.low.set(splits[0], self.rate);
            side.high.set(splits[1], self.rate);
            side.in_step.set(splits[1], FLAT, self.rate);
        }
    }
}

impl Module for Multiband {
    const DESCRIPTOR: Descriptor = Descriptor::new("noot.multiband", "Multi-band compressor")
        .inputs(&[Port::stereo("in")])
        .outputs(&[Port::stereo("out")])
        .params(&[
            Param::new("low split", "Hz", 40.0, 1000.0, 200.0).exponential(),
            Param::new("high split", "Hz", 1000.0, 16_000.0, 3000.0).exponential(),
            Param::new("attack", "ms", 0.1, 200.0, 10.0).exponential(),
            Param::new("knee", "dB", 0.0, 24.0, 6.0),
            Param::new("low threshold", "dB", -60.0, 0.0, -18.0),
            Param::new("low ratio", "to 1", 1.0, 20.0, 3.0).exponential(),
            Param::new("low release", "ms", 5.0, 2000.0, 250.0).exponential(),
            Param::new("low gain", "dB", -24.0, 24.0, 0.0),
            Param::new("mid threshold", "dB", -60.0, 0.0, -18.0),
            Param::new("mid ratio", "to 1", 1.0, 20.0, 3.0).exponential(),
            Param::new("mid release", "ms", 5.0, 2000.0, 150.0).exponential(),
            Param::new("mid gain", "dB", -24.0, 24.0, 0.0),
            Param::new("high threshold", "dB", -60.0, 0.0, -18.0),
            Param::new("high ratio", "to 1", 1.0, 20.0, 3.0).exponential(),
            Param::new("high release", "ms", 5.0, 2000.0, 80.0).exponential(),
            Param::new("high gain", "dB", -24.0, 24.0, 0.0),
        ]);
    const HELP: Help = Help::new(
        "Cuts the sound into low, middle and high, and turns the loud parts of each down by itself. So a loud \
         kick drum does not pull the cymbals down with it. It is mostly used on a whole mix, or on a whole kit. \
         With the ratio of a band at 1 that band is left alone, and its gain makes it louder or quieter.",
        &[
            Str::new("Where the low band ends and the middle one starts."),
            Str::new("Where the middle band ends and the high one starts."),
            Str::new("How quickly every band is turned down when it gets loud."),
            Str::new("How gradually every band starts to be turned down around its threshold. 0 is all at once."),
            Str::new("The level above which the low band is turned down."),
            Str::new(
                "How much the low band is turned down: at 4 to 1, 4 dB over the threshold comes out as 1 dB over.",
            ),
            Str::new("How quickly the low band is let go when it gets quiet again."),
            Str::new("Makes the low band louder or quieter afterwards."),
            Str::new("The level above which the middle band is turned down."),
            Str::new("How much the middle band is turned down."),
            Str::new("How quickly the middle band is let go when it gets quiet again."),
            Str::new("Makes the middle band louder or quieter afterwards."),
            Str::new("The level above which the high band is turned down."),
            Str::new("How much the high band is turned down."),
            Str::new("How quickly the high band is let go when it gets quiet again."),
            Str::new("Makes the high band louder or quieter afterwards."),
        ],
    );
    const LISTING: Listing = Listing::new(group::DYNAMICS);
    // The knobs of each band are under its meter.
    const PARTS: &'static [Part] = &[
        Part::meter("low turned down", "dB", 24.0),
        Part::group("low turned down", &[4, 5, 6, 7]),
        Part::meter("mid turned down", "dB", 24.0),
        Part::group("mid turned down", &[8, 9, 10, 11]),
        Part::meter("high turned down", "dB", 24.0),
        Part::group("high turned down", &[12, 13, 14, 15]),
    ];

    fn new() -> Self {
        Self { rate: 0.0, sides: Default::default(), splits: [0.0; 2], down: [0.0; 3] }
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.rate = sample_rate as f32;
    }

    fn process(&mut self, p: &mut Process) {
        let wanted = [p.params[LOW_SPLIT], p.params[HIGH_SPLIT]];
        if self.splits[0] == 0.0 {
            self.set_splits(wanted);
        }
        let of = |band: usize, param: usize| p.params[BANDS + band * OF_A_BAND + param];
        let attack = approach(p.params[ATTACK], self.rate);
        let release: [f32; 3] = std::array::from_fn(|band| approach(of(band, RELEASE), self.rate));
        // A split that is moved gets there in about a fiftieth of a second.
        let glide = approach(20.0, self.rate / STEP as f32);
        let (input, output) = (p.inputs.port(0), p.outputs.port(0));
        let mut most = [0f32; 3];
        for i in 0..p.frames {
            if i % STEP == 0 && self.splits != wanted {
                let step = |band: usize| {
                    let left = wanted[band] - self.splits[band];
                    if left.abs() < 0.01 { wanted[band] } else { self.splits[band] + left * glide }
                };
                self.set_splits([step(0), step(1)]);
            }
            let left = self.sides[0].next(input[i]);
            let right = self.sides[1].next(input[p.frames + i]);
            let mut out = [0.0; 2];
            for band in 0..3 {
                // Both sides are turned down together, by the louder of the two.
                let level = 20.0 * left[band].abs().max(right[band].abs()).max(1e-6).log10();
                let wanted = turn_down(level - of(band, THRESHOLD), of(band, RATIO), p.params[KNEE]);
                let down = &mut self.down[band];
                *down += (wanted - *down) * if wanted > *down { attack } else { release[band] };
                most[band] = most[band].max(*down);
                let gain = 10f32.powf((of(band, GAIN) - *down) / 20.0);
                out = [out[0] + left[band] * gain, out[1] + right[band] * gain];
            }
            [output[i], output[p.frames + i]] = out;
        }
        // Each meter reads the most its band was turned down in this chunk.
        for (meter, most) in p.meters.iter_mut().zip(most) {
            *meter = most;
        }
    }
}
