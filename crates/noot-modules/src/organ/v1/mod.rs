//! A tonewheel organ: nine drawbars, a key click, a percussion tone, and a turning speaker.
//! Every key that is held sounds.

use noot_dsp::{DelayLine, Place, approach, db_to_gain};
use noot_module_api::*;
use std::f32::consts::TAU;

/// The first nine settings are the drawbars, from the lowest.
pub const DRAWBARS: usize = 9;
pub const CLICK: usize = 9;
pub const PERCUSSION: usize = 10;
pub const PERCUSSION_PITCH: usize = 11;
pub const PERCUSSION_DECAY: usize = 12;
pub const SPEAKER: usize = 13;
pub const VOLUME: usize = 14;

pub const SECOND: f32 = 0.0;
pub const THIRD: f32 = 1.0;
const PITCHES: [Str; 2] = [Str::new("second"), Str::new("third")];
pub const OFF: f32 = 0.0;
pub const SLOW: f32 = 1.0;
pub const FAST: f32 = 2.0;
const SPEEDS: [Str; 3] = [Str::new("off"), Str::new("slow"), Str::new("fast")];

/// The pitch of each drawbar, in turns for each turn of the lowest. The lowest is an octave
/// below the note, and the third is the note itself.
pub const MULTIPLES: [usize; DRAWBARS] = [1, 3, 2, 4, 6, 8, 10, 12, 16];
/// The percussion tone: the second or the third overtone of the note.
const STRUCK: [usize; 2] = [4, 6];
/// Each step a drawbar is pushed in makes its tone this much quieter, in dB.
const STEP_DB: f32 = 3.0;
/// How loud a drawbar that is all the way out is, and the percussion and the click at their loudest.
const BAR: f32 = 0.25;
const STRUCK_LEVEL: f32 = 0.5;
const CLICK_LEVEL: f32 = 0.4;

const VOICES: usize = 64;
/// How long a key takes to come in and to die away, a cut key to stop, and the click to pass.
const ON_MS: f32 = 2.0;
const OFF_MS: f32 = 8.0;
const CUT_MS: f32 = 2.0;
const CLICK_MS: f32 = 4.0;
const PAN_MS: f32 = 20.0;
const SILENT: f32 = 1e-4;

/// The turning speaker. Its horn plays what is above this, and its drum what is below.
const SPLIT_HZ: f32 = 800.0;
/// For the horn and for the drum: turns a second when slow and when fast, how long it takes
/// to change speed in ms, how far its sound moves to and fro in ms, and how much louder it
/// is when it faces the listener.
const TURNS: [[f32; 2]; 2] = [[0.8, 6.7], [0.67, 5.7]];
const SPIN_MS: [f32; 2] = [1000.0, 5000.0];
const SWING_MS: [f32; 2] = [0.25, 0.12];
const FACING: [f32; 2] = [0.45, 0.25];
/// How long the speaker takes to come in when it is switched on.
const SWITCH_MS: f32 = 100.0;

#[derive(Clone, Copy, Default)]
struct Voice {
    note: u32,
    held: bool,
    /// It started at this frame: it is not yet known whether it is the first key of a run.
    new: bool,
    cut: bool,
    /// How far the lowest drawbar turns each frame, and where it is in its turn.
    step: f32,
    phase: f32,
    /// The highest multiple that can be played without a false tone.
    top: usize,
    velocity: f32,
    level: f32,
    click: f32,
    place: Place,
}

/// One of the two turning parts of the speaker.
struct Rotor {
    line: DelayLine,
    /// Where it is in its turn, and how many turns a second it makes now.
    angle: f32,
    speed: f32,
}

pub struct Organ {
    rate: f32,
    voices: [Voice; VOICES],
    /// How loud the percussion tone is now, from 1 when a run starts down to nothing.
    struck: f32,
    luck: u32,
    /// What is below the split of the speaker.
    low: f32,
    rotors: [Rotor; 2],
    /// How much of the sound comes through the speaker, from 0 to 1.
    turning: f32,
    /// How much of the speaker each side hears: where the notes in it are, between the sides.
    placed: [f32; 2],
    /// The volume as it is now. None until the first sound, so that it is not faded in.
    gain: Option<f32>,
}

impl Module for Organ {
    const DESCRIPTOR: Descriptor = Descriptor::new("noot.organ", "Organ").outputs(&[Port::stereo("out")]).params(&[
        Param::new("16'", "of 8", 0.0, 8.0, 8.0),
        Param::new("5 1/3'", "of 8", 0.0, 8.0, 8.0),
        Param::new("8'", "of 8", 0.0, 8.0, 8.0),
        Param::new("4'", "of 8", 0.0, 8.0, 0.0),
        Param::new("2 2/3'", "of 8", 0.0, 8.0, 0.0),
        Param::new("2'", "of 8", 0.0, 8.0, 0.0),
        Param::new("1 3/5'", "of 8", 0.0, 8.0, 0.0),
        Param::new("1 1/3'", "of 8", 0.0, 8.0, 0.0),
        Param::new("1'", "of 8", 0.0, 8.0, 0.0),
        Param::new("click", "", 0.0, 1.0, 0.3),
        Param::new("percussion", "", 0.0, 1.0, 0.0),
        Param::switch("percussion pitch", &PITCHES, 0),
        Param::new("percussion decay", "ms", 50.0, 2000.0, 300.0).exponential(),
        Param::switch("speaker", &SPEEDS, 1),
        Param::new("volume", "dB", -60.0, 6.0, -12.0),
    ]);
    const HELP: Help = Help::new(
        "A tonewheel organ. Nine drawbars each add a plain tone at a pitch of its own, and how far each is pulled \
out makes the sound. Every key that is held sounds, as loud at the end as at the start. A turning speaker makes \
the sound move.",
        &[
            Str::new("The drawbar an octave below the note. 8 is all the way out, and 0 is off."),
            Str::new("The drawbar a fifth above the note."),
            Str::new("The drawbar of the note itself."),
            Str::new("The drawbar an octave above the note."),
            Str::new("The drawbar an octave and a fifth above the note."),
            Str::new("The drawbar two octaves above the note."),
            Str::new("The drawbar two octaves and a third above the note."),
            Str::new("The drawbar two octaves and a fifth above the note."),
            Str::new("The drawbar three octaves above the note."),
            Str::new("How loud the click is as a key goes down."),
            Str::new(
                "How loud the percussion is: a tone that is struck and dies away, only on the first key of a run. Let go of every key to hear it again.",
            ),
            Str::new(
                "The percussion tone is the second overtone of the note, an octave up, or the third, an octave and a fifth up.",
            ),
            Str::new("How long the percussion tone takes to die away."),
            Str::new(
                "The turning speaker: off, slow or fast. It takes a moment to speed up and to slow down. With it on, the speaker places the sound and not the pan of a note.",
            ),
            Str::new("How loud it is."),
        ],
    );
    const LISTING: Listing = Listing::new(group::SYNTH);
    const PARTS: &'static [Part] = &[
        Part::sliders("drawbars", &[0, 1, 2, 3, 4, 5, 6, 7, 8]),
        Part::group("drawbars", &[0, 1, 2, 3, 4, 5, 6, 7, 8]),
        Part::group("percussion", &[PERCUSSION_PITCH as u32, PERCUSSION as u32, PERCUSSION_DECAY as u32]),
    ];
    const PRESETS: &'static [Preset] = &[
        Preset::new(
            "Jazz organ",
            &[
                Set::new(PERCUSSION, 0.8),
                Set::new(PERCUSSION_PITCH, THIRD),
                Set::new(PERCUSSION_DECAY, 250.0),
                Set::new(SPEAKER, SLOW),
            ],
        ),
        Preset::new(
            "Full organ",
            &[
                Set::new(3, 8.0),
                Set::new(4, 8.0),
                Set::new(5, 8.0),
                Set::new(6, 8.0),
                Set::new(7, 8.0),
                Set::new(8, 8.0),
                Set::new(SPEAKER, FAST),
            ],
        ),
        Preset::new(
            "Soft flutes",
            &[Set::new(0, 0.0), Set::new(1, 0.0), Set::new(3, 5.0), Set::new(5, 3.0), Set::new(CLICK, 0.1)],
        ),
    ];

    fn new() -> Self {
        let rotor = || Rotor { line: DelayLine::new(2), angle: 0.0, speed: 0.0 };
        Self {
            rate: 48_000.0,
            voices: [Voice::default(); VOICES],
            struck: 0.0,
            luck: 0x2545_F491,
            low: 0.0,
            rotors: [rotor(), rotor()],
            turning: 0.0,
            placed: [1.0; 2],
            gain: None,
        }
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.rate = sample_rate as f32;
        for (rotor, swing) in self.rotors.iter_mut().zip(SWING_MS) {
            rotor.line = DelayLine::new((2.0 * swing * 0.001 * self.rate) as usize + 4);
        }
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

impl Organ {
    fn event(&mut self, e: &Event) {
        let voices = &mut self.voices;
        match e.kind {
            NOTE_ON => {
                // A voice that is silent, or else one that is dying away.
                let free = voices.iter().position(|voice| !voice.held && voice.level == 0.0);
                let Some(at) = free.or(voices.iter().position(|voice| !voice.held)) else { return };
                let step = e.pitch as f32 * 0.5 / self.rate;
                voices[at] = Voice {
                    note: e.note,
                    held: true,
                    new: true,
                    step,
                    top: ((0.45 / step) as usize).min(16),
                    velocity: e.velocity,
                    click: 1.0,
                    ..Voice::default()
                };
            }
            NOTE_OFF | NOTE_CUT => {
                for voice in voices.iter_mut().filter(|voice| voice.held && voice.note == e.note) {
                    (voice.held, voice.cut) = (false, e.kind == NOTE_CUT);
                }
            }
            ALL_NOTES_OFF => voices.iter_mut().for_each(|voice| voice.held = false),
            NOTE_VOLUME => {
                voices.iter_mut().filter(|v| v.held && v.note == e.note).for_each(|v| v.velocity = e.velocity)
            }
            NOTE_PAN => {
                voices.iter_mut().filter(|v| v.held && v.note == e.note).for_each(|v| v.place.move_to(e.velocity))
            }
            _ => {}
        }
    }

    fn render(&mut self, left: &mut [f32], right: &mut [f32], params: &[f32]) {
        if left.is_empty() {
            return;
        }
        let rate = self.rate;
        // The percussion is struck by the first key of a run: a key that goes down while no
        // key from before is still held. Keys that go down together are one first key.
        if self.voices.iter().any(|voice| voice.new) {
            if !self.voices.iter().any(|voice| voice.held && !voice.new) {
                self.struck = 1.0;
            }
            self.voices.iter_mut().for_each(|voice| voice.new = false);
        }
        // How loud each multiple of the lowest drawbar is.
        let mut bars = [0.0; 17];
        for (bar, multiple) in MULTIPLES.into_iter().enumerate() {
            let out = params[bar].clamp(0.0, 8.0);
            bars[multiple] = if out > 0.0 { BAR * db_to_gain((out - 8.0) * STEP_DB) } else { 0.0 };
        }
        let struck_at = STRUCK[(params[PERCUSSION_PITCH].round() as usize).min(1)];
        let struck_level = params[PERCUSSION] * STRUCK_LEVEL;
        let struck_fall = (-6.908 / (params[PERCUSSION_DECAY] * 0.001 * rate)).exp();
        let click_level = params[CLICK] * CLICK_LEVEL;
        let click_fall = (-6.908 / (CLICK_MS * 0.001 * rate)).exp();
        let (on, off, cut) = (approach(ON_MS, rate), approach(OFF_MS, rate), approach(CUT_MS, rate));
        let (pan, glide) = (approach(PAN_MS, rate), approach(20.0, rate));

        let speaker = params[SPEAKER].round();
        let fast = (speaker == FAST) as usize;
        let split = 1.0 - (-TAU * SPLIT_HZ / rate).exp();
        let switch = approach(SWITCH_MS, rate);
        let spin = SPIN_MS.map(|ms| approach(ms, rate));
        let swing = SWING_MS.map(|ms| ms * 0.001 * rate);

        let volume = db_to_gain(params[VOLUME]);
        let mut gain = self.gain.unwrap_or(volume);
        for (l, r) in left.iter_mut().zip(right) {
            let struck = self.struck * struck_level;
            self.struck *= struck_fall;
            let mut dry = [0.0; 2];
            // What goes into the speaker: every note in full, wherever it is between the sides.
            let (mut mono, mut weight, mut at) = (0.0, 0.0, [0.0; 2]);
            for voice in self.voices.iter_mut().filter(|voice| voice.held || voice.level > 0.0) {
                let (aim, by) = match (voice.held, voice.cut) {
                    (true, _) => (1.0, on),
                    (false, true) => (0.0, cut),
                    (false, false) => (0.0, off),
                };
                voice.level += (aim - voice.level) * by;
                if !voice.held && voice.level < SILENT {
                    voice.level = 0.0;
                    continue;
                }
                // The sine of each multiple of the angle is worked out from the two before it.
                let (sin, cos) = (voice.phase * TAU).sin_cos();
                voice.phase = (voice.phase + voice.step).fract();
                let (mut before, mut now, mut tone) = (0.0, sin, 0.0);
                for (multiple, bar) in bars.iter().enumerate().take(voice.top + 1).skip(1) {
                    tone += now * (bar + if multiple == struck_at { struck } else { 0.0 });
                    (before, now) = (now, 2.0 * cos * now - before);
                }
                self.luck ^= self.luck << 13;
                self.luck ^= self.luck >> 17;
                self.luck ^= self.luck << 5;
                let noise = (self.luck >> 8) as f32 / (1 << 23) as f32 - 1.0;
                tone += noise * voice.click * click_level;
                voice.click *= click_fall;
                let sound = tone * voice.level * voice.velocity;
                let sides = voice.place.next(pan);
                dry[0] += sound * sides[0];
                dry[1] += sound * sides[1];
                mono += sound;
                let heavy = voice.level * voice.velocity;
                (weight, at) = (weight + heavy, [at[0] + heavy * sides[0], at[1] + heavy * sides[1]]);
            }
            // The speaker is one box for all the notes. It is heard where they are, on the whole.
            if weight > 0.0 {
                self.placed = at.map(|side| side / weight);
            }

            // The speaker: the low part of the sound goes to the drum and the rest to the
            // horn. Each turns at its own speed, and the sound of each comes and goes and
            // rises and falls in pitch as it turns. The two sides hear it a quarter turn apart.
            let aim = if speaker == OFF { 0.0 } else { 1.0 };
            self.turning += (aim - self.turning) * switch;
            self.low += (mono - self.low) * split;
            if self.low.abs() < 1e-20 {
                self.low = 0.0;
            }
            let mut wet = [0.0; 2];
            for (which, (rotor, part)) in self.rotors.iter_mut().zip([mono - self.low, self.low]).enumerate() {
                let turns = if speaker == OFF { 0.0 } else { TURNS[which][fast] };
                rotor.speed += (turns - rotor.speed) * spin[which];
                rotor.angle = (rotor.angle + rotor.speed / rate).fract();
                rotor.line.write(part);
                let (sin, cos) = (rotor.angle * TAU).sin_cos();
                for (side, facing) in [cos, -sin].into_iter().enumerate() {
                    let heard = rotor.line.read(1.0 + swing[which] * (1.0 - facing));
                    wet[side] += heard * (1.0 + FACING[which] * facing);
                }
            }
            gain += (volume - gain) * glide;
            *l = (dry[0] + (wet[0] * self.placed[0] - dry[0]) * self.turning) * gain;
            *r = (dry[1] + (wet[1] * self.placed[1] - dry[1]) * self.turning) * gain;
        }
        self.gain = Some(gain);
    }
}
