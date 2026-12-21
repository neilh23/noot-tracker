use noot_dsp::{Bar, Overtone, Place, Strike, approach, db_to_gain};
use noot_module_api::*;
use std::f32::consts::TAU;

const VOICES: usize = 16;
/// A voice that is cut fades out over this long, so that it does not click.
const CUT_MS: f32 = 4.0;
/// A sounding note that is moved between left and right takes this long to get there.
const PAN_MS: f32 = 5.0;
/// A bar that is damped dies away in this long.
const DAMPED_S: f32 = 0.08;
/// A note that is played more softly is struck with a softer mallet, by up to this much.
const SOFTER: f32 = 0.5;
/// The most the motor takes away of the note itself, when its discs close the tubes.
const CLOSED: f32 = 0.7;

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
const TYPES: [Str; 6] = [
    Str::new("marimba"),
    Str::new("xylophone"),
    Str::new("vibraphone"),
    Str::new("glockenspiel"),
    Str::new("celesta"),
    Str::new("tubular bells"),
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

/// The instruments, in the order of the type switch. A marimba and a vibraphone have bars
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

#[derive(Clone, Copy, Default)]
struct Voice {
    note: u32,
    /// The key is still down.
    held: bool,
    /// Every note was told to stop: the bar is damped, whatever the switch says.
    stopped: bool,
    /// Counts up with every note, so the oldest voice can be found.
    started: u32,
    bar: Bar,
    velocity: f32,
    place: Place,
    /// Falls from 1 to 0 while a voice is being cut.
    fade: f32,
    cut: bool,
}

/// Bars, plates and tubes that are struck with a mallet, worked out from a model.
pub struct Bars {
    rate: f32,
    voices: [Voice; VOICES],
    notes: u32,
    /// Where the discs of the motor are in their turn, from 0 to 1.
    discs: f32,
    gain: f32,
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
        "Bars, plates and tubes that are hit with a mallet. The sound is worked out from a model, not from a recording: each instrument is the set of overtones it has and the time each of them rings. A note that is played harder is brighter as well as louder. Several notes can ring at once.",
        &[
            Str::new("The instrument: marimba, xylophone, vibraphone, glockenspiel, celesta or tubular bells."),
            Str::new(
                "How hard the mallet is. A soft one gives a dark and round sound. A hard one gives a bright sound with a click at its start. It is read when a note starts.",
            ),
            Str::new(
                "Where the bar is struck: 0 is its middle and 1 is its end. Some overtones do not move in the middle of a bar, so a bar struck there has a plainer sound. It is read when a note starts.",
            ),
            Str::new(
                "How long a note rings, as so many times what is usual for the instrument. A higher note rings for less time than a lower one. It is read when a note starts.",
            ),
            Str::new(
                "How much is heard of the tube under the bar. The tube sounds the note itself: with more of it the note is louder and fuller, and dies away a little sooner. It is read when a note starts.",
            ),
            Str::new(
                "The motor of the vibraphone: how many times a second its discs turn. The other instruments have no motor.",
            ),
            Str::new(
                "The motor of the vibraphone: how deep the slow wobble is that its turning discs give. At 0 the motor is off.",
            ),
            Str::new(
                "What letting go of the key does: the note rings on, or it is damped, as by the pedal of a vibraphone.",
            ),
            Str::new("How loud the module is."),
        ],
    );

    const LISTING: Listing = Listing::new(group::SYNTH);

    fn new() -> Self {
        Self { rate: 48_000.0, voices: [Voice::default(); VOICES], notes: 0, discs: 0.0, gain: 0.0 }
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

impl Bars {
    fn event(&mut self, e: &Event, params: &[f32]) {
        match e.kind {
            NOTE_ON => {
                self.notes += 1;
                // A free voice, or else the one that has been sounding longest.
                let voice = self.voices.iter_mut().min_by_key(|v| if v.bar.quiet() { 0 } else { v.started }).unwrap();
                voice.note = e.note;
                (voice.held, voice.stopped) = (true, false);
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
        let cut = 1.0 / (CUT_MS * 0.001 * rate);
        let pan = approach(PAN_MS, rate);
        let damped = (-6.908 / (DAMPED_S * rate)).exp();
        // Only the vibraphone has a motor. Its discs go on turning while no note sounds.
        let deep = if params[TYPE].round() == VIBRAPHONE { CLOSED * params[MOTOR].clamp(0.0, 1.0) } else { 0.0 };
        let (discs, turn) = (self.discs, params[MOTOR_SPEED] / rate);
        self.discs = (discs + turn * left.len() as f32).fract();
        for voice in self.voices.iter_mut().filter(|v| !v.bar.quiet()) {
            let free = voice.held || params[KEY_UP] == RINGS_ON && !voice.stopped;
            let damp = if free { 1.0 } else { damped };
            for (i, (left, right)) in left.iter_mut().zip(right.iter_mut()).enumerate() {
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
