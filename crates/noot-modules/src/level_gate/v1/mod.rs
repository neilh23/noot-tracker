use noot_dsp::{approach, db_to_gain};
use noot_module_api::*;

/// On while the sound coming in is louder than a set level, and off while it is not, to move
/// the parameters of other modules. Its output is not sound: it is 0 for off and 1 for on.
pub struct LevelGate {
    rate: f32,
    /// How many more frames it stays on with nothing loud enough coming in.
    stays: f32,
    out: f32,
}

pub const LEVEL: usize = 0;
pub const HOLD: usize = 1;
pub const SMOOTH: usize = 2;

impl Module for LevelGate {
    const DESCRIPTOR: Descriptor = Descriptor::new("noot.level_gate", "Level gate")
        .inputs(&[Port::stereo("in")])
        .outputs(&[Port { name: Str::new("out"), channels: 1 }])
        .params(&[
            Param::new("threshold", "dB", -60.0, 0.0, -30.0),
            Param::new("hold", "ms", 1.0, 2000.0, 50.0).exponential(),
            Param::new("smooth", "ms", 0.1, 500.0, 5.0).exponential(),
        ]);
    const HELP: Help = Help::new(
        "On while another module is louder than a set level, and off while it is not. Link the module to its \
         input, then drag from its output to a knob: the knob goes to the far end of its link while the gate is \
         on. The sound itself does not pass through. In a pattern \
         of its own, lines can be drawn for its settings: they follow the lines while the pattern plays.",
        &[
            Str::new("How loud the sound has to be for the gate to be on."),
            Str::new("How long the gate stays on after the sound drops below the threshold."),
            Str::new("How long it takes to go from off to on and back, so that what it moves does not click."),
        ],
    );

    const LISTING: noot_module_api::Listing = noot_module_api::Listing::new(noot_module_api::group::MODULATOR);
    const PARTS: &'static [Part] = &[Part::wave("gate")];

    fn new() -> Self {
        Self { rate: 48_000.0, stays: 0.0, out: 0.0 }
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.rate = sample_rate as f32;
    }

    fn process(&mut self, p: &mut Process) {
        let level = db_to_gain(p.params[LEVEL]);
        let (hold, fade) = (p.params[HOLD] * 0.001 * self.rate, approach(p.params[SMOOTH], self.rate));
        let (input, output) = (p.inputs.port(0), p.outputs.port(0));
        for i in 0..p.frames {
            let loud = input[i].abs().max(input[p.frames + i].abs());
            // A wave passes through nothing twice in every turn: the hold keeps the gate on across that.
            self.stays = if loud > level { hold } else { (self.stays - 1.0).max(0.0) };
            let to = if self.stays > 0.0 { 1.0 } else { 0.0 };
            self.out += (to - self.out) * fade;
            output[i] = self.out;
        }
    }
}
