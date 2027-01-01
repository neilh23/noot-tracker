//! What VocalNoot and UtaNoot share: the voices of a module that sings the lines in its
//! slots, and what the notes and the effects of a pattern do to them. How a voice makes its
//! sound is its own.

use noot_dsp::Place;
use noot_module_api::*;
use std::f32::consts::TAU;

/// How many lines of words a module holds.
pub const SLOTS: usize = 16;
/// The most notes it sings at once.
pub const VOICES: usize = 8;

/// The effect of a note that slides to it: the voice that is singing carries on with what
/// it holds, and glides to the pitch of the note.
pub const SLIDE: char = effect::SLIDE;
/// The effect of a note that goes to a syllable, in a slot that is sung one syllable for
/// each note: the number of the syllable, from 1.
pub const SYLLABLE: char = 'Y';
/// The effect that has a track sing another slot from its row on.
pub const WORDS: char = sung::WORDS;
/// The effect of a row in which the singer takes a breath.
pub const BREATHE: char = 'B';
/// What the effects do, as the program lists them.
pub(crate) const EFFECTS: [Effect; 4] = [
    effect::shared(SLIDE, "Glides to this note. The sound that is held carries on, and the slot does not start again"),
    Effect::new(
        SYLLABLE,
        "Syllable",
        "Where each note sings one syllable of the slot: this note sings the syllable with this number, and \
the notes after it carry on from there. 01 is the first",
    ),
    Effect::new(
        WORDS,
        "Words",
        "From here on the track sings the slot with this number, from its first word: 03 is slot 3, and 0A is \
slot 10. It holds to the end of the pattern or the next W, and needs no note in its row. 00 is the track's own slot",
    ),
    Effect::new(
        BREATHE,
        "Breath",
        "The singer takes a breath here, in a row with no note. What the track was singing ends as it does \
at a new note, and no syllable is used up. It is as loud as the breaths are set",
    ),
];
/// The slot of a voice that sings no slot: it takes the breath of that effect.
pub(crate) const A_BREATH: usize = SLOTS;
/// How many tracks keep a place of their own in the words. The notes that are played by
/// hand share one more.
const TRACKS: usize = 64;

/// The wobble of the pitch comes in this long after a vowel starts, over this long.
const VIBRATO_AFTER_MS: f32 = 250.0;
const VIBRATO_IN_MS: f32 = 300.0;
/// How far the pitch wobbles at the most, and how far it drifts, in semitones.
const VIBRATO_SEMITONES: f32 = 0.8;
const DRIFT_SEMITONES: f32 = 0.3;

/// What a voice sings in place of a slot: a silence in which it takes a breath.
pub(crate) const BREATH_ALONE: [f64; sung::FIELDS] = {
    let mut note = [0.0; sung::FIELDS];
    note[sung::FROM] = sung::AT_THE_ROOT;
    note[sung::TO] = sung::AT_THE_ROOT;
    note[sung::SOUNDS] = sung::BREATH;
    note
};

/// What a voice sings: the line of a slot, or one note by itself.
#[derive(Clone, Copy)]
pub(crate) enum Words<'a> {
    Line(Line<'a>),
    Alone(&'static [f64; sung::FIELDS]),
}

impl Words<'_> {
    /// The line of a slot, or what a slot with no words sings.
    pub fn of<'a>(text: &'a Text, slot: usize, with_no_words: &'static [f64; sung::FIELDS]) -> Words<'a> {
        if slot == A_BREATH {
            return Words::Alone(&BREATH_ALONE);
        }
        text.slot(slot).filter(|line| !line.is_empty()).map_or(Words::Alone(with_no_words), Words::Line)
    }

    pub fn len(&self) -> usize {
        match self {
            Words::Line(line) => line.len(),
            Words::Alone(_) => 1,
        }
    }

    pub fn before(&self) -> usize {
        match self {
            Words::Line(line) => line.before,
            Words::Alone(_) => 1,
        }
    }

    pub fn note(&self, n: usize) -> Option<&[f64]> {
        match self {
            Words::Line(line) => line.note(n),
            Words::Alone(note) => (n == 0).then_some(&note[..]),
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Ending {
    No,
    /// The line is over, or its last note dies away. `fast` after a consonant.
    Dying {
        fast: bool,
    },
    Cut,
}

/// What every voice has, whatever makes its sound.
#[derive(Clone, Copy)]
pub(crate) struct Common {
    /// When it started, counted in notes. 0 for a voice that is free.
    pub started: u32,
    pub note: u32,
    pub slot: usize,
    /// The key that is played: its number and its pitch in Hz.
    pub step: i32,
    pub hz: f32,
    pub velocity: f32,
    pub place: Place,
    pub key_down: bool,
    /// A note off came. It is acted on at the next frame, unless a note that slides takes
    /// the voice on first.
    pub let_go: bool,
    /// It sings one note of the line, at the pitch of the key, for as long as the key is
    /// held: a slot that is sung one syllable for each note.
    pub only: bool,
    /// The next note of its track has come: what is left of its syllable is let out, and
    /// then it stops at once.
    pub short: bool,
    /// Which note of the line it is singing.
    pub at: usize,
    pub ending: Ending,
    /// The pitch it sings now, as the number of a note.
    pub tune: f32,
}

impl Common {
    pub fn free() -> Self {
        Self {
            started: 0,
            note: 0,
            slot: 0,
            step: 0,
            hz: 0.0,
            velocity: 1.0,
            place: Place::default(),
            key_down: false,
            let_go: false,
            only: false,
            short: false,
            at: 0,
            ending: Ending::No,
            tune: 0.0,
        }
    }
}

impl Common {
    /// The pitch the line has got to, as the number of a note: a slide is part of the way
    /// along. `since` is how many frames ago the vowel of its note was due, and `step` is how
    /// many frames a step of the line lasts.
    pub fn written(&self, words: Words, since: f64, step: f32, root: f32, pitched: bool) -> f32 {
        if self.only {
            return self.step as f32;
        }
        let Some(note) = words.note(self.at) else { return self.tune };
        let (from, to, steps) = (note[sung::FROM], note[sung::TO], note[sung::STEPS]);
        let lasts = (if steps > 0.0 { steps } else { 1.0 }) * step as f64;
        let along = (since / lasts).clamp(0.0, 1.0);
        let written = if from < 0.0 { root } else { (from + (to - from) * along) as f32 };
        // Pitched, a key at the root note sings the line as it is written, and any other
        // key moves all of it. Fixed, the key only says which line.
        if pitched { self.step as f32 + written - root } else { written }
    }
}

/// The wobble of the pitch of a held note, and its slow drift.
#[derive(Clone, Copy, Default)]
pub(crate) struct Sway {
    /// How many frames the vowel has been sung for.
    pub sung_for: f32,
    /// Where the wobble and the two slow waves of the drift are in their turns.
    wobble: f32,
    pub drift: [f32; 2],
}

impl Sway {
    /// How far the wobble and the drift move the pitch now, in semitones. `turned` is how
    /// many seconds have gone by since it was last asked.
    pub fn next(&mut self, turned: f32, rate: f32, vibrato: f32, vibrato_hz: f32, drift: f32) -> (f32, f32) {
        let since = self.sung_for / rate * 1000.0;
        let wobble = vibrato * VIBRATO_SEMITONES * ((since - VIBRATO_AFTER_MS) / VIBRATO_IN_MS).clamp(0.0, 1.0);
        self.wobble = (self.wobble + vibrato_hz * turned).fract();
        // Two slow waves that never line up, so that a held note is not dead straight.
        self.drift = [(self.drift[0] + 0.71 * turned).fract(), (self.drift[1] + 1.93 * turned).fract()];
        let wave = |turn: f32| (TAU * turn).sin();
        let drift = drift * (0.6 * wave(self.drift[0]) + 0.4 * wave(self.drift[1]));
        (wobble * wave(self.wobble), DRIFT_SEMITONES * drift)
    }
}

/// A voice of a choir.
pub(crate) trait Sings: Copy {
    fn free() -> Self;
    fn common(&self) -> &Common;
    fn common_mut(&mut self) -> &mut Common;
}

/// What the settings of a module say about how it is played.
pub(crate) struct Played {
    /// Each slot has a key of its own.
    pub fixed: bool,
    pub root: f32,
    pub first_key: i32,
    /// After the last syllable of a slot that is sung one syllable for each note, a track stops.
    pub stops: bool,
    /// How many notes can sing at once.
    pub voices: usize,
    /// Breaths are taken.
    pub breaths: bool,
    /// What a slot with no words sings.
    pub with_no_words: &'static [f64; sung::FIELDS],
}

pub(crate) struct Choir<V> {
    pub singers: [V; VOICES],
    notes: u32,
    /// The slot that the note on to come sings and whether it sings one syllable of it, as
    /// it was told just before it, and the same of the last note, for a note that is not told.
    slot: Option<(usize, bool)>,
    last_slot: (usize, bool),
    /// The note on to come slides.
    slides: bool,
    /// The syllable that the note on to come goes to, counted from 1.
    goes_to: Option<usize>,
    /// For each track, which syllable its next note sings in a slot that is sung one
    /// syllable for each note. The last place is that of the notes played by hand.
    places: [u16; TRACKS + 1],
}

impl<V: Sings> Choir<V> {
    pub fn new() -> Self {
        Self {
            singers: [V::free(); VOICES],
            notes: 0,
            slot: None,
            last_slot: (0, false),
            slides: false,
            goes_to: None,
            places: [0; TRACKS + 1],
        }
    }

    /// Acts on an event. `begin` starts a voice on what it was given to sing.
    pub fn event(&mut self, e: &Event, played: &Played, text: &Text, begin: impl FnOnce(&mut V, Words)) {
        let singing = |singer: &&mut V| singer.common().started > 0 && singer.common().ending != Ending::Cut;
        match e.kind {
            NOTE_SLOT => self.slot = Some(((e.step.max(0) as usize).min(SLOTS - 1), e.velocity == 1.0)),
            NOTE_EFFECT if e.step == SLIDE as i32 => self.slides = true,
            NOTE_EFFECT if e.step == SYLLABLE as i32 => self.goes_to = Some(e.velocity as usize),
            // The slot comes with each note. The words of it start from the first.
            NOTE_EFFECT | ROW_EFFECT if e.step == WORDS as i32 => self.places[(e.note as usize).min(TRACKS)] = 0,
            // A breath in a row with a note would be cut off by the note as it started.
            ROW_EFFECT if e.step == BREATHE as i32 && played.breaths => {
                self.ends_what_its_track_sings(e.note, |singer| singer.only);
                let mut breath = V::free();
                *breath.common_mut() = Common {
                    note: e.note,
                    slot: A_BREATH,
                    step: played.root as i32,
                    hz: 440.0 * noot_dsp::semitones(played.root - 69.0),
                    ..Common::free()
                };
                self.start(breath, played, text, begin);
            }
            // The tracks of a pattern start their words again at its top, and so does
            // everything when the song starts or jumps.
            PATTERN_TOP => self.places[..TRACKS].fill(0),
            SONG_AT => self.places.fill(0),
            NOTE_ON => {
                let (slides, told) = (std::mem::take(&mut self.slides), self.slot.take());
                let goes_to = self.goes_to.take();
                // A voice that is dying away has no line left to carry on with.
                let mine = |singer: &&mut V| {
                    let singer = singer.common();
                    singer.started > 0
                        && singer.ending == Ending::No
                        && singer.note == e.note
                        && singer.slot != A_BREATH
                };
                // Of two voices of a track, the one that started last is the one that sings on.
                // A breath is not sung on.
                let newest = self.singers.iter_mut().filter(mine).max_by_key(|singer| singer.common().started);
                if let Some(singer) = newest.filter(|_| slides) {
                    // It carries on with what it holds. The pitch it has now is kept, as a
                    // distance from the new key, and glides from there.
                    let singer = singer.common_mut();
                    let now = singer.hz * noot_dsp::semitones(singer.tune - singer.step as f32);
                    (singer.step, singer.hz) = (e.step, e.pitch as f32);
                    singer.tune = e.step as f32 + 12.0 * (now / singer.hz).log2();
                    (singer.let_go, singer.key_down, singer.velocity) = (false, true, e.velocity);
                    return;
                }
                let track = (e.note as usize).min(TRACKS);
                // A key that is played by hand where a note of a pattern slides takes up the
                // line where that note does. A note of a pattern starts its line, and so does one
                // that came along a note link, which is told no slot.
                let takes_up = goes_to.filter(|_| track == TRACKS && told.is_some());
                let (slot, by_note) = if played.fixed && takes_up.is_none() {
                    let key = e.step - played.first_key;
                    if !(0..SLOTS as i32).contains(&key) {
                        return;
                    }
                    (key as usize, false)
                } else {
                    let (slot, by_note) = told.unwrap_or(self.last_slot);
                    (slot, by_note && !played.fixed)
                };
                self.last_slot = (slot, by_note);
                let words = Words::of(text, slot, played.with_no_words);
                // The syllables are the notes of the line that are not silences. Where each note
                // sings one, a breath is a syllable as well, if breaths are taken at all.
                let a_breath = |n: usize| words.note(n).is_some_and(|note| note[sung::SOUNDS] == sung::BREATH);
                let breaths = by_note && played.breaths;
                let sounds = |n: &usize| {
                    words.note(*n).is_some_and(|note| note[sung::SOUNDS] > 0.0) || (breaths && a_breath(*n))
                };
                let syllable = |place: usize| (0..words.len()).filter(sounds).nth(place).unwrap_or(0);
                let mut at = takes_up.map_or(0, |number| syllable(number.saturating_sub(1)));
                if by_note {
                    let syllables = (0..words.len()).filter(sounds).count();
                    let mut place = goes_to.map_or(self.places[track] as usize, |number| number.saturating_sub(1));
                    // After the last syllable a track stops, if the switch says so. The notes
                    // that are played by hand always start again.
                    let stops = played.stops && track < TRACKS;
                    if syllables == 0 || (place >= syllables && stops) {
                        return;
                    }
                    place %= syllables;
                    self.places[track] = place as u16 + 1;
                    at = syllable(place);
                }
                self.ends_what_its_track_sings(e.note, |_| by_note);
                // A note whose syllable is a breath takes the breath that the effect B takes.
                let (slot, at) = if breaths && a_breath(at) { (A_BREATH, 0) } else { (slot, at) };
                let mut singer = V::free();
                *singer.common_mut() = Common {
                    note: e.note,
                    slot,
                    step: e.step,
                    hz: e.pitch as f32,
                    velocity: e.velocity,
                    key_down: true,
                    only: by_note,
                    at,
                    ..Common::free()
                };
                self.start(singer, played, text, begin);
            }
            NOTE_OFF => {
                let held = |s: &&mut Common| s.started > 0 && s.key_down && s.note == e.note;
                self.singers.iter_mut().map(V::common_mut).filter(held).for_each(|s| s.let_go = true);
            }
            NOTE_CUT => {
                let all = self.singers.iter_mut().map(V::common_mut);
                all.filter(|s| s.note == e.note).for_each(|s| s.ending = Ending::Cut)
            }
            // A line can sing on by itself, so letting every key go would not stop it.
            ALL_NOTES_OFF => {
                self.singers.iter_mut().for_each(|singer| singer.common_mut().ending = Ending::Cut);
                self.places.fill(0);
            }
            NOTE_VOLUME => {
                let mine = self.singers.iter_mut().filter(|s| singing(s) && s.common().note == e.note);
                mine.for_each(|s| s.common_mut().velocity = e.velocity)
            }
            NOTE_PAN => {
                let mine = self.singers.iter_mut().filter(|s| singing(s) && s.common().note == e.note);
                mine.for_each(|s| s.common_mut().place.move_to(e.velocity))
            }
            _ => {}
        }
    }

    /// A new note in a track stops what the track was singing, and so does a breath. Where each
    /// note sings a syllable, the consonants that end the last one are let out first: `gently`
    /// says for which voices. A breath has none.
    fn ends_what_its_track_sings(&mut self, track: u32, gently: impl Fn(&Common) -> bool) {
        let mine = |singer: &&mut Common| singer.started > 0 && singer.ending != Ending::Cut && singer.note == track;
        for singer in self.singers.iter_mut().map(V::common_mut).filter(mine) {
            if gently(singer) && singer.slot != A_BREATH && singer.ending == Ending::No {
                (singer.let_go, singer.short) = (true, true);
            } else {
                singer.ending = Ending::Cut;
            }
        }
    }

    /// Gives what is to be sung to a free voice, or else to the one that has been singing longest.
    fn start(&mut self, mut singer: V, played: &Played, text: &Text, begin: impl FnOnce(&mut V, Words)) {
        self.notes += 1;
        let most = played.voices.clamp(1, VOICES);
        let busy = self.singers.iter().filter(|singer| singer.common().started > 0).count();
        let free = |singer: &&mut V| (singer.common().started == 0) == (busy < most);
        let voice = self.singers.iter_mut().filter(free).min_by_key(|singer| singer.common().started).unwrap();
        singer.common_mut().started = self.notes;
        *voice = singer;
        begin(voice, Words::of(text, voice.common().slot, played.with_no_words));
    }
}
