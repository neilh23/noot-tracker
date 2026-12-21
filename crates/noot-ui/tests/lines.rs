//! Lines drawn with the mouse in the pattern of a modulator, and shown in its blocks in the song.

mod common;

use common::{CTRL, Display, SCREEN};
use egui::{Event, Key, Modifiers, PointerButton, Pos2, Rect, pos2};
use noot_app::{Action, Tab};
use noot_core::TICKS_PER_BEAT as BEAT;
use noot_doc::{Id, Line};
use noot_modules::lfo;
use noot_ui::{lines, timeline, tracker};

/// An LFO with a pattern of 16 beats, shown in the pattern editor. Returns (display, LFO).
fn with_a_modulator() -> (Display, Id) {
    let mut display = Display::new();
    let lfo = display.add("noot.lfo", [200.0, 200.0]);
    display.run(Action::AddPattern(lfo));
    display.run(Action::ShowTab(Tab::Pattern));
    (display, lfo)
}

/// The same, with a line for the depth of the LFO. A new line is level: the depth of a new
/// LFO is all the way up, so its one corner is at the start of the pattern and at the top.
fn with_a_line() -> Display {
    let (mut display, _) = with_a_modulator();
    display.run(Action::AddLine(lfo::DEPTH));
    display
}

/// Where the lane of the depth has this place on the screen: so many beats into the pattern
/// of 16 beats, and this far up the knob.
fn place(display: &Display, beats: f32, knob: f32) -> Pos2 {
    let (left, right) = (tracker::LIST + lines::NAMES, SCREEN.x - tracker::SHAPE - lines::MARGIN);
    let (top, bottom) = (display.find("100 %").y, display.find("0 %").y);
    pos2(left + (right - left) * beats / 16.0, bottom + (top - bottom) * knob)
}

/// The corners of the line for the depth as (beats into the pattern, how far up the knob).
fn corners(display: &Display) -> Vec<(f32, f32)> {
    let round = |x: f32| (x * 100.0).round() / 100.0;
    let line = &display.app.pattern().unwrap().lines[0];
    line.points.iter().map(|(tick, knob)| (round(*tick as f32 / BEAT as f32), round(*knob))).collect()
}

fn close(a: Pos2, b: Pos2) -> bool {
    a.distance(b) < 1.0
}

/// The lines drawn in the editor, each from corner to corner: not what is drawn left of it.
fn drawn(display: &Display) -> Vec<&Vec<Pos2>> {
    display.curves.iter().filter(|curve| curve[0].x >= tracker::LIST).collect()
}

#[test]
fn the_pattern_of_a_modulator_has_lines_in_place_of_cells_and_says_how_to_draw_one() {
    let (display, _) = with_a_modulator();
    assert!(display.shows("LINES"));
    assert!(display.shows("No lines yet. The + beside LINES on the right draws one for a setting of LFO."));
    assert!(display.shows("Pattern editor - lines"), "the help at the bottom is about lines");
    for of_cells in ["NOTE", "PARAMETER COLUMNS", "Tracks", "Swing", "Edit step", "Octave"] {
        assert!(!display.shows(of_cells), "{of_cells} is for a pattern with cells");
    }
}

#[test]
fn the_plus_beside_lines_lists_the_settings_of_the_modulator_and_a_click_draws_a_line_for_one() {
    let (mut display, _) = with_a_modulator();
    display.click(display.beside("LINES", "+"));
    display.click_on("depth");
    assert_eq!(display.app.pattern().unwrap().lines, [Line { param: lfo::DEPTH, points: vec![(0, 1.0)] }]);
    assert!(display.shows("DEPTH"), "the name at the left of its lane");
    assert!(display.shows("100 %") && display.shows("0 %"), "and what the top and the bottom of the lane stand for");
    assert!(display.shows("LFO depth") && display.shows("1 corner"), "the list beside the lanes");
    assert!(display.shows("Undo: Add a line for LFO depth"));

    display.click(display.beside("LINES", "+"));
    let (depth, said) = (display.find("depth"), display.find("has a line"));
    assert!((depth.y - said.y).abs() < 4.0, "the list says which settings have a line");
}

#[test]
fn a_click_on_a_lane_gives_the_line_a_corner_on_the_nearest_row() {
    let mut display = with_a_line();
    display.click(place(&display, 4.1, 0.5));
    assert_eq!(corners(&display), [(0.0, 1.0), (4.0, 0.5)], "four rows to the beat: 4.1 beats is nearest row 16");
    assert!(display.shows("LFO depth is 50 % at row 16"));
    assert!(display.shows("2 corners"));

    // What is drawn goes through the corners: from the top at the start to the middle at
    // beat 4, and level from there to the end.
    let [line] = drawn(&display)[..] else { panic!("one line is drawn") };
    let through = [(0.0, 1.0), (4.0, 0.5), (16.0, 0.5)].map(|(beats, knob)| place(&display, beats, knob));
    assert!(through.iter().all(|at| line.iter().any(|point| close(*point, *at))), "{line:?}");
}

#[test]
fn with_shift_held_a_corner_goes_between_the_rows() {
    let mut display = with_a_line();
    let at = place(&display, 4.1, 0.5);
    let button = |pressed| Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::SHIFT,
    };
    display.frame(vec![Event::PointerMoved(at)], Modifiers::SHIFT);
    display.frame(vec![button(true)], Modifiers::SHIFT);
    display.frame(vec![button(false)], Modifiers::SHIFT);
    assert_eq!(corners(&display), [(0.0, 1.0), (4.1, 0.5)]);
}

#[test]
fn a_corner_is_dragged_to_another_place_and_the_drag_is_one_step_to_undo() {
    let mut display = with_a_line();
    display.drag(place(&display, 0.0, 1.0), place(&display, 2.0, 0.25));
    assert_eq!(corners(&display), [(2.0, 0.25)]);
    assert!(display.shows("Undo: Draw the line for LFO depth"));

    display.press_with(CTRL, Key::Z);
    assert_eq!(corners(&display), [(0.0, 1.0)]);
}

#[test]
fn a_drag_that_starts_where_there_is_no_corner_makes_one_and_takes_it_along() {
    let mut display = with_a_line();
    display.drag(place(&display, 4.0, 0.5), place(&display, 8.0, 0.0));
    assert_eq!(corners(&display), [(0.0, 1.0), (8.0, 0.0)]);

    display.press_with(CTRL, Key::Z);
    assert_eq!(corners(&display), [(0.0, 1.0)], "making it and moving it are one step");
}

#[test]
fn a_corner_dragged_past_the_one_after_it_stops_just_before_it() {
    let mut display = with_a_line();
    display.click(place(&display, 4.0, 0.5));
    display.click(place(&display, 8.0, 0.0));
    display.drag(place(&display, 4.0, 0.5), place(&display, 12.0, 0.75));
    assert_eq!(display.app.pattern().unwrap().lines[0].points[1].0, 8 * BEAT - 1, "one tick before it");
    assert_eq!(corners(&display)[1].1, 0.75, "and as high as it was dragged");
}

#[test]
fn a_right_click_on_a_corner_takes_it_out_of_the_line() {
    let mut display = with_a_line();
    display.click(place(&display, 4.0, 0.5));
    display.right_click(place(&display, 4.0, 0.5));
    assert_eq!(corners(&display), [(0.0, 1.0)]);
    assert!(display.shows("Undo: Remove a corner of the line for LFO depth"));

    display.right_click(place(&display, 10.0, 0.5));
    assert_eq!(corners(&display), [(0.0, 1.0)], "a right click away from the corners does nothing");

    display.right_click(place(&display, 0.0, 1.0));
    assert_eq!(corners(&display), [(0.0, 1.0)], "the last corner stays: a line is never without one");
    assert!(display.app.status.starts_with("A line keeps its last corner"), "{}", display.app.status);
}

#[test]
fn the_x_beside_the_name_of_a_line_takes_it_out_of_the_pattern() {
    let mut display = with_a_line();
    display.click(display.beside("LFO depth", "x"));
    assert!(display.app.pattern().unwrap().lines.is_empty());
    assert!(!display.shows("DEPTH") && drawn(&display).is_empty());
    assert!(display.shows("Undo: Remove the line for LFO depth"));
}

#[test]
fn the_keys_that_write_cells_and_move_the_cursor_do_nothing_where_lines_are_drawn() {
    let mut display = with_a_line();
    display.press(Key::ArrowDown);
    display.press(Key::Z);
    let pattern = display.app.pattern().unwrap();
    assert!(pattern.tracks.iter().all(|track| track.cells.is_empty()), "Z enters no note");
    assert_eq!(display.app.view.cursor.row, 0);
    assert!(display.shows("The pattern of a modulator has lines to draw, and no cells"));
}

#[test]
fn there_is_a_line_down_the_lanes_for_each_beat_of_the_pattern_whatever_the_pattern_is_fitted_to() {
    let mut display = with_a_line();
    // The lines that go down the lanes are the tall ones.
    let beat_lines = |display: &Display| {
        let lanes =
            Rect::from_two_pos(pos2(place(display, -0.1, 0.0).x, 0.0), pos2(place(display, 16.1, 0.0).x, SCREEN.y));
        display.uprights_in(lanes).iter().filter(|(_, tall)| *tall > 300.0).count()
    };
    assert_eq!(beat_lines(&display), 17, "16 beats, and the end of the pattern");

    let pattern = display.app.pattern().unwrap().id;
    display.run(Action::SetFit { pattern, fit: "2:1".into() });
    assert_eq!(display.app.pattern().unwrap().length(), 8 * BEAT, "twice as fast in the song");
    assert_eq!(beat_lines(&display), 17, "and it is written as it was");
}

#[test]
fn where_a_line_runs_is_worked_out_from_its_corners_and_the_length_of_the_pattern() {
    let area = Rect::from_min_max(pos2(100.0, 10.0), pos2(500.0, 110.0));
    let line = Line { param: 0, points: vec![(BEAT, 0.0), (3 * BEAT, 1.0)] };
    // Level to the first corner, straight to the second, and level to the end.
    let over_4_beats = [pos2(100.0, 110.0), pos2(200.0, 110.0), pos2(400.0, 10.0), pos2(500.0, 10.0)];
    assert_eq!(lines::outline(&line, 4 * BEAT, area), over_4_beats);
    // A pattern made shorter than its line shows the line as far as the pattern goes.
    let over_2_beats = [pos2(100.0, 110.0), pos2(300.0, 110.0), pos2(500.0, 60.0)];
    assert_eq!(lines::outline(&line, 2 * BEAT, area), over_2_beats);
    assert!(lines::outline(&Line { param: 0, points: Vec::new() }, 4 * BEAT, area).is_empty());
}

#[test]
fn in_the_song_a_block_shows_the_lines_of_its_pattern_once_for_each_time_the_pattern_plays() {
    let mut display = with_a_line();
    // The depth falls from the top to the bottom over the first two bars of the four.
    display.run(Action::SetLinePoint { param: lfo::DEPTH, point: None, tick: 8 * BEAT, knob: 0.0, done: true });
    let pattern = display.app.pattern().unwrap().id;
    display.run(Action::ShowTab(Tab::Song));
    assert!(drawn(&display).is_empty(), "there is no block yet");

    display.run(Action::AddBlock { pattern, start: 16 * BEAT });
    let view = &display.screen.timeline;
    let bar = |bar: f32| timeline::HEADS + ((bar - 1.0) * 4.0 - view.first) * view.beat;
    let [line] = drawn(&display)[..] else { panic!("one line is drawn") };
    let (start, bottom, end) = (line[0], line[line.len() - 2], line[line.len() - 1]);
    assert!((start.x - bar(5.0)).abs() < 1.0 && (bottom.x - bar(7.0)).abs() < 1.0 && (end.x - bar(9.0)).abs() < 1.0);
    assert!(start.y < bottom.y && bottom.y == end.y, "down to the bottom, and level from there: {line:?}");

    // A block twice as long plays the pattern twice.
    let block = display.app.doc().lanes[0].blocks[0].id;
    display.run(Action::ResizeBlock { id: block, length: 32 * BEAT, done: true });
    assert_eq!(drawn(&display).len(), 2);
}
