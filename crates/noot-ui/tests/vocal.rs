//! VocalNoot on the screen: the lines of words in its full view with how each will be
//! sung, its mouth pad and its overtones, and what the pattern editor shows of what is sung.

mod common;

use common::{CTRL, Display, SCREEN};
use egui::{Key, Pos2, pos2, vec2};
use noot_app::{Action, Cursor, Tab};
use noot_doc::Id;
use noot_modules::vocal;

/// How wide the panel beside the floor is.
const PANEL: f32 = 380.0;

/// The phrase of the design: 16 steps, with a comma, a silence of three steps and a slide.
const PHRASE: &str = "He[C4:3]llo[E4:1], my[C4:2] name[G4:2] is[D4:1] [:3]Miku[E4-F4:3]";

/// A new project with a VocalNoot called Miku, which is selected: its full view is in the panel.
fn with_a_singer() -> (Display, Id) {
    let mut display = Display::new();
    let singer = display.add("noot.vocal", [200.0, 200.0]);
    // The tests here say how each slot is sung: all of them start as lines.
    display.run(Action::SingAllByNote { module: singer, on: false });
    display.run(Action::RenameModule { id: singer, name: "Miku".into() });
    (display, singer)
}

fn words(display: &mut Display, module: Id, slot: usize, text: &str) {
    display.run(Action::SetWords { module, slot, text: text.into(), done: true });
}

fn setting(display: &Display, module: Id, param: usize) -> f32 {
    display.app.doc().module(module).unwrap().params[param]
}

/// The copy of a text that is furthest down the screen.
fn lowest(display: &Display, text: &str) -> Pos2 {
    display.all(text).into_iter().max_by(|a, b| a.y.total_cmp(&b.y)).unwrap_or_else(|| panic!("no \"{text}\""))
}

/// The field for the words of the first slot: in the first row under the heading.
fn first_field(display: &Display) -> Pos2 {
    display.find("SLOTS AND WORDS") + vec2(80.0, 26.0)
}

// ---- The slots and their words

#[test]
fn the_full_view_of_a_vocalnoot_lists_the_slots_in_use_and_one_more_to_type_in() {
    let (mut display, singer) = with_a_singer();
    assert!(display.shows("SLOTS AND WORDS") && display.shows("0 of 16 in use"));
    assert!(display.shows("HOW SLOT 1 WILL BE SUNG") && display.shows("no words: it sings \"ah\""));
    // Under the list is what the marks in a line mean.
    assert!(display.shows(", a pause with a breath    . a silent pause    ,[:3] three steps long"));

    words(&mut display, singer, 0, "Ooh(Aah)");
    words(&mut display, singer, 2, PHRASE);
    assert!(display.shows("2 of 16 in use") && display.shows("Ooh(Aah)") && display.shows(PHRASE));
    assert_eq!(display.count("empty"), 2, "the second slot, and the fourth to type in");
    // How long each line lasts is beside it. The first is held for as long as the key is.
    assert!(display.count("held") >= 1 && display.shows("16 steps"));
}

#[test]
fn words_are_typed_into_the_slot_that_is_chosen_and_its_reading_follows_the_typing() {
    let (mut display, singer) = with_a_singer();
    display.click(first_field(&display));
    display.type_text("Hello zorblat");
    display.settle();
    // Each word with the sounds it is read as. A word that is a guess has a question mark.
    assert!(display.shows("Hello") && display.shows("h uh - l oh") && display.shows("zorblat ?"));
    assert!(display.count("3 + held") >= 1, "four syllables: the last is held");
    assert!(display.app.doc().module(singer).unwrap().text.is_empty(), "nothing is kept until the typing is over");

    display.press(Key::Enter);
    assert_eq!(display.app.doc().module(singer).unwrap().text, ["Hello zorblat"]);
    assert_eq!(display.app.undo_label(), Some("Change the words of slot 1 of Miku"));
}

#[test]
fn lyrics_opens_a_notepad_with_a_line_for_each_slot_and_what_is_put_in_it_becomes_the_slots() {
    let (mut display, singer) = with_a_singer();
    words(&mut display, singer, 0, "Ooh(Aah)");
    words(&mut display, singer, 2, "la la");
    display.click_on("Lyrics");
    // The second slot is empty, so the second line is.
    assert!(display.shows("Lyrics of Miku") && display.shows("Ooh(Aah)\n\nla la"));

    // Lyrics are pasted in over all that is there.
    display.click(display.find("Ooh(Aah)\n\nla la"));
    display.press_with(CTRL, Key::A);
    display.paste("Twinkle twinkle\nlittle star\n\nHow I wonder\n");
    assert!(display.app.doc().module(singer).unwrap().text.len() == 3, "nothing is changed until Done");
    display.click_on("Done");
    assert!(!display.shows("Lyrics of Miku"));
    let text = &display.app.doc().module(singer).unwrap().text;
    assert_eq!(text, &["Twinkle twinkle", "little star", "", "How I wonder"]);
    assert!(display.shows("3 of 16 in use") && display.shows("little star"));
    assert_eq!(display.app.undo_label(), Some("Change the lyrics of Miku"), "all of it is one step to undo");
}

#[test]
fn the_keys_are_for_the_notepad_from_the_moment_it_opens() {
    let (mut display, singer) = with_a_singer();
    let modules = display.app.doc().modules.len();
    display.click_on("Lyrics");
    // Nothing is clicked first: Delete would take the module away, were it not for the notepad.
    display.press(Key::Delete);
    display.type_text("la la");
    assert_eq!(display.app.doc().modules.len(), modules);
    display.click_on("Done");
    assert_eq!(display.app.doc().module(singer).unwrap().text, ["la la"]);
}

#[test]
fn lyrics_that_are_given_up_change_nothing_and_lines_past_the_last_slot_are_left_out() {
    let (mut display, singer) = with_a_singer();
    display.click_on("Lyrics");
    assert!(display.shows("Type or paste the lyrics here"), "an empty notepad says what it is for");
    let lines: Vec<String> = (1..=18).map(|line| format!("line {line}")).collect();
    display.click(display.find("Type or paste the lyrics here"));
    display.paste(&lines.join("\n"));
    assert!(display.shows("18 lines: the last 2 are left out"));
    display.click_on("Cancel");
    assert!(display.app.doc().module(singer).unwrap().text.is_empty());

    display.click_on("Lyrics");
    display.click(display.find("Type or paste the lyrics here"));
    display.paste(&lines.join("\n"));
    display.click_on("Done");
    assert_eq!(display.app.doc().module(singer).unwrap().text, lines[..16]);
}

#[test]
fn a_click_on_a_slot_chooses_it_and_shows_how_it_will_be_sung() {
    let (mut display, singer) = with_a_singer();
    words(&mut display, singer, 0, "Ooh(Aah)");
    words(&mut display, singer, 1, "La la");
    display.click_on("La la");
    assert_eq!(display.app.view.slot, 1);
    assert!(display.shows("HOW SLOT 2 WILL BE SUNG") && display.shows("l ah"));
}

#[test]
fn the_picture_of_a_line_has_each_syllable_at_its_step_and_its_pitch() {
    let (mut display, singer) = with_a_singer();
    words(&mut display, singer, 0, PHRASE);
    // The letters of each syllable are in its block, and its sounds are under it.
    let at = |letters: &str| lowest(&display, letters);
    let in_order = ["He", "llo", "my", "name", "is", "Mi", "ku"].map(|letters| at(letters).x);
    assert!(in_order.windows(2).all(|pair| pair[0] < pair[1]), "{in_order:?}");
    assert!(at("name").y < at("llo").y && at("llo").y < at("He").y, "G4 is above E4, which is above C4");
    assert!((at("He").y - at("my").y).abs() < 1.5, "both are on C4");
    assert!(at("ku").y < at("Mi").y, "the slide goes up from E4 to F4");
    for sounds in ["h uh", "l oh", "n ay m", "i z"] {
        assert!(display.shows(sounds), "the sounds {sounds} are under their block");
    }
    // The lowest and the highest note of the line are named at the side.
    assert!(display.shows("C-4") && display.shows("G-4"));
    // "He" lasts three steps and "llo" one: from "He" to "llo" is two steps, as far as from "my" to "name".
    let apart = |a: &str, b: &str| at(b).x - at(a).x;
    assert!((apart("He", "llo") - apart("my", "name")).abs() < 1.0);
}

#[test]
fn a_word_that_is_read_wrongly_is_put_right_by_typing_its_sounds() {
    let (mut display, singer) = with_a_singer();
    words(&mut display, singer, 0, "Miku");
    assert!(display.shows("Miku ?") && display.shows("m eye - k y oo"), "a guess by the spelling rules");

    display.click_on("Miku ?");
    assert!(display.shows("Say \"miku\" as"));
    display.click(lowest(&display, "m eye - k y oo"));
    display.press_with(CTRL, Key::A);
    display.type_text("m ee - k oo");
    display.press(Key::Enter);
    assert_eq!(display.app.doc().said.get("miku").map(String::as_str), Some("m ee - k oo"));
    assert!(display.shows("Miku") && display.count("m ee - k oo") >= 1 && !display.shows("Miku ?"));

    // And the program reads it by itself again.
    display.click_on("As it was");
    assert!(display.app.doc().said.is_empty() && display.shows("Miku ?"));
}

// ---- A note for each syllable

#[test]
fn a_slot_is_switched_to_a_note_for_each_syllable_and_shows_its_syllables_with_their_numbers() {
    let (mut display, singer) = with_a_singer();
    words(&mut display, singer, 0, "Hello my name");
    assert!(display.shows("Marks in the text") && display.shows("3 + held") && !display.shows("by note"));

    display.click_on("A note for each syllable");
    assert_eq!(display.app.doc().module(singer).unwrap().by_note, [0]);
    assert!(display.shows("by note") && display.shows("4 syllables") && !display.shows("3 + held"));
    assert!(display.shows("Each note of the track sings the next syllable, at its own pitch."));
    // The syllables are in a row, each with its number over it: "name" is the fourth.
    let name = lowest(&display, "name");
    let over_it = |at: &Pos2| (at.x - name.x).abs() < 2.0 && at.y < name.y && name.y - at.y < 30.0;
    assert!(display.all("4").iter().any(over_it), "{:?} {name:?}", display.all("4"));
    assert!(display.shows("n ay m"), "and its sounds are under it");

    // A click on the side that is chosen already changes nothing: one undo goes all the way back.
    display.click_on("A note for each syllable");
    display.run(Action::Undo);
    assert!(display.app.doc().module(singer).unwrap().by_note.is_empty() && display.shows("3 + held"));

    display.click_on("A note for each syllable");
    display.click_on("Marks in the text");
    assert!(display.app.doc().module(singer).unwrap().by_note.is_empty());
    assert_eq!(display.app.undo_label(), Some("Sing slot 1 of Miku as a line"));
}

#[test]
fn all_slots_gives_every_slot_the_way_of_the_slot_that_is_shown() {
    let (mut display, singer) = with_a_singer();
    let by_note = |display: &Display| display.app.doc().module(singer).unwrap().by_note.clone();
    words(&mut display, singer, 0, "Hello my name");
    display.click_on("A note for each syllable");
    display.click_on("All slots");
    assert_eq!(by_note(&display), (0..16).collect::<Vec<usize>>());
    display.click_on("Marks in the text");
    assert_eq!(by_note(&display), (1..16).collect::<Vec<usize>>(), "only the slot that is shown");
    display.click_on("All slots");
    assert!(by_note(&display).is_empty());
}

#[test]
fn a_comma_is_shown_as_a_breath_with_a_number_of_its_own_where_each_note_sings_a_syllable() {
    let (mut display, singer) = with_a_singer();
    words(&mut display, singer, 0, "Hello, my name");
    display.run(Action::SingByNote { module: singer, slot: 0, on: true });
    assert!(display.shows("5 syllables"), "the breath is one of them");
    // It is the third: after "llo", and before "my".
    let at = |letters: &str| lowest(&display, letters);
    assert!(at("llo").x < at("(breath)").x && at("(breath)").x < at("my").x);
    assert!((at("(breath)").y - at("my").y).abs() < 1.5, "in a block as they are");

    // With the breaths at nothing no breath is taken.
    display.run(Action::SetParam { module: singer, param: vocal::BREATHS, value: 0.0, done: true });
    assert!(display.shows("4 syllables") && !display.shows("(breath)"));
}

#[test]
fn the_picture_of_a_line_says_in_which_pause_a_breath_is_taken() {
    // The pause of the comma is between "ooh" and "aah". The full stop is a silent pause.
    let (mut display, singer) = with_a_singer();
    words(&mut display, singer, 0, "Ooh[:2],[:4] aah[:2].[:4] my");
    let at = |letters: &str| lowest(&display, letters);
    assert_eq!(display.count("(breath)"), 1, "the comma, and not the full stop");
    assert!(at("Ooh").x < at("(breath)").x && at("(breath)").x < at("aah").x);

    display.run(Action::SetParam { module: singer, param: vocal::BREATHS, value: 0.0, done: true });
    assert!(!display.shows("(breath)"));
}

#[test]
fn with_the_slots_fixed_a_slot_cannot_be_sung_a_note_for_each_syllable() {
    let (mut display, singer) = with_a_singer();
    display.run(Action::SingByNote { module: singer, slot: 0, on: true });
    assert!(display.shows("A note for each syllable"));
    // Each slot has a key of its own now, and no track walks through its words.
    display.run(Action::SetParam { module: singer, param: vocal::PLAYED, value: vocal::FIXED, done: true });
    assert!(!display.shows("A note for each syllable") && !display.shows("by note"));
}

// ---- The mouth and the overtones

#[test]
fn the_mouth_pad_sets_the_jaw_and_the_tongue_together() {
    let (mut display, singer) = with_a_singer();
    assert!(display.shows("MOUTH") && display.shows("OPEN") && display.shows("FRONT"));
    // The vowels are marked where they sit: "ee" is at the front with the jaw nearly shut.
    display.click_on("ee");
    let (front, open) = (setting(&display, singer, vocal::FRONT), setting(&display, singer, vocal::OPEN));
    assert!(front > 0.8 && open < 0.3, "front {front}, open {open}");
    assert_eq!(display.app.undo_label(), Some("Change Miku front and open"));

    // The dot is dragged from there up to "ah", where the jaw is open.
    let (ee, ah) = (display.find("ee"), display.find("ah"));
    display.drag(ee, ah);
    let (front, open) = (setting(&display, singer, vocal::FRONT), setting(&display, singer, vocal::OPEN));
    assert!(front < 0.6 && open > 0.8, "front {front}, open {open}");
}

/// How far down the screen a text of the panel is.
fn down(display: &Display, text: &str) -> f32 {
    let in_panel = display.all(text).into_iter().rfind(|at| at.x > SCREEN.x - PANEL);
    in_panel.unwrap_or_else(|| panic!("\"{text}\" is not in the panel")).y
}

#[test]
fn a_setting_of_the_voice_is_under_the_part_or_the_name_that_it_belongs_to() {
    let (mut display, _) = with_a_singer();
    let in_order = |display: &Display, texts: &[&str]| {
        texts.windows(2).all(|pair| down(display, pair[0]) < down(display, pair[1]))
    };
    // What the slots do is under the slots, and the knobs of the mouth are under the mouth.
    assert!(in_order(&display, &["SLOTS AND WORDS", "AFTER THE LAST", "ROOT NOTE", "MOUTH", "NASAL"]));
    assert_eq!((display.count("SLOTS AND WORDS"), display.count("MOUTH")), (1, 1), "each name is there once");

    // The rest of the panel is further down than the screen is tall.
    display.scroll(display.find("MOUTH"), 600.0);
    let voice = ["MORPH", "OVERTONES", "HARMONIC", "VOICE", "GROWL", "PITCH", "DRIFT"];
    assert!(in_order(&display, &voice) && in_order(&display, &["DRIFT", "CONSONANTS AND BREATHS", "HISS"]));
    assert_eq!(display.count("OVERTONES"), 1);
}

#[test]
fn the_overtones_name_the_note_of_the_one_that_is_picked_out_and_a_click_picks_another() {
    let (mut display, singer) = with_a_singer();
    // The overtones are under the mouth and its knobs: further down than the screen is tall.
    display.scroll(display.find("MOUTH"), 300.0);
    // The eighth overtone of a note is three octaves above it.
    assert!(display.shows("OVERTONES") && display.shows("overtone 8 of C-4 is C-7"));
    let number = |display: &Display, overtone: &str| {
        display.all(overtone).into_iter().rfind(|at| at.x > SCREEN.x - PANEL).unwrap() - vec2(0.0, 20.0)
    };
    display.click(number(&display, "12"));
    assert_eq!(setting(&display, singer, vocal::HARMONIC), 12.0);
    assert!(display.shows("overtone 12 of C-4 is G-7"));

    // The first three are below what the mouth can pick out.
    display.click(number(&display, "3"));
    assert_eq!(setting(&display, singer, vocal::HARMONIC), 12.0);
}

// ---- The pattern editor

/// A VocalNoot with an empty pattern in the pattern editor.
fn with_a_pattern() -> (Display, Id) {
    let (mut display, singer) = with_a_singer();
    display.run(Action::AddPattern(singer));
    display.run(Action::ShowTab(Tab::Pattern));
    (display, singer)
}

fn note(display: &mut Display, track: usize, row: u32, key: u32) {
    display.run(Action::SetCursor { cursor: Cursor { row, track, part: 0 }, select: false });
    display.run(Action::EnterNote(key));
}

#[test]
fn the_heading_of_a_track_shows_its_slot_and_the_sung_column_shows_the_syllables() {
    let (mut display, singer) = with_a_pattern();
    words(&mut display, singer, 0, "Hello world");
    note(&mut display, 0, 2, 0);
    assert!(display.shows("1 Hello world"), "the slot of the first track, and its words");
    assert!(display.shows("SUNG"));
    // A step is a quarter of a beat, which is a row here: a syllable on each row from the note.
    let on_row = |letters: &str, number: &str| (display.find(letters).y - display.find(number).y).abs() < 1.0;
    assert!(on_row("He", "02") && on_row("llo", "03") && on_row("world", "04"));
}

#[test]
fn the_heading_of_a_track_follows_the_effect_that_changes_its_slot() {
    let (mut display, singer) = with_a_pattern();
    words(&mut display, singer, 0, "Hello world");
    words(&mut display, singer, 2, "Good night");
    assert!(display.shows("W03 sings slot 3 from that row on."), "the panel says how");
    let at = |row: u32, part: usize| Action::SetCursor { cursor: Cursor { row, track: 0, part }, select: false };
    display.run(at(4, 3));
    "W03".chars().for_each(|key| display.run(Action::Type(key)));
    // The third track has slot 3 as its own.
    let headings = |display: &Display| ["1 Hello world", "3 Good night"].map(|heading| display.count(heading));
    display.run(at(3, 0));
    assert_eq!(headings(&display), [1, 1]);
    display.run(at(6, 0));
    assert_eq!(headings(&display), [0, 2], "from the row of the effect on, the first track sings it too");
}

#[test]
fn the_sung_column_has_a_syllable_beside_each_note_of_a_slot_that_is_sung_a_note_for_each() {
    let (mut display, singer) = with_a_pattern();
    words(&mut display, singer, 0, "Hello my name");
    display.run(Action::SingByNote { module: singer, slot: 0, on: true });
    for row in [0, 2, 5] {
        note(&mut display, 0, row, 0);
    }
    for (letters, number) in [("He", "00"), ("llo", "02"), ("my", "05")] {
        // A letter with a tail, as in "my", has its middle a little lower than a number has.
        let (sung, row) = (display.find(letters), display.find(number));
        assert!((sung.y - row.y).abs() < 3.0, "{letters} at {sung:?}, row {number} at {row:?}");
    }
    assert!(!display.shows("name"), "there is no fourth note to sing it");
}

#[test]
fn a_click_past_the_sung_column_still_lands_on_the_cell_that_is_under_it() {
    let (mut display, _) = with_a_pattern();
    let (track_2_volume, row_8) = (display.all("VOL")[1].x, display.find("08").y);
    display.click(pos2(track_2_volume - 4.0, row_8));
    assert_eq!(display.app.view.cursor, Cursor { row: 8, track: 1, part: 1 }, "the first digit of the volume");
    // Nothing is typed in the Sung column: a click there goes to the note beside it.
    display.click(pos2(display.all("SUNG")[1].x, row_8));
    assert_eq!(display.app.view.cursor, Cursor { row: 8, track: 1, part: 0 });
}

#[test]
fn the_pattern_of_a_module_that_does_not_sing_has_no_sung_column() {
    let mut display = Display::new();
    let synth = display.add("noot.synth", [200.0, 200.0]);
    display.run(Action::AddPattern(synth));
    display.run(Action::ShowTab(Tab::Pattern));
    assert!(display.shows("NOTE") && !display.shows("SUNG") && !display.shows("TRACKS AND THEIR SLOTS"));
}

#[test]
fn a_track_is_given_another_slot_in_the_panel_of_the_pattern() {
    let (mut display, singer) = with_a_pattern();
    words(&mut display, singer, 1, "La");
    assert!(display.shows("TRACKS AND THEIR SLOTS") && display.shows("1 "));
    // The row of the first track in the panel on the right, and the + of its slot.
    let label = *display.all("Track 1").last().unwrap();
    let more = display.all("+").into_iter().rfind(|at| (at.y - label.y).abs() < 6.0).unwrap();
    display.click(more);
    assert_eq!(display.app.doc().module(singer).unwrap().sings, [1]);
    assert!(display.shows("2 La"), "the heading of the track has the new slot");
    assert_eq!(display.app.undo_label(), Some("Give track 1 of Miku slot 2"));

    // With the slots fixed, each has a key of its own, and a track has no slot.
    display.run(Action::SetParam { module: singer, param: vocal::PLAYED, value: vocal::FIXED, done: true });
    assert!(!display.shows("TRACKS AND THEIR SLOTS") && !display.shows("2 La") && display.shows("SUNG"));
}

#[test]
fn a_box_with_four_knobs_has_their_names_side_by_side() {
    let (display, _) = with_a_singer();
    // The box is 164 wide: each knob has a quarter of it, with its name under it.
    let names = ["SIZE", "EFFORT", "MORPH", "OVERTONE"].map(|name| display.find(name));
    let apart = |pair: &[Pos2]| pair[1].x - pair[0].x;
    assert!(names.windows(2).all(|pair| (apart(pair) - 41.0).abs() < 1.0 && pair[0].y == pair[1].y), "{names:?}");
}
