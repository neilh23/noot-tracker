use noot_dsp::approach;
use noot_module_api::*;

pub const THRESHOLD: usize = 0;
pub const RATIO: usize = 1;
pub const ATTACK: usize = 2;
pub const RELEASE: usize = 3;
pub const KNEE: usize = 4;
pub const GAIN: usize = 5;
pub const LISTEN: usize = 6;

/// The input that the compressor can listen to in place of the sound it turns down.
pub const KEY: usize = 1;

const LISTENS_TO: [Str; 2] = [Str::new("in"), Str::new("key")];

/// Turns the loud parts down, so that the whole can be turned up. It can listen to another
/// sound to decide: its key input.
pub struct Compressor {
    rate: f32,
    /// How far the sound is turned down now, in dB.
    down: f32,
}

/// How far a sound that is `over` the threshold (in dB) should be turned down, in dB. Within
/// the knee the turning down comes in gradually.
pub(crate) fn turn_down(over: f32, ratio: f32, knee: f32) -> f32 {
    let slope = 1.0 - 1.0 / ratio;
    if 2.0 * over <= -knee {
        0.0
    } else if 2.0 * over >= knee {
        over * slope
    } else {
        slope * (over + knee / 2.0).powi(2) / (2.0 * knee)
    }
}

impl Module for Compressor {
    const DESCRIPTOR: Descriptor = Descriptor::new("noot.compressor", "Compressor")
        .inputs(&[Port::stereo("in"), Port::stereo("key")])
        .outputs(&[Port::stereo("out")])
        .params(&[
            Param::new("threshold", "dB", -60.0, 0.0, -18.0),
            Param::new("ratio", "to 1", 1.0, 20.0, 4.0).exponential(),
            Param::new("attack", "ms", 0.1, 200.0, 10.0).exponential(),
            Param::new("release", "ms", 5.0, 2000.0, 150.0).exponential(),
            Param::new("knee", "dB", 0.0, 24.0, 6.0),
            Param::new("gain", "dB", 0.0, 24.0, 0.0),
            Param::switch("listen to", &LISTENS_TO, 0),
        ]);
    const HELP: Help = Help::new(
        "Turns the loud parts down, so that the level is more even. To have one sound duck under another, such \
         as a bass under a kick drum, link the other sound to the key input (the small port on the left, marked KEY). Then set the compressor to listen to the key.",
        &[
            Str::new("The level above which the sound is turned down."),
            Str::new("How much it is turned down: at 4 to 1, 4 dB over the threshold comes out as 1 dB over."),
            Str::new("How quickly it turns the sound down when it gets loud."),
            Str::new("How quickly it lets go when the sound gets quiet again."),
            Str::new("How gradually it starts to work around the threshold. 0 is all at once."),
            Str::new("Makes the whole sound louder afterwards, to make up for what was turned down."),
            Str::new("In: it is the sound itself that turns it down. Key: it is the sound at the key input."),
        ],
    );

    const LISTING: noot_module_api::Listing = noot_module_api::Listing::new(noot_module_api::group::DYNAMICS);
    const PARTS: &'static [Part] = &[Part::meter("turned down", "dB", 24.0)];

    fn new() -> Self {
        Self { rate: 0.0, down: 0.0 }
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.rate = sample_rate as f32;
    }

    fn process(&mut self, p: &mut Process) {
        let (attack, release) = (approach(p.params[ATTACK], self.rate), approach(p.params[RELEASE], self.rate));
        let heard = p.inputs.port(if p.params[LISTEN] >= 0.5 { KEY } else { 0 });
        let (input, output) = (p.inputs.port(0), p.outputs.port(0));
        let mut most = 0f32;
        for i in 0..p.frames {
            // Both sides are turned down together, by the louder of the two, so that the
            // sound does not lean to one side.
            let (left, right) = (input[i], input[p.frames + i]);
            let level = 20.0 * heard[i].abs().max(heard[p.frames + i].abs()).max(1e-6).log10();
            let wanted = turn_down(level - p.params[THRESHOLD], p.params[RATIO], p.params[KNEE]);
            self.down += (wanted - self.down) * if wanted > self.down { attack } else { release };
            most = most.max(self.down);
            let gain = 10f32.powf((p.params[GAIN] - self.down) / 20.0);
            (output[i], output[p.frames + i]) = (left * gain, right * gain);
        }
        // The meter reads the most the sound was turned down in this chunk.
        if let Some(meter) = p.meters.first_mut() {
            *meter = most;
        }
    }
}
