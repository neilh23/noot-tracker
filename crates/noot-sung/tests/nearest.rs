//! English syllables as the Japanese syllables that are nearest to them, so that a singer
//! who has only Japanese syllables can sing English words roughly.

use noot_sung::nearest_japanese;

/// A syllable of English, by its sounds, as a singer sings it who has the plain syllables of
/// Japanese and no others: "ka" and "chi", but no "ti" and no "she". The syllable that is
/// held for the note is in capitals.
fn plain(before: &[&str], vowel: &str, after: &[&str]) -> String {
    said(before, Some(vowel), after, |_, _| false)
}

fn said(before: &[&str], vowel: Option<&str>, after: &[&str], has: impl Fn(&str, char) -> bool) -> String {
    let (syllables, held) = nearest_japanese(before, vowel, after, has);
    let written = |(n, (consonant, vowel)): (usize, &(String, Option<char>))| {
        let letters = vowel.map_or("n".to_string(), |vowel| format!("{consonant}{vowel}"));
        if n == held { letters.to_uppercase() } else { letters }
    };
    syllables.iter().enumerate().map(written).collect::<Vec<_>>().join(" ")
}

#[test]
fn a_consonant_and_a_vowel_are_the_syllable_with_the_nearest_vowel() {
    assert_eq!(plain(&["k"], "ah", &[]), "KA");
    assert_eq!(plain(&["m"], "ee", &[]), "MI");
    assert_eq!(plain(&["n"], "oo", &[]), "NU");
    assert_eq!(plain(&["b"], "e", &[]), "BE");
    assert_eq!(plain(&["g"], "aw", &[]), "GO");
    // The vowels that Japanese has not are sung as "a".
    assert_eq!(plain(&["k"], "uh", &[]), "KA");
    assert_eq!(plain(&["h"], "er", &[]), "HA");
    assert_eq!(plain(&[], "a", &[]), "A");
}

#[test]
fn a_vowel_that_glides_is_two_vowels_and_the_first_is_held() {
    assert_eq!(plain(&["m"], "eye", &[]), "MA i");
    assert_eq!(plain(&["d"], "ay", &[]), "DE i");
    assert_eq!(plain(&["n"], "ow", &[]), "NA u");
    assert_eq!(plain(&["b"], "oy", &[]), "BO i");
    assert_eq!(plain(&["g"], "oh", &[]), "GO", "a long o, and no glide");
}

#[test]
fn a_consonant_with_no_vowel_after_it_gets_one() {
    // "street": "u" after most consonants, and "o" after "t" and "d".
    assert_eq!(plain(&["s", "t", "r"], "ee", &["t"]), "su to RI to");
    assert_eq!(plain(&["h"], "a", &["n", "d"]), "HA n do", "an n by itself needs none");
    assert_eq!(plain(&["s"], "aw", &["ng"]), "SO n");
    assert_eq!(plain(&["m"], "a", &["ch"]), "MA chi");
    assert_eq!(plain(&["t"], "eye", &["m"]), "TA i mu");
    // An r after the vowel only makes the vowel long.
    assert_eq!(plain(&["k"], "ah", &["r"]), "KA");
    assert_eq!(plain(&["h"], "ah", &["r", "t"]), "HA to");
}

#[test]
fn consonants_that_japanese_has_not_are_the_nearest_it_has() {
    assert_eq!(plain(&["l"], "ah", &["v"]), "RA bu");
    assert_eq!(plain(&["th"], "i", &["ng", "k"]), "SHI n ku");
    assert_eq!(plain(&["dh"], "a", &["t"]), "ZA to");
    assert_eq!(plain(&["sh"], "e", &["l"]), "SE ru");
    assert_eq!(plain(&["f"], "eye", &["r"]), "HA i", "fu is the only plain syllable with f");
    assert_eq!(plain(&["f"], "oo", &["d"]), "FU do");
    assert_eq!(plain(&["w"], "i", &["n"]), "u I n");
    assert_eq!(plain(&["w"], "ah", &["t"]), "WA to");
    assert_eq!(plain(&["y"], "e", &["s"]), "i E su");
    assert_eq!(plain(&["y"], "oo", &[]), "YU");
}

#[test]
fn a_consonant_is_another_one_before_a_vowel_that_plain_japanese_does_not_say_it_with() {
    assert_eq!(plain(&["t"], "ee", &[]), "CHI");
    assert_eq!(plain(&["t"], "oo", &[]), "TSU");
    assert_eq!(plain(&["d"], "i", &["d"]), "JI do");
    assert_eq!(plain(&["d"], "oo", &[]), "ZU");
    assert_eq!(plain(&["s"], "i", &["t"]), "SHI to");
    assert_eq!(plain(&["z"], "i", &["p"]), "JI pu");
    assert_eq!(plain(&["h"], "oo", &[]), "FU");
}

#[test]
fn a_singer_with_more_syllables_sings_the_nearer_ones() {
    let has_all = |_: &str, _: char| true;
    assert_eq!(said(&["t"], Some("ee"), &[], has_all), "TI");
    assert_eq!(said(&["d"], Some("oo"), &[], has_all), "DU");
    assert_eq!(said(&["l"], Some("ah"), &["v"], has_all), "LA vu");
    assert_eq!(said(&["f"], Some("eye"), &["r"], has_all), "FA i");
    assert_eq!(said(&["sh"], Some("e"), &["l"], has_all), "SHE lu");
    assert_eq!(said(&["v"], Some("oy"), &["s"], has_all), "VO i su");
    assert_eq!(said(&["w"], Some("i"), &["n"], has_all), "WI n");
    // "cute", "view" and "few": a consonant and "y" are one consonant where the singer has it.
    assert_eq!(said(&["k", "y"], Some("oo"), &["t"], has_all), "KYU to");
    assert_eq!(said(&["v", "y"], Some("oo"), &[], has_all), "BYU");
    assert_eq!(plain(&["k", "y"], "oo", &["t"]), "ku YU to");
    let only_fu = |consonant: &str, vowel: char| (consonant, vowel) == ("f", 'u');
    assert_eq!(said(&["f", "y"], Some("oo"), &[], only_fu), "fu YU");
}

#[test]
fn a_syllable_with_no_vowel_is_held_on_its_last_sound() {
    let none = |_: &str, _: char| false;
    assert_eq!(said(&["h", "m"], None, &[], none), "N", "hmm");
    assert_eq!(said(&["sh"], None, &[], none), "SHU", "shh");
    assert_eq!(said(&["h"], None, &[], none), "N");
}
