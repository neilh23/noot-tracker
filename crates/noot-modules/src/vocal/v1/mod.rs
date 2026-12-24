//! VocalNoot: sings the lines of words in its slots. The voice is worked out as it
//! plays: a buzz at the pitch of the note, shaped by resonances that stand for the mouth.
//! The program reads the words and hands them over as notes, each a syllable with its
//! sounds, its length and its pitch.

use crate::choir::{A_BREATH, BREATH_ALONE, Choir, Common, EFFECTS, Ending, Played, Sings, Sway, Words};
pub use crate::choir::{BREATHE, SLIDE, SLOTS, SYLLABLE, VOICES, WORDS};
use noot_dsp::voice::{BREATH_IN, BREATH_OUT, Buzz, Mouth, RESONANCES, Resonance, SPEECH, Speech};
use noot_dsp::{BAND, Filter, approach, db_to_gain};
use noot_module_api::*;
use std::f32::consts::TAU;

pub const PLAYED: usize = 0;
pub const ROOT: usize = 1;
pub const FIRST_KEY: usize = 2;
pub const STEP: usize = 3;
pub const SIZE: usize = 4;
pub const EFFORT: usize = 5;
pub const BREATH: usize = 6;
pub const GROWL: usize = 7;
pub const VIBRATO: usize = 8;
pub const VIBRATO_SPEED: usize = 9;
pub const DRIFT: usize = 10;
pub const GLIDE: usize = 11;
pub const OPEN: usize = 12;
pub const FRONT: usize = 13;
pub const ROUND: usize = 14;
pub const NASAL: usize = 15;
pub const OVERTONE: usize = 16;
pub const HARMONIC: usize = 17;
pub const MORPH: usize = 18;
pub const RELEASE: usize = 19;
pub const CONSONANTS: usize = 20;
pub const SINGERS: usize = 21;
pub const VOLUME: usize = 22;
pub const AFTER: usize = 23;
pub const BREATHS: usize = 24;
pub const HISSING: usize = 25;

pub const PITCHED: f32 = 0.0;
pub const FIXED: f32 = 1.0;
const PLAYEDS: [Str; 2] = [Str::new("pitched"), Str::new("fixed")];
pub const AGAIN: f32 = 0.0;
pub const STOP: f32 = 1.0;
const AFTERS: [Str; 2] = [Str::new("start again"), Str::new("stop")];

/// A vowel is never shorter than this, however many consonants there are to fit in.
const SHORTEST_VOWEL_MS: f32 = 30.0;
/// How long a vowel that is two vowels in one, as in "my", takes to move to the second.
const SECOND_VOWEL_MS: f32 = 70.0;
/// How long the mouth takes to move to a consonant and away from one.
const CONSONANT_MS: f32 = 35.0;
/// How fast the buzz and the noises come and go.
const LEVELS_MS: f32 = 8.0;
/// How slowly a noise that can be held, as "s" can, swells in.
const SWELL_MS: f32 = 60.0;
/// A noise that lasts this long or longer is a hiss, as in "s" and "ch": the hiss setting is
/// for those. A shorter one is the burst of a "t".
const HISS_FROM_MS: f32 = 50.0;
const ATTACK_MS: f32 = 12.0;
/// How long a line takes to stop after its last sound, if that is a consonant.
const CONSONANT_ENDS_MS: f32 = 30.0;
const CUT_MS: f32 = 6.0;
const PAN_MS: f32 = 20.0;
/// The overtone that is picked out glides to the next one in this time.
const HARMONIC_MS: f32 = 60.0;
/// The slow things are worked out once in this many frames: the pitch and the mouth.
const SLOW: u32 = 8;
/// How long the burst of a sound that is let out at once takes to die away, next to how long
/// the sound lasts.
const BURST_FADES: f32 = 1.5;
/// How loud the noises are next to the buzz: breath in the voice, the breath of "h", the
/// hiss of "s", and the hum through the nose.
const BREATH_LEVEL: f32 = 0.5;
const H_LEVEL: f32 = 0.25;
const HISS_LEVEL: f32 = 3.0;
const HUM_LEVEL: f32 = 1.5;
/// One voice at full volume is this loud.
const LEVEL: f32 = 0.18;

/// What a slot with no words sings: "ah", for as long as the key is held.
const AH: [f64; sung::FIELDS] = {
    let mut note = [0.0; sung::FIELDS];
    note[sung::STEPS] = sung::HELD;
    note[sung::FROM] = sung::AT_THE_ROOT;
    note[sung::TO] = sung::AT_THE_ROOT;
    note[sung::SOUNDS] = 1.0;
    note[sung::FIRST] = 4.0;
    note
};

fn sounds(note: &[f64]) -> &[f64] {
    &note[sung::FIRST..sung::FIRST + (note[sung::SOUNDS] as usize).min(sung::MOST)]
}

fn speech(sound: f64) -> &'static Speech {
    &SPEECH[(sound as usize).min(SPEECH.len() - 1)]
}

/// How long consonants last together, in ms.
fn lasts(consonants: &[f64]) -> f32 {
    consonants.iter().map(|sound| speech(*sound).shut_ms + speech(*sound).ms).sum()
}

/// How long the consonants before the vowel of a note last, in ms.
fn lead_in(note: Option<&[f64]>) -> f32 {
    note.map_or(0.0, |note| lasts(&sounds(note)[..(note[sung::VOWEL] as usize).min(sounds(note).len())]))
}

/// What the settings come to for a stretch of frames.
pub(crate) struct Settings {
    rate: f32,
    pitched: bool,
    root: f32,
    /// How many frames a step of the lines lasts.
    step: f32,
    effort: f32,
    /// How loud the buzz is for the effort.
    push: f32,
    breath: f32,
    breaths: f32,
    growl: f32,
    vibrato: f32,
    vibrato_hz: f32,
    drift: f32,
    mouth: Mouth,
    nasal: f32,
    harmonic: f32,
    consonants: f32,
    hissing: f32,
    // How far each thing that glides moves in a frame, or in `SLOW` frames.
    glide: f32,
    morph: f32,
    to_consonant: f32,
    to_harmonic: f32,
    levels: f32,
    swell: f32,
    attack: f32,
    release: f32,
    consonant_ends: f32,
    cut: f32,
    pan: f32,
}

impl Settings {
    fn new(params: &[f32], rate: f32) -> Self {
        let slow = |ms: f32| approach(ms, rate / SLOW as f32);
        let effort = params[EFFORT].clamp(0.0, 1.0);
        Self {
            rate,
            pitched: params[PLAYED].round() == PITCHED,
            root: params[ROOT].round(),
            step: params[STEP] * 0.001 * rate,
            effort,
            push: 0.05 + 0.95 * effort.sqrt(),
            breath: params[BREATH],
            breaths: params[BREATHS],
            growl: params[GROWL],
            vibrato: params[VIBRATO],
            vibrato_hz: params[VIBRATO_SPEED],
            drift: params[DRIFT],
            mouth: Mouth {
                size: params[SIZE],
                open: params[OPEN],
                front: params[FRONT],
                round: params[ROUND],
                overtone: params[OVERTONE],
                whistle: 0.0,
            },
            nasal: params[NASAL],
            harmonic: params[HARMONIC].round(),
            consonants: params[CONSONANTS],
            hissing: params[HISSING],
            glide: slow(params[GLIDE]),
            morph: slow(params[MORPH]),
            to_consonant: slow(params[MORPH].min(CONSONANT_MS)),
            to_harmonic: slow(HARMONIC_MS),
            levels: approach(LEVELS_MS, rate),
            swell: approach(SWELL_MS, rate),
            attack: approach(ATTACK_MS, rate),
            release: approach(params[RELEASE], rate),
            consonant_ends: approach(CONSONANT_ENDS_MS, rate),
            cut: approach(CUT_MS, rate),
            pan: approach(PAN_MS, rate),
        }
    }

    fn frames(&self, ms: f32) -> f32 {
        ms * 0.001 * self.rate
    }

    /// How loud the buzz is in a consonant. With the consonants turned down to nothing the
    /// voice goes on through them, and as they are turned up it soon gives way.
    fn voiced(&self, voiced: f32) -> f32 {
        voiced + (1.0 - voiced) * (1.0 - self.consonants).powi(2)
    }

    /// How loud the hiss of a sound is.
    fn hiss(&self, sound: &Speech) -> f32 {
        sound.hiss * self.consonants * if sound.ms >= HISS_FROM_MS { self.hissing } else { 1.0 }
    }
}

/// Where a voice is in a sound.
#[derive(Clone, Copy, PartialEq)]
enum Stage {
    /// The mouth is shut before a sound that is let out all at once, as "t" is. In a silence
    /// it is the quiet part before a breath in.
    Shut,
    Open,
    /// The second vowel of a vowel that is two in one.
    Second,
}

/// The buzz, the hiss, the breath and the nose: how loud each is.
type Levels = [f32; 4];
const HISS: usize = 1;
const AIR: usize = 2;
const SILENT: Levels = [0.0; 4];

/// One voice: it sings one line.
#[derive(Clone, Copy)]
pub(crate) struct Singer {
    c: Common,
    /// Which sound of its note it is singing, and how many frames of that are left.
    sound: usize,
    stage: Stage,
    left: f32,
    /// How many frames the second vowel of this vowel will take, or the breath in of this
    /// silence.
    second: f32,
    /// How many frames it has sung this part of the line for, and when on that clock the
    /// vowel of the note it is singing is due.
    clock: f64,
    due: f64,
    loud: f32,

    buzz: Buzz,
    mouth: [Resonance; RESONANCES],
    nose: Resonance,
    /// Two in a row, so that little of the noise is left outside its band.
    hiss: [Filter; 2],
    /// How far the level of the hiss moves in a frame, and that of the breath.
    hiss_moves: f32,
    air_moves: f32,
    /// Where the first three resonances are, and where they are moving to.
    formants: [f32; 3],
    to: [f32; 3],
    /// The mouth is moving from one vowel to another, which takes the morph time.
    morphing: bool,
    was_vowel: bool,
    levels: Levels,
    aims: Levels,
    /// Whether it has a pitch yet.
    tuned: bool,
    /// How far the wave of the buzz turns in a frame.
    turn: f32,
    harmonic: f32,
    sway: Sway,
    luck: u32,
    frame: u32,
}

impl Singer {
    fn free() -> Self {
        Self {
            c: Common::free(),
            sound: 0,
            stage: Stage::Open,
            left: 0.0,
            second: 0.0,
            clock: 0.0,
            due: 0.0,
            loud: 0.0,
            buzz: Buzz::default(),
            mouth: [Resonance::default(); RESONANCES],
            nose: Resonance::default(),
            hiss: [Filter::default(); 2],
            hiss_moves: 0.0,
            air_moves: 0.0,
            formants: [500.0, 1500.0, 2500.0],
            to: [500.0, 1500.0, 2500.0],
            morphing: false,
            was_vowel: false,
            levels: SILENT,
            aims: SILENT,
            tuned: false,
            turn: 0.0,
            harmonic: 8.0,
            sway: Sway::default(),
            luck: 1,
            frame: 0,
        }
    }

    /// A number from -1 to 1 that cannot be told from chance.
    fn noise(&mut self) -> f32 {
        self.luck ^= self.luck << 13;
        self.luck ^= self.luck >> 17;
        self.luck ^= self.luck << 5;
        self.luck as f32 / 2_147_483_648.0 - 1.0
    }

    /// Starts on the sound it has got to. Sets how long that lasts and what it is.
    fn enter(&mut self, words: Words, set: &Settings) {
        let Some(note) = words.note(self.c.at) else {
            self.c.ending = Ending::Cut;
            return;
        };
        let (all, vowel) = (sounds(note), note[sung::VOWEL] as usize);
        let next = words.note(self.c.at + 1).filter(|_| !self.c.only && self.c.at + 1 != words.before());
        let until_next =
            |steps: f64| self.due + steps * set.step as f64 - self.clock - set.frames(lead_in(next)) as f64;
        self.stage = Stage::Open;
        self.second = 0.0;
        (self.hiss_moves, self.air_moves) = (set.levels, set.levels);
        let Some(sound) = all.get(self.sound) else {
            // A silence: until the consonants that start the next note. A breath by itself is
            // as long as a breath is.
            self.aims = SILENT;
            self.left = match self.c.slot == A_BREATH {
                true => set.frames(BREATH_IN.ms),
                // A pause before the part in round brackets lasts until the key is let go.
                false if note[sung::STEPS] < 0.0 && self.c.key_down => f32::INFINITY,
                false => until_next(note[sung::STEPS].max(0.0)).max(0.0) as f32,
            };
            if note[sung::SOUNDS] == sung::BREATH && set.breaths > 0.0 {
                // The singer takes a breath at the end of it, for as long as there is time. A
                // vowel that came before ends with a little breath out, where that is over
                // before the breath in starts.
                self.second = set.frames(BREATH_IN.ms).min(self.left);
                (self.stage, self.left) = (Stage::Shut, self.left - self.second);
                let (level, ms) = BREATH_OUT;
                if self.was_vowel && self.left >= set.frames(ms) {
                    self.levels[AIR] = level * set.breaths;
                    self.air_moves = approach(ms, set.rate);
                }
            }
            self.was_vowel = false;
            return;
        };
        let sound = speech(*sound);
        let c = set.consonants;
        // A sound with no place of its own for the mouth is said with the mouth of the
        // sound after it: "h".
        let place =
            if sound.at[0] > 0.0 { Some(sound.at) } else { all.get(self.sound + 1).map(|next| speech(*next).at) };
        self.to = place.unwrap_or(self.to);
        if self.sound != vowel {
            let shut = sound.shut_ms > 0.0;
            self.stage = if shut { Stage::Shut } else { Stage::Open };
            self.left = set.frames(if shut { sound.shut_ms } else { sound.ms });
            (self.morphing, self.was_vowel) = (false, false);
            if shut {
                self.aims = [set.voiced(0.5 * sound.voiced), 0.0, 0.0, sound.nose];
            } else {
                self.aims = [set.voiced(sound.voiced), set.hiss(sound), sound.breath * c, sound.nose];
                self.hiss_at(sound, set);
                if sound.hiss > 0.0 {
                    self.hiss_moves = set.swell;
                }
            }
            return;
        }
        // The sound that is held for the length of the note.
        self.aims = [sound.voiced, set.hiss(sound), sound.breath * c, sound.nose];
        (self.morphing, self.was_vowel) = (self.was_vowel, true);
        self.sway.sung_for = 0.0;
        let second = if sound.then != sound.at { set.frames(SECOND_VOWEL_MS) } else { 0.0 };
        let steps = if self.c.only { sung::HELD } else { note[sung::STEPS] };
        let last = self.c.only || self.c.at + 1 >= words.len();
        if steps < 0.0 && self.c.key_down {
            (self.left, self.second) = (f32::INFINITY, second);
        } else if steps == 0.0 && last {
            // The last note of the part in round brackets dies away from its start.
            (self.left, self.c.ending) = (f32::INFINITY, Ending::Dying { fast: false });
        } else {
            // A note that was to be held, and the key is up already, is sung for a step.
            let steps = if steps < 0.0 { 1.0 } else { steps };
            let ends = set.frames(lasts(&all[vowel + 1..])) as f64;
            let whole = (until_next(steps) - ends).max(set.frames(SHORTEST_VOWEL_MS) as f64) as f32;
            self.second = second.min(whole / 2.0);
            self.left = whole - self.second;
        }
    }

    /// Puts the band of the hiss where a sound has it.
    fn hiss_at(&mut self, sound: &Speech, set: &Settings) {
        let resonance = (2.0 - 1.0 / sound.hiss_narrow) / 1.9;
        self.hiss.iter_mut().for_each(|filter| filter.set(sound.hiss_at, resonance, set.rate));
    }

    /// The sound it was on is over: moves to what comes after it.
    fn next(&mut self, words: Words, set: &Settings) {
        let Some(note) = words.note(self.c.at) else {
            self.c.ending = Ending::Cut;
            return;
        };
        let (all, vowel) = (sounds(note), note[sung::VOWEL] as usize);
        if all.is_empty() {
            if self.stage == Stage::Shut {
                // The quiet part of a silence is over. The breath in swells until the next
                // note.
                (self.stage, self.left, self.second) = (Stage::Open, self.second, 0.0);
                self.aims = [0.0, BREATH_IN.hiss * set.breaths, BREATH_IN.breath * set.breaths, 0.0];
                self.hiss_at(&BREATH_IN, set);
                self.to = BREATH_IN.at;
                self.air_moves = approach(4.6 * self.left / set.rate * 1000.0, set.rate);
                self.hiss_moves = self.air_moves;
                return;
            }
            // The hiss of a breath stops here: an "s" that starts the next note swells in from
            // nothing.
            (self.aims, self.levels[HISS]) = (SILENT, 0.0);
        }
        if let Some(sound) = all.get(self.sound).map(|sound| speech(*sound)) {
            if self.stage == Stage::Shut {
                // The mouth opens, and the sound is let out: a burst that is there at once and
                // dies away.
                let c = set.consonants;
                (self.stage, self.left) = (Stage::Open, set.frames(sound.ms));
                self.aims = [set.voiced(sound.voiced), 0.0, sound.breath * c, sound.nose];
                self.hiss_at(sound, set);
                self.levels[HISS] = set.hiss(sound);
                self.hiss_moves = approach(BURST_FADES * sound.ms, set.rate);
                return;
            }
            if self.stage == Stage::Open && self.sound == vowel && self.second > 0.0 {
                (self.stage, self.left, self.second) = (Stage::Second, self.second, 0.0);
                (self.to, self.morphing) = (sound.then, false);
                return;
            }
        }
        self.sound += 1;
        if self.sound < all.len() {
            return self.enter(words, set);
        }
        if self.c.only || self.c.at + 1 >= words.len() {
            // The line is over. A vowel dies away, and a consonant or a breath stops.
            let fast = self.c.short || all.is_empty() || vowel + 1 < all.len();
            (self.left, self.c.ending) = (f32::INFINITY, Ending::Dying { fast });
            return;
        }
        (self.c.at, self.sound) = (self.c.at + 1, 0);
        if self.c.at == words.before() {
            // What is sung once the key is let go comes as soon as its consonants allow.
            self.due = self.clock + set.frames(lead_in(words.note(self.c.at))) as f64;
        } else {
            let steps = note[sung::STEPS];
            self.due += (if steps < 0.0 { 1.0 } else { steps }) * set.step as f64;
        }
        self.enter(words, set);
    }

    /// The pitch the line has got to, as the number of a note: a slide is part of the way
    /// along.
    fn written(&self, words: Words, set: &Settings) -> f32 {
        self.c.written(words, self.clock - self.due, set.step, set.root, set.pitched)
    }

    /// Works out the pitch and moves the mouth: once in `SLOW` frames.
    fn slow(&mut self, words: Words, set: &Settings) {
        let aim = self.written(words, set);
        self.c.tune = if self.tuned { self.c.tune + (aim - self.c.tune) * set.glide } else { aim };
        self.tuned = true;

        let turned = SLOW as f32 / set.rate;
        let (wobble, drift) = self.sway.next(turned, set.rate, set.vibrato, set.vibrato_hz, set.drift);
        let semitones = self.c.tune - self.c.step as f32 + wobble + drift;
        let hz = self.c.hz * 2f32.powf(semitones / 12.0);
        self.turn = hz / set.rate;

        self.harmonic += (set.harmonic - self.harmonic) * set.to_harmonic;
        let moves = if self.morphing { set.morph } else { set.to_consonant };
        for (at, to) in self.formants.iter_mut().zip(self.to) {
            *at += (to - *at) * moves;
        }
        let mouth = Mouth { whistle: (self.harmonic * hz).min(0.4 * set.rate), ..set.mouth };
        for (resonance, (at, wide)) in self.mouth.iter_mut().zip(mouth.resonances(self.formants)) {
            resonance.set(at, wide, set.rate);
        }
        self.nose.set(270.0 * 2f32.powf((noot_dsp::voice::MAN - set.mouth.size) * 1.3), 120.0, set.rate);
    }

    /// Adds what it sings into the two sides.
    fn sing(&mut self, left: &mut [f32], right: &mut [f32], words: Words, set: &Settings) {
        let quieter = set.mouth.level() * LEVEL;
        for (l, r) in left.iter_mut().zip(right) {
            if self.c.let_go {
                (self.c.let_go, self.c.key_down) = (false, false);
                // The vowel that was held for the key ends here.
                if self.left == f32::INFINITY && self.c.ending == Ending::No {
                    self.left = 0.0;
                }
            }
            if self.left <= 0.0 && self.c.ending == Ending::No {
                self.next(words, set);
            }
            if self.frame.is_multiple_of(SLOW) {
                self.slow(words, set);
            }
            self.frame = self.frame.wrapping_add(1);
            (self.left, self.clock, self.sway.sung_for) = (self.left - 1.0, self.clock + 1.0, self.sway.sung_for + 1.0);

            let moves = [set.levels, self.hiss_moves, self.air_moves, set.levels];
            for ((level, aim), moves) in self.levels.iter_mut().zip(self.aims).zip(moves) {
                *level += (aim - *level) * moves;
            }
            let [voiced, hiss, breath, nose] = self.levels;
            let noise = self.noise();
            let buzz = self.buzz.next(self.turn, set.effort, set.growl) * set.push;
            let source = (buzz + noise * set.breath * BREATH_LEVEL) * voiced + noise * breath * H_LEVEL;
            let sung = self.mouth.iter_mut().fold(source, |x, resonance| resonance.next(x));
            let through_nose = (nose + set.nasal).min(1.0);
            let hum = self.nose.next(source) * HUM_LEVEL;
            let hissed = self.hiss.iter_mut().fold(noise, |x, filter| filter.next(x)[BAND]) * hiss * HISS_LEVEL;
            let voice = sung + (hum - sung) * through_nose + hissed;

            self.loud += match self.c.ending {
                Ending::No => (1.0 - self.loud) * set.attack,
                Ending::Dying { fast: false } => -self.loud * set.release,
                Ending::Dying { fast: true } => -self.loud * set.consonant_ends,
                Ending::Cut => -self.loud * set.cut,
            };
            let level = 1.0 + 0.15 * set.drift * (TAU * self.sway.drift[1]).sin();
            let out = voice * self.loud * self.c.velocity * level * quieter;
            let [to_left, to_right] = self.c.place.next(set.pan);
            *l += out * to_left;
            *r += out * to_right;
            if self.c.ending != Ending::No && self.loud < 0.0005 {
                self.c.started = 0;
                return;
            }
        }
    }
}

pub struct Vocal {
    rate: f32,
    choir: Choir<Singer>,
    gain: f32,
}

/// The settings for a breath that another module has this one make: the size of the throat
/// and how loud the breaths are are its own, and the rest is as this module starts with.
pub(crate) fn settings_for_a_breath(size: f32, breaths: f32, rate: f32) -> Settings {
    let mut params = [0.0; ABOUT_PARAMS.len()];
    for (value, param) in params.iter_mut().zip(Vocal::DESCRIPTOR.params.as_slice()) {
        *value = param.default;
    }
    (params[SIZE], params[BREATHS]) = (size, breaths);
    Settings::new(&params, rate)
}

impl Singer {
    /// A voice that takes one breath in, for the voice of another module: at its loudness
    /// and in its place between left and right.
    /// It takes `frames` frames at the most.
    pub(crate) fn of_a_breath(of: &Common, set: &Settings, frames: f32) -> Self {
        let c = Common { slot: A_BREATH, at: 0, only: false, short: false, let_go: false, ending: Ending::No, ..*of };
        let mut breath = Singer { c, luck: 0x9E37_79B9 ^ of.started.wrapping_mul(0x85EB_CA6B) | 1, ..Singer::free() };
        breath.enter(Words::Alone(&BREATH_ALONE), set);
        (breath.formants, breath.harmonic, breath.second) = (breath.to, set.harmonic, breath.second.min(frames));
        breath
    }

    pub(crate) fn cut(&mut self) {
        self.c.ending = Ending::Cut;
    }

    pub(crate) fn sings(&self) -> bool {
        self.c.started > 0
    }

    /// Adds its breath into the two sides.
    pub(crate) fn breathe(&mut self, left: &mut [f32], right: &mut [f32], set: &Settings) {
        self.sing(left, right, Words::Alone(&BREATH_ALONE), set);
    }
}

impl Sings for Singer {
    fn free() -> Self {
        Singer::free()
    }

    fn common(&self) -> &Common {
        &self.c
    }

    fn common_mut(&mut self) -> &mut Common {
        &mut self.c
    }
}

const ABOUT: &str = "Sings the words in its slots. The voice is worked out as it plays: a buzz at the pitch of the note, shaped by a model of the mouth. So the mouth can be moved while a note is held. A slot holds a \
line of words. Marks in square brackets give the letters before them a pitch and a length in steps: \
He[C4:3]llo[E4:1]. What is in round brackets at the end is sung when the key is let go: Ooh(Aah). Sounds can be \
written between slashes: /m ee - k oo/. A comma is a pause of one step in which the singer takes a breath, and \
a full stop is a silent one: ,[:3] makes it three steps long. A slot with no words sings \"ah\". A slot can \
also be sung one syllable for each note of its track, at the pitch of the note: then the pattern has the tune, \
and a comma is a syllable of its own, so that a note takes the breath.";

const ABOUT_PARAMS: [Str; 26] = [
    Str::new(
        "Pitched: a track of a pattern sings one slot, and the note says how far above or below the root note \
all of it is sung. Fixed: each slot has a key of its own, and is sung at the pitches written in it.",
    ),
    Str::new("Pitched, a note here sings a slot as it is written. A slot with no pitches is sung at the note played."),
    Str::new("Fixed, the key that sings slot 1. The other slots follow it, one key each."),
    Str::new("How long one step of the lengths in the slots lasts. In beats, it follows the tempo."),
    Str::new("The length of the throat. Small is a child, the middle a woman, large a man, larger still a giant."),
    Str::new("How hard the voice is pushed. Low is soft, the middle is plain, high is pressed, bright and buzzy."),
    Str::new("Air mixed into the buzz. With effort right down and breath right up it is a whisper."),
    Str::new("A second, rough voice an octave below the note, as in the deep style of throat singing."),
    Str::new("How far the pitch of a held note wobbles. It comes in a moment after the note starts."),
    Str::new("How fast the pitch wobbles."),
    Str::new("Small, slow, uneven changes of pitch and loudness. At nothing a held note is dead straight."),
    Str::new("How long the pitch takes to go from one note to the next in a line, and to a note that slides."),
    Str::new("The jaw. Towards shut, every vowel moves to \"ee\" and \"oo\". Towards open, to \"ah\"."),
    Str::new("The tongue. Towards the back, every vowel moves to \"oo\". Towards the front, to \"ee\"."),
    Str::new("The lips, from spread to rounded. Rounding makes the vowel darker."),
    Str::new("How much of the sound goes through the nose. All the way, it is a hum."),
    Str::new("How strongly the mouth picks out one overtone of the note as a whistle, as in throat singing."),
    Str::new("Which overtone is picked out. Moving this plays a tune of whistles over a note that stays."),
    Str::new("How long the mouth takes to move from one vowel to the next."),
    Str::new("How long the sound takes to die away when the key is let go."),
    Str::new("How strong the consonants are. At nothing only the vowels are left."),
    Str::new("How many notes can sing at once."),
    Str::new("How loud it is."),
    Str::new(
        "For a slot that is sung one syllable for each note. After its last syllable a track starts the line \
again, or it stops: it then sings nothing more until its pattern is at its top again.",
    ),
    Str::new(
        "How loud the breaths are that the singer takes: at a comma in a line, and where a pattern has the \
effect B. At nothing there are none.",
    ),
    Str::new("How loud the sounds that hiss are: s, z, sh, ch, j, f, v and th. Turn it down if they are too sharp."),
];

impl Module for Vocal {
    const DESCRIPTOR: Descriptor =
        Descriptor::new("noot.vocal", "VocalNoot").outputs(&[Port::stereo("out")]).params(&[
            Param::switch("slots", &PLAYEDS, 0),
            Param::new("root note", "note", 0.0, 127.0, 60.0),
            Param::new("first key", "note", 0.0, 127.0, 60.0),
            Param::new("step", "ms", 20.0, 2000.0, 125.0).exponential(),
            Param::new("size", "", 0.0, 1.0, 0.5),
            Param::new("effort", "", 0.0, 1.0, 0.5),
            Param::new("breath", "", 0.0, 1.0, 0.1),
            Param::new("growl", "", 0.0, 1.0, 0.0),
            Param::new("vibrato", "", 0.0, 1.0, 0.3),
            Param::new("vibrato rate", "Hz", 3.0, 9.0, 5.5),
            Param::new("drift", "", 0.0, 1.0, 0.3),
            Param::new("glide", "ms", 1.0, 1000.0, 60.0).exponential(),
            Param::new("open", "", 0.0, 1.0, 0.5),
            Param::new("front", "", 0.0, 1.0, 0.5),
            Param::new("round", "", 0.0, 1.0, 0.5),
            Param::new("nasal", "", 0.0, 1.0, 0.0),
            Param::new("overtone", "", 0.0, 1.0, 0.0),
            Param::new("harmonic", "", 4.0, 16.0, 8.0),
            Param::new("morph", "ms", 5.0, 2000.0, 80.0).exponential(),
            Param::new("release", "ms", 10.0, 5000.0, 300.0).exponential(),
            Param::new("consonants", "", 0.0, 1.0, 0.8),
            Param::new("voices", "", 1.0, VOICES as f32, 4.0),
            Param::new("volume", "dB", -60.0, 6.0, -6.0),
            Param::switch("after the last", &AFTERS, 0),
            Param::new("breaths", "", 0.0, 1.0, 0.5),
            Param::new("hiss", "", 0.0, 1.0, 0.5),
        ]);
    const HELP: Help = Help::new(ABOUT, &ABOUT_PARAMS);
    const LISTING: Listing = Listing::new(group::VOICE).effects(&EFFECTS);
    const PARTS: &'static [Part] = &[
        Part::text("slots and words", &[SLOTS as u32]),
        Part::group("slots and words", &[PLAYED as u32, AFTER as u32, ROOT as u32, FIRST_KEY as u32, STEP as u32]),
        // The vowels where they sit in the mouth: across is the tongue, up is the jaw.
        Part::pad(
            "mouth",
            &[FRONT as u32, OPEN as u32, 0, 92, 12, 7, 10, 14, 4, 42, 90, 3, 78, 72, 2, 80, 45, 5, 14, 52, 8, 46, 62],
        ),
        Part::group("mouth", &[OPEN as u32, FRONT as u32, ROUND as u32, NASAL as u32, MORPH as u32]),
        Part::overtones("overtones", &[HARMONIC as u32, OVERTONE as u32, ROOT as u32]),
        Part::group("overtones", &[OVERTONE as u32, HARMONIC as u32]),
        Part::group("voice", &[SIZE as u32, EFFORT as u32, BREATH as u32, GROWL as u32]),
        Part::group("pitch", &[VIBRATO as u32, VIBRATO_SPEED as u32, DRIFT as u32, GLIDE as u32]),
        Part::group("consonants and breaths", &[CONSONANTS as u32, HISSING as u32, BREATHS as u32]),
    ];
    const PRESETS: &'static [Preset] = &[
        Preset::new("Man", &[Set::new(SIZE, noot_dsp::voice::MAN), Set::new(VIBRATO, 0.25)]),
        Preset::new("Woman", &[Set::new(SIZE, 0.5)]),
        Preset::new("Child", &[Set::new(SIZE, 0.25), Set::new(VIBRATO, 0.1), Set::new(EFFORT, 0.6)]),
        Preset::new(
            "Whisper",
            &[Set::new(EFFORT, 0.0), Set::new(BREATH, 1.0), Set::new(VIBRATO, 0.0), Set::new(VOLUME, 0.0)],
        ),
        Preset::new(
            "Robot",
            &[Set::new(VIBRATO, 0.0), Set::new(DRIFT, 0.0), Set::new(MORPH, 10.0), Set::new(GLIDE, 1.0)],
        ),
        Preset::new(
            "Soft choir",
            &[
                Set::new(EFFORT, 0.25),
                Set::new(BREATH, 0.35),
                Set::new(MORPH, 250.0),
                Set::new(RELEASE, 900.0),
                Set::new(CONSONANTS, 0.4),
                Set::new(SINGERS, 8.0),
            ],
        ),
        Preset::new(
            "Whistled throat singing",
            &[
                Set::new(SIZE, noot_dsp::voice::MAN),
                Set::new(EFFORT, 0.9),
                Set::new(BREATH, 0.0),
                Set::new(VIBRATO, 0.0),
                Set::new(DRIFT, 0.15),
                Set::new(OVERTONE, 1.0),
                Set::new(OPEN, 0.3),
            ],
        ),
        Preset::new(
            "Deep throat singing",
            &[
                Set::new(SIZE, 0.85),
                Set::new(EFFORT, 0.8),
                Set::new(GROWL, 0.9),
                Set::new(VIBRATO, 0.0),
                Set::new(OVERTONE, 0.4),
            ],
        ),
        Preset::new(
            "Low drone",
            &[
                Set::new(SIZE, 0.8),
                Set::new(EFFORT, 0.6),
                Set::new(VIBRATO, 0.0),
                Set::new(DRIFT, 0.5),
                Set::new(NASAL, 0.3),
                Set::new(RELEASE, 1500.0),
            ],
        ),
    ];

    fn new() -> Self {
        Self { rate: 48_000.0, choir: Choir::new(), gain: 0.0 }
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.rate = sample_rate as f32;
    }

    fn process(&mut self, p: &mut Process) {
        let frames = p.frames;
        let (left, right) = p.outputs.port(0).split_at_mut(frames);
        left.fill(0.0);
        right.fill(0.0);
        let set = Settings::new(p.params, self.rate);
        let played = Played {
            fixed: p.params[PLAYED].round() == FIXED,
            root: p.params[ROOT].round(),
            first_key: p.params[FIRST_KEY].round() as i32,
            stops: p.params[AFTER].round() == STOP,
            voices: p.params[SINGERS].round() as usize,
            breaths: set.breaths > 0.0,
            with_no_words: &AH,
        };
        let mut from = 0;
        for e in p.events {
            let to = (e.offset as usize).min(frames);
            self.render(&mut left[from..to], &mut right[from..to], &p.text, &set);
            self.choir.event(e, &played, &p.text, |voice, words| {
                voice.luck = 0x9E37_79B9 ^ voice.c.started.wrapping_mul(0x85EB_CA6B) | 1;
                voice.enter(words, &set);
                voice.formants = voice.to;
                voice.harmonic = set.harmonic;
            });
            from = to;
        }
        self.render(&mut left[from..], &mut right[from..], &p.text, &set);

        let target = db_to_gain(p.params[VOLUME]);
        let glide = approach(20.0, self.rate);
        for (l, r) in left.iter_mut().zip(right) {
            self.gain += (target - self.gain) * glide;
            *l *= self.gain;
            *r *= self.gain;
        }
    }
}

impl Vocal {
    fn render(&mut self, left: &mut [f32], right: &mut [f32], text: &Text, set: &Settings) {
        for singer in self.choir.singers.iter_mut().filter(|singer| singer.c.started > 0) {
            singer.sing(left, right, Words::of(text, singer.c.slot, &AH), set);
        }
    }
}
