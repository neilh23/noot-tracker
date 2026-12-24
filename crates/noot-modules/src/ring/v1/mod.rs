use noot_dsp::{Osc, Wave, approach};
use noot_module_api::*;

pub const FREQUENCY: usize = 0;
pub const NOTE: usize = 1;
pub const MIX: usize = 2;
pub const SET_BY: usize = 3;
pub const WAVE: usize = 4;
pub const CARRIER_FROM: usize = 5;

/// The input for a carrier that comes from another module.
pub const CARRIER: usize = 1;

const SET_BYS: [Str; 2] = [Str::new("Hz"), Str::new("note")];
const WAVES: [Str; 3] = [Str::new("sine"), Str::new("triangle"), Str::new("square")];
const CARRIERS: [Str; 2] = [Str::new("wave"), Str::new("input")];

/// Multiplies the sound by a second wave, the carrier. A fast carrier gives the tones of
/// bells and of metal, and a slow one a tremolo.
pub struct Ring {
    rate: f32,
    wave: Osc,
    /// How much of the carrier is the input and not the wave: it fades from one to the other.
    from_input: f32,
    mix: f32,
    glide: f32,
}

impl Module for Ring {
    const DESCRIPTOR: Descriptor = Descriptor::new("noot.ring", "Ring modulator")
        .inputs(&[Port::stereo("in"), Port::stereo("carrier")])
        .outputs(&[Port::stereo("out")])
        .params(&[
            Param::new("frequency", "Hz", 0.1, 5000.0, 440.0).exponential(),
            Param::new("note", "note", 0.0, 127.0, 69.0),
            Param::new("mix", "", 0.0, 1.0, 1.0),
            Param::switch("set by", &SET_BYS, 0),
            Param::switch("wave", &WAVES, 0),
            Param::switch("carrier", &CARRIERS, 0),
        ]);
    const HELP: Help = Help::new(
        "Multiplies the sound by a second wave, the carrier. A fast carrier gives the tones of bells and of \
         metal, and a slow one makes a tremolo. The carrier is a wave inside the module, or the sound that is \
         linked to the carrier input (the small port on the left, marked CARRIER).",
        &[
            Str::new("How fast the wave inside goes round, when it is set by Hz."),
            Str::new("The note the wave inside plays, when it is set by note."),
            Str::new("The balance of the sound as it came in and the sound as it is multiplied: 1 is only the second."),
            Str::new("Whether the wave inside is set in Hz or as a note."),
            Str::new("The shape of the wave inside."),
            Str::new("Wave: the carrier is the wave inside. Input: it is the sound at the carrier input."),
        ],
    );

    const LISTING: noot_module_api::Listing = noot_module_api::Listing::new(noot_module_api::group::MODULATION);

    fn new() -> Self {
        Self { rate: 0.0, wave: Osc::default(), from_input: -1.0, mix: 0.0, glide: 0.0 }
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.rate = sample_rate as f32;
        self.glide = approach(20.0, self.rate);
    }

    fn process(&mut self, p: &mut Process) {
        let by_note = p.params[SET_BY] >= 0.5;
        let hz = if by_note { 440.0 * noot_dsp::semitones(p.params[NOTE].round() - 69.0) } else { p.params[FREQUENCY] };
        let wave = [Wave::Sine, Wave::Triangle, Wave::Square][(p.params[WAVE].round() as usize).min(2)];
        let from_input = if p.params[CARRIER_FROM] >= 0.5 { 1.0 } else { 0.0 };
        if self.from_input < 0.0 {
            // Nothing has been played yet, so there is nothing to glide from.
            (self.from_input, self.mix) = (from_input, p.params[MIX]);
        }
        let (input, carrier, output) = (p.inputs.port(0), p.inputs.port(CARRIER), p.outputs.port(0));
        for i in 0..p.frames {
            self.from_input += (from_input - self.from_input) * self.glide;
            self.mix += (p.params[MIX] - self.mix) * self.glide;
            let inside = self.wave.next(wave, hz / self.rate);
            for at in [i, p.frames + i] {
                let by = inside + (carrier[at] - inside) * self.from_input;
                output[at] = input[at] + (input[at] * by - input[at]) * self.mix;
            }
        }
    }
}
