//! One FM drum: a wave whose pitch falls, a second wave that bends the first and feeds
//! itself, and a noise (`design/DRUM_SYNTHS.md`, section 4).

use noot_dsp::{Place, approach, db_to_gain, semitones};
use noot_module_api::*;
use std::f32::consts::TAU;

/// How long a drum that is cut takes to fall silent, how long it takes to move to a new place
/// between the sides, and how long it takes to become as loud as a new velocity says, in ms.
const CUT_MS: f32 = 4.0;
const PAN_MS: f32 = 5.0;
const VOLUME_MS: f32 = 5.0;
/// How far the second wave bends the first at the most, and how far it bends itself, in
/// turns of the wave.
const FM_MOST: f32 = 1.0;
const FEEDBACK_MOST: f32 = 0.5;
/// A part of the drum under this is silence.
const QUIET: f32 = 0.0001;

pub const PITCH: usize = 0;
pub const BEND: usize = 1;
pub const BEND_TIME: usize = 2;
pub const DECAY: usize = 3;
pub const FM: usize = 4;
pub const FM_RATIO: usize = 5;
pub const FM_DECAY: usize = 6;
pub const FM_FEEDBACK: usize = 7;
pub const NOISE_LEVEL: usize = 8;
pub const NOISE_DECAY: usize = 9;
pub const VOLUME: usize = 10;

const SNARE: [Set; 10] = [
    Set::new(PITCH, -7.0),
    Set::new(BEND, 7.0),
    Set::new(BEND_TIME, 30.0),
    Set::new(DECAY, 180.0),
    Set::new(FM, 0.5),
    Set::new(FM_RATIO, 1.83),
    Set::new(FM_DECAY, 160.0),
    Set::new(FM_FEEDBACK, 0.6),
    Set::new(NOISE_LEVEL, 0.4),
    Set::new(NOISE_DECAY, 220.0),
];
const HAT: [Set; 9] = [
    Set::new(PITCH, 30.0),
    Set::new(BEND, 0.0),
    Set::new(DECAY, 70.0),
    Set::new(FM, 1.0),
    Set::new(FM_RATIO, 7.1),
    Set::new(FM_DECAY, 4000.0),
    Set::new(FM_FEEDBACK, 0.8),
    Set::new(NOISE_LEVEL, 0.3),
    Set::new(NOISE_DECAY, 50.0),
];
const TOM: [Set; 7] = [
    Set::new(PITCH, -14.0),
    Set::new(BEND, 9.0),
    Set::new(BEND_TIME, 120.0),
    Set::new(DECAY, 420.0),
    Set::new(FM, 0.15),
    Set::new(FM_RATIO, 1.0),
    Set::new(FM_DECAY, 100.0),
];
const COWBELL: [Set; 6] = [
    Set::new(PITCH, 12.0),
    Set::new(BEND, 0.0),
    Set::new(DECAY, 260.0),
    Set::new(FM, 0.3),
    Set::new(FM_RATIO, 1.48),
    Set::new(FM_DECAY, 2000.0),
];
const ZAP: [Set; 7] = [
    Set::new(PITCH, -12.0),
    Set::new(BEND, 60.0),
    Set::new(BEND_TIME, 220.0),
    Set::new(DECAY, 320.0),
    Set::new(FM, 0.25),
    Set::new(FM_RATIO, 2.0),
    Set::new(FM_DECAY, 300.0),
];

/// One hit of the drum, from its start until it is silent.
#[derive(Clone, Copy, Default)]
struct Hit {
    sounds: bool,
    note: u32,
    /// The pitch of the note that plays it, in Hz.
    key: f32,
    /// Where its two waves are in their turns, from 0 to 1.
    turn: f32,
    turn_2: f32,
    /// The last two values of the second wave: it bends itself by what it was.
    was: [f32; 2],
    /// How far over its pitch it is now, in semitones.
    over: f32,
    /// How loud the drum, the bend by the second wave and the noise are now: each starts at 1.
    amp: f32,
    fm: f32,
    noise: f32,
    /// Where its noise has got to. Every hit starts from the same place, so every hit is the same.
    hiss: u32,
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
            amp: 1.0,
            fm: 1.0,
            noise: 1.0,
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
        let (bends_in, falls) = (approach(params[BEND_TIME], rate), approach(params[DECAY], rate));
        let (fm_falls, noise_falls) = (approach(params[FM_DECAY], rate), approach(params[NOISE_DECAY], rate));
        let tuned = self.key * semitones(params[PITCH]) / rate;
        let (bend, feedback) = (FM_MOST * params[FM], FEEDBACK_MOST * params[FM_FEEDBACK]);
        for (left, right) in left.iter_mut().zip(right) {
            self.over -= self.over * bends_in;
            let step = (tuned * semitones(self.over)).min(0.45);
            let second = (TAU * (self.turn_2 + feedback * 0.5 * (self.was[0] + self.was[1]))).sin();
            self.was = [second, self.was[0]];
            let wave = (TAU * (self.turn + bend * self.fm * second)).sin();
            self.turn = (self.turn + step).fract();
            self.turn_2 = (self.turn_2 + step * params[FM_RATIO]).fract();

            let whole = self.amp * wave + params[NOISE_LEVEL] * self.noise * self.hiss();
            self.amp -= self.amp * falls;
            self.fm -= self.fm * fm_falls;
            self.noise -= self.noise * noise_falls;

            self.loud += (self.velocity - self.loud) * louder;
            let sound = whole * self.loud * self.fade;
            let sides = self.place.next(pan);
            *left += sound * sides[0];
            *right += sound * sides[1];

            if self.cut {
                self.fade -= cut;
            }
            if self.fade <= 0.0 || self.amp.max(params[NOISE_LEVEL] * self.noise) < QUIET {
                *self = Self::default();
                return;
            }
        }
    }
}

/// One drum at a time. A new hit takes over from the one before.
pub struct FmDrum {
    rate: f32,
    /// The hit that sounds, and the one it took the place of.
    hits: [Hit; 2],
    /// The volume as it is now. None until the first sound, so that it is not faded in.
    gain: Option<f32>,
}

impl Module for FmDrum {
    const DESCRIPTOR: Descriptor =
        Descriptor::new("noot.fm_drum", "FM drum").outputs(&[Port::stereo("out")]).params(&[
            Param::new("pitch", "semitones", -48.0, 48.0, -24.0),
            Param::new("bend", "semitones", -24.0, 72.0, 24.0),
            Param::new("bend time", "ms", 5.0, 2000.0, 40.0).exponential(),
            Param::new("decay", "ms", 10.0, 4000.0, 350.0).exponential(),
            Param::new("fm", "", 0.0, 1.0, 0.35),
            Param::new("fm ratio", "x", 0.25, 16.0, 1.5).exponential(),
            Param::new("fm decay", "ms", 5.0, 4000.0, 80.0).exponential(),
            Param::new("fm feedback", "", 0.0, 1.0, 0.0),
            Param::new("noise level", "", 0.0, 1.0, 0.0),
            Param::new("noise decay", "ms", 10.0, 4000.0, 150.0).exponential(),
            Param::new("volume", "dB", -60.0, 6.0, -9.0),
        ]);
    const HELP: Help = Help::new(
        "One drum made by FM: a wave whose pitch falls, and a second wave that bends the first. This gives hard \
         kicks, zaps, snares, bells and hats that no filter makes. Each note is one hit, and the note says how \
         high the drum is. A note that is played harder is louder. The drum rings for its decay, whatever the \
         key does. Several of these, each on a track of its own, are a kit.",
        &[
            Str::new(
                "How far the drum is from the note that plays it. At -24 it is two octaves under the note, so \
                 C-5 gives a low C of 65 Hz.",
            ),
            Str::new("How far over its pitch the drum starts. Under 0, it starts low and comes up."),
            Str::new("How long the drum takes to come to its pitch. Short is a knock, long is a zap."),
            Str::new("How long the drum rings."),
            Str::new(
                "How far the second wave bends the first at the start of a hit. More is a brighter, harder \
                 sound.",
            ),
            Str::new(
                "How many times as high as the drum the second wave is. At 1, 2 or 3 the overtones fit the drum. \
                 Between whole numbers they do not, which is the sound of metal.",
            ),
            Str::new(
                "How long the bend by the second wave lasts. Short, only the start of the hit is bright. Long, \
                 the whole hit is.",
            ),
            Str::new("How far the second wave bends itself. All the way up it is a noise with a pitch."),
            Str::new("How loud the noise is: the wires of a snare, the hiss of a hat."),
            Str::new("How long the noise lasts."),
            Str::new("How loud the drum is."),
        ],
    );
    const LISTING: Listing = Listing::new(group::SYNTH);
    const PARTS: &'static [Part] = &[
        Part::group("pitch", &[PITCH as u32, BEND as u32, BEND_TIME as u32]),
        Part::group("fm", &[FM as u32, FM_RATIO as u32, FM_DECAY as u32, FM_FEEDBACK as u32]),
        Part::group("noise", &[NOISE_LEVEL as u32, NOISE_DECAY as u32]),
    ];
    const PRESETS: &'static [Preset] = &[
        // A new module is this one.
        Preset::new("Kick", &[]),
        Preset::new("Snare", &SNARE),
        Preset::new("Hat", &HAT),
        Preset::new("Tom", &TOM),
        Preset::new("Cowbell", &COWBELL),
        Preset::new("Zap", &ZAP),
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

impl FmDrum {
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
