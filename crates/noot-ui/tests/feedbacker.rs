//! The Feedbacker on the screen: where it is listed, its pad, its button, its meter and its presets.

mod common;

use common::{Display, SCREEN};
use egui::{Pos2, pos2};
use noot_app::Action;
use noot_doc::Id;
use noot_modules::feedbacker::{FEEDBACK, RIDE, SWELL};

/// How wide the panel beside the floor is.
const PANEL: f32 = 380.0;

/// The settings of a Feedbacker: across its pad, up its pad, and its button.
fn settings(display: &Display, id: Id) -> [f32; 3] {
    let params = &display.app.doc().module(id).unwrap().params;
    [params[RIDE], params[FEEDBACK], params[SWELL]]
}

/// Where these words are in the panel of the module, from the top down: the pad is above
/// the knobs.
fn in_the_panel(display: &Display, words: &str) -> Vec<Pos2> {
    let mut found: Vec<Pos2> = display.all(words).into_iter().filter(|at| at.x > SCREEN.x - PANEL).collect();
    found.sort_by(|a, b| a.y.total_cmp(&b.y));
    found
}

#[test]
fn the_feedbacker_is_listed_with_the_drive_effects_and_a_click_adds_it() {
    let mut display = Display::new();
    display.press(egui::Key::Tab);
    display.click_on("Effects");
    let (group, row) = (display.find("DRIVE"), display.find("Feedbacker"));
    assert!((row.x - group.x).abs() < 60.0 && row.y > group.y, "it is in the column under DRIVE");
    display.click(row);
    assert_eq!(display.app.doc().modules.last().unwrap().kind, "noot.feedbacker");
}

#[test]
fn the_panel_of_a_feedbacker_has_a_pad_for_the_ride_and_the_feedback_with_a_knob_for_each() {
    let mut display = Display::new();
    let amp = display.add("noot.feedbacker", [300.0, 200.0]);
    display.settle();
    assert!(display.shows("INPUT AND FEEDBACK"));
    assert_eq!(in_the_panel(&display, "RIDE").len(), 2, "in the corner of the pad, and under its knob");
    assert_eq!(in_the_panel(&display, "FEEDBACK").len(), 2);
    assert_eq!(settings(&display, amp), [0.5, 0.6, 0.0], "a new one: half input, half feedback, over the edge");

    // Its names are in two corners of the pad: up at the top left, across at the bottom right.
    let (up, across) = (in_the_panel(&display, "FEEDBACK")[0], in_the_panel(&display, "RIDE")[0]);
    display.click(pos2(across.x, up.y));
    assert_eq!(settings(&display, amp), [1.0, 1.0, 0.0], "the top right corner: the feedback alone, at its strongest");
    assert_eq!(display.app.undo_label(), Some("Change Feedbacker ride and feedback"));
}

#[test]
fn the_button_swell_is_on_for_as_long_as_it_is_held_and_leaves_the_pad_alone() {
    let mut display = Display::new();
    let amp = display.add("noot.feedbacker", [300.0, 200.0]);
    display.settle();
    assert!(display.shows("HOLD TO SWELL"));
    let button = display.find("Swell");
    display.drag_and_hold(button, button, 3);
    assert_eq!(settings(&display, amp), [0.5, 0.6, 1.0]);
    display.let_go(button);
    assert_eq!(settings(&display, amp), [0.5, 0.6, 0.0]);
}

#[test]
fn the_panel_of_a_feedbacker_has_a_meter_for_the_feedback_tone_and_the_presets_that_come_with_it() {
    let mut display = Display::new();
    let amp = display.add("noot.feedbacker", [300.0, 200.0]);
    display.settle();
    assert!(display.shows("FEEDBACK TONE") && display.shows("0.0 %"), "nothing is played, so it reads nothing");

    display.click_on("Presets");
    display.click_on("For ever");
    let params = &display.app.doc().module(amp).unwrap().params;
    assert_eq!(params[noot_modules::feedbacker::DAMPING], 0.0);
    assert_eq!(display.app.undo_label(), Some("Load preset For ever into Feedbacker"));
    // A setting that the preset does not name is as it is in a new module.
    display.run(Action::Undo);
    assert_eq!(display.app.doc().module(amp).unwrap().params[noot_modules::feedbacker::DAMPING], 0.5);
}
