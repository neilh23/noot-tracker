//! The EDM Bass on the screen: its pad for the wobble.

mod common;

use common::{Display, SCREEN};
use egui::{Pos2, pos2};
use noot_doc::Id;
use noot_modules::edm_bass::{EIGHTH_BEAT, FOUR_BEATS, HALF_BEAT, WOBBLE, WOBBLE_RATE};

/// How wide the panel beside the floor is.
const PANEL: f32 = 380.0;

/// The settings of the pad of an EDM bass: across is the rate of its wobble, and up is how
/// far the wobble goes.
fn settings(display: &Display, id: Id) -> [f32; 2] {
    let params = &display.app.doc().module(id).unwrap().params;
    [params[WOBBLE_RATE], params[WOBBLE]]
}

/// Where these words are in the panel of the module, from the top down: the pad is above
/// the knobs.
fn in_the_panel(display: &Display, words: &str) -> Vec<Pos2> {
    let mut found: Vec<Pos2> = display.all(words).into_iter().filter(|at| at.x > SCREEN.x - PANEL).collect();
    found.sort_by(|a, b| a.y.total_cmp(&b.y));
    found
}

#[test]
fn the_pad_of_an_edm_bass_is_how_fast_its_wobble_is_across_and_how_far_it_goes_up_and_down() {
    let mut display = Display::new();
    let bass = display.add("noot.edm_bass", [300.0, 200.0]);
    display.settle();
    assert!(display.shows("HOW FAST AND HOW FAR"));
    assert_eq!(settings(&display, bass), [HALF_BEAT, 4.0], "a new one: a turn for each half beat, over four octaves");

    // Its names are in two corners of the pad: up at the top left, across at the bottom right.
    // The name across is long: the corner is a little to the right of its middle.
    let (up, across) = (in_the_panel(&display, "WOBBLE")[0], in_the_panel(&display, "WOBBLE RATE")[0]);
    let right = across.x + 30.0;
    display.click(pos2(right, up.y));
    assert_eq!(settings(&display, bass), [EIGHTH_BEAT, 6.0], "the top right corner: the fastest and the furthest");
    assert_eq!(display.app.undo_label(), Some("Change EDM Bass wobble rate and wobble"));

    display.drag(pos2(right, up.y), pos2(up.x - 40.0, across.y));
    assert_eq!(settings(&display, bass), [FOUR_BEATS, 0.0], "dragged to the bottom left corner: no wobble");

    // The rate is a switch, so a place between two of its positions gives the nearer one.
    let middle = pos2((up.x + right) / 2.0, (up.y + across.y) / 2.0);
    display.click(middle);
    let rate = settings(&display, bass)[0];
    assert_eq!(rate, rate.round(), "a whole position");
    assert!((3.0..=6.0).contains(&rate), "near the middle of the ten: {rate}");
}
