//! The Rave synth on the screen: its pad for the filter and the bend.

mod common;

use common::{Display, SCREEN};
use egui::{Pos2, pos2};
use noot_doc::Id;
use noot_modules::rave::{BEND, CUTOFF};

/// How wide the panel beside the floor is.
const PANEL: f32 = 380.0;

/// The settings of the pad of a rave synth: across is its bend, and up is its cutoff.
fn settings(display: &Display, id: Id) -> [f32; 2] {
    let params = &display.app.doc().module(id).unwrap().params;
    [params[BEND], params[CUTOFF].round()]
}

/// Where these words are in the panel of the module, from the top down: the pad is above
/// the knobs.
fn in_the_panel(display: &Display, words: &str) -> Vec<Pos2> {
    let mut found: Vec<Pos2> = display.all(words).into_iter().filter(|at| at.x > SCREEN.x - PANEL).collect();
    found.sort_by(|a, b| a.y.total_cmp(&b.y));
    found
}

#[test]
fn the_pad_of_a_rave_synth_is_its_filter_up_and_down_and_its_bend_across() {
    let mut display = Display::new();
    let rave = display.add("noot.rave", [300.0, 200.0]);
    display.settle();
    assert!(display.shows("FILTER AND BEND"));
    assert_eq!(settings(&display, rave), [0.0, 400.0], "a new one is in tune");

    // Its names are in two corners of the pad: up at the top left, across at the bottom right.
    let (up, across) = (in_the_panel(&display, "CUTOFF")[0], in_the_panel(&display, "BEND")[0]);
    display.click(pos2(across.x, up.y));
    assert_eq!(settings(&display, rave), [12.0, 20_000.0], "the top right corner: an octave up, the filter open");
    assert_eq!(display.app.undo_label(), Some("Change Rave synth bend and cutoff"));

    display.drag(pos2(across.x, up.y), pos2(up.x - 40.0, across.y));
    assert_eq!(settings(&display, rave), [-12.0, 20.0], "dragged to the bottom left corner");
}
