//! The names of the 12 notes. A note between two letters has two names: a sharp and a flat.

/// The seven letters from C, each with its note.
const LETTERS: [(char, u8); 7] = [('C', 0), ('D', 2), ('E', 4), ('F', 5), ('G', 7), ('A', 9), ('B', 11)];

/// How many sharps a note has when it is named on a letter, counted from C. Below 0 it is
/// that many flats.
pub fn marks(letter: usize, note: u8) -> i32 {
    (note as i32 - LETTERS[letter % 7].1 as i32 + 6).rem_euclid(12) - 6
}

/// The name of a note on a letter: note 6 is "F#" on letter 3 and "Gb" on letter 4.
pub fn on_letter(letter: usize, note: u8) -> String {
    let marks = marks(letter, note);
    let mark = if marks < 0 { "b" } else { "#" };
    format!("{}{}", LETTERS[letter % 7].0, mark.repeat(marks.unsigned_abs() as usize))
}

/// The letter to name a note on. A note with a letter of its own is named on it. One between
/// two letters is the sharp of the lower or the flat of the higher: whichever costs less,
/// and the flat only if `flat` when they cost the same.
pub fn letter_for(note: u8, flat: bool, cost: impl Fn(usize) -> u32) -> usize {
    if let Some(own) = LETTERS.iter().position(|(_, natural)| *natural == note % 12) {
        return own;
    }
    let lower = LETTERS.iter().rposition(|(_, natural)| *natural < note % 12).unwrap_or(0);
    let (sharp, as_flat) = (cost(lower), cost(lower + 1));
    if as_flat < sharp || (as_flat == sharp && flat) { lower + 1 } else { lower }
}

/// Reads the name of a note from the start of a text: the note, and the rest of the text.
pub fn read_note(text: &str) -> Option<(u8, &str)> {
    let mut rest = text.chars();
    let letter = rest.next()?.to_ascii_uppercase();
    let &(_, mut note) = LETTERS.iter().find(|(name, _)| *name == letter)?;
    let mut rest = rest.as_str();
    loop {
        match rest.chars().next() {
            Some('#') => note += 1,
            Some('b') => note += 11,
            _ => return Some((note % 12, rest)),
        }
        rest = &rest[1..];
    }
}
