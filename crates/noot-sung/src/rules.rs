//! Reads a word the dictionary does not have by its spelling. The rules are after the
//! letter-to-sound rules of the Naval Research Laboratory (report 7948, 1976), which are in
//! the public domain. They guess, and names are what they get wrong most.

use crate::{Sound, sound};

/// A rule: the letters it reads, what must be before them and after them, and the sounds
/// they are. The first rule that fits is used. In what is before and after:
/// - a letter is itself, and a space is the start or the end of the word
/// - `#` is one vowel or more, `:` is any number of consonants, `^` is one consonant
/// - `.` is one of B D V G J L M N R W Z, the consonants that are voiced
/// - `+` is E, I or Y
/// - `@` is T S R D L Z N J TH CH or SH, after which a long U has no Y in it
/// - `&` is S C G Z X J CH or SH, after which ES is a syllable
/// - `%` is an ending: ER, E, ES, ED, ING or ELY
type Rule = (&'static str, &'static str, &'static str, &'static str);

#[rustfmt::skip]
const RULES: &[Rule] = &[
    ("", "A", " ", "uh"), (" ", "AR", "O", "uh r"), ("", "AR", "#", "e r"), ("^", "AS", "#", "ay s"),
    ("", "A", "WA", "uh"), ("", "AW", "", "aw"), (" :", "ANY", "", "e n ee"), ("", "A", "^+#", "ay"),
    ("#:", "ALLY", "", "uh l ee"), (" ", "AL", "#", "uh l"), ("", "AGAIN", "", "uh g e n"),
    ("#:", "AG", "E", "i j"), ("", "A", "^+:#", "a"), (" :", "A", "^+ ", "ay"), ("", "A", "^%", "ay"),
    (" ", "ARR", "", "uh r"), ("", "ARR", "", "a r"), (" :", "AR", " ", "ah r"), ("", "AR", " ", "er"),
    ("", "AR", "", "ah r"), ("", "AIR", "", "e r"), ("", "AI", "", "ay"), ("", "AY", "", "ay"),
    ("", "AU", "", "aw"), ("#:", "AL", " ", "uh l"), ("#:", "ALS", " ", "uh l z"), ("", "ALK", "", "aw k"),
    ("", "AL", "^", "aw l"), (" :", "ABLE", "", "ay b uh l"), ("", "ABLE", "", "uh b uh l"),
    ("", "ANG", "+", "ay n j"), ("", "A", "", "a"),

    (" ", "BE", "^#", "b i"), ("", "BUIL", "", "b i l"), ("B", "B", "", ""), ("", "B", "", "b"),

    (" ", "CH", "^", "k"), ("^E", "CH", "", "k"), ("", "CH", "", "ch"), (" S", "CI", "#", "s eye"),
    ("", "CI", "A", "sh"), ("", "CI", "O", "sh"), ("", "CI", "EN", "sh"), ("", "C", "+", "s"),
    ("", "CK", "", "k"), ("", "COM", "%", "k uh m"), ("C", "C", "", ""), ("", "C", "", "k"),

    ("#:", "DED", " ", "d i d"), (".E", "D", " ", "d"), ("#:^E", "D", " ", "t"), (" ", "DE", "^#", "d i"),
    ("", "DU", "A", "j oo"), ("D", "D", "", ""), ("", "D", "", "d"),

    ("#:", "E", " ", ""), ("':^", "E", " ", ""), (" :", "E", " ", "ee"), ("#", "ED", " ", "d"),
    ("#:", "E", "D ", ""), ("", "EV", "ER", "e v"), ("", "E", "^%", "ee"), ("", "ERI", "#", "ee r ee"),
    ("", "ERI", "", "e r i"), ("#:", "ER", "#", "er"), ("", "ER", "#", "e r"), ("", "ER", "", "er"),
    ("#:", "E", "W", ""), ("@", "EW", "", "oo"), ("", "EW", "", "y oo"), ("", "E", "O", "ee"),
    ("#:&", "ES", " ", "i z"), ("#:", "E", "S ", ""), ("#:", "ELY", " ", "l ee"),
    ("#:", "EMENT", "", "m e n t"), ("", "EFUL", "", "f uu l"), ("", "EE", "", "ee"), ("", "EARN", "", "er n"),
    (" ", "EAR", "^", "er"), ("", "EAD", "", "e d"), ("#:", "EA", " ", "ee uh"), ("", "EA", "SU", "e"),
    ("", "EA", "", "ee"), ("", "EIGH", "", "ay"), ("", "EI", "", "ee"), ("", "EY", "", "ee"),
    ("", "EU", "", "y oo"), ("", "E", "", "e"),

    ("", "FUL", "", "f uu l"), ("F", "F", "", ""), ("", "F", "", "f"),

    ("", "GIV", "", "g i v"), (" ", "G", "I^", "g"), ("", "GE", "T", "g e"), ("SU", "GGES", "", "g j e s"),
    ("", "GG", "", "g"), (" B#", "G", "", "g"), ("", "G", "+", "j"), ("#", "GH", "", ""), ("", "G", "", "g"),

    ("", "HOW", "", "h ow"), (" R", "H", "", ""), ("", "H", "#", "h"), ("", "H", "", ""),

    (" ", "IN", "", "i n"), ("", "IN", "D", "eye n"), ("", "IER", "", "ee er"), ("#:R", "IED", "", "ee d"),
    ("", "IED", " ", "eye d"), ("", "IEN", "", "ee e n"), ("", "IE", "T", "eye e"), (" :", "I", "%", "eye"),
    ("", "I", "%", "ee"), ("", "IE", "", "ee"), ("", "I", "^+:#", "i"), ("", "IR", "#", "eye r"),
    ("", "IZ", "%", "eye z"), ("", "IS", "%", "eye z"), ("", "I", "D%", "eye"), ("+^", "I", "^+", "i"),
    ("", "I", "T%", "eye"), ("#:^", "I", "^+", "i"), ("", "I", "^+", "eye"), ("", "IR", "", "er"),
    ("", "IGH", "", "eye"), ("", "ILD", "", "eye l d"), ("", "IGN", " ", "eye n"), ("", "IGN", "^", "eye n"),
    ("", "IGN", "%", "eye n"), ("", "IQUE", "", "ee k"),
    // An I that ends the first syllable of a word is long: "Miku" is read as "m eye k y oo".
    (" :", "I", "^#", "eye"), ("#:", "I", " ", "ee"), ("", "I", "", "i"),

    ("", "J", "", "j"),

    (" ", "K", "N", ""), ("K", "K", "", ""), ("", "K", "", "k"),

    ("", "LO", "C#", "l oh"), ("L", "L", "", ""), ("#:^", "L", "%", "uh l"), ("", "LEAD", "", "l ee d"),
    ("", "L", "", "l"),

    ("", "MOV", "", "m oo v"), ("M", "M", "", ""), ("", "M", "", "m"),

    ("E", "NG", "+", "n j"), ("", "NG", "R", "ng g"), ("", "NG", "#", "ng g"), ("", "NGL", "%", "ng g uh l"),
    ("", "NG", "", "ng"), ("", "NK", "", "ng k"), ("N", "N", "", ""), ("", "N", "", "n"),

    ("", "OF", " ", "uh v"), ("", "OROUGH", "", "er oh"), ("#:", "OR", " ", "er"), ("#:", "ORS", " ", "er z"),
    ("", "OR", "", "aw r"), ("", "OW", "", "oh"), ("", "OV", "", "uh v"), ("", "O", "^%", "oh"),
    ("", "O", "^EN", "oh"), ("", "O", "^I#", "oh"), ("", "OL", "D", "oh l"), ("", "OUGHT", "", "aw t"),
    ("", "OUGH", "", "uh f"), (" ", "OU", "", "ow"), ("H", "OU", "S#", "ow"), ("", "OUS", "", "uh s"),
    ("", "OUR", "", "aw r"), ("", "OULD", "", "uu d"), ("^", "OU", "^L", "uh"), ("", "OUP", "", "oo p"),
    ("", "OU", "", "ow"), ("", "OY", "", "oy"), ("", "OING", "", "oh i ng"), ("", "OI", "", "oy"),
    ("", "OOR", "", "aw r"), ("", "OOK", "", "uu k"), ("", "OOD", "", "uu d"), ("", "OOT", "", "uu t"),
    ("", "OO", "", "oo"), ("", "O", "E", "oh"), ("", "O", " ", "oh"), ("", "OA", "", "oh"),
    ("", "ON'T", "", "oh n t"), ("C", "O", "N", "ah"), ("", "O", "NG", "aw"), (" :^", "O", "N", "uh"),
    ("I", "ON", "", "uh n"), ("#:", "ON", " ", "uh n"), ("#^", "ON", "", "uh n"), ("", "O", "ST ", "oh"),
    ("", "OF", "^", "aw f"), ("", "OTHER", "", "uh dh er"), ("", "OSS", " ", "aw s"), ("#:^", "OM", "", "uh m"),
    ("", "O", "", "ah"),

    ("", "PH", "", "f"), ("", "POW", "", "p ow"), ("P", "P", "", ""), ("", "P", "", "p"),

    ("", "QUAR", "", "k w aw r"), ("", "QU", "", "k w"), ("", "Q", "", "k"),

    (" ", "RE", "^#", "r ee"), ("R", "R", "", ""), ("", "R", "", "r"),

    ("", "SH", "", "sh"), ("#", "SION", "", "zh uh n"), ("", "SOME", "", "s uh m"), ("#", "SUR", "#", "zh er"),
    ("", "SUR", "#", "sh er"), ("#", "SU", "#", "zh oo"), ("#", "SSU", "#", "sh oo"), ("#", "SED", " ", "z d"),
    ("#", "S", "#", "z"), ("^", "SION", "", "sh uh n"), ("", "S", "S", ""), (".", "S", " ", "z"),
    ("#:.E", "S", " ", "z"), ("#:^##", "S", " ", "z"), ("#:^#", "S", " ", "s"), ("U", "S", " ", "s"),
    (" :#", "S", " ", "z"), (" ", "SCH", "", "s k"), ("", "S", "C+", ""), ("#", "SM", "", "z m"),
    ("", "S", "", "s"),

    ("", "THER", "", "dh er"), ("", "THROUGH", "", "th r oo"), ("", "TH", "", "th"), ("#:", "TED", " ", "t i d"),
    ("S", "TI", "#N", "ch"), ("", "TI", "O", "sh"), ("", "TI", "A", "sh"), ("", "TIEN", "", "sh uh n"),
    ("", "TUR", "#", "ch er"), ("", "TU", "A", "ch oo"), ("T", "T", "", ""), ("", "T", "", "t"),

    (" ", "UN", "I", "y oo n"), (" ", "UN", "", "uh n"), ("@", "UR", "#", "uu r"), ("", "UR", "#", "y uu r"),
    ("", "UR", "", "er"), ("", "U", "^ ", "uh"), ("", "U", "^^", "uh"), ("", "UY", "", "eye"),
    (" G", "U", "#", ""), ("G", "U", "%", ""), ("G", "U", "#", "w"), ("#N", "U", "", "y oo"),
    ("@", "U", "", "oo"), ("", "U", "", "y oo"),

    ("", "VIEW", "", "v y oo"), ("", "V", "", "v"),

    ("", "WA", "S", "w ah"), ("", "WA", "T", "w ah"), ("", "WHOL", "", "h oh l"), ("", "WHO", "", "h oo"),
    ("", "WH", "", "w"), ("", "WAR", "", "w aw r"), ("", "WOR", "^", "w er"), ("", "WR", "", "r"),
    ("", "W", "", "w"),

    ("", "X", "", "k s"),

    ("", "YOUNG", "", "y uh ng"), (" ", "Y", "", "y"), ("#:^", "Y", " ", "ee"), ("#:^", "Y", "I", "ee"),
    (" :", "Y", " ", "eye"), (" :", "Y", "#", "eye"), (" :", "Y", "^+:#", "i"), (" :", "Y", "^#", "eye"),
    ("", "Y", "", "i"),

    ("Z", "Z", "", ""), ("", "Z", "", "z"),
];

fn vowel(letter: u8) -> bool {
    b"AEIOUY".contains(&letter)
}

fn consonant(letter: u8) -> bool {
    letter.is_ascii_uppercase() && !vowel(letter)
}

/// One of `two` letters together or of `one` alone, ending at `end`: how many letters.
fn ends_with(text: &[u8], end: usize, two: &[&[u8]], one: &[u8]) -> Option<usize> {
    if end >= 2 && two.contains(&&text[end - 2..end]) {
        Some(2)
    } else {
        (end >= 1 && one.contains(&text[end - 1])).then_some(1)
    }
}

/// Whether the letters that end at `end` are what a rule wants before its own.
fn before(text: &[u8], mut end: usize, wanted: &str) -> bool {
    for symbol in wanted.bytes().rev() {
        let one = |fits: &dyn Fn(u8) -> bool| end > 0 && fits(text[end - 1]);
        let taken = match symbol {
            b'#' if one(&vowel) => text[..end].iter().rev().take_while(|letter| vowel(**letter)).count(),
            b':' => text[..end].iter().rev().take_while(|letter| consonant(**letter)).count(),
            b'^' if one(&consonant) => 1,
            b'.' if one(&|letter| b"BDVGJLMNRWZ".contains(&letter)) => 1,
            b'+' if one(&|letter| b"EIY".contains(&letter)) => 1,
            b'@' => match ends_with(text, end, &[b"TH", b"CH", b"SH"], b"TSRDLZNJ") {
                Some(taken) => taken,
                None => return false,
            },
            b'&' => match ends_with(text, end, &[b"CH", b"SH"], b"SCGZXJ") {
                Some(taken) => taken,
                None => return false,
            },
            b'#' | b'^' | b'.' | b'+' => return false,
            letter if one(&|other| other == letter) => 1,
            _ => return false,
        };
        end -= taken;
    }
    true
}

/// Whether the letters from `start` on are what a rule wants after its own.
fn after(text: &[u8], mut start: usize, wanted: &str) -> bool {
    for symbol in wanted.bytes() {
        let rest = &text[start..];
        let one = |fits: &dyn Fn(u8) -> bool| rest.first().is_some_and(|letter| fits(*letter));
        let taken = match symbol {
            b'#' if one(&vowel) => rest.iter().take_while(|letter| vowel(**letter)).count(),
            b':' => rest.iter().take_while(|letter| consonant(**letter)).count(),
            b'^' if one(&consonant) => 1,
            b'.' if one(&|letter| b"BDVGJLMNRWZ".contains(&letter)) => 1,
            b'+' if one(&|letter| b"EIY".contains(&letter)) => 1,
            b'%' => {
                match ["ELY", "ING", "ER", "ES", "ED", "E"].iter().find(|ending| rest.starts_with(ending.as_bytes())) {
                    Some(ending) => ending.len(),
                    None => return false,
                }
            }
            b'#' | b'^' | b'.' | b'+' => return false,
            letter if one(&|other| other == letter) => 1,
            _ => return false,
        };
        start += taken;
    }
    true
}

/// The sounds of a word, by its spelling.
pub fn read(word: &str) -> Vec<Sound> {
    // A space at each end stands for the start and the end of the word.
    let text: Vec<u8> = format!(" {} ", word.to_ascii_uppercase()).into_bytes();
    let mut sounds = Vec::new();
    let mut at = 1;
    while at + 1 < text.len() {
        let fits = |(left, letters, right, _): &&Rule| {
            text[at..].starts_with(letters.as_bytes())
                && before(&text, at, left)
                && after(&text, at + letters.len(), right)
        };
        match RULES.iter().find(fits) {
            Some((_, letters, _, said)) => {
                sounds.extend(said.split_whitespace().map(sound));
                at += letters.len();
            }
            // What is not a letter has no sound.
            None => at += 1,
        }
    }
    sounds
}
