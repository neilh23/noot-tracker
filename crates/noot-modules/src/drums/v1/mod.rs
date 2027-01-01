//! A small synth made for drums. Which drum a note plays goes by the name of the note, in any
//! octave, much as in General MIDI: C is the kick, C sharp the rimshot, D the snare, D sharp
//! the clap, F the low tom, F sharp the closed hat, G the middle tom, G sharp the cowbell, A
//! the high tom and A sharp the open hat. E and B play the drum below them.
//!
//! It had four drums once: the kick, the snare and the two hats, and each note between them
//! played the drum nearest below it. Set to a kit of four drums it still does, so that what
//! was written for it then plays as it did.

use noot_dsp::PAN_MS;
use noot_dsp::{BAND, Filter, HIGH, Osc, Place, Wave, approach, db_to_gain};
use noot_module_api::*;
use std::f32::consts::TAU;

// The kits that come with the module. Their figures are choices.
/// A long low kick with little click, and drums that ring.
const BOOM: [Set; 12] = [
    Set::new(KICK_PITCH, 45.0),
    Set::new(KICK_SWEEP, 1.2),
    Set::new(KICK_DECAY, 900.0),
    Set::new(SNARE_PITCH, 170.0),
    Set::new(SNARE_NOISE, 0.5),
    Set::new(SNARE_DECAY, 250.0),
    Set::new(HAT_CUTOFF, 8000.0),
    Set::new(HAT_DECAY, 40.0),
    Set::new(OPEN_HAT_DECAY, 500.0),
    Set::new(CLAP_DECAY, 300.0),
    Set::new(TOM_PITCH, 90.0),
    Set::new(TOM_DECAY, 500.0),
];
/// A short kick with a hard click, and a snare that is mostly noise.
const PUNCH: [Set; 11] = [
    Set::new(KICK_PITCH, 55.0),
    Set::new(KICK_SWEEP, 3.2),
    Set::new(KICK_DECAY, 280.0),
    Set::new(SNARE_PITCH, 200.0),
    Set::new(SNARE_NOISE, 0.75),
    Set::new(SNARE_DECAY, 160.0),
    Set::new(HAT_CUTOFF, 9000.0),
    Set::new(HAT_DECAY, 35.0),
    Set::new(OPEN_HAT_DECAY, 300.0),
    Set::new(TOM_PITCH, 110.0),
    Set::new(TOM_DECAY, 250.0),
];
/// Every drum short and dry.
const TIGHT: [Set; 13] = [
    Set::new(KICK_PITCH, 60.0),
    Set::new(KICK_SWEEP, 2.0),
    Set::new(KICK_DECAY, 150.0),
    Set::new(SNARE_PITCH, 230.0),
    Set::new(SNARE_NOISE, 0.5),
    Set::new(SNARE_DECAY, 90.0),
    Set::new(HAT_CUTOFF, 10_000.0),
    Set::new(HAT_DECAY, 20.0),
    Set::new(OPEN_HAT_DECAY, 150.0),
    Set::new(CLAP_DECAY, 120.0),
    Set::new(TOM_PITCH, 130.0),
    Set::new(TOM_DECAY, 150.0),
    Set::new(COWBELL_DECAY, 120.0),
];
/// Every drum lower and darker.
const DEEP: [Set; 13] = [
    Set::new(KICK_PITCH, 38.0),
    Set::new(KICK_SWEEP, 1.8),
    Set::new(KICK_DECAY, 600.0),
    Set::new(SNARE_PITCH, 150.0),
    Set::new(SNARE_NOISE, 0.8),
    Set::new(SNARE_DECAY, 220.0),
    Set::new(HAT_CUTOFF, 5000.0),
    Set::new(HAT_DECAY, 60.0),
    Set::new(OPEN_HAT_DECAY, 600.0),
    Set::new(TOM_PITCH, 75.0),
    Set::new(TOM_DECAY, 450.0),
    Set::new(RIM_PITCH, 400.0),
    Set::new(COWBELL_PITCH, 420.0),
];

pub const KICK_PITCH: usize = 0;
pub const KICK_SWEEP: usize = 1;
pub const KICK_DECAY: usize = 2;
pub const KICK_LEVEL: usize = 3;
pub const SNARE_PITCH: usize = 4;
pub const SNARE_NOISE: usize = 5;
pub const SNARE_DECAY: usize = 6;
pub const SNARE_LEVEL: usize = 7;
pub const HAT_CUTOFF: usize = 8;
pub const HAT_DECAY: usize = 9;
pub const OPEN_HAT_DECAY: usize = 10;
pub const HAT_LEVEL: usize = 11;
pub const VOLUME: usize = 12;
pub const CLAP_DECAY: usize = 13;
pub const CLAP_LEVEL: usize = 14;
pub const TOM_PITCH: usize = 15;
pub const TOM_DECAY: usize = 16;
pub const TOM_LEVEL: usize = 17;
pub const RIM_PITCH: usize = 18;
pub const RIM_LEVEL: usize = 19;
pub const COWBELL_PITCH: usize = 20;
pub const COWBELL_DECAY: usize = 21;
pub const COWBELL_LEVEL: usize = 22;
pub const KIT: usize = 23;

pub const FOUR_DRUMS: f32 = 0.0;
pub const TEN_DRUMS: f32 = 1.0;
const KITS: [Str; 2] = [Str::new("four drums"), Str::new("ten drums")];

/// The steps, in any octave, of the note that names each drum.
pub const KICK: i32 = 0;
pub const RIMSHOT: i32 = 1;
pub const SNARE: i32 = 2;
pub const CLAP: i32 = 3;
pub const LOW_TOM: i32 = 5;
pub const CLOSED_HAT: i32 = 6;
pub const MID_TOM: i32 = 7;
pub const COWBELL: i32 = 8;
pub const HIGH_TOM: i32 = 9;
pub const OPEN_HAT: i32 = 10;

/// How far above the low tom the low, the middle and the high tom are: the same note, a
/// fifth and an octave.
const TOMS: [f32; 3] = [1.0, 1.5, 2.0];
/// A tom starts this many octaves above its pitch, and takes this long to come down.
const TOM_DROP: f32 = 0.5;
const TOM_DROP_MS: f32 = 60.0;
/// A clap is three quick claps this far apart, in seconds, and then one that rings.
const CLAP_GAP: f32 = 0.01;
const CLAPS: f32 = 3.0 * CLAP_GAP;
/// How long the rimshot rings and how long its click lasts, in ms.
const RIM_MS: f32 = 60.0;
const RIM_CLICK_MS: f32 = 8.0;
/// The second tone of the rimshot and of the cowbell, against the first.
const RIM_SECOND: f32 = 3.4;
const COWBELL_SECOND: f32 = 1.48;
/// How long the first clank of the cowbell lasts, in ms.
const CLANK_MS: f32 = 30.0;

/// How long the pitch of the kick takes to come all the way down, in ms.
const SWEEP_MS: f32 = 120.0;
/// How long a drum that is cut, or stopped with everything else, takes to fade away.
const CUT_MS: f32 = 5.0;
/// Below this a drum has died away.
const SILENT: f32 = 1e-4;

/// One drum. A new hit starts it again from the top.
#[derive(Clone, Copy, Default)]
struct Drum {
    /// How loud it is now, from 1 when it is hit down to nothing.
    amp: f32,
    /// A second thing that dies away faster: how far the kick is above its pitch, and how
    /// loud the body of the snare is.
    quick: f32,
    velocity: f32,
    /// Where its tone has got to in its turn. For the clap: the time since it was hit.
    phase: f32,
    /// The tones of the newer drums.
    tones: [Osc; 2],
    /// Where its noise has got to. Every hit starts from the same place, so every hit is the same.
    noise: u32,
    filter: Filter,
    place: Place,
    /// The note that hit it last.
    note: u32,
    cut: bool,
}

impl Drum {
    fn hit(&mut self, e: &Event) {
        *self =
            Self { amp: 1.0, quick: 1.0, velocity: e.velocity, noise: 0x2545_F491, note: e.note, ..Self::default() };
    }

    /// The next value of its noise, from -1 to 1.
    fn hiss(&mut self) -> f32 {
        self.noise ^= self.noise << 13;
        self.noise ^= self.noise >> 17;
        self.noise ^= self.noise << 5;
        (self.noise >> 8) as f32 / (1 << 23) as f32 - 1.0
    }

    /// Adds the next frame of its sound to the two sides, and lets it die away a little.
    fn add(&mut self, sound: f32, decay: f32, (cut, pan): (f32, f32), left: &mut f32, right: &mut f32) {
        let sound = sound * self.amp * self.velocity;
        self.amp *= if self.cut { cut } else { decay };
        let sides = self.place.next(pan);
        *left += sound * sides[0];
        *right += sound * sides[1];
    }
}

/// What `amp` is multiplied by each frame to be 60 dB down after `ms`.
fn fall(ms: f32, rate: f32) -> f32 {
    (-6.908 / (ms * 0.001 * rate)).exp()
}

pub struct Drums {
    rate: f32,
    kick: Drum,
    snare: Drum,
    hat: Drum,
    /// The hat was hit open, and rings for longer.
    open: bool,
    clap: Drum,
    /// The low, the middle and the high tom.
    toms: [Drum; 3],
    rim: Drum,
    cowbell: Drum,
    /// The volume as it is now. None until the first sound, so that the first hit is not faded in.
    gain: Option<f32>,
}

impl Module for Drums {
    const DESCRIPTOR: Descriptor =
        Descriptor::new("noot.drums", "Drum synth").outputs(&[Port::stereo("out")]).params(&[
            Param::new("kick pitch", "Hz", 30.0, 120.0, 50.0).exponential(),
            Param::new("kick sweep", "octaves", 0.0, 4.0, 2.5),
            Param::new("kick decay", "ms", 20.0, 2000.0, 350.0).exponential(),
            Param::new("kick level", "", 0.0, 1.0, 0.9),
            Param::new("snare pitch", "Hz", 100.0, 400.0, 185.0).exponential(),
            Param::new("snare noise", "", 0.0, 1.0, 0.6),
            Param::new("snare decay", "ms", 20.0, 1000.0, 180.0).exponential(),
            Param::new("snare level", "", 0.0, 1.0, 0.7),
            Param::new("hat cutoff", "Hz", 2000.0, 12_000.0, 7000.0).exponential(),
            Param::new("hat decay", "ms", 5.0, 400.0, 50.0).exponential(),
            Param::new("open hat decay", "ms", 50.0, 2000.0, 400.0).exponential(),
            Param::new("hat level", "", 0.0, 1.0, 0.5),
            Param::new("volume", "dB", -60.0, 6.0, -6.0),
            Param::new("clap decay", "ms", 50.0, 1000.0, 250.0).exponential(),
            Param::new("clap level", "", 0.0, 1.0, 0.6),
            Param::new("tom pitch", "Hz", 60.0, 300.0, 100.0).exponential(),
            Param::new("tom decay", "ms", 50.0, 2000.0, 300.0).exponential(),
            Param::new("tom level", "", 0.0, 1.0, 0.7),
            Param::new("rimshot pitch", "Hz", 200.0, 2000.0, 500.0).exponential(),
            Param::new("rimshot level", "", 0.0, 1.0, 0.6),
            Param::new("cowbell pitch", "Hz", 300.0, 1200.0, 540.0).exponential(),
            Param::new("cowbell decay", "ms", 20.0, 1000.0, 250.0).exponential(),
            Param::new("cowbell level", "", 0.0, 1.0, 0.5),
            Param::switch("kit", &KITS, 1),
        ]);
    const HELP: Help = Help::new(
        "Ten drums, worked out and not recorded. In any octave, C plays the kick, C sharp the rimshot, D the snare and D sharp the clap. F, G and A play the low, the middle and the high tom. F sharp plays the closed hat, G sharp the cowbell and A sharp the open hat. E and B play the drum below them.",
        &[
            Str::new("The note the kick settles on."),
            Str::new("How far above its pitch the kick starts, in octaves. More gives more click."),
            Str::new("How long the kick rings."),
            Str::new("How loud the kick is."),
            Str::new("The pitch of the body of the snare."),
            Str::new("How much of the snare is noise, and how little is body."),
            Str::new("How long the snare rings."),
            Str::new("How loud the snare is."),
            Str::new("Where the noise of the hat starts: higher is thinner and brighter."),
            Str::new("How long the closed hat rings."),
            Str::new("How long the open hat rings."),
            Str::new("How loud the hats are."),
            Str::new("How loud the whole kit is."),
            Str::new("How long the clap rings after its three quick claps."),
            Str::new("How loud the clap is."),
            Str::new(
                "The pitch of the low tom. The middle tom is a fifth above it and the high tom an octave above it.",
            ),
            Str::new("How long the toms ring."),
            Str::new("How loud the toms are."),
            Str::new("The pitch of the ring of the rimshot."),
            Str::new("How loud the rimshot is."),
            Str::new("The pitch of the cowbell."),
            Str::new("How long the cowbell rings."),
            Str::new("How loud the cowbell is."),
            Str::new(
                "Which notes play a drum. A kit of four drums is the kick, the snare and the two hats, and a note between them plays the drum below it: this is how a drum synth from an older project plays.",
            ),
        ],
    );

    const LISTING: noot_module_api::Listing = noot_module_api::Listing::new(noot_module_api::group::DRUMS);
    const PRESETS: &'static [Preset] = &[
        // A new module is this one.
        Preset::new("Plain kit", &[]),
        Preset::new("Boom", &BOOM),
        Preset::new("Punch", &PUNCH),
        Preset::new("Tight", &TIGHT),
        Preset::new("Deep", &DEEP),
    ];
    const PARTS: &'static [Part] = &[
        Part::group("kit", &[KIT as u32]),
        Part::group("kick", &[KICK_PITCH as u32, KICK_SWEEP as u32, KICK_DECAY as u32, KICK_LEVEL as u32]),
        Part::group("snare", &[SNARE_PITCH as u32, SNARE_NOISE as u32, SNARE_DECAY as u32, SNARE_LEVEL as u32]),
        Part::group("hat", &[HAT_CUTOFF as u32, HAT_DECAY as u32, OPEN_HAT_DECAY as u32, HAT_LEVEL as u32]),
        Part::group("clap", &[CLAP_DECAY as u32, CLAP_LEVEL as u32]),
        Part::group("tom", &[TOM_PITCH as u32, TOM_DECAY as u32, TOM_LEVEL as u32]),
        Part::group("rimshot", &[RIM_PITCH as u32, RIM_LEVEL as u32]),
        Part::group("cowbell", &[COWBELL_PITCH as u32, COWBELL_DECAY as u32, COWBELL_LEVEL as u32]),
    ];

    fn new() -> Self {
        Self {
            rate: 48_000.0,
            kick: Drum::default(),
            snare: Drum::default(),
            hat: Drum::default(),
            open: false,
            clap: Drum::default(),
            toms: [Drum::default(); 3],
            rim: Drum::default(),
            cowbell: Drum::default(),
            gain: None,
        }
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.rate = sample_rate as f32;
    }

    fn process(&mut self, p: &mut Process) {
        let frames = p.frames;
        let (left, right) = p.outputs.port(0).split_at_mut(frames);
        left.fill(0.0);
        right.fill(0.0);
        let ten = p.params[KIT].round() == TEN_DRUMS;
        let mut from = 0;
        for e in p.events {
            let to = (e.offset as usize).min(frames);
            self.render(&mut left[from..to], &mut right[from..to], p.params);
            self.event(e, ten);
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

impl Drums {
    fn event(&mut self, e: &Event, ten: bool) {
        if e.kind == NOTE_ON {
            let step = e.step.rem_euclid(12);
            return match (ten, step) {
                (true, RIMSHOT) => self.rim.hit(e),
                (true, CLAP | 4) => self.clap.hit(e),
                (true, LOW_TOM) => self.toms[0].hit(e),
                (true, MID_TOM) => self.toms[1].hit(e),
                (true, HIGH_TOM) => self.toms[2].hit(e),
                (true, COWBELL) => self.cowbell.hit(e),
                // With four drums, a note between two of them plays the drum below it.
                (_, KICK | RIMSHOT) => self.kick.hit(e),
                (_, SNARE..=LOW_TOM) => self.snare.hit(e),
                // A hit on the closed hat stops an open one, as closing the pedal does.
                _ => {
                    self.hat.hit(e);
                    self.open = step >= OPEN_HAT;
                }
            };
        }
        let [low, mid, high] = &mut self.toms;
        let drums = [
            &mut self.kick,
            &mut self.snare,
            &mut self.hat,
            &mut self.clap,
            low,
            mid,
            high,
            &mut self.rim,
            &mut self.cowbell,
        ];
        match e.kind {
            // A drum is hit and left to ring: letting go of the key does nothing.
            NOTE_CUT => drums.into_iter().filter(|drum| drum.note == e.note).for_each(|drum| drum.cut = true),
            ALL_NOTES_OFF => drums.into_iter().for_each(|drum| drum.cut = true),
            NOTE_VOLUME => {
                drums.into_iter().filter(|drum| drum.note == e.note).for_each(|drum| drum.velocity = e.velocity)
            }
            NOTE_PAN => {
                drums.into_iter().filter(|drum| drum.note == e.note).for_each(|drum| drum.place.move_to(e.velocity))
            }
            _ => {}
        }
    }

    /// Adds every drum that is sounding into the two sides.
    fn render(&mut self, left: &mut [f32], right: &mut [f32], params: &[f32]) {
        let rate = self.rate;
        let (cut, pan, sweep) = (fall(CUT_MS, rate), approach(PAN_MS, rate), fall(SWEEP_MS, rate));
        let turn = TAU / rate;

        let (pitch, octaves, level) = (params[KICK_PITCH], params[KICK_SWEEP], params[KICK_LEVEL]);
        let decay = fall(params[KICK_DECAY], rate);
        let kick = &mut self.kick;
        for (left, right) in left.iter_mut().zip(right.iter_mut()) {
            if kick.amp < SILENT {
                break;
            }
            // It starts high and comes down to its pitch: that is the thump.
            kick.phase = (kick.phase + pitch * 2f32.powf(octaves * kick.quick) * turn) % TAU;
            let sound = kick.phase.sin() * kick.amp * kick.velocity * level;
            kick.quick *= sweep;
            kick.amp *= if kick.cut { cut } else { decay };
            let sides = kick.place.next(pan);
            *left += sound * sides[0];
            *right += sound * sides[1];
        }

        let (pitch, noise, level) = (params[SNARE_PITCH], params[SNARE_NOISE], params[SNARE_LEVEL]);
        let decay = fall(params[SNARE_DECAY], rate);
        // The body of the drum is over sooner than the rattle of its wires.
        let body = fall(params[SNARE_DECAY] * 0.5, rate);
        let snare = &mut self.snare;
        snare.filter.set(1500.0, 0.0, rate);
        for (left, right) in left.iter_mut().zip(right.iter_mut()) {
            if snare.amp < SILENT {
                break;
            }
            snare.phase = (snare.phase + pitch * turn) % (2.0 * TAU);
            // Two notes that are not in tune with each other, as the two skins are not.
            let tone = (snare.phase.sin() + (snare.phase * 1.5).sin()) * 0.5 * snare.quick;
            let hiss = snare.hiss();
            let wires = snare.filter.next(hiss)[HIGH];
            let sound = (tone * (1.0 - noise) + wires * noise) * snare.amp * snare.velocity * level;
            snare.quick *= body;
            snare.amp *= if snare.cut { cut } else { decay };
            let sides = snare.place.next(pan);
            *left += sound * sides[0];
            *right += sound * sides[1];
        }

        let level = params[HAT_LEVEL];
        let decay = fall(params[if self.open { OPEN_HAT_DECAY } else { HAT_DECAY }], rate);
        let hat = &mut self.hat;
        hat.filter.set(params[HAT_CUTOFF], 0.3, rate);
        for (left, right) in left.iter_mut().zip(right.iter_mut()) {
            if hat.amp < SILENT {
                break;
            }
            let hiss = hat.hiss();
            let sound = hat.filter.next(hiss)[HIGH] * hat.amp * hat.velocity * level;
            hat.amp *= if hat.cut { cut } else { decay };
            let sides = hat.place.next(pan);
            *left += sound * sides[0];
            *right += sound * sides[1];
        }

        let fading = (cut, pan);
        let (decay, level) = (fall(params[CLAP_DECAY], rate), params[CLAP_LEVEL]);
        let clap = &mut self.clap;
        clap.filter.set(1200.0, 0.4, rate);
        for (left, right) in left.iter_mut().zip(right.iter_mut()) {
            if clap.amp < SILENT {
                break;
            }
            // Three quick claps and then the one that rings: many hands are never together.
            let early = clap.phase < CLAPS;
            let burst = if early { (1.0 - (clap.phase / CLAP_GAP).fract()).powi(2) } else { 1.0 };
            clap.phase += 1.0 / rate;
            let hiss = clap.hiss();
            // Noise through a band is quiet: it is made twice as loud to stand with the others.
            let sound = clap.filter.next(hiss)[BAND] * burst * 2.0 * level;
            clap.add(sound, if early { 1.0 } else { decay }, fading, left, right);
        }

        let (pitch, level) = (params[TOM_PITCH], params[TOM_LEVEL]);
        let (decay, drop) = (fall(params[TOM_DECAY], rate), fall(TOM_DROP_MS, rate));
        for (tom, above) in self.toms.iter_mut().zip(TOMS) {
            for (left, right) in left.iter_mut().zip(right.iter_mut()) {
                if tom.amp < SILENT {
                    break;
                }
                // It starts a little high and comes down, as the skin of a tom does.
                let step = pitch * above * 2f32.powf(TOM_DROP * tom.quick) / rate;
                let sound = tom.tones[0].next(Wave::Sine, step) * level;
                tom.quick *= drop;
                tom.add(sound, decay, fading, left, right);
            }
        }

        let (step, level) = (params[RIM_PITCH] / rate, params[RIM_LEVEL]);
        let (decay, click) = (fall(RIM_MS, rate), fall(RIM_CLICK_MS, rate));
        let rim = &mut self.rim;
        for (left, right) in left.iter_mut().zip(right.iter_mut()) {
            if rim.amp < SILENT {
                break;
            }
            // The ring of the rim, the knock of the stick above it, and a click as it lands.
            let ring = rim.tones[0].next(Wave::Sine, step) + 0.6 * rim.tones[1].next(Wave::Sine, step * RIM_SECOND);
            let sound = (ring * 0.5 + rim.hiss() * rim.quick * 0.5) * level;
            rim.quick *= click;
            rim.add(sound, decay, fading, left, right);
        }

        let (pitch, level) = (params[COWBELL_PITCH], params[COWBELL_LEVEL]);
        let (decay, clank) = (fall(params[COWBELL_DECAY], rate), fall(CLANK_MS, rate));
        let bell = &mut self.cowbell;
        bell.filter.set(pitch * 2.0, 0.2, rate);
        for (left, right) in left.iter_mut().zip(right.iter_mut()) {
            if bell.amp < SILENT {
                break;
            }
            // Two square waves that are not in tune with each other, as the two sides of the
            // bell are not. It is louder for a moment as it is hit.
            let step = pitch / rate;
            let tone = bell.tones[0].next(Wave::Square, step) + bell.tones[1].next(Wave::Square, step * COWBELL_SECOND);
            let sound = bell.filter.next(tone * 0.5)[BAND] * (1.0 + bell.quick) * 0.7 * level;
            bell.quick *= clank;
            bell.add(sound, decay, fading, left, right);
        }
    }
}
