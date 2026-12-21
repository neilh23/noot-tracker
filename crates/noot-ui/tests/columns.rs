//! Parameter columns in the pattern editor, worked with the keys and the mouse.

mod common;

use common::Display;
use egui::{Key, pos2};
use noot_app::{Action, Cursor, Tab};
use noot_doc::Id;
use noot_modules::{filter, sine};

/// A sine called Lead with one pattern of four tracks, shown in the pattern editor, and a
/// filter beside it. Returns (display, sine, filter).
fn with_a_pattern() -> (Display, Id, Id) {
    let mut display = Display::new();
    let filter = display.add("noot.filter", [500.0, 200.0]);
    let sine = display.add("noot.sine", [200.0, 200.0]);
    display.run(Action::RenameModule { id: sine, name: "Lead".into() });
    display.run(Action::AddPattern(sine));
    display.run(Action::ShowTab(Tab::Pattern));
    (display, sine, filter)
}

/// The same, with a column for the level of the sine. The cursor is on its first digit.
fn with_a_column() -> Display {
    let (mut display, sine, _) = with_a_pattern();
    display.run(Action::AddParamColumn { module: sine, param: sine::LEVEL });
    display
}

/// The first parameter column comes after the four tracks.
const COLUMN: usize = 4;

fn cursor(row: u32, track: usize, part: usize) -> Cursor {
    Cursor { row, track, part }
}

/// What is written in the first parameter column: (row, where the knob goes).
fn knobs(display: &Display) -> Vec<(u32, u8)> {
    display.app.pattern().unwrap().columns[0].cells.iter().map(|(row, knob)| (*row, *knob)).collect()
}

#[test]
fn a_pattern_with_no_parameter_columns_says_how_to_add_one() {
    let (display, _, _) = with_a_pattern();
    assert!(display.shows("PARAMETER COLUMNS"));
    assert!(display.shows("None yet. + adds a column that sets a"));
}

#[test]
fn the_plus_beside_parameter_columns_lists_the_settings_of_every_module_and_a_click_adds_a_column() {
    let (mut display, sine, filter) = with_a_pattern();
    display.click(display.beside("PARAMETER COLUMNS", "+"));
    // The names are in the list of patterns on the left too: the copies in the menu are on the right.
    let in_the_menu = |name: &str| display.all(name).last().unwrap().y;
    assert!(in_the_menu("LEAD") < in_the_menu("FILTER"), "the module that plays the pattern comes first");

    display.click_on("resonance");
    let pattern = display.app.pattern().unwrap();
    assert_eq!((pattern.columns[0].module, pattern.columns[0].param), (filter, filter::RESONANCE));
    assert!(display.shows("RESONANCE"), "the heading of the column in the grid");
    assert!(display.shows("Filter resonance"), "and its name in the list beside the grid");
    assert!(display.shows("Undo: Add a column for Filter resonance"));

    display.click(display.beside("PARAMETER COLUMNS", "+"));
    display.click_on("level");
    let pattern = display.app.pattern().unwrap();
    assert_eq!((pattern.columns[1].module, pattern.columns[1].param), (sine, sine::LEVEL));
    assert_eq!(display.app.view.cursor, cursor(0, COLUMN + 1, 1), "the cursor is in the new column");
}

#[test]
fn the_list_of_settings_says_which_of_them_have_a_column() {
    let mut display = with_a_column();
    display.click(display.beside("PARAMETER COLUMNS", "+"));
    let (level, attack) = (display.find("level"), display.find("attack"));
    let said = display.find("has a column");
    assert_eq!(display.count("has a column"), 1);
    assert!((said.y - level.y).abs() < 4.0 && (said.y - attack.y).abs() > 10.0, "on the line of the level");
}

#[test]
fn digits_typed_in_a_parameter_column_are_shown_in_it_and_letters_play_no_notes() {
    let mut display = with_a_column();
    display.press(Key::Num8);
    display.press(Key::C);
    assert_eq!(knobs(&display), [(0, 0x8C)], "C is a digit here, not a note");
    assert!(display.shows("8C"));
    assert!(display.shows("Lead level goes to 55 % on row 0"));
    assert_eq!(display.app.view.cursor, cursor(1, COLUMN, 1));

    display.press(Key::Z);
    assert_eq!(knobs(&display), [(0, 0x8C)]);
    assert!(display.app.pattern().unwrap().tracks.iter().all(|track| track.cells.is_empty()), "no note was written");
}

#[test]
fn a_click_on_a_cell_of_a_parameter_column_puts_the_cursor_on_its_digit() {
    let mut display = with_a_column();
    let (level, row_8) = (display.find("LEVEL").x, display.find("08").y);
    display.click(pos2(level - 4.0, row_8));
    assert_eq!(display.app.view.cursor, cursor(8, COLUMN, 1), "the first digit");
    display.click(pos2(level + 4.0, row_8));
    assert_eq!(display.app.view.cursor, cursor(8, COLUMN, 2), "and the second");

    let track_4_note = display.all("NOTE")[3].x;
    display.click(pos2(track_4_note, row_8));
    assert_eq!(display.app.view.cursor, cursor(8, 3, 0), "the tracks are still where a click finds them");
}

#[test]
fn the_arrow_keys_walk_from_the_last_track_into_a_parameter_column_and_delete_empties_its_cell() {
    let mut display = with_a_column();
    display.run(Action::SetCursor { cursor: cursor(0, 3, 5), select: false });
    display.press(Key::ArrowRight);
    assert_eq!(display.app.view.cursor, cursor(0, COLUMN, 1));
    display.press(Key::Num4);
    display.press(Key::Num0);
    assert_eq!(knobs(&display), [(0, 0x40)]);

    display.press(Key::ArrowUp);
    display.press(Key::Period);
    assert_eq!(knobs(&display), []);
    assert!(!display.shows("40"));
}

#[test]
fn a_click_on_the_name_of_a_parameter_column_puts_the_cursor_in_it() {
    let mut display = with_a_column();
    display.run(Action::SetCursor { cursor: cursor(6, 0, 0), select: false });
    display.click_on("Lead level");
    assert_eq!(display.app.view.cursor, cursor(6, COLUMN, 1), "on the row it was on");
}

#[test]
fn the_x_beside_the_name_of_a_parameter_column_takes_it_out_of_the_pattern() {
    let mut display = with_a_column();
    display.press(Key::Num8);
    display.click(display.beside("Lead level", "x"));
    assert!(display.app.pattern().unwrap().columns.is_empty());
    assert!(!display.shows("LEVEL") && !display.shows("Lead level"));
    assert!(display.shows("Undo: Remove the column for Lead level"));
}
