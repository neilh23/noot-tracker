use noot_dsp::{Strongest, approach, db_to_gain};
use noot_module_api::*;

/// Follows the sound coming in, to move the parameters of other modules: how loud it is, or
/// how high its strongest tone is. Its output is not sound: it runs from 0 to 1, or from 0
/// down to -1 where it is set to inverse, and a control link reads it.
pub struct Follower {
    rate: f32,
    /// The sound times itself, levelled out over a moment.
    power: f32,
    tones: Strongest,
    /// Where the strongest tone was when it was last heard, from 0 to 1.
    tone: f32,
    out: f32,
}

pub const GAIN: usize = 0;
pub const ATTACK: usize = 1;
pub const RELEASE: usize = 2;
pub const READS: usize = 3;
pub const LOW: usize = 4;
pub const HIGH: usize = 5;
pub const INVERSE: usize = 6;

pub const PEAK: usize = 0;
pub const RMS: usize = 1;
pub const TONE: usize = 2;

/// How long a stretch of sound the RMS loudness is taken over, in ms.
const MOMENT_MS: f32 = 50.0;

impl Module for Follower {
    const DESCRIPTOR: Descriptor = Descriptor::new("noot.follower", "Follower")
        .inputs(&[Port::stereo("in")])
        .outputs(&[Port { name: Str::new("out"), channels: 1 }])
        .params(&[
            Param::new("gain", "dB", -24.0, 24.0, 0.0),
            Param::new("attack", "ms", 0.1, 500.0, 5.0).exponential(),
            Param::new("release", "ms", 1.0, 5000.0, 150.0).exponential(),
            Param::switch("reads", &[Str::new("peak"), Str::new("RMS"), Str::new("tone")], 0),
            Param::new("low", "Hz", 20.0, 20_000.0, 60.0).exponential(),
            Param::new("high", "Hz", 20.0, 20_000.0, 4000.0).exponential(),
            Param::switch("inverse", &[Str::new("off"), Str::new("on")], 0),
        ]);
    const HELP: Help = Help::new(
        "Follows the sound of another module: how loud it is, or how high it is. Link the module to its input, \
         then drag from its output to a knob: the knob goes up when the sound gets louder, or higher, and back \
         when it falls. Switch on inverse to push a knob down. The sound itself does not pass through. In a \
         pattern of its own, lines can be drawn for its settings: they follow the lines while the pattern plays.",
        &[
            Str::new("Turns the sound up or down before it is measured, for a quiet or a loud module."),
            Str::new("How quickly it goes up."),
            Str::new("How quickly it falls back."),
            Str::new(
                "What it reads. Peak: the tops of the wave, which is quick and follows every hit. RMS: how loud the \
                 sound is over a moment, which is steadier and closer to how loud it seems. Tone: how high the \
                 strongest tone of the sound is.",
            ),
            Str::new("For tone: the bottom of the range it listens in. A tone here gives nothing."),
            Str::new(
                "For tone: the top of the range. A tone here gives all the way up. What is outside the range is not heard.",
            ),
            Str::new("On turns it upside down: the sound moves the knob down from where it is set, and not up."),
        ],
    );

    const LISTING: noot_module_api::Listing = noot_module_api::Listing::new(noot_module_api::group::MODULATOR);
    const PARTS: &'static [Part] = &[Part::wave("level")];

    fn new() -> Self {
        Self { rate: 48_000.0, power: 0.0, tones: Strongest::new(48_000.0), tone: 0.0, out: 0.0 }
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.rate = sample_rate as f32;
        self.tones = Strongest::new(self.rate);
    }

    fn process(&mut self, p: &mut Process) {
        let gain = db_to_gain(p.params[GAIN]);
        let (attack, release) = (approach(p.params[ATTACK], self.rate), approach(p.params[RELEASE], self.rate));
        let (low, high) = (p.params[LOW], p.params[HIGH].max(p.params[LOW] * 1.01));
        let moment = approach(MOMENT_MS, self.rate);
        let reads = p.params[READS].round() as usize;
        let way = if p.params[INVERSE] >= 0.5 { -1.0 } else { 1.0 };
        let (input, output) = (p.inputs.port(0), p.outputs.port(0));
        for i in 0..p.frames {
            let (left, right) = (input[i] * gain, input[p.frames + i] * gain);
            let to = match reads {
                RMS => {
                    let power = (left * left + right * right) * 0.5;
                    self.power += (power - self.power) * moment;
                    self.power.max(0.0).sqrt()
                }
                TONE => {
                    // The last tone that was heard counts until there is another.
                    if self.tones.hear((left + right) * 0.5)
                        && let Some(hz) = self.tones.find(low, high)
                    {
                        self.tone = (hz / low).ln() / (high / low).ln();
                    }
                    self.tone
                }
                _ => left.abs().max(right.abs()),
            };
            self.out += (to - self.out) * if to > self.out { attack } else { release };
            output[i] = self.out.min(1.0) * way;
        }
    }
}
