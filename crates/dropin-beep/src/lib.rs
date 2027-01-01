//! An example of a source of your own: a small synth with eight voices. It does everything
//! that a module that is played by notes must do. See docs/WRITING_A_MODULE.md.

use noot_dsp::{CUT_MS, Envelope, Osc, PAN_MS, Place, Shape, Wave, approach, db_to_gain};
use noot_module_api::*;

// The settings, in the order they are listed below. A project keeps them by these numbers.
pub const WAVE: usize = 0;
pub const ATTACK: usize = 1;
pub const DECAY: usize = 2;
pub const SUSTAIN: usize = 3;
pub const RELEASE: usize = 4;
pub const VOLUME: usize = 5;

// The positions of the switch, in the order of `noot_dsp::Wave::from_switch`.
pub const SAW: f32 = 0.0;
pub const SQUARE: f32 = 1.0;
pub const TRIANGLE: f32 = 2.0;
pub const SINE: f32 = 3.0;
const WAVES: [Str; 4] = [Str::new("saw"), Str::new("square"), Str::new("triangle"), Str::new("sine")];

const VOICES: usize = 8;
/// How loud one note at full strength is before the volume. With the volume as it starts,
/// the note peaks at 0.25, so that four notes do not clip.
const LEVEL: f32 = 0.5;
/// How long the volume and the velocity of a note take to get to a new value, in ms, so that
/// a change does not click.
const VOLUME_MS: f32 = 20.0;

#[derive(Clone, Copy, Default)]
struct Voice {
    /// The number of its note. The later events of the note have the same number.
    note: u32,
    /// Its key is down.
    held: bool,
    /// The count of notes when it started: the voice with the lowest count is the oldest.
    started: u64,
    osc: Osc,
    /// The frequency divided by the sample rate.
    step: f32,
    envelope: Envelope,
    /// How hard the note is played now, and where that is going.
    velocity: f32,
    to_velocity: f32,
    /// A cut takes this from 1 down to 0.
    fade: f32,
    cut: bool,
    place: Place,
}

pub struct Beep {
    rate: f32,
    voices: [Voice; VOICES],
    notes: u64,
    /// The volume as it is now. None until the first chunk, so that the first note is not faded in.
    gain: Option<f32>,
}

impl Module for Beep {
    // The id is what a project remembers the module by. It never changes, and is like no other.
    const DESCRIPTOR: Descriptor = Descriptor::new("example.beep", "Beep").outputs(&[Port::stereo("out")]).params(&[
        Param::switch("wave", &WAVES, 0),
        Param::new("attack", "ms", 0.1, 5000.0, 2.0).exponential(),
        Param::new("decay", "ms", 1.0, 10_000.0, 200.0).exponential(),
        Param::new("sustain", "", 0.0, 1.0, 0.7),
        Param::new("release", "ms", 1.0, 10_000.0, 150.0).exponential(),
        Param::new("volume", "dB", -60.0, 6.0, -6.0),
    ]);
    // What the module is for, and one line for each setting, in the order of the settings.
    const HELP: Help = Help::new(
        "A small synth: one wave for each note, with an envelope for its volume. It plays up to eight notes at once.",
        &[
            Str::new("The wave of each note. Saw is bright, square is hollow, triangle is soft and sine is pure."),
            Str::new("How long a note takes to reach full level."),
            Str::new("How long a note takes to fall to its sustain level."),
            Str::new("The level a note holds at while its key is down."),
            Str::new("How long a note takes to die away after its key is let go."),
            Str::new("How loud it is."),
        ],
    );
    const LISTING: Listing = Listing::new(group::SYNTH);
    // The envelope is drawn as a shape, and its four knobs stand under the shape.
    const PARTS: &'static [Part] = &[
        Part::envelope("volume envelope", &[ATTACK as u32, DECAY as u32, SUSTAIN as u32, RELEASE as u32]),
        Part::group("volume envelope", &[ATTACK as u32, DECAY as u32, SUSTAIN as u32, RELEASE as u32]),
    ];
    // A preset sets only what it needs.
    const PRESETS: &'static [Preset] = &[
        Preset::new("Pluck", &[Set::new(DECAY, 150.0), Set::new(SUSTAIN, 0.0), Set::new(RELEASE, 150.0)]),
        Preset::new("Soft pad", &[Set::new(WAVE, TRIANGLE), Set::new(ATTACK, 400.0), Set::new(RELEASE, 800.0)]),
    ];

    fn new() -> Self {
        Self { rate: 48_000.0, voices: [Voice::default(); VOICES], notes: 0, gain: None }
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.rate = sample_rate as f32;
    }

    // The audio thread runs this. It must not wait for anything, nor ask for memory.
    fn process(&mut self, p: &mut Process) {
        let frames = p.frames;
        // All of the left side comes first, and then all of the right.
        let (left, right) = p.outputs.port(0).split_at_mut(frames);
        left.fill(0.0);
        right.fill(0.0);
        // The sound up to an event is made before the event is taken, so that a note starts
        // on its own frame.
        let mut from = 0;
        for e in p.events {
            let to = (e.offset as usize).min(frames);
            self.render(&mut left[from..to], &mut right[from..to], p.params);
            self.event(e);
            from = to;
        }
        self.render(&mut left[from..], &mut right[from..], p.params);

        // The volume glides to where its knob is turned.
        let volume = db_to_gain(p.params[VOLUME]);
        let glide = approach(VOLUME_MS, self.rate);
        let mut gain = self.gain.unwrap_or(volume);
        for (l, r) in left.iter_mut().zip(right) {
            gain += (volume - gain) * glide;
            *l *= gain;
            *r *= gain;
        }
        self.gain = Some(gain);
    }
}

impl Beep {
    fn event(&mut self, e: &Event) {
        // An event is for the note with its number.
        let held = |v: &&mut Voice| v.held && v.note == e.note;
        match e.kind {
            NOTE_ON => {
                self.notes += 1;
                // A free voice, or else the one that has sounded longest.
                let oldest = |v: &&mut Voice| if v.envelope.idle() { 0 } else { v.started };
                let voice = self.voices.iter_mut().min_by_key(oldest).unwrap();
                (voice.note, voice.held, voice.started) = (e.note, true, self.notes);
                // The pitch is in Hz: the program has worked it out from the tuning of the project.
                voice.step = e.pitch as f32 / self.rate;
                (voice.velocity, voice.to_velocity) = (e.velocity, e.velocity);
                (voice.fade, voice.cut) = (1.0, false);
                // A new note starts in the middle between the sides.
                voice.place = Place::default();
                voice.envelope.on();
            }
            NOTE_OFF => self.voices.iter_mut().filter(held).for_each(|v| {
                v.held = false;
                v.envelope.off();
            }),
            // A cut stops the note in a few milliseconds, whatever its release.
            NOTE_CUT => self.voices.iter_mut().filter(|v| v.note == e.note).for_each(|v| v.cut = true),
            NOTE_VOLUME => self.voices.iter_mut().filter(held).for_each(|v| v.to_velocity = e.velocity),
            // -1 is the left only, 0 the middle and 1 the right only.
            NOTE_PAN => self.voices.iter_mut().filter(held).for_each(|v| v.place.move_to(e.velocity)),
            // Every note stops, whatever its number, and nothing rings on for seconds.
            ALL_NOTES_OFF => self.voices.iter_mut().for_each(|v| v.cut = true),
            _ => {}
        }
    }

    /// Adds every sounding voice to the two sides.
    fn render(&mut self, left: &mut [f32], right: &mut [f32], params: &[f32]) {
        let rate = self.rate;
        let wave = Wave::from_switch(params[WAVE]);
        // What does not change from frame to frame is worked out once, before the frames.
        let shape = Shape::new(params[ATTACK], params[DECAY], params[SUSTAIN], params[RELEASE], rate);
        let (cut, pan, swell) = (1.0 / (CUT_MS * 0.001 * rate), approach(PAN_MS, rate), approach(VOLUME_MS, rate));
        for voice in self.voices.iter_mut().filter(|v| !v.envelope.idle()) {
            for (left, right) in left.iter_mut().zip(right.iter_mut()) {
                if voice.cut {
                    voice.fade -= cut;
                }
                if voice.fade <= 0.0 {
                    // A voice that has faded out is free again.
                    (voice.envelope, voice.held) = (Envelope::default(), false);
                    break;
                }
                voice.velocity += (voice.to_velocity - voice.velocity) * swell;
                let level = voice.envelope.next(&shape) * voice.velocity * voice.fade * LEVEL;
                let sound = voice.osc.next(wave, voice.step) * level;
                let sides = voice.place.next(pan);
                *left += sound * sides[0];
                *right += sound * sides[1];
            }
        }
    }
}

noot_module_api::export!(Beep);
