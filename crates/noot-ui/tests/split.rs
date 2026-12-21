//! The menu under "Keys play", and the capture button beside it.

mod common;

use common::Display;
use egui::vec2;
use noot_app::{Action, Selected};
use noot_doc::{ControllerKind, Id, KeyZone};

fn two_synths() -> (Display, [Id; 2]) {
    let mut display = Display::new();
    let synths = [("Low", 100.0), ("High", 300.0)].map(|(name, y)| {
        let id = display.add("noot.synth", [300.0, y]);
        display.run(Action::RenameModule { id, name: name.into() });
        id
    });
    display.run(Action::Select(Selected::Module(synths[0])));
    (display, synths)
}

#[test]
fn the_keys_are_split_in_the_menu_under_keys_play() {
    let (mut display, [low, high]) = two_synths();
    display.click_on("KEYS PLAY");
    assert!(display.shows("WHAT THE KEYS PLAY"));
    display.click_on("A split, or layers");
    let zone = |plays| KeyZone { plays, low: 0, high: 127, up: 0 };
    assert_eq!(display.app.doc().keyboard, [zone(low)], "the module that was played is the first");
    // The menu stays open. The other synth is the last thing in it that has this name.
    let add = display.all("High").into_iter().max_by(|a, b| a.y.total_cmp(&b.y)).unwrap();
    let in_menu = display.find("ADD TO THE SPLIT") + vec2(0.0, 16.0);
    assert!(display.shows("ADD TO THE SPLIT") && add.y > 0.0);
    display.click(in_menu);
    assert_eq!(display.app.doc().keyboard, [zone(low), zone(high)]);
    assert!(display.shows("Low + High, octave 4"));

    // The last key of the first is dragged down.
    let last = display.all("G-9").into_iter().min_by(|a, b| a.y.total_cmp(&b.y)).unwrap();
    display.drag(last, last - vec2(200.0, 0.0));
    let end = display.app.doc().keyboard[0].high;
    assert!((60..127).contains(&end), "{end}");
    assert_eq!(display.app.undo_label(), Some("The keys of Low"));
    display.run(Action::Undo);
    assert_eq!(display.app.doc().keyboard[0].high, 127, "a drag is one step");

    display.click_on("The module that is selected");
    assert!(display.shows("Low, octave 4") && !display.app.plays_split());
}

#[test]
fn a_button_for_what_the_keys_play_is_put_on_the_controller_view() {
    let (mut display, [low, _]) = two_synths();
    display.click_on("KEYS PLAY");
    display.click_on("Put a button for this on the controller view");
    let kinds: Vec<_> = display.app.doc().desks[0].controllers.iter().map(|c| c.kind.clone()).collect();
    assert_eq!(kinds, [ControllerKind::Play(Some(low))]);
}

#[test]
fn capture_makes_a_pattern_of_what_was_played_on_the_keys() {
    let (mut display, [low, _]) = two_synths();
    display.play_on(4096);
    display.app.live().key(0, true);
    display.play_on(24_000);
    display.app.live().key(0, false);
    display.play_on(4096);
    display.settle();
    display.click_on("Capture");
    assert_eq!(display.app.status, "Captured 1 bar of Low: 1 note");
    assert_eq!(display.app.pattern().unwrap().module, low);
}
