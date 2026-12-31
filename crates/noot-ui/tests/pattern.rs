//! The pattern editor, worked with the keys and the mouse.

mod common;

use common::Display;
use egui::{Event, Key, Modifiers, pos2};
use noot_app::{Action, Cursor, Tab, effect_part};
use noot_doc::{Cell, Effect, Note};

/// A project with a synth called Lead and one pattern for it, shown in the pattern editor.
fn with_a_pattern() -> Display {
    let mut display = Display::new();
    let synth = display.add("noot.synth", [200.0, 200.0]);
    display.run(Action::RenameModule { id: synth, name: "Lead".into() });
    display.run(Action::AddPattern(synth));
    display.run(Action::ShowTab(Tab::Pattern));
    display
}

fn cell(display: &Display, track: usize, row: u32) -> Cell {
    display.app.pattern().unwrap().tracks[track].cells.get(&row).copied().unwrap_or_default()
}

fn cursor(row: u32, track: usize, part: usize) -> Cursor {
    Cursor { row, track, part }
}

/// A key that goes down and is held: the system sends its press again, three times.
fn hold(display: &mut Display, key: Key) {
    let press = |repeat| Event::Key { key, physical_key: None, pressed: true, repeat, modifiers: Modifiers::NONE };
    display.frame(vec![press(false)], Modifiers::NONE);
    (0..3).for_each(|_| display.frame(vec![press(true)], Modifiers::NONE));
}

#[test]
fn a_held_key_goes_on_moving_and_typing_and_runs_any_other_command_once() {
    let mut display = with_a_pattern();
    hold(&mut display, Key::ArrowDown);
    assert_eq!(display.app.view.cursor, cursor(4, 0, 0), "the cursor goes on down");
    hold(&mut display, Key::Space);
    assert!(display.app.playing(), "play is switched on once, and not on and off again");
    hold(&mut display, Key::F11);
    assert!(display.app.view.full_screen, "and so is full-screen editing");

    // A digit in the volume column is typed for as long as its key is held.
    display.run(Action::SetCursor { cursor: cursor(8, 0, 1), select: false });
    hold(&mut display, Key::Num4);
    assert_eq!([8, 9].map(|row| cell(&display, 0, row).volume), [Some(0x44); 2]);
    // So is a note off in the note column, which is a command with a key.
    display.run(Action::SetCursor { cursor: cursor(16, 0, 0), select: false });
    hold(&mut display, Key::Num1);
    assert!((16..20).all(|row| cell(&display, 0, row).note == Note::Off), "one for each time the key is sent");
}

#[test]
fn a_module_gets_its_first_pattern_from_the_plus_beside_its_name() {
    let mut display = Display::new();
    let synth = display.add("noot.synth", [200.0, 200.0]);
    display.run(Action::RenameModule { id: synth, name: "Lead".into() });
    display.run(Action::ShowTab(Tab::Pattern));
    assert!(display.app.pattern().is_none());
    assert_eq!(display.count("MAIN OUT"), 1, "only the meter says it: nobody writes a pattern for the sound card");

    display.click(display.beside("LEAD", "+"));
    assert!(display.shows("Pattern 1") && display.shows("Track 4"), "64 rows of 4 tracks to start with");
    assert_eq!(display.app.pattern().unwrap().module, synth);
}

#[test]
fn a_visualizer_has_no_row_in_the_list_of_patterns_until_it_has_a_pattern() {
    let mut display = Display::new();
    let synth = display.add("noot.synth", [200.0, 200.0]);
    display.run(Action::RenameModule { id: synth, name: "Lead".into() });
    let scope = display.add("noot.oscilloscope", [200.0, 400.0]);
    display.run(Action::ShowTab(Tab::Pattern));
    assert!(display.shows("LEAD"), "a synth is listed, so that it can get a pattern");
    assert!(!display.shows("OSCILLOSCOPE"), "a visualizer has no use for patterns");

    // A project of before may have a pattern for a visualizer. It is not hidden.
    display.run(Action::AddPattern(scope));
    assert!(display.shows("OSCILLOSCOPE") && display.shows("Pattern 1"));
}

#[test]
fn the_button_after_the_last_track_adds_one_and_the_cursor_goes_there() {
    let mut display = with_a_pattern();
    let last = display.find("Track 4");
    let add = display.find("+ Track");
    assert!(add.x > last.x && (add.y - last.y).abs() < 4.0, "beside the heading of the last track");

    display.click(add);
    assert_eq!(display.app.pattern().unwrap().tracks.len(), 5);
    assert_eq!(display.app.view.cursor, cursor(0, 4, 0));
    display.press(Key::Z);
    assert_eq!(cell(&display, 4, 0).note, Note::On(60), "a note can be typed there at once");
}

#[test]
fn the_button_that_adds_a_track_is_in_view_however_many_tracks_there_are() {
    let mut display = with_a_pattern();
    display.run(Action::SetTracks(20));
    display.run(Action::SetCursor { cursor: cursor(0, 0, 0), select: false });
    // The panel of the pattern stands to the right of the grid.
    let edge = display.find("Length in rows").x;
    assert!(display.find("Track 20").x > edge, "there is no room for them all");
    let add = display.find("+ Track");
    assert!(add.x < edge, "{add:?}");
    display.click(add);
    assert_eq!(display.app.pattern().unwrap().tracks.len(), 21);
    assert!(display.find("Track 21").x < display.find("+ Track").x, "the new track is in view, and not under it");
}

#[test]
fn a_note_key_writes_its_note_at_the_cursor_and_the_cursor_moves_down() {
    let mut display = with_a_pattern();
    display.press(Key::Z);
    display.press(Key::Q);
    assert_eq!(cell(&display, 0, 0).note, Note::On(60), "Z is the C of octave 4");
    assert_eq!(cell(&display, 0, 1).note, Note::On(72), "Q is the C above it");
    assert!(display.shows("C-4") && display.shows("C-5"));
    assert_eq!(display.app.view.cursor, cursor(2, 0, 0));
}

#[test]
fn the_1_key_writes_a_note_off_and_a_full_stop_empties_the_cell() {
    let mut display = with_a_pattern();
    display.press(Key::Num1);
    assert_eq!(cell(&display, 0, 0).note, Note::Off);
    assert!(display.shows("OFF"));

    display.press(Key::ArrowUp);
    display.press(Key::Period);
    assert!(cell(&display, 0, 0).is_empty() && !display.shows("OFF"));
}

#[test]
fn a_volume_is_typed_as_two_hex_digits_and_an_effect_as_a_letter_and_two() {
    let mut display = with_a_pattern();
    display.press(Key::ArrowRight);
    display.press(Key::Num4);
    display.press(Key::F);
    assert_eq!(cell(&display, 0, 0).volume, Some(0x4f));
    assert!(display.shows("4F"));

    display.run(Action::SetCursor { cursor: cursor(0, 0, 3), select: false });
    display.press(Key::Q);
    display.press(Key::Num8);
    display.press(Key::Num0);
    assert_eq!(cell(&display, 0, 0).effect, Some(Effect { command: 'Q', value: 0x80 }));
    assert!(display.shows("Q80"));
}

#[test]
fn letters_in_the_volume_column_play_no_notes_in_the_pattern() {
    let mut display = with_a_pattern();
    display.press(Key::ArrowRight);
    display.press(Key::Z);
    assert!(cell(&display, 0, 0).is_empty(), "Z is not a hex digit, and this is not the note column");
}

#[test]
fn a_click_on_a_cell_puts_the_cursor_there() {
    let mut display = with_a_pattern();
    let (track_2_volume, row_8) = (display.all("VOL")[1].x, display.find("08").y);
    display.click(pos2(track_2_volume - 4.0, row_8));
    assert_eq!(display.app.view.cursor, cursor(8, 1, 1), "the first digit of the volume");
    display.click(pos2(track_2_volume + 4.0, row_8));
    assert_eq!(display.app.view.cursor, cursor(8, 1, 2), "and the second");

    let track_3_note = display.all("NOTE")[2].x;
    display.click(pos2(track_3_note, row_8));
    assert_eq!(display.app.view.cursor, cursor(8, 2, 0));
}

#[test]
fn cells_selected_with_shift_are_copied_and_pasted_at_the_cursor() {
    let mut display = with_a_pattern();
    display.press(Key::Z);
    display.press(Key::X);
    display.press(Key::Home);
    display.press_with(Modifiers::SHIFT, Key::ArrowDown);
    display.frame(vec![Event::Copy], Modifiers::NONE);

    display.run(Action::SetCursor { cursor: cursor(8, 1, 0), select: false });
    display.frame(vec![Event::Paste(String::new())], Modifiers::NONE);
    assert_eq!(cell(&display, 1, 8).note, Note::On(60));
    assert_eq!(cell(&display, 1, 9).note, Note::On(62));
}

#[test]
fn only_the_rows_around_the_cursor_are_drawn() {
    let mut display = with_a_pattern();
    display.run(Action::SetRows(1000));
    display.run(Action::SelectAll);
    display.run(Action::SetCursor { cursor: cursor(500, 0, 0), select: false });
    assert!(display.shows("500"), "the cursor's row is in view");
    assert!(display.shows("490") && display.shows("510"), "with the rows around it");
    assert!(!display.shows("00") && !display.shows("999"), "and nothing far away");
    assert!(display.count("---") < 400, "about 36 rows of 4 tracks fit, {} cells were drawn", display.count("---"));
}

#[test]
fn while_the_song_plays_the_grid_keeps_the_playing_row_in_view() {
    let mut display = with_a_pattern();
    display.run(Action::SetRows(256));
    display.press(Key::Space);
    // A row lasts 6000 frames at 120 beats a minute and 4 rows to the beat.
    display.play_on(100 * 6000 + 3000);
    assert!(display.shows("row 100 of 256 - 4 rows to the beat"));
    assert!(display.shows("100") && !display.shows("00"), "row 100 is on the screen and row 0 has gone");

    display.press_with(common::CTRL, Key::F);
    assert!(!display.app.view.follow);
    assert!(display.shows("00"), "with Follow off the grid stays on the cursor");
}

#[test]
fn the_panel_on_the_right_changes_the_shape_of_the_pattern() {
    let mut display = with_a_pattern();
    display.click(display.beside("Length in rows", "+"));
    assert_eq!(display.app.pattern().unwrap().rows, 80, "a bar longer: it was four bars of 16 rows");
    display.click(display.beside("Length in rows", "-"));
    display.click(display.beside("Length in rows", "-"));
    assert_eq!(display.app.pattern().unwrap().rows, 48, "and whole bars shorter");
    display.click(display.beside("Tracks", "-"));
    assert_eq!(display.app.pattern().unwrap().tracks.len(), 3);
    assert!(!display.shows("Track 4"));

    display.click(display.beside("Beats in a bar", "-"));
    assert_eq!(display.app.pattern().unwrap().time_signature, (3, 4));
    assert!(display.shows("3/4"), "the transport shows it too");
}

#[test]
fn the_panel_gives_every_track_another_effect_column_which_is_typed_into_and_clicked_on() {
    let mut display = with_a_pattern();
    assert!(display.shows("FX columns") && !display.shows("FX2"));
    display.click(display.beside("FX columns", "+"));
    assert_eq!(display.app.pattern().unwrap().more_effects, 1);
    assert_eq!((display.count("FX"), display.count("FX2")), (4, 4), "one for each of the four tracks");

    // The new column stands straight after the first effect column, before the pan.
    display.click_on("Pan");
    let (fx, fx2, pan) = (display.all("FX")[1].x, display.all("FX2")[1].x, display.all("PAN")[1].x);
    assert!(fx < fx2 && fx2 < pan, "{fx} {fx2} {pan}");
    let row_8 = display.find("08").y;
    display.click(pos2(fx2 - 8.0, row_8));
    assert_eq!(display.app.view.cursor, cursor(8, 1, effect_part(1)), "the letter of the second effect of track 2");
    [Key::C, Key::Num4, Key::Num0].into_iter().for_each(|key| display.press(key));
    let second = Cell { more: [Some(Effect { command: 'C', value: 0x40 }), None, None], ..Cell::default() };
    assert_eq!(cell(&display, 1, 8), second);
    assert!(display.shows("C40"));
    display.click(pos2(pan + 4.0, row_8));
    assert_eq!(display.app.view.cursor, cursor(8, 1, 7), "the columns after it are found where they are drawn");

    // Taking the column away takes what was in it.
    display.click(display.beside("FX columns", "-"));
    assert!(!display.shows("FX2") && !display.shows("C40"));
    assert_eq!(cell(&display, 1, 8), Cell::default());
    display.click(display.beside("FX columns", "-"));
    assert_eq!(display.app.status, "A track always has one effect column");
}

#[test]
fn the_octave_of_the_note_keys_is_changed_in_the_tools_row() {
    let mut display = with_a_pattern();
    display.click(display.beside("Octave", "+"));
    assert_eq!(display.app.view.octave, 5);
    display.press(Key::Z);
    assert_eq!(cell(&display, 0, 0).note, Note::On(72));
}

#[test]
fn changing_the_rows_to_the_beat_asks_first_when_a_note_would_move() {
    let mut display = with_a_pattern();
    display.run(Action::SetCursor { cursor: cursor(1, 0, 0), select: false });
    display.press(Key::Z);
    // Row 1 of 4 to the beat is a quarter of a beat in, which is no row of 3 to the beat.
    let type_three = |display: &mut Display| {
        display.click(display.beside("Rows to the beat", "4"));
        display.press_with(common::CTRL, Key::A);
        display.type_text("3");
        display.press(Key::Enter);
        (0..30).for_each(|_| display.settle());
    };
    type_three(&mut display);
    assert!(display.shows("Change Pattern 1 to 3 rows to the beat?"));
    assert_eq!(display.app.pattern().unwrap().rows_per_beat, 4, "not until the answer");

    display.click_on("Cancel");
    assert_eq!(display.app.pattern().unwrap().rows_per_beat, 4);

    type_three(&mut display);
    display.click_on("Change");
    let pattern = display.app.pattern().unwrap();
    assert_eq!((pattern.rows_per_beat, pattern.rows), (3, 48), "still 16 beats long");
    assert_eq!(cell(&display, 0, 1).note, Note::On(60), "three quarters of a row late is nearest to row 1");
}

#[test]
fn the_rows_to_the_beat_are_halved_and_doubled_by_their_buttons_with_every_note_still_on_a_row() {
    let mut display = with_a_pattern();
    display.run(Action::SetCursor { cursor: cursor(1, 0, 0), select: false });
    display.press(Key::Z);
    // One more would be 5 to the beat, where the note on row 1 is on no row. Twice is 8.
    display.click(display.beside("Rows to the beat", "*2"));
    let pattern = display.app.pattern().unwrap();
    assert_eq!((pattern.rows_per_beat, pattern.rows), (8, 128), "twice the rows: as long in beats as it was");
    assert_eq!(cell(&display, 0, 2).note, Note::On(60), "the note is a quarter of a beat in, as it was");
    assert!(display.app.dialog.is_none(), "nothing has to be asked");

    display.click(display.beside("Rows to the beat", "/2"));
    let pattern = display.app.pattern().unwrap();
    assert_eq!((pattern.rows_per_beat, pattern.rows), (4, 64));
    assert_eq!(cell(&display, 0, 1).note, Note::On(60));
}

#[test]
fn a_number_in_the_panel_of_the_pattern_is_typed_where_it_is_shown() {
    let mut display = with_a_pattern();
    let type_beside = |display: &mut Display, label: &str, shown: &str, typed: &str| {
        display.click(display.beside(label, shown));
        display.press_with(common::CTRL, Key::A);
        display.type_text(typed);
        display.press(Key::Enter);
    };
    type_beside(&mut display, "Length in rows", "64", "24");
    assert_eq!(display.app.pattern().unwrap().rows, 24);
    type_beside(&mut display, "Rows to the beat", "4", "6");
    assert_eq!(display.app.pattern().unwrap().rows_per_beat, 6);
    type_beside(&mut display, "Beats in a bar", "4", "7");
    type_beside(&mut display, "Beat is a 1/", "4", "8");
    assert_eq!(display.app.pattern().unwrap().time_signature, (7, 8));
    // Swing is typed as it is shown: from 50%.
    type_beside(&mut display, "Swing", "song", "62%");
    assert_eq!(display.app.pattern().unwrap().swing, Some(12));
    // What is no number, or a number that the setting cannot have, changes nothing.
    type_beside(&mut display, "Beat is a 1/", "8", "3");
    type_beside(&mut display, "Tracks", "4", "many");
    let pattern = display.app.pattern().unwrap();
    assert_eq!((pattern.time_signature, pattern.tracks.len()), ((7, 8), 4));
}

#[test]
fn a_number_that_was_typed_is_taken_when_the_next_click_is_in_a_field_above_it() {
    let mut display = with_a_pattern();
    display.click(display.beside("Rows to the beat", "4"));
    display.press_with(common::CTRL, Key::A);
    display.type_text("6");
    // No Enter: the field is left by the click into another one.
    display.click(display.beside("Length in rows", "64"));
    assert_eq!(display.app.pattern().unwrap().rows_per_beat, 6);
    display.press_with(common::CTRL, Key::A);
    display.type_text("24");
    display.press(Key::Enter);
    assert_eq!(display.app.pattern().unwrap().rows, 24, "and the field above takes what is typed in it");
}

// ---- The pan, delay and fine-tune columns

#[test]
fn a_column_is_brought_into_view_with_its_switch_in_the_tools_row() {
    let mut display = with_a_pattern();
    assert_eq!((display.count("PAN"), display.count("DLY"), display.count("TUNE")), (0, 0, 0));
    display.click_on("Pan");
    assert_eq!((display.count("PAN"), display.count("DLY")), (4, 0), "one in each track");
    assert_eq!(display.app.columns()[..3], [true, false, false]);

    display.click_on("Pan");
    assert_eq!(display.count("PAN"), 0, "with nothing in it, it goes again");
}

#[test]
fn the_arrow_keys_reach_a_column_in_view_and_digits_typed_there_are_its_value() {
    let mut display = with_a_pattern();
    display.press(Key::Z);
    display.press(Key::ArrowUp);
    display.click_on("Pan");
    // Past the two digits of the volume and the three places of the effect.
    (0..6).for_each(|_| display.press(Key::ArrowRight));
    assert_eq!(display.app.view.cursor, cursor(0, 0, 6));
    display.press(Key::Num2);
    display.press(Key::Num0);
    assert_eq!(cell(&display, 0, 0).pan, Some(0x20), "half way to the left");
    assert!(display.shows("20"));
}

#[test]
fn a_fine_tune_below_the_note_is_typed_with_the_minus_key() {
    let mut display = with_a_pattern();
    display.press(Key::Z);
    display.click_on("Tune");
    display.run(Action::SetCursor { cursor: cursor(0, 0, 10), select: false });
    display.press(Key::Minus);
    display.press(Key::Num1);
    display.press(Key::Num5);
    assert_eq!(cell(&display, 0, 0).tune, Some(-15));
    assert!(display.shows("-15"));
}

#[test]
fn a_click_reaches_the_digits_of_a_column_that_is_in_view() {
    let mut display = with_a_pattern();
    display.click_on("Delay");
    display.click_on("Tune");
    let (delay, tune, row_8) = (display.all("DLY")[1].x, display.all("TUNE")[1].x, display.find("08").y);
    display.click(pos2(delay + 4.0, row_8));
    assert_eq!(display.app.view.cursor, cursor(8, 1, 9), "the second digit of the delay of track 2");
    display.click(pos2(tune + 9.0, row_8));
    assert_eq!(display.app.view.cursor, cursor(8, 1, 11), "the ones of the fine tune");
    display.click(pos2(tune - 9.0, row_8));
    assert_eq!(display.app.view.cursor, cursor(8, 1, 10), "on the sign of the fine tune: the tens, not the delay");

    let track_3_note = display.all("NOTE")[2].x;
    display.click(pos2(track_3_note, row_8));
    assert_eq!(display.app.view.cursor, cursor(8, 2, 0), "the tracks are wider, and a click still finds them");
}

#[test]
fn a_column_with_something_in_it_cannot_be_put_out_of_view() {
    let mut display = with_a_pattern();
    display.click_on("Delay");
    display.run(Action::SetCursor { cursor: cursor(0, 0, 8), select: false });
    display.press(Key::Num8);
    display.press(Key::Num0);
    display.click_on("Delay");
    assert_eq!(display.count("DLY"), 4);
    assert!(display.shows("The delay column has something in it, so it stays in view"));
}

// ---- Swing

#[test]
fn swing_is_set_for_the_pattern_or_for_the_song_in_the_panel_on_the_right() {
    let mut display = with_a_pattern();
    assert!(display.shows("song"), "a new pattern has the swing of the song");
    display.click(display.beside("Swing of the song", "+"));
    assert_eq!(display.app.doc().swing, 4);
    assert!(display.shows("54%"));

    for _ in 0..5 {
        display.click(display.beside("Swing", "+"));
    }
    assert_eq!(display.app.pattern().unwrap().swing, Some(16), "from the song's, to 50%, then four steps of four");
    assert!(display.shows("66%"), "the swing of triplets");

    for _ in 0..5 {
        display.click(display.beside("Swing", "-"));
    }
    assert_eq!(display.app.pattern().unwrap().swing, None, "below 50% it has the swing of the song again");
}

// ---- Selecting with the mouse

/// The note cell of the first track in a row of the pattern, found by the number of the row
/// at the left of the grid.
fn note_cell(display: &Display, row: u32) -> egui::Pos2 {
    display.all(&format!("{row:02}"))[0] + egui::vec2(40.0, 0.0)
}

fn selected_rows(display: &Display) -> std::ops::RangeInclusive<u32> {
    display.app.selection().expect("some cells are selected").rows
}

#[test]
fn a_drag_up_or_down_on_a_volume_or_an_effect_changes_its_number_and_a_drag_on_a_note_selects() {
    let mut display = with_a_pattern();
    // A C on the first row, with a cut a quarter of the way into the row.
    display.press(Key::Z);
    display.run(Action::SetCursor { cursor: cursor(0, 0, 3), select: false });
    [Key::C, Key::Num4, Key::Num0].into_iter().for_each(|key| display.press(key));
    display.run(Action::SetCursor { cursor: cursor(8, 0, 0), select: false });
    let (row, volume, effect) = (display.find("C-4").y, display.all("VOL")[0].x, display.all("FX")[0].x);

    // A note with no volume is at full volume, which is FF. Down is less: a step for every 2 points.
    display.drag(pos2(volume, row), pos2(volume, row + 20.0));
    assert_eq!(cell(&display, 0, 0).volume, Some(0xff - 10));
    // Up is more.
    display.drag(pos2(effect, row), pos2(effect, row - 32.0));
    assert_eq!(cell(&display, 0, 0).effect, Some(Effect { command: 'C', value: 0x50 }));
    assert!(display.app.selection().is_none(), "neither drag selected anything");

    // Each drag is one step to undo.
    display.press_with(common::CTRL, Key::Z);
    assert_eq!(cell(&display, 0, 0).effect, Some(Effect { command: 'C', value: 0x40 }));
    assert_eq!(cell(&display, 0, 0).volume, Some(0xff - 10));
    display.press_with(common::CTRL, Key::Z);
    assert_eq!(cell(&display, 0, 0).volume, None);

    // Where there is no number to change, and on a note, a drag selects as it did.
    display.drag(pos2(effect, note_cell(&display, 2).y), pos2(effect, note_cell(&display, 4).y));
    assert_eq!(selected_rows(&display), 2..=4, "these rows have no effect");
    display.drag(note_cell(&display, 0), note_cell(&display, 3));
    assert_eq!(selected_rows(&display), 0..=3);
    assert_eq!(cell(&display, 0, 0).volume, None, "and nothing was changed");
}

#[test]
fn a_selection_that_is_dragged_in_a_grid_that_is_scrolled_sideways_stays_in_its_track() {
    let mut display = with_a_pattern();
    (0..23).for_each(|_| display.run(Action::AddTrack));
    // A D in track 20, and the cursor in the last track: the first tracks are out of view.
    display.run(Action::SetCursor { cursor: cursor(2, 20, 0), select: false });
    display.press(Key::X);
    display.run(Action::SetCursor { cursor: cursor(0, 23, 0), select: false });
    let rows = note_cell(&display, 3).y - note_cell(&display, 2).y;
    let d = display.find("D-4");
    display.drag(d, d + egui::vec2(0.0, 2.0 * rows));
    let selected = display.app.selection().expect("some cells are selected");
    assert_eq!((selected.tracks, selected.rows), (20..=20, 2..=4), "the cells the pointer went over");
}

#[test]
fn the_pattern_stays_still_while_a_selection_is_dragged_so_a_few_rows_can_be_picked() {
    let mut display = with_a_pattern();
    display.run(Action::SetCursor { cursor: cursor(32, 0, 0), select: false });
    // Rows 40 to 43 are below the middle of the grid, where the cursor is kept.
    let (from, to) = (note_cell(&display, 40), note_cell(&display, 43));
    display.drag_and_hold(from, to, 30);
    assert_eq!(selected_rows(&display), 40..=43, "the rows the pointer went over, and no more");
    assert_eq!(note_cell(&display, 40), from, "half a second on, row 40 is where it was");

    display.let_go(to);
    assert_eq!(selected_rows(&display), 40..=43);
    assert_eq!(display.app.view.cursor.row, 43);
}

#[test]
fn held_at_the_bottom_edge_a_dragged_selection_scrolls_a_few_rows_a_second() {
    let mut display = with_a_pattern();
    // The row at the bottom of the grid: the last one whose number is on the screen.
    let bottom = (0..64).rev().find(|row| !display.all(&format!("{row:02}")).is_empty()).unwrap();
    assert!(bottom < 50, "there are rows out of view below: the last in view is {bottom}");
    let (from, edge) = (note_cell(&display, 2), note_cell(&display, bottom));
    display.drag_and_hold(from, edge, 0);
    let reached = *selected_rows(&display).end();

    // A second with the pointer held there.
    (0..60).for_each(|_| display.frame(Vec::new(), egui::Modifiers::NONE));
    let after_a_second = *selected_rows(&display).end();
    let scrolled = after_a_second - reached;
    assert!((2..=8).contains(&scrolled), "it scrolled {scrolled} rows in a second");
    assert_eq!(*selected_rows(&display).start(), 2, "the selection still starts where the button went down");

    // Back inside the grid, it stops.
    display.frame(vec![egui::Event::PointerMoved(from)], egui::Modifiers::NONE);
    display.settle();
    let stopped_at = *selected_rows(&display).end();
    (0..60).for_each(|_| display.frame(Vec::new(), egui::Modifiers::NONE));
    assert_eq!(*selected_rows(&display).end(), stopped_at);
}

#[test]
fn held_at_the_top_edge_a_dragged_selection_scrolls_back_up() {
    let mut display = with_a_pattern();
    display.run(Action::SetCursor { cursor: cursor(40, 0, 0), select: false });
    let top = (0..64).find(|row| !display.all(&format!("{row:02}")).is_empty()).unwrap();
    assert!(top > 10, "there are rows out of view above: the first in view is {top}");
    let (from, edge) = (note_cell(&display, 40), note_cell(&display, top));
    display.drag_and_hold(from, edge, 60);
    let reached = *selected_rows(&display).start();
    assert!((top - 8..=top - 2).contains(&reached), "from row {top} it scrolled up to row {reached} in a second");
    assert_eq!(*selected_rows(&display).end(), 40);
}
