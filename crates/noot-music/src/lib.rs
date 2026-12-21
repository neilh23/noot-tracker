//! Scales, keys, chords and their names, numerals, and the two ways a note follows a chord:
//! shift and smart. Pure functions, for the normal tuning of 12 notes to the octave only.
//! A note in a tune is a step, and step 60 is middle C. One of the 12 notes, whatever its
//! octave, is a number from 0 (C) to 11 (B).

use noot_core::Step;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::cmp::Reverse;
use std::fmt;
use std::str::FromStr;

mod names;
pub use names::read_note;
use names::{letter_for, marks, on_letter};

pub const FAMILIES: [&str; 3] =
    ["The major scale and its modes", "The harmonic minor and its modes", "The melodic minor and its modes"];

/// The scale each family is made from. The others are the same notes, begun on another of them.
const PARENTS: [[u8; 7]; 3] = [[0, 2, 4, 5, 7, 9, 11], [0, 2, 3, 5, 7, 8, 11], [0, 2, 3, 5, 7, 9, 11]];

pub struct Scale {
    /// The name it is listed under: "Minor".
    pub name: &'static str,
    /// Its other names: "Aeolian".
    pub also: &'static [&'static str],
    /// Its name after a home note: "minor" in "A minor".
    pub in_key: &'static str,
    /// The short form, for small places: "min" in "A min".
    pub short: &'static str,
    /// Which of `FAMILIES` it is in.
    pub family: usize,
    /// Its seven notes, in semitones above the home note.
    pub notes: [u8; 7],
}

const fn scale(
    name: &'static str,
    also: &'static [&'static str],
    in_key: &'static str,
    short: &'static str,
    family: usize,
    from: usize,
) -> Scale {
    let parent = PARENTS[family];
    let mut notes = [0; 7];
    let mut i = 0;
    while i < 7 {
        notes[i] = (parent[(from + i) % 7] + 12 - parent[from]) % 12;
        i += 1;
    }
    Scale { name, also, in_key, short, family, notes }
}

/// Every scale that can be a key, family by family.
pub static SCALES: [Scale; 21] = [
    scale("Major", &["Ionian"], "major", "maj", 0, 0),
    scale("Dorian", &[], "Dorian", "dor", 0, 1),
    scale("Phrygian", &[], "Phrygian", "phr", 0, 2),
    scale("Lydian", &[], "Lydian", "lyd", 0, 3),
    scale("Mixolydian", &[], "Mixolydian", "mix", 0, 4),
    scale("Minor", &["Aeolian", "natural minor"], "minor", "min", 0, 5),
    scale("Locrian", &[], "Locrian", "loc", 0, 6),
    scale("Harmonic minor", &[], "harmonic minor", "harm min", 1, 0),
    scale("Locrian natural 6", &[], "Locrian natural 6", "loc nat6", 1, 1),
    scale("Ionian #5", &["Ionian augmented"], "Ionian #5", "ion #5", 1, 2),
    scale("Dorian #4", &["Ukrainian Dorian"], "Dorian #4", "dor #4", 1, 3),
    scale("Phrygian dominant", &[], "Phrygian dominant", "phr dom", 1, 4),
    scale("Lydian #2", &[], "Lydian #2", "lyd #2", 1, 5),
    scale("Altered diminished", &["Super Locrian bb7"], "altered diminished", "alt dim", 1, 6),
    scale("Melodic minor", &["jazz minor"], "melodic minor", "mel min", 2, 0),
    scale("Dorian b2", &[], "Dorian b2", "dor b2", 2, 1),
    scale("Lydian augmented", &[], "Lydian augmented", "lyd aug", 2, 2),
    scale("Lydian dominant", &["Overtone"], "Lydian dominant", "lyd dom", 2, 3),
    scale("Mixolydian b6", &["Aeolian dominant"], "Mixolydian b6", "mix b6", 2, 4),
    scale("Locrian #2", &[], "Locrian #2", "loc #2", 2, 5),
    scale("Altered", &["Super Locrian"], "altered", "alt", 2, 6),
];

impl Scale {
    fn names(&self) -> impl Iterator<Item = &'static str> {
        [self.name, self.in_key].into_iter().chain(self.also.iter().copied())
    }

    /// Whether every word of what was typed is in one of its names: "aeolian dom" finds
    /// Mixolydian b6.
    pub fn matches(&self, typed: &str) -> bool {
        let typed = typed.to_lowercase();
        self.names().any(|name| typed.split_whitespace().all(|word| name.to_lowercase().contains(word)))
    }
}

/// The scale with this name, or one of its other names.
pub fn scale_named(name: &str) -> Option<usize> {
    SCALES.iter().position(|scale| scale.names().any(|known| known.eq_ignore_ascii_case(name.trim())))
}

/// A home note and a scale: A minor, D Dorian.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Key {
    /// 0 for C up to 11 for B.
    pub home: u8,
    /// Which of `SCALES`.
    pub scale: usize,
}

impl Key {
    /// The key that is taken where a song has none.
    pub const C_MAJOR: Key = Key { home: 0, scale: 0 };

    pub fn scale(self) -> &'static Scale {
        &SCALES[self.scale]
    }

    /// Its seven notes, from the home note up.
    pub fn notes(self) -> [u8; 7] {
        self.scale().notes.map(|up| (self.home + up) % 12)
    }

    /// Which of its notes this is, counted from 0 for the home note, if it is one of them.
    pub fn degree(self, step: Step) -> Option<usize> {
        self.notes().iter().position(|note| *note as Step == step.rem_euclid(12))
    }

    pub fn holds(self, step: Step) -> bool {
        self.degree(step).is_some()
    }

    pub fn holds_chord(self, chord: Chord) -> bool {
        chord.notes().all(|(_, note)| self.holds(note as Step))
    }

    /// The same scale with its home note this many semitones higher.
    pub fn moved(self, semitones: i32) -> Key {
        Key { home: (self.home as i32 + semitones).rem_euclid(12) as u8, ..self }
    }

    /// The letter the home note is named on, counted from C: the one that gives the notes
    /// of the key the fewest sharps and flats, so the key of note 10 in minor is Bb minor.
    fn letter(self) -> usize {
        let notes = self.notes();
        letter_for(self.home, false, |letter| (0..7).map(|i| marks(letter + i, notes[i]).unsigned_abs()).sum())
    }

    /// Whether its notes are named with flats.
    fn flat(self) -> bool {
        let (letter, notes) = (self.letter(), self.notes());
        (0..7).any(|i| marks(letter + i, notes[i]) < 0)
    }

    /// The names of its notes, each on a letter of its own: "B", "C#", "D", "E", "F#", "G",
    /// "A" for B minor.
    pub fn note_names(self) -> [String; 7] {
        let (letter, notes) = (self.letter(), self.notes());
        std::array::from_fn(|i| on_letter(letter + i, notes[i]))
    }

    /// The name a note has in this key. One that is not in the key is named as a flat in a
    /// key with flats, and as a sharp in any other.
    pub fn note_name(self, step: Step) -> String {
        let note = step.rem_euclid(12) as u8;
        match self.degree(step) {
            Some(degree) => on_letter(self.letter() + degree, note),
            None => on_letter(letter_for(note, self.flat(), |_| 0), note),
        }
    }

    /// "A minor", "D Dorian".
    pub fn name(self) -> String {
        format!("{} {}", self.note_name(self.home as Step), self.scale().in_key)
    }

    /// "A min", "D dor".
    pub fn short_name(self) -> String {
        format!("{} {}", self.note_name(self.home as Step), self.scale().short)
    }

    /// The chord on each note of the key, made of every other note of the key from there up.
    pub fn chords(self) -> [Chord; 7] {
        let notes = self.notes();
        std::array::from_fn(|i| {
            let up = |skip: usize| (notes[(i + skip) % 7] + 12 - notes[i]) % 12;
            let kind = KINDS.iter().position(|kind| {
                kind.notes.len() == 3 && kind.note(Job::Third) == Some(up(2)) && kind.note(Job::Fifth) == Some(up(4))
            });
            Chord { root: notes[i], kind: kind.unwrap_or(0) as u8, bass: None }
        })
    }

    /// The chord as a numeral of the key: "ii°" for B diminished in A minor. Small letters
    /// for a chord with a minor third. A root that is not in the key is the flat of the
    /// note of the key above it ("bII"), or the sharp of the one below.
    pub fn numeral(self, chord: Chord) -> String {
        const NUMERALS: [&str; 7] = ["I", "II", "III", "IV", "V", "VI", "VII"];
        let root = chord.root as Step;
        let (mark, degree) = match (self.degree(root), self.degree(root + 1), self.degree(root - 1)) {
            (Some(degree), _, _) => ("", degree),
            (None, Some(above), _) => ("b", above),
            (None, None, below) => ("#", below.unwrap_or(0)),
        };
        let kind = chord.kind();
        let numeral = match kind.note(Job::Third) {
            Some(3) => NUMERALS[degree].to_lowercase(),
            _ => NUMERALS[degree].to_string(),
        };
        format!("{mark}{numeral}{}", kind.numeral)
    }
}

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&self.name())
    }
}

impl FromStr for Key {
    type Err = String;

    /// Reads "A minor", "Bb Dorian b2" or "E Phrygian dominant".
    fn from_str(text: &str) -> Result<Self, String> {
        let unknown = || format!("\"{text}\" is not a key");
        let (home, rest) = read_note(text.trim()).ok_or_else(unknown)?;
        Ok(Key { home, scale: scale_named(rest).ok_or_else(unknown)? })
    }
}

/// What a note does in a chord. A ninth, an eleventh and a thirteenth are the second, the
/// fourth and the sixth an octave up, and count as those.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Job {
    Root,
    Second,
    Third,
    Fourth,
    Fifth,
    Sixth,
    Seventh,
}

impl Job {
    pub fn name(self) -> &'static str {
        ["root", "second", "third", "fourth", "fifth", "sixth", "seventh"][self as usize]
    }
}

/// A kind of chord: what a minor seventh is, on whatever root.
pub struct Kind {
    /// What follows the root in the name of a chord: "m7" in "Am7".
    pub symbol: &'static str,
    /// The kind in words: "minor seventh".
    pub words: &'static str,
    /// Other ways to type it, in small letters with no spaces.
    also: &'static [&'static str],
    /// Its notes: the job of each, and how many semitones it is above the root.
    pub notes: &'static [(Job, u8)],
    /// What follows the numeral of such a chord: "7" in "ii7".
    numeral: &'static str,
}

impl Kind {
    /// How far above the root the note with this job is, if the chord has one.
    pub fn note(&self, job: Job) -> Option<u8> {
        self.notes.iter().find(|(has, _)| *has == job).map(|(_, up)| *up)
    }
}

use Job::*;

const fn kind(
    symbol: &'static str,
    words: &'static str,
    also: &'static [&'static str],
    notes: &'static [(Job, u8)],
    numeral: &'static str,
) -> Kind {
    Kind { symbol, words, also, notes, numeral }
}

const R: (Job, u8) = (Root, 0);
const FIFTH: (Job, u8) = (Fifth, 7);

/// Every kind of chord that can be typed.
pub static KINDS: [Kind; 21] = [
    kind("", "major triad", &["major", "maj"], &[R, (Third, 4), FIFTH], ""),
    kind("m", "minor triad", &["minor", "min", "-"], &[R, (Third, 3), FIFTH], ""),
    kind("dim", "diminished triad", &["diminished", "o", "°"], &[R, (Third, 3), (Fifth, 6)], "°"),
    kind("aug", "augmented triad", &["augmented", "+"], &[R, (Third, 4), (Fifth, 8)], "+"),
    kind("sus2", "suspended second", &["suspended2"], &[R, (Second, 2), FIFTH], "sus2"),
    kind("sus4", "suspended fourth", &["sus", "suspended4", "suspended"], &[R, (Fourth, 5), FIFTH], "sus4"),
    kind("5", "fifth", &["power"], &[R, FIFTH], "5"),
    kind("6", "major sixth", &["add6", "major6", "maj6"], &[R, (Third, 4), FIFTH, (Sixth, 9)], "6"),
    kind("m6", "minor sixth", &["minor6", "min6", "madd6", "-6"], &[R, (Third, 3), FIFTH, (Sixth, 9)], "6"),
    kind("7", "dominant seventh", &["dominant7", "dom7", "dominant"], &[R, (Third, 4), FIFTH, (Seventh, 10)], "7"),
    kind("maj7", "major seventh", &["major7"], &[R, (Third, 4), FIFTH, (Seventh, 11)], "maj7"),
    kind("m7", "minor seventh", &["minor7", "min7", "-7"], &[R, (Third, 3), FIFTH, (Seventh, 10)], "7"),
    kind("mmaj7", "minor major seventh", &["minormajor7", "minmaj7"], &[R, (Third, 3), FIFTH, (Seventh, 11)], "maj7"),
    kind("dim7", "diminished seventh", &["diminished7", "o7", "°7"], &[R, (Third, 3), (Fifth, 6), (Seventh, 9)], "°7"),
    kind(
        "m7b5",
        "half-diminished seventh",
        &["halfdiminished", "half-diminished", "halfdiminished7", "half-diminished7", "minor7b5", "min7b5"],
        &[R, (Third, 3), (Fifth, 6), (Seventh, 10)],
        "m7b5",
    ),
    kind("7sus4", "seventh with a suspended fourth", &["7sus"], &[R, (Fourth, 5), FIFTH, (Seventh, 10)], "7sus4"),
    kind("add9", "major triad with a ninth", &["add2", "majoradd9"], &[R, (Second, 2), (Third, 4), FIFTH], "add9"),
    kind("madd9", "minor triad with a ninth", &["madd2", "minoradd9"], &[R, (Second, 2), (Third, 3), FIFTH], "add9"),
    kind("9", "dominant ninth", &["dominant9", "dom9"], &[R, (Second, 2), (Third, 4), FIFTH, (Seventh, 10)], "9"),
    kind("maj9", "major ninth", &["major9"], &[R, (Second, 2), (Third, 4), FIFTH, (Seventh, 11)], "maj9"),
    kind("m9", "minor ninth", &["minor9", "min9", "-9"], &[R, (Second, 2), (Third, 3), FIFTH, (Seventh, 10)], "9"),
];

/// A chord: a root and a kind, as "Am7" is the minor seventh on A.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Chord {
    /// 0 for C up to 11 for B.
    pub root: u8,
    /// Which of `KINDS`.
    kind: u8,
    /// The lowest note, where it is not the root: the B of "G/B".
    pub bass: Option<u8>,
}

impl Chord {
    /// The major or the minor triad on a root.
    pub fn triad(root: u8, minor: bool) -> Chord {
        Chord { root: root % 12, kind: minor as u8, bass: None }
    }

    pub fn kind(&self) -> &'static Kind {
        &KINDS[self.kind as usize]
    }

    /// Its notes from the root up: the job of each, and the note.
    pub fn notes(&self) -> impl Iterator<Item = (Job, u8)> + use<> {
        let root = self.root;
        self.kind().notes.iter().map(move |(job, up)| (*job, (root + up) % 12))
    }

    /// What a note does in the chord, if it is one of its notes.
    pub fn job_of(&self, step: Step) -> Option<Job> {
        self.notes().find(|(_, note)| *note as Step == step.rem_euclid(12)).map(|(job, _)| job)
    }

    /// The same kind of chord with its root this many semitones higher.
    pub fn moved(self, semitones: i32) -> Chord {
        let up = |note: u8| (note as i32 + semitones).rem_euclid(12) as u8;
        Chord { root: up(self.root), bass: self.bass.map(up), ..self }
    }

    /// The letter the root is named on, counted from C. In a key that has the root, the
    /// letter it has there. Otherwise the one that gives the notes of the chord the fewest
    /// sharps and flats: Db major, but C# minor.
    fn letter(&self, key: Option<Key>) -> usize {
        if let Some(key) = key
            && let Some(degree) = key.degree(self.root as Step)
        {
            return key.letter() + degree;
        }
        let cost =
            |letter: usize| self.notes().map(|(job, note)| marks(letter + job as usize, note).unsigned_abs()).sum();
        letter_for(self.root, key.is_some_and(Key::flat), cost)
    }

    /// The names of its notes from the root up, each on the letter its job gives it:
    /// "F", "Ab", "C", "Eb" for F minor seventh.
    pub fn note_names(&self, key: Option<Key>) -> Vec<String> {
        let letter = self.letter(key);
        self.notes().map(|(job, note)| on_letter(letter + job as usize, note)).collect()
    }

    /// Its name as it is written in a key, or with no key: "Am7", "G/B".
    pub fn name(&self, key: Option<Key>) -> String {
        let letter = self.letter(key);
        let root = on_letter(letter, self.root);
        let bass = self.bass.map(|bass| match self.job_of(bass as Step) {
            Some(job) => on_letter(letter + job as usize, bass),
            None => on_letter(letter_for(bass, root.ends_with('b'), |_| 0), bass),
        });
        let bass = bass.map(|bass| format!("/{bass}")).unwrap_or_default();
        format!("{root}{}{bass}", self.kind().symbol)
    }

    /// The chord in words: "F major triad".
    pub fn words(&self, key: Option<Key>) -> String {
        format!("{} {}", on_letter(self.letter(key), self.root), self.kind().words)
    }
}

impl fmt::Display for Chord {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&self.name(None))
    }
}

impl FromStr for Chord {
    type Err = String;

    /// Reads a chord as it is typed: "E major", "C minor 7", "Cm7", "F add6", "G/B".
    fn from_str(text: &str) -> Result<Self, String> {
        let unknown = || format!("\"{text}\" is not a chord");
        let (root, rest) = read_note(text.trim()).ok_or_else(unknown)?;
        let (rest, bass) = match rest.rsplit_once('/') {
            Some((rest, bass)) => match read_note(bass.trim()) {
                Some((bass, "")) => (rest, Some(bass).filter(|bass| *bass != root)),
                _ => return Err(unknown()),
            },
            None => (rest, None),
        };
        // A capital M alone is major: "CM7". Any other is told by its letters.
        let rest = rest.trim();
        let major = rest.starts_with('M') && !rest[1..].starts_with(|next: char| next.is_ascii_alphabetic());
        let typed = if major { format!("maj{}", &rest[1..]) } else { rest.to_lowercase() };
        let typed = typed.replace(' ', "").replace("triad", "");
        let typed = typed.replace("seventh", "7").replace("sixth", "6").replace("ninth", "9");
        let kind = KINDS.iter().position(|kind| kind.symbol == typed || kind.also.contains(&typed.as_str()));
        Ok(Chord { root, kind: kind.ok_or_else(unknown)? as u8, bass })
    }
}

impl Serialize for Chord {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        to.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Chord {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        String::deserialize(from)?.parse().map_err(serde::de::Error::custom)
    }
}

impl Serialize for Key {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        to.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Key {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        String::deserialize(from)?.parse().map_err(serde::de::Error::custom)
    }
}

/// The key whose notes are used for a chord: the key in force if it holds the chord. If it
/// does not, the key with the same home note that holds the chord and has the most notes of
/// the key in force: A harmonic minor for E major in A minor. Where no scale on that home
/// note holds the chord, the best on any home note.
pub fn fit(chord: Chord, key: Key) -> Key {
    if key.holds_chord(chord) {
        return key;
    }
    let on =
        |home: u8| (0..SCALES.len()).map(move |scale| Key { home, scale }).filter(move |key| key.holds_chord(chord));
    // The first of those that share the most notes with the key in force.
    let shared = |other: &Key| Reverse(other.notes().iter().filter(|note| key.holds(**note as Step)).count());
    let anywhere = || (0..12).flat_map(|up| on((key.home + up) % 12)).min_by_key(|other| shared(other));
    on(key.home).min_by_key(|other| shared(other)).or_else(anywhere).unwrap_or(key)
}

/// How far a pattern that follows chords by shift is moved, in semitones: the way from the
/// root of the chord it was written against to the root of the chord it is heard under,
/// whichever way round is shorter. Half an octave is up.
pub fn shift(from: Chord, to: Chord) -> i32 {
    nearest(to.root as i32 - from.root as i32)
}

/// The same distance in semitones, less whole octaves: from 5 down to 6 up.
fn nearest(semitones: i32) -> i32 {
    (semitones + 5).rem_euclid(12) - 5
}

/// How the notes of a pattern that follows chords the smart way are changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Smart {
    /// The chord the pattern was written against, and the key in force there.
    pub from: Chord,
    pub from_key: Key,
    /// The chord the note is heard under, and the key in force there.
    pub to: Chord,
    pub to_key: Key,
    /// Each note is put in the octave nearest to where it was written. Without it a note
    /// goes the way the root goes.
    pub close: bool,
}

impl Smart {
    /// The note that is heard for a note as it was written.
    ///
    /// A note of the chord the pattern was written against keeps its job: the third is the
    /// third of the new chord. If the new chord has no note with that job, it is the note
    /// of the new chord nearest to where the job would be.
    ///
    /// Any other note keeps its distance, in notes of the key, from the note of the chord
    /// just below it. The distance is counted in the key the pattern was written in and
    /// gone up again in the key in force where it is heard. Under a chord that is outside
    /// its key, the key that `fit` gives is used.
    pub fn heard(&self, step: Step) -> Step {
        match self.from.job_of(step) {
            Some(job) => self.chord_note(step, job),
            None => {
                let (from_key, to_key) = (fit(self.from, self.from_key), fit(self.to, self.to_key));
                // There is always one: the root is no more than an octave below.
                let below = (1..12).map(|down| step - down).find(|below| self.from.job_of(*below).is_some());
                let below = below.unwrap_or(step);
                let in_key: Vec<Step> = (below + 1..=step).filter(|between| from_key.holds(*between)).collect();
                // What is left over above the last note of the key, for a note outside it.
                let over = step - in_key.last().copied().unwrap_or(below);
                let mut heard = self.heard(below);
                for _ in 0..in_key.len() {
                    heard = (heard + 1..=heard + 12).find(|above| to_key.holds(*above)).unwrap_or(heard);
                }
                heard + over
            }
        }
    }

    fn chord_note(&self, step: Step, job: Job) -> Step {
        let above = |chord: Chord, note: u8| (note + 12 - chord.root) % 12;
        let was = self.from.kind().note(job).unwrap_or(0);
        let now = self.to.kind().note(job).unwrap_or_else(|| {
            // The nearest note of the new chord, and of two as near the lower.
            let away = |up: &u8| (nearest(*up as i32 - was as i32).abs(), nearest(*up as i32 - was as i32));
            self.to.notes().map(|(_, note)| above(self.to, note)).min_by_key(away).unwrap_or(0)
        });
        let moved = step + shift(self.from, self.to) + nearest(now as i32 - was as i32);
        if self.close { step + nearest(moved - step) } else { moved }
    }
}
