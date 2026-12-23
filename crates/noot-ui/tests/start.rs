//! The start screen, worked with the mouse and the keys.

mod common;

use common::Display;
use egui::Key;
use noot_app::Action;

/// The program with the start screen open, as "New" in the top bar opens it.
fn starting() -> Display {
    let mut display = Display::new();
    display.click_on("New");
    (0..30).for_each(|_| display.settle());
    display
}

/// The names of the modules of the project, in the order they were made.
fn modules(display: &Display) -> Vec<String> {
    display.app.doc().modules.iter().map(|m| m.name.clone()).collect()
}

#[test]
fn new_in_the_top_bar_opens_the_start_screen_with_the_starter_kit_chosen() {
    let display = starting();
    for text in ["RECENT PROJECTS", "No project was saved or opened yet.", "NEW PROJECT", "WHAT IS IN IT"] {
        assert!(display.shows(text), "{text}");
    }
    for template in ["Empty", "Starter kit", "Tracker classic"] {
        assert!(display.shows(template), "{template}");
    }
    assert!(display.shows("Drums, bass and a synth, already linked to the output."));
    // The picture of the starter kit, and what it says about it.
    assert!(display.shows("Drums") && display.shows("Bass") && display.shows("Synth"));
    assert!(display.shows("Tempo 124, 4/4 time, 4 rows to the beat"));
    assert_eq!(modules(&display), ["Main out"], "nothing has been started yet");
}

#[test]
fn the_start_screen_and_about_say_which_version_of_the_program_this_is() {
    let mut display = Display::new();
    // The program sets this to what git calls its source.
    display.app.version = "1.2.3-4-g0a1b2c3".into();
    display.click_on("New");
    (0..30).for_each(|_| display.settle());
    assert!(display.shows("Version 1.2.3-4-g0a1b2c3"));
    display.click_on("Close");
    (0..30).for_each(|_| display.settle());

    // A click on the name of the program in the top bar opens "About".
    display.click_on("noot");
    (0..30).for_each(|_| display.settle());
    assert!(display.shows("About noot"));
    let about = display.starting("Version 1.2.3-4-g0a1b2c3").0;
    assert!(about.contains("Until version 1.0.0, a module can change from one version to the next"), "{about}");
    display.click_on("Close");
    (0..30).for_each(|_| display.settle());
    assert!(!display.shows("About noot"));
}

#[test]
fn create_project_starts_the_chosen_template_and_the_screen_goes() {
    let mut display = starting();
    display.click_on("Create project");
    assert_eq!(modules(&display), ["Main out", "Drums", "Bass", "Synth"]);
    assert!(!display.shows("NEW PROJECT"));
    assert!(display.shows("Drum synth"), "the drums are on the floor of the module editor");
}

#[test]
fn another_template_is_chosen_with_a_click() {
    let mut display = starting();
    display.click_on("Tracker classic");
    assert!(display.shows("Track 8") && !display.shows("Drums"), "the picture is of the template that is chosen");
    display.click_on("Create project");
    assert_eq!(modules(&display).len(), 9);

    display.click_on("New");
    (0..30).for_each(|_| display.settle());
    display.click_on("Empty");
    display.click_on("Create project");
    assert_eq!(modules(&display), ["Main out"]);
}

#[test]
fn the_name_is_typed_as_soon_as_the_screen_opens_and_enter_creates_the_project() {
    let mut display = starting();
    display.type_text("Low Tide");
    display.press(Key::Enter);
    assert_eq!(display.app.name(), "Low Tide");
    assert_eq!(modules(&display).len(), 4, "the starter kit, which was chosen");
    assert!(display.shows("Low Tide"), "its name is in the top bar");

    display.click_on("New");
    (0..30).for_each(|_| display.settle());
    assert!(display.shows("Untitled"), "the name field is empty again, and says what an empty name gives");
}

#[test]
fn the_samples_of_the_new_project_can_be_put_in_a_folder_beside_it() {
    let mut display = starting();
    display.click_on("In a folder beside it");
    display.click_on("Create project");
    assert!(display.app.doc().samples_beside);
}

#[test]
fn a_recent_project_is_opened_with_a_click() {
    let mut display = Display::new();
    display.add("noot.synth", [0.0, 0.0]);
    display.run(Action::SaveAs(display.folder.join("Kept.noot")));
    display.app.wait();
    display.run(Action::CreateProject { template: noot_app::EMPTY, name: "Other".into(), beside: false });
    assert_eq!(modules(&display), ["Main out"]);

    display.click_on("New");
    (0..30).for_each(|_| display.settle());
    assert!(!display.shows("No project was saved or opened yet."));
    display.click_on("Kept");
    display.app.wait();
    display.settle();
    assert_eq!(modules(&display), ["Main out", "Simple synth"]);
    assert!(!display.shows("NEW PROJECT"), "the start screen has gone");
}

#[test]
fn escape_or_close_puts_the_screen_away_and_starts_nothing() {
    let mut display = starting();
    display.add("noot.synth", [0.0, 0.0]);
    display.press(Key::Escape);
    assert!(!display.shows("NEW PROJECT"));

    display.click_on("New");
    (0..30).for_each(|_| display.settle());
    display.click_on("Close");
    assert!(!display.shows("NEW PROJECT"));
    assert_eq!(modules(&display), ["Main out", "Simple synth"]);
}

#[test]
fn the_file_list_and_the_question_about_unsaved_changes_go_in_front_of_the_start_screen() {
    let mut display = Display::new();
    display.add("noot.synth", [0.0, 0.0]);
    display.click_on("New");
    (0..30).for_each(|_| display.settle());
    display.click_on("Open project...");
    (0..30).for_each(|_| display.settle());
    assert!(display.shows("Open a project") && display.shows("NEW PROJECT"));
    display.press(Key::Escape);
    assert!(!display.shows("Open a project") && display.shows("NEW PROJECT"), "only the file list has gone");

    display.click_on("Create project");
    (0..30).for_each(|_| display.settle());
    assert!(display.shows("Untitled has changes that are not saved"));
    assert_eq!(modules(&display), ["Main out", "Simple synth"], "nothing is lost before the answer");
    display.click_on("Start a new project and lose them");
    assert_eq!(modules(&display), ["Main out", "Drums", "Bass", "Synth"]);
}

#[test]
fn the_tick_box_at_the_top_says_whether_the_screen_is_shown_when_the_program_starts() {
    let mut display = starting();
    display.click_on("Show this screen at start");
    assert!(display.app.settings().skip_start);
    display.click_on("Show this screen at start");
    assert!(!display.app.settings().skip_start);
}

#[test]
fn keys_do_not_reach_the_project_behind_the_start_screen() {
    let mut display = starting();
    display.click_on("Starter kit");
    display.press(Key::Space);
    assert!(!display.app.playing(), "Space is not Play while the screen is open");
}
