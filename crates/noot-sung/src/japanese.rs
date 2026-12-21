//! Japanese syllables, written in kana or in Latin letters: "かぜ" and "kaze" are the same two.

/// A syllable: the consonant it starts with, in Latin letters, and its vowel. The sound "n"
/// by itself, as at the end of "hon", has neither.
#[derive(Clone, Debug, PartialEq)]
pub struct Syllable {
    pub consonant: String,
    pub vowel: Option<char>,
    /// The letters it was written with.
    pub written: String,
}

/// Hiragana in the order of the table, each row with the consonant it starts with. A row has
/// the vowels a, i, u, e and o. A space is a place with no kana.
const ROWS: [(&str, &str); 15] = [
    ("", "あいうえお"),
    ("k", "かきくけこ"),
    ("g", "がぎぐげご"),
    ("s", "さしすせそ"),
    ("z", "ざじずぜぞ"),
    ("t", "たちつてと"),
    ("d", "だぢづでど"),
    ("n", "なにぬねの"),
    ("h", "はひふへほ"),
    ("b", "ばびぶべぼ"),
    ("p", "ぱぴぷぺぽ"),
    ("m", "まみむめも"),
    ("y", "や ゆ よ"),
    ("r", "らりるれろ"),
    ("w", "わ   を"),
];
const VOWELS: [char; 5] = ['a', 'i', 'u', 'e', 'o'];
/// The small kana that change the kana before them: its vowel, or with a "y" before it.
const SMALL: [(char, &str); 8] =
    [('ぁ', "a"), ('ぃ', "i"), ('ぅ', "u"), ('ぇ', "e"), ('ぉ', "o"), ('ゃ', "ya"), ('ゅ', "yu"), ('ょ', "yo")];

/// Katakana as the hiragana for the same sound.
fn plain(letter: char) -> char {
    match letter {
        'ァ'..='ヶ' => char::from_u32(letter as u32 - 0x60).unwrap_or(letter),
        _ => letter,
    }
}

pub fn is_kana(letter: char) -> bool {
    matches!(letter, 'ぁ'..='ゖ' | 'ァ'..='ヶ' | 'ー')
}

/// True for a kana that is part of the syllable of the kana before it.
pub fn joins(letter: char) -> bool {
    SMALL.iter().any(|(small, _)| *small == plain(letter))
}

/// A consonant and a vowel as they are said: "si" is "shi", and "tu" is "tsu".
fn said(consonant: &str, vowel: char) -> String {
    let consonant = match (consonant, vowel) {
        ("s", 'i') | ("sy" | "shy", _) => "sh",
        ("t", 'i') | ("ty" | "chy" | "cy", _) => "ch",
        ("t", 'u') => "ts",
        ("h", 'u') => "f",
        ("z" | "d", 'i') | ("zy" | "jy" | "dy", _) => "j",
        ("d", 'u') => "z",
        ("w", 'o') => "",
        ("c", _) => "k",
        ("l", _) => "r",
        _ => consonant,
    };
    consonant.to_owned()
}

/// The consonant and the vowel of one kana.
fn kana(letter: char) -> Option<(&'static str, char)> {
    if letter == 'ゔ' {
        return Some(("v", 'u'));
    }
    // The rows have a space where there is no kana for a vowel.
    if letter == ' ' {
        return None;
    }
    ROWS.iter().find_map(|(consonant, row)| {
        let at = row.chars().position(|kana| kana == letter)?;
        Some((*consonant, VOWELS[at]))
    })
}

/// The syllables of a word. What cannot be read is left out.
pub fn syllables(word: &str) -> Vec<Syllable> {
    let letters: Vec<char> = word.chars().collect();
    let mut found: Vec<Syllable> = Vec::new();
    let mut at = 0;
    while at < letters.len() {
        let letter = plain(letters[at]);
        if letter == 'ん' {
            found.push(Syllable { consonant: String::new(), vowel: None, written: letters[at].to_string() });
            at += 1;
        } else if letter == 'ー' {
            // The vowel before it goes on for one more syllable.
            if let Some(vowel) = found.last().and_then(|last| last.vowel) {
                found.push(Syllable { consonant: String::new(), vowel: Some(vowel), written: "ー".into() });
            }
            at += 1;
        } else if let Some((consonant, vowel)) = kana(letter) {
            let small = letters.get(at + 1).and_then(|next| SMALL.iter().find(|(small, _)| *small == plain(*next)));
            let (consonant, vowel) = match small.map(|(_, adds)| *adds) {
                // "き" and a small "や" are "kya", and "し" and a small "や" are "sha".
                Some(adds) if adds.len() == 2 && vowel == 'i' => {
                    (said(&format!("{}y", said(consonant, 'i')), 'a'), adds.chars().nth(1).unwrap())
                }
                Some(adds) => (said(consonant, vowel), adds.chars().last().unwrap()),
                None => (said(consonant, vowel), vowel),
            };
            let end = at + 1 + small.is_some() as usize;
            found.push(Syllable { consonant, vowel: Some(vowel), written: letters[at..end].iter().collect() });
            at = end;
        } else if letter.is_ascii_alphabetic() {
            let rest: String = letters[at..].iter().take_while(|letter| letter.is_ascii_alphabetic()).collect();
            let rest = rest.to_ascii_lowercase();
            let consonants = rest.chars().take_while(|letter| !VOWELS.contains(letter)).count();
            let vowel = rest.chars().nth(consonants);
            let written = |length: usize| letters[at..at + length].iter().collect::<String>();
            match vowel {
                // "n" before another consonant is a syllable of its own: "kanpai".
                _ if consonants > 1 && rest.starts_with('n') && !rest.starts_with("ny") => {
                    found.push(Syllable { consonant: String::new(), vowel: None, written: written(1) });
                    at += 1;
                }
                // The first of two consonants that are the same is a stop, which is not sung.
                _ if consonants > 1 && rest.as_bytes()[0] == rest.as_bytes()[1] => at += 1,
                Some(vowel) => {
                    let consonant = said(&rest[..consonants], vowel);
                    found.push(Syllable { consonant, vowel: Some(vowel), written: written(consonants + 1) });
                    at += consonants + 1;
                }
                None if rest.starts_with('n') => {
                    found.push(Syllable { consonant: String::new(), vowel: None, written: written(1) });
                    at += 1;
                }
                None => at += consonants.max(1),
            }
        } else {
            at += 1;
        }
    }
    found
}

/// The Japanese vowel that is sung for an English one, by its name in
/// `noot_module_api::sung::NAMES`, and the vowel it glides to, if it does.
fn vowel_for(name: &str) -> (char, Option<char>) {
    match name {
        "ee" | "i" => ('i', None),
        "e" => ('e', None),
        "ay" => ('e', Some('i')),
        "uu" | "oo" => ('u', None),
        "aw" | "oh" => ('o', None),
        "oy" => ('o', Some('i')),
        "eye" => ('a', Some('i')),
        "ow" => ('a', Some('u')),
        _ => ('a', None),
    }
}

/// The ways to sing an English consonant before a Japanese vowel, the nearest first: each
/// is one or two syllables, as a consonant and a vowel. Every singer has the last of them.
fn ways(consonant: &str, vowel: char) -> Vec<Vec<(&str, char)>> {
    let with = |consonant| vec![(consonant, vowel)];
    match (consonant, vowel) {
        ("l", _) => vec![with("l"), with("r")],
        ("ng", _) => vec![with("n")],
        ("s" | "th", 'i') => vec![with("s"), with("sh")],
        ("th", _) => vec![with("s")],
        ("z" | "dh", 'i') => vec![with("z"), with("j")],
        ("dh", _) => vec![with("z")],
        ("t", 'i') => vec![with("t"), with("ch")],
        ("t", 'u') => vec![with("t"), with("ts")],
        ("d", 'i') => vec![with("d"), with("j")],
        ("d", 'u') => vec![with("d"), with("z")],
        ("h", 'u') => vec![with("h"), with("f")],
        ("f", 'a' | 'i' | 'e' | 'o') => vec![with("f"), with("h")],
        ("v", _) => vec![with("v"), with("b")],
        ("sh", 'e') => vec![with("sh"), with("s")],
        ("ch", 'e') => vec![with("ch"), with("t")],
        ("j" | "zh", 'e') => vec![with("j"), with("z")],
        ("zh", _) => vec![with("j")],
        ("w", 'u') | ("y", 'i') => vec![with("")],
        ("w", 'i' | 'e' | 'o') => vec![with("w"), vec![("", 'u'), ("", vowel)]],
        ("y", 'e') => vec![with("y"), vec![("", 'i'), ("", 'e')]],
        _ => vec![with(consonant)],
    }
}

/// The Japanese syllables that are nearest to one English syllable, each as its consonant
/// and its vowel (no vowel for the sound "n" by itself), and which of them has the vowel
/// that the English one is held on. `before` and `after` are the consonants around that
/// vowel, all by their names in `noot_module_api::sung::NAMES`. A syllable with no vowel has
/// all of it in `before`. `has` says whether the singer has a consonant before a vowel:
/// "tea" is "ti" for a singer that has it, and "chi" for one that has not.
pub fn nearest(
    before: &[&str],
    vowel: Option<&str>,
    after: &[&str],
    has: impl Fn(&str, char) -> bool,
) -> (Vec<(String, Option<char>)>, usize) {
    let sung = |consonant: &str, vowel: char| -> Vec<(String, Option<char>)> {
        let ways = ways(consonant, vowel);
        let there = |way: &&Vec<(&str, char)>| way.iter().all(|(with, vowel)| with.is_empty() || has(with, *vowel));
        let way = ways.iter().find(there).unwrap_or(&ways[ways.len() - 1]);
        way.iter().map(|(with, vowel)| (with.to_string(), Some(*vowel))).collect()
    };
    // A consonant with no vowel after it is sung with one: "o" after "t" and "d", "i" after
    // "ch" and "j", and "u" after the rest. "n" and "ng" are the sound "n" by itself. An "h"
    // is not sung.
    let alone = |consonant: &str| match consonant {
        "n" | "ng" => vec![(String::new(), None)],
        "h" => Vec::new(),
        "t" | "d" => sung(consonant, 'o'),
        "ch" | "j" | "zh" => sung(consonant, 'i'),
        _ => sung(consonant, 'u'),
    };
    let Some((main, glide)) = vowel.map(vowel_for) else {
        // "mm" is the sound "n" by itself, held.
        let hummed = |consonant: &&str| if *consonant == "m" { alone("n") } else { alone(consonant) };
        let mut all: Vec<_> = before.iter().flat_map(hummed).collect();
        if all.is_empty() {
            all = alone("n");
        }
        let held = all.len() - 1;
        return (all, held);
    };
    let (first, last) = match before {
        // A consonant and "y" are one consonant, as in "kyu", where the singer has it:
        // "cute" is "kyu to".
        [first @ .., consonant, "y"] if matches!(main, 'a' | 'u' | 'o') => {
            let with_y = match *consonant {
                "l" => "ry".to_string(),
                "v" => "by".to_string(),
                consonant => format!("{consonant}y"),
            };
            match has(&with_y, main) {
                true => (first, vec![(with_y, Some(main))]),
                false => (&before[..before.len() - 1], sung("y", main)),
            }
        }
        [first @ .., last] => (first, sung(last, main)),
        [] => (before, vec![(String::new(), Some(main))]),
    };
    let mut all: Vec<_> = first.iter().flat_map(|consonant| alone(consonant)).collect();
    all.extend(last);
    let held = all.len() - 1;
    all.extend(glide.map(|glide| (String::new(), Some(glide))));
    // An "r" straight after the vowel is not sung: "car" is "ka".
    let after = after.strip_prefix(&["r"]).unwrap_or(after);
    all.extend(after.iter().flat_map(|consonant| alone(consonant)));
    (all, held)
}
