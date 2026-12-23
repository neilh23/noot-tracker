//! Parameter columns: columns of a pattern that set a knob of a module, row by row.

mod common;

use common::*;
use noot_app::{Action, Cursor, Selected, Tab};
use noot_doc::{Id, Note};
use noot_modules::{filter, sine};

/// A sine with a pattern of 64 rows and 4 tracks in the editor, and in the pattern a column
/// for the level of the sine. The cursor is on the first digit of the column.
fn with_a_column() -> (Studio, Id) {
    let mut studio = Studio::new();
    let sine = studio.add_wired("noot.sine");
    studio.run(Action::AddPattern(sine));
    studio.run(Action::ShowTab(Tab::Pattern));
    studio.run(Action::AddParamColumn { module: sine, param: sine::LEVEL });
    (studio, sine)
}

/// The first parameter column comes after the four tracks.
const COLUMN: usize = 4;

fn at(row: u32, track: usize, part: usize) -> Cursor {
    Cursor { row, track, part }
}

/// What is written in a parameter column of the pattern in the editor: (row, where the knob goes).
fn knobs(studio: &Studio, column: usize) -> Vec<(u32, u8)> {
    studio.app.pattern().unwrap().columns[column].cells.iter().map(|(row, knob)| (*row, *knob)).collect()
}

/// Types into a row of the first parameter column: "80" is half way up the knob.
fn type_at(studio: &mut Studio, row: u32, typed: &str) {
    studio.run(Action::SetCursor { cursor: at(row, COLUMN, 1), select: false });
    typed.chars().for_each(|c| studio.run(Action::Type(c)));
}

fn select(studio: &mut Studio, rows: std::ops::RangeInclusive<u32>, tracks: std::ops::RangeInclusive<usize>) {
    studio.run(Action::SetCursor { cursor: at(*rows.start(), *tracks.start(), 1), select: false });
    studio.run(Action::SetCursor { cursor: at(*rows.end(), *tracks.end(), 1), select: true });
}

#[test]
fn a_pattern_is_given_a_column_for_a_setting_of_any_module_and_the_cursor_goes_into_it() {
    let (mut studio, sine) = with_a_column();
    assert_eq!(studio.app.undo_label(), Some("Add a column for Sine level"));
    assert_eq!(studio.app.view.cursor, at(0, COLUMN, 1), "the first digit of the new column");

    let filter = studio.add("noot.filter");
    studio.run(Action::AddParamColumn { module: filter, param: filter::CUTOFF });
    let pattern = studio.app.pattern().unwrap();
    let columns: Vec<(Id, usize)> = pattern.columns.iter().map(|c| (c.module, c.param)).collect();
    assert_eq!(columns, [(sine, sine::LEVEL), (filter, filter::CUTOFF)], "a pattern of the sine sets the filter too");
    assert_eq!(studio.app.column_name(&pattern.columns[1]), "Filter cutoff");
    assert_eq!(studio.app.view.cursor, at(0, COLUMN + 1, 1));
}

#[test]
fn a_setting_has_one_column_in_a_pattern_and_asking_again_goes_to_it() {
    let (mut studio, sine) = with_a_column();
    studio.run(Action::SetCursor { cursor: at(3, 0, 0), select: false });
    studio.run(Action::AddParamColumn { module: sine, param: sine::LEVEL });
    assert_eq!(studio.app.pattern().unwrap().columns.len(), 1);
    assert_eq!(studio.app.status, "Sine level has a column already");
    assert_eq!(studio.app.view.cursor, at(3, COLUMN, 1));
}

#[test]
fn two_digits_typed_into_a_parameter_column_say_where_the_knob_goes() {
    let (mut studio, _) = with_a_column();
    studio.run(Action::Type('8'));
    assert_eq!(knobs(&studio, 0), [(0, 0x80)], "the first digit is the sixteens");
    assert_eq!(studio.app.view.cursor, at(0, COLUMN, 2), "on to the second digit");

    studio.run(Action::Type('c'));
    assert_eq!(knobs(&studio, 0), [(0, 0x8C)]);
    assert_eq!(studio.app.status, "Sine level goes to 55 % on row 0", "said in the unit of the setting");
    assert_eq!(studio.app.view.cursor, at(1, COLUMN, 1), "down by the edit step, and back to the first digit");
    assert_eq!(studio.app.undo_label(), Some("Enter Sine level"));

    studio.run(Action::Type('z'));
    assert_eq!(knobs(&studio, 0), [(0, 0x8C)], "not a digit");
    assert_eq!(studio.app.status, "A parameter column takes two digits: 00 is the bottom of the knob and FF the top");
}

#[test]
fn what_is_written_in_a_parameter_column_is_where_the_setting_is_from_that_row_on() {
    let (mut studio, sine) = with_a_column();
    type_at(&mut studio, 0, "FF");
    type_at(&mut studio, 8, "40");
    studio.settle();
    assert_eq!(studio.app.moved(sine, sine::LEVEL), None, "nothing has played yet");

    studio.keys(&["Space"]);
    studio.sound(4 * ROW);
    assert_eq!(studio.app.moved(sine, sine::LEVEL), Some(1.0), "FF on row 0 is the top of the knob");
    studio.sound(8 * ROW);
    let now = studio.app.moved(sine, sine::LEVEL).unwrap();
    assert!((now - 64.0 / 255.0).abs() < 1e-4, "40 on row 8 is a quarter of the way up: {now}");
    assert_eq!(
        studio.app.doc().module(sine).unwrap().params[sine::LEVEL],
        0.5,
        "the knob in the project is not turned"
    );
}

#[test]
fn a_column_for_a_switch_puts_it_on_the_nearest_of_its_positions() {
    let (mut studio, _) = with_a_column();
    let filter = studio.add("noot.filter");
    studio.run(Action::AddParamColumn { module: filter, param: filter::KIND });
    // E0 is seven eighths of the way up a switch with three positions: nearest to the third.
    studio.run(Action::Type('E'));
    studio.run(Action::Type('0'));
    studio.settle();

    studio.keys(&["Space"]);
    studio.sound(2 * ROW);
    assert_eq!(studio.app.moved(filter, filter::KIND), Some(2.0), "high pass, and not a place between two");
}

#[test]
fn a_column_for_another_module_sets_that_module() {
    let (mut studio, _) = with_a_column();
    let filter = studio.add("noot.filter");
    studio.run(Action::AddParamColumn { module: filter, param: filter::RESONANCE });
    studio.run(Action::Type('F'));
    studio.run(Action::Type('F'));
    studio.settle();

    studio.keys(&["Space"]);
    studio.sound(2 * ROW);
    assert_eq!(studio.app.moved(filter, filter::RESONANCE), Some(1.0));
}

#[test]
fn the_cursor_walks_on_from_the_last_track_through_the_digits_of_the_parameter_columns() {
    let (mut studio, sine) = with_a_column();
    studio.run(Action::AddParamColumn { module: sine, param: sine::ATTACK });
    studio.run(Action::SetCursor { cursor: at(2, 3, 5), select: false });
    studio.keys(&["Right"]);
    assert_eq!(studio.app.view.cursor, at(2, COLUMN, 1), "from the end of the last track into the first column");
    studio.keys(&["Right", "Right"]);
    assert_eq!(studio.app.view.cursor, at(2, COLUMN + 1, 1), "a column has two places");
    studio.keys(&["Right", "Right"]);
    assert_eq!(studio.app.view.cursor, at(2, COLUMN + 1, 2), "and the last column is where it stops");

    studio.keys(&["Shift+Tab"]);
    assert_eq!(studio.app.view.cursor, at(2, COLUMN, 1));
    studio.keys(&["Left"]);
    assert_eq!(studio.app.view.cursor, at(2, 3, 5), "back into the last track");
    studio.keys(&["Tab", "Down"]);
    assert_eq!(studio.app.view.cursor, at(3, COLUMN, 1), "Tab goes from track to column as from track to track");
}

#[test]
fn a_full_stop_empties_the_cell_of_a_parameter_column_under_the_cursor() {
    let (mut studio, _) = with_a_column();
    type_at(&mut studio, 0, "10");
    type_at(&mut studio, 1, "20");
    studio.run(Action::SetCursor { cursor: at(0, COLUMN, 2), select: false });
    studio.keys(&["."]);
    assert_eq!(knobs(&studio, 0), [(1, 0x20)]);
    assert_eq!(studio.app.view.cursor.row, 1, "down by the edit step");

    studio.keys(&["Ctrl+Z"]);
    assert_eq!(knobs(&studio, 0), [(0, 0x10), (1, 0x20)]);
}

#[test]
fn the_cells_of_a_parameter_column_are_cut_copied_and_pasted_as_the_cells_of_a_track_are() {
    let (mut studio, _) = with_a_column();
    type_at(&mut studio, 0, "10");
    type_at(&mut studio, 2, "30");
    type_at(&mut studio, 9, "99");
    select(&mut studio, 0..=2, COLUMN..=COLUMN);
    studio.keys(&["Ctrl+C"]);
    studio.run(Action::SetCursor { cursor: at(8, COLUMN, 1), select: false });
    studio.keys(&["Ctrl+V"]);
    assert_eq!(knobs(&studio, 0), [(0, 0x10), (2, 0x30), (8, 0x10), (10, 0x30)], "the empty row 9 was pasted too");

    studio.keys(&["Ctrl+Z", "Ctrl+M"]);
    assert_eq!(knobs(&studio, 0), [(0, 0x10), (2, 0x30), (8, 0x10), (9, 0x99), (10, 0x30)], "paste mix keeps row 9");

    select(&mut studio, 0..=8, COLUMN..=COLUMN);
    studio.keys(&["Ctrl+X"]);
    assert_eq!(knobs(&studio, 0), [(9, 0x99), (10, 0x30)]);
}

#[test]
fn a_block_that_reaches_from_the_tracks_into_the_columns_is_copied_whole() {
    let (mut studio, _) = with_a_column();
    studio.run(Action::SetCursor { cursor: at(0, 3, 0), select: false });
    studio.run(Action::EnterNote(0));
    type_at(&mut studio, 0, "7F");
    select(&mut studio, 0..=0, 3..=COLUMN);
    studio.keys(&["Ctrl+C"]);
    studio.run(Action::SetCursor { cursor: at(16, 3, 0), select: false });
    studio.keys(&["Ctrl+V"]);
    assert_eq!(studio.cell(3, 16).note, Note::On(60));
    assert_eq!(knobs(&studio, 0), [(0, 0x7F), (16, 0x7F)]);

    studio.keys(&["Ctrl+A", "Delete"]);
    assert_eq!((studio.cell(3, 0).note, knobs(&studio, 0)), (Note::None, vec![]), "select all reaches the columns");
}

#[test]
fn notes_are_not_pasted_into_a_parameter_column_and_the_user_is_told() {
    let (mut studio, _) = with_a_column();
    studio.run(Action::SetCursor { cursor: at(0, 0, 0), select: false });
    studio.run(Action::EnterNote(0));
    studio.run(Action::SetCursor { cursor: at(0, 0, 0), select: false });
    studio.keys(&["Ctrl+C"]);
    studio.run(Action::SetCursor { cursor: at(4, COLUMN, 1), select: false });
    studio.keys(&["Ctrl+V"]);
    assert_eq!(knobs(&studio, 0), []);
    assert_eq!(
        studio.app.status,
        "1 of what was copied was left out: notes go into tracks, values into parameter columns"
    );
}

#[test]
fn the_values_between_the_first_and_the_last_selected_row_of_a_parameter_column_are_filled_in() {
    let (mut studio, _) = with_a_column();
    type_at(&mut studio, 0, "00");
    type_at(&mut studio, 4, "80");
    select(&mut studio, 0..=4, COLUMN..=COLUMN);
    studio.keys(&["Ctrl+I"]);
    assert_eq!(knobs(&studio, 0), [(0, 0x00), (1, 0x20), (2, 0x40), (3, 0x60), (4, 0x80)], "a sweep of the knob");
    assert_eq!(studio.app.status, "Sine level filled from 00 to 80 over 5 rows");
    assert_eq!(studio.app.undo_label(), Some("Fill parameter values"));

    select(&mut studio, 8..=12, COLUMN..=COLUMN);
    studio.keys(&["Ctrl+I"]);
    assert_eq!(
        studio.app.status,
        "To fill the rows between, put a value on the first and the last row of the selection"
    );
}

#[test]
fn a_parameter_column_is_removed_with_what_is_in_it_and_comes_back_with_undo() {
    let (mut studio, _) = with_a_column();
    type_at(&mut studio, 0, "42");
    studio.run(Action::RemoveParamColumn(0));
    assert!(studio.app.pattern().unwrap().columns.is_empty());
    assert_eq!(studio.app.undo_label(), Some("Remove the column for Sine level"));
    assert_eq!(studio.app.view.cursor.track, 3, "the cursor is back in the last track");

    studio.keys(&["Ctrl+Z"]);
    assert_eq!(knobs(&studio, 0), [(0, 0x42)]);
}

#[test]
fn with_more_or_fewer_tracks_the_cursor_stays_in_its_parameter_column() {
    let (mut studio, _) = with_a_column();
    studio.run(Action::SetTracks(6));
    assert_eq!(studio.app.view.cursor, at(0, 6, 1));
    studio.run(Action::SetTracks(2));
    assert_eq!(studio.app.view.cursor, at(0, 2, 1));
    studio.run(Action::Type('F'));
    assert_eq!(knobs(&studio, 0), [(0, 0xF0)]);
}

#[test]
fn the_commands_for_notes_leave_the_parameter_columns_as_they_are() {
    let (mut studio, _) = with_a_column();
    type_at(&mut studio, 0, "10");
    type_at(&mut studio, 1, "20");
    select(&mut studio, 0..=1, COLUMN..=COLUMN);
    let before = studio.app.undo_label().map(String::from);
    studio.keys(&["Ctrl+Up", "Ctrl+E", "Ctrl+Shift+E", "Ctrl+H"]);
    assert_eq!(knobs(&studio, 0), [(0, 0x10), (1, 0x20)]);
    assert_eq!(studio.app.undo_label().map(String::from), before, "nothing was done to undo");
}

#[test]
fn deleting_a_module_takes_its_columns_out_of_the_patterns_and_the_cursor_out_of_them() {
    let (mut studio, _) = with_a_column();
    let filter = studio.add("noot.filter");
    studio.run(Action::AddParamColumn { module: filter, param: filter::CUTOFF });
    assert_eq!(studio.app.view.cursor.track, COLUMN + 1);
    studio.run(Action::Select(Selected::Module(filter)));
    studio.run(Action::DeleteSelected);
    assert_eq!(studio.app.pattern().unwrap().columns.len(), 1);
    assert_eq!(studio.app.view.cursor.track, COLUMN, "the cursor is in the column that is left");
}
