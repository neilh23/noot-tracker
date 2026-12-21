//! Reads a line for a voice bank: which pieces of the bank each note is sung with.
//!
//! A bank names its pieces after the sounds in them: "ka" is a "k" and an "a", "a i" is the
//! join from an "a" to an "i", and "- a" is an "a" that starts from silence. How the sounds are
//! written differs from bank to bank. So the names are read first, in each way that is known
//! here, and the kind of bank is the way that reads most of them. A word is then put together
//! from the pieces that have its sounds, each joined to the next in a sound that both have,
//! wherever the bank has such pieces.

use crate::{Language, Reading, Sound, japanese, read_as, said, typed};
use noot_module_api::sung::{NAMES, VOWELS};
use std::collections::{BTreeMap, HashMap, HashSet};

/// A sound as a bank writes it: its number among those the bank has.
type Phone = u16;
/// Silence, which a name writes as "-", and the breath out that ends a vowel.
const SILENCE: Phone = 0;
const BREATH: Phone = 1;
/// The sound "n" by itself in Japanese, as at the end of "hon".
const N: &str = "N";

/// What a bank sings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    /// Japanese syllables: kana or Latin letters are typed.
    Japanese,
    /// English sounds: English words are typed.
    English,
    /// Anything else: the names of its pieces are typed.
    Other,
}

/// How a bank of English sounds writes them.
struct Alphabet {
    /// The sounds of `NAMES`, in their order.
    sounds: [&'static str; 39],
    /// Other sounds a bank may have, each with the sounds of `NAMES` it can stand in for.
    others: &'static [(&'static str, &'static [&'static str])],
    /// The sounds in a name have spaces between them.
    spaced: bool,
}

static X_SAMPA: Alphabet = Alphabet {
    sounds: [
        "i", "I", "E", "{", "A", "O", "U", "u", "V", "3", "eI", "aI", "OI", "aU", "oU", "p", "b", "t", "d", "k", "g",
        "f", "v", "T", "D", "s", "z", "S", "Z", "h", "tS", "dZ", "m", "n", "N", "l", "r", "w", "j",
    ],
    others: &[("@", &["uh", "er"]), ("a", &["ah", "a"]), ("e", &["e"]), ("o", &["oh", "aw"])],
    spaced: false,
};

static ARPABET: Alphabet = Alphabet {
    sounds: [
        "iy", "ih", "eh", "ae", "aa", "ao", "uh", "uw", "ah", "er", "ey", "ay", "oy", "aw", "ow", "p", "b", "t", "d",
        "k", "g", "f", "v", "th", "dh", "s", "z", "sh", "zh", "hh", "ch", "jh", "m", "n", "ng", "l", "r", "w", "y",
    ],
    others: &[("ax", &["uh"]), ("h", &["h"])],
    spaced: true,
};

/// The sounds that are sung in place of a sound, where a bank has no piece with it.
const NEAR: [(&str, &[&str]); 12] = [
    ("ee", &["i"]),
    ("i", &["ee"]),
    ("e", &["a"]),
    ("a", &["e"]),
    ("ah", &["aw", "uh"]),
    ("aw", &["ah", "oh"]),
    ("uu", &["oo"]),
    ("oo", &["uu"]),
    ("uh", &["er", "ah"]),
    ("er", &["uh"]),
    ("ay", &["e"]),
    ("oh", &["aw"]),
];

/// The Japanese vowels, each with the sounds of `NAMES` that are sung as it.
const JAPANESE: [(char, &[&str]); 5] = [
    ('a', &["ah", "a", "uh", "er", "eye", "ow"]),
    ('i', &["ee", "i"]),
    ('u', &["oo", "uu"]),
    ('e', &["e", "ay"]),
    ('o', &["oh", "aw", "oy"]),
];

fn sound(name: &str) -> Sound {
    NAMES.iter().position(|sound| *sound == name).unwrap() as Sound
}

/// The sounds of a bank, each with a number.
#[derive(Default)]
struct Phones {
    numbers: HashMap<String, Phone>,
}

impl Phones {
    fn new() -> Self {
        let mut phones = Self::default();
        phones.of("-");
        phones.of("息");
        phones
    }

    fn of(&mut self, name: &str) -> Phone {
        let next = self.numbers.len() as Phone;
        *self.numbers.entry(name.to_owned()).or_insert(next)
    }
}

/// A name in the sounds of an alphabet. `None` for a name that is not all sounds of it.
fn english(name: &str, alphabet: &Alphabet, phones: &mut Phones) -> Option<Vec<Phone>> {
    let mut symbols: Vec<&str> =
        alphabet.sounds.iter().chain(alphabet.others.iter().map(|(other, _)| other)).copied().collect();
    symbols.sort_by_key(|symbol| std::cmp::Reverse(symbol.len()));
    let mut read = Vec::new();
    for token in name.split_whitespace() {
        let (from_silence, sounds) = token.strip_prefix('-').map_or((false, token), |rest| (true, rest));
        let (to_silence, mut sounds) = sounds.strip_suffix('-').map_or((false, sounds), |rest| (true, rest));
        read.extend(from_silence.then_some(SILENCE));
        while !sounds.is_empty() {
            let symbol = match alphabet.spaced {
                true => symbols.iter().find(|symbol| **symbol == sounds)?,
                false => symbols.iter().find(|symbol| sounds.starts_with(**symbol))?,
            };
            read.push(phones.of(symbol));
            sounds = &sounds[symbol.len()..];
        }
        read.extend(to_silence.then_some(SILENCE));
    }
    (!read.is_empty()).then_some(read)
}

/// The sounds of a Japanese syllable as a bank has them: its consonant, if it has one, and
/// its vowel.
fn of_syllable(syllable: &japanese::Syllable, phones: &mut Phones) -> Vec<Phone> {
    let Some(vowel) = syllable.vowel else { return vec![phones.of(N)] };
    let consonant = (!syllable.consonant.is_empty()).then(|| phones.of(&syllable.consonant));
    consonant.into_iter().chain([phones.of(&vowel.to_string())]).collect()
}

/// One syllable that is all of a part of a name.
fn one_syllable(token: &str) -> Option<japanese::Syllable> {
    let mut all = japanese::syllables(token);
    (all.len() == 1 && all[0].written.chars().count() == token.chars().count()).then(|| all.remove(0))
}

/// The syllables in Latin letters that a bank has beside the syllable that they are another
/// way to write: "di" in a bank that also has "ji", and "la" in one that also has "ra". Such
/// a bank means another sound by them, and so they are read as they are written.
fn written_apart<'a>(pieces: &[(&'a str, usize)]) -> HashSet<&'a str> {
    let tokens = || pieces.iter().flat_map(|(name, _)| name.split_whitespace());
    let read = |token: &str| one_syllable(token).and_then(|one| Some((one.consonant, one.vowel?)));
    // Written as it is said: in kana, or with the Latin letters of its sounds.
    let as_said = |token: &str, consonant: &str| !token.is_ascii() || token[..token.len() - 1] == *consonant;
    let said: HashSet<(String, char)> =
        tokens().filter_map(|token| read(token).filter(|(consonant, _)| as_said(token, consonant))).collect();
    let apart = |token: &&str| {
        read(token).is_some_and(|(consonant, vowel)| !as_said(token, &consonant) && said.contains(&(consonant, vowel)))
    };
    tokens().filter(apart).collect()
}

/// A name of a bank of Japanese syllables: each part of it is one syllable. `apart` has the
/// syllables that are read as they are written.
fn japanese_name(name: &str, apart: &HashSet<&str>, phones: &mut Phones) -> Option<Vec<Phone>> {
    let mut read = Vec::new();
    for token in name.split_whitespace() {
        match token {
            "-" | "R" => read.push(SILENCE),
            "息" => read.push(BREATH),
            _ if token.chars().any(|letter| letter.is_ascii_uppercase()) => return None,
            // The last letter of a syllable in Latin letters is its vowel.
            _ if apart.contains(token) => {
                let (consonant, vowel) = token.split_at(token.len() - 1);
                read.extend([phones.of(consonant), phones.of(vowel)]);
            }
            _ => read.extend(of_syllable(&one_syllable(token)?, phones)),
        }
    }
    (!read.is_empty()).then_some(read)
}

/// The pieces of one voice of a bank.
#[derive(Default)]
struct Voice {
    by_name: HashMap<String, u32>,
    /// The pieces that can be put together into words, by the first sound of each: its
    /// sounds, and its number.
    by_first: HashMap<Phone, Vec<(Vec<Phone>, u32)>>,
    /// Each two sounds that one of its pieces has one after the other.
    pairs: HashSet<(Phone, Phone)>,
}

/// What a bank can sing, by name.
pub struct Names {
    kind: Kind,
    names: Vec<String>,
    voices: Vec<Voice>,
    phones: Phones,
    vowels: HashSet<Phone>,
    /// For a sound that a word has: the sounds that can be sung in its place.
    near: HashMap<Phone, Vec<Phone>>,
    alphabet: Option<&'static Alphabet>,
    /// For each piece: whether its name is read and has no sound in it that a note is held
    /// on. It is consonants, silence or breath, and nothing else.
    no_vowel: Vec<bool>,
}

/// What a line is sung with.
pub struct Sung {
    pub reading: Reading,
    /// For each note of the reading: the numbers of the pieces it is sung with, in order, and
    /// which of them is held for the length of the note.
    pub pieces: Vec<(Vec<u32>, usize)>,
}

impl Sung {
    /// The notes as numbers, for the module that sings them. `number` gives the number that
    /// the module knows a piece by.
    pub fn numbers(&self, number: impl Fn(u32) -> f64) -> Vec<f64> {
        self.reading.numbers_of(|n| (self.pieces[n].0.iter().map(|piece| number(*piece)).collect(), self.pieces[n].1))
    }
}

impl Names {
    /// `pieces` has the name of each thing the bank can sing and the voice it is of. The
    /// number of a piece is its place in that list.
    pub fn new(pieces: &[(&str, usize)]) -> Self {
        type Way<'a> = &'a dyn Fn(&str, &mut Phones) -> Option<Vec<Phone>>;
        let apart = written_apart(pieces);
        let ways: [Way; 3] = [
            &|name, phones| japanese_name(name, &apart, phones),
            &|name, phones| english(name, &X_SAMPA, phones),
            &|name, phones| english(name, &ARPABET, phones),
        ];
        let read_in = |way: usize| {
            let mut phones = Phones::new();
            let read: Vec<Option<Vec<Phone>>> = pieces.iter().map(|(name, _)| ways[way](name, &mut phones)).collect();
            (read, phones)
        };
        // The way that reads most of the names, if it reads at least half of them.
        let count = |way: usize| read_in(way).0.iter().flatten().count();
        let best = (0..ways.len()).rev().max_by_key(|way| count(*way)).unwrap_or(0);
        let reads = 2 * count(best) >= pieces.len().max(1);
        // A bank of English sounds has most of the vowels of English.
        let vowels = |alphabet: &Alphabet, way: usize| {
            let phones = read_in(way).1;
            alphabet.sounds[..VOWELS].iter().filter(|vowel| phones.numbers.contains_key(**vowel)).count()
        };
        let reads = reads
            && [None, Some(&X_SAMPA), Some(&ARPABET)][best].is_none_or(|alphabet| 2 * vowels(alphabet, best) > VOWELS);
        let (read, mut phones) = if reads { read_in(best) } else { (vec![None; pieces.len()], Phones::new()) };
        let alphabet = reads.then_some([None, Some(&X_SAMPA), Some(&ARPABET)][best]).flatten();
        let kind = match (reads, best) {
            (false, _) => Kind::Other,
            (true, 0) => Kind::Japanese,
            _ => Kind::English,
        };

        let mut voices: Vec<Voice> = Vec::new();
        let mut seen: HashSet<(usize, Vec<Phone>)> = HashSet::new();
        let all_read = read.clone();
        for (number, ((name, voice), read)) in pieces.iter().zip(read).enumerate() {
            voices.resize_with(voices.len().max(voice + 1), Voice::default);
            voices[*voice].by_name.entry((*name).to_owned()).or_insert(number as u32);
            // Of two pieces with the same sounds, the first is the one that words are made of.
            if let Some(read) = read.filter(|read| seen.insert((*voice, read.clone()))) {
                voices[*voice].pairs.extend(read.windows(2).map(|pair| (pair[0], pair[1])));
                voices[*voice].by_first.entry(read[0]).or_default().push((read, number as u32));
            }
        }

        let (mut vowels, mut near) = (HashSet::new(), HashMap::new());
        if let Some(alphabet) = alphabet {
            let is_vowel = |name: &str| (sound(name) as usize) < VOWELS;
            vowels.extend(alphabet.sounds[..VOWELS].iter().map(|vowel| phones.of(vowel)));
            let others = alphabet.others.iter().filter(|(_, stands_for)| is_vowel(stands_for[0]));
            vowels.extend(others.map(|(other, _)| phones.of(other)));
            for (number, written) in alphabet.sounds.iter().enumerate() {
                let stands_in = alphabet.others.iter().filter(|(_, stands_for)| stands_for.contains(&NAMES[number]));
                let others: Vec<&str> = stands_in.map(|(other, _)| *other).collect();
                let alike = NEAR.iter().find(|(name, _)| *name == NAMES[number]).map_or(&[][..], |(_, alike)| alike);
                let alike = alike.iter().map(|name| alphabet.sounds[sound(name) as usize]);
                let all: Vec<Phone> = others.into_iter().chain(alike).map(|name| phones.of(name)).collect();
                near.insert(phones.of(written), all);
            }
        } else if kind == Kind::Japanese {
            vowels.extend(JAPANESE.iter().map(|(vowel, _)| phones.of(&vowel.to_string())));
        }
        let names = pieces.iter().map(|(name, _)| (*name).to_owned()).collect();
        // In Japanese a note is held on "n" by itself as it is on a vowel.
        let held_too = (kind == Kind::Japanese).then(|| phones.of(N));
        let held = |phone: &Phone| vowels.contains(phone) || Some(*phone) == held_too;
        let no_vowel = all_read.iter().map(|read| read.as_ref().is_some_and(|read| !read.iter().any(held))).collect();
        Self { kind, names, voices, phones, vowels, near, alphabet, no_vowel }
    }

    pub fn kind(&self) -> Kind {
        self.kind
    }

    /// The name of a piece.
    pub fn name(&self, piece: u32) -> &str {
        self.names.get(piece as usize).map_or("", String::as_str)
    }

    /// Whether a piece is consonants, silence or breath and nothing else, by its name. A name
    /// that is not read does not say.
    pub fn has_no_vowel(&self, piece: u32) -> bool {
        self.no_vowel.get(piece as usize).copied().unwrap_or(false)
    }

    /// The names of the pieces of a voice, in the order of the bank.
    pub fn of_voice(&self, voice: usize) -> Vec<&str> {
        let Some(voice) = self.voices.get(voice) else { return Vec::new() };
        let mut numbers: Vec<u32> = voice.by_name.values().copied().collect();
        numbers.sort_unstable();
        numbers.into_iter().map(|number| self.name(number)).collect()
    }

    /// What the Latin letters of a line are read as, for a language of the line: Japanese
    /// syllables, English words, or the names of pieces.
    pub fn reads(&self, language: Language) -> Kind {
        match (self.kind, language) {
            (Kind::Other, _) => Kind::Other,
            (_, Language::English) | (Kind::English, Language::OfTheBank) => Kind::English,
            (_, Language::Japanese) | (Kind::Japanese, Language::OfTheBank) => Kind::Japanese,
        }
    }

    /// What a slot with no words sings.
    pub fn with_no_words(&self, language: Language) -> &'static str {
        match self.reads(language) {
            Kind::Japanese => "a",
            Kind::English => "aah",
            Kind::Other => "",
        }
    }

    fn phone(&self, name: &str) -> Phone {
        // A sound that no piece of the bank has is like no other.
        self.phones.numbers.get(name).copied().unwrap_or(Phone::MAX)
    }

    /// The sounds of a note as the bank has them, and which of them is held. `english`: the
    /// note is a syllable of an English word.
    fn sounds_of(&self, voice: &Voice, sounds: &[Sound], vowel: usize, english: bool) -> (Vec<Phone>, usize) {
        if let Some(alphabet) = self.alphabet {
            return (sounds.iter().map(|sound| self.phone(alphabet.sounds[*sound as usize])).collect(), vowel);
        }
        let name = |sound: &Sound| NAMES[*sound as usize];
        if english {
            // A bank of Japanese syllables sings the syllables that are nearest to it.
            let names: Vec<&str> = sounds.iter().map(name).collect();
            let has_vowel = sounds.get(vowel).is_some_and(|sound| (*sound as usize) < VOWELS);
            let (before, held, after) = match has_vowel {
                true => (&names[..vowel], Some(names[vowel]), &names[vowel + 1..]),
                false => (&names[..], None, &[][..]),
            };
            let has = |consonant: &str, vowel: char| {
                voice.pairs.contains(&(self.phone(consonant), self.phone(&vowel.to_string())))
            };
            let (syllables, held) = japanese::nearest(before, held, after, has);
            let (mut phones, mut held_at) = (Vec::new(), 0);
            for (n, (consonant, vowel)) in syllables.iter().enumerate() {
                phones.extend((!consonant.is_empty()).then(|| self.phone(consonant)));
                if n == held {
                    held_at = phones.len();
                }
                phones.push(vowel.map_or(self.phone(N), |vowel| self.phone(&vowel.to_string())));
            }
            return (phones, held_at);
        }
        // A Japanese syllable is one consonant and a vowel, or the sound "n" by itself.
        let held = sounds.get(vowel).map(name).unwrap_or_default();
        let Some((letter, _)) = JAPANESE.iter().find(|(_, sung_as)| sung_as.contains(&held)) else {
            return (vec![self.phone(N)], 0);
        };
        let consonant: String = sounds[..vowel].iter().map(name).collect();
        let consonant = (!consonant.is_empty()).then(|| self.phone(&consonant));
        (consonant.into_iter().chain([self.phone(&letter.to_string())]).collect(), consonant.is_some() as usize)
    }

    /// What it costs to start a piece at a sound with no join from the sound before it. A
    /// piece costs 1, and this is always more: a join is used wherever the bank has one.
    fn unjoined(&self, before: Phone, next: Phone) -> f32 {
        match (self.vowels.contains(&before), self.vowels.contains(&next)) {
            _ if before == SILENCE => 1.5,
            (false, false) => 1.2,
            (true, false) => 1.5,
            (true, true) => 2.5,
            (false, true) => 3.0,
        }
    }

    /// The pieces that sing these sounds, the first and the last of which are silence or a
    /// breath: each with the first and the last of the sounds that it adds. `held` says which
    /// of the sounds are held for a note: a piece that adds one of them ends with it, because
    /// the end of a piece is the part of it that can be held. `plain_end`: no piece is used
    /// that adds nothing but the end.
    fn cover(&self, voice: &Voice, sounds: &[Phone], held: &[usize], plain_end: bool) -> Vec<(u32, usize, usize)> {
        let last = sounds.len() - 1;
        // The least cost of having sung up to each sound, the sound before the step that got
        // there, and the piece of that step.
        let mut best: Vec<Option<(f32, usize, Option<u32>)>> = vec![None; sounds.len()];
        best[0] = Some((0.0, 0, None));
        for at in 0..last {
            let Some((cost, ..)) = best[at] else { continue };
            let mut reach = |to: usize, cost: f32, piece: Option<u32>| {
                if best[to].is_none_or(|(least, ..)| cost < least) {
                    best[to] = Some((cost, at, piece));
                }
            };
            // A piece that starts with the sound that was got to is joined in it. One that
            // starts with the next sound is not joined.
            for start in [at, at + 1] {
                let firsts =
                    [sounds[start]].into_iter().chain(self.near.get(&sounds[start]).into_iter().flatten().copied());
                for (piece, number) in firsts.filter_map(|first| voice.by_first.get(&first)).flatten() {
                    let to = start + piece.len() - 1;
                    let not_held = held.iter().any(|held| (at + 1..to).contains(held));
                    if to > last || to == at || not_held || (plain_end && start == at && at + 1 == last && to == last) {
                        continue;
                    }
                    let same = |(has, wanted): (&Phone, &Phone)| has == wanted;
                    let near =
                        |(has, wanted): (&Phone, &Phone)| self.near.get(wanted).is_some_and(|near| near.contains(has));
                    let pairs = || piece.iter().zip(&sounds[start..=to]);
                    if !pairs().all(|pair| same(pair) || near(pair)) {
                        continue;
                    }
                    // Another sound costs little where it is only what the piece is joined in.
                    let joined = start == at;
                    let other = |(n, pair)| {
                        if same(pair) {
                            0.0
                        } else if joined && n == 0 {
                            0.5
                        } else {
                            3.0
                        }
                    };
                    let others: f32 = pairs().enumerate().map(other).sum();
                    let unjoined = if joined { 0.0 } else { self.unjoined(sounds[at], sounds[at + 1]) };
                    reach(to, cost + 1.0 + unjoined + others, Some(*number));
                }
            }
            // A sound that no piece has is left out. The end needs no piece, but has one if
            // the bank does.
            reach(at + 1, cost + if at + 1 == last { 1.5 } else { 50.0 }, None);
        }
        let (mut steps, mut at) = (Vec::new(), last);
        while at > 0 {
            let (_, from, piece) = best[at].unwrap();
            steps.extend(piece.map(|piece| (piece, from + 1, at)));
            at = from;
        }
        steps.reverse();
        steps
    }
}

/// Reads a line for a voice of a bank. `alone`: each syllable is sung by itself, as where a
/// note of a pattern sings one, and not joined to the one before it.
///
/// `language` is what the Latin letters of the line are read as. English words are sung by a
/// bank of Japanese syllables with the syllables that are nearest to them, and Japanese
/// syllables by a bank of English sounds with the sounds that are. Kana is always Japanese,
/// and so is what is typed between slashes for a bank of Japanese syllables.
pub fn read(
    text: &str,
    put_right: &BTreeMap<String, String>,
    names: &Names,
    voice: usize,
    alone: bool,
    language: Language,
) -> Sung {
    let none = Voice::default();
    let voice = names.voices.get(voice).or(names.voices.first()).unwrap_or(&none);
    // For each word that was read: the piece it names, the letters of its syllables where
    // they are known, and whether it was read as Japanese syllables.
    let mut words: Vec<(Option<u32>, Vec<String>, bool)> = Vec::new();
    let one = |name: &str| sound(name);
    let reads = names.reads(language);
    let mut say = |word: &str, spelled: bool| {
        let named = voice.by_name.get(word.trim()).copied().filter(|_| spelled || names.kind == Kind::Other);
        let kana = word.chars().any(japanese::is_kana);
        let as_japanese = match names.kind {
            Kind::Japanese => spelled || kana || reads == Kind::Japanese,
            _ => !spelled && (kana || reads == Kind::Japanese),
        };
        let (syllables, letters, by_rule) = match (named, names.kind) {
            // A piece by its name is a syllable. It is shown with the sound "ah".
            (Some(_), _) => (vec![vec![one("ah")]], Vec::new(), false),
            (None, Kind::Other) => (Vec::new(), Vec::new(), false),
            (None, Kind::English) if spelled => (typed(word), Vec::new(), false),
            (None, _) if !as_japanese => {
                let (syllables, by_rule) = said(word, put_right);
                (syllables, Vec::new(), by_rule)
            }
            (None, _) => {
                let syllables = japanese::syllables(word);
                let sounds = |syllable: &japanese::Syllable| -> Vec<Sound> {
                    let Some(vowel) = syllable.vowel else { return vec![one("n")] };
                    let mut consonant = syllable.consonant.as_str();
                    let mut sounds = Vec::new();
                    // "ky" is a "k" and a "y", and "ts" is a "t" and an "s".
                    while let Some(name) = NAMES[VOWELS..]
                        .iter()
                        .filter(|name| consonant.starts_with(**name))
                        .max_by_key(|name| name.len())
                    {
                        sounds.push(one(name));
                        consonant = &consonant[name.len()..];
                    }
                    let sung_as =
                        JAPANESE.iter().find(|(letter, _)| *letter == vowel).map_or("ah", |(_, sung_as)| sung_as[0]);
                    sounds.push(one(sung_as));
                    sounds
                };
                (
                    syllables.iter().map(sounds).collect(),
                    syllables.into_iter().map(|syllable| syllable.written).collect(),
                    false,
                )
            }
        };
        if !syllables.is_empty() {
            words.push((named, letters, as_japanese));
        }
        (syllables, by_rule)
    };
    let mut reading = read_as(text, &mut say);

    // The letters of a Japanese syllable are the ones it was written with.
    for (word, (_, letters, _)) in words.iter().enumerate() {
        let notes: Vec<usize> = (0..reading.notes.len()).filter(|n| reading.notes[*n].word == Some(word)).collect();
        if notes.len() == letters.len() {
            notes.into_iter().zip(letters).for_each(|(n, letters)| reading.notes[n].letters = letters.clone());
        }
    }

    // Which piece of a note is held is not known until one is found that has its vowel.
    const NOT_KNOWN: usize = usize::MAX;
    let mut pieces: Vec<(Vec<u32>, usize)> = vec![(Vec::new(), NOT_KNOWN); reading.notes.len()];
    // The notes are sung in runs: from a silence to the next one.
    let mut run: Vec<usize> = Vec::new();
    let sing = |run: &mut Vec<usize>, end: Phone, pieces: &mut Vec<(Vec<u32>, usize)>| {
        if run.is_empty() {
            return;
        }
        // The sounds of the run, with the note each is of, and for each note the sound that
        // is held.
        let (mut sounds, mut of, mut held) = (vec![SILENCE], vec![None], Vec::new());
        for n in run.iter() {
            let note = &reading.notes[*n];
            let english = note.word.is_some_and(|word| !words[word].2);
            let (own, vowel) = names.sounds_of(voice, &note.sounds, note.vowel, english);
            held.push(sounds.len() + vowel);
            of.extend(own.iter().map(|_| Some(*n)));
            sounds.extend(own);
        }
        sounds.push(end);
        of.push(None);
        let mut steps = names.cover(voice, &sounds, &held, alone);
        // A bank with no piece for a breath out ends the run as it ends any other.
        if end == BREATH && steps.last().is_none_or(|(.., to)| *to + 1 < sounds.len()) {
            *sounds.last_mut().unwrap() = SILENCE;
            steps = names.cover(voice, &sounds, &held, alone);
        }
        for (piece, from, to) in steps {
            // A piece is part of the note of the last sound it adds. One that adds only the
            // end is part of the last note.
            let Some(n) = (from - 1..=to).rev().find_map(|at| of[at]) else { continue };
            let holds = (from..=to).contains(&held[run.iter().position(|note| *note == n).unwrap()]);
            if holds {
                pieces[n].1 = pieces[n].0.len();
            }
            pieces[n].0.push(piece);
        }
        run.clear();
    };
    for (n, note) in reading.notes.iter().enumerate() {
        let named = note.word.and_then(|word| words[word].0);
        if note.sounds.is_empty() {
            sing(&mut run, if note.breath { BREATH } else { SILENCE }, &mut pieces);
        } else if let Some(piece) = named {
            sing(&mut run, SILENCE, &mut pieces);
            pieces[n] = (vec![piece], 0);
        } else {
            run.push(n);
            if alone {
                sing(&mut run, SILENCE, &mut pieces);
            }
        }
    }
    sing(&mut run, SILENCE, &mut pieces);
    // A note with no piece that has its vowel holds the last of its pieces.
    for (sung_with, held) in pieces.iter_mut().filter(|(_, held)| *held == NOT_KNOWN) {
        *held = sung_with.len().saturating_sub(1);
    }
    Sung { reading, pieces }
}
