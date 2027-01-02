use crate::sample_voices::{Sound, Voices};
use noot_dsp::{Shape, db_to_gain};
use noot_module_api::*;

pub const SLOTS: usize = 16;
/// In kit mode this note plays the first slot, the next note the second, and so on.
pub const FIRST_KIT_NOTE: i32 = 60;

pub const MODE: usize = 0;
pub const SLOT: usize = 1;
pub const ROOT: usize = 2;
pub const ATTACK: usize = 3;
pub const RELEASE: usize = 4;
pub const LOOP: usize = 5;
pub const VOLUME: usize = 6;

pub const KIT: f32 = 0.0;
pub const KEYS: f32 = 1.0;

const MODES: [Str; 2] = [Str::new("kit"), Str::new("keys")];
const OFF_ON: [Str; 2] = [Str::new("off"), Str::new("on")];
pub(crate) const SLOT_NAMES: [Str; SLOTS] = [
    Str::new("1"),
    Str::new("2"),
    Str::new("3"),
    Str::new("4"),
    Str::new("5"),
    Str::new("6"),
    Str::new("7"),
    Str::new("8"),
    Str::new("9"),
    Str::new("10"),
    Str::new("11"),
    Str::new("12"),
    Str::new("13"),
    Str::new("14"),
    Str::new("15"),
    Str::new("16"),
];

/// Plays samples. As a kit, each note from C-4 up plays one slot at its own pitch, to its
/// end. As keys, one slot is played at the pitch of the note.
pub struct Sampler {
    rate: f64,
    voices: Voices,
}

impl Module for Sampler {
    const DESCRIPTOR: Descriptor = Descriptor::new("noot.sampler", "Sample player")
        .outputs(&[Port::stereo("out")])
        .params(&[
            Param::switch("mode", &MODES, 0),
            Param::switch("slot", &SLOT_NAMES, 0),
            Param::new("root note", "note", 0.0, 127.0, 60.0),
            Param::new("attack", "ms", 0.1, 2000.0, 0.5).exponential(),
            Param::new("release", "ms", 1.0, 5000.0, 30.0).exponential(),
            Param::switch("loop", &OFF_ON, 0),
            Param::new("volume", "dB", -60.0, 6.0, -6.0),
        ])
        .sample_slots(SLOTS as u32);
    const HELP: Help = Help::new(
        "Plays samples. As a kit, each note from C-4 up plays one slot at its own pitch, to its end. As keys, one slot is played at the pitch of the note.",
        &[
            Str::new("Kit: every slot has a note of its own. Keys: one slot is played up and down the keyboard."),
            Str::new("The slot that is played, when the mode is keys."),
            Str::new("The note at which the sample plays at its own pitch, when the mode is keys."),
            Str::new("How long a note takes to fade in."),
            Str::new("How long a note takes to fade out after its key is let go. A kit plays each sample to its end."),
            Str::new(
                "On: the sample, or the part between its loop points, goes round for as long as the key is held. A loop that is set to go back and forth in the sample editor does so.",
            ),
            Str::new("How loud the module is."),
        ],
    );

    const LISTING: noot_module_api::Listing = noot_module_api::Listing::new(noot_module_api::group::SAMPLE_BASED);

    fn new() -> Self {
        Self { rate: 48_000.0, voices: Voices::default() }
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.rate = sample_rate;
    }

    fn process(&mut self, p: &mut Process) {
        let frames = p.frames;
        let (left, right) = p.outputs.port(0).split_at_mut(frames);
        left.fill(0.0);
        right.fill(0.0);
        let mut from = 0;
        for e in p.events {
            let to = (e.offset as usize).min(frames);
            self.render(&mut left[from..to], &mut right[from..to], p.params, &p.samples);
            self.event(e, p.params, &p.samples);
            from = to;
        }
        self.render(&mut left[from..], &mut right[from..], p.params, &p.samples);
    }
}

impl Sampler {
    fn event(&mut self, e: &Event, params: &[f32], samples: &Samples) {
        if e.kind != NOTE_ON {
            // A sample of a kit plays to its end whatever the key does. One that goes round
            // has no end: it stops when its key goes up.
            return self.voices.event(e, params[LOOP] <= 0.5);
        }
        let kit = params[MODE] == KIT;
        let slot = if kit { (e.step - FIRST_KIT_NOTE) as usize } else { params[SLOT] as usize };
        let Some(sample) = samples.slot(slot) else { return };
        // The root is a note of the usual tuning with A at 440 Hz.
        let root_hz = noot_dsp::found::hz_of(params[ROOT]);
        let speed = sample.rate / self.rate * if kit { 1.0 } else { e.pitch / root_hz };
        self.voices.start(e, slot, speed, kit);
    }

    fn render(&mut self, left: &mut [f32], right: &mut [f32], params: &[f32], samples: &Samples) {
        let rate = self.rate as f32;
        let shape = Shape::new(params[ATTACK], 1.0, 1.0, params[RELEASE], rate);
        let (gain, looped) = (db_to_gain(params[VOLUME]), params[LOOP] > 0.5);
        self.voices.render((left, right), &shape, gain, looped, rate, |slot| {
            let sample = samples.slot(slot)?;
            Some(Sound {
                left: sample.channel(0),
                right: sample.channel(sample.channels - 1),
                round: sample.loop_points,
                back_and_forth: sample.back_and_forth,
            })
        });
    }
}
