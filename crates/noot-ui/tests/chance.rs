//! The chance and condition columns in the pattern editor, and the fill button.

mod common;

use common::Display;
use egui::{Event, Key, Modifiers};
use noot_app::{Action, Cursor, Tab};
use noot_doc::Condition;

/// A synth with a pattern in the editor that has a C on its first row, where the cursor is.
fn with_a_note() -> Display {
    let mut display = Display::new();
    let synth = display.add("noot.synth", [200.0, 200.0]);
    display.run(Action::AddPattern(synth));
    display.run(Action::EnterNote(0));
    display.run(Action::ShowTab(Tab::Pattern));
    on(&mut display, 0);
    display
}

/// Puts the cursor on a part of the first cell: 0 is its note, 12 its chance, 14 its condition.
fn on(display: &mut Display, part: usize) {
    display.run(Action::SetCursor { cursor: Cursor { row: 0, track: 0, part }, select: false });
}

fn first_cell(display: &Display) -> noot_doc::Cell {
    display.app.pattern().unwrap().tracks[0].cells[&0]
}

#[test]
fn the_chance_and_condition_columns_are_switched_on_in_the_tools_and_typed_into() {
    let mut display = with_a_note();
    assert!(!display.shows("CHN") && !display.shows("COND"));
    display.click_on("Chance");
    display.click_on("Cond");
    assert!(display.shows("CHN") && display.shows("COND"));

    on(&mut display, 12);
    display.press(Key::Num7);
    display.press(Key::Num5);
    assert_eq!(first_cell(&display).chance, Some(75));
    assert!(display.shows("75"));

    // 3 and then 4: the third of every four times round.
    on(&mut display, 14);
    display.press(Key::Num3);
    display.press(Key::Num4);
    assert_eq!(first_cell(&display).condition, Some(Condition::Every { turn: 3, of: 4 }));
    assert!(display.shows("3:4") && display.shows("Plays time 3 of every 4 times round"));

    // In the condition column F is typed, and holds nothing.
    on(&mut display, 14);
    display.press(Key::F);
    assert_eq!(first_cell(&display).condition, Some(Condition::Fill));
    assert!(display.shows("FIL") && !display.app.fill());
}

#[test]
fn f_holds_fill_for_as_long_as_it_is_down_and_the_button_in_the_tools_keeps_it_on() {
    let mut display = with_a_note();
    let key =
        |pressed| Event::Key { key: Key::F, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE };
    display.frame(vec![key(true)], Modifiers::NONE);
    assert!(display.app.fill(), "while the key is down");
    assert_eq!(first_cell(&display).note, noot_doc::Note::On(60), "it types nothing over the note");
    display.frame(vec![key(false)], Modifiers::NONE);
    assert!(!display.app.fill());

    display.click_on("Fill");
    assert!(display.app.fill());
    display.click_on("Fill");
    assert!(!display.app.fill());

    // With another key for it, that key holds it, and F going up does not end it.
    display.run(Action::SetKey { command: "play.fill", key: "G".into() });
    let key = |key, pressed| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE };
    display.frame(vec![key(Key::G, true)], Modifiers::NONE);
    display.frame(vec![key(Key::F, false)], Modifiers::NONE);
    assert!(display.app.fill(), "G is still down");
    display.frame(vec![key(Key::G, false)], Modifiers::NONE);
    assert!(!display.app.fill());
}
