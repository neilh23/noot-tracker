use noot_dsp::{approach, db_to_gain};
use noot_module_api::*;

pub const LEVEL: usize = 0;
pub const ATTACK: usize = 1;
pub const HOLD: usize = 2;
pub const RELEASE: usize = 3;
pub const RANGE: usize = 4;
pub const LISTEN: usize = 5;

/// The input that the gate can listen to in place of the sound it lets through.
pub const KEY: usize = 1;

/// At this range and below, a shut gate lets nothing through.
const SHUT_DB: f32 = -80.0;
const LISTENS_TO: [Str; 2] = [Str::new("in"), Str::new("key")];

/// Lets the sound through while it is louder than a level, and turns it down while it is
/// not. It can listen to another sound to decide: its key input.
pub struct Gate {
    rate: f32,
    /// How many more frames it stays open with nothing loud enough to listen to.
    stays: f32,
    gain: f32,
}

impl Module for Gate {
    const DESCRIPTOR: Descriptor = Descriptor::new("noot.gate", "Gate")
        .inputs(&[Port::stereo("in"), Port::stereo("key")])
        .outputs(&[Port::stereo("out")])
        .params(&[
            Param::new("threshold", "dB", -80.0, 0.0, -40.0),
            Param::new("attack", "ms", 0.1, 100.0, 1.0).exponential(),
            Param::new("hold", "ms", 1.0, 2000.0, 50.0).exponential(),
            Param::new("release", "ms", 1.0, 5000.0, 100.0).exponential(),
            Param::new("range", "dB", SHUT_DB, 0.0, SHUT_DB),
            Param::switch("listen to", &LISTENS_TO, 0),
        ]);
    const HELP: Help = Help::new(
        "Lets the sound through while it is loud enough and turns it down while it is not: to cut the noise \
         between notes, or to chop one sound in time with another. For that, link the other sound to the key \
         input (the small port on the left, marked KEY) and set it to listen to the key.",
        &[
            Str::new("How loud the sound that is listened to has to be for the gate to open."),
            Str::new("How quickly the gate opens."),
            Str::new("How long the gate stays open after the sound drops below the threshold."),
            Str::new("How quickly the gate shuts after that."),
            Str::new("How far the sound is turned down while the gate is shut. At the bottom, nothing gets through."),
            Str::new("In: the gate listens to the sound it lets through. Key: it listens to its key input."),
        ],
    );

    const LISTING: noot_module_api::Listing = noot_module_api::Listing::new(noot_module_api::group::DYNAMICS);

    fn new() -> Self {
        Self { rate: 48_000.0, stays: 0.0, gain: 0.0 }
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.rate = sample_rate as f32;
    }

    fn process(&mut self, p: &mut Process) {
        let level = 10f32.powf(p.params[LEVEL] / 20.0);
        let shut = if p.params[RANGE] <= SHUT_DB { 0.0 } else { db_to_gain(p.params[RANGE]) };
        let (attack, release) = (approach(p.params[ATTACK], self.rate), approach(p.params[RELEASE], self.rate));
        let hold = p.params[HOLD] * 0.001 * self.rate;
        let heard = p.inputs.port(if p.params[LISTEN] >= 0.5 { KEY } else { 0 });
        let (input, output) = (p.inputs.port(0), p.outputs.port(0));
        for i in 0..p.frames {
            let loud = heard[i].abs().max(heard[p.frames + i].abs());
            // A wave passes through nothing twice in every turn: the hold keeps the gate open across that.
            self.stays = if loud > level { hold } else { (self.stays - 1.0).max(0.0) };
            let to = if self.stays > 0.0 { 1.0 } else { shut };
            self.gain += (to - self.gain) * if to > self.gain { attack } else { release };
            // A gate that shuts all the way gets there, and does not creep towards it for ever.
            if self.gain < 1e-6 {
                self.gain = 0.0;
            }
            output[i] = input[i] * self.gain;
            output[p.frames + i] = input[p.frames + i] * self.gain;
        }
    }
}
