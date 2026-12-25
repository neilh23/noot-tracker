//! One electronic drum: a tone that bends, a noise through a filter that bends with it, and
//! a click. The first electronic kits had these three parts (`design/DRUM_SYNTHS.md`,
//! section 4).

use noot_dsp::{Filter, LOW, Place, approach, db_to_gain, semitones};
use noot_module_api::*;
use std::f32::consts::TAU;

/// How long a drum that is cut takes to fall silent, how long it takes to move to a new place
/// between the sides, and how long it takes to become as loud as a new velocity says, in ms.
const CUT_MS: f32 = 4.0;
const PAN_MS: f32 = 5.0;
const VOLUME_MS: f32 = 5.0;
/// The click: a tone this high, in Hz, that is gone after this many ms.
const CLICK_HZ: f32 = 3000.0;
const CLICK_MS: f32 = 6.0;
/// How loud the click is at the most, against the tone.
const CLICK_MOST: f32 = 0.5;
/// How loud the noise is at the most, against the tone. The filter takes most of a noise
/// away, so it is given more to start with.
const NOISE_MOST: f32 = 1.5;
/// How much the filter of the noise rings.
const NOISE_RINGS: f32 = 0.3;
/// The filter of the noise is put in its place once for this many frames.
const STEP: usize = 16;
/// A part of the drum under this is silence.
const QUIET: f32 = 0.0001;

pub const PITCH: usize = 0;
pub const BEND: usize = 1;
pub const BEND_TIME: usize = 2;
pub const TONE_LEVEL: usize = 3;
pub const TONE_DECAY: usize = 4;
pub const NOISE_LEVEL: usize = 5;
pub const NOISE_DECAY: usize = 6;
pub const NOISE_CUTOFF: usize = 7;
pub const CLICK_LEVEL: usize = 8;
pub const VOLUME: usize = 9;

const LOW_TOM: [Set; 3] = [Set::new(PITCH, -19.0), Set::new(BEND_TIME, 220.0), Set::new(TONE_DECAY, 600.0)];
const SNARE: [Set; 8] = [
    Set::new(PITCH, -5.0),
    Set::new(BEND, 5.0),
    Set::new(BEND_TIME, 60.0),
    Set::new(TONE_LEVEL, 0.6),
    Set::new(TONE_DECAY, 140.0),
    Set::new(NOISE_LEVEL, 0.6),
    Set::new(NOISE_DECAY, 260.0),
    Set::new(NOISE_CUTOFF, 7000.0),
];
const KICK: [Set; 7] = [
    Set::new(PITCH, -29.0),
    Set::new(BEND, 30.0),
    Set::new(BEND_TIME, 50.0),
    Set::new(TONE_LEVEL, 1.0),
    Set::new(TONE_DECAY, 320.0),
    Set::new(NOISE_LEVEL, 0.05),
    Set::new(CLICK_LEVEL, 0.7),
];
const ZAP: [Set; 5] = [
    Set::new(BEND, 48.0),
    Set::new(BEND_TIME, 250.0),
    Set::new(TONE_DECAY, 300.0),
    Set::new(NOISE_LEVEL, 0.0),
    Set::new(CLICK_LEVEL, 0.0),
];
const RIM: [Set; 7] = [
    Set::new(PITCH, 7.0),
    Set::new(BEND, 0.0),
    Set::new(TONE_DECAY, 45.0),
    Set::new(NOISE_LEVEL, 0.15),
    Set::new(NOISE_DECAY, 40.0),
    Set::new(NOISE_CUTOFF, 9000.0),
    Set::new(CLICK_LEVEL, 1.0),
];

/// One hit of the drum, from its start until it is silent.
#[derive(Clone, Copy, Default)]
struct Hit {
    sounds: bool,
    note: u32,
    /// The pitch of the note that plays it, in Hz.
    key: f32,
    /// Where its tone is in its turn, from 0 to 1.
    turn: f32,
    /// How far over its pitch it is now, in semitones.
    over: f32,
    /// How loud its tone, its noise and its click are now: each starts at 1.
    tone: f32,
    noise: f32,
    click: f32,
    click_turn: f32,
    /// Where its noise has got to. Every hit starts from the same place, so every hit is the same.
    hiss: u32,
    filter: Filter,
    /// How hard the note is played, and how loud that makes it now.
    velocity: f32,
    loud: f32,
    place: Place,
    /// Falls from 1 to 0 while it is being cut.
    fade: f32,
    cut: bool,
}

impl Hit {
    fn new(e: &Event, bend: f32) -> Self {
        Self {
            sounds: true,
            note: e.note,
            key: e.pitch as f32,
            over: bend,
            tone: 1.0,
            noise: 1.0,
            click: 1.0,
            hiss: 0x2545_F491,
            velocity: e.velocity,
            loud: e.velocity,
            fade: 1.0,
            ..Self::default()
        }
    }

    /// The next value of its noise, from -1 to 1.
    fn hiss(&mut self) -> f32 {
        self.hiss ^= self.hiss << 13;
        self.hiss ^= self.hiss >> 17;
        self.hiss ^= self.hiss << 5;
        (self.hiss >> 8) as f32 / (1 << 23) as f32 - 1.0
    }

    /// Adds the drum into the two sides.
    fn render(&mut self, left: &mut [f32], right: &mut [f32], params: &[f32], rate: f32) {
        if !self.sounds {
            return;
        }
        let (cut, pan, louder) = (1.0 / (CUT_MS * 0.001 * rate), approach(PAN_MS, rate), approach(VOLUME_MS, rate));
        let (bends_in, click_ends) = (approach(params[BEND_TIME], rate), approach(CLICK_MS, rate));
        let (tone_falls, noise_falls) = (approach(params[TONE_DECAY], rate), approach(params[NOISE_DECAY], rate));
        let tuned = self.key * semitones(params[PITCH]);
        let levels = [params[TONE_LEVEL], NOISE_MOST * params[NOISE_LEVEL], CLICK_MOST * params[CLICK_LEVEL]];
        let frames = left.len();
        for from in (0..frames).step_by(STEP) {
            let to = (from + STEP).min(frames);
            let bent = semitones(self.over);
            self.filter.set(params[NOISE_CUTOFF] * bent, NOISE_RINGS, rate);
            let step = (tuned * bent / rate).min(0.45);
            for (left, right) in left[from..to].iter_mut().zip(&mut right[from..to]) {
                self.over -= self.over * bends_in;
                // A triangle that starts at nothing and rises.
                let wave = 4.0 * ((self.turn + 0.75).fract() - 0.5).abs() - 1.0;
                self.turn = (self.turn + step).fract();
                let white = self.hiss();
                let noise = self.filter.next(white)[LOW];
                let (tone, hiss, click) = (levels[0] * self.tone, levels[1] * self.noise, levels[2] * self.click);
                let whole = tone * wave + hiss * noise + click * (self.click_turn * TAU).cos();
                self.tone -= self.tone * tone_falls;
                self.noise -= self.noise * noise_falls;
                self.click -= self.click * click_ends;
                self.click_turn = (self.click_turn + CLICK_HZ / rate).fract();

                self.loud += (self.velocity - self.loud) * louder;
                let sound = whole * self.loud * self.fade;
                let sides = self.place.next(pan);
                *left += sound * sides[0];
                *right += sound * sides[1];

                if self.cut {
                    self.fade -= cut;
                }
                if self.fade <= 0.0 || tone.max(hiss).max(click) < QUIET {
                    *self = Self::default();
                    return;
                }
            }
        }
    }
}

/// One drum at a time. A new hit takes over from the one before.
pub struct ElectronicDrum {
    rate: f32,
    /// The hit that sounds, and the one it took the place of.
    hits: [Hit; 2],
    /// The volume as it is now. None until the first sound, so that it is not faded in.
    gain: Option<f32>,
}

impl Module for ElectronicDrum {
    const DESCRIPTOR: Descriptor =
        Descriptor::new("noot.electronic_drum", "Electronic drum").outputs(&[Port::stereo("out")]).params(&[
            Param::new("pitch", "semitones", -48.0, 48.0, -12.0),
            Param::new("bend", "semitones", -24.0, 48.0, 12.0),
            Param::new("bend time", "ms", 5.0, 2000.0, 150.0).exponential(),
            Param::new("tone level", "", 0.0, 1.0, 0.8),
            Param::new("tone decay", "ms", 10.0, 4000.0, 350.0).exponential(),
            Param::new("noise level", "", 0.0, 1.0, 0.25),
            Param::new("noise decay", "ms", 10.0, 4000.0, 200.0).exponential(),
            Param::new("noise cutoff", "Hz", 200.0, 16_000.0, 4000.0).exponential(),
            Param::new("click level", "", 0.0, 1.0, 0.4),
            Param::new("volume", "dB", -60.0, 6.0, -9.0),
        ]);
    const HELP: Help = Help::new(
        "One electronic drum with the three parts that the first electronic kits had: a tone that bends, a \
         noise through a filter, and a click. Each note is one hit, and the note says how high the drum is, so one \
         module is a row of toms. A note that is played harder is louder. The drum rings for its decay, \
         whatever the key does. Several of these, each on a track of its own, are a kit.",
        &[
            Str::new("How far the tone is from the note that plays the drum. At -12 it is one octave under the note."),
            Str::new(
                "How far over its pitch the drum starts. The tone and the filter of the noise start there and \
                 come down together. Under 0, they start low and come up.",
            ),
            Str::new("How long the drum takes to come to its pitch."),
            Str::new("How loud the tone is."),
            Str::new("How long the tone rings."),
            Str::new("How loud the noise is. A snare is mostly noise."),
            Str::new("How long the noise lasts."),
            Str::new("Where the filter of the noise ends up. Lower is a duller noise."),
            Str::new("How loud the click at the very start is: the stick on the drum."),
            Str::new("How loud the drum is."),
        ],
    );
    const LISTING: Listing = Listing::new(group::SYNTH);
    const PARTS: &'static [Part] = &[
        Part::group("pitch", &[PITCH as u32, BEND as u32, BEND_TIME as u32]),
        Part::group("tone", &[TONE_LEVEL as u32, TONE_DECAY as u32]),
        Part::group("noise", &[NOISE_LEVEL as u32, NOISE_DECAY as u32, NOISE_CUTOFF as u32]),
    ];
    const PRESETS: &'static [Preset] = &[
        // A new module is this one.
        Preset::new("Tom", &[]),
        Preset::new("Low tom", &LOW_TOM),
        Preset::new("Snare", &SNARE),
        Preset::new("Kick", &KICK),
        Preset::new("Zap", &ZAP),
        Preset::new("Rim", &RIM),
    ];

    fn new() -> Self {
        Self { rate: 48_000.0, hits: [Hit::default(); 2], gain: None }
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
        let mut gain = self.gain.unwrap_or(target);
        for (l, r) in left.iter_mut().zip(right) {
            gain += (target - gain) * glide;
            *l *= gain;
            *r *= gain;
        }
        self.gain = Some(gain);
    }
}

impl ElectronicDrum {
    fn event(&mut self, e: &Event, params: &[f32]) {
        let hit = &mut self.hits[0];
        match e.kind {
            NOTE_ON => {
                // The hit before dies away fast under the new one.
                self.hits[1] = Hit { cut: true, ..*hit };
                self.hits[0] = Hit::new(e, params[BEND]);
            }
            // A drum is hit and left to ring: letting go of the key does nothing.
            NOTE_CUT if e.note == hit.note => hit.cut = true,
            ALL_NOTES_OFF => hit.cut = true,
            NOTE_VOLUME if e.note == hit.note => hit.velocity = e.velocity,
            NOTE_PAN if e.note == hit.note => hit.place.move_to(e.velocity),
            _ => {}
        }
    }

    fn render(&mut self, left: &mut [f32], right: &mut [f32], params: &[f32]) {
        for hit in &mut self.hits {
            hit.render(left, right, params, self.rate);
        }
    }
}
