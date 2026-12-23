//! The versions of a module on the screen: the mark on the box of an older version, and the
//! way to another version, which is hidden at the bottom of the full view.

mod common;

use common::Display;
use egui::{pos2, vec2};
use noot_doc::Id;

/// A window that is too low for the full view of a piano: the full view must be scrolled.
fn in_a_low_window() -> Display {
    let mut display = Display::new();
    display.size = vec2(1280.0, 520.0);
    display
}

/// Brings the bottom of the full view of the selected module into view.
fn to_the_bottom(display: &mut Display) {
    display.scroll(pos2(display.size.x - 100.0, 300.0), 4000.0);
}

/// How wide the full view of a module is, at the right of the window.
const FULL_VIEW: f32 = 380.0;

/// A button with this text is in what the window shows of the full view, with all of its
/// height. The line down the left edge of the full view ends where the full view ends.
fn in_view(display: &Display, text: &str) -> bool {
    let edge = display.size.x - FULL_VIEW;
    let ends = display.uprights.iter().filter(|(x, ..)| (x - edge).abs() < 1.0).map(|(.., bottom)| *bottom);
    let bottom = ends.fold(0.0, f32::max);
    assert!(bottom > 200.0, "the edge of the full view was not found");
    display.shows(text) && display.find(text).y + 13.0 < bottom
}

fn kind(display: &Display, id: Id) -> &str {
    &display.app.doc().module(id).unwrap().kind
}

#[test]
fn a_module_that_has_one_version_has_nothing_about_versions_in_its_full_view() {
    let mut display = Display::new();
    display.add("noot.sine", [300.0, 200.0]);
    to_the_bottom(&mut display);
    assert!(display.shows("Delete module") && !display.shows("Versions"));
}

#[test]
fn the_versions_of_a_module_are_hidden_under_everything_else_in_its_full_view() {
    let mut display = in_a_low_window();
    display.add("noot.piano", [300.0, 200.0]);
    display.settle();
    assert!(!in_view(&display, "Versions"), "it is below what the window shows of the full view");
    to_the_bottom(&mut display);
    assert!(in_view(&display, "Versions"));
    let (versions, delete) = (display.find("Versions"), display.find("Delete module"));
    assert!(versions.y > delete.y + 30.0, "the row is the last thing in the full view");
    assert!(!display.shows("Version 1") && !display.shows("Version 2 (newest)"), "closed until it is asked for");

    display.click_on("Versions");
    to_the_bottom(&mut display);
    assert!(in_view(&display, "Version 1") && in_view(&display, "Version 2 (newest)"));
    assert!(in_view(&display, "A setting that both versions have keeps its value."), "the full view grew for them");

    display.click_on("Hide versions");
    assert!(display.shows("Versions") && !display.shows("Version 1"));
}

#[test]
fn a_click_on_a_version_makes_the_module_that_version_and_an_older_version_is_marked() {
    let mut display = Display::new();
    let piano = display.add("noot.piano", [300.0, 200.0]);
    display.settle();
    assert!(display.count("Piano") >= 2, "the newest version has only its name: on its box and in its panel");
    assert!(!display.shows("Piano v2 of 2") && !display.shows("Piano, version 2 of 2"));

    to_the_bottom(&mut display);
    display.click_on("Versions");
    to_the_bottom(&mut display);
    display.click_on("Version 2 (newest)");
    assert_eq!(kind(&display, piano), "noot.piano", "the version in use: a click on it changes nothing");

    display.click_on("Version 1");
    assert_eq!(kind(&display, piano), "noot.piano.v1");
    assert_eq!(display.app.undo_label(), Some("Use version 1 of Piano"));
    display.scroll(pos2(display.size.x - 100.0, 300.0), -4000.0);
    assert!(display.shows("Piano v1 of 2"), "the foot of its box says that a newer version is there");
    assert!(display.shows("Piano, version 1 of 2"), "and so does the top of its full view");
    assert_eq!(display.count("NOOT"), 11, "its eight knobs in the full view, and three of them on its box");

    to_the_bottom(&mut display);
    display.click_on("Version 2 (newest)");
    assert_eq!(kind(&display, piano), "noot.piano");
    assert!(!display.shows("Piano v1 of 2") && !display.shows("Piano, version 1 of 2"));
}

#[test]
fn the_versions_of_a_module_are_shown_for_that_module_only() {
    let mut display = Display::new();
    let piano = display.add("noot.piano", [300.0, 200.0]);
    to_the_bottom(&mut display);
    display.click_on("Versions");
    assert_eq!(display.app.view.versions, Some(piano));
    // The versions of one piano are open. Those of another piano are not.
    display.add("noot.piano", [500.0, 200.0]);
    to_the_bottom(&mut display);
    assert!(display.shows("Versions") && !display.shows("Hide versions") && !display.shows("Version 1"));
}
