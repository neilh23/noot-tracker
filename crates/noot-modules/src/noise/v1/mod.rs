//! A noise source: white noise, pink noise or crackle, through a filter. For sweeps, risers
//! and wind, and for feeding effects.

use noot_dsp::{Filter, Place, approach, db_to_gain};
use noot_module_api::*;

pub const KIND: usize = 0;
pub const DENSITY: usize = 1;
pub const FILTER: usize = 2;
pub const CUTOFF: usize = 3;
pub const RESONANCE: usize = 4;
pub const SOUNDS: usize = 5;
pub const ATTACK: usize = 6;
pub const RELEASE: usize = 7;
pub const VOLUME: usize = 8;

pub const WHITE: f32 = 0.0;
pub const PINK: f32 = 1.0;
pub const CRACKLE: f32 = 2.0;
const KINDS: [Str; 3] = [Str::new("white"), Str::new("pink"), Str::new("crackle")];
const FILTERS: [Str; 3] = [Str::new("low pass"), Str::new("band pass"), Str::new("high pass")];
pub const HELD: f32 = 0.0;
pub const ALWAYS: f32 = 1.0;
const SOUNDING: [Str; 2] = [Str::new("while held"), Str::new("all the time")];

/// The most keys it keeps count of.
const KEYS: usize = 16;
/// How long a note that is cut takes to fade away.
const CUT_MS: f32 = 5.0;
const PAN_MS: f32 = 20.0;
/// The fewest clicks of the crackle in a second.
const FEWEST: f32 = 2.0;
/// Pink noise is made louder by this, to be about as loud as white noise.
const PINK_GAIN: f32 = 0.35;

pub struct Noise {
    rate: f32,
    luck: u32,
    /// What the three slow parts of pink noise have added up to.
    pink: [f32; 3],
    filter: Filter,
    /// The keys that are held, and how many.
    held: [u32; KEYS],
    keys: usize,
    velocity: f32,
    /// The last key was cut, not let go: the sound fades at once.
    cut: bool,
    level: f32,
    place: Place,
    /// The volume as it is now. None until the first sound, so that it is not faded in.
    gain: Option<f32>,
}

impl Module for Noise {
    const DESCRIPTOR: Descriptor =
        Descriptor::new("noot.noise", "Noise source").outputs(&[Port::stereo("out")]).params(&[
            Param::switch("type", &KINDS, 0),
            Param::new("density", "", 0.0, 1.0, 0.3),
            Param::switch("filter", &FILTERS, 0),
            Param::new("cutoff", "Hz", 20.0, 20_000.0, 20_000.0).exponential(),
            Param::new("resonance", "", 0.0, 1.0, 0.0),
            Param::switch("sounds", &SOUNDING, 0),
            Param::new("attack", "ms", 0.1, 5000.0, 5.0).exponential(),
            Param::new("release", "ms", 1.0, 10_000.0, 100.0).exponential(),
            Param::new("volume", "dB", -60.0, 6.0, -12.0),
        ]);
    const HELP: Help = Help::new(
        "Noise through a filter: for sweeps, risers and wind, and for feeding effects. White noise is as loud at \
every pitch. Pink noise is as loud in every octave, so it is darker. Crackle is single clicks. It has no pitch: \
every note sounds the same.",
        &[
            Str::new("White noise, pink noise or crackle."),
            Str::new("For crackle: how many clicks there are, from a few in a second to a steady hiss."),
            Str::new("What the filter lets through: what is below the cutoff, around it or above it."),
            Str::new("Where the filter cuts. Move it for a sweep."),
            Str::new("How much the filter rings at the cutoff."),
            Str::new("It sounds while a note is held, or all the time."),
            Str::new("While held: how long the noise takes to come in."),
            Str::new("While held: how long the noise takes to die away after the last key is let go."),
            Str::new("How loud it is."),
        ],
    );
    const LISTING: Listing = Listing::new(group::SYNTH);
    const PRESETS: &'static [Preset] = &[
        Preset::new(
            "Wind",
            &[
                Set::new(KIND, PINK),
                Set::new(FILTER, 1.0),
                Set::new(CUTOFF, 600.0),
                Set::new(RESONANCE, 0.5),
                Set::new(ATTACK, 800.0),
                Set::new(RELEASE, 1500.0),
            ],
        ),
        Preset::new(
            "Record crackle",
            &[Set::new(KIND, CRACKLE), Set::new(DENSITY, 0.25), Set::new(SOUNDS, ALWAYS), Set::new(VOLUME, -18.0)],
        ),
    ];

    fn new() -> Self {
        Self {
            rate: 48_000.0,
            luck: 0x2545_F491,
            pink: [0.0; 3],
            filter: Filter::default(),
            held: [0; KEYS],
            keys: 0,
            velocity: 1.0,
            cut: false,
            level: 0.0,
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

impl Noise {
    fn event(&mut self, e: &Event) {
        match e.kind {
            NOTE_ON => {
                if !self.held[..self.keys].contains(&e.note) && self.keys < KEYS {
                    self.held[self.keys] = e.note;
                    self.keys += 1;
                }
                (self.velocity, self.cut) = (e.velocity, false);
            }
            NOTE_OFF | NOTE_CUT => {
                if let Some(at) = self.held[..self.keys].iter().position(|held| *held == e.note) {
                    self.held.copy_within(at + 1..self.keys, at);
                    self.keys -= 1;
                    self.cut = e.kind == NOTE_CUT && self.keys == 0;
                }
            }
            ALL_NOTES_OFF => (self.keys, self.cut) = (0, true),
            NOTE_VOLUME if self.held[..self.keys].contains(&e.note) => self.velocity = e.velocity,
            NOTE_PAN if self.held[..self.keys].contains(&e.note) => self.place.move_to(e.velocity),
            _ => {}
        }
    }

    /// A number from -1 to 1 that cannot be told from chance.
    fn white(&mut self) -> f32 {
        self.luck ^= self.luck << 13;
        self.luck ^= self.luck >> 17;
        self.luck ^= self.luck << 5;
        (self.luck >> 8) as f32 / (1 << 23) as f32 - 1.0
    }

    fn render(&mut self, left: &mut [f32], right: &mut [f32], params: &[f32]) {
        let rate = self.rate;
        let always = params[SOUNDS].round() == ALWAYS;
        let (kind, part) = (params[KIND].round(), (params[FILTER].round() as usize).min(2));
        // How likely a frame is to have a click: from a few in a second to every frame.
        let clicks = FEWEST * (rate / FEWEST).powf(params[DENSITY].clamp(0.0, 1.0)) / rate;
        let (attack, release) = (approach(params[ATTACK], rate), approach(params[RELEASE], rate));
        let (cut, pan, glide) = (approach(CUT_MS, rate), approach(PAN_MS, rate), approach(20.0, rate));
        let volume = db_to_gain(params[VOLUME]);
        self.filter.set(params[CUTOFF], params[RESONANCE], rate);
        let mut gain = self.gain.unwrap_or(volume);
        for (l, r) in left.iter_mut().zip(right) {
            let aim = match (always, self.keys > 0) {
                (true, _) => 1.0,
                (false, true) => self.velocity,
                (false, false) => 0.0,
            };
            let by = match aim > self.level {
                true => attack,
                false if self.cut && !always => cut,
                false => release,
            };
            self.level += (aim - self.level) * by;
            gain += (volume - gain) * glide;
            // Noise that has died away is silence, not a very small number for ever.
            if aim == 0.0 && self.level < 1e-4 {
                self.level = 0.0;
                (*l, *r) = (0.0, 0.0);
                continue;
            }
            let white = self.white();
            let noise = if kind == PINK {
                // Three slow parts and a little of the white itself: each octave as loud as the next.
                self.pink[0] = 0.997_65 * self.pink[0] + white * 0.099_046;
                self.pink[1] = 0.963 * self.pink[1] + white * 0.296_516_4;
                self.pink[2] = 0.57 * self.pink[2] + white * 1.052_691_3;
                (self.pink.iter().sum::<f32>() + white * 0.1848) * PINK_GAIN
            } else if kind == CRACKLE {
                // The same number says whether there is a click and how big it is.
                let chance = white.abs();
                if chance < clicks { (white / clicks.min(1.0)).clamp(-1.0, 1.0) } else { 0.0 }
            } else {
                white
            };
            let out = self.filter.next(noise)[part] * self.level * gain;
            let [to_left, to_right] = self.place.next(pan);
            (*l, *r) = (out * to_left, out * to_right);
        }
        self.gain = Some(gain);
    }
}
