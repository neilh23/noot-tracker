//! Variations of a pattern: made, written in, cleared, named, deleted, and played in turn.

mod common;

use common::*;
use noot_app::{Action, Cursor, Selected, Tab, note_name};
use noot_core::TICKS_PER_BEAT as BEATS;
use noot_doc::{Cell, Id, Note, over};

const BAR: i64 = 4 * BEATS;

/// A sine with a pattern of one bar called Beat, shown in the pattern editor: C-4 D-4 E-4
/// F-4, a note to the beat. Returns the pattern.
fn beat() -> (Studio, Id) {
    let mut studio = Studio::new();
    let sine = studio.add_wired("noot.sine");
    studio.run(Action::AddPattern(sine));
    studio.run(Action::RenamePattern("Beat".into()));
    studio.run(Action::SetRows(16));
    for (beat, key) in [0, 2, 4, 5].into_iter().enumerate() {
        on_beat(&mut studio, beat as u32, 0);
        studio.run(Action::EnterNote(key));
    }
    studio.run(Action::ShowTab(Tab::Pattern));
    let pattern = studio.app.pattern().unwrap().id;
    (studio, pattern)
}

/// Beat, and a variation of it in the pattern editor. Returns (studio, original, variation).
fn beat_with_a_variation() -> (Studio, Id, Id) {
    let (mut studio, original) = beat();
    studio.run(Action::AddVariationHere);
    let variation = studio.app.pattern().unwrap().id;
    (studio, original, variation)
}

/// Puts the cursor on a part of the cell of a beat of the pattern: 0 is the note, 1 the volume.
fn on_beat(studio: &mut Studio, beat: u32, part: usize) {
    studio.run(Action::SetCursor { cursor: Cursor { row: 4 * beat, track: 0, part }, select: false });
}

fn cell(studio: &Studio, pattern: Id, beat: u32) -> Cell {
    let pattern = studio.app.doc().pattern(pattern).unwrap();
    pattern.tracks[0].cells.get(&(4 * beat)).copied().unwrap_or_default()
}

/// The four beats of a pattern as a tracker writes them. A note that is left out is "out".
fn notes(studio: &Studio, pattern: Id) -> Vec<String> {
    let written = |cell: Cell| match cell.note {
        Note::On(step) => note_name(step),
        _ if cell.over & over::NOTE != 0 => "out".into(),
        _ => "---".into(),
    };
    (0..4).map(|beat| written(cell(studio, pattern, beat))).collect()
}

/// The names of the patterns, as they are shown.
fn names(studio: &Studio) -> Vec<String> {
    studio.app.doc().patterns.iter().map(|pattern| studio.app.pattern_name(pattern)).collect()
}

/// The patterns the blocks of the song play, by the names they are shown by.
fn played(studio: &Studio) -> Vec<String> {
    let doc = studio.app.doc();
    doc.lanes[0].blocks.iter().map(|block| studio.app.pattern_name(doc.pattern(block.pattern).unwrap())).collect()
}

#[test]
fn a_variation_of_the_pattern_in_the_editor_is_shown_there_and_played_by_its_module() {
    let (mut studio, original) = beat();
    assert_eq!(names(&studio), ["Beat"]);
    studio.run(Action::AddVariationHere);
    let variation = studio.app.pattern().unwrap().clone();
    assert_eq!(names(&studio), ["Beat #1", "Beat #2"]);
    assert_eq!((variation.base, variation.number), (Some(original), 2));
    assert_eq!(studio.app.status, "Beat #2 follows Beat #1. Only what is changed in it is kept with it");
    assert_eq!(studio.app.undo_label(), Some("New variation of Beat"));
    assert_eq!(studio.app.doc().module(variation.module).unwrap().pattern, Some(variation.id));
    assert_eq!(notes(&studio, variation.id), ["C-4", "D-4", "E-4", "F-4"], "every note of the original, as a ghost");
    assert_eq!(studio.app.overwrites(&variation), 0);
}

#[test]
fn a_note_typed_in_a_variation_is_its_own_and_the_original_keeps_its_note() {
    let (mut studio, original, variation) = beat_with_a_variation();
    on_beat(&mut studio, 1, 0);
    studio.run(Action::EnterNote(7));
    assert_eq!(notes(&studio, variation), ["C-4", "G-4", "E-4", "F-4"]);
    assert_eq!(notes(&studio, original), ["C-4", "D-4", "E-4", "F-4"]);
    assert_eq!(cell(&studio, variation, 1).over, over::NOTE);
    assert_eq!(studio.app.overwrites(studio.app.pattern().unwrap()), 1);

    // A change to the original is heard in the variation, but not where it has its own note.
    studio.run(Action::SelectPattern(original));
    for beat in [0, 1] {
        on_beat(&mut studio, beat, 0);
        studio.run(Action::EnterNote(11));
    }
    assert_eq!(notes(&studio, variation), ["B-4", "G-4", "E-4", "F-4"]);
}

#[test]
fn a_ghost_note_that_is_deleted_is_left_out_and_clearing_that_brings_it_back() {
    let (mut studio, original, variation) = beat_with_a_variation();
    on_beat(&mut studio, 2, 0);
    studio.run(Action::Clear);
    assert_eq!(notes(&studio, variation), ["C-4", "D-4", "out", "F-4"]);
    assert_eq!(notes(&studio, original), ["C-4", "D-4", "E-4", "F-4"]);

    on_beat(&mut studio, 2, 0);
    studio.keys(&["Ctrl+Backspace"]);
    assert_eq!(notes(&studio, variation), ["C-4", "D-4", "E-4", "F-4"]);
    assert_eq!(cell(&studio, variation, 2), cell(&studio, original, 2), "it is the note of the original again");
    assert_eq!(studio.app.undo_label(), Some("Clear overwrites"));
}

#[test]
fn an_overwrite_is_one_part_of_a_cell_and_is_cleared_by_itself() {
    let (mut studio, original, variation) = beat_with_a_variation();
    // A volume of its own for the first note, which still follows the note of the original.
    on_beat(&mut studio, 0, 1);
    "40".chars().for_each(|digit| studio.run(Action::Type(digit)));
    assert_eq!(cell(&studio, variation, 0).over, over::VOLUME);
    studio.run(Action::SelectPattern(original));
    on_beat(&mut studio, 0, 0);
    studio.run(Action::EnterNote(9));
    assert_eq!((notes(&studio, variation)[0].as_str(), cell(&studio, variation, 0).volume), ("A-4", Some(0x40)));

    studio.run(Action::SelectPattern(variation));
    on_beat(&mut studio, 0, 1);
    studio.run(Action::ClearOverwrites);
    assert_eq!(cell(&studio, variation, 0), cell(&studio, original, 0));
}

#[test]
fn the_effects_of_a_row_are_a_variations_own_together_and_go_back_to_the_originals_together() {
    let (mut studio, original, variation) = beat_with_a_variation();
    studio.run(Action::SetEffectColumns(2));
    // The variation has an effect of its own in the second effect column of the first note.
    on_beat(&mut studio, 0, noot_app::effect_part(1));
    "C40".chars().for_each(|key| studio.run(Action::Type(key)));
    assert_eq!(cell(&studio, variation, 0).over, over::EFFECT);
    assert!(cell(&studio, variation, 0).more[0].is_some() && cell(&studio, original, 0).more[0].is_none());

    on_beat(&mut studio, 0, noot_app::effect_part(1));
    studio.run(Action::ClearOverwrites);
    assert_eq!(cell(&studio, variation, 0), cell(&studio, original, 0));
}

#[test]
fn all_that_a_variation_has_of_its_own_is_cleared_in_one_step() {
    let (mut studio, original, variation) = beat_with_a_variation();
    for beat in [0, 3] {
        on_beat(&mut studio, beat, 0);
        studio.run(Action::EnterNote(12));
    }
    studio.run(Action::ClearAllOverwrites);
    assert_eq!(notes(&studio, variation), notes(&studio, original));
    assert_eq!(studio.app.undo_label(), Some("Clear all that Beat #2 has of its own"));
    studio.run(Action::Undo);
    assert_eq!(notes(&studio, variation), ["C-5", "D-4", "E-4", "C-5"]);

    // In a pattern that is not a variation there is nothing to clear.
    studio.run(Action::SelectPattern(original));
    studio.run(Action::ClearOverwrites);
    assert_eq!(studio.app.status, "This pattern is not a variation: every note in it is its own");
}

#[test]
fn a_variation_made_for_a_block_is_played_by_that_block_and_no_other() {
    let (mut studio, original) = beat();
    for bar in 0..3 {
        studio.run(Action::AddBlock { pattern: original, start: bar * BAR });
    }
    let second = studio.app.doc().lanes[0].blocks[1].id;
    studio.run(Action::Select(Selected::Block(second)));
    studio.run(Action::AddVariationOfBlock);
    assert_eq!(played(&studio), ["Beat #1", "Beat #2", "Beat #1"]);
    assert_eq!(studio.app.pattern().unwrap().number, 2, "it is in the pattern editor, to be written in");
    let module = studio.app.pattern().unwrap().module;
    assert_eq!(studio.app.doc().module(module).unwrap().pattern, Some(original), "the module plays what it played");
}

#[test]
fn deleting_a_variation_puts_its_original_back_and_deleting_an_original_asks_first() {
    let (mut studio, original, variation) = beat_with_a_variation();
    studio.run(Action::AddBlock { pattern: original, start: 0 });
    studio.run(Action::AddBlock { pattern: variation, start: BAR });

    // The original: the user is told what goes with it.
    studio.run(Action::DeletePattern(original));
    let dialog = studio.app.dialog.clone().expect("a question");
    assert_eq!(dialog.title, "Delete Beat and what follows it?");
    assert_eq!(dialog.text, "Its variation goes with it. Beat #2 plays in 1 block of the song.");
    assert_eq!(names(&studio), ["Beat #1", "Beat #2"], "nothing is deleted yet");
    studio.run(Action::CloseDialog);

    // A variation goes without a question, and the block that played it plays the original.
    studio.run(Action::DeletePattern(variation));
    assert_eq!(studio.app.dialog, None);
    assert_eq!((names(&studio), played(&studio)), (vec!["Beat".to_string()], vec!["Beat".to_string(); 2]));
    assert_eq!(studio.app.pattern().unwrap().id, original, "the original is in the editor");
    studio.run(Action::Undo);

    studio.run(Action::DeletePattern(original));
    studio.run(studio.app.dialog.clone().unwrap().choices[0].1.clone());
    assert_eq!(names(&studio), Vec::<String>::new());
    assert_eq!(studio.app.doc().lanes[0].blocks.len(), 0);
}

#[test]
fn a_variation_can_be_made_a_pattern_of_its_own() {
    let (mut studio, original, variation) = beat_with_a_variation();
    on_beat(&mut studio, 3, 0);
    studio.run(Action::EnterNote(12));
    studio.run(Action::MakeVariationUnique);
    assert_eq!(names(&studio), ["Beat", "Beat 2"]);
    assert_eq!(studio.app.status, "Beat #2 is now Beat 2, a pattern of its own: it follows Beat no longer");
    assert_eq!(cell(&studio, variation, 3).over, 0);

    studio.run(Action::SelectPattern(original));
    on_beat(&mut studio, 0, 0);
    studio.run(Action::EnterNote(11));
    assert_eq!(notes(&studio, variation), ["C-4", "D-4", "E-4", "C-5"], "a change to Beat is not a change to it");
}

#[test]
fn the_settings_of_a_pattern_are_changed_from_any_of_its_variations() {
    let (mut studio, original, variation) = beat_with_a_variation();
    on_beat(&mut studio, 1, 0);
    studio.run(Action::EnterNote(7));
    studio.run(Action::RenamePattern("Kit".into()));
    assert_eq!(names(&studio), ["Kit #1", "Kit #2"]);

    // Twice the rows to the beat, asked for with the variation in the editor.
    studio.run(Action::SetRowsPerBeat(8));
    let rows = |id: Id| -> Vec<u32> { studio.app.doc().pattern(id).unwrap().tracks[0].cells.keys().copied().collect() };
    assert_eq!((rows(original), rows(variation)), (vec![0, 8, 16, 24], vec![0, 8, 16, 24]));
    let own = studio.app.doc().pattern(variation).unwrap().tracks[0].cells[&8];
    assert_eq!((own.note, own.over), (Note::On(67), over::NOTE), "its own note kept its time");
}

#[test]
fn insert_puts_a_row_in_at_the_cursor_and_backspace_takes_it_out() {
    let (mut studio, original) = beat();
    let rows = |studio: &Studio| -> Vec<u32> {
        studio.app.doc().pattern(original).unwrap().tracks[0].cells.keys().copied().collect()
    };
    on_beat(&mut studio, 1, 0);
    studio.keys(&["Insert"]);
    assert_eq!(rows(&studio), [0, 5, 9, 13]);
    assert_eq!(studio.app.undo_label(), Some("Put a row in"));
    studio.keys(&["Backspace"]);
    assert_eq!(rows(&studio), [0, 4, 8, 12]);
    studio.keys(&["Backspace"]);
    assert_eq!(rows(&studio), [0, 7, 11], "the note on the row goes with it");
}

#[test]
fn a_block_is_told_which_variations_to_play_in_turn() {
    let (mut studio, original, _) = beat_with_a_variation();
    // The variation starts on a G.
    on_beat(&mut studio, 0, 0);
    studio.run(Action::EnterNote(7));
    studio.run(Action::AddBlock { pattern: original, start: 0 });
    let Selected::Block(block) = studio.app.view.selected else { panic!("no block") };
    studio.run(Action::ResizeBlock { id: block, length: 4 * BAR, done: true });
    let order = |studio: &Studio| studio.app.order_text(studio.app.doc().block(block).unwrap().1);

    studio.run(Action::SetBlockOrder { id: block, order: "1 1 2".into() });
    assert_eq!(order(&studio), "1 1 2");
    assert_eq!(studio.app.undo_label(), Some("A block of Beat plays 1 1 2 in turn"));

    for (typed, refused) in [
        ("1 4", "Beat has no variation #4"),
        ("1 two", "An order is the numbers of variations, as in 1 1 1 2"),
        ("1 1 1 1 1 1 1 1 2", "An order has 8 turns at the most"),
    ] {
        studio.run(Action::SetBlockOrder { id: block, order: typed.into() });
        assert_eq!((studio.app.status.as_str(), order(&studio).as_str()), (refused, "1 1 2"));
    }

    // The first note of each bar: the original twice, the variation, and round again.
    studio.settle();
    studio.run(Action::SetSongMode(true));
    studio.run(Action::PlayFromCursor);
    let sound = studio.sound(16 * BEAT);
    let first: Vec<String> = sound.chunks(4 * BEAT).map(|bar| note_of(&bar[BEAT / 4..BEAT * 3 / 4])).collect();
    assert_eq!(first, ["C-4", "C-4", "G-4", "C-4"]);

    studio.run(Action::SetBlockOrder { id: block, order: String::new() });
    assert_eq!(order(&studio), "");
}

#[test]
fn the_time_rounds_of_a_pattern_in_the_song_are_those_in_which_its_turn_comes() {
    let (mut studio, original, variation) = beat_with_a_variation();
    studio.run(Action::AddBlock { pattern: original, start: 0 });
    let Selected::Block(block) = studio.app.view.selected else { panic!("no block") };
    studio.run(Action::ResizeBlock { id: block, length: 4 * BAR, done: true });
    studio.run(Action::SetBlockOrder { id: block, order: "1 1 2".into() });
    let passes = |id: Id| studio.app.passes(studio.app.doc().pattern(id).unwrap());
    assert_eq!((passes(original), passes(variation)), (vec![0, BAR, 3 * BAR], vec![2 * BAR]));
}

#[test]
fn with_the_stage_lock_on_no_pattern_is_made_or_deleted_and_the_editor_keeps_its_pattern() {
    let (mut studio, original, variation) = beat_with_a_variation();
    let module = studio.app.doc().pattern(original).unwrap().module;
    studio.run(Action::ToggleLock);

    studio.run(Action::AddPattern(module));
    assert_eq!(studio.app.pattern().map(|pattern| pattern.id), Some(variation));
    studio.run(Action::DeletePattern(variation));
    assert_eq!(studio.app.pattern().map(|pattern| pattern.id), Some(variation));
    assert_eq!(studio.app.doc().patterns.len(), 2);
}

#[test]
fn a_variation_that_is_deleted_goes_out_of_the_orders_and_the_next_one_is_not_played_unasked() {
    let (mut studio, original, variation) = beat_with_a_variation();
    studio.run(Action::AddBlock { pattern: original, start: 0 });
    let Selected::Block(block) = studio.app.view.selected else { panic!("no block") };
    studio.run(Action::SetBlockOrder { id: block, order: "1 2".into() });
    let order = |studio: &Studio| studio.app.order_text(studio.app.doc().block(block).unwrap().1);

    studio.run(Action::DeletePattern(variation));
    assert_eq!(order(&studio), "1 1", "the original plays in its place");

    // The next variation gets the number that is free again, and the block does not play it.
    studio.run(Action::SelectPattern(original));
    studio.run(Action::AddVariationHere);
    assert_eq!(studio.app.pattern().unwrap().number, 2);
    assert_eq!(order(&studio), "1 1");
}

#[test]
fn a_copy_of_a_block_has_its_order_and_a_block_keeps_it_when_it_is_given_another_variation() {
    let (mut studio, original, variation) = beat_with_a_variation();
    studio.run(Action::AddBlock { pattern: original, start: 0 });
    let Selected::Block(block) = studio.app.view.selected else { panic!("no block") };
    studio.run(Action::SetBlockOrder { id: block, order: "1 2".into() });
    studio.run(Action::CopyBlock { id: block, start: 4 * BAR });
    let Selected::Block(copy) = studio.app.view.selected else { panic!("no copy") };
    let order = |studio: &Studio, id: Id| studio.app.order_text(studio.app.doc().block(id).unwrap().1);
    assert_eq!(order(&studio, copy), "1 2");

    studio.run(Action::SetBlockPattern { id: copy, pattern: variation });
    assert_eq!(studio.app.undo_label(), Some("Block plays Beat #2"));
    assert_eq!(order(&studio, copy), "1 2", "it is still a block of Beat");

    // Another pattern has no such variations: the order goes.
    let module = studio.app.doc().pattern(original).unwrap().module;
    studio.run(Action::AddPattern(module));
    let other = studio.app.pattern().unwrap().id;
    studio.run(Action::SetBlockPattern { id: copy, pattern: other });
    assert_eq!(order(&studio, copy), "");
}

/// The note of a sound, from how many times it rises through zero.
fn note_of(sound: &[f32]) -> String {
    let cycles = sound.windows(2).filter(|pair| pair[0] < 0.0 && pair[1] >= 0.0).count();
    let hz = cycles as f64 * RATE as f64 / sound.len() as f64;
    note_name((69.0 + 12.0 * (hz / 440.0).log2()).round() as i32)
}
