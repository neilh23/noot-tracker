//! Recording the moves of controllers, worked with the mouse and the keys.

mod common;

use common::Display;
use egui::{Key, Pos2, pos2, vec2};
use noot_app::{Action, NewController, RecordMode, Selected, Tab};
use noot_doc::{Id, ParamRef};
use noot_modules::sine;
use noot_ui::desk;

/// The frames of sound in a beat: the song is at 120 beats a minute.
const BEAT: usize = 24_000;

/// A sine called Lead with a pattern that the song plays for four bars. A knob for its
/// level is at (100, 100) on the first view of the controller editor, which is shown.
/// Returns (display, the view).
fn on_stage() -> (Display, Id) {
    let mut display = Display::new();
    let sine = display.add("noot.sine", [200.0, 200.0]);
    display.run(Action::RenameModule { id: sine, name: "Lead".into() });
    display.run(Action::AddPattern(sine));
    let pattern = display.app.pattern().unwrap().id;
    display.run(Action::AddBlock { pattern, start: 0 });
    display.run(Action::SetSongMode(true));
    display.run(Action::ShowTab(Tab::Controllers));
    let level = ParamRef { module: sine, param: sine::LEVEL };
    display.run(Action::AddController { new: NewController::Knob(level), pos: Some([100.0, 100.0]) });
    display.run(Action::Select(Selected::Nothing));
    let view = display.app.desk().unwrap().id;
    // The audio thread has the song before it is played.
    display.play_on(2048);
    (display, view)
}

/// The middle of the knob, on the screen.
fn knob(display: &Display) -> Pos2 {
    pos2(desk::TAGGED + 156.0, display.find("TAGGED SETTINGS").y - 22.0 + 180.0)
}

/// Records a take: the knob is turned up a beat and a half into the song, in the middle of a
/// row of moves, and down again a beat after that.
fn with_a_take() -> (Display, Id) {
    let (mut display, view) = on_stage();
    display.click_on("Record");
    display.run(Action::Play);
    display.play_on(BEAT * 3 / 2 + BEAT / 32);
    let knob = knob(&display);
    display.drag(knob, knob - vec2(0.0, 45.0));
    display.play_on(BEAT);
    display.drag(knob, knob + vec2(0.0, 60.0));
    display.run(Action::Stop);
    (display, view)
}

/// The moves in the first column of the pattern recorded first: (row, where the controller is put).
fn moves(display: &Display, view: Id) -> Vec<(u32, u8)> {
    let pattern =
        display.app.doc().patterns.iter().find(|pattern| pattern.module == view).expect("moves were recorded");
    pattern.columns[0].cells.iter().map(|(row, cell)| (*row, *cell)).collect()
}

#[test]
fn the_record_button_of_the_controller_editor_turns_record_on_and_r_turns_it_off_again() {
    let (mut display, _) = on_stage();
    display.click_on("Record");
    assert!(display.app.view.record);
    assert!(display.shows("Record is on: the moves of controllers are kept while the song plays"));
    assert!(!display.app.recording(), "nothing is kept until the song plays");
    display.run(Action::Play);
    assert!(display.app.recording());

    display.press(Key::R);
    assert!(!display.app.view.record && display.shows("Record is off"));
}

#[test]
fn the_choice_beside_record_says_what_becomes_of_the_moves_recorded_before() {
    let (mut display, _) = on_stage();
    assert_eq!(display.app.view.record_mode, RecordMode::Touch);
    display.click_on("Overwrite");
    assert_eq!(display.app.view.record_mode, RecordMode::Overwrite);
    assert!(display.shows("Recording takes out every move that was there before"));
    display.click_on("Add");
    assert_eq!(display.app.view.record_mode, RecordMode::Add);
    display.click_on("Touch");
    assert_eq!(display.app.view.record_mode, RecordMode::Touch);
}

#[test]
fn a_knob_turned_while_the_song_plays_with_record_on_is_recorded_where_the_song_was() {
    let (display, view) = with_a_take();
    // Sixteen rows to the beat: a beat and a half in is row 24.
    assert_eq!(moves(&display, view), [(24, 0xCC), (40, 0x66)], "up to 80 %, and down to 40 %");
    assert!(display.shows("Undo: Record moves on View 1"));
}

#[test]
fn a_view_with_recorded_moves_has_a_lane_in_the_song_editor() {
    let (mut display, _) = on_stage();
    display.run(Action::ShowTab(Tab::Song));
    assert!(!display.shows("View 1") && display.shows("1 lanes - 1 blocks - 1 patterns"));

    let (mut display, _) = with_a_take();
    display.run(Action::ShowTab(Tab::Song));
    assert!(display.shows("2 lanes - 2 blocks - 2 patterns"));
    let (lead, view) = (display.find("Lead"), display.find("View 1"));
    assert!(view.y > lead.y, "under the lanes of the modules");
    assert!(display.shows("Controller moves"), "what the lane holds, where a module says what it is");
    assert!((display.find("Moves 1").y - view.y).abs() < 30.0, "the block of the take is on that lane");
}

#[test]
fn a_double_click_on_a_block_of_moves_shows_them_in_the_pattern_editor_to_be_tidied_by_hand() {
    let (mut display, view) = with_a_take();
    display.run(Action::ShowTab(Tab::Song));
    display.double_click(display.find("Moves 1") + vec2(0.0, 14.0));
    assert_eq!(display.app.view.tab, Tab::Pattern);
    assert!(display.shows("View 1 - Moves 1"), "the view it belongs to, and its name");
    assert!(display.shows("VIEW 1"), "the view is in the list of patterns, under the modules");
    assert!(display.shows("LEAD LEVEL"), "the column is named after its controller");
    assert_eq!(display.count("CC"), 1, "the move at row 24 is in view");

    // The cursor is on the first digit of the first row: typing puts the knob somewhere there too.
    display.press(Key::Num4);
    display.press(Key::Num0);
    assert_eq!(moves(&display, view), [(0, 0x40), (24, 0xCC), (40, 0x66)]);
}

#[test]
fn the_moves_of_a_controller_that_has_gone_are_shown_as_a_pattern_with_no_column() {
    let (mut display, view) = with_a_take();
    let controller = display.app.desk().unwrap().controllers[0].id;
    display.run(Action::Select(Selected::Controller(controller)));
    display.run(Action::DeleteSelected);
    let moves = display.app.doc().patterns.iter().find(|pattern| pattern.module == view).unwrap().clone();
    assert_eq!((moves.tracks.len(), moves.columns.len()), (0, 0));

    display.run(Action::SelectPattern(moves.id));
    display.run(Action::ShowTab(Tab::Pattern));
    display.frame(Vec::new(), Default::default());
    assert!(display.shows("Moves 1"));
}

#[test]
fn record_and_its_choice_are_at_hand_in_performance_mode() {
    let (mut display, _) = on_stage();
    display.press(Key::F12);
    assert!(display.shows("Performance mode"));
    display.click_on("Record");
    assert!(display.app.view.record);
    display.click_on("Add");
    assert_eq!(display.app.view.record_mode, RecordMode::Add);
}
