//! A chip synth: the pulse, the triangle and the noise of the sound chips of old home
//! computers and game machines. It has one voice, as one channel of such a chip has. Notes
//! held together are played one after the other, so fast that they are heard as a chord.

use noot_dsp::{Envelope, Place, Shape, approach, db_to_gain, edge, semitones};
use noot_module_api::*;
use std::f32::consts::TAU;

pub const WAVE: usize = 0;
pub const WIDTH: usize = 1;
pub const SWEEP: usize = 2;
pub const SWEEP_TIME: usize = 3;
pub const ARPEGGIO: usize = 4;
pub const BEND: usize = 5;
pub const BEND_TIME: usize = 6;
pub const VIBRATO: usize = 7;
pub const VIBRATO_SPEED: usize = 8;
pub const ATTACK: usize = 9;
pub const DECAY: usize = 10;
pub const SUSTAIN: usize = 11;
pub const RELEASE: usize = 12;
pub const ROUGH: usize = 13;
pub const VOLUME: usize = 14;

pub const PULSE: f32 = 0.0;
pub const TRIANGLE: f32 = 1.0;
pub const NOISE: f32 = 2.0;
const WAVES: [Str; 3] = [Str::new("pulse"), Str::new("triangle"), Str::new("noise")];
pub const SMOOTH: f32 = 0.0;
pub const ROUGHLY: f32 = 1.0;
const OFF_ON: [Str; 2] = [Str::new("off"), Str::new("on")];

/// The most keys that take turns.
const KEYS: usize = 8;
/// The steps the volume and the triangle move in when it is rough.
const STEPS: f32 = 16.0;
/// The noise takes a new value this many times in each turn of the note.
const NOISE_FASTER: f32 = 32.0;
/// How long a note that is cut takes to fade away.
const CUT_MS: f32 = 5.0;
const PAN_MS: f32 = 20.0;

/// One of the keys that take turns.
#[derive(Clone, Copy, Default)]
struct Key {
    note: u32,
    pitch: f32,
    down: bool,
}

pub struct Chip {
    rate: f32,
    /// The keys that take turns, lowest first.
    keys: [Key; KEYS],
    count: usize,
    /// A key is down. The keys that were let go last are kept for as long as they ring.
    held: bool,
    /// Seconds since the last key went down.
    time: f32,
    phase: f32,
    vibrato: f32,
    /// The noise: where its turn has got to, the bits it is made from, and its value now.
    turn: f32,
    bits: u16,
    bit: f32,
    envelope: Envelope,
    velocity: f32,
    /// The note was cut: what is left of it, from 1 down to nothing.
    cut: bool,
    fade: f32,
    place: Place,
    /// The volume as it is now. None until the first sound, so that it is not faded in.
    gain: Option<f32>,
}

impl Module for Chip {
    const DESCRIPTOR: Descriptor =
        Descriptor::new("noot.chip", "Chip synth").outputs(&[Port::stereo("out")]).params(&[
            Param::switch("wave", &WAVES, 0),
            Param::new("width", "", 0.05, 0.95, 0.5),
            Param::new("sweep", "", -0.9, 0.9, 0.0),
            Param::new("sweep time", "ms", 10.0, 5000.0, 500.0).exponential(),
            Param::new("arpeggio", "Hz", 5.0, 120.0, 50.0).exponential(),
            Param::new("bend", "semitones", -48.0, 48.0, 0.0),
            Param::new("bend time", "ms", 5.0, 2000.0, 80.0).exponential(),
            Param::new("vibrato", "semitones", 0.0, 2.0, 0.0),
            Param::new("vibrato rate", "Hz", 1.0, 20.0, 6.0),
            Param::new("attack", "ms", 0.1, 2000.0, 1.0).exponential(),
            Param::new("decay", "ms", 1.0, 5000.0, 200.0).exponential(),
            Param::new("sustain", "", 0.0, 1.0, 0.6),
            Param::new("release", "ms", 1.0, 5000.0, 60.0).exponential(),
            Param::switch("rough", &OFF_ON, 0),
            Param::new("volume", "dB", -60.0, 6.0, -12.0),
        ]);
    const HELP: Help = Help::new(
        "The sound of the chips in old home computers and game machines: a pulse wave, a triangle wave or noise. \
It has one voice. Notes that are held together take turns, so fast that they are heard as a chord. Use one chip \
synth for each line of the music, as each channel of a chip played one.",
        &[
            Str::new("A pulse wave, a triangle wave or noise. The pitch of a note sets how fine the noise is."),
            Str::new(
                "How much of each turn the pulse is up. Half is a square wave, and a narrow pulse is thin and nasal.",
            ),
            Str::new("How far the width moves as a note plays."),
            Str::new("How long the width takes to move that far."),
            Str::new("How many times a second the notes that are held together take turns."),
            Str::new("How far from its pitch a note starts. Up high and coming down fast makes drums and lasers."),
            Str::new("How long a note takes to reach its pitch."),
            Str::new("How far the pitch wavers each way."),
            Str::new("How fast the pitch wavers."),
            Str::new("How long a note takes to reach full level."),
            Str::new("How long a note takes to fall to its sustain level."),
            Str::new("The level a note holds at while its key is down."),
            Str::new("How long a note takes to die away after its key is let go."),
            Str::new("As on the machines: the volume and the triangle move in sixteen steps, and no edge is rounded."),
            Str::new("How loud it is."),
        ],
    );
    const LISTING: Listing = Listing::new(group::SYNTH);
    const PARTS: &'static [Part] = &[
        Part::group("wave", &[WAVE as u32, ROUGH as u32, WIDTH as u32, SWEEP as u32, SWEEP_TIME as u32]),
        Part::group("pitch", &[ARPEGGIO as u32, BEND as u32, BEND_TIME as u32, VIBRATO as u32, VIBRATO_SPEED as u32]),
        Part::envelope("volume envelope", &[ATTACK as u32, DECAY as u32, SUSTAIN as u32, RELEASE as u32]),
        Part::group("volume envelope", &[ATTACK as u32, DECAY as u32, SUSTAIN as u32, RELEASE as u32]),
    ];
    const PRESETS: &'static [Preset] = &[
        Preset::new("Square lead", &[Set::new(VIBRATO, 0.25), Set::new(SUSTAIN, 0.7), Set::new(ROUGH, ROUGHLY)]),
        Preset::new(
            "Thin lead",
            &[Set::new(WIDTH, 0.125), Set::new(SWEEP, 0.25), Set::new(SWEEP_TIME, 400.0), Set::new(ROUGH, ROUGHLY)],
        ),
        Preset::new(
            "Triangle bass",
            &[Set::new(WAVE, TRIANGLE), Set::new(SUSTAIN, 1.0), Set::new(RELEASE, 30.0), Set::new(ROUGH, ROUGHLY)],
        ),
        Preset::new(
            "Chip kick",
            &[
                Set::new(WAVE, TRIANGLE),
                Set::new(BEND, 30.0),
                Set::new(BEND_TIME, 70.0),
                Set::new(DECAY, 180.0),
                Set::new(SUSTAIN, 0.0),
                Set::new(ROUGH, ROUGHLY),
            ],
        ),
        Preset::new(
            "Chip snare",
            &[Set::new(WAVE, NOISE), Set::new(DECAY, 120.0), Set::new(SUSTAIN, 0.0), Set::new(ROUGH, ROUGHLY)],
        ),
        Preset::new(
            "Laser",
            &[
                Set::new(WIDTH, 0.25),
                Set::new(BEND, 36.0),
                Set::new(BEND_TIME, 250.0),
                Set::new(DECAY, 300.0),
                Set::new(SUSTAIN, 0.0),
                Set::new(ROUGH, ROUGHLY),
            ],
        ),
    ];

    fn new() -> Self {
        Self {
            rate: 48_000.0,
            keys: [Key::default(); KEYS],
            count: 0,
            held: false,
            time: 0.0,
            phase: 0.0,
            vibrato: 0.0,
            turn: 0.0,
            bits: 1,
            bit: 1.0,
            envelope: Envelope::default(),
            velocity: 1.0,
            cut: false,
            fade: 1.0,
            place: Place::default(),
            gain: None,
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
    }
}

impl Chip {
    fn key(&mut self, note: u32) -> Option<&mut Key> {
        self.keys[..self.count].iter_mut().find(|key| key.note == note && key.down)
    }

    /// Takes out the keys that were let go while others stayed down.
    fn tidy(&mut self) {
        let mut kept = 0;
        for at in 0..self.count {
            if self.keys[at].down {
                self.keys[kept] = self.keys[at];
                kept += 1;
            }
        }
        self.count = kept;
    }

    fn event(&mut self, e: &Event) {
        match e.kind {
            NOTE_ON => {
                // A note that is dying away does not take turns with the new one.
                if let Some(key) = self.key(e.note) {
                    key.down = false;
                }
                self.tidy();
                if !self.held {
                    self.place = Place::default();
                }
                if self.cut {
                    self.envelope = Envelope::default();
                }
                if self.count < KEYS {
                    let pitch = e.pitch as f32;
                    let at = self.keys[..self.count].iter().position(|key| key.pitch > pitch).unwrap_or(self.count);
                    self.keys.copy_within(at..self.count, at + 1);
                    self.keys[at] = Key { note: e.note, pitch, down: true };
                    self.count += 1;
                }
                (self.held, self.cut, self.fade, self.velocity) = (true, false, 1.0, e.velocity);
                // Every note starts the same: its slide, its sweep, its vibrato and its noise.
                (self.time, self.vibrato, self.turn, self.bits) = (0.0, 0.0, 0.0, 1);
                self.envelope.on();
            }
            NOTE_OFF | NOTE_CUT => {
                let Some(key) = self.key(e.note) else { return };
                key.down = false;
                // Keys that are let go together ring on together. One that is let go while
                // others stay down leaves at the next frame.
                if self.keys[..self.count].iter().any(|key| key.down) {
                    return;
                }
                self.held = false;
                if e.kind == NOTE_CUT {
                    self.cut = true;
                } else {
                    self.envelope.off();
                }
            }
            ALL_NOTES_OFF => {
                self.keys.iter_mut().for_each(|key| key.down = false);
                self.held = false;
                self.envelope.off();
            }
            NOTE_VOLUME if self.key(e.note).is_some() => self.velocity = e.velocity,
            NOTE_PAN if self.key(e.note).is_some() => self.place.move_to(e.velocity),
            _ => {}
        }
    }

    fn render(&mut self, left: &mut [f32], right: &mut [f32], params: &[f32]) {
        let rate = self.rate;
        let (wave, rough) = (params[WAVE].round(), params[ROUGH].round() == ROUGHLY);
        let shape = Shape::new(params[ATTACK], params[DECAY], params[SUSTAIN], params[RELEASE], rate);
        let (sweep_time, slide_time) = (params[SWEEP_TIME] * 0.001, params[BEND_TIME] * 0.001);
        let fade = 1.0 / (CUT_MS * 0.001 * rate);
        let (pan, glide) = (approach(PAN_MS, rate), approach(20.0, rate));
        let volume = db_to_gain(params[VOLUME]);
        let mut gain = self.gain.unwrap_or(volume);
        if self.held && !left.is_empty() {
            self.tidy();
        }
        for (l, r) in left.iter_mut().zip(right) {
            gain += (volume - gain) * glide;
            if self.envelope.idle() {
                (*l, *r) = (0.0, 0.0);
                continue;
            }
            let time = self.time;
            self.time += 1.0 / rate;
            // The keys take turns, the lowest first.
            let pitch = self.keys[(time * params[ARPEGGIO]) as usize % self.count].pitch;
            self.vibrato = (self.vibrato + params[VIBRATO_SPEED] / rate).fract();
            let slide = params[BEND] * (1.0 - time / slide_time).max(0.0);
            let bend = slide + params[VIBRATO] * (self.vibrato * TAU).sin();
            let step = (pitch * semitones(bend) / rate).min(0.5);
            let at = self.phase;
            self.phase = (at + step).fract();

            let sound = if wave == TRIANGLE {
                let up = 2.0 * (at - 0.5).abs();
                if rough { (up * STEPS).floor().min(STEPS - 1.0) / (0.5 * (STEPS - 1.0)) - 1.0 } else { 2.0 * up - 1.0 }
            } else if wave == NOISE {
                // A new value each time its turn comes round, from the bits of a shift
                // register: a low note is a rumble of steps and a high one is a hiss.
                self.turn += (step * NOISE_FASTER).min(1.0);
                if self.turn >= 1.0 {
                    self.turn -= 1.0;
                    let new = (self.bits ^ (self.bits >> 1)) & 1;
                    self.bits = (self.bits >> 1) | (new << 14);
                    self.bit = if self.bits & 1 == 1 { 1.0 } else { -1.0 };
                }
                self.bit
            } else {
                let width = (params[WIDTH] + params[SWEEP] * (time / sweep_time).min(1.0)).clamp(0.05, 0.95);
                let up = if at < width { 1.0 } else { -1.0 };
                let rounded = if rough { 0.0 } else { edge(at, step) - edge((at + 1.0 - width).fract(), step) };
                // Less what it is on average, so that a narrow pulse is not all to one side.
                up + rounded - (2.0 * width - 1.0)
            };

            let mut level = self.envelope.next(&shape) * self.velocity;
            if rough {
                level = (level * (STEPS - 1.0)).round() / (STEPS - 1.0);
            }
            if self.cut {
                self.fade -= fade;
                if self.fade <= 0.0 {
                    (self.envelope, self.cut, self.fade) = (Envelope::default(), false, 0.0);
                }
            }
            let out = sound * level * self.fade * gain;
            let [to_left, to_right] = self.place.next(pan);
            (*l, *r) = (out * to_left, out * to_right);
        }
        self.gain = Some(gain);
    }
}
