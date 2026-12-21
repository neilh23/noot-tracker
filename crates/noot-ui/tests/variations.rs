//! Variations of a pattern in the pattern editor and in the song editor: the list, ghost
//! notes, what a variation has of its own, and the order a block plays them in.

mod common;

use common::{CTRL, Display};
use egui::{Key, Modifiers, vec2};
use noot_app::{Action, Cursor, Selected, Tab};
use noot_core::TICKS_PER_BEAT as BEAT;
use noot_doc::{Id, Note};

/// A synth with a pattern of one bar called Beat, shown in the pattern editor: C-4 D-4 E-4
/// F-4, a note to the beat. The cursor is on the first note.
fn beat() -> Display {
    let mut display = Display::new();
    let synth = display.add("noot.synth", [200.0, 200.0]);
    display.run(Action::AddPattern(synth));
    display.run(Action::RenamePattern("Beat".into()));
    display.run(Action::SetRows(16));
    for (beat, key) in [0, 2, 4, 5].into_iter().enumerate() {
        display.run(Action::SetCursor { cursor: Cursor { row: 4 * beat as u32, track: 0, part: 0 }, select: false });
        display.run(Action::EnterNote(key));
    }
    on_the_first_note(&mut display);
    display.run(Action::ShowTab(Tab::Pattern));
    display
}

fn on_the_first_note(display: &mut Display) {
    display.run(Action::SetCursor { cursor: Cursor { row: 0, track: 0, part: 0 }, select: false });
}

/// Beat with a variation, and a block of four bars of Beat, selected in the song editor.
fn beat_in_the_song() -> (Display, Id) {
    let mut display = beat();
    display.click_on("+ Variation");
    let original = display.app.pattern().unwrap().base.unwrap();
    display.run(Action::AddBlock { pattern: original, start: 0 });
    let Selected::Block(block) = display.app.view.selected else { panic!("no block is selected") };
    display.run(Action::ResizeBlock { id: block, length: 16 * BEAT, done: true });
    display.run(Action::ShowTab(Tab::Song));
    (display, block)
}

#[test]
fn a_variation_is_made_in_the_tools_and_is_listed_under_its_pattern_with_its_number() {
    let mut display = beat();
    assert!(!display.shows("Beat #1") && !display.shows("VARIATION"));

    display.click_on("+ Variation");
    assert_eq!(display.app.pattern().unwrap().number, 2);
    assert!(display.find("Beat #2").x > display.find("Beat #1").x, "under its original, a step in");
    assert!(display.shows("VARIATION") && display.shows("Follows Beat #1") && display.shows("Of its own: 0 cells"));
    assert!(display.shows("Delete variation") && !display.shows("Delete pattern"));

    // Back to the original, from the list.
    display.click_on("Beat #1");
    assert_eq!(display.app.pattern().unwrap().base, None);
    assert!(!display.shows("VARIATION") && display.shows("Delete pattern"));
}

#[test]
fn a_note_typed_over_a_ghost_note_is_its_own_and_ctrl_backspace_brings_the_ghost_back() {
    let mut display = beat();
    display.click_on("+ Variation");
    // B is the G above the C of the Z key.
    display.press(Key::B);
    assert!(display.shows("G-4") && !display.shows("C-4"));
    assert!(display.shows("Of its own: 1 cells"));

    on_the_first_note(&mut display);
    display.press_with(CTRL, Key::Backspace);
    assert!(display.shows("C-4") && !display.shows("G-4"));
    assert!(display.shows("Of its own: 0 cells"));
}

#[test]
fn ghost_notes_can_be_hidden_to_show_only_what_the_variation_has_of_its_own() {
    let mut display = beat();
    display.click_on("+ Variation");
    display.press(Key::B);
    assert!(display.shows("G-4") && display.shows("D-4") && display.shows("E-4") && display.shows("F-4"));

    display.click_on("Ghost notes");
    assert!(display.app.view.hide_ghosts);
    assert!(display.shows("G-4"), "its own note");
    assert!(!display.shows("D-4") && !display.shows("E-4") && !display.shows("F-4"), "the notes of the original");

    display.press_with(Modifiers::ALT, Key::G);
    assert!(display.shows("D-4") && display.shows("E-4") && display.shows("F-4"));
}

#[test]
fn an_effect_of_the_original_in_a_later_effect_column_is_a_ghost_as_well() {
    let mut display = beat();
    let second_effect = |display: &mut Display, row: u32, typed: &str| {
        let cursor = Cursor { row, track: 0, part: noot_app::effect_part(1) };
        display.run(Action::SetCursor { cursor, select: false });
        typed.chars().for_each(|key| display.run(Action::Type(key)));
    };
    display.run(Action::SetEffectColumns(2));
    second_effect(&mut display, 0, "S02");
    display.click_on("+ Variation");
    assert!(display.shows("S02"));
    display.click_on("Ghost notes");
    assert!(!display.shows("S02"), "it is the original's");
    second_effect(&mut display, 2, "C40");
    assert!(display.shows("C40"), "and this one is its own");
}

#[test]
fn a_full_stop_on_a_ghost_note_leaves_it_out_and_clear_all_brings_it_back() {
    let mut display = beat();
    display.click_on("+ Variation");
    display.press(Key::Period);
    let first = |display: &Display| display.app.pattern().unwrap().tracks[0].cells.get(&0).map(|cell| cell.note);
    assert_eq!(first(&display), Some(Note::None), "kept, as a note that is left out");
    assert!(display.shows("C-4"), "it is still shown where the original has it, struck through");
    assert!(display.shows("Of its own: 1 cells"));

    display.click_on("Clear all");
    assert_eq!(first(&display), Some(Note::On(60)));
    assert!(display.shows("Of its own: 0 cells"));
}

#[test]
fn the_panel_of_a_variation_opens_its_original_and_makes_the_variation_a_pattern_of_its_own() {
    let mut display = beat();
    display.click_on("+ Variation");
    let variation = display.app.pattern().unwrap().id;
    display.click(display.beside("Follows Beat #1", "Open"));
    assert_eq!(display.app.pattern().unwrap().base, None, "the original is in the editor");

    display.click_on("Beat #2");
    display.click_on("Make unique");
    let pattern = display.app.pattern().unwrap();
    assert_eq!((pattern.id, pattern.base, pattern.name.as_str()), (variation, None, "Beat 2"));
    assert!(!display.shows("Beat #1") && !display.shows("VARIATION"), "Beat has no variation any more");
}

#[test]
fn deleting_a_pattern_that_has_variations_asks_first_and_says_what_goes_with_it() {
    let mut display = beat();
    display.click_on("+ Variation");
    display.click_on("Beat #1");
    display.click_on("Delete pattern");
    (0..30).for_each(|_| display.settle());
    assert!(display.shows("Delete Beat and what follows it?"));
    assert_eq!(display.app.doc().patterns.len(), 2, "not until the answer");

    display.click_on("Cancel");
    assert_eq!(display.app.doc().patterns.len(), 2);

    display.click_on("Delete pattern");
    (0..30).for_each(|_| display.settle());
    display.click_on("Delete");
    assert_eq!(display.app.doc().patterns.len(), 0);
}

#[test]
fn a_block_is_told_in_its_panel_which_variations_to_play_in_turn() {
    let (mut display, block) = beat_in_the_song();
    assert!(display.shows("Beat #1"), "the block is named with its number");
    assert!(display.shows("VARIATION ORDER") && display.shows("Numbers, one each time round: 1 1 1 2"));

    // The field is under its heading.
    display.click(display.find("VARIATION ORDER") + vec2(0.0, 25.0));
    display.type_text("1 1 2");
    display.press(Key::Enter);
    assert_eq!(display.app.doc().block(block).unwrap().1.order(), [1, 1, 2]);
    assert!(display.shows("Beat: 1 1 2"), "the block says what it plays in turn");
    assert!(display.shows("Goes round for as long as the block"));
}

#[test]
fn a_variation_is_made_for_a_block_from_its_panel_and_opened_to_be_written_in() {
    let (mut display, block) = beat_in_the_song();
    display.click_on("New variation");
    let made = display.app.pattern().unwrap();
    assert_eq!((made.number, display.app.view.tab), (3, Tab::Pattern));
    assert_eq!(display.app.doc().block(block).unwrap().1.pattern, made.id, "the block plays it");
    assert!(display.shows("Follows Beat #1"));
}
