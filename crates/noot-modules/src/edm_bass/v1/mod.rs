//! EDM Bass: one bass note at a time, for the wobbles of dubstep, for bass drops, and for the
//! bounce basses of hard dance records. The research, the reasons and the figures are in
//! `design/EDM_BASS.md`.

use noot_dsp::{
    BAND, DelayLine, Envelope, Filter, Ladder, Oversampler, Place, Shape, SoftClip, approach, db_to_gain, edge,
    semitones,
};
use noot_module_api::*;
use std::f32::consts::{FRAC_PI_2, TAU};

/// An EDM bass sounds two octaves under its key. The keys in the middle of the keyboard, and
/// the octave that a pattern starts in, are then the notes of a bass.
pub const UNDER_KEY: f32 = 0.25;
/// A note that is cut, or that a new note takes the place of, fades out over this long, so
/// that it does not click.
const CUT_MS: f32 = 4.0;
/// With "punch" all the way up, the start of a note is this many times louder than the rest of
/// it. The hit is all but over after this long.
const PUNCH_MOST: f32 = 3.0;
const PUNCH_MS: f32 = 60.0;
/// The filter is worked out once for this many frames.
const STEP: usize = 16;
/// A sounding note that is moved between left and right takes this long to get there.
const PAN_MS: f32 = 5.0;
/// The wobble takes this long to follow a jump of its wave, so that a square does not click.
const WOBBLE_MS: f32 = 2.0;
/// How far the FM bends the tone with "fm" all the way up, in radians.
const FM_MOST: f32 = 8.0;
/// The most that the drive pushes the sound, in dB.
const DRIVE_DB: f32 = 40.0;
/// The sound goes into the drive and into the filter at this level, which leaves room for
/// the resonance, and it comes out of the filter as much louder.
const INTO: f32 = 0.5;
/// The most resonance: with more the filter would ring by itself.
const MOST_RESONANCE: f32 = 0.9;
/// The cutoff stays between these, in Hz.
const CUTOFFS: [f32; 2] = [20.0, 18_000.0];
/// How many beats one turn of the wobble takes, for each position of its rate.
pub const BEATS: [f32; 10] = [4.0, 2.0, 1.0, 0.75, 2.0 / 3.0, 0.5, 1.0 / 3.0, 0.25, 1.0 / 6.0, 0.125];
/// The vowels of the vowel filter, from the lowest cutoff to the highest: oo, oh, ah, eh
/// and ee. For each, the three tones that the mouth lets through, in Hz. They are those of
/// a bass singer.
pub const VOWELS: [[f32; 3]; 5] = [
    [350.0, 600.0, 2400.0],
    [400.0, 750.0, 2400.0],
    [600.0, 1040.0, 2250.0],
    [400.0, 1620.0, 2400.0],
    [250.0, 1750.0, 2600.0],
];
/// How loud each of the three tones of a vowel is.
const VOWEL_LEVELS: [f32; 3] = [1.0, 0.5, 0.25];
/// The cutoff that gives the first vowel, in Hz, and how many octaves over it the last one is.
pub const VOWELS_FROM: f32 = 100.0;
pub const VOWEL_OCTAVES: f32 = 6.0;
/// How narrow the tones of a vowel are: their pitch divided by their width, with no
/// resonance and with all of it.
const VOWEL_NARROW: [f32; 2] = [2.0, 20.0];
/// The vowel filter lets little through. This makes it about as loud as the others.
const VOWEL_GAIN: f32 = 3.0;

pub const SAW: usize = 0;
pub const SQUARE: usize = 1;
pub const DETUNE: usize = 2;
pub const FM_TONE: usize = 3;
pub const FM: usize = 4;
pub const FM_RATIO: usize = 5;
pub const FM_ENV: usize = 6;
pub const SUB: usize = 7;
pub const SUB_OCTAVE: usize = 8;
pub const BEND_FROM: usize = 9;
pub const BEND_TIME: usize = 10;
pub const GLIDE: usize = 11;
pub const FILTER: usize = 12;
pub const CUTOFF: usize = 13;
pub const RESONANCE: usize = 14;
pub const FILTER_ENV: usize = 15;
pub const ENV_DECAY: usize = 16;
pub const ENV_SUSTAIN: usize = 17;
pub const WOBBLE: usize = 18;
pub const WOBBLE_RATE: usize = 19;
pub const WOBBLE_SHAPE: usize = 20;
pub const WOBBLE_FM: usize = 21;
pub const DRIVE: usize = 22;
pub const DRIVE_TYPE: usize = 23;
pub const DRIVE_PLACE: usize = 24;
pub const ATTACK: usize = 25;
pub const DECAY: usize = 26;
pub const SUSTAIN: usize = 27;
pub const RELEASE: usize = 28;
pub const VOLUME: usize = 29;
pub const PUNCH: usize = 30;

/// The positions of the switches.
pub const ONE_DOWN: f32 = 1.0;
pub const LOW_PASS: f32 = 0.0;
pub const BAND_PASS: f32 = 1.0;
pub const VOWEL: f32 = 2.0;
pub const FOUR_BEATS: f32 = 0.0;
pub const TWO_BEATS: f32 = 1.0;
pub const ONE_BEAT: f32 = 2.0;
pub const THREE_QUARTERS: f32 = 3.0;
pub const TWO_THIRDS: f32 = 4.0;
pub const HALF_BEAT: f32 = 5.0;
pub const THIRD_BEAT: f32 = 6.0;
pub const QUARTER_BEAT: f32 = 7.0;
pub const SIXTH_BEAT: f32 = 8.0;
pub const EIGHTH_BEAT: f32 = 9.0;
pub const SINE: f32 = 0.0;
pub const TRIANGLE: f32 = 1.0;
pub const RAMP_UP: f32 = 2.0;
pub const RAMP_DOWN: f32 = 3.0;
pub const STEPS: f32 = 4.0;
pub const SOFT: f32 = 0.0;
pub const HARD: f32 = 1.0;
pub const FOLD: f32 = 2.0;
pub const AFTER_FILTER: f32 = 0.0;
pub const BEFORE_FILTER: f32 = 1.0;

const SUB_OCTAVES: [Str; 2] = [Str::new("0"), Str::new("-1")];
const FILTERS: [Str; 3] = [Str::new("low pass"), Str::new("band pass"), Str::new("vowel")];
const RATES: [Str; 10] = [
    Str::new("4 beats"),
    Str::new("2 beats"),
    Str::new("1 beat"),
    Str::new("3/4 beat"),
    Str::new("2/3 beat"),
    Str::new("1/2 beat"),
    Str::new("1/3 beat"),
    Str::new("1/4 beat"),
    Str::new("1/6 beat"),
    Str::new("1/8 beat"),
];
const SHAPES: [Str; 5] =
    [Str::new("sine"), Str::new("triangle"), Str::new("ramp up"), Str::new("ramp down"), Str::new("square")];
const DRIVES: [Str; 3] = [Str::new("soft"), Str::new("hard"), Str::new("fold")];
const PLACES: [Str; 2] = [Str::new("after filter"), Str::new("before filter")];

/// What the settings come to for the waves of a note, worked out once for a stretch.
struct Waves {
    saw: f32,
    square: f32,
    /// The pitch of each of the two saws and squares, as a ratio to the note.
    tuned: [f32; 2],
    fm_tone: f32,
    /// The pitch of the wave that bends the FM tone, and of the sub, as ratios to the note.
    ratio: f32,
    under: f32,
}

/// The waves of one note. Where each of them is in its turn, from 0 to 1.
#[derive(Clone, Copy, Default)]
struct Tone {
    pair: [f32; 2],
    sine: f32,
    bender: f32,
    sub: f32,
    pitch: f32,
    target: f32,
    /// Falls from 1 to 0 while a note that a new one took the place of dies away.
    fade: f32,
    fading: bool,
}

impl Tone {
    /// A note that starts now. Every note starts the same way: each wave at the place where
    /// it goes up through the middle.
    fn at(pitch: f32) -> Self {
        Self { pair: [0.5; 2], pitch, target: pitch, fade: 1.0, ..Self::default() }
    }

    /// The next sample of what goes through the filter and the drive, and of the sub.
    /// `step` is the frequency divided by the sample rate, and `bend` is how far the FM
    /// bends the tone now, in radians.
    fn next(&mut self, step: f32, bend: f32, waves: &Waves) -> (f32, f32) {
        let bender = (TAU * self.bender).sin();
        let mut sound = waves.fm_tone * (TAU * self.sine + bend * bender).sin();
        self.bender = (self.bender + (step * waves.ratio).min(0.45)).fract();
        self.sine = (self.sine + step.min(0.45)).fract();
        for (phase, tuned) in self.pair.iter_mut().zip(waves.tuned) {
            let (t, step) = (*phase, (step * tuned).min(0.45));
            let saw = 2.0 * t - 1.0 - edge(t, step);
            // The square is low and then high, so that its overtones add to those of the saw.
            // The other way up, a saw and half as much square leave only a saw an octave up.
            let square = (if t < 0.5 { -1.0 } else { 1.0 }) - edge(t, step) + edge((t + 0.5).fract(), step);
            sound += 0.5 * (waves.saw * saw + waves.square * square);
            *phase = (t + step).fract();
        }
        let sub = (TAU * self.sub).sin();
        self.sub = (self.sub + (step * waves.under).min(0.45)).fract();
        (sound, sub)
    }
}

/// Where the wave of the wobble is, from 0 (the cutoff as it is set) to 1 (as far over it
/// as the wobble goes), `at` of the way round its turn. The waves that rise start at 0.
fn wobble(shape: f32, at: f32) -> f32 {
    match shape {
        TRIANGLE => 1.0 - (2.0 * at - 1.0).abs(),
        RAMP_UP => at,
        RAMP_DOWN => 1.0 - at,
        STEPS => {
            if at < 0.5 {
                1.0
            } else {
                0.0
            }
        }
        _ => 0.5 - 0.5 * (TAU * at).cos(),
    }
}

/// The three tones of the vowel that a cutoff gives, in Hz.
pub fn vowel_at(cutoff: f32) -> [f32; 3] {
    let last = (VOWELS.len() - 1) as f32;
    let along = ((cutoff / VOWELS_FROM).log2() / VOWEL_OCTAVES).clamp(0.0, 1.0) * last;
    let from = (along as usize).min(VOWELS.len() - 2);
    let share = along - from as f32;
    std::array::from_fn(|tone| VOWELS[from][tone] * (VOWELS[from + 1][tone] / VOWELS[from][tone]).powf(share))
}

/// A bass synth for one note at a time.
pub struct EdmBass {
    rate: f32,
    /// The tempo of the song, in beats a minute.
    tempo: f32,
    /// The note that sounds, and the one it took the place of.
    tones: [Tone; 2],
    note: u32,
    held: bool,
    velocity: f32,
    place: Place,
    amp: Envelope,
    /// The envelope of the filter and of the FM: it starts at 1 and falls.
    sweep: f32,
    /// How far the pitch is from the note, in semitones: the bend at its start.
    off: f32,
    /// Where the wobble is in its turn, from 0 to 1, and its wave, made smooth.
    turn: f32,
    wobbled: f32,
    low: Ladder,
    band: Filter,
    vowels: [Filter; 3],
    over: Oversampler,
    clip: SoftClip,
    /// The sub, held back for as long as the drive takes, so that the two stay in step.
    kept: DelayLine,
    /// The hit at the start of a note: it starts at 1 and falls fast.
    hit: f32,
    /// Falls from 1 to 0 while a note is being cut.
    fade: f32,
    cut: bool,
    /// The volume as it is now. None until the first sound, so that it is not faded in.
    gain: Option<f32>,
}

impl Module for EdmBass {
    const DESCRIPTOR: Descriptor =
        Descriptor::new("noot.edm_bass", "EDM Bass").outputs(&[Port::stereo("out")]).params(&[
            Param::new("saw", "", 0.0, 1.0, 1.0),
            Param::new("square", "", 0.0, 1.0, 0.5),
            Param::new("detune", "cents", 0.0, 50.0, 8.0),
            Param::new("fm tone", "", 0.0, 1.0, 0.0),
            Param::new("fm", "", 0.0, 1.0, 0.3),
            Param::new("fm ratio", "x", 0.5, 8.0, 2.0),
            Param::new("fm env", "", 0.0, 1.0, 0.0),
            Param::new("sub", "", 0.0, 1.0, 0.7),
            Param::switch("sub octave", &SUB_OCTAVES, 0),
            Param::new("bend from", "semitones", -24.0, 48.0, 0.0),
            Param::new("bend time", "ms", 1.0, 8000.0, 60.0).exponential(),
            Param::new("glide", "ms", 0.0, 2000.0, 0.0),
            Param::switch("filter", &FILTERS, 0),
            Param::new("cutoff", "Hz", 20.0, 20_000.0, 150.0).exponential(),
            Param::new("resonance", "", 0.0, 1.0, 0.3),
            Param::new("filter env", "octaves", -5.0, 5.0, 0.0),
            Param::new("env decay", "ms", 1.0, 5000.0, 200.0).exponential(),
            Param::new("env sustain", "", 0.0, 1.0, 0.0),
            Param::new("wobble", "octaves", 0.0, 6.0, 4.0),
            Param::switch("wobble rate", &RATES, HALF_BEAT as usize),
            Param::switch("wobble shape", &SHAPES, 0),
            Param::new("wobble fm", "", 0.0, 1.0, 0.0),
            Param::new("drive", "", 0.0, 1.0, 0.3),
            Param::switch("drive type", &DRIVES, 0),
            Param::switch("drive place", &PLACES, 0),
            Param::new("attack", "ms", 0.5, 2000.0, 2.0).exponential(),
            Param::new("decay", "ms", 1.0, 10_000.0, 500.0).exponential(),
            Param::new("sustain", "", 0.0, 1.0, 1.0),
            Param::new("release", "ms", 1.0, 5000.0, 80.0).exponential(),
            Param::new("volume", "dB", -60.0, 6.0, -16.0),
            Param::new("punch", "", 0.0, 1.0, 0.0),
        ]);
    const HELP: Help = Help::new(
        "A bass synth for dance music. It plays one note at a time, two octaves under its key, so the keys in the \
         middle are bass notes. Its sound is two saws, two squares and an FM \
         tone, through a filter and a drive, with a clean sub under them that goes round both. The wobble opens \
         and shuts the filter in time with the song: this is the bass of dubstep. A long bend from a high note is a \
         bass drop. The FM tone with a fast envelope is the donk of bounce records. Drag the dot in the pad: across \
         is how fast the wobble is, and up is how far it goes.",
        &[
            Str::new("The level of the two saws."),
            Str::new("The level of the two squares."),
            Str::new(
                "How far the two saws and the two squares are from the note, one above it and one under it, in cents. \
                 At 0 they are one. 30 is a Reese bass.",
            ),
            Str::new("The level of the FM tone: a sine that a second sine bends."),
            Str::new("How far the second sine bends the FM tone. At 0 the tone is a plain sine."),
            Str::new(
                "The pitch of the second sine, in times the note. 1 is bright, 2 is hollow, and a number that is not \
                 whole is like metal.",
            ),
            Str::new(
                "How much more the FM tone is bent at the start of a note. The envelope takes it away again: this is \
                 the knock of a donk.",
            ),
            Str::new("The level of the sub: a sine that goes round the filter and the drive, and so stays clean."),
            Str::new("Where the sub is: at the note, or an octave under it."),
            Str::new(
                "Where a note starts, in semitones from its pitch. A little over 0 is the punch of a kick. Far over 0 \
                 with a long bend time is a bass drop.",
            ),
            Str::new(
                "How long a note takes to come to its pitch from where it started. Hold it in beats for a drop that \
                 lands on the bar.",
            ),
            Str::new(
                "How long the pitch takes to slide from one note to the next, where the first still sounds. 0 is no \
                 slide.",
            ),
            Str::new(
                "Low-pass takes the high end away. Band-pass keeps what is around the cutoff. Vowel is a mouth: a low \
                 cutoff is oo, then come oh, ah and eh, and a high cutoff is ee.",
            ),
            Str::new("Where the filter is with the wobble and the envelope at rest. The wobble opens it from here."),
            Str::new("How much the filter rings at its cutoff. In the vowel filter: how clear the vowel is."),
            Str::new(
                "How far the envelope moves the cutoff at the start of a note, in octaves. Below 0 it moves it down.",
            ),
            Str::new("How long the envelope of the filter and of the FM takes to fall."),
            Str::new("Where that envelope settles while the key is held: 0 is at rest, 1 is where it started."),
            Str::new("How far the wobble opens the filter, in octaves over the cutoff. At 0 there is no wobble."),
            Str::new(
                "How long one turn of the wobble takes, in beats of the song. It starts again with each note. Set it \
                 note by note from a pattern or an automation track.",
            ),
            Str::new(
                "The wave of the wobble. Sine, triangle and ramp up start shut and open. Ramp down and square start \
                 open.",
            ),
            Str::new("How far the wobble bends the FM tone as well. This is a growl."),
            Str::new("How hard the sound is pushed into the drive."),
            Str::new("Soft rounds the peaks off. Hard cuts them off flat. Fold turns them back on themselves."),
            Str::new(
                "After the filter, the drive is fed by what the filter lets through, and it screams where the filter \
                 rings. Before the filter, the filter smooths what the drive makes.",
            ),
            Str::new("How long a note takes to reach full volume. A tenth of a second or more is a reverse bass."),
            Str::new("How long it then takes to fall to the sustain level."),
            Str::new("The level a held note settles at."),
            Str::new("How long a note takes to die away after its key is let go."),
            Str::new("How loud the module is."),
            Str::new(
                "The hit at the start of a note: how much louder its first moment is than the rest of it. All the \
                 way up, the note starts four times as loud and is back at its level after a twentieth of a second.",
            ),
        ],
    );
    const LISTING: Listing = Listing::new(group::SYNTH);
    const PARTS: &'static [Part] = &[
        Part::pad("how fast and how far", &[WOBBLE_RATE as u32, WOBBLE as u32]),
        // Under the pad, with no name of its own.
        Part::group(
            "how fast and how far",
            &[WOBBLE_RATE as u32, WOBBLE_SHAPE as u32, WOBBLE as u32, WOBBLE_FM as u32],
        ),
        Part::group("oscillators", &[SUB_OCTAVE as u32, SAW as u32, SQUARE as u32, DETUNE as u32, SUB as u32]),
        Part::group("fm", &[FM as u32, FM_RATIO as u32, FM_ENV as u32, FM_TONE as u32]),
        Part::group("bend", &[BEND_FROM as u32, BEND_TIME as u32, GLIDE as u32]),
        Part::group(
            "filter",
            &[FILTER as u32, CUTOFF as u32, RESONANCE as u32, FILTER_ENV as u32, ENV_DECAY as u32, ENV_SUSTAIN as u32],
        ),
        Part::group("drive", &[DRIVE_TYPE as u32, DRIVE_PLACE as u32, DRIVE as u32]),
        Part::envelope("volume envelope", &[ATTACK as u32, DECAY as u32, SUSTAIN as u32, RELEASE as u32]),
        Part::group("volume envelope", &[ATTACK as u32, DECAY as u32, SUSTAIN as u32, RELEASE as u32]),
    ];
    const PRESETS: &'static [Preset] = &[
        // A new module is this one.
        Preset::new("Wobble", &[]),
        Preset::new(
            "FM wobble",
            &[
                Set::new(SAW, 0.0),
                Set::new(SQUARE, 0.0),
                Set::new(FM_TONE, 1.0),
                Set::new(FM, 0.35),
                Set::new(FM_RATIO, 0.5),
                Set::new(CUTOFF, 100.0),
                Set::new(WOBBLE, 6.0),
                Set::new(DRIVE, 0.4),
                Set::new(VOLUME, -12.0),
            ],
        ),
        Preset::new(
            "Growl",
            &[
                Set::new(SAW, 0.3),
                Set::new(SQUARE, 0.0),
                Set::new(FM_TONE, 1.0),
                Set::new(FM, 0.15),
                Set::new(FM_RATIO, 3.0),
                Set::new(SUB, 0.8),
                Set::new(FILTER, BAND_PASS),
                Set::new(CUTOFF, 250.0),
                Set::new(RESONANCE, 0.5),
                Set::new(WOBBLE, 3.0),
                Set::new(WOBBLE_SHAPE, RAMP_DOWN),
                Set::new(WOBBLE_FM, 0.6),
                Set::new(DRIVE, 0.6),
                Set::new(DRIVE_TYPE, HARD),
                Set::new(VOLUME, -15.0),
            ],
        ),
        Preset::new(
            "Talking",
            &[
                Set::new(SQUARE, 0.3),
                Set::new(SUB, 0.8),
                Set::new(FILTER, VOWEL),
                Set::new(CUTOFF, 200.0),
                Set::new(RESONANCE, 0.5),
                Set::new(WOBBLE, 4.5),
                Set::new(WOBBLE_RATE, ONE_BEAT),
                Set::new(WOBBLE_SHAPE, TRIANGLE),
                Set::new(DRIVE, 0.4),
                Set::new(VOLUME, -12.0),
            ],
        ),
        Preset::new(
            "Warp",
            &[
                Set::new(SQUARE, 0.0),
                Set::new(DETUNE, 20.0),
                Set::new(SUB, 0.6),
                Set::new(GLIDE, 80.0),
                Set::new(CUTOFF, 120.0),
                Set::new(RESONANCE, 0.4),
                Set::new(WOBBLE, 3.5),
                Set::new(WOBBLE_RATE, THREE_QUARTERS),
                Set::new(DRIVE, 0.2),
                Set::new(VOLUME, -12.0),
            ],
        ),
        Preset::new(
            "Sub drop",
            &[
                Set::new(SAW, 0.0),
                Set::new(SQUARE, 0.0),
                Set::new(FM_TONE, 1.0),
                Set::new(FM, 0.0),
                Set::new(SUB, 1.0),
                Set::new(BEND_FROM, 24.0),
                Set::new(BEND_TIME, 3000.0),
                Set::new(CUTOFF, 18_000.0),
                Set::new(RESONANCE, 0.0),
                Set::new(WOBBLE, 0.0),
                Set::new(DRIVE, 0.35),
                Set::new(ATTACK, 5.0),
                Set::new(DECAY, 6000.0),
                Set::new(SUSTAIN, 0.0),
                Set::new(RELEASE, 1500.0),
                Set::new(VOLUME, -17.0),
            ],
        ),
        Preset::new(
            "808",
            &[
                Set::new(SAW, 0.0),
                Set::new(SQUARE, 0.0),
                Set::new(FM_TONE, 1.0),
                Set::new(FM, 0.0),
                Set::new(SUB, 0.6),
                Set::new(BEND_FROM, 12.0),
                Set::new(BEND_TIME, 45.0),
                Set::new(CUTOFF, 18_000.0),
                Set::new(RESONANCE, 0.0),
                Set::new(WOBBLE, 0.0),
                Set::new(DRIVE, 0.55),
                Set::new(ATTACK, 1.0),
                Set::new(DECAY, 1500.0),
                Set::new(SUSTAIN, 0.0),
                Set::new(RELEASE, 200.0),
                Set::new(VOLUME, -15.0),
            ],
        ),
        Preset::new(
            "Donk",
            &[
                Set::new(SAW, 0.0),
                Set::new(SQUARE, 0.0),
                Set::new(FM_TONE, 1.0),
                Set::new(FM, 0.1),
                Set::new(FM_ENV, 0.55),
                Set::new(SUB, 0.35),
                Set::new(BEND_FROM, 7.0),
                Set::new(BEND_TIME, 30.0),
                Set::new(CUTOFF, 4000.0),
                Set::new(RESONANCE, 0.1),
                Set::new(ENV_DECAY, 70.0),
                Set::new(WOBBLE, 0.0),
                Set::new(DRIVE, 0.45),
                Set::new(ATTACK, 0.5),
                Set::new(DECAY, 450.0),
                Set::new(SUSTAIN, 0.0),
                Set::new(RELEASE, 60.0),
                Set::new(VOLUME, -13.0),
                Set::new(PUNCH, 0.4),
            ],
        ),
        Preset::new(
            "Hardbass",
            &[
                Set::new(SAW, 0.0),
                Set::new(SQUARE, 0.0),
                Set::new(FM_TONE, 1.0),
                Set::new(FM, 0.2),
                Set::new(FM_RATIO, 3.0),
                Set::new(FM_ENV, 0.6),
                Set::new(SUB, 0.6),
                Set::new(BEND_FROM, 12.0),
                Set::new(BEND_TIME, 30.0),
                Set::new(CUTOFF, 5000.0),
                Set::new(RESONANCE, 0.1),
                Set::new(ENV_DECAY, 60.0),
                Set::new(WOBBLE, 0.0),
                Set::new(DRIVE, 0.6),
                Set::new(DRIVE_TYPE, HARD),
                Set::new(ATTACK, 0.5),
                Set::new(DECAY, 350.0),
                Set::new(SUSTAIN, 0.0),
                Set::new(RELEASE, 60.0),
                Set::new(VOLUME, -13.0),
                Set::new(PUNCH, 0.25),
            ],
        ),
        Preset::new(
            "Organ bass",
            &[
                Set::new(SAW, 0.15),
                Set::new(SQUARE, 0.0),
                Set::new(DETUNE, 0.0),
                Set::new(FM_TONE, 1.0),
                Set::new(FM, 0.15),
                Set::new(FM_RATIO, 7.0),
                Set::new(FM_ENV, 0.1),
                Set::new(SUB, 0.5),
                Set::new(CUTOFF, 500.0),
                Set::new(RESONANCE, 0.1),
                Set::new(FILTER_ENV, 2.5),
                Set::new(ENV_DECAY, 350.0),
                Set::new(WOBBLE, 0.0),
                Set::new(DRIVE, 0.15),
                Set::new(ATTACK, 1.0),
                Set::new(DECAY, 800.0),
                Set::new(SUSTAIN, 0.6),
                Set::new(VOLUME, -11.0),
            ],
        ),
        Preset::new(
            "Reverse bass",
            &[
                Set::new(SQUARE, 0.3),
                Set::new(DETUNE, 5.0),
                Set::new(SUB, 0.5),
                Set::new(CUTOFF, 300.0),
                Set::new(RESONANCE, 0.2),
                Set::new(WOBBLE, 0.0),
                Set::new(DRIVE, 0.35),
                Set::new(DRIVE_PLACE, BEFORE_FILTER),
                Set::new(ATTACK, 130.0),
                Set::new(DECAY, 150.0),
                Set::new(SUSTAIN, 0.0),
                Set::new(RELEASE, 30.0),
                Set::new(VOLUME, -11.0),
            ],
        ),
        Preset::new(
            "Hard kick",
            &[
                Set::new(SAW, 0.0),
                Set::new(SQUARE, 0.0),
                Set::new(FM_TONE, 1.0),
                Set::new(FM, 0.1),
                Set::new(FM_RATIO, 1.0),
                Set::new(SUB, 0.6),
                Set::new(BEND_FROM, 30.0),
                Set::new(BEND_TIME, 150.0),
                Set::new(CUTOFF, 2500.0),
                Set::new(RESONANCE, 0.25),
                Set::new(WOBBLE, 0.0),
                Set::new(DRIVE, 0.75),
                Set::new(DRIVE_TYPE, HARD),
                Set::new(DRIVE_PLACE, BEFORE_FILTER),
                Set::new(ATTACK, 0.5),
                Set::new(DECAY, 700.0),
                Set::new(SUSTAIN, 0.5),
                Set::new(RELEASE, 120.0),
                Set::new(VOLUME, -14.0),
            ],
        ),
    ];

    fn new() -> Self {
        Self {
            rate: 48_000.0,
            tempo: 120.0,
            tones: [Tone::default(); 2],
            note: 0,
            held: false,
            velocity: 0.0,
            place: Place::default(),
            amp: Envelope::default(),
            sweep: 0.0,
            off: 0.0,
            turn: 0.0,
            wobbled: 0.0,
            low: Ladder::default(),
            band: Filter::default(),
            vowels: [Filter::default(); 3],
            over: Oversampler::new(),
            clip: SoftClip::default(),
            kept: DelayLine::new(Oversampler::LATE),
            hit: 0.0,
            fade: 1.0,
            cut: false,
            gain: None,
        }
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.rate = sample_rate as f32;
    }

    fn process(&mut self, p: &mut Process) {
        self.tempo = p.song.tempo.max(1.0) as f32;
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

        let target = db_to_gain(p.params[VOLUME]);
        let glide = approach(20.0, self.rate);
        let mut gain = self.gain.unwrap_or(target);
        for (l, r) in left.iter_mut().zip(right) {
            gain += (target - gain) * glide;
            *l *= gain;
            *r *= gain;
        }
        self.gain = Some(gain);
    }

    fn latency(&self) -> usize {
        Oversampler::LATE
    }
}

impl EdmBass {
    fn event(&mut self, e: &Event, params: &[f32]) {
        match e.kind {
            NOTE_ON => {
                let (pitch, sounds) = (UNDER_KEY * e.pitch as f32, !self.amp.idle());
                if sounds && !self.cut && params[GLIDE] > 0.0 {
                    self.tones[0].target = pitch;
                } else {
                    // The note before dies away fast under the new one, which starts as
                    // every note does.
                    self.tones[1] = Tone { fading: true, fade: if sounds { self.fade } else { 0.0 }, ..self.tones[0] };
                    self.tones[0] = Tone::at(pitch);
                }
                if !sounds {
                    (self.low, self.band, self.vowels) = (Ladder::default(), Filter::default(), [Filter::default(); 3]);
                    self.clip = SoftClip::default();
                    self.over.clear();
                    self.kept.clear();
                }
                (self.note, self.held, self.velocity, self.place) = (e.note, true, e.velocity, Place::default());
                (self.off, self.sweep, self.turn, self.hit) = (params[BEND_FROM], 1.0, 0.0, 1.0);
                self.wobbled = wobble(params[WOBBLE_SHAPE].round(), 0.0);
                (self.fade, self.cut) = (1.0, false);
                self.amp.on();
            }
            NOTE_OFF if e.note == self.note && self.held => {
                self.held = false;
                self.amp.off();
            }
            ALL_NOTES_OFF => {
                self.held = false;
                self.amp.off();
            }
            NOTE_CUT if e.note == self.note => self.cut = true,
            NOTE_VOLUME if e.note == self.note && self.held => self.velocity = e.velocity,
            NOTE_PAN if e.note == self.note && self.held => self.place.move_to(e.velocity),
            _ => {}
        }
    }

    /// Adds the note that sounds into the two sides.
    fn render(&mut self, left: &mut [f32], right: &mut [f32], params: &[f32]) {
        if self.amp.idle() {
            return;
        }
        let rate = self.rate;
        let apart = semitones(params[DETUNE] / 100.0);
        let waves = Waves {
            saw: params[SAW],
            square: params[SQUARE],
            tuned: [apart, 1.0 / apart],
            fm_tone: params[FM_TONE],
            ratio: params[FM_RATIO],
            under: if params[SUB_OCTAVE].round() == ONE_DOWN { 0.5 } else { 1.0 },
        };
        let amp = Shape::new(params[ATTACK], params[DECAY], params[SUSTAIN], params[RELEASE], rate);
        let (falls, lets_go) = (approach(params[ENV_DECAY], rate), approach(params[RELEASE], rate));
        let (bends_in, glide) = (approach(params[BEND_TIME], rate), approach(params[GLIDE], rate));
        let cut = 1.0 / (CUT_MS * 0.001 * rate);
        let (pan, smooth) = (approach(PAN_MS, rate), approach(WOBBLE_MS, rate));
        let (punch, hit_ends) = (PUNCH_MOST * params[PUNCH], approach(PUNCH_MS, rate));
        let beats = BEATS[(params[WOBBLE_RATE].round() as usize).min(BEATS.len() - 1)];
        let turns = self.tempo / (60.0 * beats * rate);
        let shape = params[WOBBLE_SHAPE].round();
        let kind = params[FILTER].round();
        let before = params[DRIVE_PLACE].round() == BEFORE_FILTER;
        let (push, drive) = (db_to_gain(DRIVE_DB * params[DRIVE]), params[DRIVE_TYPE].round());
        let narrow = VOWEL_NARROW[0] * (VOWEL_NARROW[1] / VOWEL_NARROW[0]).powf(params[RESONANCE]);
        let frames = left.len();
        for from in (0..frames).step_by(STEP) {
            let to = (from + STEP).min(frames);
            let octaves = params[FILTER_ENV] * self.sweep + params[WOBBLE] * self.wobbled;
            let cutoff = (params[CUTOFF] * 2f32.powf(octaves)).clamp(CUTOFFS[0], CUTOFFS[1]);
            if kind == VOWEL {
                for (filter, hz) in self.vowels.iter_mut().zip(vowel_at(cutoff)) {
                    filter.narrow(hz, hz / narrow, rate);
                }
            } else if kind == BAND_PASS {
                self.band.set(cutoff, params[RESONANCE], rate);
            } else {
                self.low.set(cutoff, MOST_RESONANCE * params[RESONANCE], rate);
            }
            for (left, right) in left[from..to].iter_mut().zip(&mut right[from..to]) {
                self.off -= self.off * bends_in;
                let settles = if self.held { (params[ENV_SUSTAIN], falls) } else { (0.0, lets_go) };
                self.sweep += (settles.0 - self.sweep) * settles.1;
                self.turn = (self.turn + turns).fract();
                self.wobbled += (wobble(shape, self.turn) - self.wobbled) * smooth;
                let bend = FM_MOST * (params[FM] + params[FM_ENV] * self.sweep + params[WOBBLE_FM] * self.wobbled);
                let bent = semitones(self.off) / rate;
                let (mut sound, mut sub) = (0.0, 0.0);
                for tone in self.tones.iter_mut().filter(|tone| tone.fade > 0.0) {
                    tone.pitch += (tone.target - tone.pitch) * glide;
                    let (its, under) = tone.next(tone.pitch * bent, bend, &waves);
                    sound += its * tone.fade;
                    sub += under * tone.fade;
                    if tone.fading {
                        tone.fade -= cut;
                    }
                }
                if self.cut {
                    self.fade -= cut;
                }
                if self.fade <= 0.0 {
                    self.amp = Envelope::default();
                    return;
                }
                let clip = &mut self.clip;
                let mut driven = |x: f32| {
                    self.over.next(x, |x| match drive {
                        HARD => (x * push).clamp(-1.0, 1.0),
                        FOLD => (x * push * FRAC_PI_2).sin(),
                        _ => clip.next(x * push, 0.0),
                    })
                };
                let (low, band, vowels) = (&mut self.low, &mut self.band, &mut self.vowels);
                let mut filtered = |x: f32| match kind {
                    VOWEL => {
                        let tones = vowels.iter_mut().zip(VOWEL_LEVELS).map(|(tone, level)| level * tone.next(x)[BAND]);
                        VOWEL_GAIN * tones.sum::<f32>()
                    }
                    BAND_PASS => band.next(x)[BAND],
                    _ => low.next(x),
                };
                let through =
                    if before { filtered(INTO * driven(INTO * sound)) / INTO } else { driven(filtered(INTO * sound)) };
                let whole = through + params[SUB] * self.kept.tap(Oversampler::LATE);
                self.kept.write(sub);
                let level = self.amp.next(&amp) * self.velocity * self.fade * (1.0 + punch * self.hit);
                self.hit -= self.hit * hit_ends;
                let sides = self.place.next(pan);
                *left += whole * level * sides[0];
                *right += whole * level * sides[1];
            }
        }
    }
}
