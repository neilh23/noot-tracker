use noot_dsp::{Bar, OVERTONES, Overtone, Place, Strike, approach, db_to_gain};
use noot_module_api::*;
use std::f32::consts::TAU;

const VOICES: usize = 16;
/// A voice that is cut fades out over this long, so that it does not click.
const CUT_MS: f32 = 4.0;
/// A sounding note that is moved between left and right takes this long to get there.
const PAN_MS: f32 = 5.0;
/// A bar that is damped, or a skin that a hand is put on, dies away in this long.
const DAMPED_S: f32 = 0.08;
/// A note that is played more softly is struck with a softer mallet, by up to this much: on
/// a bar, and on a skin.
const SOFTER: f32 = 0.5;
const SKIN_SOFTER: f32 = 0.4;
/// The overtones of a kettledrum are near its note, so a softer mallet takes little of them
/// away. A stroke that is less hard has less of them by this too: see `Kind::darker`.
const SKIN_DARKER: f32 = 0.75;
/// The most the motor takes away of the note itself, when its discs close the tubes.
const CLOSED: f32 = 0.7;
/// The skin is not struck nearer to its edge than this share of the way from the middle.
const EDGE: f32 = 0.95;
/// How much shorter a note of a kettledrum rings for each octave it is higher (1 is half as long).
const SKIN_FALLS: f32 = 0.5;
/// A kettledrum sounds an octave under its key. The keys of the middle octaves then play
/// the notes that the drums of an orchestra have, from the D that is 73 Hz to the A that
/// is 220 Hz.
pub const SKIN_UNDER_KEY: f32 = 0.5;

pub const TYPE: usize = 0;
pub const MALLET: usize = 1;
pub const AT: usize = 2;
pub const RING: usize = 3;
pub const TUBE: usize = 4;
pub const MOTOR_SPEED: usize = 5;
pub const MOTOR: usize = 6;
pub const KEY_UP: usize = 7;
pub const VOLUME: usize = 8;
pub const ROLL: usize = 9;
pub const ROLL_STEP: usize = 10;
pub const ROLL_ATTACK: usize = 11;
pub const ROLL_DECAY: usize = 12;
pub const ROLL_SUSTAIN: usize = 13;
pub const ROLL_RELEASE: usize = 14;

pub const MARIMBA: f32 = 0.0;
pub const XYLOPHONE: f32 = 1.0;
pub const VIBRAPHONE: f32 = 2.0;
pub const GLOCKENSPIEL: f32 = 3.0;
pub const CELESTA: f32 = 4.0;
pub const TUBULAR_BELLS: f32 = 5.0;
pub const TIMPANI: f32 = 6.0;
pub const STEELPAN: f32 = 7.0;
const TYPES: [Str; 8] = [
    Str::new("marimba"),
    Str::new("xylophone"),
    Str::new("vibraphone"),
    Str::new("glockenspiel"),
    Str::new("celesta"),
    Str::new("tubular bells"),
    Str::new("timpani"),
    Str::new("steelpan"),
];

pub const RINGS_ON: f32 = 0.0;
pub const DAMPS: f32 = 1.0;
const KEY_UPS: [Str; 2] = [Str::new("rings on"), Str::new("damps")];
const OFF_ON: [Str; 2] = [Str::new("off"), Str::new("on")];
/// A stroke of a roll that is weaker than this share of the stroke of its note is not played.
const FAINT: f32 = 0.01;

/// An instrument: its overtones, the first of which is the note itself, and how much
/// shorter a note rings for each octave it is higher (1 is half as long).
pub struct Kind {
    pub overtones: &'static [Overtone],
    pub falls: f32,
    /// How much darker a stroke is that is less hard, beyond what its softer mallet does.
    /// With 1, a stroke that is half as hard has half as much again of an overtone that is
    /// an octave above the loudest one. With 0 it has as much of every overtone.
    pub darker: f32,
}

/// How much there is of an overtone in a stroke that is this hard: see `Kind::darker`.
/// `over` is how many times the pitch of the loudest overtone it is.
fn left_of(over: f32, darker: f32, hard: f32) -> f32 {
    hard.powf(darker * over.log2().max(0.0))
}

const fn tone(ratio: f32, level: f32, ring: f32) -> Overtone {
    Overtone::new(ratio, level, ring)
}

/// The instruments with bars, plates or tubes, in the order of the type switch. A marimba and a vibraphone have bars
/// that are cut so that the first overtone is two octaves up. A xylophone has it a twelfth
/// up. The plates of a glockenspiel and of a celesta are plain bars of steel. The tubes of
/// tubular bells are heard an octave below their loudest overtones, so the note itself is
/// faint in them.
pub const KINDS: [Kind; 6] = [
    Kind {
        overtones: &[tone(1.0, 1.0, 1.3), tone(4.0, 0.35, 0.45), tone(10.0, 0.12, 0.15), tone(18.6, 0.04, 0.06)],
        falls: 0.85,
        darker: 0.0,
    },
    Kind {
        overtones: &[tone(1.0, 1.0, 0.7), tone(3.0, 0.5, 0.35), tone(6.7, 0.25, 0.15), tone(11.0, 0.1, 0.08)],
        falls: 0.85,
        darker: 0.0,
    },
    Kind {
        overtones: &[tone(1.0, 1.0, 7.0), tone(4.0, 0.25, 2.5), tone(10.0, 0.08, 1.0), tone(19.3, 0.02, 0.4)],
        falls: 0.4,
        darker: 0.0,
    },
    Kind {
        overtones: &[
            tone(1.0, 1.0, 6.0),
            tone(2.756, 0.45, 3.0),
            tone(5.404, 0.25, 1.5),
            tone(8.933, 0.12, 0.8),
            tone(13.34, 0.05, 0.4),
        ],
        falls: 0.5,
        darker: 0.0,
    },
    Kind { overtones: &[tone(1.0, 1.0, 3.0), tone(2.756, 0.12, 1.0), tone(5.404, 0.04, 0.4)], falls: 0.5, darker: 0.3 },
    Kind {
        overtones: &[
            tone(1.0, 0.15, 8.0),
            tone(2.0, 1.0, 9.0),
            tone(2.99, 0.8, 7.0),
            tone(4.17, 0.6, 5.0),
            tone(5.56, 0.35, 3.5),
            tone(7.14, 0.2, 2.5),
            tone(1.21, 0.2, 10.0),
            tone(0.617, 0.08, 10.0),
        ],
        falls: 0.3,
        darker: 0.2,
    },
];

/// One way the skin of a kettledrum moves: how many lines across it stay still and which
/// of the rings that stay still its edge is, where that is on the curve that gives its
/// shape, how many times the pitch of the note it sounds at, how loud it is where it moves
/// most, and how many seconds it rings at middle C.
pub struct Mode {
    pub lines: i32,
    pub zero: f64,
    pub ratio: f32,
    pub level: f32,
    pub ring: f32,
}

const fn mode(lines: i32, zero: f64, ratio: f32, level: f32, ring: f32) -> Mode {
    Mode { lines, zero, ratio, level, ring }
}

/// The eight ways of moving that are heard most. Their pitches are as measured on
/// kettledrums (Rossing, "The Science of Percussion Instruments"). The note that is heard
/// is the one with one line across the skin. The kettle and the air tune the ones with two,
/// three, four and five lines to a fifth, an octave, a tenth and a twelfth above it, which
/// is why the drum has a pitch. The ones with no line move the air in and out of the whole
/// skin, so they are loud for a moment and gone: that is the thump.
///
/// The levels and the times are not as measured. On a real drum the overtones ring for
/// longer than the note. With those times the end of a note was a fifth and an octave with
/// no note under them, as a bar of metal rings, and the drum was heard as metal. Here each
/// overtone dies away sooner than the one under it, and the two highest are faint: the end
/// of a note is the note itself.
pub const MODES: [Mode; 8] = [
    mode(0, 2.405, 0.85, 0.5, 0.18),
    mode(1, 3.832, 1.0, 1.0, 1.5),
    mode(2, 5.136, 1.51, 0.5, 1.1),
    mode(0, 5.520, 1.68, 0.15, 0.15),
    mode(3, 6.380, 1.99, 0.3, 0.8),
    mode(1, 7.016, 2.09, 0.1, 0.25),
    mode(4, 7.588, 2.44, 0.12, 0.4),
    mode(5, 8.771, 2.89, 0.06, 0.3),
];

/// The sub-bass of a kettledrum, which the "tube" setting brings out: a tone an octave under
/// the note. The note and the three overtones over it are the second to the fifth harmonic
/// of that tone, so it fits under them. A real kettledrum has no such tone: it is here to
/// give the drum weight. It moves as the note itself does and rings as long. With the
/// setting at 1 its level is this share of the level of the note.
pub const SUB: Mode = mode(1, 3.832, 0.5, 0.85, 1.5);

/// A note of a steelpan is a dent in a shell of steel. The tuner shapes it until its first
/// overtones are the octave and the twelfth of the note, so a pan sounds sweet where a
/// plain plate of steel clangs. The steel is thin, and a note that swings far bends it
/// more than it can follow: that feeds the octave and the twelfth, which grow for a moment
/// after the stroke, and more so in a note that is struck hard. That bloom is the sound of
/// the pan. (Rossing, "The Science of Percussion Instruments"; Achong, "The steelpan as a
/// system of non-linear mode-localized oscillators".)
///
/// Here the bloom is made of two tones at one pitch: one that rings long, and one that
/// rings short and pulls the other way. While the short one lasts, it hides a share of the
/// long one.
pub mod pan {
    /// How much shorter a note rings for each octave it is higher (1 is half as long).
    pub const FALLS: f32 = 0.7;
    /// How many seconds the note itself rings at middle C, and what rings as long.
    pub const RING: f32 = 1.6;
    /// The octave and the twelfth: how many times the note, how loud in a soft and in a
    /// hard stroke, and how long each rings.
    pub const BLOOMS: [(f32, f32, f32, f32); 2] = [(2.0, 0.25, 0.8, 1.2), (3.0, 0.06, 0.4, 0.8)];
    /// The share of a tone that blooms that is hidden at the stroke, and how long it takes
    /// to come out.
    pub const HIDDEN: f32 = 0.75;
    pub const COMES_OUT: f32 = 0.22;
    /// The octave over the octave, and the clang of the steel at the stroke: how many times
    /// the note, how loud in a hard stroke, and how long each rings.
    pub const TOP: (f32, f32, f32) = (4.0, 0.15, 0.4);
    pub const CLANG: (f32, f32, f32) = (6.27, 0.1, 0.1);
    /// The notes beside a note on the pan are a fourth and a fifth above it. They ring a
    /// little with it. With the "tube" setting at 1 each is this loud.
    pub const BESIDE: [f32; 2] = [1.3348, 1.4983];
    pub const BESIDE_LEVEL: f32 = 0.08;
}

/// The tones of a note of a steelpan that is struck this hard, at this place on the note
/// (0 is its middle and 1 its edge), with this much of the notes beside it.
fn pan_tones(velocity: f32, at: f32, beside: f32) -> [Overtone; 9] {
    // In the middle of a note there is the most of the note itself, and the least of its overtones.
    let (note, over) = (1.0 - 0.5 * at, 0.3 + 0.7 * at);
    let bloom = |(ratio, soft, hard, ring): (f32, f32, f32, f32)| {
        let level = over * (soft + (hard - soft) * velocity);
        [tone(ratio, level, ring), tone(ratio, -pan::HIDDEN * level, pan::COMES_OUT)]
    };
    let [octave, octave_hidden] = bloom(pan::BLOOMS[0]);
    let [twelfth, twelfth_hidden] = bloom(pan::BLOOMS[1]);
    let hard = |(ratio, level, ring): (f32, f32, f32)| tone(ratio, over * level * velocity * velocity, ring);
    let beside = |ratio: f32| tone(ratio, pan::BESIDE_LEVEL * beside, pan::RING);
    [
        tone(1.0, note, pan::RING),
        octave,
        octave_hidden,
        twelfth,
        twelfth_hidden,
        hard(pan::TOP),
        hard(pan::CLANG),
        beside(pan::BESIDE[0]),
        beside(pan::BESIDE[1]),
    ]
}

/// The most each shape moves anywhere on the skin, by its number of lines.
const MOST: [f64; 6] = [1.0, 0.5819, 0.4865, 0.4344, 0.3997, 0.3741];

/// The curve that gives the shape of a round skin (a Bessel function of the first kind).
fn curve(lines: i32, x: f64) -> f64 {
    let half = x / 2.0;
    let mut term = (1..=lines).fold(1.0, |term, n| term * half / n as f64);
    let mut sum = term;
    for k in 1..40 {
        term *= -half * half / (k as f64 * (k + lines) as f64);
        sum += term;
    }
    sum
}

/// How much a mode moves at a place on the skin: 0 is its middle and 1 its edge. Next to
/// the most it moves anywhere.
pub fn moves(mode: &Mode, at: f32) -> f32 {
    (curve(mode.lines, mode.zero * at as f64) / MOST[mode.lines as usize]).abs() as f32
}

/// The stroke of a note as it was asked for: the type of the instrument, its pitch, how
/// hard it is struck, and the mallet, the place, the ring and the tube that were set then.
/// The strokes of a roll are the same stroke again, weaker or as strong.
#[derive(Clone, Copy, Default)]
struct Stroke {
    kind: f32,
    hz: f32,
    velocity: f32,
    mallet: f32,
    at: f32,
    ring: f32,
    tube: f32,
}

/// The roll of a note: strokes that follow the stroke of the note at even steps.
#[derive(Clone, Copy)]
struct Roll {
    /// How many frames ago the note started, and in how many frames the next stroke falls.
    on_for: f32,
    next: f32,
    /// How many frames late the last stroke was (see `Bars::stroke`).
    late: f32,
    /// How strong the roll was when the key went up, and how many frames ago that was.
    let_go: Option<(f32, f32)>,
}

/// The settings of a roll, with the times in frames.
#[derive(Clone, Copy)]
struct Rolls {
    step: f32,
    attack: f32,
    decay: f32,
    sustain: f32,
    release: f32,
}

impl Roll {
    /// How strong the roll is now, against the stroke of the note: it comes in over the
    /// attack and falls to the sustain over the decay. From the moment the key goes up, it
    /// fades over the release.
    fn strength(&self, rolls: &Rolls) -> f32 {
        match self.let_go {
            Some((from, since)) => from * (1.0 - since / rolls.release).max(0.0),
            None if self.on_for < rolls.attack => self.on_for / rolls.attack,
            None => {
                let fallen = ((self.on_for - rolls.attack) / rolls.decay).min(1.0);
                1.0 - (1.0 - rolls.sustain) * fallen
            }
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Voice {
    note: u32,
    /// The key of the note: a second stroke on the same kettledrum goes to the same skin.
    step: i32,
    /// The key is still down.
    held: bool,
    /// Every note was told to stop: the bar is damped, whatever the switch says.
    stopped: bool,
    /// Counts up with every note, so the oldest voice can be found.
    started: u32,
    bar: Bar,
    /// It is the skin of a kettledrum. How hard it was struck is in what it does, and
    /// `velocity` is 1.
    skin: bool,
    /// The stroke of the note. On a skin, it has not met the skin yet if `waits` says in
    /// how many frames it does.
    stroke: Stroke,
    waits: Option<u32>,
    /// The roll of the note, for as long as it goes on.
    roll: Option<Roll>,
    velocity: f32,
    place: Place,
    /// Falls from 1 to 0 while a voice is being cut.
    fade: f32,
    cut: bool,
}

impl Voice {
    /// The stroke meets the bar or the skin, which goes on with what it was doing.
    /// `strength` is 1 for the stroke of the note, and less for a weaker stroke of its roll:
    /// that one is softer as well as quieter, as a note is that is played less hard.
    fn land(&mut self, strength: f32, rate: f32) {
        let Stroke { kind, hz, velocity, mallet, at, ring, tube } = self.stroke;
        let hard = velocity * strength;
        if self.skin {
            let modes: [Overtone; MODES.len() + 1] = std::array::from_fn(|number| match MODES.get(number) {
                Some(m) => Overtone::new(m.ratio, m.level * moves(m, at) * left_of(m.ratio, SKIN_DARKER, hard), m.ring),
                None => Overtone::new(SUB.ratio, SUB.level * tube * moves(&SUB, at), SUB.ring),
            });
            let mallet = mallet - SKIN_SOFTER * (1.0 - hard);
            let strike = Strike { mallet, at: 0.0, tube: 0.0, ring, falls: SKIN_FALLS };
            self.bar.strike_again(hz, hard, &modes, &strike, rate);
            self.waits = None;
            return;
        }
        // How hard a bar was struck is in how loud its voice is (`velocity`), so that the
        // volume of a note that rings can be changed.
        let mallet = mallet - SOFTER * (1.0 - hard);
        if kind == STEELPAN {
            let strike = Strike { mallet, at: 0.0, tube: 0.0, ring, falls: pan::FALLS };
            self.bar.strike_again(hz, strength, &pan_tones(hard, at, tube), &strike, rate);
        } else {
            let kind = &KINDS[(kind as usize).min(KINDS.len() - 1)];
            let strike = Strike { mallet, at, tube, ring, falls: kind.falls };
            let loudest = kind.overtones.iter().max_by(|a, b| a.level.total_cmp(&b.level)).unwrap().ratio;
            let mut tones = [tone(1.0, 0.0, 1.0); OVERTONES];
            for (tone, overtone) in tones.iter_mut().zip(kind.overtones) {
                let level = overtone.level * left_of(overtone.ratio / loudest, kind.darker, hard);
                *tone = Overtone { level, ..*overtone };
            }
            self.bar.strike_on(hz, strength, &tones[..kind.overtones.len()], &strike, rate);
        }
    }

    /// Nothing sounds in it and nothing will: a new note can have it.
    fn free(&self) -> bool {
        self.bar.quiet() && self.roll.is_none()
    }
}

/// A number from 0 to 1 that nothing can tell from chance.
fn chance(seed: &mut u32) -> f32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 17;
    *seed ^= *seed << 5;
    (*seed >> 8) as f32 / (1 << 24) as f32
}

/// Bars, plates, tubes and kettledrums that are struck with a mallet, worked out from a model.
pub struct Bars {
    rate: f32,
    voices: [Voice; VOICES],
    notes: u32,
    /// Where the discs of the motor are in their turn, from 0 to 1.
    discs: f32,
    gain: f32,
    seed: u32,
}

impl Module for Bars {
    const DESCRIPTOR: Descriptor =
        Descriptor::new("noot.bars", "Tuned percussion").outputs(&[Port::stereo("out")]).params(&[
            Param::switch("type", &TYPES, 0),
            Param::new("mallet", "", 0.0, 1.0, 0.5),
            Param::new("strike at", "", 0.0, 1.0, 0.3),
            Param::new("ring", "x", 0.25, 4.0, 1.0).exponential(),
            Param::new("tube", "", 0.0, 1.0, 0.5),
            Param::new("motor speed", "Hz", 0.5, 12.0, 5.0).exponential(),
            Param::new("motor", "", 0.0, 1.0, 0.5),
            Param::switch("key up", &KEY_UPS, 0),
            Param::new("volume", "dB", -60.0, 6.0, -12.0),
            Param::switch("roll", &OFF_ON, 0),
            Param::new("roll step", "ms", 10.0, 2000.0, 62.5).exponential(),
            Param::new("roll attack", "ms", 1.0, 30_000.0, 1000.0).exponential(),
            Param::new("roll decay", "ms", 1.0, 30_000.0, 1000.0).exponential(),
            Param::new("roll sustain", "", 0.0, 1.0, 0.7),
            Param::new("roll release", "ms", 1.0, 30_000.0, 1000.0).exponential(),
        ]);
    const HELP: Help = Help::new(
        "Bars, plates, tubes, kettledrums and steelpans that are hit with a mallet. The sound is worked out from a model, not from a recording: each instrument is the set of overtones it has and the time each of them rings. A note that is played harder is brighter as well as louder. Several notes can ring at once. With the timpani, each note is a kettledrum that is tuned to it, and it sounds an octave under its key. A second stroke on a drum that still rings adds to its ring, so notes that follow each other fast make a roll. Such a stroke meets the skin a few thousandths of a second late, by chance, as the hands of a player do. With the steelpan, the octave and the twelfth of a note grow for a moment after the stroke, and more so in a note that is played hard. With \"roll\" on, every note is a roll: it is struck again and again while its key is down, and the roll comes in and fades by settings of its own.",
        &[
            Str::new(
                "The instrument: marimba, xylophone, vibraphone, glockenspiel, celesta, tubular bells, timpani or steelpan.",
            ),
            Str::new(
                "How hard the mallet is. A soft one gives a dark and round sound. A hard one gives a bright sound with a click at its start. It is read when a note starts.",
            ),
            Str::new(
                "Where the bar is struck: 0 is its middle and 1 is its end. Some overtones do not move in the middle of a bar, so a bar struck there has a plainer sound. The skin of a kettledrum is struck about three quarters of the way out, where the note is clearest. In its middle there is a dull thump with almost no note. A note of a steelpan has the most of the note itself in its middle, and the most of its overtones at its edge. It is read when a note starts.",
            ),
            Str::new(
                "How long a note rings, as so many times what is usual for the instrument. A higher note rings for less time than a lower one. It is read when a note starts.",
            ),
            Str::new(
                "How much is heard of the tube under the bar. The tube sounds the note itself: with more of it the note is louder and fuller, and dies away a little sooner. For the timpani it is the sub-bass: a tone an octave under the note, which gives the drum weight. At 0 there is none. For the steelpan it is how much the notes beside a note on the pan ring with it: the fourth and the fifth above it. It is read when a note starts.",
            ),
            Str::new(
                "The motor of the vibraphone: how many times a second its discs turn. The other instruments have no motor.",
            ),
            Str::new(
                "The motor of the vibraphone: how deep the slow wobble is that its turning discs give. At 0 the motor is off.",
            ),
            Str::new(
                "What letting go of the key does: the note rings on, or it is damped, as by the pedal of a vibraphone or by a hand on the skin of a kettledrum.",
            ),
            Str::new("How loud the module is."),
            Str::new(
                "With this on, a note is a roll: after its own stroke, the note is struck again and again for as long as the key is down, and for a while after. Each stroke adds to what still rings.",
            ),
            Str::new(
                "The time from one stroke of a roll to the next. A new module holds it in beats, so that a roll keeps to the tempo.",
            ),
            Str::new(
                "How long the roll takes to come in after the stroke of the note. The strokes of the roll start with no strength and get as strong as the note was played. A weaker stroke is softer as well as quieter.",
            ),
            Str::new("How long the roll then takes to fall to the strength that \"roll sustain\" sets."),
            Str::new(
                "How strong the strokes of the roll stay while the key is down, as a share of how hard the note was played.",
            ),
            Str::new(
                "How long the roll takes to fade once the key is up. Its strokes get weaker until there are none. With \"key up\" at \"damps\", the note is damped when the roll has ended.",
            ),
        ],
    );

    const LISTING: Listing = Listing::new(group::SYNTH);

    const PARTS: &'static [Part] = &[
        Part::group("instrument", &[TYPE as u32, MALLET as u32, AT as u32, RING as u32, TUBE as u32, KEY_UP as u32]),
        Part::group("motor", &[MOTOR_SPEED as u32, MOTOR as u32]),
        Part::group("roll", &[ROLL as u32, ROLL_STEP as u32]),
        Part::envelope(
            "roll envelope",
            &[ROLL_ATTACK as u32, ROLL_DECAY as u32, ROLL_SUSTAIN as u32, ROLL_RELEASE as u32],
        ),
        Part::group(
            "roll envelope",
            &[ROLL_ATTACK as u32, ROLL_DECAY as u32, ROLL_SUSTAIN as u32, ROLL_RELEASE as u32],
        ),
    ];

    const PRESETS: &'static [Preset] = &[
        Preset::new("Timpani, felt mallets", &timpani(0.4, RINGS_ON)),
        Preset::new("Timpani, soft mallets", &timpani(0.15, RINGS_ON)),
        Preset::new("Timpani, wooden sticks", &timpani(0.9, RINGS_ON)),
        Preset::new("Timpani, damped by hand", &timpani(0.4, DAMPS)),
    ];

    fn new() -> Self {
        let voices = [Voice::default(); VOICES];
        Self { rate: 48_000.0, voices, notes: 0, discs: 0.0, gain: 0.0, seed: 0x9e37_79b9 }
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.rate = sample_rate as f32;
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

        let target = db_to_gain(p.params[VOLUME]);
        let glide = approach(20.0, self.rate);
        for (l, r) in left.iter_mut().zip(right) {
            self.gain += (target - self.gain) * glide;
            *l *= self.gain;
            *r *= self.gain;
        }
    }
}

/// Kettledrums that are struck where a player strikes them, with this mallet.
const fn timpani(mallet: f32, key_up: f32) -> [Set; 4] {
    [Set::new(TYPE, TIMPANI), Set::new(MALLET, mallet), Set::new(AT, 0.75), Set::new(KEY_UP, key_up)]
}

impl Bars {
    fn event(&mut self, e: &Event, params: &[f32]) {
        match e.kind {
            NOTE_ON if params[TYPE].round() == TIMPANI => self.stroke(e, params),
            NOTE_ON => {
                self.notes += 1;
                let (rate, roll) = (self.rate, self.roll(params));
                // A free voice, or else the one that has been sounding longest.
                let voice = self.voices.iter_mut().min_by_key(|v| if v.free() { 0 } else { v.started }).unwrap();
                voice.note = e.note;
                (voice.held, voice.stopped) = (true, false);
                (voice.skin, voice.waits) = (false, None);
                voice.started = self.notes;
                voice.velocity = e.velocity;
                voice.place = Place::default();
                (voice.fade, voice.cut) = (1.0, false);
                voice.stroke = Stroke {
                    kind: params[TYPE].round(),
                    hz: (e.pitch as f32).clamp(8.0, 0.4 * rate),
                    velocity: e.velocity.clamp(0.0, 1.0),
                    mallet: params[MALLET],
                    at: params[AT].clamp(0.0, 1.0),
                    ring: params[RING],
                    tube: params[TUBE].clamp(0.0, 1.0),
                };
                (voice.bar, voice.roll) = (Bar::default(), roll);
                voice.land(1.0, rate);
            }
            NOTE_OFF => {
                let rolls = self.rolls(params);
                for voice in self.voices.iter_mut().filter(|v| v.note == e.note) {
                    voice.held = false;
                    // The roll fades from as strong as it is now.
                    if let Some(roll) = voice.roll.as_mut().filter(|roll| roll.let_go.is_none()) {
                        roll.let_go = Some((roll.strength(&rolls), 0.0));
                    }
                }
            }
            ALL_NOTES_OFF => self.voices.iter_mut().for_each(|v| (v.held, v.stopped, v.roll) = (false, true, None)),
            NOTE_CUT => {
                let cut = self.voices.iter_mut().filter(|v| v.note == e.note);
                cut.for_each(|v| (v.cut, v.waits, v.roll) = (true, None, None))
            }
            NOTE_VOLUME => {
                // A bar that rings gets louder or quieter. A skin does not, but the strokes
                // of its roll from now on are as hard as this says.
                for voice in self.voices.iter_mut().filter(|v| v.held && v.note == e.note) {
                    voice.stroke.velocity = e.velocity.clamp(0.0, 1.0);
                    if !voice.skin {
                        voice.velocity = e.velocity;
                    }
                }
            }
            NOTE_PAN => {
                self.voices.iter_mut().filter(|v| v.held && v.note == e.note).for_each(|v| v.place.move_to(e.velocity))
            }
            _ => {}
        }
    }

    /// A stroke on a kettledrum.
    fn stroke(&mut self, e: &Event, params: &[f32]) {
        self.notes += 1;
        // The drum of this note if it still rings, or a free voice, or else the one that has
        // been sounding longest.
        let rings = |v: &Voice| v.skin && (!v.free() || v.waits.is_some()) && !v.cut && v.step == e.step;
        let again = self.voices.iter().position(rings);
        let late = chance(&mut self.seed);
        let (rate, roll) = (self.rate, self.roll(params));
        let voice = match again {
            Some(at) => &mut self.voices[at],
            None => {
                let voice = self.voices.iter_mut().min_by_key(|v| if v.free() { 0 } else { v.started });
                let voice = voice.unwrap();
                (voice.bar, voice.place, voice.waits) = (Bar::default(), Place::default(), None);
                voice
            }
        };
        // A stroke that still waits meets the skin now, before the new one takes its place.
        if voice.waits.is_some() {
            voice.land(1.0, rate);
        }
        voice.roll = roll;
        (voice.note, voice.step, voice.started) = (e.note, e.step, self.notes);
        (voice.held, voice.stopped, voice.skin) = (true, false, true);
        (voice.fade, voice.cut, voice.velocity) = (1.0, false, 1.0);
        let hz = (SKIN_UNDER_KEY * e.pitch as f32).clamp(8.0, 0.1 * rate);
        voice.stroke = Stroke {
            kind: TIMPANI,
            hz,
            velocity: e.velocity.clamp(0.0, 1.0),
            mallet: params[MALLET],
            at: EDGE * params[AT].clamp(0.0, 1.0),
            ring: params[RING],
            tube: params[TUBE].clamp(0.0, 1.0),
        };
        // The hands of a player do not fall evenly to the thousandth of a second, so each
        // stroke of a roll meets the skin somewhere else in its turn, and on the whole the
        // strokes add. Strokes that fall just as a song places them would all meet it at the
        // same place: on one drum and at one speed every stroke would push the skin on, and
        // on another every stroke would stop it. So a stroke on a skin that rings is up to
        // one turn of the note late, by chance.
        match again {
            Some(_) => voice.waits = Some((late * rate / hz) as u32),
            None => voice.land(1.0, rate),
        }
    }

    /// The settings of a roll, with the times in frames.
    fn rolls(&self, params: &[f32]) -> Rolls {
        let frames = |ms: f32| (ms * 0.001 * self.rate).max(1.0);
        Rolls {
            step: frames(params[ROLL_STEP]),
            attack: frames(params[ROLL_ATTACK]),
            decay: frames(params[ROLL_DECAY]),
            sustain: params[ROLL_SUSTAIN].clamp(0.0, 1.0),
            release: frames(params[ROLL_RELEASE]),
        }
    }

    /// The roll of a new note, if the roll is switched on.
    fn roll(&self, params: &[f32]) -> Option<Roll> {
        let roll = Roll { on_for: 0.0, next: self.rolls(params).step, late: 0.0, let_go: None };
        (params[ROLL] >= 0.5).then_some(roll)
    }

    /// Adds every sounding voice into the two sides.
    fn render(&mut self, left: &mut [f32], right: &mut [f32], params: &[f32]) {
        let rate = self.rate;
        let cut = 1.0 / (CUT_MS * 0.001 * rate);
        let pan = approach(PAN_MS, rate);
        let damped = (-6.908 / (DAMPED_S * rate)).exp();
        // Only the vibraphone has a motor. Its discs go on turning while no note sounds.
        let deep = if params[TYPE].round() == VIBRAPHONE { CLOSED * params[MOTOR].clamp(0.0, 1.0) } else { 0.0 };
        let (discs, turn) = (self.discs, params[MOTOR_SPEED] / rate);
        self.discs = (discs + turn * left.len() as f32).fract();
        let (rolls, rolling) = (self.rolls(params), params[ROLL] >= 0.5);
        let seed = &mut self.seed;
        for voice in self.voices.iter_mut().filter(|v| !v.free() || v.waits.is_some()) {
            // A roll stops when it is switched off. A note is not damped while its roll goes on.
            voice.roll = voice.roll.filter(|_| rolling);
            let free = voice.held || voice.roll.is_some() || params[KEY_UP] == RINGS_ON && !voice.stopped;
            let damp = if free { 1.0 } else { damped };
            for (i, (left, right)) in left.iter_mut().zip(right.iter_mut()).enumerate() {
                match voice.waits {
                    Some(0) => voice.land(1.0, rate),
                    Some(frames) => voice.waits = Some(frames - 1),
                    None => {}
                }
                if let Some(mut roll) = voice.roll {
                    (roll.on_for, roll.next) = (roll.on_for + 1.0, roll.next - 1.0);
                    roll.let_go = roll.let_go.map(|(from, since)| (from, since + 1.0));
                    let strength = roll.strength(&rolls);
                    if roll.next <= 0.0 {
                        // Each stroke is up to one turn of the note late, by chance: see `stroke`.
                        let late = chance(seed) * rate / voice.stroke.hz;
                        (roll.next, roll.late) = (roll.next + rolls.step + late - roll.late, late);
                        if strength >= FAINT {
                            // A stroke that still waits meets the skin first.
                            if voice.waits.is_some() {
                                voice.land(1.0, rate);
                            }
                            voice.land(strength, rate);
                        }
                    }
                    // The roll has ended when it has faded.
                    voice.roll = Some(roll).filter(|roll| roll.let_go.is_none() || strength > 0.0);
                }
                if voice.cut {
                    voice.fade -= cut;
                }
                if voice.fade <= 0.0 {
                    voice.bar = Bar::default();
                    break;
                }
                let motor =
                    if deep > 0.0 { 1.0 - deep * (0.5 - 0.5 * (TAU * (discs + turn * i as f32)).cos()) } else { 1.0 };
                let sound = voice.bar.next(motor, damp) * voice.velocity * voice.fade;
                let sides = voice.place.next(pan);
                *left += sound * sides[0];
                *right += sound * sides[1];
            }
        }
    }
}
