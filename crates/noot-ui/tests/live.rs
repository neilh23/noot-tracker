//! The lock, panic and the tempo nudge on the screen, and the settings for the stage.

mod common;

use common::Display;
use egui::{Event, Key, Modifiers};
use noot_app::{Action, Selected, Tab};

#[test]
fn the_lock_and_panic_are_buttons_beside_the_transport() {
    let mut display = Display::new();
    display.click_on("Lock");
    assert!(display.app.locked());
    assert!(display.shows("Locked: the controllers play, and nothing else of the project can be changed"));
    display.click_on("Lock");
    assert!(!display.app.locked());
    display.click_on("Panic");
    assert!(display.shows("Every note was stopped"));
}

#[test]
fn with_the_lock_on_a_module_that_is_dragged_stays_where_it_is() {
    let mut display = Display::new();
    let sine = display.add("noot.sine", [300.0, 300.0]);
    display.run(Action::ToggleLock);
    // With nothing selected, its name is on its box and nowhere else.
    display.run(Action::Select(Selected::Nothing));
    let at = display.find("Sine");
    display.drag(at, at + egui::vec2(120.0, 80.0));
    assert_eq!(display.app.doc().module(sine).unwrap().pos, [300.0, 300.0]);
    assert!(display.shows("Locked: switch the lock off to change the project (Ctrl+Shift+L)"));
}

#[test]
fn the_tempo_is_nudged_for_as_long_as_its_key_is_held() {
    let mut display = Display::new();
    let key = |key, pressed, modifiers| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers };
    display.frame(vec![key(Key::ArrowRight, true, Modifiers::ALT)], Modifiers::ALT);
    assert_eq!(display.app.nudging(), 1);
    display.frame(vec![key(Key::Z, true, Modifiers::ALT), key(Key::Z, false, Modifiers::ALT)], Modifiers::ALT);
    assert_eq!(display.app.nudging(), 1, "another key does not end it");
    // Alt may go up before the arrow does.
    display.frame(vec![key(Key::ArrowRight, false, Modifiers::NONE)], Modifiers::NONE);
    assert_eq!(display.app.nudging(), 0);
}

#[test]
fn what_keeps_a_set_safe_is_chosen_on_the_settings_page() {
    let mut display = Display::new();
    display.run(Action::ShowTab(Tab::Settings));
    display.turn_to("LIVE");
    assert!(display.shows("Ready: 0 samples in memory, 0 bytes"));
    display.click_on("Moves its value at once");
    display.click_on("Leaves the lock");
    display.click_on("4 %");
    let live = &display.app.settings().live;
    assert_eq!((live.soft_takeover, live.lock_on_stage, live.nudge, live.send_back), (false, false, 4.0, true));
}
