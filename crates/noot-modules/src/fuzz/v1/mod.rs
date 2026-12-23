use noot_dsp::{Oversampler, SoftClip, approach, db_to_gain};
use noot_module_api::*;
use std::f32::consts::TAU;

pub const SUSTAIN: usize = 0;
pub const TONE: usize = 1;
pub const VOLUME: usize = 2;

/// Below this the dark side of the tone lets the sound through, in Hz.
const DARK_HZ: f32 = 400.0;
/// Above this the bright side of the tone lets the sound through. What lies between the
/// two is turned down by both: the scoop in the middle.
const BRIGHT_HZ: f32 = 1850.0;
/// What the sound loses between the two stages that clip it, as the capacitors of such a
/// pedal take it off.
const BETWEEN_HZ: f32 = 12_000.0;

#[derive(Default)]
struct Side {
    over: Oversampler,
    stages: [SoftClip; 2],
    between: f32,
    dark: f32,
    bright: f32,
}

/// A thick fuzz that holds a note up as it dies away: two stages that clip, one after the
/// other, and then a tone control with the middle scooped out.
pub struct Fuzz {
    rate: f32,
    sides: [Side; 2],
    push: f32,
    tone: f32,
    volume: f32,
    glide: f32,
}

impl Module for Fuzz {
    const DESCRIPTOR: Descriptor =
        Descriptor::new("noot.fuzz", "Fuzz").inputs(&[Port::stereo("in")]).outputs(&[Port::stereo("out")]).params(&[
            Param::new("sustain", "", 0.0, 1.0, 0.6),
            Param::new("tone", "", 0.0, 1.0, 0.5),
            Param::new("volume", "dB", -36.0, 6.0, -9.0),
        ]);
    const HELP: Help = Help::new(
        "A thick fuzz that holds a note up as it dies away, after the fuzz pedals of guitarists. It adds none of \
         the fizz that plain clipping does.",
        &[
            Str::new("How hard the sound is pushed. More gives a thicker fuzz and a note that holds for longer."),
            Str::new(
                "From dark at the bottom to bright at the top. In the middle, the middle of the sound is scooped out.",
            ),
            Str::new("How loud what comes out is."),
        ],
    );

    const LISTING: noot_module_api::Listing = noot_module_api::Listing::new(noot_module_api::group::DRIVE);

    fn new() -> Self {
        Self { rate: 0.0, sides: Default::default(), push: 0.0, tone: 0.5, volume: 0.0, glide: 0.0 }
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.rate = sample_rate as f32;
        self.glide = approach(20.0, self.rate);
    }

    fn process(&mut self, p: &mut Process) {
        // Each of the two stages pushes the sound by this much: from 5 dB to 29 dB.
        let push = db_to_gain(5.0 + 24.0 * p.params[SUSTAIN]);
        let volume = db_to_gain(p.params[VOLUME]);
        if self.push == 0.0 {
            // Nothing has been played yet, so there is nothing to glide from.
            (self.push, self.tone, self.volume) = (push, p.params[TONE], volume);
        }
        let keep = |hz: f32, rate: f32| 1.0 - (-TAU * hz / rate).exp();
        let between = keep(BETWEEN_HZ, self.rate * noot_dsp::TIMES as f32);
        let (dark, bright) = (keep(DARK_HZ, self.rate), keep(BRIGHT_HZ, self.rate));
        let (input, output) = (p.inputs.port(0), p.outputs.port(0));
        for i in 0..p.frames {
            self.push += (push - self.push) * self.glide;
            self.tone += (p.params[TONE] - self.tone) * self.glide;
            self.volume += (volume - self.volume) * self.glide;
            for (side, at) in self.sides.iter_mut().zip([i, p.frames + i]) {
                let (push, [first, second], held) = (self.push, &mut side.stages, &mut side.between);
                let fuzzed = side.over.next(input[at], |x| {
                    *held += (first.next(x * push, 0.0) - *held) * between;
                    second.next(*held * push, 0.0)
                });
                side.dark += (fuzzed - side.dark) * dark;
                side.bright += (fuzzed - side.bright) * bright;
                let toned = side.dark * (1.0 - self.tone) + (fuzzed - side.bright) * self.tone;
                output[at] = toned * self.volume;
            }
        }
    }

    fn latency(&self) -> usize {
        Oversampler::LATE
    }
}
