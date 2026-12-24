use noot_dsp::{Envelope, Place, Shape, approach, db_to_gain};
use noot_module_api::*;
use std::f32::consts::TAU;

const VOICES: usize = 8;
pub const OPERATORS: usize = 4;
/// A voice that is cut fades out over this long, so that it does not click.
const CUT_MS: f32 = 4.0;
/// A sounding note that is moved between left and right takes this long to get there.
const PAN_MS: f32 = 5.0;
/// How far an operator at full level bends the one it feeds, in turns of the wave.
const MOST_BEND: f32 = 2.0;
/// How far the last operator bends itself with the feedback all the way up, in turns.
const MOST_FEEDBACK: f32 = 0.6;
/// How loud one operator that is heard is at full level. It leaves room for several notes.
const HEARD_LEVEL: f32 = 0.3;

pub const ARRANGEMENT: usize = 0;
pub const FEEDBACK: usize = 1;
pub const VELOCITY: usize = 2;
pub const VOLUME: usize = 3;
/// The first setting of the first operator, and how many settings each operator has.
const FIRST: usize = 4;
const EACH: usize = 8;
/// The settings of an operator, in their order.
pub const RATIO: usize = 0;
pub const FINE: usize = 1;
pub const FIXED: usize = 2;
pub const LEVEL: usize = 3;
pub const ATTACK: usize = 4;
pub const DECAY: usize = 5;
pub const SUSTAIN: usize = 6;
pub const RELEASE: usize = 7;

/// The number of a setting of an operator. Operators are counted from 1.
pub const fn of(operator: usize, setting: usize) -> usize {
    FIRST + (operator - 1) * EACH + setting
}

/// The positions of the ratio switch: half the pitch of the note, 1 to 16 times it, and a
/// pitch that does not follow the note.
pub const HALF: f32 = 0.0;
pub const FIXED_PITCH: f32 = 17.0;
const RATIOS: [Str; 18] = [
    Str::new("0.5"),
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
    Str::new("fixed"),
];

/// How the four operators are joined. For each operator: which of the others bend it, as
/// bits (2 for the second operator, 4 for the third, 8 for the fourth). And which are heard,
/// as bits in the same way, with 1 for the first. An operator is bent only by operators
/// after it, so the last is worked out first.
pub struct Arrangement {
    pub bent_by: [u8; OPERATORS],
    pub heard: u8,
}

pub const CHAIN: f32 = 0.0;
pub const TWO_INTO_A_CHAIN: f32 = 1.0;
pub const A_CHAIN_AND_ONE: f32 = 2.0;
pub const THREE_INTO_ONE: f32 = 3.0;
pub const TWO_PAIRS: f32 = 4.0;
pub const ONE_INTO_THREE: f32 = 5.0;
pub const A_PAIR_AND_TWO: f32 = 6.0;
pub const SIDE_BY_SIDE: f32 = 7.0;

pub const ARRANGEMENTS: [Arrangement; 8] = [
    // 4 bends 3, which bends 2, which bends 1.
    Arrangement { bent_by: [0b0010, 0b0100, 0b1000, 0], heard: 0b0001 },
    // 3 and 4 bend 2, which bends 1.
    Arrangement { bent_by: [0b0010, 0b1100, 0, 0], heard: 0b0001 },
    // 4 bends 3. 2 and 3 bend 1.
    Arrangement { bent_by: [0b0110, 0, 0b1000, 0], heard: 0b0001 },
    // 2, 3 and 4 bend 1.
    Arrangement { bent_by: [0b1110, 0, 0, 0], heard: 0b0001 },
    // 2 bends 1, and 4 bends 3.
    Arrangement { bent_by: [0b0010, 0, 0b1000, 0], heard: 0b0101 },
    // 4 bends 1, 2 and 3.
    Arrangement { bent_by: [0b1000, 0b1000, 0b1000, 0], heard: 0b0111 },
    // 2 bends 1. 3 and 4 are heard as they are.
    Arrangement { bent_by: [0b0010, 0, 0, 0], heard: 0b1101 },
    // All four are heard as they are.
    Arrangement { bent_by: [0, 0, 0, 0], heard: 0b1111 },
];

const NAMES: [Str; 8] = [
    Str::new("chain of four"),
    Str::new("two into a chain"),
    Str::new("a chain and one"),
    Str::new("three into one"),
    Str::new("two pairs"),
    Str::new("one into three"),
    Str::new("a pair and two"),
    Str::new("side by side"),
];

/// The arrangements as the full view draws them: the switch, how many boxes, and for each
/// position of the switch one number for each box. The last operator feeds itself.
const DRAWN: [u32; 2 + 8 * OPERATORS] = {
    let mut drawn = [0; 2 + 8 * OPERATORS];
    (drawn[0], drawn[1]) = (ARRANGEMENT as u32, OPERATORS as u32);
    let mut at = 0;
    while at < 8 * OPERATORS {
        let (arrangement, operator) = (&ARRANGEMENTS[at / OPERATORS], at % OPERATORS);
        let heard = if arrangement.heard & (1 << operator) != 0 { part::HEARD } else { 0 };
        let itself = if operator == OPERATORS - 1 { 1 << operator } else { 0 };
        drawn[2 + at] = arrangement.bent_by[operator] as u32 | itself | heard;
        at += 1;
    }
    drawn
};

const ABOUT_RATIO: Str = Str::new(
    "The pitch of this operator: so many times the pitch of the note, or fixed, which is the fixed pitch below whatever the note.",
);
const ABOUT_FINE: Str = Str::new(
    "Added to the ratio, for a ratio that is not a whole number: with 0.5 here, ratio 3 is 3.5 times the pitch of the note.",
);
const ABOUT_FIXED: Str = Str::new("The pitch of this operator when its ratio is set to fixed.");
const ABOUT_LEVEL: Str =
    Str::new("How loud this operator is if it is heard, or how far it bends the operators it feeds if it is not.");
const ABOUT_ATTACK: Str = Str::new("How long this operator takes to reach its level.");
const ABOUT_DECAY: Str = Str::new("How long it takes to fall from there to its sustain.");
const ABOUT_SUSTAIN: Str = Str::new("The part of its level it stays at while the key is held.");
const ABOUT_RELEASE: Str = Str::new("How long it takes to die away after the key is let go.");

#[derive(Clone, Copy, Default)]
struct Operator {
    phase: f32,
    envelope: Envelope,
    /// What it put out in the two frames before, for the feedback.
    was: [f32; 2],
}

#[derive(Clone, Copy, Default)]
struct Voice {
    note: u32,
    /// The key is still down.
    held: bool,
    /// An operator that is heard has not died away yet.
    sounds: bool,
    /// Counts up with every note, so the oldest voice can be found.
    started: u32,
    pitch: f32,
    velocity: f32,
    place: Place,
    operators: [Operator; OPERATORS],
    /// Falls from 1 to 0 while a voice is being cut.
    fade: f32,
    cut: bool,
}

/// Four sine waves that bend each other's pitch (FM synthesis, done as the synths of the
/// 1980s did it: by moving the phase).
pub struct Fm {
    rate: f32,
    voices: [Voice; VOICES],
    notes: u32,
    /// The volume as it is now. None until the first sound, so that it is not faded in.
    gain: Option<f32>,
}

impl Module for Fm {
    const DESCRIPTOR: Descriptor = Descriptor::new("noot.fm", "FM synth").outputs(&[Port::stereo("out")]).params(&[
        Param::switch("arrangement", &NAMES, 0),
        Param::new("feedback", "", 0.0, 1.0, 0.0),
        Param::new("velocity", "", 0.0, 1.0, 0.5),
        Param::new("volume", "dB", -60.0, 6.0, -6.0),
        Param::switch("ratio 1", &RATIOS, 1),
        Param::new("fine 1", "", 0.0, 0.99, 0.0),
        Param::new("fixed 1", "Hz", 1.0, 8000.0, 440.0).exponential(),
        Param::new("level 1", "", 0.0, 1.0, 1.0),
        Param::new("attack 1", "ms", 0.5, 5000.0, 2.0).exponential(),
        Param::new("decay 1", "ms", 1.0, 10_000.0, 800.0).exponential(),
        Param::new("sustain 1", "", 0.0, 1.0, 0.6),
        Param::new("release 1", "ms", 1.0, 10_000.0, 250.0).exponential(),
        Param::switch("ratio 2", &RATIOS, 1),
        Param::new("fine 2", "", 0.0, 0.99, 0.0),
        Param::new("fixed 2", "Hz", 1.0, 8000.0, 440.0).exponential(),
        Param::new("level 2", "", 0.0, 1.0, 0.5),
        Param::new("attack 2", "ms", 0.5, 5000.0, 2.0).exponential(),
        Param::new("decay 2", "ms", 1.0, 10_000.0, 500.0).exponential(),
        Param::new("sustain 2", "", 0.0, 1.0, 0.3),
        Param::new("release 2", "ms", 1.0, 10_000.0, 250.0).exponential(),
        Param::switch("ratio 3", &RATIOS, 1),
        Param::new("fine 3", "", 0.0, 0.99, 0.0),
        Param::new("fixed 3", "Hz", 1.0, 8000.0, 440.0).exponential(),
        Param::new("level 3", "", 0.0, 1.0, 0.0),
        Param::new("attack 3", "ms", 0.5, 5000.0, 2.0).exponential(),
        Param::new("decay 3", "ms", 1.0, 10_000.0, 500.0).exponential(),
        Param::new("sustain 3", "", 0.0, 1.0, 0.3),
        Param::new("release 3", "ms", 1.0, 10_000.0, 250.0).exponential(),
        Param::switch("ratio 4", &RATIOS, 1),
        Param::new("fine 4", "", 0.0, 0.99, 0.0),
        Param::new("fixed 4", "Hz", 1.0, 8000.0, 440.0).exponential(),
        Param::new("level 4", "", 0.0, 1.0, 0.0),
        Param::new("attack 4", "ms", 0.5, 5000.0, 2.0).exponential(),
        Param::new("decay 4", "ms", 1.0, 10_000.0, 500.0).exponential(),
        Param::new("sustain 4", "", 0.0, 1.0, 0.3),
        Param::new("release 4", "ms", 1.0, 10_000.0, 250.0).exponential(),
    ]);
    const HELP: Help = Help::new(
        "Four sine waves, called operators, that bend each other's pitch very fast (FM synthesis). An operator is either heard, or it bends another: the arrangement says which, and the full view draws it. The more an operator is bent, the brighter and harder its tone. Ratios that are whole numbers give tones in tune with the note. Others give bells and metal. For electric pianos, bells, hard basses and brass.",
        &[
            Str::new(
                "How the four operators are joined: from one chain, where each bends the next and only the first is heard, to all four heard side by side.",
            ),
            Str::new(
                "How far the fourth operator bends itself. It makes its tone harsher, and at the top it is noise.",
            ),
            Str::new(
                "How much a note that is played harder is brighter: how far the volume of a note changes the bending. At 0 a soft note is only quieter.",
            ),
            Str::new("How loud the module is."),
            ABOUT_RATIO,
            ABOUT_FINE,
            ABOUT_FIXED,
            ABOUT_LEVEL,
            ABOUT_ATTACK,
            ABOUT_DECAY,
            ABOUT_SUSTAIN,
            ABOUT_RELEASE,
            ABOUT_RATIO,
            ABOUT_FINE,
            ABOUT_FIXED,
            ABOUT_LEVEL,
            ABOUT_ATTACK,
            ABOUT_DECAY,
            ABOUT_SUSTAIN,
            ABOUT_RELEASE,
            ABOUT_RATIO,
            ABOUT_FINE,
            ABOUT_FIXED,
            ABOUT_LEVEL,
            ABOUT_ATTACK,
            ABOUT_DECAY,
            ABOUT_SUSTAIN,
            ABOUT_RELEASE,
            ABOUT_RATIO,
            ABOUT_FINE,
            ABOUT_FIXED,
            ABOUT_LEVEL,
            ABOUT_ATTACK,
            ABOUT_DECAY,
            ABOUT_SUSTAIN,
            ABOUT_RELEASE,
        ],
    );
    const LISTING: Listing = Listing::new(group::SYNTH);
    const PARTS: &'static [Part] = &[
        Part::arrangement("arrangement", &DRAWN),
        Part::group("arrangement", &[ARRANGEMENT as u32, FEEDBACK as u32]),
        Part::group("operator 1", &operator_of(1)),
        Part::envelope("envelope 1", &envelope_of(1)),
        Part::group("envelope 1", &envelope_of(1)),
        Part::group("operator 2", &operator_of(2)),
        Part::envelope("envelope 2", &envelope_of(2)),
        Part::group("envelope 2", &envelope_of(2)),
        Part::group("operator 3", &operator_of(3)),
        Part::envelope("envelope 3", &envelope_of(3)),
        Part::group("envelope 3", &envelope_of(3)),
        Part::group("operator 4", &operator_of(4)),
        Part::envelope("envelope 4", &envelope_of(4)),
        Part::group("envelope 4", &envelope_of(4)),
    ];
    const PRESETS: &'static [Preset] = &[
        // A soft body, and a short high ring at the start of each note that a hard note has
        // more of.
        Preset::new(
            "Electric piano",
            &[
                Set::new(ARRANGEMENT, TWO_PAIRS),
                Set::new(VELOCITY, 0.8),
                Set::new(of(1, LEVEL), 0.9),
                Set::new(of(1, DECAY), 2500.0),
                Set::new(of(1, SUSTAIN), 0.0),
                Set::new(of(2, LEVEL), 0.4),
                Set::new(of(2, DECAY), 1200.0),
                Set::new(of(2, SUSTAIN), 0.0),
                Set::new(of(3, LEVEL), 0.7),
                Set::new(of(3, DECAY), 1800.0),
                Set::new(of(3, SUSTAIN), 0.0),
                Set::new(of(4, RATIO), 14.0),
                Set::new(of(4, LEVEL), 0.4),
                Set::new(of(4, DECAY), 150.0),
                Set::new(of(4, SUSTAIN), 0.0),
            ],
        ),
        // Ratios that are not whole numbers, and a long ring that goes on after the key.
        Preset::new(
            "Bell",
            &[
                Set::new(ARRANGEMENT, TWO_PAIRS),
                Set::new(VELOCITY, 0.4),
                Set::new(of(1, LEVEL), 0.9),
                Set::new(of(1, DECAY), 5000.0),
                Set::new(of(1, SUSTAIN), 0.0),
                Set::new(of(1, RELEASE), 4000.0),
                Set::new(of(2, RATIO), 3.0),
                Set::new(of(2, FINE), 0.5),
                Set::new(of(2, LEVEL), 0.55),
                Set::new(of(2, DECAY), 4000.0),
                Set::new(of(2, SUSTAIN), 0.0),
                Set::new(of(2, RELEASE), 4000.0),
                Set::new(of(3, RATIO), 2.0),
                Set::new(of(3, LEVEL), 0.6),
                Set::new(of(3, DECAY), 2500.0),
                Set::new(of(3, SUSTAIN), 0.0),
                Set::new(of(3, RELEASE), 2500.0),
                Set::new(of(4, RATIO), 7.0),
                Set::new(of(4, FINE), 0.07),
                Set::new(of(4, LEVEL), 0.5),
                Set::new(of(4, DECAY), 1500.0),
                Set::new(of(4, SUSTAIN), 0.0),
                Set::new(of(4, RELEASE), 1500.0),
            ],
        ),
        // A hard start that falls back at once to a round tone.
        // Named apart from the bass of the simple synth, which is listed beside it.
        Preset::new(
            "FM bass",
            &[
                Set::new(ARRANGEMENT, CHAIN),
                Set::new(VELOCITY, 0.6),
                Set::new(of(1, DECAY), 600.0),
                Set::new(of(1, SUSTAIN), 0.7),
                Set::new(of(1, RELEASE), 120.0),
                Set::new(of(2, LEVEL), 0.6),
                Set::new(of(2, DECAY), 200.0),
                Set::new(of(2, SUSTAIN), 0.25),
                Set::new(of(2, RELEASE), 120.0),
                Set::new(of(3, RATIO), 2.0),
                Set::new(of(3, LEVEL), 0.45),
                Set::new(of(3, DECAY), 90.0),
                Set::new(of(3, SUSTAIN), 0.0),
            ],
        ),
        // The brightness comes up a little after the note does, as when a horn is blown.
        Preset::new(
            "Brass",
            &[
                Set::new(ARRANGEMENT, THREE_INTO_ONE),
                Set::new(FEEDBACK, 0.5),
                Set::new(VELOCITY, 0.7),
                Set::new(of(1, ATTACK), 40.0),
                Set::new(of(1, DECAY), 300.0),
                Set::new(of(1, SUSTAIN), 0.85),
                Set::new(of(1, RELEASE), 150.0),
                Set::new(of(2, LEVEL), 0.5),
                Set::new(of(2, ATTACK), 150.0),
                Set::new(of(2, DECAY), 400.0),
                Set::new(of(2, SUSTAIN), 0.7),
                Set::new(of(2, RELEASE), 150.0),
                Set::new(of(4, LEVEL), 0.35),
                Set::new(of(4, ATTACK), 120.0),
                Set::new(of(4, DECAY), 400.0),
                Set::new(of(4, SUSTAIN), 0.6),
                Set::new(of(4, RELEASE), 150.0),
            ],
        ),
        // Four plain tones an octave, an octave and a fifth, and two octaves apart.
        Preset::new(
            "Organ",
            &[
                Set::new(ARRANGEMENT, SIDE_BY_SIDE),
                Set::new(FEEDBACK, 0.2),
                Set::new(VELOCITY, 0.0),
                Set::new(of(1, RATIO), HALF),
                Set::new(of(1, LEVEL), 0.8),
                Set::new(of(1, ATTACK), 5.0),
                Set::new(of(1, SUSTAIN), 1.0),
                Set::new(of(1, RELEASE), 60.0),
                Set::new(of(2, LEVEL), 0.9),
                Set::new(of(2, ATTACK), 5.0),
                Set::new(of(2, SUSTAIN), 1.0),
                Set::new(of(2, RELEASE), 60.0),
                Set::new(of(3, RATIO), 2.0),
                Set::new(of(3, LEVEL), 0.7),
                Set::new(of(3, ATTACK), 5.0),
                Set::new(of(3, SUSTAIN), 1.0),
                Set::new(of(3, RELEASE), 60.0),
                Set::new(of(4, RATIO), 3.0),
                Set::new(of(4, LEVEL), 0.5),
                Set::new(of(4, ATTACK), 5.0),
                Set::new(of(4, SUSTAIN), 1.0),
                Set::new(of(4, RELEASE), 60.0),
            ],
        ),
    ];

    fn new() -> Self {
        Self { rate: 48_000.0, voices: [Voice::default(); VOICES], notes: 0, gain: None }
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
            self.event(e);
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
}

/// The pitch and the level of an operator, for the group over them.
const fn operator_of(operator: usize) -> [u32; 4] {
    [of(operator, RATIO) as u32, of(operator, FINE) as u32, of(operator, FIXED) as u32, of(operator, LEVEL) as u32]
}

/// The settings of the envelope of an operator, for the part that draws it.
const fn envelope_of(operator: usize) -> [u32; 4] {
    [
        of(operator, ATTACK) as u32,
        of(operator, DECAY) as u32,
        of(operator, SUSTAIN) as u32,
        of(operator, RELEASE) as u32,
    ]
}

impl Fm {
    fn event(&mut self, e: &Event) {
        match e.kind {
            NOTE_ON => {
                self.notes += 1;
                // A free voice, or else the one that has been sounding longest.
                let voice = self.voices.iter_mut().min_by_key(|v| if v.sounds { v.started } else { 0 }).unwrap();
                *voice = Voice {
                    note: e.note,
                    held: true,
                    sounds: true,
                    started: self.notes,
                    pitch: e.pitch as f32,
                    velocity: e.velocity,
                    fade: 1.0,
                    ..Voice::default()
                };
                voice.operators.iter_mut().for_each(|operator| operator.envelope.on());
            }
            NOTE_OFF | ALL_NOTES_OFF => {
                for voice in self.voices.iter_mut().filter(|v| v.held && (v.note == e.note || e.kind == ALL_NOTES_OFF))
                {
                    voice.held = false;
                    voice.operators.iter_mut().for_each(|operator| operator.envelope.off());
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
    fn render(&mut self, left: &mut [f32], right: &mut [f32], params: &[f32]) {
        let rate = self.rate;
        let arrangement = &ARRANGEMENTS[(params[ARRANGEMENT].round() as usize).min(ARRANGEMENTS.len() - 1)];
        let feedback = params[FEEDBACK] * MOST_FEEDBACK;
        let set = |operator: usize, setting: usize| params[FIRST + operator * EACH + setting];
        let shapes: [Shape; OPERATORS] =
            std::array::from_fn(|i| Shape::new(set(i, ATTACK), set(i, DECAY), set(i, SUSTAIN), set(i, RELEASE), rate));
        // The level of an operator is felt more evenly along its travel when it is squared.
        let levels: [f32; OPERATORS] = std::array::from_fn(|i| set(i, LEVEL) * set(i, LEVEL));
        let cut = 1.0 / (CUT_MS * 0.001 * rate);
        let pan = approach(PAN_MS, rate);
        for voice in self.voices.iter_mut().filter(|v| v.sounds) {
            // How far each turn of an operator moves it on, as a part of a turn.
            let steps: [f32; OPERATORS] = std::array::from_fn(|i| {
                // The first position of the switch is half the pitch of the note.
                let times = set(i, RATIO).round();
                let follows = voice.pitch * (times.max(0.5) + set(i, FINE));
                (if times == FIXED_PITCH { set(i, FIXED) } else { follows } / rate).min(0.5)
            });
            for (left, right) in left.iter_mut().zip(right.iter_mut()) {
                if voice.cut {
                    voice.fade -= cut;
                }
                // A note that is played harder bends more, by as much as the velocity is set to.
                let touch = 1.0 - params[VELOCITY] * (1.0 - voice.velocity);
                // What each operator puts out to the ones it bends, in turns.
                let mut bends = [0.0; OPERATORS];
                let (mut heard, mut sounds) = (0.0, false);
                for i in (0..OPERATORS).rev() {
                    let operator = &mut voice.operators[i];
                    let level = operator.envelope.next(&shapes[i]);
                    let mut bend = 0.0;
                    for (from, by) in bends.iter().enumerate().skip(i + 1) {
                        if arrangement.bent_by[i] & (1 << from) != 0 {
                            bend += by;
                        }
                    }
                    if i == OPERATORS - 1 {
                        bend += feedback * (operator.was[0] + operator.was[1]) * 0.5;
                    }
                    let out = (TAU * (operator.phase + bend)).sin() * level;
                    operator.phase = (operator.phase + steps[i]).fract();
                    operator.was = [out, operator.was[0]];
                    if arrangement.heard & (1 << i) != 0 {
                        heard += out * levels[i];
                        sounds |= !operator.envelope.idle();
                    } else {
                        bends[i] = out * levels[i] * MOST_BEND * touch;
                    }
                }
                if !sounds || voice.fade <= 0.0 {
                    voice.sounds = false;
                    break;
                }
                let sound = heard * HEARD_LEVEL * voice.velocity * voice.fade;
                let sides = voice.place.next(pan);
                *left += sound * sides[0];
                *right += sound * sides[1];
            }
        }
    }
}
