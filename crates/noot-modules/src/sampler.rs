use noot_dsp::{Envelope, Place, Shape, approach, between, db_to_gain};
use noot_module_api::*;

const VOICES: usize = 16;
pub const SLOTS: usize = 16;
/// A voice that is cut fades out over this long, so that it does not click.
const CUT_MS: f32 = 4.0;
/// In kit mode this note plays the first slot, the next note the second, and so on.
pub const FIRST_KIT_NOTE: i32 = 60;
/// A sounding note that is moved between left and right takes this long to get there.
const PAN_MS: f32 = 5.0;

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
const SLOT_NAMES: [Str; SLOTS] = [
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

#[derive(Clone, Copy, Default)]
struct Voice {
    note: u32,
    held: bool,
    started: u32,
    slot: usize,
    /// Where it has got to in the sample, in frames of the sample.
    at: f64,
    /// Frames of the sample for each frame played.
    speed: f64,
    velocity: f32,
    place: Place,
    envelope: Envelope,
    fade: f32,
    cut: bool,
    /// A kit voice plays its sample to the end whatever the key does.
    one_shot: bool,
}

/// Plays samples. As a kit, each note from C-4 up plays one slot at its own pitch, to its
/// end. As keys, one slot is played at the pitch of the note.
pub struct Sampler {
    rate: f64,
    voices: [Voice; VOICES],
    notes: u32,
}

impl Module for Sampler {
    const DESCRIPTOR: Descriptor = Descriptor::new("noot.sampler", "Sample player")
        .outputs(&[Port::stereo("out")])
        .params(&[
            Param::switch("mode", &MODES, 0),
            Param::switch("slot", &SLOT_NAMES, 0),
            Param::new("root", "note", 0.0, 127.0, 60.0),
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
            Str::new("On: the sample, or the part between its loop points, goes round for as long as the key is held."),
            Str::new("How loud the module is."),
        ],
    );

    const LISTING: noot_module_api::Listing = noot_module_api::Listing::new(noot_module_api::group::SAMPLE_BASED);

    fn new() -> Self {
        Self { rate: 48_000.0, voices: [Voice::default(); VOICES], notes: 0 }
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
        match e.kind {
            NOTE_ON => {
                let kit = params[MODE] == KIT;
                let slot = if kit { (e.step - FIRST_KIT_NOTE) as usize } else { params[SLOT] as usize };
                let Some(sample) = samples.slot(slot) else { return };
                // The root is a note of the usual tuning with A at 440 Hz.
                let root_hz = 440.0 * 2f64.powf((params[ROOT] as f64 - 69.0) / 12.0);
                self.notes += 1;
                let voice =
                    self.voices.iter_mut().min_by_key(|v| if v.envelope.idle() { 0 } else { v.started }).unwrap();
                *voice = Voice {
                    note: e.note,
                    held: true,
                    started: self.notes,
                    slot,
                    at: 0.0,
                    speed: sample.rate / self.rate * if kit { 1.0 } else { e.pitch / root_hz },
                    velocity: e.velocity,
                    place: Place::default(),
                    envelope: voice.envelope,
                    fade: 1.0,
                    cut: false,
                    one_shot: kit,
                };
                voice.envelope.on();
            }
            NOTE_OFF | ALL_NOTES_OFF => {
                let all = e.kind == ALL_NOTES_OFF;
                // A sample of a kit plays to its end whatever the key does. One that goes
                // round has no end: it stops when its key goes up.
                let to_its_end = |v: &Voice| v.one_shot && params[LOOP] <= 0.5;
                for voice in self.voices.iter_mut().filter(|v| v.held && (all || v.note == e.note && !to_its_end(v))) {
                    voice.held = false;
                    voice.envelope.off();
                }
            }
            NOTE_CUT => self.voices.iter_mut().filter(|v| v.note == e.note).for_each(|v| v.cut = true),
            NOTE_VOLUME => {
                self.voices.iter_mut().filter(|v| v.held && v.note == e.note).for_each(|v| v.velocity = e.velocity)
            }
            NOTE_PAN => {
                self.voices.iter_mut().filter(|v| v.held && v.note == e.note).for_each(|v| v.place.move_to(e.velocity))
            }
            _ => {}
        }
    }

    fn render(&mut self, left: &mut [f32], right: &mut [f32], params: &[f32], samples: &Samples) {
        let rate = self.rate as f32;
        let shape = Shape::new(params[ATTACK], 1.0, 1.0, params[RELEASE], rate);
        let gain = db_to_gain(params[VOLUME]);
        let looped = params[LOOP] > 0.5;
        let cut = 1.0 / (CUT_MS * 0.001 * rate);
        let pan = approach(PAN_MS, rate);
        for voice in self.voices.iter_mut().filter(|v| !v.envelope.idle()) {
            // The slot may have been emptied or given a shorter sample since the note began.
            let Some(sample) = samples.slot(voice.slot) else {
                voice.envelope = Envelope::default();
                continue;
            };
            let (l, r) = (sample.channel(0), sample.channel(sample.channels - 1));
            let last = sample.frames as f64;
            let (from, to) = (sample.loop_points.0 as f64, sample.loop_points.1 as f64);
            for i in 0..left.len() {
                if looped && voice.at >= to {
                    voice.at = from + (voice.at - to) % (to - from);
                } else if voice.at >= last {
                    voice.envelope = Envelope::default();
                    break;
                }
                if voice.cut {
                    voice.fade -= cut;
                }
                if voice.fade <= 0.0 {
                    voice.envelope = Envelope::default();
                    break;
                }
                let (whole, part) = (voice.at as usize, voice.at.fract() as f32);
                // The four frames around the place, held at the ends, or going round a loop.
                let frames = sample.frames as i64;
                let (from, to) = (from as i64, to as i64);
                let around = [-1, 0, 1, 2].map(|d| {
                    let j = whole as i64 + d;
                    match looped {
                        // After the end of the loop comes its start again, and before a loop
                        // that is the whole sample comes its end.
                        true if j >= to => (from + j - to).min(frames - 1) as usize,
                        true if j < 0 && from == 0 => (to + j) as usize,
                        _ => j.clamp(0, frames - 1) as usize,
                    }
                });
                let level = voice.envelope.next(&shape) * voice.velocity * voice.fade * gain;
                let sides = voice.place.next(pan);
                left[i] += between(around.map(|j| l[j]), part) * level * sides[0];
                right[i] += between(around.map(|j| r[j]), part) * level * sides[1];
                voice.at += voice.speed;
            }
        }
    }
}
