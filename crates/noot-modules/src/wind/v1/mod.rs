use noot_dsp::wind::{BRASS, Blown, OVER, Tube, WOODWIND};
use noot_dsp::{CUT_MS, PAN_MS};
use noot_dsp::{Place, approach, db_to_gain};
use noot_module_api::*;
use std::f32::consts::TAU;

const VOICES: usize = 8;
/// The widest vibrato, in cents to each side, how far it moves the breath, as a share, and
/// how long it takes to come in.
const WIDEST_CENTS: f32 = 35.0;
const SHAKES_BREATH: f32 = 0.12;
const COMES_IN_S: f32 = 0.3;
/// With the hardest tongue the breath starts this far over what the note asks for, and
/// that is gone after this time.
const BITE: f32 = 0.2;
const BITE_MS: f32 = 200.0;
/// With the hardest tongue the air is heard this many times more as the note starts, and
/// that passes in this time.
const CHIFF: f32 = 3.0;
const CHIFF_MS: f32 = 35.0;
/// A note that ends is 60 dB down after this long.
const ENDS_MS: f32 = 140.0;
/// What a player cannot keep still, with the player at 1: how far the pitch and the breath
/// drift, in cents and as a share. They are worked out anew every so many frames, and move
/// about this many times a second.
const DRIFTS_CENTS: f32 = 6.0;
const BREATH_DRIFTS: f32 = 0.04;
const WANDERS_EVERY: u32 = 32;
const DRIFT_HZ: f32 = 1.5;
/// What is different for each note, with the player at 1: how far it is from its pitch, in
/// cents, and how much sooner or later it starts, in octaves of the time.
const OFF_CENTS: f32 = 4.0;
const START_VARIES: f32 = 0.4;

pub const INSTRUMENT: usize = 0;
pub const TONGUE: usize = 1;
pub const BRIGHT: usize = 2;
pub const AIR: usize = 3;
pub const VIBRATO: usize = 4;
pub const VIBRATO_RATE: usize = 5;
pub const VIBRATO_DELAY: usize = 6;
pub const SLUR: usize = 7;
pub const GLIDE: usize = 8;
pub const PLAYER: usize = 9;
pub const VOLUME: usize = 10;

pub const FLUTE: f32 = 0.0;
pub const PICCOLO: f32 = 1.0;
pub const OBOE: f32 = 2.0;
pub const COR_ANGLAIS: f32 = 3.0;
pub const CLARINET: f32 = 4.0;
pub const BASS_CLARINET: f32 = 5.0;
pub const BASSOON: f32 = 6.0;
const REEDS: [Str; 7] = [
    Str::new("flute"),
    Str::new("piccolo"),
    Str::new("oboe"),
    Str::new("cor anglais"),
    Str::new("clarinet"),
    Str::new("bass clarinet"),
    Str::new("bassoon"),
];

pub const TRUMPET: f32 = 0.0;
pub const FRENCH_HORN: f32 = 1.0;
pub const TROMBONE: f32 = 2.0;
pub const TUBA: f32 = 3.0;
const HORNS: [Str; 4] = [Str::new("trumpet"), Str::new("French horn"), Str::new("trombone"), Str::new("tuba")];

pub const OFF: f32 = 0.0;
pub const ON: f32 = 1.0;
const SWITCH: [Str; 2] = [Str::new("off"), Str::new("on")];

/// The effect command that makes a note slide from the note before it.
pub const SLIDE: char = effect::SLIDE;

/// A number that wanders smoothly around nothing, about 1 in size.
#[derive(Clone, Copy, Default)]
struct Drift([f32; 2]);

impl Drift {
    fn next(&mut self, chance: f32, wanders: &Wanders) -> f32 {
        self.0[0] += (chance - self.0[0]) * wanders.pole;
        self.0[1] += (self.0[0] - self.0[1]) * wanders.pole;
        self.0[1] * wanders.size
    }
}

/// How fast a `Drift` moves at the rate it is worked out at, and what makes it 1 in size.
#[derive(Default)]
struct Wanders {
    pole: f32,
    size: f32,
}

impl Wanders {
    fn new(rate: f32) -> Self {
        let pole = 1.0 - (-TAU * DRIFT_HZ * WANDERS_EVERY as f32 / rate).exp();
        // Noise that is spread evenly from -1 to 1 is a third in size, squared. Two filters
        // in a row with this pole keep this much of it.
        let kept = 1.0 - pole;
        let left = pole.powi(4) * (1.0 + kept * kept) / (1.0 - kept * kept).powi(3) / 3.0;
        Self { pole, size: 1.0 / left.sqrt() }
    }
}

#[derive(Clone, Copy, Default)]
struct Voice {
    note: u32,
    /// The key is still down.
    held: bool,
    sounding: bool,
    /// Counts up with every note, so that the last and the oldest can be found.
    started: u32,
    tone: Blown,
    /// The pitch now and the pitch it slides to, and how fast it gets there.
    hz: f32,
    target: f32,
    slide: f32,
    /// How hard the note asks to be blown, and how hard it is blown now.
    velocity: f32,
    breath: f32,
    /// The share of the way the breath comes with each frame while the key is down.
    comes: f32,
    /// What the tongue adds at the start, and what is left of it: to the breath and to the air.
    bite: f32,
    chiff: f32,
    /// How long the note has sounded, in seconds, and where its vibrato is in its turn.
    age: f32,
    turn: f32,
    place: Place,
    /// Falls from 1 to 0 while a voice is being cut.
    fade: f32,
    cut: bool,
    /// What the player does not keep still: the pitch, in cents, and the breath, as a share.
    wander: [Drift; 2],
    off: [f32; 2],
    /// How far this one note is from its pitch, in cents.
    lands: f32,
}

/// What the woodwind and the brass have in common: notes that are blown.
struct Winds {
    tubes: &'static [Tube],
    rate: f32,
    voices: [Voice; VOICES],
    notes: u32,
    /// The next note slides from the one before it.
    slides: bool,
    gain: f32,
    wanders: Wanders,
    wanders_in: u32,
    seed: u32,
}

impl Winds {
    fn new(tubes: &'static [Tube]) -> Self {
        Self {
            tubes,
            rate: 48_000.0,
            voices: [Voice::default(); VOICES],
            notes: 0,
            slides: false,
            gain: 0.0,
            wanders: Wanders::default(),
            wanders_in: 0,
            seed: 0x9e37_79b9,
        }
    }

    fn activate(&mut self, sample_rate: f64) {
        self.rate = sample_rate as f32;
        self.wanders = Wanders::new(self.rate);
    }

    /// A number from -1 to 1 that nothing can tell from chance.
    fn chance(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        self.seed as i32 as f32 / i32::MAX as f32
    }

    fn tube(&self, params: &[f32]) -> &'static Tube {
        &self.tubes[(params[INSTRUMENT].round() as usize).min(self.tubes.len() - 1)]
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

    fn event(&mut self, e: &Event, params: &[f32]) {
        match e.kind {
            // The effect of a note comes just before the note.
            NOTE_EFFECT if char::from_u32(e.step as u32) == Some(SLIDE) => self.slides = true,
            NOTE_ON => {
                let last = self.notes;
                self.notes += 1;
                let hz = e.pitch as f32;
                // A slide goes on from the note that started last, if it still sounds. With
                // the slur its key must still be down.
                let slides = std::mem::take(&mut self.slides);
                let slur = params[SLUR] == ON;
                let before = self.voices.iter().position(|v| v.sounding && !v.cut && v.started == last);
                if let Some(at) = before.filter(|at| slides || slur && self.voices[*at].held) {
                    let voice = &mut self.voices[at];
                    (voice.note, voice.held, voice.started) = (e.note, true, self.notes);
                    (voice.target, voice.velocity) = (hz, e.velocity.clamp(0.0, 1.0));
                    voice.slide = approach(params[GLIDE], self.rate);
                    return;
                }
                // What is different for each note. With the player at nothing, nothing is.
                let player = params[PLAYER];
                let (lands, sooner) = (player * self.chance(), player * self.chance());
                let tube = self.tube(params);
                let tongue = params[TONGUE].clamp(0.0, 1.0);
                let [softest, hardest] = tube.starts_ms;
                let starts = softest * (hardest / softest).powf(tongue) * (START_VARIES * sooner).exp2();
                let comes = tube.comes(starts, self.rate);
                // A free voice, or else the one whose note ended longest ago, or else the one
                // that has sounded longest. What is left of its sound moves over to the new
                // note in a moment, so that nothing clicks.
                let voice = self.voices.iter_mut().min_by_key(|v| (v.sounding, v.held, v.started)).unwrap();
                (voice.note, voice.held, voice.started, voice.sounding) = (e.note, true, self.notes, true);
                (voice.hz, voice.target, voice.slide) = (hz, hz, 1.0);
                (voice.velocity, voice.breath, voice.comes) = (e.velocity.clamp(0.0, 1.0), 0.0, comes);
                (voice.bite, voice.chiff) = (BITE * tongue, CHIFF * tongue);
                (voice.age, voice.turn) = (0.0, 0.0);
                voice.place = Place::default();
                (voice.fade, voice.cut) = (1.0, false);
                voice.lands = OFF_CENTS * lands;
            }
            NOTE_OFF => self.voices.iter_mut().filter(|v| v.note == e.note).for_each(|v| v.held = false),
            ALL_NOTES_OFF => self.voices.iter_mut().for_each(|v| v.held = false),
            NOTE_CUT => self.voices.iter_mut().filter(|v| v.note == e.note).for_each(|v| v.cut = true),
            NOTE_VOLUME => self
                .voices
                .iter_mut()
                .filter(|v| v.held && v.note == e.note)
                .for_each(|v| v.velocity = e.velocity.clamp(0.0, 1.0)),
            NOTE_PAN => {
                self.voices.iter_mut().filter(|v| v.held && v.note == e.note).for_each(|v| v.place.move_to(e.velocity))
            }
            _ => {}
        }
    }

    /// Adds every sounding voice into the two sides.
    fn render(&mut self, left: &mut [f32], right: &mut [f32], params: &[f32]) {
        let rate = self.rate;
        let tube = self.tube(params);
        let cut = 1.0 / (CUT_MS * 0.001 * rate);
        let pan = approach(PAN_MS, rate);
        let goes = tube.goes(ENDS_MS, rate);
        let (bite_goes, chiff_goes) = (approach(BITE_MS, rate), approach(CHIFF_MS, rate));
        let (deep, speed, waits) = (params[VIBRATO], params[VIBRATO_RATE] / rate, params[VIBRATO_DELAY] * 0.001);
        let (bright, air, player) = (params[BRIGHT], 2.0 * params[AIR], params[PLAYER]);
        for i in 0..left.len() {
            // What the players do not keep still is worked out anew for all of them.
            if self.wanders_in == 0 {
                self.wanders_in = WANDERS_EVERY;
                for at in 0..VOICES {
                    if self.voices[at].sounding {
                        let chances = [self.chance(), self.chance()];
                        let voice = &mut self.voices[at];
                        voice.off[0] = player * DRIFTS_CENTS * voice.wander[0].next(chances[0], &self.wanders);
                        voice.off[1] = player * BREATH_DRIFTS * voice.wander[1].next(chances[1], &self.wanders);
                    }
                }
            }
            self.wanders_in -= 1;
            for voice in self.voices.iter_mut().filter(|v| v.sounding) {
                if voice.cut {
                    voice.fade -= cut;
                }
                if voice.fade <= 0.0 || !voice.held && voice.tone.quiet() {
                    (voice.sounding, voice.tone) = (false, Blown::default());
                    continue;
                }
                voice.age += 1.0 / rate;
                voice.bite -= voice.bite * bite_goes;
                voice.chiff -= voice.chiff * chiff_goes;
                let (wants, comes) =
                    if voice.held { (voice.velocity * (1.0 + voice.bite), voice.comes) } else { (0.0, goes) };
                voice.breath += (wants - voice.breath) * comes;
                voice.hz += (voice.target - voice.hz) * voice.slide;

                let shakes = deep * ((voice.age - waits) / COMES_IN_S).clamp(0.0, 1.0);
                voice.turn = (voice.turn + speed).fract();
                let shake = shakes * (TAU * voice.turn).sin();
                // The pitch follows the breath: see `Tube::bends_cents`.
                let short = (1.0 - voice.breath / voice.velocity.max(0.01)).clamp(0.0, 1.0);
                let cents = WIDEST_CENTS * shake + tube.bends_cents * short + voice.lands + voice.off[0];
                let blown = voice.breath * (1.0 + SHAKES_BREATH * shake) * (1.0 + voice.off[1]);
                let hz = voice.hz * (cents / 1200.0).exp2();
                let sound =
                    voice.tone.next(tube, hz, blown.min(OVER), bright, air * (1.0 + voice.chiff), rate) * voice.fade;
                let sides = voice.place.next(pan);
                left[i] += sound * sides[0];
                right[i] += sound * sides[1];
            }
        }
    }
}

const VIBRATO_HELP: &str = "How far the pitch and the breath shake.";
const VIBRATO_RATE_HELP: &str = "How fast they shake.";
const VIBRATO_DELAY_HELP: &str = "How long a note sounds before the shake starts.";
const SLUR_HELP: &str = "Switched on, a note that starts while the note before is still held takes it over: the pitch moves to the new note with no new start. That plays the two notes in one breath.";
const SLIDE_HELP: &str = "How long the pitch takes to get to the new note in a slur and in a slide.";
const PLAYER_HELP: &str = "How much the pitch and the breath wander, as they do with a player, and how much each note is different from the last. At 0 every note is the same and stays still.";
/// The groups of the panel: the two modules have the same settings.
const GROUPS: &[Part] = &[
    Part::group("instrument", &[INSTRUMENT as u32]),
    Part::group("breath", &[TONGUE as u32, BRIGHT as u32, AIR as u32]),
    Part::group("vibrato", &[VIBRATO as u32, VIBRATO_RATE as u32, VIBRATO_DELAY as u32]),
    Part::group("from note to note", &[SLUR as u32, GLIDE as u32]),
];
const SLIDE_EFFECT: &str = "The pitch moves to this note from the note before, in one breath and with no new start";

/// A flute, a piccolo, an oboe, a cor anglais, a clarinet, a bass clarinet or a bassoon.
pub struct Woodwind(Winds);

impl Module for Woodwind {
    const DESCRIPTOR: Descriptor =
        Descriptor::new("noot.woodwind", "Woodwind").outputs(&[Port::stereo("out")]).params(&[
            Param::switch("instrument", &REEDS, 0),
            Param::new("tongue", "", 0.0, 1.0, 0.5),
            Param::new("brightness", "", 0.0, 1.0, 0.5),
            Param::new("air", "", 0.0, 1.0, 0.5),
            Param::new("vibrato", "", 0.0, 1.0, 0.3),
            Param::new("vibrato rate", "Hz", 3.0, 9.0, 5.5),
            Param::new("vibrato delay", "ms", 0.0, 1000.0, 250.0),
            Param::switch("slur", &SWITCH, 0),
            Param::new("glide", "ms", 5.0, 1000.0, 40.0).exponential(),
            Param::new("player", "", 0.0, 1.0, 0.5),
            Param::new("volume", "dB", -60.0, 6.0, -16.0),
        ]);
    const HELP: Help = Help::new(
        "A flute, a piccolo, an oboe, a cor anglais, a clarinet, a bass clarinet or a bassoon. The sound is worked out as it plays, not from recordings: each instrument is the set of overtones that were measured for it at each loudness. A note that is played louder is brighter as well as louder, and the volume of a note can change while it sounds. Several notes can sound at once.",
        &[
            Str::new(
                "Which instrument it is. Each has its own tone, its own noise of air and its own way to start a note.",
            ),
            Str::new(
                "How hard the tongue starts a note. Lower, the note swells in. Higher, it starts at once, with a small push and a puff of air. It is read when a note starts.",
            ),
            Str::new("How bright the tone is. In the middle it is as it was measured."),
            Str::new("How much of the noise of the air is heard. A flute has the most."),
            Str::new(VIBRATO_HELP),
            Str::new(VIBRATO_RATE_HELP),
            Str::new(VIBRATO_DELAY_HELP),
            Str::new(SLUR_HELP),
            Str::new(SLIDE_HELP),
            Str::new(PLAYER_HELP),
            Str::new("How loud the module is."),
        ],
    );

    const LISTING: Listing = Listing::new(group::SYNTH).effects(&[effect::shared(SLIDE, SLIDE_EFFECT)]);
    const PARTS: &'static [Part] = GROUPS;

    const PRESETS: &'static [Preset] = &[
        Preset::new("Flute", &[Set::new(VIBRATO, 0.4)]),
        Preset::new("Piccolo", &[Set::new(INSTRUMENT, PICCOLO), Set::new(VIBRATO, 0.25)]),
        Preset::new("Oboe", &[Set::new(INSTRUMENT, OBOE), Set::new(VIBRATO, 0.3), Set::new(VIBRATO_RATE, 5.8)]),
        Preset::new("Cor anglais", &[Set::new(INSTRUMENT, COR_ANGLAIS), Set::new(VIBRATO, 0.25)]),
        Preset::new("Clarinet", &[Set::new(INSTRUMENT, CLARINET), Set::new(VIBRATO, 0.0)]),
        Preset::new("Bass clarinet", &[Set::new(INSTRUMENT, BASS_CLARINET), Set::new(VIBRATO, 0.0)]),
        Preset::new("Bassoon", &[Set::new(INSTRUMENT, BASSOON), Set::new(VIBRATO, 0.15)]),
        Preset::new("Slurred flute", &[Set::new(SLUR, ON), Set::new(TONGUE, 0.25), Set::new(VIBRATO, 0.4)]),
    ];

    fn new() -> Self {
        Self(Winds::new(&WOODWIND))
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.0.activate(sample_rate);
    }

    fn process(&mut self, p: &mut Process) {
        self.0.process(p);
    }
}

/// A trumpet, a French horn, a trombone or a tuba.
pub struct Brass(Winds);

impl Module for Brass {
    const DESCRIPTOR: Descriptor = Descriptor::new("noot.brass", "Brass").outputs(&[Port::stereo("out")]).params(&[
        Param::switch("instrument", &HORNS, 0),
        Param::new("tongue", "", 0.0, 1.0, 0.5),
        Param::new("brightness", "", 0.0, 1.0, 0.5),
        Param::new("air", "", 0.0, 1.0, 0.5),
        Param::new("vibrato", "", 0.0, 1.0, 0.1),
        Param::new("vibrato rate", "Hz", 3.0, 9.0, 5.5),
        Param::new("vibrato delay", "ms", 0.0, 1000.0, 300.0),
        Param::switch("slur", &SWITCH, 0),
        Param::new("glide", "ms", 5.0, 1000.0, 40.0).exponential(),
        Param::new("player", "", 0.0, 1.0, 0.5),
        Param::new("volume", "dB", -60.0, 6.0, -20.0),
    ]);
    const HELP: Help = Help::new(
        "A trumpet, a French horn, a trombone or a tuba. The sound is worked out as it plays, not from recordings: each instrument is the set of overtones that were measured for it at each loudness. A soft note is round and close to a pure tone. A loud note has the hard, bright edge of brass. The volume of a note can change while it sounds, and the tone changes with it. Several notes can sound at once.",
        &[
            Str::new("Which instrument it is. Each has its own tone and its own way to start a note."),
            Str::new(
                "How hard the tongue starts a note. Lower, the note swells in. Higher, it starts at once, with a small push. It is read when a note starts.",
            ),
            Str::new(
                "How bright the tone is. In the middle it is as it was measured. Higher, a loud note has more edge.",
            ),
            Str::new("How much of the noise of the air is heard. Brass has little."),
            Str::new(VIBRATO_HELP),
            Str::new(VIBRATO_RATE_HELP),
            Str::new(VIBRATO_DELAY_HELP),
            Str::new(SLUR_HELP),
            Str::new(SLIDE_HELP),
            Str::new(PLAYER_HELP),
            Str::new("How loud the module is."),
        ],
    );

    const LISTING: Listing = Listing::new(group::SYNTH).effects(&[effect::shared(SLIDE, SLIDE_EFFECT)]);
    const PARTS: &'static [Part] = GROUPS;

    const PRESETS: &'static [Preset] = &[
        Preset::new("Trumpet", &[]),
        Preset::new("French horn", &[Set::new(INSTRUMENT, FRENCH_HORN), Set::new(VIBRATO, 0.0)]),
        Preset::new("Trombone", &[Set::new(INSTRUMENT, TROMBONE), Set::new(VIBRATO, 0.05)]),
        Preset::new("Tuba", &[Set::new(INSTRUMENT, TUBA), Set::new(VIBRATO, 0.0)]),
        Preset::new("Soft horn", &[Set::new(INSTRUMENT, FRENCH_HORN), Set::new(VIBRATO, 0.0), Set::new(TONGUE, 0.2)]),
        Preset::new(
            "Trombone slide",
            &[Set::new(INSTRUMENT, TROMBONE), Set::new(VIBRATO, 0.0), Set::new(SLUR, ON), Set::new(GLIDE, 160.0)],
        ),
    ];

    fn new() -> Self {
        Self(Winds::new(&BRASS))
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.0.activate(sample_rate);
    }

    fn process(&mut self, p: &mut Process) {
        self.0.process(p);
    }
}
