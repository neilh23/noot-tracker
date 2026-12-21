//! The sample recorder on the screen: its switch, and the slot it records into, in its panel.

mod common;

use common::Display;
use noot_app::{Action, Selected};
use noot_modules::sample_recorder::{OFF, ON, RECORD};

#[test]
fn the_panel_has_the_switch_and_a_button_that_opens_the_slots_it_can_record_into() {
    let mut display = Display::new();
    let player = display.add("noot.sampler", [200.0, 200.0]);
    display.add("noot.slicer", [400.0, 200.0]);
    let recorder = display.add("noot.sample_recorder", [600.0, 200.0]);
    display.run(Action::AddLink { from: player, to: recorder });
    display.run(Action::Select(Selected::Module(recorder)));
    assert!(display.shows("RECORDS INTO") && display.shows("Choose a sample slot"));

    display.click_on("Choose a sample slot");
    assert!(display.shows("SAMPLE RECORDER RECORDS INTO"));
    assert!(display.shows("Sample player, slot 1") && display.shows("Beat slicer") && display.shows("No slot"));
    assert!(display.count("empty") >= 2, "what each slot holds is beside it");
    display.click_on("Sample player, slot 2");
    assert_eq!(display.app.doc().module(recorder).unwrap().records_into, Some((player, 1)));
    assert!(display.shows("Sample player, slot 2") && !display.shows("Choose a sample slot"));

    let switch = |display: &Display| display.app.doc().module(recorder).unwrap().params[RECORD];
    display.click_on("On");
    assert_eq!(switch(&display), ON);
    // The engine hears of the switch in the next block, and records from the one after.
    display.play_on(1024);
    display.play_on(4800);
    assert!(display.shows("recording 0.1 s"));
    display.click_on("Off");
    assert_eq!(switch(&display), OFF);

    display.click_on("Sample player, slot 2");
    display.click_on("No slot");
    assert_eq!(display.app.doc().module(recorder).unwrap().records_into, None);
}

#[test]
fn the_box_on_the_floor_has_the_switch_as_a_button() {
    let mut display = Display::new();
    let recorder = display.add("noot.sample_recorder", [600.0, 200.0]);
    let switch = |display: &Display| display.app.doc().module(recorder).unwrap().params[RECORD];
    display.click_on("Record");
    assert_eq!(switch(&display), ON);
    display.click_on("Recording");
    assert_eq!(switch(&display), OFF);
    assert!(!display.shows("RECORD") && !display.shows("SETTINGS"), "the panel lists no settings under its part");
}
