//! The project history screen, worked with the mouse and the keys.

mod common;

use common::Display;
use egui::{Key, Modifiers, vec2};
use noot_app::Action;

/// A project with two steps, a synth added and the tempo changed, and the history screen
/// open on it as "History" in the top bar opens it.
fn history() -> Display {
    let mut display = Display::new();
    display.add("noot.synth", [0.0, 0.0]);
    display.run(Action::SetTempo { tempo: 90.0, done: true });
    open(&mut display);
    display
}

fn open(display: &mut Display) {
    display.click_on("History");
    (0..30).for_each(|_| display.settle());
}

/// Takes a snapshot with this name from the screen: the name is typed, then "Snapshot here".
fn snapshot(display: &mut Display, name: &str) -> u64 {
    display.click_on("Name of a new snapshot");
    display.type_text(name);
    display.click_on("Snapshot here");
    display.app.snapshots().last().expect("a snapshot was taken").id
}

/// How far down the screen this text is.
fn y(display: &Display, text: &str) -> f32 {
    display.find(text).y
}

/// Whether two texts are on the same line of the list.
fn on_one_line(display: &Display, a: &str, b: &str) -> bool {
    (y(display, a) - y(display, b)).abs() < 2.0
}

#[test]
fn history_in_the_top_bar_shows_every_step_newest_first_and_where_the_project_is() {
    let display = history();
    assert!(display.shows("Project history") && display.shows("EVERY STEP, NEWEST FIRST"));
    assert!(display.shows("Untitled - undo steps and snapshots are saved in the project"));
    let lines = ["Change tempo", "Add Simple synth", "Where the history starts"].map(|line| y(&display, line));
    assert!(lines[0] < lines[1] && lines[1] < lines[2], "{lines:?}");
    assert!(on_one_line(&display, "you are here", "Change tempo"), "at the newest step");
    assert!(on_one_line(&display, "just now", "Change tempo"), "each step with how long ago it was made");

    let sizes = display.app.history_sizes().unwrap();
    let (taken, project) = (noot_app::size_text(sizes.history), noot_app::size_text(sizes.project));
    assert!(display.shows(&format!("History: {taken} of a {project} project")));
    assert!(display.shows("Choose a snapshot in the list to rename it, go back to it or drop the history before it."));
}

#[test]
fn clicking_a_step_goes_to_it_and_the_steps_after_it_wait_to_be_done_again() {
    let mut display = history();
    display.click_on("Add Simple synth");
    assert_eq!((display.app.steps(), display.app.doc().tempo), ((2, 1), 120.0));
    assert!(on_one_line(&display, "you are here", "Add Simple synth"));
    assert!(on_one_line(&display, "redo", "Change tempo"), "it is still listed, and can be gone to");

    display.click_on("Where the history starts");
    assert_eq!(display.app.doc().modules.len(), 1);
    assert_eq!(display.count("redo"), 2);

    display.click_on("Change tempo");
    assert_eq!((display.app.steps(), display.app.doc().tempo), ((2, 2), 90.0));
}

#[test]
fn a_snapshot_is_named_and_taken_and_is_then_in_the_list_and_chosen() {
    let mut display = history();
    snapshot(&mut display, "Rough mix");
    let taken: Vec<&str> = display.app.snapshots().iter().map(|s| s.name.as_str()).collect();
    assert_eq!(taken, ["Rough mix"]);
    assert!(y(&display, "Rough mix") < y(&display, "Change tempo"), "above the step it was taken after");
    for text in ["Go back to this snapshot", "Delete snapshot...", "Drop all history before Rough mix"] {
        assert!(display.shows(text), "{text}");
    }
    assert!(display.shows("the history before this point will be dropped"));
    assert!(display.shows("Name of a new snapshot"), "the field is empty for the next one");
}

#[test]
fn going_back_to_a_snapshot_is_a_step_in_the_list() {
    let mut display = history();
    snapshot(&mut display, "Rough mix");
    display.run(Action::SetTempo { tempo: 140.0, done: true });
    display.click_on("Go back to this snapshot");
    assert_eq!(display.app.doc().tempo, 90.0);
    assert!(on_one_line(&display, "Go back to the snapshot Rough mix", "you are here"));
    assert_eq!(display.app.steps(), (4, 4), "nothing made after the snapshot is lost");
}

#[test]
fn a_snapshot_is_renamed_in_its_field() {
    let mut display = history();
    snapshot(&mut display, "Rough mix");
    // The name is in the list on the left and in the field on the right.
    let field = *display.all("Rough mix").last().unwrap();
    display.click(field);
    display.press_with(Modifiers::COMMAND, Key::A);
    display.type_text("Before the chorus");
    display.press(Key::Enter);
    assert_eq!(display.app.snapshots()[0].name, "Before the chorus");
    assert!(display.shows("Drop all history before Before the chorus"));
}

#[test]
fn a_snapshot_is_deleted_only_after_asking_and_the_screen_stays_open() {
    let mut display = history();
    snapshot(&mut display, "Rough mix");
    display.click_on("Delete snapshot...");
    (0..30).for_each(|_| display.settle());
    assert!(display.shows("Delete the snapshot Rough mix?"));
    assert_eq!(display.app.snapshots().len(), 1);

    display.click_on("Delete the snapshot");
    assert!(display.app.snapshots().is_empty());
    assert!(display.shows("Project history") && !display.shows("Rough mix"));
}

#[test]
fn what_dropping_the_history_would_do_is_shown_and_it_is_dropped_only_after_asking() {
    let mut display = history();
    display.click_on("Add Simple synth");
    snapshot(&mut display, "Rough mix");
    display.click_on("Change tempo");
    let sizes = display.app.history_sizes().unwrap().clone();
    let dropping = sizes.dropping.unwrap();
    for text in ["WHAT GOES", "1 undo step", "WHAT STAYS", "FREES", "HISTORY AFTER", "PROJECT AFTER"] {
        assert!(display.shows(text), "{text}");
    }
    assert!(display.shows("Everything from Rough mix onwards: 1 step, 1 snapshot"));
    assert!(display.shows("Undo will then step back only as far as Rough mix. This cannot be undone."));
    let size = noot_app::size_text;
    assert!(display.shows(&size(dropping.frees)) && display.shows(&size(dropping.project_after)));
    assert!(display.shows(&format!("was {}", size(sizes.project))));

    display.click_on("Drop 1 step...");
    (0..30).for_each(|_| display.settle());
    assert!(display.shows("Drop all history before Rough mix?"));
    assert_eq!(display.app.steps(), (2, 2), "nothing has gone yet");

    display.click_on("Drop 1 step");
    assert_eq!(display.app.steps(), (1, 1));
    assert!(!display.shows("Add Simple synth") && display.shows("Change tempo"));
    assert!(display.shows("There is no history before this snapshot."));
}

#[test]
fn an_older_snapshot_is_kept_unless_its_tick_is_taken_off() {
    let mut display = history();
    display.click_on("Add Simple synth");
    let first = snapshot(&mut display, "First arrangement");
    display.click_on("Change tempo");
    snapshot(&mut display, "Rough mix");
    assert!(display.shows("Keep snapshot First arrangement"));
    assert!(display.shows("Everything from Rough mix onwards: 0 steps, 1 snapshot"));

    display.click(display.find("Keep snapshot First arrangement") - vec2(90.0, 0.0));
    assert!(display.app.view.history.letting_go.contains(&first));
    display.click_on("Drop 2 steps...");
    (0..30).for_each(|_| display.settle());
    display.click_on("Drop 2 steps");
    let left: Vec<&str> = display.app.snapshots().iter().map(|s| s.name.as_str()).collect();
    assert_eq!(left, ["Rough mix"]);
}

#[test]
fn another_snapshot_is_chosen_with_a_click_in_the_list() {
    let mut display = history();
    display.click_on("Add Simple synth");
    let first = snapshot(&mut display, "First arrangement");
    display.click_on("Change tempo");
    let second = snapshot(&mut display, "Rough mix");
    assert_eq!(display.app.view.history.selected, Some(second));

    // The name is in the list, and in the tick to keep it.
    let in_the_list = display.all("First arrangement")[0];
    display.click(in_the_list);
    assert_eq!(display.app.view.history.selected, Some(first));
    assert!(display.shows("Drop all history before First arrangement"));
}

#[test]
fn a_copy_without_history_is_saved_under_a_name_typed_into_the_file_list() {
    let mut display = history();
    snapshot(&mut display, "Rough mix");
    assert!(display.shows("Include the 1 snapshot"));
    display.click_on("Save a copy...");
    (0..30).for_each(|_| display.settle());
    assert!(display.shows("Save a copy without history as"));
    display.run(Action::PickerGo(display.folder.clone()));

    display.click(display.find("Name") + vec2(80.0, 0.0));
    display.type_text("to send");
    display.click(display.beside("Name", "Save"));
    display.app.wait();
    display.settle();

    let copy = display.folder.join("to send.noot");
    assert!(copy.exists());
    assert_eq!(display.app.status, "Saved a copy without history as to send.noot");
    assert_eq!(display.app.steps(), (2, 2), "this project is left alone");
    assert!(display.shows("Project history"), "and the screen is still there");
}

#[test]
fn escape_or_close_shuts_the_screen_and_the_keys_of_the_editors_wait_until_then() {
    let mut display = history();
    display.press_with(Modifiers::COMMAND, Key::Z);
    assert_eq!(display.app.steps(), (2, 2), "the screen has the keys");
    display.press(Key::Escape);
    assert!(!display.app.view.history.open && !display.shows("Project history"));

    display.press_with(Modifiers::COMMAND, Key::Z);
    assert_eq!(display.app.steps(), (2, 1));
    display.press_with(Modifiers::COMMAND | Modifiers::SHIFT, Key::H);
    (0..30).for_each(|_| display.settle());
    assert!(display.shows("Project history"), "Ctrl+Shift+H opens it too");
    display.click_on("Close");
    assert!(!display.app.view.history.open);
}
