use noot_dsp::{Ladder, Osc, Place, Wave, approach, db_to_gain, semitones};
use noot_module_api::*;

// The sounds that come with the module. Their figures are choices.
/// A hollow bass that opens a little and shuts slowly.
const RUBBER: [Set; 6] = [
    Set::new(WAVE, SQUARE),
    Set::new(CUTOFF, 250.0),
    Set::new(RESONANCE, 0.5),
    Set::new(ENVELOPE, 0.35),
    Set::new(DECAY, 500.0),
    Set::new(ACCENT, 0.5),
];
/// The filter on the edge of ringing by itself, wide open at each note.
const SCREAM: [Set; 6] = [
    Set::new(CUTOFF, 900.0),
    Set::new(RESONANCE, 0.95),
    Set::new(ENVELOPE, 0.9),
    Set::new(DECAY, 800.0),
    Set::new(ACCENT, 1.0),
    Set::new(VOLUME, -15.0),
];
/// An octave down, dark, with a filter that shuts over a second.
const DEEP: [Set; 7] = [
    Set::new(WAVE, SQUARE),
    Set::new(TUNING, -12.0),
    Set::new(CUTOFF, 150.0),
    Set::new(RESONANCE, 0.6),
    Set::new(ENVELOPE, 0.3),
    Set::new(DECAY, 1200.0),
    Set::new(ACCENT, 0.4),
];
/// A filter that opens wide and shuts at once: a short note with a click.
const PLUCK: [Set; 5] = [
    Set::new(CUTOFF, 300.0),
    Set::new(RESONANCE, 0.3),
    Set::new(ENVELOPE, 1.0),
    Set::new(DECAY, 100.0),
    Set::new(ACCENT, 0.7),
];

/// A note that is cut fades out over this long, so that it does not click.
const CUT_MS: f32 = 4.0;
/// A sounding note that is moved between left and right takes this long to get there.
const PAN_MS: f32 = 5.0;
/// The pitch is all but at a note it slides to after this long.
const SLIDE_MS: f32 = 60.0;
/// The volume of a note: how long it takes to come up, to die away while its key is held,
/// and to stop when the key is let go.
const ATTACK_MS: f32 = 3.0;
const HELD_MS: f32 = 4000.0;
const RELEASE_MS: f32 = 30.0;
/// The filter of an accented note shuts in this long, whatever the decay is set to.
const ACCENT_DECAY_MS: f32 = 200.0;
/// Each accented note adds this share of what is missing to the charge that accents build
/// up, and the charge takes this long to run down. So an accent that comes soon after
/// another starts from what is left of it and goes higher.
const ACCENT_ADDS: f32 = 0.5;
const ACCENT_RUNS_DOWN_MS: f32 = 1500.0;
/// What an accent adds comes in and goes out over this long, so that it does not click.
const ACCENT_MS: f32 = 8.0;
/// How far the envelope opens the filter with its amount all the way up, and how far a
/// full charge of accents opens it with the accent all the way up, in octaves.
const ENVELOPE_OCTAVES: f32 = 5.0;
const ACCENT_OCTAVES: f32 = 4.0;
/// How much louder a full charge of accents is with the accent all the way up: 1 is twice
/// as loud.
const ACCENT_LOUDER: f32 = 2.0;
/// The filter follows its envelope in steps of this many frames.
const FILTER_STEP: usize = 8;
/// The level of the wave that goes into the filter. It leaves room for the resonance.
const DRIVE: f32 = 0.4;

pub const WAVE: usize = 0;
pub const TUNING: usize = 1;
pub const CUTOFF: usize = 2;
pub const RESONANCE: usize = 3;
pub const ENVELOPE: usize = 4;
pub const DECAY: usize = 5;
pub const ACCENT: usize = 6;
pub const VOLUME: usize = 7;

pub const SAW: f32 = 0.0;
pub const SQUARE: f32 = 1.0;
const WAVES: [Str; 2] = [Str::new("saw"), Str::new("square")];

/// The effects of a note that the synth knows.
pub const SLIDE: char = effect::SLIDE;
pub const ACCENTED: char = 'A';

/// One oscillator into a low-pass filter with a strong resonance. It plays one note at a
/// time, and a note can slide to the next and can be accented.
pub struct Acid {
    rate: f32,
    osc: Osc,
    filter: Ladder,
    place: Place,
    note: u32,
    /// The key is down.
    held: bool,
    pitch: f32,
    /// The pitch it slides to.
    target: f32,
    velocity: f32,
    /// The volume of the note, from 0 to 1, and whether it is still coming up.
    level: f32,
    rising: bool,
    /// The envelope of the filter, from 1 down to 0.
    envelope: f32,
    /// The note that sounds is accented.
    accented: bool,
    /// The charge that accented notes build up. It runs down between them.
    charge: f32,
    /// What the accent adds to the note that sounds: the charge if it is accented, and
    /// nothing if it is not.
    accent: f32,
    /// What the effects before the next note say of it.
    slides: bool,
    accents: bool,
    /// Falls from 1 to 0 while a note is being cut.
    fade: f32,
    cut: bool,
    frame: usize,
    gain: f32,
}

impl Module for Acid {
    const DESCRIPTOR: Descriptor =
        Descriptor::new("noot.acid", "Acid synth").outputs(&[Port::stereo("out")]).params(&[
            Param::switch("wave", &WAVES, 0),
            Param::new("pitch", "semitones", -12.0, 12.0, 0.0),
            Param::new("cutoff", "Hz", 40.0, 8000.0, 500.0).exponential(),
            Param::new("resonance", "", 0.0, 1.0, 0.7),
            Param::new("envelope", "", 0.0, 1.0, 0.5),
            Param::new("decay", "ms", 100.0, 3000.0, 400.0).exponential(),
            Param::new("accent", "", 0.0, 1.0, 0.6),
            Param::new("volume", "dB", -60.0, 6.0, -12.0),
        ]);
    const HELP: Help = Help::new(
        "One oscillator into a low-pass filter with a strong resonance, for the squelching bass lines of acid house. It plays one note at a time. In the effect column of a pattern, G makes a note slide: the pitch glides to it from the note before, and the note is not struck again. A makes a note accented: it is louder, and the filter opens further and shuts faster. Accents that come close together build on each other.",
        &[
            Str::new("The shape of the wave: a saw, or a square, which is more hollow."),
            Str::new("How far every note is moved up or down, in semitones."),
            Str::new("Where the filter starts to take the high end away, before the envelope opens it."),
            Str::new("How much the filter rings at its cutoff. All the way up it rings by itself."),
            Str::new("How far the envelope opens the filter at the start of each note."),
            Str::new(
                "How long the filter takes to shut again after the start of a note. An accented note shuts it fast, whatever this is.",
            ),
            Str::new(
                "How much an accented note stands out: how much louder it is, and how much further it opens the filter.",
            ),
            Str::new("How loud the module is."),
        ],
    );

    const LISTING: Listing = Listing::new(group::SYNTH).effects(&[
        effect::shared(
            SLIDE,
            "The pitch glides to this note from the note before, and the note is not struck again. With a number that is not 00, the note is accented as well",
        ),
        Effect::new(
            ACCENTED,
            "Accent",
            "The note is louder, and the filter opens further and shuts faster. With a number that is not 00, the note slides as well",
        ),
    ]);

    const PRESETS: &'static [Preset] = &[
        // A new module is this one.
        Preset::new("Classic", &[]),
        Preset::new("Rubber", &RUBBER),
        Preset::new("Scream", &SCREAM),
        Preset::new("Deep", &DEEP),
        Preset::new("Pluck", &PLUCK),
    ];

    fn new() -> Self {
        Self {
            rate: 48_000.0,
            osc: Osc::default(),
            filter: Ladder::default(),
            place: Place::default(),
            note: 0,
            held: false,
            pitch: 0.0,
            target: 0.0,
            velocity: 0.0,
            level: 0.0,
            rising: false,
            envelope: 0.0,
            accented: false,
            charge: 0.0,
            accent: 0.0,
            slides: false,
            accents: false,
            fade: 1.0,
            cut: false,
            frame: 0,
            gain: 0.0,
        }
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.rate = sample_rate as f32;
    }

    fn process(&mut self, p: &mut Process) {
        let frames = p.frames;
        let (left, right) = p.outputs.port(0).split_at_mut(frames);
        let mut from = 0;
        for e in p.events {
            let to = (e.offset as usize).min(frames);
            self.render(&mut left[from..to], &mut right[from..to], p.params);
            self.event(e);
            from = to;
        }
        self.render(&mut left[from..], &mut right[from..], p.params);

        let target = db_to_gain(p.params[VOLUME]);
        let glide = approach(20.0, self.rate);
        for (l, r) in left.iter_mut().zip(right) {
            self.gain += (target - self.gain) * glide;
            *l *= self.gain;
            *r *= self.gain;
        }
    }
}

impl Acid {
    fn event(&mut self, e: &Event) {
        match e.kind {
            // The effect of a note comes just before the note.
            NOTE_EFFECT => {
                let (letter, also) = (char::from_u32(e.step as u32), e.velocity > 0.0);
                if letter == Some(SLIDE) {
                    (self.slides, self.accents) = (true, self.accents || also);
                } else if letter == Some(ACCENTED) {
                    (self.accents, self.slides) = (true, self.slides || also);
                }
            }
            NOTE_ON => {
                // There is nothing to slide from once the note before has died away.
                let slides = std::mem::take(&mut self.slides) && self.level > 0.0 && !self.cut;
                self.accented = std::mem::take(&mut self.accents);
                (self.note, self.held) = (e.note, true);
                (self.target, self.velocity) = (e.pitch as f32, e.velocity);
                if self.accented {
                    self.charge += (1.0 - self.charge) * ACCENT_ADDS;
                }
                if !slides {
                    self.pitch = self.target;
                    (self.rising, self.envelope, self.frame) = (true, 1.0, 0);
                    self.place = Place::default();
                    if self.cut || self.level <= 0.0 {
                        (self.level, self.fade, self.cut) = (0.0, 1.0, false);
                    }
                }
            }
            NOTE_OFF if e.note == self.note => self.held = false,
            ALL_NOTES_OFF => self.held = false,
            NOTE_CUT if e.note == self.note => self.cut = true,
            NOTE_VOLUME if e.note == self.note && self.held => self.velocity = e.velocity,
            NOTE_PAN if e.note == self.note && self.held => self.place.move_to(e.velocity),
            _ => {}
        }
    }

    fn render(&mut self, left: &mut [f32], right: &mut [f32], params: &[f32]) {
        left.fill(0.0);
        right.fill(0.0);
        let rate = self.rate;
        let wave = if params[WAVE].round() == SQUARE { Wave::Square } else { Wave::Saw };
        let tuned = semitones(params[TUNING]) / rate;
        let slide = approach(SLIDE_MS, rate);
        let attack = 1.0 / (ATTACK_MS * 0.001 * rate);
        // What is left after one frame of something that dies away in so many milliseconds.
        let left_of = |ms: f32| (-6.908 / (ms * 0.001 * rate)).exp();
        let (hold, release) = (left_of(HELD_MS), left_of(RELEASE_MS));
        let (shuts, shuts_fast) = (left_of(params[DECAY]), left_of(ACCENT_DECAY_MS));
        let (runs_down, comes_in) = (left_of(ACCENT_RUNS_DOWN_MS), approach(ACCENT_MS, rate));
        let cut = 1.0 / (CUT_MS * 0.001 * rate);
        let pan = approach(PAN_MS, rate);
        for (left, right) in left.iter_mut().zip(right.iter_mut()) {
            // The charge goes on running down between notes, so that it is known how close
            // together two accents came.
            self.charge *= runs_down;
            self.accent += (if self.accented { self.charge } else { 0.0 } - self.accent) * comes_in;
            if self.level <= 0.0 && !self.rising {
                continue;
            }
            self.pitch += (self.target - self.pitch) * slide;
            self.envelope *= if self.accented { shuts_fast } else { shuts };
            if self.rising && self.held {
                self.level = (self.level + attack).min(1.0);
                self.rising = self.level < 1.0;
            } else {
                self.rising = false;
                self.level *= if self.held { hold } else { release };
            }
            if self.cut {
                self.fade -= cut;
            }
            if self.level < 1e-4 || self.fade <= 0.0 {
                (self.level, self.fade, self.cut) = (0.0, 1.0, false);
                self.filter = Ladder::default();
                continue;
            }
            let lift = params[ACCENT] * self.accent;
            if self.frame.is_multiple_of(FILTER_STEP) {
                let octaves = ENVELOPE_OCTAVES * params[ENVELOPE] * self.envelope + ACCENT_OCTAVES * lift;
                self.filter.set((params[CUTOFF] * 2f32.powf(octaves)).min(18_000.0), params[RESONANCE], rate);
            }
            self.frame += 1;
            let wave = self.osc.next(wave, self.pitch * tuned) * DRIVE;
            let louder = 1.0 + ACCENT_LOUDER * lift;
            let sound = self.filter.next(wave) * self.level * self.velocity * louder * self.fade;
            let sides = self.place.next(pan);
            *left = sound * sides[0];
            *right = sound * sides[1];
        }
    }
}
