use noot_dsp::bowed::{Body, BowedString, INSTRUMENTS};
use noot_dsp::{CUT_MS, PAN_MS};
use noot_dsp::{Place, approach, db_to_gain};
use noot_module_api::*;
use std::f32::consts::{LN_2, TAU};

const VOICES: usize = 8;
/// The speed of the bow for the softest and for the loudest note, in m/s.
const SLOWEST: f32 = 0.04;
const FASTEST: f32 = 0.6;
/// How far the bow is from the bridge, as a share of the open string, with the position at
/// 0 (over the fingerboard) and at 1 (at the bridge).
const FAR: f32 = 0.13;
const NEAR: f32 = 0.035;
/// How hard the bow presses with the pressure at 0 and at 1, as a share of the most it can
/// press before the string cannot fly back under it.
const LIGHT: f32 = 0.08;
const HEAVY: f32 = 0.6;
/// A player presses harder for a loud note and close to the bridge, and lighter for a soft
/// note and over the fingerboard. That is what makes those brighter and these rounder. The
/// pressure is taken this many times for the softest and the loudest note, and for the bow
/// furthest from the bridge and nearest to it. In the middle between those two it is as set.
const SOFT: f32 = 0.3;
const HARD: f32 = 1.6;
const OVER_THE_BOARD: f32 = 0.3;
const AT_THE_BRIDGE: f32 = 1.3;
/// The bow never presses harder than this share of what the string can take. Past it a note
/// is more than a few cents flat.
const HARDEST: f32 = 0.5;
/// The bow takes this long to stop when a note ends.
const LIFT_MS: f32 = 60.0;
/// A finger that plucks lets the string slip away over this long.
const SLIP_MS: f32 = 1.5;
/// The widest vibrato, in cents to each side, and how long it takes to come in.
const WIDEST_CENTS: f32 = 45.0;
const COMES_IN_S: f32 = 0.3;
/// How uneven the hair of the bow is with the noise at 1. With the noise in the middle the
/// hiss between the overtones is about as loud as in the recordings.
const ROUGHEST: f32 = 0.6;
/// The bow counts as stopped when it is slower than this, in m/s.
const STOPPED: f32 = 0.002;

/// What a player cannot keep still, with the player at 1. In the middle it is half of this,
/// which is about what is measured in recordings of single held notes: the level of a note
/// moves by some 0.4 dB over a second or so and by 0.3 dB a few times a second, and its
/// pitch by about a cent each way.
///
/// How far the pitch drifts slowly and how far it trembles, in cents.
const DRIFTS_CENTS: f32 = 3.2;
const TREMBLES_CENTS: f32 = 3.2;
/// How far the speed of the bow drifts and trembles, and how far its weight drifts, as a
/// share of what they are.
const BOW_DRIFTS: f32 = 0.17;
const BOW_TREMBLES: f32 = 0.09;
const WEIGHT_DRIFTS: f32 = 0.12;
/// How far the speed and the depth of the shake of the finger drift, as a share.
const SHAKE_SPEED_DRIFTS: f32 = 0.16;
const SHAKE_DEPTH_DRIFTS: f32 = 0.4;
/// What is drawn anew for each stroke: how far the finger is from the note for all of it
/// and where it lands at first, in cents, and how long it takes to get to its place.
const OFF_CENTS: f32 = 4.0;
const LANDS_CENTS: f32 = 12.0;
const LANDS_MS: f32 = 50.0;
/// A stroke is this much faster or slower than asked for, swells in this many octaves less
/// or more time, and the finger waits this share less or more before it shakes.
const STROKE_SPEED: f32 = 0.08;
const STROKE_SWELL: f32 = 0.5;
const STROKE_WAITS: f32 = 0.4;
/// The hair scratches as a stroke starts: this much more unevenness, gone in this time.
const SCRATCH: f32 = 0.6;
const SCRATCH_MS: f32 = 40.0;
/// What wanders is worked out anew every so many frames. A drift takes a second or so to
/// move: it is what is under `DRIFT_HZ`. A tremble is what is between the other two.
const WANDERS_EVERY: u32 = 32;
const DRIFT_HZ: f32 = 1.2;
const TREMBLE_HZ: [f32; 2] = [2.5, 8.0];

pub const INSTRUMENT: usize = 0;
pub const PLAY: usize = 1;
pub const PRESSURE: usize = 2;
pub const POSITION: usize = 3;
pub const ATTACK: usize = 4;
pub const VIBRATO: usize = 5;
pub const VIBRATO_RATE: usize = 6;
pub const VIBRATO_DELAY: usize = 7;
pub const LEGATO: usize = 8;
pub const GLIDE: usize = 9;
pub const NOISE: usize = 10;
pub const VOLUME: usize = 11;
pub const PLAYER: usize = 12;

pub const VIOLIN: f32 = 0.0;
pub const VIOLA: f32 = 1.0;
pub const CELLO: f32 = 2.0;
pub const DOUBLE_BASS: f32 = 3.0;
const KINDS: [Str; 4] = [Str::new("violin"), Str::new("viola"), Str::new("cello"), Str::new("double bass")];
pub const BOWED: f32 = 0.0;
pub const PLUCKED: f32 = 1.0;
const PLAYS: [Str; 2] = [Str::new("bowed"), Str::new("plucked")];
pub const OFF: f32 = 0.0;
pub const ON: f32 = 1.0;
const SWITCH: [Str; 2] = [Str::new("off"), Str::new("on")];

/// The effect command that makes a note slide from the note before it.
pub const SLIDE: char = effect::SLIDE;

/// Numbers that wander smoothly around nothing, as the hand of a player does. Each is about
/// 1 in size: that is how far it usually is from nothing.
#[derive(Default)]
struct Wander {
    seed: u32,
    drifts: [[f32; 2]; 5],
    trembles: [[f32; 2]; 2],
}

/// How fast the numbers of a `Wander` move at the rate they are worked out at, and what
/// makes them 1 in size.
#[derive(Default)]
struct Wanders {
    drift: f32,
    drift_size: f32,
    tremble: [f32; 2],
    tremble_size: f32,
}

impl Wanders {
    fn new(rate: f32) -> Self {
        let pole = |hz: f32| 1.0 - (-TAU * hz * WANDERS_EVERY as f32 / rate).exp();
        let (drift, tremble) = (pole(DRIFT_HZ), TREMBLE_HZ.map(pole));
        // Noise that is spread evenly from -1 to 1 is a third in size, squared. Two filters
        // in a row with the pole `drift` keep this much of it, and the difference of two
        // filters with the poles of `tremble` that much.
        let kept = 1.0 - drift;
        let drifts = drift.powi(4) * (1.0 + kept * kept) / (1.0 - kept * kept).powi(3) / 3.0;
        let [a, b] = tremble;
        let trembles = (a / (2.0 - a) + b / (2.0 - b) - 2.0 * a * b / (a + b - a * b)) / 3.0;
        Self { drift, drift_size: 1.0 / drifts.sqrt(), tremble, tremble_size: 1.0 / trembles.sqrt() }
    }
}

impl Wander {
    /// A number between -1 and 1 that is different each time.
    fn chance(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        self.seed as i32 as f32 / i32::MAX as f32
    }

    fn drift(&mut self, which: usize, set: &Wanders) -> f32 {
        let chance = self.chance();
        let [first, second] = &mut self.drifts[which];
        *first += set.drift * (chance - *first);
        *second += set.drift * (*first - *second);
        *second * set.drift_size
    }

    fn tremble(&mut self, which: usize, set: &Wanders) -> f32 {
        let chance = self.chance();
        let [slow, fast] = &mut self.trembles[which];
        *slow += set.tremble[0] * (chance - *slow);
        *fast += set.tremble[1] * (chance - *fast);
        (*fast - *slow) * set.tremble_size
    }

    /// Where the hand is now, with the player at `player`.
    fn next(&mut self, set: &Wanders, player: f32) -> Uneven {
        Uneven {
            cents: player * (DRIFTS_CENTS * self.drift(0, set) + TREMBLES_CENTS * self.tremble(0, set)),
            bow: (1.0 + player * (BOW_DRIFTS * self.drift(1, set) + BOW_TREMBLES * self.tremble(1, set))).max(0.5),
            weight: (1.0 + player * WEIGHT_DRIFTS * self.drift(2, set)).max(0.5),
            shake_speed: (1.0 + player * SHAKE_SPEED_DRIFTS * self.drift(3, set)).max(0.5),
            shake_depth: (1.0 + player * SHAKE_DEPTH_DRIFTS * self.drift(4, set)).max(0.0),
        }
    }
}

/// How far the hand of the player is from where it would be if it kept still: the pitch in
/// cents, and the rest as what it is taken times.
#[derive(Clone, Copy)]
struct Uneven {
    cents: f32,
    bow: f32,
    weight: f32,
    shake_speed: f32,
    shake_depth: f32,
}

impl Default for Uneven {
    fn default() -> Self {
        Self { cents: 0.0, bow: 1.0, weight: 1.0, shake_speed: 1.0, shake_depth: 1.0 }
    }
}

#[derive(Default)]
struct Voice {
    note: u32,
    held: bool,
    /// Counts up with every note, so the oldest voice and the last note can be found.
    started: u32,
    sounding: bool,
    string: BowedString,
    /// The pitch now, and the pitch it slides to.
    hz: f32,
    target: f32,
    slide: f32,
    /// A finger is on the string, so it can shake.
    fingered: bool,
    plucked: bool,
    /// The speed of the bow now, and the speed the note asks for.
    bow: f32,
    speed: f32,
    /// How many times the pressure of the knob the bow presses for this note.
    weight: f32,
    /// How much of the sound of the string is heard now, and how much is asked for. A note
    /// swells from nothing, and the volume of a note that sounds moves it.
    level: f32,
    loud: f32,
    /// A bow close to the bridge moves the bridge more. Half of that is taken back, by this
    /// much, so that the place of the bow changes the tone more than the loudness.
    even: f32,
    /// What the finger that plucks still holds of the string, and how fast it slips.
    pull: f32,
    slips: f32,
    /// The string was let go after the note ended.
    let_go: bool,
    /// How long the note has sounded, in seconds, and where its vibrato is in its turn.
    age: f32,
    turn: f32,
    place: Place,
    /// Falls from 1 to 0 while a voice is being cut.
    fade: f32,
    cut: bool,
    /// What the player does not keep still: where the hand is now, and in how many frames
    /// that is worked out anew.
    wander: Wander,
    uneven: Uneven,
    wanders_in: u32,
    /// What is different for each stroke: how far the finger is from the note, in cents, for
    /// all of it and as it lands, how many times the attack the note swells in and the
    /// vibrato delay the finger waits, and how much more the hair scratches at the start.
    off: f32,
    lands: f32,
    swells: f32,
    waits: f32,
    scratch: f32,
}

/// A violin, a viola, a cello or a double bass, worked out from a model of a string under a
/// bow and of the body of the instrument.
pub struct Bowed {
    rate: f32,
    voices: [Voice; VOICES],
    notes: u32,
    /// The next note slides from the one before it.
    slides: bool,
    kind: usize,
    body: [Body; 2],
    gain: f32,
    wanders: Wanders,
    /// For what is drawn anew for each stroke.
    strokes: Wander,
}

impl Module for Bowed {
    const DESCRIPTOR: Descriptor =
        Descriptor::new("noot.bowed", "Bowed strings").outputs(&[Port::stereo("out")]).params(&[
            Param::switch("instrument", &KINDS, 0),
            Param::switch("play", &PLAYS, 0),
            Param::new("pressure", "", 0.0, 1.0, 0.5),
            Param::new("position", "", 0.0, 1.0, 0.5),
            Param::new("attack", "ms", 5.0, 500.0, 40.0).exponential(),
            Param::new("vibrato", "", 0.0, 1.0, 0.4),
            Param::new("vibrato rate", "Hz", 3.0, 9.0, 5.8),
            Param::new("vibrato delay", "ms", 0.0, 1000.0, 250.0),
            Param::switch("legato", &SWITCH, 0),
            Param::new("glide", "ms", 5.0, 1000.0, 80.0).exponential(),
            Param::new("noise", "", 0.0, 1.0, 0.5),
            Param::new("volume", "dB", -60.0, 6.0, -6.0),
            Param::new("player", "", 0.0, 1.0, 0.5),
        ]);
    const HELP: Help = Help::new(
        "A violin, a viola, a cello or a double bass. The sound is worked out from a model as it plays, not from recordings: a bow holds a string and lets it slip, once in each turn of the string, and the string moves the body of the instrument. A note that is played harder is bowed faster and pressed harder, which is louder and brighter. A note at the pitch of the lowest string is played on the open string, and every other note with a finger, which shakes (vibrato). In the effect column of a pattern, G makes a note slide from the note before it, on the same string and with no new stroke of the bow. The bodies and the strings were set by figures against recordings of single notes of real instruments. Up to 8 notes sound at once.",
        &[
            Str::new("Which instrument it is. Each has its own four strings, its own body and its own range."),
            Str::new("Bowed, or plucked with a finger (pizzicato). It is read when a note starts."),
            Str::new(
                "How hard the bow presses on the string. Lower, the tone is rounder and softer at its edge. Higher, it is brighter and harder, and near the top a few cents flat, as it is on a real string.",
            ),
            Str::new(
                "Where the bow is on the string. 0 is far from the bridge, over the fingerboard, where it presses lightly: soft and round. 1 is close to the bridge, where it presses harder: louder, bright and glassy. It is read when a note starts.",
            ),
            Str::new(
                "How long a note takes to swell to its full sound at the start, and to follow a change of its volume.",
            ),
            Str::new("How far the finger shakes the pitch. An open string does not shake."),
            Str::new("How fast the finger shakes."),
            Str::new("How long a note sounds before the finger starts to shake."),
            Str::new(
                "On: one note at a time. A note that starts while another is held takes over its string and its bow, and slides to its own pitch. It is read when a note starts.",
            ),
            Str::new("How long a slide takes, by legato or by the effect G."),
            Str::new("How uneven the hair of the bow is: the hiss under the tone."),
            Str::new("How loud the module is."),
            Str::new(
                "How far the player is from a machine. A hand cannot keep anything fully still. The speed and the weight of the bow wander a little, and the pitch is never exact. The finger does not shake at one fixed speed and depth, and no two strokes start the same way. At 0 every note is played exactly alike.",
            ),
        ],
    );

    const LISTING: Listing = Listing::new(group::SYNTH).effects(&[effect::shared(
        SLIDE,
        "The pitch slides to this note from the note before, on the same string and with no new stroke of the bow",
    )]);

    const PARTS: &'static [Part] = &[
        Part::group("instrument", &[INSTRUMENT as u32, PLAY as u32]),
        Part::group("bow", &[PRESSURE as u32, POSITION as u32, ATTACK as u32, NOISE as u32]),
        Part::group("vibrato", &[VIBRATO as u32, VIBRATO_RATE as u32, VIBRATO_DELAY as u32]),
        Part::group("from note to note", &[LEGATO as u32, GLIDE as u32]),
    ];

    const PRESETS: &'static [Preset] = &[
        Preset::new("Violin", &[]),
        Preset::new("Viola", &[Set::new(INSTRUMENT, VIOLA)]),
        Preset::new("Cello", &[Set::new(INSTRUMENT, CELLO), Set::new(VIBRATO_RATE, 5.4)]),
        Preset::new(
            "Double bass",
            &[Set::new(INSTRUMENT, DOUBLE_BASS), Set::new(VIBRATO, 0.25), Set::new(VIBRATO_RATE, 5.0)],
        ),
        Preset::new("Plucked violin", &[Set::new(PLAY, PLUCKED)]),
        Preset::new("Plucked double bass", &[Set::new(INSTRUMENT, DOUBLE_BASS), Set::new(PLAY, PLUCKED)]),
        Preset::new("Legato cello", &[Set::new(INSTRUMENT, CELLO), Set::new(LEGATO, ON), Set::new(ATTACK, 80.0)]),
        Preset::new("At the bridge", &[Set::new(POSITION, 0.95), Set::new(VIBRATO, 0.0)]),
        Preset::new(
            "Over the fingerboard",
            &[Set::new(POSITION, 0.1), Set::new(PRESSURE, 0.4), Set::new(ATTACK, 120.0)],
        ),
    ];

    fn new() -> Self {
        Self {
            rate: 48_000.0,
            voices: std::array::from_fn(|_| Voice::default()),
            notes: 0,
            slides: false,
            kind: 0,
            body: std::array::from_fn(|_| Body::new(48_000.0, INSTRUMENTS[0].body, INSTRUMENTS[0].open[0])),
            gain: 0.0,
            wanders: Wanders::default(),
            strokes: Wander::default(),
        }
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.rate = sample_rate as f32;
        // Each voice wanders in its own way, and in the same way each time the song is played.
        for (number, voice) in self.voices.iter_mut().enumerate() {
            let wander = Wander { seed: 0x9e37_79b9u32.wrapping_mul(number as u32 + 1), ..Wander::default() };
            *voice = Voice { string: BowedString::new(self.rate), wander, ..Voice::default() };
        }
        self.wanders = Wanders::new(self.rate);
        self.strokes = Wander { seed: 0x2545_f491, ..Wander::default() };
        let of = INSTRUMENTS[self.kind];
        self.body = std::array::from_fn(|_| Body::new(self.rate, of.body, of.open[0]));
        (self.notes, self.slides) = (0, false);
    }

    fn process(&mut self, p: &mut Process) {
        let frames = p.frames;
        let (left, right) = p.outputs.port(0).split_at_mut(frames);
        left.fill(0.0);
        right.fill(0.0);
        let kind = (p.params[INSTRUMENT] as usize).min(INSTRUMENTS.len() - 1);
        if kind != self.kind {
            // Another instrument: what sounds of the old one stops.
            self.kind = kind;
            let of = INSTRUMENTS[kind];
            self.body = std::array::from_fn(|_| Body::new(self.rate, of.body, of.open[0]));
            self.voices.iter_mut().for_each(|voice| voice.sounding = false);
        }
        let mut from = 0;
        for e in p.events {
            let to = (e.offset as usize).min(frames);
            self.render(from..to, left, right, p.params);
            self.event(e, p.params);
            from = to;
        }
        self.render(from..frames, left, right, p.params);

        let target = db_to_gain(p.params[VOLUME] + INSTRUMENTS[kind].level_db);
        let glide = approach(20.0, self.rate);
        for (l, r) in left.iter_mut().zip(right) {
            self.gain += (target - self.gain) * glide;
            *l = self.body[0].frame(*l) * self.gain;
            *r = self.body[1].frame(*r) * self.gain;
        }
    }
}

impl Bowed {
    fn event(&mut self, e: &Event, params: &[f32]) {
        match e.kind {
            // The effect of a note comes just before the note.
            NOTE_EFFECT if char::from_u32(e.step as u32) == Some(SLIDE) => self.slides = true,
            NOTE_ON => {
                let last = self.notes;
                self.notes += 1;
                let hz = e.pitch as f32;
                let plucked = params[PLAY] == PLUCKED;
                let speed = SLOWEST * (FASTEST / SLOWEST).powf(e.velocity.clamp(0.0, 1.0));
                // A slide goes on from the note that started last, if it still sounds. With
                // legato its key must still be down. A plucked note does not slide.
                let slides = std::mem::take(&mut self.slides);
                let legato = params[LEGATO] == ON;
                let before = self.voices.iter().position(|v| v.sounding && !v.cut && !v.plucked && v.started == last);
                let before = before.filter(|at| !plucked && (slides || legato && self.voices[*at].held));
                if let Some(at) = before {
                    let voice = &mut self.voices[at];
                    (voice.note, voice.held, voice.started) = (e.note, true, self.notes);
                    // The bow stays where it is, which is a larger share of a shorter string
                    // and so moves the bridge less. A new note of that pitch would be bowed
                    // closer to the bridge. The level makes up for it.
                    voice.even *= (hz / voice.target).sqrt();
                    (voice.target, voice.loud) = (hz, voice.even * speed / voice.speed);
                    voice.slide = approach(params[GLIDE], self.rate);
                    voice.fingered = true;
                    voice.string.take_up();
                    voice.let_go = false;
                    return;
                }
                // What is different for each stroke. With the player at nothing, nothing is.
                let player = params[PLAYER];
                let [off, lands, faster, swells, waits, scratch] =
                    std::array::from_fn(|_| player * self.strokes.chance());
                let speed = speed * (1.0 + STROKE_SPEED * faster);
                let bow_at = FAR * (NEAR / FAR).powf(params[POSITION]);
                let stop = INSTRUMENTS[self.kind].stop(hz, bow_at, plucked);
                // A free voice, or else the one whose note ended longest ago, or else the one
                // that has sounded longest.
                let voice = self.voices.iter_mut().min_by_key(|v| (v.sounding, v.held, v.started)).unwrap();
                voice.string.clear();
                (voice.note, voice.held, voice.started, voice.sounding) = (e.note, true, self.notes, true);
                (voice.hz, voice.target, voice.speed) = (hz, hz, speed);
                let towards_bridge = 2.0 * params[POSITION] - 1.0;
                let end = if towards_bridge < 0.0 { OVER_THE_BOARD } else { AT_THE_BRIDGE };
                voice.weight = (SOFT + (HARD - SOFT) * e.velocity.clamp(0.0, 1.0)) * end.powf(towards_bridge.abs());
                (voice.fingered, voice.plucked, voice.let_go) = (stop.fingered(), plucked, false);
                (voice.age, voice.turn) = (0.0, 0.0);
                voice.place = Place::default();
                (voice.fade, voice.cut) = (1.0, false);
                (voice.off, voice.lands) = (OFF_CENTS * off, LANDS_CENTS * lands);
                (voice.swells, voice.waits) = ((STROKE_SWELL * swells).exp2(), 1.0 + STROKE_WAITS * waits);
                voice.scratch = if plucked { 0.0 } else { SCRATCH * 0.5 * (player + scratch.abs()) };
                voice.string.stop(&stop);
                (voice.pull, voice.slips) = (0.0, 0.0);
                if plucked {
                    let gain = db_to_gain(INSTRUMENTS[self.kind].plucked_db);
                    (voice.bow, voice.level, voice.loud, voice.even) = (0.0, gain, gain, gain);
                    voice.pull = speed / FASTEST;
                    voice.slips = voice.pull / (SLIP_MS * 0.001 * self.rate);
                    voice.string.pull(voice.pull);
                } else {
                    // The string starts in the movement of a clean tone at the full speed of
                    // the bow, and the note swells from nothing: see `BowedString::start`.
                    voice.even = (bow_at / (FAR * NEAR).sqrt()).sqrt();
                    (voice.bow, voice.level, voice.loud) = (speed, 0.0, voice.even);
                    voice.string.start(speed);
                }
            }
            NOTE_VOLUME => {
                let speed = SLOWEST * (FASTEST / SLOWEST).powf(e.velocity.clamp(0.0, 1.0));
                self.voices
                    .iter_mut()
                    .filter(|v| v.held && v.note == e.note)
                    .for_each(|v| v.loud = v.even * speed / v.speed);
            }
            NOTE_OFF => self.voices.iter_mut().filter(|v| v.note == e.note).for_each(|v| v.held = false),
            ALL_NOTES_OFF => self.voices.iter_mut().for_each(|v| v.held = false),
            NOTE_CUT => self.voices.iter_mut().filter(|v| v.note == e.note).for_each(|v| v.cut = true),
            NOTE_PAN => {
                self.voices.iter_mut().filter(|v| v.held && v.note == e.note).for_each(|v| v.place.move_to(e.velocity))
            }
            _ => {}
        }
    }

    /// Adds every sounding voice into the two sides, as its string moves the bridge.
    fn render(&mut self, frames: std::ops::Range<usize>, left: &mut [f32], right: &mut [f32], params: &[f32]) {
        let cut = 1.0 / (CUT_MS * 0.001 * self.rate);
        let pan = approach(PAN_MS, self.rate);
        let lift = approach(LIFT_MS, self.rate);
        let player = params[PLAYER];
        let fall = |ms: f32| (-1.0 / (ms * 0.001 * self.rate)).exp();
        let (settles, smooths) = (fall(LANDS_MS), fall(SCRATCH_MS));
        let press = LIGHT * (HEAVY / LIGHT).powf(params[PRESSURE]);
        let (shake, shakes, waits) = (
            params[VIBRATO] * WIDEST_CENTS * LN_2 / 1200.0,
            params[VIBRATO_RATE] / self.rate,
            params[VIBRATO_DELAY] * 0.001,
        );
        let noise = ROUGHEST * params[NOISE];
        let rings = INSTRUMENTS[self.kind].rings_s;
        let (left, right) = (&mut left[frames.clone()], &mut right[frames]);
        for voice in self.voices.iter_mut().filter(|v| v.sounding) {
            let attack = approach(params[ATTACK] * voice.swells, self.rate);
            for (left, right) in left.iter_mut().zip(right.iter_mut()) {
                if voice.cut {
                    voice.fade -= cut;
                }
                if voice.fade <= 0.0 || voice.let_go && voice.string.quiet() {
                    voice.sounding = false;
                    break;
                }
                if player <= 0.0 {
                    voice.uneven = Uneven::default();
                } else if voice.wanders_in == 0 {
                    voice.uneven = voice.wander.next(&self.wanders, player);
                    voice.wanders_in = WANDERS_EVERY;
                }
                voice.wanders_in = voice.wanders_in.saturating_sub(1);
                let hand = voice.uneven;
                (voice.lands, voice.scratch) = (voice.lands * settles, voice.scratch * smooths);

                voice.hz += (voice.target - voice.hz) * voice.slide;
                voice.age += 1.0 / self.rate;
                voice.turn = (voice.turn + shakes * hand.shake_speed).fract();
                // An open string has the pitch it was tuned to: only a finger can be off it.
                let (in_by, off) = match voice.fingered {
                    true => (
                        ((voice.age - waits * voice.waits) / COMES_IN_S).clamp(0.0, 1.0),
                        1.0 + (hand.cents + voice.off + voice.lands) * LN_2 / 1200.0,
                    ),
                    false => (0.0, 1.0),
                };
                voice.string.bend(voice.hz * off * (1.0 + shake * hand.shake_depth * in_by * (TAU * voice.turn).sin()));

                let bowed = voice.held && !voice.plucked;
                voice.bow += (if bowed { voice.speed } else { 0.0 } - voice.bow) * lift;
                voice.level += (voice.loud - voice.level) * attack;
                let bow = voice.bow * hand.bow;
                let force = voice.string.force_for(bow, (press * voice.weight * hand.weight).min(HARDEST));
                let hair = (noise + voice.scratch).min(0.9);
                let sound = voice.string.frame(bow, force, hair, voice.pull) * voice.level;
                voice.pull = (voice.pull - voice.slips).max(0.0);
                // The bow has left the string, or the finger has let it go: it rings for a moment.
                if !voice.held && !voice.let_go && voice.bow < STOPPED {
                    voice.string.let_go(rings);
                    (voice.let_go, voice.bow) = (true, 0.0);
                }
                let sides = voice.place.next(pan);
                *left += sound * voice.fade * sides[0];
                *right += sound * voice.fade * sides[1];
            }
        }
    }
}
