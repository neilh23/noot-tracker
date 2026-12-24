use noot_dsp::{Bar, Overtone, Place, Strike, approach, db_to_gain};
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

pub const MARIMBA: f32 = 0.0;
pub const XYLOPHONE: f32 = 1.0;
pub const VIBRAPHONE: f32 = 2.0;
pub const GLOCKENSPIEL: f32 = 3.0;
pub const CELESTA: f32 = 4.0;
pub const TUBULAR_BELLS: f32 = 5.0;
pub const TIMPANI: f32 = 6.0;
const TYPES: [Str; 7] = [
    Str::new("marimba"),
    Str::new("xylophone"),
    Str::new("vibraphone"),
    Str::new("glockenspiel"),
    Str::new("celesta"),
    Str::new("tubular bells"),
    Str::new("timpani"),
];

pub const RINGS_ON: f32 = 0.0;
pub const DAMPS: f32 = 1.0;
const KEY_UPS: [Str; 2] = [Str::new("rings on"), Str::new("damps")];

/// An instrument: its overtones, the first of which is the note itself, and how much
/// shorter a note rings for each octave it is higher (1 is half as long).
pub struct Kind {
    pub overtones: &'static [Overtone],
    pub falls: f32,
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
    },
    Kind {
        overtones: &[tone(1.0, 1.0, 0.7), tone(3.0, 0.5, 0.35), tone(6.7, 0.25, 0.15), tone(11.0, 0.1, 0.08)],
        falls: 0.85,
    },
    Kind {
        overtones: &[tone(1.0, 1.0, 7.0), tone(4.0, 0.25, 2.5), tone(10.0, 0.08, 1.0), tone(19.3, 0.02, 0.4)],
        falls: 0.4,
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
    },
    Kind { overtones: &[tone(1.0, 1.0, 3.0), tone(2.756, 0.12, 1.0), tone(5.404, 0.04, 0.4)], falls: 0.5 },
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

/// A stroke on a kettledrum as it was asked for: the pitch of the drum, how hard it is
/// struck, and the mallet, the place, the ring and the sub-bass that were set then.
#[derive(Clone, Copy, Default)]
struct Stroke {
    hz: f32,
    velocity: f32,
    mallet: f32,
    at: f32,
    ring: f32,
    sub: f32,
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
    /// The last stroke on the skin. It has not met the skin yet if `waits` says in how many
    /// frames it does.
    stroke: Stroke,
    waits: Option<u32>,
    velocity: f32,
    place: Place,
    /// Falls from 1 to 0 while a voice is being cut.
    fade: f32,
    cut: bool,
}

impl Voice {
    /// The stroke meets the skin, which goes on with what it was doing.
    fn land(&mut self, rate: f32) {
        let Stroke { hz, velocity, mallet, at, ring, sub } = self.stroke;
        let modes: [Overtone; MODES.len() + 1] = std::array::from_fn(|number| match MODES.get(number) {
            Some(m) => Overtone::new(m.ratio, m.level * moves(m, at), m.ring),
            None => Overtone::new(SUB.ratio, SUB.level * sub * moves(&SUB, at), SUB.ring),
        });
        let mallet = mallet - SKIN_SOFTER * (1.0 - velocity);
        let strike = Strike { mallet, at: 0.0, tube: 0.0, ring, falls: SKIN_FALLS };
        self.bar.strike_again(hz, velocity, &modes, &strike, rate);
        self.waits = None;
    }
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
        ]);
    const HELP: Help = Help::new(
        "Bars, plates, tubes and kettledrums that are hit with a mallet. The sound is worked out from a model, not from a recording: each instrument is the set of overtones it has and the time each of them rings. A note that is played harder is brighter as well as louder. Several notes can ring at once. With the timpani, each note is a kettledrum that is tuned to it, and it sounds an octave under its key. A second stroke on a drum that still rings adds to its ring, so notes that follow each other fast make a roll. Such a stroke meets the skin a few thousandths of a second late, by chance, as the hands of a player do.",
        &[
            Str::new(
                "The instrument: marimba, xylophone, vibraphone, glockenspiel, celesta, tubular bells or timpani.",
            ),
            Str::new(
                "How hard the mallet is. A soft one gives a dark and round sound. A hard one gives a bright sound with a click at its start. It is read when a note starts.",
            ),
            Str::new(
                "Where the bar is struck: 0 is its middle and 1 is its end. Some overtones do not move in the middle of a bar, so a bar struck there has a plainer sound. The skin of a kettledrum is struck about three quarters of the way out, where the note is clearest. In its middle there is a dull thump with almost no note. It is read when a note starts.",
            ),
            Str::new(
                "How long a note rings, as so many times what is usual for the instrument. A higher note rings for less time than a lower one. It is read when a note starts.",
            ),
            Str::new(
                "How much is heard of the tube under the bar. The tube sounds the note itself: with more of it the note is louder and fuller, and dies away a little sooner. For the timpani it is the sub-bass: a tone an octave under the note, which gives the drum weight. At 0 there is none. It is read when a note starts.",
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
        ],
    );

    const LISTING: Listing = Listing::new(group::SYNTH);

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
                // A free voice, or else the one that has been sounding longest.
                let voice = self.voices.iter_mut().min_by_key(|v| if v.bar.quiet() { 0 } else { v.started }).unwrap();
                voice.note = e.note;
                (voice.held, voice.stopped) = (true, false);
                (voice.skin, voice.waits) = (false, None);
                voice.started = self.notes;
                voice.velocity = e.velocity;
                voice.place = Place::default();
                (voice.fade, voice.cut) = (1.0, false);
                let kind = &KINDS[(params[TYPE].round() as usize).min(KINDS.len() - 1)];
                let strike = Strike {
                    mallet: params[MALLET] - SOFTER * (1.0 - e.velocity.clamp(0.0, 1.0)),
                    at: params[AT],
                    tube: params[TUBE],
                    ring: params[RING],
                    falls: kind.falls,
                };
                let hz = (e.pitch as f32).clamp(8.0, 0.4 * self.rate);
                voice.bar.strike(hz, 1.0, kind.overtones, &strike, self.rate);
            }
            NOTE_OFF => self.voices.iter_mut().filter(|v| v.note == e.note).for_each(|v| v.held = false),
            ALL_NOTES_OFF => self.voices.iter_mut().for_each(|v| (v.held, v.stopped) = (false, true)),
            NOTE_CUT => {
                self.voices.iter_mut().filter(|v| v.note == e.note).for_each(|v| (v.cut, v.waits) = (true, None))
            }
            NOTE_VOLUME => {
                let bars = self.voices.iter_mut().filter(|v| v.held && v.note == e.note && !v.skin);
                bars.for_each(|v| v.velocity = e.velocity)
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
        let rings = |v: &Voice| v.skin && (!v.bar.quiet() || v.waits.is_some()) && !v.cut && v.step == e.step;
        let again = self.voices.iter().position(rings);
        let late = self.chance();
        let rate = self.rate;
        let voice = match again {
            Some(at) => &mut self.voices[at],
            None => {
                let voice = self.voices.iter_mut().min_by_key(|v| if v.bar.quiet() { 0 } else { v.started });
                let voice = voice.unwrap();
                (voice.bar, voice.place, voice.waits) = (Bar::default(), Place::default(), None);
                voice
            }
        };
        // A stroke that still waits meets the skin now, before the new one takes its place.
        if voice.waits.is_some() {
            voice.land(rate);
        }
        (voice.note, voice.step, voice.started) = (e.note, e.step, self.notes);
        (voice.held, voice.stopped, voice.skin) = (true, false, true);
        (voice.fade, voice.cut, voice.velocity) = (1.0, false, 1.0);
        let hz = (SKIN_UNDER_KEY * e.pitch as f32).clamp(8.0, 0.1 * rate);
        voice.stroke = Stroke {
            hz,
            velocity: e.velocity.clamp(0.0, 1.0),
            mallet: params[MALLET],
            at: EDGE * params[AT].clamp(0.0, 1.0),
            ring: params[RING],
            sub: params[TUBE].clamp(0.0, 1.0),
        };
        // The hands of a player do not fall evenly to the thousandth of a second, so each
        // stroke of a roll meets the skin somewhere else in its turn, and on the whole the
        // strokes add. Strokes that fall just as a song places them would all meet it at the
        // same place: on one drum and at one speed every stroke would push the skin on, and
        // on another every stroke would stop it. So a stroke on a skin that rings is up to
        // one turn of the note late, by chance.
        match again {
            Some(_) => voice.waits = Some((late * rate / hz) as u32),
            None => voice.land(rate),
        }
    }

    /// A number from 0 to 1 that nothing can tell from chance.
    fn chance(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        (self.seed >> 8) as f32 / (1 << 24) as f32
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
        for voice in self.voices.iter_mut().filter(|v| !v.bar.quiet() || v.waits.is_some()) {
            let free = voice.held || params[KEY_UP] == RINGS_ON && !voice.stopped;
            let damp = if free { 1.0 } else { damped };
            for (i, (left, right)) in left.iter_mut().zip(right.iter_mut()).enumerate() {
                match voice.waits {
                    Some(0) => voice.land(rate),
                    Some(frames) => voice.waits = Some(frames - 1),
                    None => {}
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
