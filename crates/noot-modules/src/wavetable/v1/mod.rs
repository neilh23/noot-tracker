//! A wavetable synth. Its tone is one turn of a wave, read from a table of wave shapes: a
//! position setting moves through the table, and the wave changes smoothly from one shape to
//! the next. The tables that come with the program are made by `noot-dsp`, and one more can
//! be cut from the sample in its slot.

use noot_dsp::wavetable::{LEVELS, NAMES, SHAPE, built_in, level, levels, read};
use noot_dsp::{Envelope, Filter, LOW, Place, Shape, approach, db_to_gain, semitones};
use noot_module_api::*;
use std::sync::OnceLock;

const VOICES: usize = 8;
/// The most copies of the tone that play out of tune with each other.
const COPIES: usize = 7;
/// A voice that is cut fades out over this long, so that it does not click.
const CUT_MS: f32 = 4.0;
/// The filter follows its envelope in steps of this many frames.
const FILTER_STEP: usize = 8;
const PAN_MS: f32 = 5.0;
/// How long the position takes to follow its setting, so that a knob that is turned is not
/// heard as steps.
const POSITION_MS: f32 = 5.0;

pub const TABLE: usize = 0;
pub const POSITION: usize = 1;
pub const POSITION_ENV: usize = 2;
pub const POSITION_ATTACK: usize = 3;
pub const POSITION_DECAY: usize = 4;
pub const POSITION_SUSTAIN: usize = 5;
pub const POSITION_RELEASE: usize = 6;
pub const COPIES_PLAYED: usize = 7;
pub const DETUNE: usize = 8;
pub const SPREAD: usize = 9;
pub const CUTOFF: usize = 10;
pub const RESONANCE: usize = 11;
pub const FILTER_ENV: usize = 12;
pub const ATTACK: usize = 13;
pub const DECAY: usize = 14;
pub const SUSTAIN: usize = 15;
pub const RELEASE: usize = 16;
pub const FILTER_ATTACK: usize = 17;
pub const FILTER_DECAY: usize = 18;
pub const FILTER_SUSTAIN: usize = 19;
pub const FILTER_RELEASE: usize = 20;
pub const VOLUME: usize = 21;

/// The position of the table switch that plays the table cut from the sample. The positions
/// before it are the tables that come with the program, in the order of `noot-dsp`.
pub const FROM_SAMPLE: usize = NAMES.len();
const TABLES: [Str; FROM_SAMPLE + 1] = [
    Str::new(NAMES[0]),
    Str::new(NAMES[1]),
    Str::new(NAMES[2]),
    Str::new(NAMES[3]),
    Str::new(NAMES[4]),
    Str::new(NAMES[5]),
    Str::new("sample"),
];
const COUNTS: [Str; COPIES] =
    [Str::new("1"), Str::new("2"), Str::new("3"), Str::new("4"), Str::new("5"), Str::new("6"), Str::new("7")];

/// A table as it is played: how many shapes it has, and its copies for every range of notes.
type Table = (usize, Box<[f32]>);

/// The tables that come with the program. They are made once, when the first wavetable synth
/// is made, and every one of them shares them.
static BUILT_IN: OnceLock<Box<[Table]>> = OnceLock::new();

#[derive(Clone, Copy, Default)]
struct Voice {
    note: u32,
    /// The key is still down.
    held: bool,
    /// Counts up with every note, so the oldest voice can be found.
    started: u32,
    /// How far the tone moves through its turn in each frame.
    step: f32,
    velocity: f32,
    place: Place,
    /// Where each copy of the tone is in its turn.
    phases: [f32; COPIES],
    /// One filter for each side.
    filters: [Filter; 2],
    amp: Envelope,
    sweep: Envelope,
    moves: Envelope,
    /// Where in the table it is. None until its first frame, so that it starts in its place.
    position: Option<f32>,
    /// Falls from 1 to 0 while a voice is being cut.
    fade: f32,
    cut: bool,
}

pub struct Wavetable {
    rate: f32,
    tables: &'static [Table],
    voices: [Voice; VOICES],
    notes: u32,
    /// The volume as it is now. None until the first sound, so that it is not faded in.
    gain: Option<f32>,
}

/// The settings of the three envelopes: each is drawn as a shape, with its knobs under it.
const POSITION_ENVELOPE: [u32; 4] =
    [POSITION_ATTACK as u32, POSITION_DECAY as u32, POSITION_SUSTAIN as u32, POSITION_RELEASE as u32];
const VOLUME_ENVELOPE: [u32; 4] = [ATTACK as u32, DECAY as u32, SUSTAIN as u32, RELEASE as u32];
const FILTER_ENVELOPE: [u32; 4] =
    [FILTER_ATTACK as u32, FILTER_DECAY as u32, FILTER_SUSTAIN as u32, FILTER_RELEASE as u32];

impl Module for Wavetable {
    const DESCRIPTOR: Descriptor =
        Descriptor::new("noot.wavetable", "Wavetable synth").outputs(&[Port::stereo("out")]).sample_slots(1).params(&[
            Param::switch("table", &TABLES, 0),
            Param::new("position", "", 0.0, 1.0, 0.5),
            Param::new("position env", "", -1.0, 1.0, 0.0),
            Param::new("position attack", "ms", 0.5, 5000.0, 2.0).exponential(),
            Param::new("position decay", "ms", 1.0, 5000.0, 500.0).exponential(),
            Param::new("position sustain", "", 0.0, 1.0, 0.0),
            Param::new("position release", "ms", 1.0, 10_000.0, 300.0).exponential(),
            Param::switch("copies", &COUNTS, 0),
            Param::new("detune", "cents", 0.0, 100.0, 15.0),
            Param::new("spread", "", 0.0, 1.0, 0.7),
            Param::new("cutoff", "Hz", 20.0, 20_000.0, 8000.0).exponential(),
            Param::new("resonance", "", 0.0, 1.0, 0.1),
            Param::new("filter env", "octaves", -5.0, 5.0, 0.0),
            Param::new("attack", "ms", 0.5, 5000.0, 2.0).exponential(),
            Param::new("decay", "ms", 1.0, 5000.0, 200.0).exponential(),
            Param::new("sustain", "", 0.0, 1.0, 0.8),
            Param::new("release", "ms", 1.0, 10_000.0, 300.0).exponential(),
            Param::new("filter attack", "ms", 0.5, 5000.0, 2.0).exponential(),
            Param::new("filter decay", "ms", 1.0, 5000.0, 300.0).exponential(),
            Param::new("filter sustain", "", 0.0, 1.0, 0.3),
            Param::new("filter release", "ms", 1.0, 10_000.0, 150.0).exponential(),
            Param::new("volume", "dB", -60.0, 6.0, -12.0),
        ]);
    const HELP: Help = Help::new(
        "The tone is one turn of a wave, read from a table of wave shapes. The position moves through the table, \
and the wave changes smoothly from one shape to the next: move it with its envelope, a modulator or a pattern. \
A table can be cut from a sound file: load the file into the sample slot and set the table to \"sample\". The \
file is cut into shapes of 2048 frames each.",
        &[
            Str::new(
                "The table of wave shapes: one of those that come with the program, or the one cut from the sample.",
            ),
            Str::new("Where in the table the wave is read: 0 is the first shape and 1 the last."),
            Str::new("How far the position envelope moves the position. Below 0 it moves it back."),
            Str::new("How long the position envelope takes to reach its top."),
            Str::new("How long the position envelope then takes to fall to its sustain level."),
            Str::new("Where the position envelope settles while a note is held."),
            Str::new("How long the position envelope takes to fall back after the key is let go."),
            Str::new("How many copies of the tone play at once, a little out of tune with each other."),
            Str::new(
                "How far out of tune the copies are: the lowest is this far below the note and the highest this far above.",
            ),
            Str::new("How far the copies are spread between left and right."),
            Str::new("Where the filter starts to take the high end away."),
            Str::new("How much the filter rings at its cutoff."),
            Str::new("How far the filter envelope moves the cutoff, in octaves. Below 0 it moves it down."),
            Str::new("How long a note takes to reach full volume."),
            Str::new("How long it then takes to fall to the sustain level."),
            Str::new("The level a held note settles at."),
            Str::new("How long a note takes to die away after its key is let go."),
            Str::new("How long the filter envelope takes to reach its top."),
            Str::new("How long the filter envelope then takes to fall to its sustain level."),
            Str::new("Where the filter envelope settles while a note is held."),
            Str::new("How long the filter envelope takes to fall back after the key is let go."),
            Str::new("How loud the module is."),
        ],
    );
    const LISTING: Listing = Listing::new(group::SYNTH);
    const PARTS: &'static [Part] = &[
        Part::table("table", &[TABLE as u32, POSITION as u32]),
        Part::group(
            "table",
            &[TABLE as u32, COPIES_PLAYED as u32, POSITION as u32, POSITION_ENV as u32, DETUNE as u32, SPREAD as u32],
        ),
        Part::envelope("position envelope", &POSITION_ENVELOPE),
        Part::group("position envelope", &POSITION_ENVELOPE),
        Part::envelope("volume envelope", &VOLUME_ENVELOPE),
        Part::group("volume envelope", &VOLUME_ENVELOPE),
        Part::group("filter", &[CUTOFF as u32, RESONANCE as u32, FILTER_ENV as u32]),
        Part::envelope("filter envelope", &FILTER_ENVELOPE),
        Part::group("filter envelope", &FILTER_ENVELOPE),
    ];
    const PRESETS: &'static [Preset] = &[
        Preset::new(
            "Wide saw",
            &[Set::new(COPIES_PLAYED, 6.0), Set::new(DETUNE, 25.0), Set::new(CUTOFF, 6000.0), Set::new(RELEASE, 600.0)],
        ),
        Preset::new(
            "Sweeping pad",
            &[
                Set::new(TABLE, 3.0),
                Set::new(POSITION, 0.1),
                Set::new(POSITION_ENV, 0.8),
                Set::new(POSITION_ATTACK, 2500.0),
                Set::new(POSITION_DECAY, 4000.0),
                Set::new(POSITION_SUSTAIN, 0.4),
                Set::new(POSITION_RELEASE, 1500.0),
                Set::new(COPIES_PLAYED, 4.0),
                Set::new(DETUNE, 12.0),
                Set::new(ATTACK, 600.0),
                Set::new(RELEASE, 1500.0),
            ],
        ),
        Preset::new(
            "Pulse bass",
            &[
                Set::new(TABLE, 1.0),
                Set::new(POSITION, 0.6),
                Set::new(POSITION_ENV, -0.6),
                Set::new(POSITION_DECAY, 250.0),
                Set::new(CUTOFF, 1800.0),
                Set::new(FILTER_ENV, 2.0),
                Set::new(FILTER_DECAY, 180.0),
                Set::new(FILTER_SUSTAIN, 0.1),
                Set::new(RELEASE, 120.0),
            ],
        ),
        Preset::new(
            "Glass overtones",
            &[
                Set::new(TABLE, 2.0),
                Set::new(POSITION, 0.0),
                Set::new(POSITION_ENV, 0.7),
                Set::new(POSITION_ATTACK, 1.0),
                Set::new(POSITION_DECAY, 1500.0),
                Set::new(COPIES_PLAYED, 2.0),
                Set::new(DETUNE, 6.0),
                Set::new(CUTOFF, 16_000.0),
                Set::new(DECAY, 1800.0),
                Set::new(SUSTAIN, 0.2),
                Set::new(RELEASE, 1200.0),
            ],
        ),
        Preset::new(
            "Metal bell",
            &[
                Set::new(TABLE, 5.0),
                Set::new(POSITION, 0.2),
                Set::new(POSITION_ENV, 0.3),
                Set::new(POSITION_DECAY, 800.0),
                Set::new(CUTOFF, 14_000.0),
                Set::new(DECAY, 2500.0),
                Set::new(SUSTAIN, 0.0),
                Set::new(RELEASE, 2000.0),
            ],
        ),
    ];

    fn new() -> Self {
        let made = || {
            let table = |which: usize| {
                let shapes = built_in(which);
                (shapes.len() / SHAPE, levels(&shapes))
            };
            (0..NAMES.len()).map(table).collect()
        };
        let tables = BUILT_IN.get_or_init(made);
        Self { rate: 48_000.0, tables, voices: [Voice::default(); VOICES], notes: 0, gain: None }
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.rate = sample_rate as f32;
    }

    fn process(&mut self, p: &mut Process) {
        let frames = p.frames;
        let (left, right) = p.outputs.port(0).split_at_mut(frames);
        left.fill(0.0);
        right.fill(0.0);
        // The table that is chosen. The one cut from the sample comes ready from the program:
        // every copy of it, one after another.
        let chosen = p.params[TABLE].round() as usize;
        let sample = p.samples.slot(0);
        let table = match self.tables.get(chosen) {
            Some((shapes, table)) => Some((*shapes, &table[..])),
            None => sample.as_ref().map(|sample| (sample.frames / (LEVELS * SHAPE), sample.channel(0))),
        };
        let mut from = 0;
        for e in p.events {
            let to = (e.offset as usize).min(frames);
            self.render(&mut left[from..to], &mut right[from..to], p.params, table);
            self.event(e);
            from = to;
        }
        self.render(&mut left[from..], &mut right[from..], p.params, table);

        let target = db_to_gain(p.params[VOLUME]);
        let glide = approach(20.0, self.rate);
        let mut gain = self.gain.unwrap_or(target);
        for (l, r) in left.iter_mut().zip(right) {
            gain += (target - gain) * glide;
            *l *= gain;
            *r *= gain;
        }
        self.gain = Some(gain);
        // Where in the table the newest note is, for the full view to light.
        if let Some(reads) = p.meters.first_mut() {
            let newest = self.voices.iter().filter(|voice| !voice.amp.idle()).max_by_key(|voice| voice.started);
            *reads = newest.and_then(|voice| voice.position).unwrap_or(p.params[POSITION]);
        }
    }
}

impl Wavetable {
    fn event(&mut self, e: &Event) {
        match e.kind {
            NOTE_ON => {
                self.notes += 1;
                // A free voice, or else the one that has been sounding longest.
                let voice = self.voices.iter_mut().min_by_key(|v| if v.amp.idle() { 0 } else { v.started }).unwrap();
                *voice = Voice {
                    note: e.note,
                    held: true,
                    started: self.notes,
                    step: e.pitch as f32 / self.rate,
                    velocity: e.velocity,
                    fade: 1.0,
                    // The filters and the envelopes carry on from where the voice was.
                    ..*voice
                };
                // The copies start apart in their turn, so that they do not all rise together.
                for (copy, phase) in voice.phases.iter_mut().enumerate() {
                    *phase = (copy as f32 * 0.37).fract();
                }
                (voice.place, voice.position, voice.cut) = (Place::default(), None, false);
                voice.amp.on();
                voice.sweep.on();
                voice.moves.on();
            }
            NOTE_OFF | ALL_NOTES_OFF => {
                for voice in self.voices.iter_mut().filter(|v| v.held && (v.note == e.note || e.kind == ALL_NOTES_OFF))
                {
                    voice.held = false;
                    voice.amp.off();
                    voice.sweep.off();
                    voice.moves.off();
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

    /// Adds every sounding voice into the two sides.
    fn render(&mut self, left: &mut [f32], right: &mut [f32], params: &[f32], table: Option<(usize, &[f32])>) {
        // With the table set to the sample and no sample loaded, there is nothing to play.
        let Some((shapes, table)) = table.filter(|(shapes, _)| *shapes > 0) else { return };
        let rate = self.rate;
        let copies = (params[COPIES_PLAYED].round() as usize + 1).clamp(1, COPIES);
        // How far each copy is from the pitch, and how much of it goes to each side.
        // The first is the lowest and on the left, and the last the highest and on the right.
        let (mut tuned, mut sides) = ([1.0; COPIES], [[1.0; 2]; COPIES]);
        for (copy, (tuned, sides)) in tuned.iter_mut().zip(&mut sides).enumerate().take(copies).skip(1) {
            let across = copy as f32 / (copies - 1) as f32 * 2.0 - 1.0;
            *tuned = semitones(params[DETUNE] / 100.0 * across);
            let to = across * params[SPREAD];
            *sides = [(1.0 - to).min(1.0), (1.0 + to).min(1.0)];
        }
        if copies > 1 {
            tuned[0] = semitones(-params[DETUNE] / 100.0);
            sides[0] = [1.0, 1.0 - params[SPREAD]];
        }
        // More copies are not louder.
        let even = 1.0 / (copies as f32).sqrt();
        let amp = Shape::new(params[ATTACK], params[DECAY], params[SUSTAIN], params[RELEASE], rate);
        let sweep = Shape::new(
            params[FILTER_ATTACK],
            params[FILTER_DECAY],
            params[FILTER_SUSTAIN],
            params[FILTER_RELEASE],
            rate,
        );
        let moves = Shape::new(
            params[POSITION_ATTACK],
            params[POSITION_DECAY],
            params[POSITION_SUSTAIN],
            params[POSITION_RELEASE],
            rate,
        );
        let follow = approach(POSITION_MS, rate);
        let cut = 1.0 / (CUT_MS * 0.001 * rate);
        let pan = approach(PAN_MS, rate);
        for voice in self.voices.iter_mut().filter(|v| !v.amp.idle()) {
            // The copy of the table that the highest of the copies of the tone can be read from.
            let level = level(voice.step * tuned[copies - 1]);
            for (i, (left, right)) in left.iter_mut().zip(right.iter_mut()).enumerate() {
                let aim = (params[POSITION] + params[POSITION_ENV] * voice.moves.next(&moves)).clamp(0.0, 1.0);
                let position = voice.position.map_or(aim, |now| now + (aim - now) * follow);
                voice.position = Some(position);
                let mut raw = [0.0; 2];
                for ((phase, tuned), sides) in voice.phases.iter_mut().zip(&tuned).zip(&sides).take(copies) {
                    let sound = read(table, shapes, level, position, *phase);
                    *phase = (*phase + voice.step * tuned).fract();
                    raw[0] += sound * sides[0];
                    raw[1] += sound * sides[1];
                }
                let swept = voice.sweep.next(&sweep);
                if i % FILTER_STEP == 0 {
                    let cutoff = (params[CUTOFF] * 2f32.powf(params[FILTER_ENV] * swept)).clamp(20.0, 20_000.0);
                    voice.filters.iter_mut().for_each(|filter| filter.set(cutoff, params[RESONANCE], rate));
                }
                if voice.cut {
                    voice.fade -= cut;
                }
                if voice.fade <= 0.0 {
                    (voice.amp, voice.sweep, voice.moves) = Default::default();
                    break;
                }
                let gain = voice.amp.next(&amp) * voice.velocity * voice.fade * even;
                let placed = voice.place.next(pan);
                *left += voice.filters[0].next(raw[0])[LOW] * gain * placed[0];
                *right += voice.filters[1].next(raw[1])[LOW] * gain * placed[1];
            }
        }
    }
}
