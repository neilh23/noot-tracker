//! Recording the moves of controllers: with record on, what is played on a view of the
//! controller editor while the song plays is kept in a pattern on the lane of that view.

mod common;

use common::*;
use noot_app::{Action, MOVES_PER_BEAT, NewController, RecordMode, Selected, Tab};
use noot_core::TICKS_PER_BEAT as BEATS;
use noot_doc::{ControllerKind, Id, MidiTarget, ParamRef, Pattern};
use noot_modules::sine;

/// The frames that a row of a pattern of recorded moves lasts.
const ROW_OF_MOVES: usize = BEAT / MOVES_PER_BEAT as usize;

/// A song of four bars: a sine that holds a note all the way through. On the first view of
/// the controller editor are a knob for the level of the sine and one for how long it
/// takes to die away. Returns (studio, the level, the knob for the level, the other knob, the view).
fn on_stage() -> (Studio, ParamRef, Id, Id, Id) {
    let mut studio = Studio::new();
    let sine = studio.add_wired("noot.sine");
    studio.run(Action::AddPattern(sine));
    studio.run(Action::EnterNote(0));
    let pattern = studio.app.pattern().unwrap().id;
    studio.run(Action::AddBlock { pattern, start: 0 });
    studio.run(Action::SetSongMode(true));
    studio.run(Action::ShowTab(Tab::Controllers));
    let level = ParamRef { module: sine, param: sine::LEVEL };
    let knob = add(&mut studio, NewController::Knob(level));
    let other = add(&mut studio, NewController::Knob(ParamRef { module: sine, param: sine::RELEASE }));
    let view = studio.app.desk().unwrap().id;
    // The audio thread has the song before it is played.
    studio.settle();
    (studio, level, knob, other, view)
}

fn add(studio: &mut Studio, new: NewController) -> Id {
    studio.run(Action::AddController { new, pos: None });
    match studio.app.view.selected {
        Selected::Controller(id) => id,
        _ => panic!("no controller was added: {}", studio.app.status),
    }
}

/// Starts the song from its start, and plays on to the middle of a row of moves.
fn play_to(studio: &mut Studio, row: usize) {
    studio.run(Action::Play);
    studio.sound(ROW_OF_MOVES / 2);
    play_on(studio, row);
}

/// Plays the song on by a number of rows of moves, a row at a time as the screen would.
fn play_on(studio: &mut Studio, rows: usize) {
    for _ in 0..rows {
        studio.sound(ROW_OF_MOVES);
    }
}

fn stop(studio: &mut Studio) {
    studio.run(Action::Stop);
    studio.app.tick();
}

/// Moves a controller to a place and lets go of it.
fn put(studio: &mut Studio, id: Id, across: f32) {
    studio.run(Action::PlayController { id, at: [across, 0.0], done: true });
}

/// Moves a controller to a place and keeps hold of it.
fn hold(studio: &mut Studio, id: Id, across: f32) {
    studio.run(Action::PlayController { id, at: [across, 0.0], done: false });
}

/// The patterns of moves recorded on a view.
fn patterns(studio: &Studio, view: Id) -> Vec<&Pattern> {
    studio.app.doc().patterns.iter().filter(|pattern| pattern.module == view).map(|pattern| &**pattern).collect()
}

/// The blocks on the lane of a view, as (name of the pattern, start, length), in beats.
fn blocks(studio: &Studio, view: Id) -> Vec<(String, i64, i64)> {
    let doc = studio.app.doc();
    let lane = doc.lanes.iter().find(|lane| lane.module == view);
    let named = |block: &noot_doc::Block| {
        (doc.pattern(block.pattern).unwrap().name.clone(), block.start / BEATS, block.length / BEATS)
    };
    lane.map_or(Vec::new(), |lane| lane.blocks.iter().map(named).collect())
}

/// The moves of a controller in a pattern of recorded moves: each row that has one, and
/// where it puts the controller, from 00 to FF.
fn moves(studio: &Studio, pattern: &str, controller: Id) -> Vec<(u32, u8)> {
    let pattern = studio.app.doc().patterns.iter().find(|p| p.name == pattern).expect("there is such a pattern");
    let column = pattern.columns.iter().find(|column| (column.module, column.param) == (controller, 0));
    column.map_or(Vec::new(), |column| column.cells.iter().map(|(row, cell)| (*row, *cell)).collect())
}

/// A first take: the knob is put at the top on row 16, half way on row 32 and at the bottom
/// on row 60, and the other knob at the top on row 20. Stop ends the take and switches
/// record off. Record is on again here, for a later take.
fn with_a_take() -> (Studio, ParamRef, Id, Id, Id) {
    let (mut studio, level, knob, other, view) = on_stage();
    studio.run(Action::ToggleRecord);
    play_to(&mut studio, 16);
    put(&mut studio, knob, 1.0);
    play_on(&mut studio, 4);
    put(&mut studio, other, 1.0);
    play_on(&mut studio, 12);
    put(&mut studio, knob, 0.5);
    play_on(&mut studio, 28);
    put(&mut studio, knob, 0.0);
    stop(&mut studio);
    assert!(!studio.app.view.record, "stop ends the take");
    studio.run(Action::ToggleRecord);
    (studio, level, knob, other, view)
}

#[test]
fn moves_made_while_the_song_plays_with_record_on_are_kept_in_a_pattern_on_the_lane_of_the_view() {
    let (studio, _, knob, other, view) = with_a_take();
    assert_eq!(blocks(&studio, view), [("Moves 1".to_string(), 0, 4)], "one bar, from its start");
    let pattern = patterns(&studio, view)[0];
    assert_eq!((pattern.rows, pattern.rows_per_beat, pattern.tracks.len()), (64, 16, 0));
    assert_eq!(moves(&studio, "Moves 1", knob), [(16, 0xFF), (32, 0x80), (60, 0x00)]);
    assert_eq!(moves(&studio, "Moves 1", other), [(20, 0xFF)]);
}

#[test]
fn a_pattern_of_moves_has_a_column_for_each_controller_of_the_view_named_after_it() {
    let (mut studio, _, knob, _, view) = on_stage();
    let pad = add(&mut studio, NewController::Viewport);
    add(&mut studio, NewController::Label);
    studio.run(Action::ToggleRecord);
    play_to(&mut studio, 3);
    put(&mut studio, knob, 1.0);
    stop(&mut studio);
    let pattern = patterns(&studio, view)[0];
    let names: Vec<String> = pattern.columns.iter().map(|column| studio.app.column_name(column)).collect();
    assert_eq!(
        names,
        ["Sine level", "Sine release", "Viewport across", "Viewport down"],
        "a label has no moves to keep"
    );
    assert_eq!(pattern.columns[2].module, pad);
}

#[test]
fn a_whole_take_is_one_step_to_undo() {
    let (mut studio, level, _, _, view) = with_a_take();
    assert_eq!(studio.app.undo_label(), Some("Record moves on View 1"));
    studio.keys(&["Ctrl+Z"]);
    assert!(patterns(&studio, view).is_empty() && blocks(&studio, view).is_empty());
    assert_eq!(studio.app.doc().module(level.module).unwrap().params[level.param], 0.5, "as it was before the take");
    assert_ne!(studio.app.undo_label(), Some("Record moves on View 1"), "all of it was one step");
}

#[test]
fn nothing_is_recorded_with_record_off_or_while_the_song_does_not_play() {
    let (mut studio, _, knob, _, view) = on_stage();
    play_to(&mut studio, 4);
    put(&mut studio, knob, 1.0);
    stop(&mut studio);
    assert!(patterns(&studio, view).is_empty(), "record is off");

    studio.run(Action::ToggleRecord);
    assert_eq!(studio.app.status, "Record is on: the moves of controllers are kept while the song plays");
    put(&mut studio, knob, 0.5);
    assert!(!studio.app.recording() && patterns(&studio, view).is_empty(), "the song is not playing");

    studio.run(Action::SetSongMode(false));
    play_to(&mut studio, 4);
    put(&mut studio, knob, 1.0);
    assert!(patterns(&studio, view).is_empty(), "the patterns are playing round and round, not the song");
}

#[test]
fn a_take_that_goes_on_into_the_next_bars_makes_its_pattern_longer() {
    let (mut studio, _, knob, _, view) = on_stage();
    studio.run(Action::ToggleRecord);
    play_to(&mut studio, 8);
    put(&mut studio, knob, 1.0);
    // Nothing is moved in the second bar.
    play_on(&mut studio, 128);
    put(&mut studio, knob, 0.0);
    stop(&mut studio);
    assert_eq!(blocks(&studio, view), [("Moves 1".to_string(), 0, 12)]);
    assert_eq!(patterns(&studio, view)[0].rows, 192);
    assert_eq!(moves(&studio, "Moves 1", knob), [(8, 0xFF), (136, 0x00)]);
}

#[test]
fn a_later_take_writes_into_the_pattern_that_is_there_and_makes_a_new_one_where_there_is_none() {
    let (mut studio, _, knob, _, view) = with_a_take();
    play_to(&mut studio, 40);
    put(&mut studio, knob, 1.0);
    play_on(&mut studio, 40);
    put(&mut studio, knob, 0.0);
    stop(&mut studio);
    assert_eq!(blocks(&studio, view), [("Moves 1".to_string(), 0, 4), ("Moves 2".to_string(), 4, 4)]);
    assert_eq!(moves(&studio, "Moves 1", knob), [(16, 0xFF), (32, 0x80), (40, 0xFF), (60, 0x00)]);
    assert_eq!(moves(&studio, "Moves 2", knob), [(16, 0x00)]);
    assert_eq!(studio.app.undo_label(), Some("Record moves on View 1"));
}

#[test]
fn in_touch_mode_the_old_moves_of_a_controller_go_only_while_it_is_held() {
    let (mut studio, _, knob, other, _) = with_a_take();
    assert_eq!(studio.app.view.record_mode, RecordMode::Touch, "touch is the mode recording starts in");
    play_to(&mut studio, 14);
    hold(&mut studio, knob, 0.25);
    play_on(&mut studio, 22);
    put(&mut studio, knob, 0.75);
    play_on(&mut studio, 4);
    stop(&mut studio);
    assert_eq!(
        moves(&studio, "Moves 1", knob),
        [(14, 0x40), (36, 0xBF), (60, 0x00)],
        "rows 16 and 32 were under the hand"
    );
    assert_eq!(moves(&studio, "Moves 1", other), [(20, 0xFF)], "the other knob was not touched");
}

#[test]
fn in_add_mode_the_old_moves_stay() {
    let (mut studio, _, knob, _, _) = with_a_take();
    studio.run(Action::SetRecordMode(RecordMode::Add));
    assert_eq!(studio.app.status, "Recording adds to the moves that were there before");
    play_to(&mut studio, 14);
    hold(&mut studio, knob, 0.25);
    play_on(&mut studio, 22);
    put(&mut studio, knob, 0.75);
    stop(&mut studio);
    assert_eq!(moves(&studio, "Moves 1", knob), [(14, 0x40), (16, 0xFF), (32, 0x80), (36, 0xBF), (60, 0x00)]);
}

#[test]
fn in_overwrite_mode_every_old_move_that_the_song_comes_to_goes() {
    let (mut studio, _, knob, other, _) = with_a_take();
    studio.run(Action::SetRecordMode(RecordMode::Overwrite));
    play_to(&mut studio, 8);
    put(&mut studio, knob, 0.25);
    play_on(&mut studio, 32);
    stop(&mut studio);
    assert_eq!(moves(&studio, "Moves 1", knob), [(8, 0x40), (60, 0x00)], "the song did not get as far as row 60");
    assert_eq!(moves(&studio, "Moves 1", other), [], "no controller has to be touched");
    assert_eq!(studio.app.undo_label(), Some("Record moves on View 1"));
}

#[test]
fn recorded_moves_put_the_controllers_where_they_were_when_the_song_is_played_again() {
    let (mut studio, level, knob, ..) = with_a_take();
    studio.run(Action::ToggleRecord);
    // The take left the knob at the bottom, and the project has the level there.
    let silent = studio.app.doc().module(level.module).unwrap().params[level.param];
    play_to(&mut studio, 18);
    assert!(peak(&studio.sound(ROW_OF_MOVES)) > 0.5, "row 16 took the level to the top");
    studio.app.tick();
    let controller = studio.app.doc().controller(knob).unwrap().1.clone();
    assert_eq!(studio.app.controller_at(&controller), [1.0, 0.0], "the knob is seen where the pattern has it");
    assert_eq!(studio.app.doc().module(level.module).unwrap().params[level.param], silent, "the project is as it was");

    // A hand on the knob takes it back from the pattern.
    put(&mut studio, knob, 0.0);
    studio.sound(ROW_OF_MOVES);
    assert_eq!(peak(&studio.sound(ROW_OF_MOVES)), 0.0);
    assert_eq!(studio.app.controller_at(&controller), [0.0, 0.0]);
}

#[test]
fn a_scene_that_fades_is_recorded_on_its_way() {
    let (mut studio, _, knob, _, _) = on_stage();
    put(&mut studio, knob, 1.0);
    let scene = add(&mut studio, NewController::Scene);
    let ControllerKind::Scene { places, .. } = studio.app.doc().controller(scene).unwrap().1.kind.clone() else {
        panic!("not a scene")
    };
    // A quarter of a second is half a beat: 8 rows of moves.
    let kind = ControllerKind::Scene { places, fade: 0.25 };
    studio.run(Action::SetController { id: scene, kind, done: true });
    put(&mut studio, knob, 0.0);

    studio.run(Action::ToggleRecord);
    play_to(&mut studio, 8);
    put(&mut studio, scene, 0.0);
    play_on(&mut studio, 12);
    stop(&mut studio);
    let moves = moves(&studio, "Moves 1", knob);
    assert!(moves.len() >= 8, "a move for each row on the way: {moves:?}");
    assert!(moves.windows(2).all(|pair| pair[0].1 < pair[1].1), "each further up than the one before: {moves:?}");
    assert_eq!(moves.last().unwrap().1, 0xFF);
}

#[test]
fn a_switch_is_recorded_as_the_number_of_the_position_it_was_put_in() {
    let (mut studio, ..) = on_stage();
    let switch = add(&mut studio, NewController::Switch);
    studio.run(Action::ToggleRecord);
    play_to(&mut studio, 4);
    put(&mut studio, switch, 1.0);
    play_on(&mut studio, 4);
    put(&mut studio, switch, 0.0);
    stop(&mut studio);
    assert_eq!(moves(&studio, "Moves 1", switch), [(4, 1), (8, 0)]);
}

#[test]
fn a_controller_that_is_deleted_takes_its_column_out_of_the_recorded_moves() {
    let (mut studio, _, knob, other, view) = with_a_take();
    studio.run(Action::Select(Selected::Controller(knob)));
    studio.run(Action::DeleteSelected);
    let columns: Vec<Id> = patterns(&studio, view)[0].columns.iter().map(|column| column.module).collect();
    assert_eq!(columns, [other]);
    studio.keys(&["Ctrl+Z"]);
    assert_eq!(moves(&studio, "Moves 1", knob).len(), 3, "and undo brings it back");
}

#[test]
fn the_moves_of_a_view_whose_controllers_have_all_gone_have_nothing_to_type_into() {
    let (mut studio, _, knob, other, view) = with_a_take();
    for controller in [knob, other] {
        studio.run(Action::Select(Selected::Controller(controller)));
        studio.run(Action::DeleteSelected);
    }
    let moves = patterns(&studio, view)[0].clone();
    assert_eq!((moves.tracks.len(), moves.columns.len()), (0, 0), "the pattern has neither a track nor a column");

    studio.run(Action::SelectPattern(moves.id));
    studio.run(Action::ShowTab(Tab::Pattern));
    // None of these has a cell to act on, and none of them stops the program.
    studio.run(Action::Type('F'));
    studio.keys(&["Delete", "Ctrl+C", "Ctrl+A", "Ctrl+X", "Ctrl+V", "Ctrl+I", "Ctrl+E", "Ctrl+H"]);
    assert_eq!(studio.app.selection(), None);
    assert_eq!(patterns(&studio, view)[0], &moves, "and the pattern is as it was");
}

#[test]
fn a_view_that_is_deleted_takes_its_lane_and_its_recorded_moves_with_it() {
    let (mut studio, _, _, _, view) = with_a_take();
    studio.run(Action::DeleteDesk(view));
    assert!(patterns(&studio, view).is_empty() && studio.app.doc().lanes.iter().all(|lane| lane.module != view));
    studio.keys(&["Ctrl+Z"]);
    assert_eq!(blocks(&studio, view), [("Moves 1".to_string(), 0, 4)]);
}

#[test]
fn a_controller_moved_by_a_control_of_midi_hardware_is_recorded_as_if_by_a_hand() {
    let (mut studio, level, knob, _, _) = on_stage();
    studio.run(Action::LearnMidi(MidiTarget::Controller { id: knob, axis: 0 }));
    studio.app.live().control(0, 20, 64);
    studio.settle();
    studio.run(Action::ToggleRecord);

    play_to(&mut studio, 16);
    studio.app.live().control(0, 20, 127);
    play_on(&mut studio, 16);
    stop(&mut studio);
    // The audio thread acts on the move in its next block, and the screen sees it the tick after.
    assert_eq!(moves(&studio, "Moves 1", knob), [(17, 0xFF)], "once, where the song was");
    let in_the_project = studio.app.doc().module(level.module).unwrap().params[level.param];
    assert_eq!(in_the_project, 1.0, "and the project has the knob where the control was left");
    studio.keys(&["Ctrl+Z"]);
    assert!(patterns(&studio, studio.app.desk().unwrap().id).is_empty(), "the whole take is one step to undo");
}
