//! Rave: a synth for the stabs and the hoovers of rave records. One key plays a chord, and
//! a switch makes the chord a recording that other keys play faster or slower, as an early
//! sampler does. The research, the reasons and the figures are in `design/RAVE.md`.

use noot_dsp::{
    DelayLine, Envelope, Filter, HIGH, Ladder, MIDDLE_C, Place, Shape, approach, db_to_gain, edge, semitones,
};
use noot_module_api::*;

/// How many keys can sound at once.
const KEYS: usize = 6;
/// The most notes that a chord has, and the most voices for each of them.
const NOTES: usize = 5;
const UNISON: usize = 4;
/// A key that is cut fades out over this long, so that it does not click.
const CUT_MS: f32 = 4.0;
/// The filters and the times of a key are worked out once for this many frames.
const STEP: usize = 16;
/// A sounding note that is moved between left and right takes this long to get there.
const PAN_MS: f32 = 5.0;
/// A move of the bend takes this long to be heard in full.
const BEND_MS: f32 = 20.0;
/// How late each copy of the chorus is, from its nearest to its furthest, in ms. These are
/// the figures of the Juno-60.
const CHORUS_MS: [f32; 2] = [1.66, 5.35];
/// How far the slow wave moves the width at the most. The width stays between 5 % and 95 %.
const WIDTH_MOVE: f32 = 0.45;
const WIDTHS: [f32; 2] = [0.05, 0.95];
/// The filter bends what is loud. The stack goes in at this level and comes out as much
/// louder, so that a chord stays a chord.
const INTO_FILTER: f32 = 0.5;
/// The most resonance: with more the filter would ring by itself.
const MOST_RESONANCE: f32 = 0.9;
/// A recording is played this much faster or slower at the most.
const SPEEDS: [f32; 2] = [1.0 / 16.0, 16.0];

pub const SAW: usize = 0;
pub const SAW_SHAPE: usize = 1;
pub const PULSE: usize = 2;
pub const WIDTH: usize = 3;
pub const WIDTH_MOVES: usize = 4;
pub const WIDTH_RATE: usize = 5;
pub const SUB: usize = 6;
pub const SUB_OCTAVE: usize = 7;
pub const NOISE: usize = 8;
pub const CHORD: usize = 9;
pub const UNISON_VOICES: usize = 10;
pub const DETUNE: usize = 11;
pub const BEND_FROM: usize = 12;
pub const BEND_TIME: usize = 13;
pub const FALL: usize = 14;
pub const GLIDE: usize = 15;
pub const KEYS_AT_ONCE: usize = 16;
pub const CUTOFF: usize = 17;
pub const RESONANCE: usize = 18;
pub const FILTER_ENV: usize = 19;
pub const FILTER_DECAY: usize = 20;
pub const FILTER_SUSTAIN: usize = 21;
pub const HIGH_PASS: usize = 22;
pub const ATTACK: usize = 23;
pub const DECAY: usize = 24;
pub const SUSTAIN: usize = 25;
pub const RELEASE: usize = 26;
pub const SAMPLED: usize = 27;
pub const SAMPLE_RATE: usize = 28;
pub const BITS: usize = 29;
pub const CHORUS: usize = 30;
pub const CHORUS_RATE: usize = 31;
pub const BEND: usize = 32;
pub const VOLUME: usize = 33;

/// The positions of the switches.
pub const CHOPPED: f32 = 1.0;
pub const TWO_DOWN: f32 = 1.0;
pub const ONE_KEY: f32 = 1.0;
pub const ON: f32 = 1.0;
pub const SINGLE_NOTE: f32 = 0.0;
pub const OCTAVES: f32 = 1.0;
pub const FIFTH: f32 = 2.0;
pub const MINOR: f32 = 3.0;
pub const MAJOR: f32 = 4.0;
pub const MINOR_7TH: f32 = 5.0;
pub const MINOR_9TH: f32 = 6.0;
pub const SUS4: f32 = 7.0;

/// The notes of each chord, in semitones from the key.
pub const CHORDS: [&[f32]; 8] = [
    &[0.0],
    &[-12.0, 0.0, 12.0],
    &[0.0, 7.0],
    &[-12.0, 0.0, 3.0, 7.0],
    &[0.0, 4.0, 7.0],
    &[0.0, 3.0, 7.0, 10.0],
    &[0.0, 3.0, 7.0, 10.0, 14.0],
    &[0.0, 5.0, 7.0],
];

const SHAPES: [Str; 2] = [Str::new("plain"), Str::new("chopped")];
const SUB_OCTAVES: [Str; 2] = [Str::new("-1"), Str::new("-2")];
const CHORD_NAMES: [Str; 8] = [
    Str::new("single note"),
    Str::new("octaves"),
    Str::new("fifth"),
    Str::new("minor"),
    Str::new("major"),
    Str::new("minor 7th"),
    Str::new("minor 9th"),
    Str::new("sus 4"),
];
const VOICES: [Str; 4] = [Str::new("1"), Str::new("2"), Str::new("3"), Str::new("4")];
const MANY_OR_ONE: [Str; 2] = [Str::new("many"), Str::new("one")];
const OFF_ON: [Str; 2] = [Str::new("off"), Str::new("on")];

/// One voice of a stack. The saw, the pulse and the sub all come from its one phase.
#[derive(Clone, Copy, Default)]
struct Tone {
    phase: f32,
    /// Counts the cycles, for the sub.
    cycles: u32,
}

/// What the settings come to for the voices of every key, worked out once for a stretch.
struct Waves {
    saw: f32,
    chopped: bool,
    pulse: f32,
    sub: f32,
    /// The sub has one cycle for this many of the note.
    under: u32,
    noise: f32,
    /// How many notes the chord has, and how many voices each note has.
    notes: usize,
    voices: usize,
    /// The pitch of each voice of each note, as a ratio to the key.
    tuned: [[f32; UNISON]; NOTES],
    /// Brings a stack of any size to about the level of one voice.
    level: f32,
}

impl Tone {
    /// The next sample of the voice. `step` is its frequency divided by the sample rate,
    /// and `width` is that of the pulse and of the chop.
    fn next(&mut self, step: f32, width: f32, waves: &Waves) -> f32 {
        let t = self.phase;
        let after = |at: f32| (t - at).rem_euclid(1.0);
        let mut sound = 0.0;
        if waves.saw > 0.0 {
            sound += waves.saw
                * if waves.chopped {
                    // The ramp is cut off by a pulse an octave up. While that pulse is low
                    // the wave stays at the bottom: two flat holes in each cycle. It has a
                    // jump where each hole starts, and one where the second half starts.
                    let half = 0.5 * width;
                    let ramp = t < half || (0.5..0.5 + half).contains(&t);
                    let level = 0.5 * width * width + 0.5 * width - 1.0;
                    (if ramp { 2.0 * t - 1.0 } else { -1.0 }) - half * edge(after(half), step)
                        + 0.5 * edge(after(0.5), step)
                        - (0.5 + half) * edge(after(0.5 + half), step)
                        - level
                } else {
                    2.0 * t - 1.0 - edge(t, step)
                };
        }
        if waves.pulse > 0.0 {
            let pulse = (if t < width { 1.0 } else { -1.0 }) + edge(t, step) - edge(after(width), step);
            sound += waves.pulse * (pulse - (2.0 * width - 1.0));
        }
        if waves.sub > 0.0 {
            let (under, slow) = (waves.under as f32, step / waves.under as f32);
            let s = ((self.cycles % waves.under) as f32 + t) / under;
            sound += waves.sub * ((if s < 0.5 { 1.0 } else { -1.0 }) + edge(s, slow) - edge((s + 0.5).fract(), slow));
        }
        self.phase = t + step;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
            self.cycles = self.cycles.wrapping_add(1);
        }
        sound
    }
}

/// What a key plays: the stack of its chord, through one filter and one envelope.
#[derive(Clone, Copy, Default)]
struct Key {
    note: u32,
    /// The key is still down.
    held: bool,
    /// Counts up with every note, so the oldest key can be found.
    started: u32,
    pitch: f32,
    target: f32,
    velocity: f32,
    place: Place,
    tones: [[Tone; UNISON]; NOTES],
    /// How far the pitch is from the note, in semitones: the bend at its start, and the fall.
    off: f32,
    /// Where the wave that moves the width is, from 0 to 1.
    slow: f32,
    hiss: u32,
    low: Ladder,
    high: Filter,
    amp: Envelope,
    /// The filter envelope: it starts at 1 and falls.
    sweep: f32,
    /// Falls from 1 to 0 while a key is being cut.
    fade: f32,
    cut: bool,
    /// The sampler: how far it is to its next sample, and the sample it holds.
    wait: f32,
    kept: f32,
}

/// A synth for stabs and hoovers.
pub struct Rave {
    rate: f32,
    keys: [Key; KEYS],
    notes: u32,
    last_pitch: f32,
    /// Where the wave that moves the width is for a key that is not a recording.
    slow: f32,
    /// The bend as it is now, in semitones. Not a number until the first sound.
    bend: f32,
    /// The volume as it is now. None until the first sound, so that it is not faded in.
    gain: Option<f32>,
    /// The chorus: what each side put out a moment ago, and where its wave is.
    lines: [DelayLine; 2],
    drift: f32,
}

impl Module for Rave {
    const DESCRIPTOR: Descriptor =
        Descriptor::new("noot.rave", "Rave synth").outputs(&[Port::stereo("out")]).params(&[
            Param::new("saw", "", 0.0, 1.0, 1.0),
            Param::switch("saw shape", &SHAPES, 0),
            Param::new("pulse", "", 0.0, 1.0, 0.0),
            Param::new("width", "", 0.05, 0.95, 0.5),
            Param::new("width move", "", 0.0, 1.0, 0.0),
            Param::new("width rate", "Hz", 0.05, 20.0, 2.5).exponential(),
            Param::new("sub", "", 0.0, 1.0, 0.4),
            Param::switch("sub octave", &SUB_OCTAVES, 0),
            Param::new("noise", "", 0.0, 1.0, 0.0),
            Param::switch("chord", &CHORD_NAMES, MINOR as usize),
            Param::switch("unison", &VOICES, 2),
            Param::new("detune", "cents", 0.0, 100.0, 10.0),
            Param::new("bend from", "semitones", -24.0, 24.0, 0.0),
            Param::new("bend time", "ms", 1.0, 4000.0, 500.0).exponential(),
            Param::new("fall", "semitones", -24.0, 24.0, 0.0),
            Param::new("glide", "ms", 0.0, 2000.0, 0.0),
            Param::switch("keys", &MANY_OR_ONE, 0),
            Param::new("cutoff", "Hz", 20.0, 20_000.0, 400.0).exponential(),
            Param::new("resonance", "", 0.0, 1.0, 0.15),
            Param::new("filter env", "octaves", -5.0, 5.0, 4.0),
            Param::new("filter decay", "ms", 1.0, 5000.0, 500.0).exponential(),
            Param::new("filter sustain", "", 0.0, 1.0, 0.0),
            Param::new("low cut", "Hz", 20.0, 2000.0, 20.0).exponential(),
            Param::new("attack", "ms", 0.5, 5000.0, 1.0).exponential(),
            Param::new("decay", "ms", 1.0, 5000.0, 600.0).exponential(),
            Param::new("sustain", "", 0.0, 1.0, 0.5),
            Param::new("release", "ms", 1.0, 10_000.0, 200.0).exponential(),
            Param::switch("sampled", &OFF_ON, 0),
            Param::new("sample rate", "Hz", 4000.0, 48_000.0, 26_040.0).exponential(),
            Param::new("bits", "", 4.0, 16.0, 12.0),
            Param::new("chorus", "", 0.0, 1.0, 0.3),
            Param::new("chorus rate", "Hz", 0.1, 10.0, 0.5).exponential(),
            Param::new("bend", "semitones", -12.0, 12.0, 0.0),
            Param::new("volume", "dB", -60.0, 6.0, -12.0),
        ]);
    const HELP: Help = Help::new(
        "The synth sounds of rave records: stabs, hoovers and the basses beside them. One key plays a whole chord, \
         as a sampled chord does, so every chord has the same shape and the chords leave the key of the song. \
         Each note of the chord is a saw, a pulse and a sub. With \"sampled\" on, the chord is a recording that \
         was made at middle C: other keys play it faster or slower, and it has the rough edge of an early \
         sampler. Drag the dot in the pad: up and down is the filter, and across bends the pitch of the notes \
         that sound.",
        &[
            Str::new("The level of the saw."),
            Str::new(
                "Plain is a saw. Chopped is the saw of the hoover: a pulse an octave up cuts two holes in each cycle, and \"width\" sets how wide they are.",
            ),
            Str::new("The level of the pulse."),
            Str::new("The width of the pulse, and of the holes in the chopped saw. 50 % is a square."),
            Str::new("How far a slow wave moves the width back and forth. This is the movement in a hoover."),
            Str::new("How fast the width moves."),
            Str::new("The level of the sub: a square under each note."),
            Str::new("How far under the note the sub is: one octave or two."),
            Str::new("The level of a hiss that goes through the filter with the notes."),
            Str::new(
                "What one key plays. Octaves is the key with the octave under it and the octave over it. Minor has its root an octave down as well. The others are the notes of their names.",
            ),
            Str::new("How many voices each note of the chord has."),
            Str::new(
                "How far the outer voices of a note are from it, in cents. A few cents make the sound thick. 30 make a Reese bass.",
            ),
            Str::new(
                "Where a note starts, in semitones from its pitch. Under 0 it rises to the note, as a hoover does.",
            ),
            Str::new("How long a note takes to come to its pitch from where it started."),
            Str::new("Where the pitch goes after the key is let go, in semitones, while the note dies away."),
            Str::new("How long the pitch takes to slide from one note to the next. 0 is no slide."),
            Str::new(
                "Many keys at once, or one: a new note then takes the sound of the old one over, for leads and basses.",
            ),
            Str::new("Where the filter starts to take the high end away. In the pad this is bottom to top."),
            Str::new("How much the filter rings at its cutoff."),
            Str::new(
                "How far the filter envelope moves the cutoff at the start of a note, in octaves. Below 0 it moves it down.",
            ),
            Str::new("How long the filter envelope takes to fall. Half a second with a low cutoff is a stab."),
            Str::new(
                "Where the filter envelope settles while the key is held: 0 is at the cutoff, 1 is where it started.",
            ),
            Str::new("Takes away what is below this, for a thin stab."),
            Str::new("How long a note takes to reach full volume."),
            Str::new("How long it then takes to fall to the sustain level."),
            Str::new("The level a held note settles at."),
            Str::new("How long a note takes to die away after its key is let go."),
            Str::new(
                "On: the chord is a recording that was made at middle C. A lower key plays it slower, so its envelopes are longer and its filter is lower. A higher key plays it faster.",
            ),
            Str::new("The sample rate of that recording. Lower is rougher, and rings with tones of its own."),
            Str::new("The bits of that recording. Fewer bits add grain, most where the sound dies away."),
            Str::new("How much chorus: a copy of the sound on each side that drifts against it."),
            Str::new("How fast the chorus drifts."),
            Str::new(
                "Bends the pitch of every note that sounds. In the pad this is left to right, with the middle in tune.",
            ),
            Str::new("How loud the module is."),
        ],
    );

    const LISTING: Listing = Listing::new(group::SYNTH);
    const PARTS: &'static [Part] = &[
        Part::pad("filter and bend", &[BEND as u32, CUTOFF as u32]),
        Part::group(
            "oscillators",
            &[
                SAW_SHAPE as u32,
                SUB_OCTAVE as u32,
                UNISON_VOICES as u32,
                SAW as u32,
                PULSE as u32,
                WIDTH as u32,
                WIDTH_MOVES as u32,
                WIDTH_RATE as u32,
                SUB as u32,
                NOISE as u32,
                DETUNE as u32,
            ],
        ),
        Part::group("notes", &[CHORD as u32, KEYS_AT_ONCE as u32, GLIDE as u32]),
        Part::group("bend", &[BEND_FROM as u32, BEND_TIME as u32, FALL as u32, BEND as u32]),
        Part::group(
            "filter",
            &[
                CUTOFF as u32,
                RESONANCE as u32,
                FILTER_ENV as u32,
                FILTER_DECAY as u32,
                FILTER_SUSTAIN as u32,
                HIGH_PASS as u32,
            ],
        ),
        Part::envelope("volume envelope", &[ATTACK as u32, DECAY as u32, SUSTAIN as u32, RELEASE as u32]),
        Part::group("volume envelope", &[ATTACK as u32, DECAY as u32, SUSTAIN as u32, RELEASE as u32]),
        Part::group("sampler", &[SAMPLED as u32, SAMPLE_RATE as u32, BITS as u32]),
        Part::group("chorus", &[CHORUS as u32, CHORUS_RATE as u32]),
    ];
    const PRESETS: &'static [Preset] = &[
        Preset::new(
            "Hoover",
            &[
                Set::new(SAW_SHAPE, CHOPPED),
                Set::new(PULSE, 0.7),
                Set::new(WIDTH_MOVES, 1.0),
                Set::new(SUB, 0.8),
                Set::new(SUB_OCTAVE, TWO_DOWN),
                Set::new(NOISE, 0.03),
                Set::new(CHORD, OCTAVES),
                Set::new(UNISON_VOICES, 0.0),
                Set::new(BEND_FROM, -9.0),
                Set::new(BEND_TIME, 550.0),
                Set::new(FALL, -9.0),
                Set::new(CUTOFF, 2500.0),
                Set::new(RESONANCE, 0.0),
                Set::new(FILTER_ENV, 1.5),
                Set::new(FILTER_SUSTAIN, 1.0),
                Set::new(ATTACK, 20.0),
                Set::new(SUSTAIN, 1.0),
                Set::new(RELEASE, 250.0),
                Set::new(CHORUS, 0.7),
                Set::new(CHORUS_RATE, 1.45),
                Set::new(VOLUME, -18.0),
            ],
        ),
        Preset::new(
            "Dominator",
            &[
                Set::new(SAW_SHAPE, CHOPPED),
                Set::new(PULSE, 0.5),
                Set::new(WIDTH_MOVES, 0.8),
                Set::new(WIDTH_RATE, 3.0),
                Set::new(SUB, 1.0),
                Set::new(SUB_OCTAVE, TWO_DOWN),
                Set::new(CHORD, OCTAVES),
                Set::new(UNISON_VOICES, 1.0),
                Set::new(DETUNE, 6.0),
                Set::new(BEND_FROM, -12.0),
                Set::new(BEND_TIME, 250.0),
                Set::new(FALL, -12.0),
                Set::new(CUTOFF, 1600.0),
                Set::new(RESONANCE, 0.1),
                Set::new(FILTER_ENV, 1.0),
                Set::new(FILTER_SUSTAIN, 0.8),
                Set::new(ATTACK, 10.0),
                Set::new(DECAY, 400.0),
                Set::new(SUSTAIN, 0.8),
                Set::new(RELEASE, 200.0),
                Set::new(CHORUS, 0.6),
                Set::new(CHORUS_RATE, 0.25),
                Set::new(VOLUME, -17.0),
            ],
        ),
        Preset::new(
            "Mentasm",
            &[
                Set::new(SAW_SHAPE, CHOPPED),
                Set::new(PULSE, 0.7),
                Set::new(WIDTH_MOVES, 1.0),
                Set::new(SUB, 0.8),
                Set::new(SUB_OCTAVE, TWO_DOWN),
                Set::new(CHORD, OCTAVES),
                Set::new(UNISON_VOICES, 0.0),
                Set::new(BEND_FROM, -5.0),
                Set::new(BEND_TIME, 200.0),
                Set::new(GLIDE, 60.0),
                Set::new(KEYS_AT_ONCE, ONE_KEY),
                Set::new(CUTOFF, 1800.0),
                Set::new(RESONANCE, 0.2),
                Set::new(FILTER_ENV, 1.0),
                Set::new(FILTER_SUSTAIN, 1.0),
                Set::new(ATTACK, 5.0),
                Set::new(SUSTAIN, 1.0),
                Set::new(RELEASE, 150.0),
                Set::new(SAMPLED, ON),
                Set::new(SAMPLE_RATE, 18_000.0),
                Set::new(CHORUS, 0.6),
                Set::new(CHORUS_RATE, 1.45),
                Set::new(VOLUME, -18.0),
            ],
        ),
        // A new module is this one.
        Preset::new("Minor stab", &[]),
        Preset::new(
            "Sampled 7th",
            &[
                Set::new(PULSE, 0.4),
                Set::new(SUB, 0.2),
                Set::new(CHORD, MINOR_7TH),
                Set::new(UNISON_VOICES, 1.0),
                Set::new(DETUNE, 7.0),
                Set::new(CUTOFF, 600.0),
                Set::new(FILTER_ENV, 3.0),
                Set::new(FILTER_DECAY, 400.0),
                Set::new(FILTER_SUSTAIN, 0.15),
                Set::new(DECAY, 500.0),
                Set::new(SUSTAIN, 0.3),
                Set::new(RELEASE, 300.0),
                Set::new(SAMPLED, ON),
                Set::new(CHORUS, 0.2),
                Set::new(VOLUME, -8.0),
            ],
        ),
        Preset::new(
            "Lo-fi major",
            &[
                Set::new(PULSE, 0.6),
                Set::new(WIDTH, 0.3),
                Set::new(SUB, 0.0),
                Set::new(CHORD, MAJOR),
                Set::new(UNISON_VOICES, 1.0),
                Set::new(DETUNE, 12.0),
                Set::new(CUTOFF, 900.0),
                Set::new(RESONANCE, 0.3),
                Set::new(FILTER_ENV, 2.5),
                Set::new(FILTER_DECAY, 250.0),
                Set::new(HIGH_PASS, 200.0),
                Set::new(DECAY, 350.0),
                Set::new(SUSTAIN, 0.0),
                Set::new(RELEASE, 150.0),
                Set::new(SAMPLED, ON),
                Set::new(SAMPLE_RATE, 12_000.0),
                Set::new(BITS, 8.0),
                Set::new(CHORUS, 0.0),
                Set::new(VOLUME, -6.0),
            ],
        ),
        Preset::new(
            "Reese",
            &[
                Set::new(SUB, 0.5),
                Set::new(CHORD, SINGLE_NOTE),
                Set::new(UNISON_VOICES, 1.0),
                Set::new(DETUNE, 30.0),
                Set::new(GLIDE, 80.0),
                Set::new(KEYS_AT_ONCE, ONE_KEY),
                Set::new(CUTOFF, 650.0),
                Set::new(RESONANCE, 0.14),
                Set::new(FILTER_ENV, 0.0),
                Set::new(ATTACK, 5.0),
                Set::new(SUSTAIN, 1.0),
                Set::new(RELEASE, 120.0),
                Set::new(CHORUS, 0.0),
                Set::new(VOLUME, -18.0),
            ],
        ),
        Preset::new(
            "Fifths",
            &[
                Set::new(PULSE, 0.3),
                Set::new(SUB, 0.2),
                Set::new(CHORD, FIFTH),
                Set::new(UNISON_VOICES, 1.0),
                Set::new(DETUNE, 8.0),
                Set::new(GLIDE, 50.0),
                Set::new(KEYS_AT_ONCE, ONE_KEY),
                Set::new(CUTOFF, 1500.0),
                Set::new(RESONANCE, 0.25),
                Set::new(FILTER_ENV, 2.0),
                Set::new(FILTER_DECAY, 300.0),
                Set::new(FILTER_SUSTAIN, 0.5),
                Set::new(ATTACK, 3.0),
                Set::new(SUSTAIN, 0.8),
                Set::new(RELEASE, 250.0),
                Set::new(CHORUS, 0.4),
            ],
        ),
    ];

    fn new() -> Self {
        Self {
            rate: 48_000.0,
            keys: [Key::default(); KEYS],
            notes: 0,
            last_pitch: 0.0,
            slow: 0.0,
            bend: f32::NAN,
            gain: None,
            lines: Default::default(),
            drift: 0.0,
        }
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.rate = sample_rate as f32;
        let room = (CHORUS_MS[1] * 0.001 * self.rate) as usize + 4;
        self.lines = [DelayLine::new(room), DelayLine::new(room)];
    }

    fn process(&mut self, p: &mut Process) {
        let frames = p.frames;
        let (left, right) = p.outputs.port(0).split_at_mut(frames);
        left.fill(0.0);
        right.fill(0.0);
        let mut from = 0;
        for e in p.events {
            let to = (e.offset as usize).min(frames);
            self.render(&mut left[from..to], &mut right[from..to], p.params);
            self.event(e, p.params);
            from = to;
        }
        self.render(&mut left[from..], &mut right[from..], p.params);

        // The chorus: on each side a copy that is a little late, by a time that drifts. The
        // two sides drift opposite ways.
        let ms = self.rate / 1000.0;
        let (near, far) = (CHORUS_MS[0] * ms, CHORUS_MS[1] * ms);
        let (amount, step) = (0.5 * p.params[CHORUS], p.params[CHORUS_RATE] / self.rate);
        let target = db_to_gain(p.params[VOLUME]);
        let glide = approach(20.0, self.rate);
        let mut gain = self.gain.unwrap_or(target);
        for (l, r) in left.iter_mut().zip(right) {
            self.drift = (self.drift + step).fract();
            let across = 2.0 * (self.drift - 0.5).abs();
            for (side, (sound, across)) in [(&mut *l, across), (&mut *r, 1.0 - across)].into_iter().enumerate() {
                let copy = self.lines[side].read(near + (far - near) * across);
                self.lines[side].write(*sound);
                *sound += (copy - *sound) * amount;
            }
            gain += (target - gain) * glide;
            *l *= gain;
            *r *= gain;
        }
        self.gain = Some(gain);
    }
}

impl Rave {
    fn event(&mut self, e: &Event, params: &[f32]) {
        match e.kind {
            NOTE_ON => {
                self.notes += 1;
                let one = params[KEYS_AT_ONCE].round() == ONE_KEY;
                // The one key, or a free key, or else the one that has been sounding longest.
                let oldest = |key: &&mut Key| if key.amp.idle() { 0 } else { key.started };
                let key = if one { &mut self.keys[0] } else { self.keys.iter_mut().min_by_key(oldest).unwrap() };
                let pitch = e.pitch as f32;
                let slides = params[GLIDE] > 0.0 && self.last_pitch > 0.0;
                if key.amp.idle() {
                    // Every note starts the same way, as a recording does.
                    for (i, tone) in key.tones.iter_mut().flatten().enumerate() {
                        *tone = Tone { phase: (i as f32 * 0.618_034).fract(), cycles: 0 };
                    }
                    let sampled = params[SAMPLED].round() == ON;
                    (key.slow, key.hiss) = (if sampled { 0.0 } else { self.slow }, 0x2545_F491);
                    (key.low, key.high, key.wait, key.kept) = (Ladder::default(), Filter::default(), 1.0, 0.0);
                    key.pitch = if slides { self.last_pitch } else { pitch };
                } else if !slides {
                    key.pitch = pitch;
                }
                (key.note, key.held, key.started) = (e.note, true, self.notes);
                (key.target, key.velocity, key.place) = (pitch, e.velocity, Place::default());
                (key.off, key.sweep) = (params[BEND_FROM], 1.0);
                (key.fade, key.cut) = (1.0, false);
                key.amp.on();
                self.last_pitch = pitch;
            }
            NOTE_OFF | ALL_NOTES_OFF => {
                for key in self.keys.iter_mut().filter(|k| k.held && (k.note == e.note || e.kind == ALL_NOTES_OFF)) {
                    key.held = false;
                    key.amp.off();
                }
            }
            NOTE_CUT => self.keys.iter_mut().filter(|k| k.note == e.note).for_each(|k| k.cut = true),
            NOTE_VOLUME => {
                self.keys.iter_mut().filter(|k| k.held && k.note == e.note).for_each(|k| k.velocity = e.velocity)
            }
            NOTE_PAN => {
                self.keys.iter_mut().filter(|k| k.held && k.note == e.note).for_each(|k| k.place.move_to(e.velocity))
            }
            _ => {}
        }
    }

    /// Adds every sounding key into the two sides.
    fn render(&mut self, left: &mut [f32], right: &mut [f32], params: &[f32]) {
        let rate = self.rate;
        let chord = CHORDS[(params[CHORD].round() as usize).min(CHORDS.len() - 1)];
        let voices = (params[UNISON_VOICES].round() as usize + 1).min(UNISON);
        let mut tuned = [[1.0; UNISON]; NOTES];
        for (of_note, note) in tuned.iter_mut().zip(chord) {
            for (v, ratio) in of_note.iter_mut().take(voices).enumerate() {
                // The voices of a note lie evenly between the two outer ones.
                let apart = if voices > 1 { 2.0 * v as f32 / (voices - 1) as f32 - 1.0 } else { 0.0 };
                *ratio = semitones(note + apart * params[DETUNE] / 100.0);
            }
        }
        let waves = Waves {
            saw: params[SAW],
            chopped: params[SAW_SHAPE].round() == CHOPPED,
            pulse: params[PULSE],
            sub: params[SUB],
            under: if params[SUB_OCTAVE].round() == TWO_DOWN { 4 } else { 2 },
            noise: params[NOISE],
            notes: chord.len(),
            voices,
            tuned,
            level: 1.0 / ((chord.len() * voices) as f32).sqrt(),
        };
        let sampled = params[SAMPLED].round() == ON;
        let steps = 2f32.powf(params[BITS].round() - 1.0);
        let glide = approach(params[GLIDE], rate);
        let cut = 1.0 / (CUT_MS * 0.001 * rate);
        let (pan, bends) = (approach(PAN_MS, rate), approach(BEND_MS, rate));
        if self.bend.is_nan() {
            self.bend = params[BEND];
        }
        let frames = left.len();
        for from in (0..frames).step_by(STEP) {
            let to = (from + STEP).min(frames);
            let bend = self.bend;
            for key in self.keys.iter_mut().filter(|k| !k.amp.idle()) {
                // A recording that is played faster has all its times shorter, and its
                // filter higher.
                let speed = if sampled { key.pitch * semitones(bend) / MIDDLE_C } else { 1.0 };
                let speed = speed.clamp(SPEEDS[0], SPEEDS[1]);
                let its = rate / speed;
                let amp = Shape::new(params[ATTACK], params[DECAY], params[SUSTAIN], params[RELEASE], its);
                let (falls, lets_go) = (approach(params[FILTER_DECAY], its), approach(params[RELEASE], its));
                let bends_in = approach(params[BEND_TIME], its);
                let slow = params[WIDTH_RATE] * speed / rate;
                let cutoff = params[CUTOFF] * 2f32.powf(params[FILTER_ENV] * key.sweep) * speed;
                key.low.set(cutoff.clamp(20.0, 20_000.0), MOST_RESONANCE * params[RESONANCE], rate);
                key.high.set((params[HIGH_PASS] * speed).clamp(20.0, 20_000.0), 0.0, rate);
                let takes = params[SAMPLE_RATE] * speed / rate;
                let mut bend = bend;
                for (left, right) in left[from..to].iter_mut().zip(&mut right[from..to]) {
                    bend += (params[BEND] - bend) * bends;
                    key.pitch += (key.target - key.pitch) * glide;
                    // The bend at the start of a note, and its fall after the key is let go.
                    let (off, over) = if key.held { (0.0, bends_in) } else { (params[FALL], lets_go) };
                    key.off += (off - key.off) * over;
                    let settles = if key.held { (params[FILTER_SUSTAIN], falls) } else { (0.0, lets_go) };
                    key.sweep += (settles.0 - key.sweep) * settles.1;
                    key.slow = (key.slow + slow).fract();
                    let moved = params[WIDTH] + params[WIDTH_MOVES] * WIDTH_MOVE * (4.0 * (key.slow - 0.5).abs() - 1.0);
                    let width = moved.clamp(WIDTHS[0], WIDTHS[1]);
                    let step = key.pitch * semitones(key.off + bend) / rate;
                    let mut raw = 0.0;
                    for (tones, tuned) in key.tones.iter_mut().zip(&waves.tuned).take(waves.notes) {
                        for (tone, tuned) in tones.iter_mut().zip(tuned).take(waves.voices) {
                            raw += tone.next((step * tuned).min(0.45), width, &waves);
                        }
                    }
                    key.hiss ^= key.hiss << 13;
                    key.hiss ^= key.hiss >> 17;
                    key.hiss ^= key.hiss << 5;
                    raw = raw * waves.level + waves.noise * ((key.hiss >> 8) as f32 / (1 << 23) as f32 - 1.0);
                    if key.cut {
                        key.fade -= cut;
                    }
                    if key.fade <= 0.0 {
                        key.amp = Envelope::default();
                        break;
                    }
                    let passed = key.high.next(key.low.next(INTO_FILTER * raw) / INTO_FILTER)[HIGH];
                    let mut sound = passed * key.amp.next(&amp) * key.velocity * key.fade;
                    if sampled {
                        // The sampler holds each sample until the next, with nothing
                        // between them, and has only so many levels.
                        key.wait += takes;
                        if key.wait >= 1.0 {
                            key.wait = key.wait.fract();
                            key.kept = (sound * steps).round() / steps;
                        }
                        sound = key.kept;
                    }
                    let sides = key.place.next(pan);
                    *left += sound * sides[0];
                    *right += sound * sides[1];
                }
            }
            for _ in from..to {
                self.bend += (params[BEND] - self.bend) * bends;
            }
            self.slow = (self.slow + (to - from) as f32 * params[WIDTH_RATE] / rate).fract();
        }
    }
}
