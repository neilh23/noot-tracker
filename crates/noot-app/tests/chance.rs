//! The chance and condition columns of the pattern editor, and the fill button.

mod common;

use common::*;
use noot_app::{Action, Cursor, Tab, note_name};
use noot_doc::{Cell, Condition, Note, over};

/// The parts of a cell that the cursor can be on, as the tests name them.
const NOTE: usize = 0;
const CHANCE: usize = 12;
const CONDITION: usize = 14;

/// A sine with a pattern of one beat in the editor: a C on the beat and a G half way
/// through it. The song has a block that plays it four times. The chance and condition
/// columns are switched on.
fn two_notes() -> Studio {
    let mut studio = Studio::new();
    let sine = studio.add_wired("noot.sine");
    studio.run(Action::AddPattern(sine));
    studio.run(Action::SetRows(4));
    for (row, key) in [(0, 0), (2, 7)] {
        on(&mut studio, row, NOTE);
        studio.run(Action::EnterNote(key));
    }
    let pattern = studio.app.pattern().unwrap().id;
    studio.run(Action::AddBlock { pattern, start: 0 });
    let noot_app::Selected::Block(block) = studio.app.view.selected else { panic!("no block") };
    studio.run(Action::ResizeBlock { id: block, length: 4 * noot_core::TICKS_PER_BEAT, done: true });
    studio.run(Action::ShowTab(Tab::Pattern));
    (3..5).for_each(|column| studio.run(Action::ShowColumn { column, show: true }));
    studio
}

/// Puts the cursor on a part of the cell of a row.
fn on(studio: &mut Studio, row: u32, part: usize) {
    studio.run(Action::SetCursor { cursor: Cursor { row, track: 0, part }, select: false });
}

fn typed(studio: &mut Studio, keys: &str) {
    keys.chars().for_each(|key| studio.run(Action::Type(key)));
}

/// The condition of the G, after these keys are typed into its condition column.
fn condition_typed(keys: &str) -> (Option<Condition>, String) {
    let mut studio = two_notes();
    on(&mut studio, 2, CONDITION);
    typed(&mut studio, keys);
    (studio.cell(0, 2).condition, studio.app.status.clone())
}

/// The note in the second half of each beat of the song, as it is played from the start.
fn second_halves(studio: &mut Studio) -> Vec<String> {
    studio.settle();
    studio.run(Action::SetSongMode(true));
    studio.run(Action::PlayFromCursor);
    let sound = studio.sound(4 * BEAT);
    sound.chunks(BEAT).map(|beat| note_of(&beat[BEAT * 5 / 8..BEAT * 7 / 8])).collect()
}

/// The note of a sound, from how many times it rises through zero.
fn note_of(sound: &[f32]) -> String {
    let cycles = sound.windows(2).filter(|pair| pair[0] < 0.0 && pair[1] >= 0.0).count();
    let hz = cycles as f64 * RATE as f64 / sound.len() as f64;
    note_name((69.0 + 12.0 * (hz / 440.0).log2()).round() as i32)
}

#[test]
fn the_chance_and_condition_columns_are_in_view_while_they_are_switched_on_or_hold_something() {
    let mut studio = two_notes();
    assert_eq!(studio.app.columns()[3..], [true, true]);
    on(&mut studio, 2, CONDITION);
    typed(&mut studio, "F");

    (3..5).for_each(|column| studio.run(Action::ShowColumn { column, show: false }));
    assert_eq!(studio.app.columns()[3..], [false, true]);
    assert_eq!(studio.app.status, "The condition column has something in it, so it stays in view");

    // The cursor is never in a column that is out of view.
    on(&mut studio, 2, CHANCE);
    assert_eq!(studio.app.view.cursor.part, NOTE);
}

#[test]
fn a_chance_is_two_digits_out_of_a_hundred() {
    let mut studio = two_notes();
    on(&mut studio, 2, CHANCE);
    typed(&mut studio, "75");
    assert_eq!(studio.cell(0, 2), Cell { note: Note::On(67), chance: Some(75), ..Cell::default() });
    assert_eq!(studio.app.undo_label(), Some("Enter chance"));
    assert_eq!(studio.app.view.cursor, Cursor { row: 3, track: 0, part: CHANCE }, "on to the next row");

    on(&mut studio, 2, CHANCE);
    typed(&mut studio, "A");
    assert_eq!(studio.app.status, "The chance goes from 00, never, to 99 times in a hundred");
    assert_eq!(studio.cell(0, 2).chance, Some(75));

    on(&mut studio, 2, CHANCE);
    studio.run(Action::Clear);
    assert_eq!(studio.cell(0, 2), Cell { note: Note::On(67), ..Cell::default() }, "the note stays");
}

#[test]
fn a_condition_is_typed_as_f_or_as_which_time_round_of_how_many() {
    assert_eq!(condition_typed("F"), (Some(Condition::Fill), "Plays while fill is held".into()));
    assert_eq!(condition_typed("1"), (Some(Condition::First), "Plays the first time round only".into()));
    let every = |turn, of| Some(Condition::Every { turn, of });
    assert_eq!(condition_typed("2"), (every(2, 2), "Plays time 2 of every 2 times round".into()));
    assert_eq!(condition_typed("34"), (every(3, 4), "Plays time 3 of every 4 times round".into()));
    assert_eq!(condition_typed("14"), (every(1, 4), "Plays time 1 of every 4 times round".into()));

    let refused = "The second number is how many times round are counted: 2 at the least, and not less than the first";
    assert_eq!(condition_typed("32"), (every(3, 3), refused.into()));
    let unknown = "A condition is F for a fill, or two numbers: 3 and 4 is the 3rd of every 4 times round";
    assert_eq!(condition_typed("X"), (None, unknown.into()));
}

#[test]
fn a_condition_is_shown_and_cleared_as_one_part_of_its_cell() {
    let mut studio = two_notes();
    on(&mut studio, 2, CONDITION);
    typed(&mut studio, "34");
    assert_eq!(studio.cell(0, 2).condition.map(Condition::name), Some("3:4".into()));
    assert_eq!(studio.app.view.cursor, Cursor { row: 3, track: 0, part: CONDITION }, "on to the next row");

    // Another first number for a condition that counts four times round.
    on(&mut studio, 2, CONDITION);
    typed(&mut studio, "2");
    assert_eq!(studio.cell(0, 2).condition.map(Condition::name), Some("2:4".into()));

    on(&mut studio, 2, CONDITION + 1);
    studio.run(Action::Clear);
    assert_eq!(studio.cell(0, 2), Cell { note: Note::On(67), ..Cell::default() });
}

#[test]
fn a_note_with_a_condition_is_heard_on_the_times_round_that_it_names() {
    let mut studio = two_notes();
    on(&mut studio, 2, CONDITION);
    typed(&mut studio, "2");
    // Where the G does not play, the C of the beat sounds on.
    assert_eq!(second_halves(&mut studio), ["C-4", "G-4", "C-4", "G-4"]);
}

#[test]
fn a_note_for_fills_is_heard_while_fill_is_held() {
    let mut studio = two_notes();
    on(&mut studio, 2, CONDITION);
    typed(&mut studio, "F");
    assert_eq!(second_halves(&mut studio), ["C-4"; 4]);

    // F holds it, with the cursor on a note.
    on(&mut studio, 0, NOTE);
    studio.keys(&["F"]);
    assert!(studio.app.fill());
    assert_eq!(second_halves(&mut studio), ["G-4"; 4]);
    studio.run(Action::SetFill(false));
    assert_eq!(second_halves(&mut studio), ["C-4"; 4]);
}

#[test]
fn a_chance_and_a_condition_are_parts_that_a_variation_can_have_of_its_own() {
    let mut studio = two_notes();
    on(&mut studio, 2, CHANCE);
    typed(&mut studio, "50");
    let original = studio.app.pattern().unwrap().id;
    studio.run(Action::AddVariationHere);
    on(&mut studio, 2, CONDITION);
    typed(&mut studio, "F");
    assert_eq!(studio.cell(0, 2).over, over::CONDITION);
    assert_eq!((studio.cell(0, 2).chance, studio.cell(0, 2).condition), (Some(50), Some(Condition::Fill)));

    // The chance of the original is still followed.
    studio.run(Action::SelectPattern(original));
    on(&mut studio, 2, CHANCE);
    typed(&mut studio, "25");
    let variation = studio.app.doc().patterns.iter().find(|p| p.base.is_some()).unwrap();
    assert_eq!(variation.tracks[0].cells[&2].chance, Some(25));
}
