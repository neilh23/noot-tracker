//! A kick drum whose tail is a note: the kick of the hard dance styles, which is played as
//! a bass line (`design/DRUM_SYNTHS.md`, section 4).

use noot_dsp::{Filter, LOW, Place, SoftClip, approach, db_to_gain, semitones};
use noot_module_api::*;
use std::f32::consts::TAU;

/// How long a kick that is cut takes to fall silent, how long it takes to move to a new place
/// between the sides, and how long it takes to become as loud as a new velocity says, in ms.
const CUT_MS: f32 = 4.0;
const PAN_MS: f32 = 5.0;
const VOLUME_MS: f32 = 5.0;
/// How far the drive pushes the kick at the most, in dB.
const DRIVE_DB: f32 = 36.0;
/// How far into the curve of the drive the kick is with no drive: this low, it is all but
/// straight.
const INTO: f32 = 0.25;
/// The click: a tone this high, in Hz, that is gone after this many ms.
const CLICK_HZ: f32 = 3000.0;
const CLICK_MS: f32 = 6.0;
/// How loud the click is at the most, against the kick.
const CLICK_MOST: f32 = 0.5;
/// A tail under this is silence.
const QUIET: f32 = 0.0001;

pub const PITCH: usize = 0;
pub const BEND: usize = 1;
pub const BEND_TIME: usize = 2;
pub const DECAY: usize = 3;
pub const SUSTAIN: usize = 4;
pub const RELEASE: usize = 5;
pub const CLICK_LEVEL: usize = 6;
pub const DRIVE: usize = 7;
pub const CUTOFF: usize = 8;
pub const VOLUME: usize = 9;

const HARD: [Set; 7] = [
    Set::new(BEND, 48.0),
    Set::new(BEND_TIME, 90.0),
    Set::new(DECAY, 300.0),
    Set::new(SUSTAIN, 0.7),
    Set::new(CLICK_LEVEL, 0.5),
    Set::new(DRIVE, 0.8),
    Set::new(CUTOFF, 3500.0),
];
const LONG: [Set; 5] = [
    Set::new(BEND, 24.0),
    Set::new(BEND_TIME, 40.0),
    Set::new(DECAY, 2500.0),
    Set::new(CLICK_LEVEL, 0.1),
    Set::new(DRIVE, 0.1),
];
const TIGHT: [Set; 4] =
    [Set::new(BEND, 30.0), Set::new(BEND_TIME, 25.0), Set::new(DECAY, 120.0), Set::new(CLICK_LEVEL, 0.6)];
const GABBER: [Set; 7] = [
    Set::new(BEND, 40.0),
    Set::new(BEND_TIME, 130.0),
    Set::new(DECAY, 200.0),
    Set::new(SUSTAIN, 0.9),
    Set::new(CLICK_LEVEL, 0.2),
    Set::new(DRIVE, 1.0),
    Set::new(CUTOFF, 6000.0),
];

/// One kick, from its hit until it is silent.
#[derive(Clone, Copy, Default)]
struct Hit {
    sounds: bool,
    note: u32,
    held: bool,
    /// The pitch of the note that plays it, in Hz.
    key: f32,
    /// Where its wave is in its turn, from 0 to 1.
    turn: f32,
    /// How far over its pitch it is now, in semitones.
    over: f32,
    /// The part of its tail that dies by itself, and the part that lasts as long as the
    /// note: each starts at 1.
    dies: f32,
    lasts: f32,
    /// The click: how loud it is now, and where its tone is in its turn.
    click: f32,
    click_turn: f32,
    /// How hard the note is played, and how loud that makes it now.
    velocity: f32,
    loud: f32,
    place: Place,
    /// Falls from 1 to 0 while it is being cut.
    fade: f32,
    cut: bool,
    clip: SoftClip,
    low: Filter,
}

/// What the settings make of a kick, worked out once for a stretch of frames.
struct How {
    /// How far the pitch of the tail is from the note, as a ratio.
    tuned: f32,
    bends_in: f32,
    falls: f32,
    sustain: f32,
    lets_go: f32,
    click: f32,
    push: f32,
    rate: f32,
}

impl Hit {
    fn new(e: &Event, bend: f32) -> Self {
        Self {
            sounds: true,
            note: e.note,
            held: true,
            key: e.pitch as f32,
            over: bend,
            dies: 1.0,
            lasts: 1.0,
            click: 1.0,
            velocity: e.velocity,
            loud: e.velocity,
            fade: 1.0,
            ..Self::default()
        }
    }

    /// Adds the kick into the two sides.
    fn render(&mut self, left: &mut [f32], right: &mut [f32], how: &How) {
        if !self.sounds {
            return;
        }
        let rate = how.rate;
        let (cut, pan, louder) = (1.0 / (CUT_MS * 0.001 * rate), approach(PAN_MS, rate), approach(VOLUME_MS, rate));
        let click_ends = approach(CLICK_MS, rate);
        for (left, right) in left.iter_mut().zip(right) {
            self.over -= self.over * how.bends_in;
            let hz = (self.key * how.tuned * semitones(self.over)).min(0.45 * rate);
            let tail = (1.0 - how.sustain) * self.dies + how.sustain * self.lasts;
            let wave = (self.turn * TAU).sin() * tail;
            self.turn = (self.turn + hz / rate).fract();
            self.dies -= self.dies * how.falls;
            if !self.held {
                self.lasts -= self.lasts * how.lets_go;
            }

            let driven = self.clip.next(wave * how.push, 0.0) / how.push.tanh();
            let tick = self.click * (self.click_turn * TAU).cos();
            self.click_turn = (self.click_turn + CLICK_HZ / rate).fract();
            self.click -= self.click * click_ends;

            self.loud += (self.velocity - self.loud) * louder;
            let sound = (self.low.next(driven)[LOW] + how.click * tick) * self.loud * self.fade;
            let sides = self.place.next(pan);
            *left += sound * sides[0];
            *right += sound * sides[1];

            if self.cut {
                self.fade -= cut;
            }
            if self.fade <= 0.0 || tail.max(self.click) < QUIET {
                *self = Self::default();
                return;
            }
        }
    }
}

/// One kick at a time. A new kick takes over from the one before.
pub struct Kick {
    rate: f32,
    /// The kick that sounds, and the one it took the place of.
    hits: [Hit; 2],
    /// The volume as it is now. None until the first sound, so that it is not faded in.
    gain: Option<f32>,
}

impl Module for Kick {
    const DESCRIPTOR: Descriptor = Descriptor::new("noot.kick", "Kick").outputs(&[Port::stereo("out")]).params(&[
        Param::new("pitch", "semitones", -48.0, 24.0, -24.0),
        Param::new("bend", "semitones", 0.0, 72.0, 36.0),
        Param::new("bend time", "ms", 5.0, 1000.0, 60.0).exponential(),
        Param::new("decay", "ms", 20.0, 5000.0, 450.0).exponential(),
        Param::new("sustain", "", 0.0, 1.0, 0.0),
        Param::new("release", "ms", 5.0, 1000.0, 100.0).exponential(),
        Param::new("click level", "", 0.0, 1.0, 0.3),
        Param::new("drive", "", 0.0, 1.0, 0.25),
        Param::new("cutoff", "Hz", 100.0, 20_000.0, 6000.0).exponential(),
        Param::new("volume", "dB", -60.0, 6.0, -9.0),
    ]);
    const HELP: Help = Help::new(
        "A kick drum whose tail is a note: the kick of the hard dance styles, which is played as a bass line. \
         Each note is one kick. It starts high and comes down fast to the pitch of its note, and that low tone \
         is its tail. A note that is played harder is louder. For a kick as a drum has it, keep \"sustain\" at \
         nothing: the tail dies by itself. For a bass line, turn \"sustain\" up: the tail then lasts as long as \
         the note.",
        &[
            Str::new(
                "How far the tail is from the note that plays the kick. At -24 it is two octaves under the note, \
                 so C-5 gives a low C of 65 Hz.",
            ),
            Str::new("How far over its tail the kick starts. More is a harder knock."),
            Str::new("How long the kick takes to come down to its tail. Short is a click, long is a zap."),
            Str::new(
                "How long the kick takes to die by itself. With \"sustain\" up, it is how long the tail takes to \
                 fall to that level.",
            ),
            Str::new(
                "How loud the tail stays while the note is held. At nothing the kick dies by itself, whatever \
                 the key does. Higher, the tail is a bass note that lasts until the note is let go.",
            ),
            Str::new("How long the part of the tail that \"sustain\" holds takes to die once the note is let go."),
            Str::new("How loud the click at the very start is. The drive and the filter do not change it."),
            Str::new(
                "How hard the kick is pushed into a soft ceiling. This makes its wave square and its tail as \
                 loud as its start, with a buzz on top.",
            ),
            Str::new("Where the filter after the drive is. It takes the buzz above this away."),
            Str::new("How loud the kick is."),
        ],
    );
    const LISTING: Listing = Listing::new(group::SYNTH);
    const PARTS: &'static [Part] = &[
        Part::group("pitch", &[PITCH as u32, BEND as u32, BEND_TIME as u32]),
        Part::group("tail", &[DECAY as u32, SUSTAIN as u32, RELEASE as u32]),
    ];
    const PRESETS: &'static [Preset] = &[
        // A new module is this one.
        Preset::new("Round", &[]),
        Preset::new("Hard", &HARD),
        Preset::new("Long", &LONG),
        Preset::new("Tight", &TIGHT),
        Preset::new("Gabber", &GABBER),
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

impl Kick {
    fn event(&mut self, e: &Event, params: &[f32]) {
        let hit = &mut self.hits[0];
        match e.kind {
            NOTE_ON => {
                // The kick before dies away fast under the new one.
                self.hits[1] = Hit { cut: true, ..*hit };
                self.hits[0] = Hit::new(e, params[BEND]);
            }
            NOTE_OFF if e.note == hit.note => hit.held = false,
            NOTE_CUT if e.note == hit.note => hit.cut = true,
            ALL_NOTES_OFF => hit.cut = true,
            NOTE_VOLUME if e.note == hit.note => hit.velocity = e.velocity,
            NOTE_PAN if e.note == hit.note => hit.place.move_to(e.velocity),
            _ => {}
        }
    }

    fn render(&mut self, left: &mut [f32], right: &mut [f32], params: &[f32]) {
        let rate = self.rate;
        for hit in &mut self.hits {
            hit.low.set(params[CUTOFF], 0.0, rate);
        }
        let how = How {
            tuned: semitones(params[PITCH]),
            bends_in: approach(params[BEND_TIME], rate),
            falls: approach(params[DECAY], rate),
            sustain: params[SUSTAIN],
            lets_go: approach(params[RELEASE], rate),
            click: CLICK_MOST * params[CLICK_LEVEL],
            push: INTO * db_to_gain(DRIVE_DB * params[DRIVE]),
            rate,
        };
        for hit in &mut self.hits {
            hit.render(left, right, &how);
        }
    }
}
