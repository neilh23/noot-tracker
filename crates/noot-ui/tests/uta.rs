//! UtaNoot on the screen: its voice bank in its full view, with its pieces to pick from,
//! how its lines will be sung with them, and the file list that a bank is chosen in. The
//! bank is made here, of tones.

mod common;

use common::Display;
use egui::vec2;
use noot_app::{Action, Purpose};
use noot_doc::Id;
use std::path::{Path, PathBuf};

/// Writes a small bank into a folder: "a", "a" as it starts after a silence, "i" and "ka".
/// Its file says that its singer is called Tone.
fn a_bank(folder: &Path) -> PathBuf {
    let bank = folder.join("Bank of tones");
    std::fs::create_dir_all(&bank).unwrap();
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 44_100,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut list = String::new();
    for (file, name) in [("a", "a"), ("a", "- a"), ("i", "i"), ("ka", "ka")] {
        let mut wav = hound::WavWriter::create(bank.join(format!("{file}.wav")), spec).unwrap();
        let wave = |n: usize| (std::f64::consts::TAU * 220.0 * n as f64 / 44_100.0).sin();
        (0..17_640).for_each(|n| wav.write_sample((wave(n) * 16_000.0) as i16).unwrap());
        wav.finalize().unwrap();
        list += &format!("{file}.wav={name},20,80,-350,20,10\n");
    }
    std::fs::write(bank.join("oto.ini"), list).unwrap();
    std::fs::write(bank.join("character.txt"), "name=Tone\n").unwrap();
    bank
}

/// A new project with a UtaNoot, which is selected: its full view is in the panel.
fn with_a_singer() -> (Display, Id) {
    let mut display = Display::new();
    let singer = display.add("noot.uta", [200.0, 200.0]);
    (display, singer)
}

fn with_a_bank() -> (Display, Id) {
    let (mut display, singer) = with_a_singer();
    let path = a_bank(&display.folder);
    display.run(Action::LoadSample { module: singer, slot: 0, path });
    (display, singer)
}

fn words(display: &Display, module: Id) -> Vec<String> {
    display.app.doc().module(module).unwrap().text.clone()
}

#[test]
fn with_no_bank_the_full_view_says_where_one_is_loaded() {
    let (display, _) = with_a_singer();
    assert!(display.shows("VOICE BANK") && display.shows("BANK FOLDER OR ZIP FILE"));
    assert!(display.shows("Load a voice bank into the slot below: its folder, or its zip file"));
}

#[test]
fn the_full_view_names_the_bank_and_says_how_its_lines_are_typed() {
    let (display, _) = with_a_bank();
    assert!(display.count("Tone") >= 2, "beside the name of the part, and in the slot");
    assert!(display.shows("Japanese syllables: type kana or Latin letters (ka ze ga)"));
    // The marks under the slots say how a piece is named.
    assert!(display.shows("(Aah) sung when the key is let go    /- ka/ a piece of the bank by its name"));
    assert!(display.shows("no words: it sings \"a\""));
}

#[test]
fn a_click_on_a_piece_of_the_bank_puts_it_at_the_end_of_the_slot_that_is_chosen() {
    let (mut display, singer) = with_a_bank();
    assert!(display.shows("a") && display.shows("- a") && display.shows("i") && display.shows("ka"));
    display.click_on("ka");
    assert_eq!(words(&display, singer), ["/ka/"]);
    display.click_on("- a");
    assert_eq!(words(&display, singer), ["/ka/ /- a/"]);
}

#[test]
fn typing_in_the_field_finds_the_pieces_with_those_letters_in_their_names() {
    let (mut display, _) = with_a_bank();
    display.click(display.find("Find a piece") + vec2(90.0, 0.0));
    display.type_text("k");
    display.settle();
    assert!(display.shows("ka") && !display.shows("i") && !display.shows("- a"));
}

#[test]
fn how_a_slot_will_be_sung_shows_the_pieces_of_the_bank_under_its_syllables() {
    let (mut display, singer) = with_a_bank();
    assert_eq!(display.count("- a"), 1, "among the pieces of the bank");
    display.run(Action::SetWords { module: singer, slot: 0, text: "a[C4:2]ka[E4:2]".into(), done: true });
    // The "a" is sung with the piece that starts after a silence.
    assert_eq!(display.count("- a"), 2, "and under the first syllable");
    assert!(!display.shows("k ah"), "its words are syllables: there are no sounds of English to put right");
}

#[test]
fn the_bank_part_has_the_language_of_the_words_and_english_is_sung_with_the_nearest_syllables() {
    let (mut display, singer) = with_a_bank();
    let language = |display: &Display| display.app.doc().module(singer).unwrap().params[noot_modules::uta::LANGUAGE];
    assert!(display.shows("English") && display.shows("Japanese"));
    assert!(!display.shows("LANGUAGE") && !display.shows("of the bank"), "the choice is in the part only");
    display.run(Action::SetWords { module: singer, slot: 0, text: "kai".into(), done: true });
    assert!(!display.shows("ka + i"), "as Japanese, \"kai\" is the two syllables \"ka\" and \"i\"");

    // As English, "kai" is one word, and one note with the two syllables that are nearest to it.
    display.click_on("English");
    assert_eq!(language(&display), 1.0);
    assert!(display.shows("English words, sung with the nearest Japanese syllables"));
    assert!(display.shows("ka + i"));

    display.click_on("Japanese");
    assert_eq!(language(&display), 2.0);
    assert!(display.shows("Japanese syllables: type kana or Latin letters (ka ze ga)") && !display.shows("ka + i"));
}

#[test]
fn the_lyrics_of_a_utanoot_are_a_notepad_with_a_line_for_each_slot_as_those_of_a_vocalnoot_are() {
    let (mut display, singer) = with_a_bank();
    display.click_on("Lyrics");
    display.click(display.find("Type or paste the lyrics here"));
    display.paste("ka a\ni ka");
    display.click_on("Done");
    assert_eq!(words(&display, singer), ["ka a", "i ka"]);
}

#[test]
fn the_switch_for_the_voice_of_the_bank_is_the_name_over_the_knobs_of_the_voice() {
    let (mut display, _) = with_a_singer();
    display.scroll(display.find("SLOTS AND WORDS"), 400.0);
    // How far down the screen a text of the panel is: the panel is at the right.
    let down = |text: &str| display.all(text).last().unwrap_or_else(|| panic!("no \"{text}\"")).y;
    let in_order = |texts: &[&str]| texts.windows(2).all(|pair| down(pair[0]) < down(pair[1]));
    assert!(in_order(&[
        "SLOTS AND WORDS",
        "AFTER THE LAST",
        "ROOT NOTE",
        "VOICE",
        "CONSONANTS",
        "PITCH",
        "GLIDE",
        "VOICES"
    ]));
    assert_eq!(display.count("VOICE"), 1, "the row of the switch is the name of the group");
}

#[test]
fn a_bank_that_has_gone_says_so_in_the_full_view() {
    let (mut display, _) = with_a_bank();
    let bank = display.folder.join("Bank of tones");
    std::fs::remove_dir_all(&bank).unwrap();
    display.settle();
    assert!(display.shows(&format!("{} is not there. The module is silent.", bank.display())));
}

#[test]
fn the_file_list_for_a_bank_has_a_button_that_chooses_the_folder_that_is_shown() {
    let (mut display, singer) = with_a_singer();
    let bank = a_bank(&display.folder);
    display.run(Action::Browse(Purpose::Sample { module: singer, slot: 0 }));
    display.run(Action::PickerGo(bank));
    assert!(display.shows("Load a voice bank: its zip file, or its folder"));
    display.click_on("Use this folder");
    let slot = display.app.doc().module(singer).unwrap().samples[0].clone();
    assert_eq!(slot.map(|slot| slot.name), Some("Tone".to_string()));
}
