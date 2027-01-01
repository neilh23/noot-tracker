use noot_dsp::{BAND, Filter, approach, db_to_gain, semitones};
use noot_module_api::*;

pub const FREQUENCY: usize = 0;
pub const WIDTH: usize = 1;
pub const DEPTH: usize = 2;
pub const NOTCHES: usize = 3;
pub const SPREAD: usize = 4;
pub const MIX: usize = 5;

/// The most notches.
const MOST: usize = 8;
/// The settings glide, and the filters are set again, once in this many frames.
const STEP: usize = 16;
/// A notch whose frequency is above this share of the sample rate is left out.
const TOP: f32 = 0.45;

/// Takes a narrow band out of a sound and leaves the rest: a hum, a ringing tone, or a
/// hole that a modulator moves through the sound. It can have more notches, at the
/// overtones of the first.
pub struct Notch {
    rate: f32,
    /// The notches of the left side and of the right.
    filters: [[Filter; MOST]; 2],
    /// The frequency, the width, the share that is cut, the spread and the mix now. The
    /// frequency is 0 until the first sound.
    frequency: f32,
    width: f32,
    cut: f32,
    spread: f32,
    mix: f32,
    glide: f32,
    /// How many frames are left until the filters are set again.
    left: usize,
    /// The frequency of the first notch of each side.
    first: [f32; 2],
}

impl Module for Notch {
    const DESCRIPTOR: Descriptor = Descriptor::new("noot.notch", "Notch filter")
        .inputs(&[Port::stereo("in")])
        .outputs(&[Port::stereo("out")])
        .params(&[
            Param::new("frequency", "Hz", 20.0, 20_000.0, 1000.0).exponential(),
            Param::new("width", "octaves", 0.02, 4.0, 0.5).exponential(),
            Param::new("depth", "dB", 0.0, 60.0, 60.0),
            Param::new("notches", "", 1.0, MOST as f32, 1.0),
            Param::new("spread", "semitones", -24.0, 24.0, 0.0),
            Param::new("mix", "", 0.0, 1.0, 1.0),
        ]);
    const HELP: Help = Help::new(
        "Takes a narrow band out of the sound and leaves the rest as it was. Use it to take out a hum or a tone \
         that rings, or link a modulator to its frequency: the hole then moves through the sound.",
        &[
            Str::new("The frequency that is taken out."),
            Str::new("How wide the notch is: at half this far to each side of the frequency, the sound is 3 dB down."),
            Str::new("How much the notch takes off at its frequency. At 0 it takes off nothing."),
            Str::new(
                "How many notches there are. The second is at twice the frequency, the third at three times, and so \
                 on: the overtones of a hum. Each is as wide in Hz as the first.",
            ),
            Str::new("How far the notches of the right side are above those of the left, or below them."),
            Str::new("The balance of the sound as it came in and the sound with the notches: 1 is only the notches."),
        ],
    );

    const LISTING: noot_module_api::Listing = noot_module_api::Listing::new(noot_module_api::group::EQ_AND_FILTER);

    fn new() -> Self {
        Self {
            rate: 0.0,
            filters: Default::default(),
            frequency: 0.0,
            width: 0.0,
            cut: 0.0,
            spread: 0.0,
            mix: 0.0,
            glide: 0.0,
            left: 0,
            first: [0.0; 2],
        }
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.rate = sample_rate as f32;
        self.glide = approach(20.0 / STEP as f32, self.rate);
    }

    fn process(&mut self, p: &mut Process) {
        // The share of what is at the frequency that the notch takes off.
        let cut = 1.0 - db_to_gain(-p.params[DEPTH]);
        if self.frequency == 0.0 {
            // Nothing has been played yet, so there is nothing to glide from.
            (self.frequency, self.width, self.cut) = (p.params[FREQUENCY], p.params[WIDTH], cut);
            (self.spread, self.mix) = (p.params[SPREAD], p.params[MIX]);
        }
        let notches = (p.params[NOTCHES].round() as usize).clamp(1, MOST);
        let (input, output) = (p.inputs.port(0), p.outputs.port(0));
        for i in 0..p.frames {
            if self.left == 0 {
                self.left = STEP;
                // The frequency glides by the same share each time, so that a sweep is even to the ear.
                self.frequency *= (p.params[FREQUENCY] / self.frequency).powf(self.glide);
                self.width += (p.params[WIDTH] - self.width) * self.glide;
                self.cut += (cut - self.cut) * self.glide;
                self.spread += (p.params[SPREAD] - self.spread) * self.glide;
                self.mix += (p.params[MIX] - self.mix) * self.glide;
                self.first = [self.frequency, self.frequency * semitones(self.spread)];
                for (filters, first) in self.filters.iter_mut().zip(self.first) {
                    // How wide the first notch is, in Hz.
                    let wide = first * 2.0 * (std::f32::consts::LN_2 / 2.0 * self.width).sinh();
                    for (times, filter) in filters.iter_mut().enumerate() {
                        filter.narrow(first * (times + 1) as f32, wide, self.rate);
                    }
                }
            }
            self.left -= 1;
            for ((filters, at), first) in self.filters.iter_mut().zip([i, p.frames + i]).zip(self.first) {
                let mut sound = input[at];
                for (times, filter) in filters.iter_mut().enumerate().take(notches) {
                    if first * (times + 1) as f32 <= TOP * self.rate {
                        sound -= filter.next(sound)[BAND] * self.cut;
                    }
                }
                output[at] = input[at] + (sound - input[at]) * self.mix;
            }
        }
    }
}
