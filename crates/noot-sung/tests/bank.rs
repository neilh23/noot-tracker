//! Reading a line for a voice bank: which pieces of the bank each note is sung with.

use noot_module_api::sung;
use noot_sung::Language;
use noot_sung::bank::{Kind, Names, read};
use std::collections::BTreeMap;

/// A bank of Japanese syllables, as such banks name their pieces: a syllable, the join from
/// one vowel to the next, a vowel that starts from silence ("- a"), and one that ends in
/// silence ("a -") or in a breath out. Some names are in kana. It has a second, soft voice.
fn japanese() -> Names {
    let usual = [
        "- a", "- i", "a", "i", "u", "e", "o", "ka", "か", "ze", "ni", "ho", "shi", "tsu", "kya", "n", "a i", "o n",
        "a -", "a 息", "- お",
    ];
    let soft = ["a", "ka"];
    let all: Vec<(&str, usize)> =
        usual.iter().map(|name| (*name, 0)).chain(soft.iter().map(|name| (*name, 1))).collect();
    Names::new(&all)
}

/// A bank of English sounds, which writes them as one bank that is much used does: "- hV" is
/// "huh" from silence, "V loU" is the join from "uh" to "low", and "NT-" is "ngth" at an end.
fn english() -> Names {
    let names = [
        "- hV", "hV", "V loU", "loU", "- s", "st", "tr", "ri", "i t-", "NT-", "- h@", "@ wE", "wE", "E l-", "- dO",
        "O g-", "O g", "g{", "{ t-", "- A", "- I", "bU", "ku", "3 d", "eI", "aI", "OI", "aU",
    ];
    Names::new(&names.map(|name| (name, 0)))
}

#[test]
fn the_name_of_a_piece_says_whether_it_has_a_sound_that_a_note_is_held_on() {
    fn no_vowel<'a>(names: &[&'a str]) -> Vec<&'a str> {
        let bank = Names::new(&names.iter().map(|name| (*name, 0)).collect::<Vec<_>>());
        (0..names.len()).filter(|piece| bank.has_no_vowel(*piece as u32)).map(|piece| names[piece]).collect()
    }
    // Japanese: a note is held on "n" by itself as on a vowel. A breath has nothing to hold.
    assert_eq!(no_vowel(&["a", "i", "u", "e", "o", "ka", "n", "a n", "a -", "息", "- 息"]), ["息", "- 息"]);
    // English: these are consonants and nothing else.
    let english = ["- hV", "V l", "l d-", "s t-", "- st", "z", "I N", "i", "I", "E", "{", "A", "O", "U", "u"];
    assert_eq!(no_vowel(&english), ["l d-", "s t-", "- st", "z"]);
    // Names that are not read do not say.
    assert!(no_vowel(&["one", "two", "three"]).is_empty());
}

/// Each note of a line: the letters it was written with, and the names of its pieces with the
/// one that is held in square brackets.
fn sung_in(names: &Names, voice: usize, text: &str, alone: bool, language: Language) -> Vec<(String, String)> {
    let sung = read(text, &BTreeMap::new(), names, voice, alone, language);
    let shown = |(n, (pieces, held)): (usize, &(Vec<u32>, usize))| {
        let name = |(at, piece): (usize, &u32)| match at == *held {
            true => format!("[{}]", names.name(*piece)),
            false => names.name(*piece).to_owned(),
        };
        (sung.reading.notes[n].letters.clone(), pieces.iter().enumerate().map(name).collect::<Vec<_>>().join(" + "))
    };
    sung.pieces.iter().enumerate().map(shown).collect()
}

fn sung_by(names: &Names, voice: usize, text: &str, alone: bool) -> Vec<(String, String)> {
    sung_in(names, voice, text, alone, Language::OfTheBank)
}

fn sung(names: &Names, text: &str) -> Vec<(String, String)> {
    sung_by(names, 0, text, false)
}

fn notes(expected: &[(&str, &str)]) -> Vec<(String, String)> {
    expected.iter().map(|(letters, pieces)| ((*letters).to_owned(), (*pieces).to_owned())).collect()
}

#[test]
fn the_kind_of_a_bank_is_worked_out_from_the_names_of_its_pieces() {
    assert_eq!(japanese().kind(), Kind::Japanese);
    assert_eq!(english().kind(), Kind::English);
    // Another way to write English sounds, with a space between them.
    let spaced = ["k ae", "ae t", "- k", "t -", "b iy", "ih t", "eh d", "aa r", "ao l", "uw -", "ah p", "er -", "ey"];
    assert_eq!(Names::new(&spaced.map(|name| (name, 0))).kind(), Kind::English);
    assert_eq!(Names::new(&[("zap", 0), ("boing", 0), ("whoosh 2", 0)]).kind(), Kind::Other);
}

#[test]
fn japanese_is_read_a_syllable_at_a_time_from_latin_letters() {
    assert_eq!(sung(&japanese(), "kazeni"), notes(&[("ka", "[ka]"), ("ze", "[ze]"), ("ni", "[ni]")]));
    assert_eq!(sung(&japanese(), "ka ze ni"), sung(&japanese(), "kazeni"), "spaces between syllables change nothing");
    // "si" and "tu" are other ways to write "shi" and "tsu".
    assert_eq!(sung(&japanese(), "situ"), notes(&[("si", "[shi]"), ("tu", "[tsu]")]));
    // The line ends with the piece of the bank in which an "a" ends.
    assert_eq!(sung(&japanese(), "kyaka"), notes(&[("kya", "[kya]"), ("ka", "[ka] + a -")]));
}

#[test]
fn japanese_is_read_from_kana_as_from_latin_letters() {
    assert_eq!(sung(&japanese(), "かぜに"), notes(&[("か", "[ka]"), ("ぜ", "[ze]"), ("に", "[ni]")]));
    assert_eq!(sung(&japanese(), "カゼニ"), notes(&[("カ", "[ka]"), ("ゼ", "[ze]"), ("ニ", "[ni]")]));
    assert_eq!(sung(&japanese(), "きゃか"), notes(&[("きゃ", "[kya]"), ("か", "[ka] + a -")]));
}

#[test]
fn a_space_between_japanese_sounds_that_are_spelled_out_is_not_a_syllable() {
    assert_eq!(sung(&japanese(), "/ka ze/[:2]"), sung(&japanese(), "/kaze/[:2]"));
}

#[test]
fn a_vowel_starts_from_silence_and_goes_to_the_next_with_the_pieces_for_that() {
    assert_eq!(sung(&japanese(), "ai[:2]"), notes(&[("a", "[- a]"), ("i", "[a i]")]));
    // The bank has no join from "i" to "a": the "a" starts by itself.
    assert_eq!(sung(&japanese(), "ia[:2]"), notes(&[("i", "[- i]"), ("a", "[a] + a -")]));
    // A piece of the bank that is named in kana is found by its sound.
    assert_eq!(sung(&japanese(), "o[:2]"), notes(&[("o", "[- お]")]));
}

#[test]
fn the_n_at_the_end_of_a_japanese_syllable_is_a_note_of_its_own() {
    assert_eq!(sung(&japanese(), "hon[:2]"), notes(&[("ho", "[ho]"), ("n", "[o n]")]));
    assert_eq!(sung(&japanese(), "ほん[:2]"), notes(&[("ほ", "[ho]"), ("ん", "[o n]")]));
    assert_eq!(sung(&japanese(), "kan[:1]ka"), notes(&[("ka", "[ka]"), ("n", "[n]"), ("ka", "[ka] + a -")]));
}

#[test]
fn a_vowel_before_a_silence_ends_with_the_piece_for_that_and_before_a_comma_with_a_breath_out() {
    let japanese = japanese();
    assert_eq!(sung(&japanese, "a. a[:2]")[0], ("a".to_owned(), "[- a] + a -".to_owned()));
    assert_eq!(sung(&japanese, "a, a[:2]")[0], ("a".to_owned(), "[- a] + a 息".to_owned()));
    // A bank with no breath out ends the vowel as before any other silence.
    let plain = Names::new(&[("- a", 0), ("a -", 0), ("ka", 0)]);
    assert_eq!(sung(&plain, "a, a[:2]")[0], ("a".to_owned(), "[- a] + a -".to_owned()));
}

#[test]
fn where_each_note_sings_a_syllable_every_syllable_starts_from_silence() {
    let alone = sung_by(&japanese(), 0, "ai kazeni", true);
    assert_eq!(alone, notes(&[("a", "[- a]"), ("i", "[- i]"), ("ka", "[ka]"), ("ze", "[ze]"), ("ni", "[ni]")]));
}

#[test]
fn each_voice_of_a_bank_is_read_with_its_own_pieces() {
    assert_eq!(sung_by(&japanese(), 1, "ka[:2]", false), notes(&[("ka", "[ka]")]));
    let sung = read("ka[:2]", &BTreeMap::new(), &japanese(), 1, false, Language::OfTheBank);
    assert_eq!(sung.pieces[0].0, [22], "the piece of the soft voice, which is listed after those of the usual one");
    assert_eq!(japanese().of_voice(1), ["a", "ka"]);
}

#[test]
fn an_english_word_is_put_together_from_the_pieces_that_have_its_sounds() {
    // "hello" is "h uh - l oh": the second syllable starts in the vowel of the first.
    assert_eq!(sung(&english(), "hello[:2]"), notes(&[("he", "[- hV]"), ("llo", "[V loU]")]));
    // "street" is one syllable of five sounds, and each piece is joined to the next in a sound.
    assert_eq!(sung(&english(), "street[:2]"), notes(&[("street", "- s + st + tr + [ri] + i t-")]));
    assert_eq!(sung(&english(), "dog[:2] at[:2]"), notes(&[("dog", "[- dO] + O g"), ("at", "[g{] + { t-")]));
}

#[test]
fn where_each_note_sings_a_syllable_an_english_syllable_ends_as_it_does_before_a_silence() {
    let alone = sung_by(&english(), 0, "hello dog", true);
    assert_eq!(alone, notes(&[("he", "[- hV]"), ("llo", "[loU]"), ("dog", "[- dO] + O g-")]));
}

#[test]
fn where_a_bank_has_no_piece_for_a_sound_the_nearest_one_is_sung() {
    // No piece has "w" after "uh", but one has it after the vowel of "about", which is near.
    assert_eq!(sung(&english(), "huh[:1] well[:2]"), notes(&[("huh", "[- hV]"), ("well", "[@ wE] + E l-")]));
    // No piece at all has the "z" of "is": the rest of the word is sung.
    assert_eq!(sung(&english(), "is[:2]"), notes(&[("is", "[- I]")]));
}

#[test]
fn sounds_between_slashes_are_sung_by_an_english_bank_as_words_are() {
    let pieces = |text: &str| sung(&english(), text).into_iter().map(|(_, pieces)| pieces).collect::<Vec<_>>();
    assert_eq!(pieces("/h uh - l oh/[:2]"), pieces("hello[:2]"));
}

#[test]
fn the_name_of_a_piece_between_slashes_is_sung_as_that_piece() {
    assert_eq!(sung(&japanese(), "/a 息/[:2]"), notes(&[("a 息", "[a 息]")]));
    assert_eq!(sung(&english(), "/NT-/[:2] hello"), notes(&[("NT-", "[NT-]"), ("he", "[- hV]"), ("llo", "[V loU]")]));
}

#[test]
fn a_bank_of_another_kind_is_sung_by_the_names_of_its_pieces() {
    let other = Names::new(&[("zap", 0), ("boing", 0), ("whoosh 2", 0)]);
    assert_eq!(
        sung(&other, "zap boing[:2] /whoosh 2/"),
        notes(&[("zap", "[zap]"), ("boing", "[boing]"), ("whoosh 2", "[whoosh 2]")])
    );
    assert_eq!(sung(&other, "zap hello"), notes(&[("zap", "[zap]")]), "a word that is no piece is not sung");
}

#[test]
fn the_marks_of_a_line_mean_what_they_do_for_any_singer() {
    let sung = read("ka[C4:3]ze[E4:1], ni", &BTreeMap::new(), &japanese(), 0, false, Language::OfTheBank);
    let note = |n: usize| (sung.reading.notes[n].steps, sung.reading.notes[n].pitch, sung.reading.notes[n].breath);
    assert_eq!(note(0), (Some(3.0), Some((60.0, 60.0)), false));
    assert_eq!(note(1), (Some(1.0), Some((64.0, 64.0)), false));
    assert_eq!(note(2), (Some(1.0), Some((64.0, 64.0)), true), "the comma is a pause with a breath");
    assert_eq!(note(3).0, None, "the last note is held for as long as the key is");
}

#[test]
fn the_module_is_handed_the_numbers_of_the_pieces_in_place_of_sounds() {
    let sung = read("street[:2], a", &BTreeMap::new(), &english(), 0, false, Language::OfTheBank);
    let numbers = sung.numbers(|piece| 100.0 + piece as f64);
    let rows: Vec<&[f64]> = numbers.chunks(sung::FIELDS).collect();
    assert_eq!(rows.len(), 3);
    assert_eq!((rows[0][sung::STEPS], rows[0][sung::SOUNDS], rows[0][sung::VOWEL]), (2.0, 5.0, 3.0));
    assert_eq!(rows[0][sung::FIRST..sung::FIRST + 5], [104.0, 105.0, 106.0, 107.0, 108.0]);
    assert_eq!(rows[1][sung::SOUNDS], sung::BREATH);
    assert_eq!((rows[2][sung::SOUNDS], rows[2][sung::FIRST]), (1.0, 119.0));
}

#[test]
fn a_slot_with_no_words_sings_an_open_vowel() {
    assert_eq!(sung(&japanese(), japanese().with_no_words(Language::OfTheBank)), notes(&[("a", "[- a] + a -")]));
    assert_eq!(sung(&english(), english().with_no_words(Language::OfTheBank)), notes(&[("aah", "[- A]")]));
}

/// A bank with the plain syllables of Japanese, each by itself, and nothing else.
fn plain_japanese() -> Names {
    let names = [
        "a", "i", "u", "e", "o", "ka", "ki", "ku", "ke", "ko", "sa", "shi", "su", "se", "so", "ta", "chi", "tsu", "te",
        "to", "na", "ni", "nu", "ne", "no", "ha", "hi", "fu", "he", "ho", "ma", "mi", "mu", "me", "mo", "ya", "yu",
        "yo", "ra", "ri", "ru", "re", "ro", "wa", "n", "ga", "gi", "gu", "ge", "go", "za", "ji", "zu", "ze", "zo",
        "da", "de", "do", "ba", "bi", "bu", "be", "bo", "pa", "pi", "pu", "pe", "po",
    ];
    Names::new(&names.map(|name| (name, 0)))
}

/// A line as a bank sings it with its words in a language.
fn sung_as(names: &Names, language: Language, text: &str) -> Vec<(String, String)> {
    sung_in(names, 0, text, false, language)
}

#[test]
fn a_japanese_bank_sings_english_words_with_the_syllables_that_are_nearest_to_them() {
    let english = |text: &str| sung_as(&plain_japanese(), Language::English, text);
    // Each syllable of a word is still one note. A note has several pieces, and holds one.
    assert_eq!(english("street light"), notes(&[("street", "su + to + [ri] + to"), ("light", "[ra] + i + to")]));
    assert_eq!(english("I love you"), notes(&[("I", "[a] + i"), ("love", "[ra] + bu"), ("you", "[yu]")]));
    assert_eq!(english("sing a song"), notes(&[("sing", "[shi] + n"), ("a", "[a]"), ("song", "[so] + n")]));
    assert_eq!(english("thank"), notes(&[("thank", "[sa] + n + ku")]));
    assert_eq!(english("hmm"), notes(&[("hmm", "[n]")]));
    // As the bank is, the same letters are Japanese syllables.
    let as_the_bank = sung_as(&plain_japanese(), Language::OfTheBank, "sing a song");
    assert_eq!(as_the_bank.len(), 5, "si n ga so n: {as_the_bank:?}");
    assert_eq!(sung_as(&plain_japanese(), Language::Japanese, "sing a song"), as_the_bank);
}

#[test]
fn a_japanese_bank_sings_the_syllables_it_has_for_english_sounds_and_the_plain_ones_where_it_has_not() {
    // "fire" is "fa i" with a bank that has "fa", and "cute" is "kyu to" with one that has "kyu".
    let more = ["a", "i", "to", "fa", "kyu", "ha", "ku", "yu"];
    let more = Names::new(&more.map(|name| (name, 0)));
    assert_eq!(sung_as(&more, Language::English, "fire"), notes(&[("fi", "[fa] + i"), ("re", "[a]")]));
    assert_eq!(sung_as(&more, Language::English, "cute"), notes(&[("cute", "[kyu] + to")]));
    let plain = |text: &str| sung_as(&plain_japanese(), Language::English, text);
    assert_eq!(plain("fire"), notes(&[("fi", "[ha] + i"), ("re", "[a]")]));
    assert_eq!(plain("cute"), notes(&[("cute", "ku + [yu] + to")]));
}

#[test]
fn kana_and_the_names_of_pieces_are_japanese_whatever_the_language_of_the_words_is() {
    let english = |text: &str| sung_as(&plain_japanese(), Language::English, text);
    assert_eq!(english("かぜ time"), notes(&[("か", "[ka]"), ("ぜ", "[ze]"), ("time", "[ta] + i + mu")]));
    assert_eq!(english("/ze/ time"), notes(&[("ze", "[ze]"), ("time", "[ta] + i + mu")]));
    // In Latin letters and with no slashes, "ze" is an English word, said "zee".
    assert_eq!(english("ze"), notes(&[("ze", "[ji]")]));
}

#[test]
fn a_bank_with_two_names_for_one_japanese_syllable_means_two_sounds_by_them() {
    // "di" is another way to write "ji", and "la" is one to write "ra". A bank that has both of
    // a pair has recorded two sounds: a "d" before an "i", and the "l" of English.
    let both = Names::new(&["di", "ji", "du", "zu", "la", "ra", "ti", "chi", "do"].map(|name| (name, 0)));
    let japanese = notes(&[("ji", "[ji]"), ("zu", "[zu]"), ("ra", "[ra]"), ("chi", "[chi]")]);
    assert_eq!(sung(&both, "ji zu ra chi"), japanese);
    assert_eq!(
        sung(&both, "じ ず ら ち").iter().map(|note| &note.1).collect::<Vec<_>>(),
        ["[ji]", "[zu]", "[ra]", "[chi]"]
    );
    // In the words of a line they are still the Japanese syllable. By name they are the piece.
    assert_eq!(sung(&both, "di /di/"), notes(&[("di", "[ji]"), ("di", "[di]")]));
    // English words are sung with them.
    let english = sung_as(&both, Language::English, "did do la tea");
    assert_eq!(english, notes(&[("did", "[di] + do"), ("do", "[du]"), ("la", "[la]"), ("tea", "[ti]")]));
    // A bank that has one name of a pair only means the Japanese syllable by it.
    let one = Names::new(&["di", "du", "la", "ti"].map(|name| (name, 0)));
    let japanese = notes(&[("ji", "[di]"), ("zu", "[du]"), ("ra", "[la]"), ("chi", "[ti]")]);
    assert_eq!(sung(&one, "ji zu ra chi"), japanese);
}

#[test]
fn a_join_of_the_bank_is_used_for_the_syllables_of_an_english_word_too() {
    // This bank has the join from "a" to "i", and "my" is "ma i".
    let joins = Names::new(&[("ma", 0), ("i", 0), ("a i", 0)]);
    assert_eq!(sung_as(&joins, Language::English, "my"), notes(&[("my", "[ma] + a i")]));
}

#[test]
fn an_english_bank_sings_japanese_syllables_with_its_own_sounds() {
    let japanese = |text: &str| sung_as(&english(), Language::Japanese, text);
    assert_eq!(japanese("a ku ri"), notes(&[("a", "[- A]"), ("ku", "[ku]"), ("ri", "[ri]")]));
    // Kana is Japanese with no switch, and the English words beside it are still English.
    let mixed = sung_as(&english(), Language::OfTheBank, "あくり low");
    assert_eq!(mixed, notes(&[("あ", "[- A]"), ("く", "[ku]"), ("り", "[ri]"), ("low", "[loU]")]));
    assert_eq!(sung_as(&english(), Language::English, "low"), sung(&english(), "low"));
}

#[test]
fn a_bank_reads_its_words_as_its_own_language_until_another_is_chosen() {
    assert_eq!(japanese().reads(Language::OfTheBank), Kind::Japanese);
    assert_eq!(japanese().reads(Language::English), Kind::English);
    assert_eq!(english().reads(Language::OfTheBank), Kind::English);
    assert_eq!(english().reads(Language::Japanese), Kind::Japanese);
    // A slot with no words sings an open vowel, written in the language of the words.
    assert_eq!(plain_japanese().with_no_words(Language::English), "aah");
    let no_words = sung_as(&plain_japanese(), Language::English, plain_japanese().with_no_words(Language::English));
    assert_eq!(no_words, notes(&[("aah", "[a]")]));
    // The names of a bank that are not read stay names of pieces.
    let other = Names::new(&[("zap", 0), ("boing", 0), ("whoosh 2", 0)]);
    assert_eq!(other.reads(Language::English), Kind::Other);
    // The switch of a module is 0 for the language of the bank, 1 for English, 2 for Japanese.
    assert_eq!([0.0, 1.0, 2.0].map(Language::of), [Language::OfTheBank, Language::English, Language::Japanese]);
}
