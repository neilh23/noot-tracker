use noot_sung::{Reading, by_rule, read, spelled, spelled_out, syllables, typed};
use std::collections::BTreeMap;

fn reading(text: &str) -> Reading {
    read(text, &BTreeMap::new())
}

/// The words of a line as they are shown under it: "h uh - l oh".
fn words(text: &str) -> Vec<String> {
    reading(text).words.iter().map(|word| spelled_out(&word.syllables)).collect()
}

/// The notes of a line as (letters, sounds, steps, pitch at the start, pitch at the end).
/// A silence has no letters and no sounds. A note that is held has no steps.
type Sung = (String, String, Option<f32>, Option<f32>, Option<f32>);

fn sung(text: &str) -> Vec<Sung> {
    let note = |note: &noot_sung::Note| {
        let (from, to) = (note.pitch.map(|pitch| pitch.0), note.pitch.map(|pitch| pitch.1));
        (note.letters.clone(), spelled(&note.sounds), note.steps, from, to)
    };
    reading(text).notes.iter().map(note).collect()
}

fn note(letters: &str, sounds: &str, steps: f32, from: f32, to: f32) -> Sung {
    (letters.into(), sounds.into(), Some(steps), Some(from), Some(to))
}

fn silence(steps: f32, at: f32) -> Sung {
    (String::new(), String::new(), Some(steps), Some(at), Some(at))
}

const C4: f32 = 60.0;
const D4: f32 = 62.0;
const E4: f32 = 64.0;
const F4: f32 = 65.0;
const G4: f32 = 67.0;

// ---- Words to sounds

#[test]
fn a_word_is_said_as_the_dictionary_has_it() {
    assert_eq!(words("Hello, my name is"), ["h uh - l oh", "m eye", "n ay m", "i z"]);
    assert_eq!(words("he"), ["h ee"], "the he of hello is not said like the word he");
    assert_eq!(words("singing around"), ["s i ng - i ng", "er - ow n d"]);
}

#[test]
fn the_sounds_that_are_sung_without_words_are_known() {
    assert_eq!(words("ooh aah ah oh ee eh"), ["oo", "ah", "ah", "oh", "ee", "e"]);
    assert_eq!(words("la na da doo mm hmm"), ["l ah", "n ah", "d ah", "d oo", "m", "h m"]);
    assert_eq!(words("Oooooooh Aaaaah laaa"), ["oo", "ah", "l ah"], "a word that is drawn out is the same word");
    let none: [&noot_sung::Word; 0] = [];
    assert_eq!(reading("ooh aah laaa mm").words.iter().filter(|word| word.by_rule).collect::<Vec<_>>(), none);
}

#[test]
fn a_word_the_dictionary_does_not_have_is_read_by_its_spelling_and_says_so() {
    let miku = &reading("Miku").words[0];
    assert_eq!((spelled_out(&miku.syllables).as_str(), miku.by_rule), ("m eye - k y oo", true));
    assert_eq!(spelled_out(&by_rule("noot")), "n uu t");
    assert_eq!(spelled_out(&by_rule("zorblat")), "z aw r - b l a t");
    assert!(!reading("hello").words[0].by_rule);
}

#[test]
fn a_word_that_was_put_right_is_said_as_it_was_typed_wherever_it_is_written() {
    let put_right = BTreeMap::from([("miku".to_owned(), "m ee - k oo".to_owned())]);
    let reading = read("Miku and MIKU", &put_right);
    let said: Vec<String> = reading.words.iter().map(|word| spelled_out(&word.syllables)).collect();
    assert_eq!(said, ["m ee - k oo", "uh n d", "m ee - k oo"]);
    assert!(!reading.words[0].by_rule);
}

#[test]
fn sounds_are_typed_in_plain_letters_with_a_hyphen_where_a_syllable_starts() {
    assert_eq!(spelled_out(&typed("m ee - k oo")), "m ee - k oo");
    assert_eq!(spelled_out(&typed("m ee k oo")), "m ee - k oo", "with no hyphen the syllables are worked out");
    assert_eq!(spelled_out(&typed("m xx ee")), "m ee", "what is not a sound is left out");
    assert_eq!(words("/m ee - k oo/ /sh/"), ["m ee - k oo", "sh"], "between slashes in a line");
    assert_eq!(words("/m ee/and"), ["m ee", "uh n d"], "letters straight after the closing slash are a word");
    assert_eq!(words("/m ee/'/sh/"), ["m ee", "sh"], "and an apostrophe there is nothing");
}

#[test]
fn the_consonants_between_two_vowels_go_to_the_second_if_they_can_start_a_syllable() {
    let cut = |sounds: &str| spelled_out(&syllables(&typed(sounds).concat()));
    assert_eq!(cut("h uh l oh"), "h uh - l oh");
    assert_eq!(cut("e k s t r uh"), "e k - s t r uh", "extra");
    assert_eq!(cut("s i ng i ng"), "s i ng - i ng", "no syllable starts with ng");
    assert_eq!(cut("a ng k er"), "a ng - k er", "anchor");
    assert_eq!(cut("n ay m"), "n ay m");
}

// ---- Marks

#[test]
fn the_phrase_of_the_brief_is_sixteen_steps() {
    let line = "He[C4:3]llo[E4:1], my[C4:2] name[G4:2] is[D4:1] [:3]Miku[E4-F4:3]";
    let put_right = BTreeMap::from([("miku".to_owned(), "m ee - k oo".to_owned())]);
    let reading = read(line, &put_right);
    assert_eq!(reading.length(), (16.0, false), "every piece has a length, so none is held");
    assert_eq!(reading.before, reading.notes.len());
    let notes: Vec<Sung> = reading
        .notes
        .iter()
        .map(|n| (n.letters.clone(), spelled(&n.sounds), n.steps, n.pitch.map(|p| p.0), n.pitch.map(|p| p.1)))
        .collect();
    let wanted = [
        note("He", "h uh", 3.0, C4, C4),
        note("llo", "l oh", 1.0, E4, E4),
        silence(1.0, E4),
        note("my", "m eye", 2.0, C4, C4),
        note("name", "n ay m", 2.0, G4, G4),
        note("is", "i z", 1.0, D4, D4),
        silence(3.0, D4),
        // Two syllables share the three steps, and the slide runs across both.
        note("Mi", "m ee", 1.5, E4, 64.5),
        note("ku", "k oo", 1.5, 64.5, F4),
    ];
    assert_eq!(notes, wanted);
}

#[test]
fn a_piece_with_no_mark_has_the_pitch_of_the_piece_before_and_a_step_for_each_syllable() {
    let notes = sung("La[G4:2] hello[:4] la");
    assert_eq!(notes[0], note("La", "l ah", 2.0, G4, G4));
    assert_eq!(notes[1], note("he", "h uh", 2.0, G4, G4), "four steps shared by two syllables");
    assert_eq!(notes[2], note("llo", "l oh", 2.0, G4, G4));
    assert_eq!(notes[3], ("la".into(), "l ah".into(), None, Some(G4), Some(G4)), "the last has no length: it is held");

    // Before the first mark there is no pitch: the line is sung at the root note.
    assert_eq!(sung("hello[:2]")[0], ("he".into(), "h uh".into(), Some(1.0), None, None));
}

#[test]
fn the_forms_of_a_mark() {
    assert_eq!(sung("la[C4:3]")[0], note("la", "l ah", 3.0, C4, C4));
    assert_eq!(sung("la[F#3:1.5]")[0], note("la", "l ah", 1.5, 54.0, 54.0));
    assert_eq!(sung("la[Bb4:1]")[0], note("la", "l ah", 1.0, 70.0, 70.0));
    assert_eq!(sung("la[E4-F4:3]")[0], note("la", "l ah", 3.0, E4, F4));
    assert_eq!(sung("la[C4] la[:1]")[0], note("la", "l ah", 1.0, C4, C4), "a pitch alone has the usual length");
    // A mark that cannot be read is not an error: what can be read of it is used.
    assert_eq!(sung("la[H9:2]")[0], ("la".into(), "l ah".into(), Some(2.0), None, None));
    assert_eq!(sung("la[C4:x] la[:1]")[0], note("la", "l ah", 1.0, C4, C4));
}

#[test]
fn a_space_is_no_gap_and_a_comma_or_a_full_stop_is_one_step() {
    let steps = |text: &str| reading(text).length().0;
    assert_eq!(steps("la[:1] la[:1]"), 2.0);
    assert_eq!(steps("la[:1], la[:1]"), 3.0);
    assert_eq!(steps("la[:1]. la[:1]"), 3.0);
    assert_eq!(steps("la[:1] [:3]la[:1]"), 5.0, "a mark after a space is a silence of that length");
    assert_eq!(steps("la[:1], [:3]la[:1]"), 5.0, "after a comma it is the length of the comma");
}

#[test]
fn the_singer_takes_a_breath_at_a_comma_and_at_no_other_mark() {
    let breaths = |text: &str| reading(text).notes.iter().map(|note| note.breath).collect::<Vec<bool>>();
    assert_eq!(breaths("la, la"), [false, true, false]);
    assert_eq!(breaths("la,[:4] la"), [false, true, false], "however long the comma is");
    for silent in ["la. la", "la; la", "la! la", "la? la", "la [:2]la"] {
        assert_eq!(breaths(silent), [false, false, false], "{silent}");
    }
    assert_eq!(breaths("/l ah , l ah/"), [false, false], "between slashes a comma is not read");
}

#[test]
fn a_syllable_with_more_than_one_mark_is_sung_across_those_notes() {
    // "name" is one syllable. Its vowel is carried from the first note to the second, and
    // the m that ends it is at the end of the second.
    assert_eq!(sung("na[C4:1]me[D4:1]"), [note("na", "n ay", 1.0, C4, C4), note("me", "ay m", 1.0, D4, D4)]);
    let three = sung("na[C4:1]m[D4:1]e[E4:2]");
    assert_eq!(three, [note("na", "n ay", 1.0, C4, C4), note("m", "ay", 1.0, D4, D4), note("e", "ay m", 2.0, E4, E4)]);
}

// ---- Holding and letting go

#[test]
fn round_brackets_hold_what_is_sung_when_the_key_is_let_go() {
    let reading = reading("Ooh(Aah)");
    assert_eq!(reading.before, 1);
    assert_eq!(reading.length(), (0.0, true));
    let notes = sung("Ooh(Aah)");
    assert_eq!(notes[0], ("Ooh".into(), "oo".into(), None, None, None), "held for as long as the key is");
    assert_eq!(notes[1], ("Aah".into(), "ah".into(), Some(0.0), None, None), "it dies away from its start");
    assert_eq!(sung("Ooh(Aah[G4])")[1], note("Aah", "ah", 0.0, G4, G4), "with a mark of its own");
    assert_eq!(sung("Ooh(Aah[G4:2])")[1], note("Aah", "ah", 2.0, G4, G4), "or for a length, and then it dies away");
}

#[test]
fn the_last_piece_is_held_if_it_has_no_length_or_round_brackets_follow_it() {
    assert_eq!(reading("La").length(), (0.0, true));
    assert_eq!(reading("Love").length(), (0.0, true));
    assert_eq!(reading("Hel[C4:2]lo[E4]").length(), (2.0, true), "hel for two steps, then lo is held");
    assert_eq!(reading("la[C4:2]").length(), (2.0, false), "every piece has a length: it plays to its end");
    assert_eq!(reading("All[E4:2] a[D4:1]round[C4](you)").length(), (3.0, true));
    assert_eq!(reading("la[C4:2](you)").length(), (0.0, true), "held though it has a length");
}

// ---- The numbers a module is handed

#[test]
fn the_notes_are_handed_to_a_module_as_numbers() {
    use noot_module_api::sung::{AT_THE_ROOT, BREATH, FIELDS, FIRST, FROM, HELD, NAMES, SOUNDS, STEPS, TO, VOWEL};
    let numbers = reading("name[E4-F4:3], la").numbers();
    let rows: Vec<&[f64]> = numbers.chunks(FIELDS).collect();
    assert_eq!(rows.len(), 3);
    assert_eq!((rows[0][STEPS], rows[0][FROM], rows[0][TO]), (3.0, 64.0, 65.0));
    assert_eq!((rows[0][SOUNDS], rows[0][VOWEL]), (3.0, 1.0), "n ay m: the ay is held");
    let names: Vec<&str> = rows[0][FIRST..FIRST + 3].iter().map(|sound| NAMES[*sound as usize]).collect();
    assert_eq!(names, ["n", "ay", "m"]);
    assert_eq!((rows[1][STEPS], rows[1][SOUNDS]), (1.0, BREATH), "the comma is a silence with a breath in it");
    let silent = reading("la. la").numbers();
    assert_eq!((silent[FIELDS + STEPS], silent[FIELDS + SOUNDS]), (1.0, 0.0), "the full stop is a silence");
    assert_eq!((rows[2][STEPS], rows[2][FROM]), (HELD, 65.0));
    assert_eq!(reading("la").numbers()[FROM], AT_THE_ROOT);
}
