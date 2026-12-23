//! Reads a line of words as it will be sung: the words as sounds, the sounds in syllables,
//! and the marks of the line as pitches and lengths. It is a pure function of the text and
//! of the words that were put right, and it is run when one of them changes: never while
//! sound is made.

pub mod bank;
mod japanese;
mod rules;

pub use japanese::nearest as nearest_japanese;

use noot_module_api::sung::{self, NAMES, VOWELS};
use std::collections::BTreeMap;

/// A sound of speech: its place in `NAMES`.
pub type Sound = u8;

/// The English words and how they are said. `data/make.py` says how it was made, and
/// `data/LICENSE` is the notice of the dictionary it was made from.
const DICTIONARY: &[u8] = include_bytes!("../data/dictionary.txt");

/// Sounds that are sung without words, which the dictionary does not have.
const SUNG: [(&str, &str); 3] = [("aah", "ah"), ("oo", "oo"), ("woah", "w oh")];

/// What is shown for a breath where the syllables of a line are shown.
pub const BREATH: &str = "(breath)";

/// The language of the words of a line that is sung with a voice bank: what its Latin
/// letters are read as. Kana is Japanese whatever this says.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Language {
    /// The language of the bank.
    #[default]
    OfTheBank,
    English,
    Japanese,
}

impl Language {
    /// By the place of the switch of a module that says it: 0, 1 or 2.
    pub fn of(switch: f32) -> Self {
        match switch.round() as i32 {
            1 => Self::English,
            2 => Self::Japanese,
            _ => Self::OfTheBank,
        }
    }
}

/// One note of a line: a syllable, or a silence.
#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    /// Its sounds in order. A silence has none.
    pub sounds: Vec<Sound>,
    /// Which of the sounds is held for the length of the note: the vowel.
    pub vowel: usize,
    /// How long it lasts, in steps. `None` for the note that is held for as long as the key
    /// is.
    pub steps: Option<f32>,
    /// The pitch it starts at and the pitch it ends at, as the numbers of notes: C4 is 60.
    /// `None` where the line gave no pitch yet: it is sung at the root note.
    pub pitch: Option<(f32, f32)>,
    /// The letters it was written with.
    pub letters: String,
    /// Which of the words of the line it is part of. A silence is part of none.
    pub word: Option<usize>,
    /// It is a silence in which the singer takes a breath: it was written as a comma.
    pub breath: bool,
}

/// A word of a line, and what was made of it.
#[derive(Clone, Debug, PartialEq)]
pub struct Word {
    pub letters: String,
    pub syllables: Vec<Vec<Sound>>,
    /// The dictionary did not have it, so it was read by the spelling rules, which can guess
    /// wrong.
    pub by_rule: bool,
}

/// A line as it will be sung.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reading {
    pub notes: Vec<Note>,
    /// How many of the notes are sung before the key is let go. The rest are the part in
    /// round brackets.
    pub before: usize,
    pub words: Vec<Word>,
}

impl Reading {
    /// How many steps the line lasts before the note that is held, and whether one is held.
    pub fn length(&self) -> (f32, bool) {
        let before = &self.notes[..self.before];
        (before.iter().filter_map(|note| note.steps).sum(), before.last().is_some_and(|note| note.steps.is_none()))
    }

    /// The notes as numbers, for the module that sings them: `sung::FIELDS` for each.
    pub fn numbers(&self) -> Vec<f64> {
        self.numbers_of(|n| (self.notes[n].sounds.iter().map(|sound| *sound as f64).collect(), self.notes[n].vowel))
    }

    /// The notes as numbers, where something other than its sounds is sung for each note:
    /// `sung` gives the numbers of what is, and which of them is held.
    pub fn numbers_of(&self, sung: impl Fn(usize) -> (Vec<f64>, usize)) -> Vec<f64> {
        let mut numbers = Vec::with_capacity(self.notes.len() * sung::FIELDS);
        for (n, note) in self.notes.iter().enumerate() {
            let mut row = [0.0; sung::FIELDS];
            let (from, to) = note.pitch.map_or((sung::AT_THE_ROOT, sung::AT_THE_ROOT), |(a, b)| (a as f64, b as f64));
            row[sung::STEPS] = note.steps.map_or(sung::HELD, |steps| steps as f64);
            (row[sung::FROM], row[sung::TO]) = (from, to);
            // The sounds that do not fit are left off the end.
            let (sounds, vowel) = sung(n);
            let sounds = &sounds[..sounds.len().min(sung::MOST)];
            row[sung::SOUNDS] = if note.breath { sung::BREATH } else { sounds.len() as f64 };
            row[sung::VOWEL] = vowel.min(sounds.len().saturating_sub(1)) as f64;
            row[sung::FIRST..sung::FIRST + sounds.len()].copy_from_slice(sounds);
            numbers.extend(row);
        }
        numbers
    }
}

/// Sounds in the plain letters they are typed with, a space between them: "h uh".
pub fn spelled(sounds: &[Sound]) -> String {
    sounds.iter().map(|sound| NAMES[*sound as usize]).collect::<Vec<_>>().join(" ")
}

/// The syllables of a word in plain letters, with a hyphen between them: "h uh - l oh".
pub fn spelled_out(syllables: &[Vec<Sound>]) -> String {
    syllables.iter().map(|syllable| spelled(syllable)).collect::<Vec<_>>().join(" - ")
}

/// Sounds that were typed in plain letters, as syllables. A hyphen starts a new syllable.
/// With no hyphen the syllables are worked out. What is not the name of a sound is left out.
pub fn typed(sounds: &str) -> Vec<Vec<Sound>> {
    let named = |name: &str| NAMES.iter().position(|sound| sound.eq_ignore_ascii_case(name)).map(|at| at as Sound);
    let parts: Vec<Vec<Sound>> = sounds
        .split('-')
        .map(|part| part.split_whitespace().filter_map(named).collect())
        .filter(|part: &Vec<Sound>| !part.is_empty())
        .collect();
    match parts.len() {
        1 => syllables(&parts[0]),
        _ => parts,
    }
}

/// How a word is said by the spelling rules alone.
pub fn by_rule(word: &str) -> Vec<Vec<Sound>> {
    syllables(&rules::read(word))
}

fn is_vowel(sound: Sound) -> bool {
    (sound as usize) < VOWELS
}

fn sound(name: &str) -> Sound {
    NAMES.iter().position(|sound| *sound == name).unwrap() as Sound
}

/// The sounds of a word that the dictionary has.
fn looked_up(word: &str) -> Option<Vec<Sound>> {
    if let Some((_, sounds)) = SUNG.iter().find(|(sung, _)| *sung == word) {
        return Some(sounds.split(' ').map(sound).collect());
    }
    // The words are in the order of their bytes, one to a line: the half that the word is
    // in is found again and again.
    let (mut low, mut high) = (0, DICTIONARY.len());
    while low < high {
        let middle = (low + high) / 2;
        let start = DICTIONARY[..middle].iter().rposition(|byte| *byte == b'\n').map_or(0, |at| at + 1);
        let end = middle + DICTIONARY[middle..].iter().position(|byte| *byte == b'\n').unwrap();
        let line = &DICTIONARY[start..end];
        let space = line.iter().position(|byte| *byte == b' ').unwrap();
        match line[..space].cmp(word.as_bytes()) {
            std::cmp::Ordering::Less => low = end + 1,
            std::cmp::Ordering::Greater => high = start,
            std::cmp::Ordering::Equal => return Some(line[space + 1..].iter().map(|byte| byte - b'0').collect()),
        }
    }
    None
}

/// The word with no letter more than `most` times in a row: "oooooh" is "ooh" with 2.
fn drawn_in(word: &str, most: usize) -> String {
    let mut short = String::new();
    for letter in word.chars() {
        if short.chars().rev().take_while(|last| *last == letter).count() < most {
            short.push(letter);
        }
    }
    short
}

/// How a word is said: its syllables, and whether the spelling rules had to be used.
fn said(word: &str, put_right: &BTreeMap<String, String>) -> (Vec<Vec<Sound>>, bool) {
    let word = word.to_lowercase();
    if let Some(sounds) = put_right.get(&word) {
        return (typed(sounds), false);
    }
    let bare = word.trim_matches('\'');
    // A word that is drawn out, as "ooooh" and "laaa" are, is the word it is drawn out from.
    let tries = [word.clone(), bare.to_owned(), drawn_in(bare, 2), drawn_in(bare, 1)];
    match tries.iter().find_map(|word| looked_up(word)) {
        Some(sounds) => (syllables(&sounds), false),
        None => (by_rule(bare), true),
    }
}

/// How well a sound can be held when a syllable has no vowel: "m" in "hmm".
fn held_well(sound: Sound) -> u8 {
    match NAMES[sound as usize] {
        _ if is_vowel(sound) => 4,
        "m" | "n" | "ng" | "l" | "r" => 3,
        "v" | "dh" | "z" | "zh" | "s" | "sh" | "f" | "th" => 2,
        "h" | "w" | "y" => 1,
        _ => 0,
    }
}

/// Which sound of a syllable is held for the length of its note.
fn vowel_of(syllable: &[Sound]) -> usize {
    let best = syllable.iter().map(|sound| held_well(*sound)).max().unwrap_or(0);
    syllable.iter().position(|sound| held_well(*sound) == best).unwrap_or(0)
}

/// The consonants that can start a syllable together: "s t r" can, "ng k" cannot.
fn starts_a_syllable(consonants: &[Sound]) -> bool {
    let names: Vec<&str> = consonants.iter().map(|sound| NAMES[*sound as usize]).collect();
    match names[..] {
        [] => true,
        [one] => one != "ng",
        [first, "y"] => !matches!(first, "ng" | "y" | "w" | "r"),
        [first, "l"] => matches!(first, "p" | "b" | "k" | "g" | "f" | "s"),
        [first, "r"] => matches!(first, "p" | "b" | "t" | "d" | "k" | "g" | "f" | "th" | "sh"),
        [first, "w"] => matches!(first, "t" | "d" | "k" | "g" | "s" | "th"),
        ["s", second] => matches!(second, "p" | "t" | "k" | "m" | "n" | "f"),
        ["s", "p", third] => matches!(third, "l" | "r" | "y"),
        ["s", "t", third] => matches!(third, "r" | "y"),
        ["s", "k", third] => matches!(third, "r" | "w" | "y"),
        _ => false,
    }
}

/// Puts the sounds of a word into syllables. Every syllable has one vowel. Of the
/// consonants between two vowels, as many go to the second as can start a syllable.
pub fn syllables(sounds: &[Sound]) -> Vec<Vec<Sound>> {
    let vowels: Vec<usize> = (0..sounds.len()).filter(|at| is_vowel(sounds[*at])).collect();
    if vowels.len() < 2 {
        return if sounds.is_empty() { Vec::new() } else { vec![sounds.to_vec()] };
    }
    let mut syllables = Vec::new();
    let mut start = 0;
    for pair in vowels.windows(2) {
        let between = pair[0] + 1..pair[1];
        let cut = between.clone().find(|cut| starts_a_syllable(&sounds[*cut..pair[1]])).unwrap_or(between.end);
        syllables.push(sounds[start..cut].to_vec());
        start = cut;
    }
    syllables.push(sounds[start..].to_vec());
    syllables
}

/// What a mark in square brackets says.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Mark {
    pitch: Option<(f32, f32)>,
    steps: Option<f32>,
}

/// The number of a note that is written as "C4", "F#3" or "Bb4".
fn note(written: &str) -> Option<f32> {
    let mut letters = written.trim().chars();
    let key = match letters.next()?.to_ascii_uppercase() {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    let rest = letters.as_str();
    let (bent, octave) = match rest.chars().next()? {
        '#' => (1, &rest[1..]),
        'b' => (-1, &rest[1..]),
        _ => (0, rest),
    };
    let octave: i32 = octave.parse().ok().filter(|octave| (-1..=9).contains(octave))?;
    Some((12 * (octave + 1) + key + bent) as f32)
}

/// Reads what is between square brackets. What cannot be read is left out, so that nothing
/// typed is an error.
fn mark(written: &str) -> Mark {
    let (pitch, steps) = written.split_once(':').unwrap_or((written, ""));
    let pitch = match pitch.split_once('-') {
        Some((from, to)) => note(from).zip(note(to)),
        None => note(pitch).map(|at| (at, at)),
    };
    Mark { pitch, steps: steps.trim().parse().ok().filter(|steps: &f32| steps.is_finite() && *steps >= 0.0) }
}

/// A part of a line, once the marks are lifted out.
#[derive(Debug)]
enum Token {
    /// Letters, and the marks that were written in them and after them: each with how many
    /// letters come before it. `spelled` if they were sounds between slashes.
    Word { letters: String, marks: Vec<(usize, Mark)>, spelled: bool },
    /// A silence, and whether a breath is taken in it.
    Gap(Mark, bool),
}

/// Lifts the marks out of a line. Gives its parts, and how many of them come before the
/// round brackets.
fn tokens(text: &str) -> (Vec<Token>, usize) {
    let mut tokens: Vec<Token> = Vec::new();
    let mut before = None;
    // A word is open while letters are being added to it.
    let (mut open, mut in_slashes) = (false, false);
    let mut letters = text.chars();
    while let Some(letter) = letters.next() {
        // The sounds between slashes end at the closing slash. What is typed straight after
        // it is not one of them: a letter starts a word of its own.
        let after_sounds = !in_slashes && matches!(tokens.last(), Some(Token::Word { spelled: true, .. }));
        match letter {
            '[' => {
                let mark = mark(&letters.by_ref().take_while(|letter| *letter != ']').collect::<String>());
                // A silence on the other side of a round bracket is not the one it is for.
                let same_side = tokens.len() > before.unwrap_or(0);
                match tokens.last_mut() {
                    Some(Token::Word { letters, marks, .. }) if open => match marks.last_mut() {
                        // Two marks with nothing between them are one mark.
                        Some((at, last)) if *at == letters.chars().count() => {
                            *last = Mark { pitch: mark.pitch.or(last.pitch), steps: mark.steps.or(last.steps) }
                        }
                        _ => marks.push((letters.chars().count(), mark)),
                    },
                    // After a space it is the length of a silence. After a comma it is the
                    // length of the silence of the comma.
                    Some(Token::Gap(gap, _)) if same_side => {
                        *gap = Mark { pitch: mark.pitch.or(gap.pitch), steps: mark.steps.or(gap.steps) }
                    }
                    _ => tokens.push(Token::Gap(Mark { steps: mark.steps.or(Some(1.0)), ..mark }, false)),
                }
            }
            '/' => {
                in_slashes = !in_slashes;
                if in_slashes {
                    tokens.push(Token::Word { letters: String::new(), marks: Vec::new(), spelled: true });
                }
                open = true;
            }
            '(' | ')' if !in_slashes => {
                before = before.or((letter == '(').then_some(tokens.len()));
                open = false;
            }
            // A comma is where the singer takes a breath. The other marks are silent.
            ',' | '.' | ';' | ':' | '!' | '?' if !in_slashes => {
                tokens.push(Token::Gap(Mark { pitch: None, steps: Some(1.0) }, letter == ','));
                open = false;
            }
            _ if in_slashes || letter.is_alphabetic() || (letter == '\'' && open) => {
                if !open || after_sounds {
                    tokens.push(Token::Word { letters: String::new(), marks: Vec::new(), spelled: false });
                }
                if let Some(Token::Word { letters, .. }) = tokens.last_mut() {
                    letters.push(letter);
                }
                open = true;
            }
            _ => open = false,
        }
    }
    let before = before.unwrap_or(tokens.len());
    (tokens, before)
}

/// The runs of vowel letters in what was written, as where each ends. Each is about one
/// syllable.
fn vowel_runs(letters: &str) -> Vec<usize> {
    let vowel = |letter: char| "aeiouy".contains(letter.to_ascii_lowercase());
    let letters: Vec<char> = letters.chars().collect();
    // A kana is a syllable, with the small kana after it that is part of it.
    let ends = |end: &usize| match (letters[end - 1], letters.get(*end)) {
        (last, next) if japanese::is_kana(last) => !next.is_some_and(|next| japanese::joins(*next)),
        (last, next) => vowel(last) && next.is_none_or(|next| !vowel(*next)),
    };
    (1..=letters.len()).filter(ends).collect()
}

/// Cuts what was written into this many parts, one for each syllable: "Miku" into "Mi" and
/// "ku". The consonants go with the vowel after them.
fn cut_up(letters: &str, parts: usize) -> Vec<String> {
    let ends = vowel_runs(letters);
    let letters: Vec<char> = letters.chars().collect();
    let cut =
        |part: usize| if part == parts { letters.len() } else { ends.get(part - 1).copied().unwrap_or(letters.len()) };
    (0..parts).map(|part| letters[if part == 0 { 0 } else { cut(part) }..cut(part + 1)].iter().collect()).collect()
}

/// Reads a line. `put_right` has the words whose sounds were typed by hand: the word in
/// small letters, and its sounds as `typed` takes them.
pub fn read(text: &str, put_right: &BTreeMap<String, String>) -> Reading {
    read_as(text, &mut |word, spelled| if spelled { (typed(word), false) } else { said(word, put_right) })
}

/// The syllables of a word, and whether they are a guess.
type Said = (Vec<Vec<Sound>>, bool);

/// Reads a line. `say` gives the syllables of a word, or of what was written between slashes
/// if it is told so.
fn read_as(text: &str, say: &mut dyn FnMut(&str, bool) -> Said) -> Reading {
    let (tokens, before) = tokens(text);
    let mut reading = Reading::default();
    // Whether the length of each note was written.
    let mut timed: Vec<bool> = Vec::new();
    // Where the line has got to: a note with no pitch has the pitch of the one before it.
    let mut pitch: Option<f32> = None;
    for (at, token) in tokens.iter().enumerate() {
        if at == before {
            reading.before = reading.notes.len();
        }
        let (letters, marks, spelled) = match token {
            Token::Gap(mark, breath) => {
                pitch = mark.pitch.map(|(_, to)| to).or(pitch);
                let silence = Note {
                    sounds: Vec::new(),
                    vowel: 0,
                    steps: mark.steps,
                    pitch: pitch.map(|at| (at, at)),
                    letters: String::new(),
                    word: None,
                    breath: *breath,
                };
                reading.notes.push(silence);
                timed.push(true);
                continue;
            }
            Token::Word { letters, marks, spelled } => (letters, marks, *spelled),
        };
        let (syllables, by_rule) = say(letters, spelled);
        if syllables.is_empty() {
            continue;
        }
        let word = reading.words.len();
        reading.words.push(Word { letters: letters.clone(), syllables: syllables.clone(), by_rule });

        // The pieces of the word: the letters before each mark, and what is left after the
        // last one.
        let count = letters.chars().count();
        let mut pieces: Vec<(usize, usize, Mark)> = Vec::new();
        for (end, mark) in marks {
            pieces.push((pieces.last().map_or(0, |piece| piece.1), *end, *mark));
        }
        if pieces.last().is_none_or(|piece| piece.1 < count) {
            pieces.push((pieces.last().map_or(0, |piece| piece.1), count, Mark::default()));
        }
        let mut next = 0;
        for (n, (start, end, mark)) in pieces.iter().enumerate() {
            let written: String = letters.chars().skip(*start).take(end - start).collect();
            // A piece is meant to be one syllable. One with more vowels in it has more, and
            // the last piece has all that are left.
            let left = syllables.len() - next;
            let own = if n + 1 == pieces.len() { left } else { vowel_runs(&written).len().max(1).min(left) };
            let (from, to) = match mark.pitch {
                Some((from, to)) => (Some(from), Some(to)),
                None => (pitch, pitch),
            };
            pitch = to;
            let steps = mark.steps.unwrap_or(own.max(1) as f32) / own.max(1) as f32;
            // The pitch part of the way through the piece: a slide runs across all of it.
            let along =
                |part: usize| from.zip(to).map(|(from, to)| from + (to - from) * part as f32 / own.max(1) as f32);
            if own == 0 {
                // The syllables ran out: this piece carries the vowel of the last one on, and
                // the consonants that end the syllable move to the end of it.
                let last = reading.notes.last_mut().unwrap();
                let sounds = last.sounds.split_off(last.vowel);
                last.sounds.push(sounds[0]);
                let carried = Note {
                    sounds,
                    vowel: 0,
                    steps: Some(steps),
                    pitch: from.zip(to),
                    letters: written,
                    word: Some(word),
                    breath: false,
                };
                reading.notes.push(carried);
                timed.push(mark.steps.is_some());
                continue;
            }
            for (part, letters) in cut_up(&written, own).into_iter().enumerate() {
                let sounds = syllables[next + part].clone();
                let note = Note {
                    vowel: vowel_of(&sounds),
                    sounds,
                    steps: Some(steps),
                    pitch: along(part).zip(along(part + 1)),
                    letters,
                    word: Some(word),
                    breath: false,
                };
                reading.notes.push(note);
                timed.push(mark.steps.is_some());
            }
            next += own;
        }
    }
    if before >= tokens.len() {
        reading.before = reading.notes.len();
    }
    // The last note before the round brackets is held for as long as the key is. With no
    // round brackets it is held if its length was not written.
    let ends_in_brackets = reading.before < reading.notes.len();
    if let Some(last) = reading.before.checked_sub(1).filter(|last| ends_in_brackets || !timed[*last]) {
        reading.notes[last].steps = None;
    }
    // The last note of all dies away from its start if its length was not written.
    if let Some(last) = reading.notes.len().checked_sub(1).filter(|last| ends_in_brackets && !timed[*last]) {
        reading.notes[last].steps = Some(0.0);
    }
    reading
}
