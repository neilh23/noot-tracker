use noot_dsp::{approach, db_to_gain};
use noot_module_api::*;

pub const GAIN: usize = 0;
pub const SIDES: usize = 1;

const CHOICES: [Str; 4] = [Str::new("Both"), Str::new("Left"), Str::new("Right"), Str::new("Mixed")];

/// The way in from the sound card: a microphone, a guitar, anything that is plugged in.
pub struct SoundIn {
    /// How much of the left and of the right side of the sound card each side is given, on
    /// its way to what is set. None until the first chunk.
    now: Option<[[f32; 2]; 2]>,
    glide: f32,
}

impl Module for SoundIn {
    const DESCRIPTOR: Descriptor = Descriptor::new("noot.in", "Sound card in")
        .outputs(&[Port::stereo("out")])
        .params(&[Param::new("gain", "dB", -60.0, 36.0, 0.0), Param::switch("sides", &CHOICES, 0)]);
    const HELP: Help = Help::new(
        "Puts out what comes in from the sound card: a microphone, a guitar or a drum machine. The input is chosen \
on the settings page, and is off until you choose one. To hear it, link it to an effect or to the sound card out. \
Use headphones with a microphone: a loudspeaker would feed back into it. To record without hearing it, mute the \
module: it is recorded all the same.",
        &[
            Str::new("How much louder or quieter the sound is made as it comes in."),
            Str::new(
                "Which side of the sound card is used. Left or right is for one microphone or guitar, plugged into \
one side: it is put in the middle. Mixed puts both sides in the middle.",
            ),
        ],
    );
    const LISTING: Listing = Listing::new(group::SOURCE);

    fn new() -> Self {
        Self { now: None, glide: 0.0 }
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.glide = approach(10.0, sample_rate as f32);
    }

    fn process(&mut self, p: &mut Process) {
        let frames = p.frames;
        let gain = db_to_gain(p.params[GAIN]);
        let sides = match p.params[SIDES] as usize {
            1 => [[1.0, 0.0]; 2],
            2 => [[0.0, 1.0]; 2],
            3 => [[0.5, 0.5]; 2],
            _ => [[1.0, 0.0], [0.0, 1.0]],
        };
        let target = sides.map(|side| side.map(|share| share * gain));
        let now = self.now.get_or_insert(target);
        let (left, right) = p.outputs.port(0).split_at_mut(frames);
        if p.sound_in.is_empty() {
            left.fill(0.0);
            right.fill(0.0);
            return;
        }
        let (from_left, from_right) = p.sound_in.split_at(frames);
        for i in 0..frames {
            for (now, target) in now.as_flattened_mut().iter_mut().zip(target.as_flattened()) {
                *now += (target - *now) * self.glide;
            }
            left[i] = from_left[i] * now[0][0] + from_right[i] * now[0][1];
            right[i] = from_left[i] * now[1][0] + from_right[i] * now[1][1];
        }
    }
}
