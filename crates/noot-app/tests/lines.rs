//! Lines drawn by hand in the pattern of a modulator, that its settings follow.

mod common;

use common::*;
use noot_app::{Action, Tab};
use noot_core::{TICKS_PER_BEAT, Tick};
use noot_doc::Id;
use noot_modules::{lfo, sine};

/// An LFO that moves the level of a sine, with a pattern of 16 beats in the editor and in it
/// a line for the depth of the LFO. Returns (studio, LFO, sine).
fn with_a_line() -> (Studio, Id, Id) {
    let mut studio = Studio::new();
    let sine = studio.add_wired("noot.sine");
    let lfo = studio.add("noot.lfo");
    studio.run(Action::AddControl { from: lfo, to: sine, param: sine::LEVEL });
    studio.run(Action::AddPattern(lfo));
    studio.run(Action::ShowTab(Tab::Pattern));
    studio.run(Action::AddLine(lfo::DEPTH));
    (studio, lfo, sine)
}

/// The corners of the line for the depth: how many beats in, and where the knob is.
fn corners(studio: &Studio) -> Vec<(f64, f32)> {
    let line = &studio.app.pattern().unwrap().lines[0];
    line.points.iter().map(|(tick, knob)| (*tick as f64 / TICKS_PER_BEAT as f64, *knob)).collect()
}

fn beats(beats: f64) -> Tick {
    (beats * TICKS_PER_BEAT as f64) as Tick
}

/// Adds a corner to the line for the depth.
fn corner(studio: &mut Studio, at: f64, knob: f32) {
    studio.run(Action::SetLinePoint { param: lfo::DEPTH, point: None, tick: beats(at), knob, done: true });
}

#[test]
fn a_new_line_is_level_at_where_the_knob_of_the_setting_is() {
    let (mut studio, lfo, _) = with_a_line();
    assert_eq!(corners(&studio), [(0.0, 1.0)], "the depth of a new LFO is all the way up");
    assert_eq!(studio.app.undo_label(), Some("Add a line for LFO depth"));

    studio.run(Action::SetParam { module: lfo, param: lfo::CYCLE, value: 60_000.0, done: true });
    studio.run(Action::AddLine(lfo::CYCLE));
    assert_eq!(studio.app.pattern().unwrap().lines[1].points, [(0, 1.0)], "the longest cycle is the top of its knob");
}

#[test]
fn a_setting_has_one_line_in_a_pattern() {
    let (mut studio, ..) = with_a_line();
    studio.run(Action::AddLine(lfo::DEPTH));
    assert_eq!(studio.app.pattern().unwrap().lines.len(), 1);
    assert_eq!(studio.app.status, "LFO depth has a line already");
}

#[test]
fn corners_are_added_to_a_line_in_order_of_time_and_the_status_says_what_the_setting_is_there() {
    let (mut studio, ..) = with_a_line();
    corner(&mut studio, 8.0, 0.0);
    corner(&mut studio, 4.0, 0.5);
    assert_eq!(corners(&studio), [(0.0, 1.0), (4.0, 0.5), (8.0, 0.0)]);
    assert_eq!(studio.app.status, "LFO depth is 50 % at row 16", "four rows to the beat");
    assert_eq!(studio.app.undo_label(), Some("Draw the line for LFO depth"));

    corner(&mut studio, 4.0, 0.9);
    assert_eq!(corners(&studio).len(), 3, "there is a corner at that time already");
}

#[test]
fn a_corner_that_is_dragged_stays_between_its_neighbours_and_inside_what_the_knob_can_do() {
    let (mut studio, ..) = with_a_line();
    corner(&mut studio, 4.0, 0.5);
    corner(&mut studio, 8.0, 0.0);
    let drag = |to: f64, knob: f32, done: bool| Action::SetLinePoint {
        param: lfo::DEPTH,
        point: Some(1),
        tick: beats(to),
        knob,
        done,
    };
    studio.run(drag(6.0, 0.75, false));
    assert_eq!(corners(&studio)[1], (6.0, 0.75));

    studio.run(drag(12.0, 1.5, false));
    let (at, knob) = corners(&studio)[1];
    assert!((7.99..8.0).contains(&at), "it stops just short of the corner after it: {at}");
    assert_eq!(knob, 1.0, "and at the top of the knob");

    studio.run(drag(-2.0, -1.0, true));
    let (at, knob) = corners(&studio)[1];
    assert!(at > 0.0 && at < 0.01 && knob == 0.0, "and just after the corner before it: {at}");

    studio.keys(&["Ctrl+Z"]);
    assert_eq!(corners(&studio)[1], (4.0, 0.5), "the whole drag is one step to undo");
}

#[test]
fn the_last_corner_of_a_line_can_go_no_later_than_the_end_of_the_pattern() {
    let (mut studio, ..) = with_a_line();
    corner(&mut studio, 40.0, 0.0);
    assert_eq!(corners(&studio)[1], (16.0, 0.0), "the pattern is 16 beats long");
}

#[test]
fn a_corner_is_taken_out_of_a_line_and_a_line_out_of_the_pattern() {
    let (mut studio, ..) = with_a_line();
    corner(&mut studio, 4.0, 0.5);
    studio.run(Action::RemoveLinePoint { param: lfo::DEPTH, point: 0 });
    assert_eq!(corners(&studio), [(4.0, 0.5)]);
    assert_eq!(studio.app.undo_label(), Some("Remove a corner of the line for LFO depth"));

    studio.run(Action::RemoveLine(lfo::DEPTH));
    assert!(studio.app.pattern().unwrap().lines.is_empty());
    assert_eq!(studio.app.undo_label(), Some("Remove the line for LFO depth"));
    studio.keys(&["Ctrl+Z"]);
    assert_eq!(corners(&studio), [(4.0, 0.5)], "and it comes back with what was drawn");
}

#[test]
fn a_line_for_a_switch_puts_it_on_the_nearest_of_its_positions() {
    let (mut studio, lfo, _) = with_a_line();
    studio.run(Action::AddLine(lfo::SHAPE));
    // The shape has six positions. 0.35 of the way up is between the triangle and the saw.
    studio.run(Action::SetLinePoint { param: lfo::SHAPE, point: Some(0), tick: 0, knob: 0.35, done: true });
    studio.settle();

    studio.run(Action::Play);
    studio.sound(BEAT);
    assert_eq!(studio.app.moved(lfo, lfo::SHAPE), Some(lfo::SAW as f32));
}

#[test]
fn while_the_pattern_plays_the_setting_follows_the_line_and_what_it_moves_follows_with_it() {
    let (mut studio, lfo, sine) = with_a_line();
    // The depth falls from all the way up to nothing over the first two beats.
    corner(&mut studio, 2.0, 0.0);
    studio.settle();
    assert_eq!(studio.app.moved(lfo, lfo::DEPTH), None, "nothing has played yet");

    studio.run(Action::Play);
    studio.sound(BEAT);
    let depth = studio.app.moved(lfo, lfo::DEPTH).unwrap();
    assert!((depth - 0.5).abs() < 0.01, "half way down after a beat: {depth}");
    studio.sound(BEAT + 2048);
    assert_eq!(studio.app.moved(lfo, lfo::DEPTH), Some(0.0));
    let level = studio.app.moved(sine, sine::LEVEL).unwrap();
    assert_eq!(level, 0.5, "with no depth, the LFO leaves the level of the sine where its knob is");
    assert_eq!(studio.app.doc().module(lfo).unwrap().params[lfo::DEPTH], 1.0, "the knob in the project is not turned");
}

/// Puts a block of the pattern in the editor at the start of the song. Returns the block.
fn block(studio: &mut Studio) -> Id {
    let pattern = studio.app.pattern().unwrap().id;
    studio.run(Action::AddBlock { pattern, start: 0 });
    studio.app.doc().lanes[0].blocks[0].id
}

#[test]
fn a_line_is_stretched_with_its_pattern_when_the_end_of_a_block_is_dragged_to_fit() {
    let (mut studio, ..) = with_a_line();
    corner(&mut studio, 4.0, 0.25);
    corner(&mut studio, 16.0, 0.0);
    let drawn = corners(&studio);
    assert_eq!(drawn, [(0.0, 1.0), (4.0, 0.25), (16.0, 0.0)]);

    // Sixteen beats are dragged out to 64, by way of 40.
    let id = block(&mut studio);
    for (end, done) in [(40.0, false), (64.0, true)] {
        studio.run(Action::FitBlock { id, end: beats(end), done });
    }
    assert_eq!(corners(&studio), [(0.0, 1.0), (16.0, 0.25), (64.0, 0.0)]);
    studio.run(Action::Undo);
    assert_eq!(corners(&studio), drawn, "all of the drag is one step to undo");
}

#[test]
fn a_line_follows_a_fit_that_is_typed_and_comes_back_when_the_fit_is_taken_off() {
    let (mut studio, ..) = with_a_line();
    corner(&mut studio, 8.0, 0.0);
    let pattern = studio.app.pattern().unwrap().id;
    for (fit, at) in [("1:2", 16.0), ("2:1", 4.0), ("", 8.0)] {
        studio.run(Action::SetFit { pattern, fit: fit.into() });
        assert_eq!(corners(&studio), [(0.0, 1.0), (at, 0.0)], "fitted {fit}");
    }
}

#[test]
fn a_line_drawn_before_its_block_is_stretched_moves_the_setting_to_the_end_of_the_block() {
    let (mut studio, lfo, _) = with_a_line();
    corner(&mut studio, 16.0, 0.0);
    let id = block(&mut studio);
    studio.run(Action::FitBlock { id, end: beats(64.0), done: true });
    studio.run(Action::SetSongMode(true));
    studio.settle();
    studio.run(Action::Play);
    // The depth falls from 1 to 0 over the 64 beats. Looked at after each 16 of them.
    for expected in [0.75, 0.5, 0.25] {
        studio.sound(16 * BEAT);
        let depth = studio.app.moved(lfo, lfo::DEPTH).unwrap();
        assert!((depth - expected).abs() < 0.01, "{depth} and not {expected}");
    }
}
