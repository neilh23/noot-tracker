//! The shell around the editors: what it shows, and what its buttons and keys do.

mod common;

use common::{CTRL, Display};
use egui::{Key, vec2};
use noot_app::{Action, Tab};
use noot_core::TICKS_PER_BEAT;

#[test]
fn a_new_project_is_shown_with_its_name_and_its_main_output() {
    let display = Display::new();
    assert!(display.shows("Untitled") && display.shows("Module editor"));
    assert!(display.shows("Main out"), "the one module a new project has");
    assert!(display.shows("1 modules - 0 links"));
    assert!(display.shows("Saved"), "nothing has been changed yet");
}

#[test]
fn a_song_position_is_shown_as_bar_beat_and_row_counted_from_1() {
    let row = TICKS_PER_BEAT / 4;
    assert_eq!(noot_ui::place(0, 4, (4, 4)), "1.1.1");
    assert_eq!(noot_ui::place(5 * TICKS_PER_BEAT + 2 * row, 4, (4, 4)), "2.2.3");
    assert_eq!(noot_ui::place(7 * (TICKS_PER_BEAT / 2), 2, (7, 8)), "2.1.1", "a bar of 7/8 is 7 rows at 2 to the beat");
}

#[test]
fn the_tabs_at_the_top_change_what_is_shown() {
    let mut display = Display::new();
    display.click_on("Pattern");
    assert_eq!(display.app.view.tab, Tab::Pattern);
    assert!(display.shows("Pattern editor") && !display.shows("Module editor"));

    display.click_on("Settings");
    assert_eq!(display.app.view.tab, Tab::Settings);
    assert!(display.shows("SOUND CARD"));
}

#[test]
fn in_a_narrow_window_the_tabs_are_whole_and_the_rest_of_the_top_bar_gives_way() {
    // The biggest text in a window of 1280 by 720 pixels leaves 853 points of width.
    let mut display = Display::new();
    display.run(Action::SetScale(150));
    display.size = vec2(1280.0, 720.0) / 1.5;
    display.settle();
    let tabs = [
        ("Pattern", Tab::Pattern),
        ("Song", Tab::Song),
        ("Controllers", Tab::Controllers),
        ("Settings", Tab::Settings),
        ("Modules", Tab::Modules),
    ];
    for (name, tab) in tabs {
        assert!(display.find(name).x < display.size.x - 20.0, "{name} is in the window");
        display.click_on(name);
        assert_eq!(display.app.view.tab, tab, "nothing lies on top of it");
    }
    assert!(!display.shows("Dark"), "the look is chosen on the Settings tab where the tabs need its place");
    assert!(display.shows("New") && !display.shows("Browser"), "the file buttons give way from the right");

    display.run(Action::SetScale(100));
    display.size = vec2(1280.0, 720.0);
    display.settle();
    assert!(display.shows("Dark") && display.shows("Browser"), "a window with the room has the whole bar");
}

#[test]
fn the_space_bar_starts_the_song_and_stops_it() {
    let mut display = Display::new();
    display.press(Key::Space);
    assert!(display.app.playing());
    display.play_on(25_000);
    assert!(display.shows("1.2.1"), "a little over half a second at 120 beats a minute is into the second beat");

    display.press(Key::Space);
    assert!(!display.app.playing());
}

#[test]
fn the_tempo_is_stepped_with_the_buttons_beside_it_and_undone_from_the_top_bar() {
    let mut display = Display::new();
    assert!(display.shows("120.00"));
    display.click(display.find("BPM") + vec2(32.0, 0.0));
    assert_eq!(display.app.doc().tempo, 121.0);
    assert!(display.shows("121.00") && display.shows("Not saved"));

    display.click_on("Undo");
    assert_eq!(display.app.doc().tempo, 120.0);
}

#[test]
fn the_click_button_switches_the_metronome_and_is_lit_while_it_is_on() {
    let mut display = Display::new();
    display.click_on("Click");
    assert!(display.app.metronome());
    assert_eq!(display.app.status, "The metronome is on");
    display.press(Key::F8);
    assert!(!display.app.metronome(), "F8 is the same switch");
}

#[test]
fn the_tap_button_sets_the_tempo_from_the_time_between_clicks_on_it() {
    let mut display = Display::new();
    display.click_on("Tap");
    assert_eq!(display.app.doc().tempo, 120.0, "one tap is not a tempo yet");
    display.click_on("Tap");
    assert_ne!(display.app.doc().tempo, 120.0);
    assert_eq!(display.app.undo_label(), Some("Tap tempo"));
    assert!(display.app.status.starts_with("Tapped "), "{}", display.app.status);
}

#[test]
fn the_keys_that_work_here_are_listed_along_the_bottom() {
    let mut display = Display::new();
    assert!(display.shows("Add module") && display.shows("Tab"), "in the module editor");
    display.run(Action::ShowTab(Tab::Song));
    assert!(!display.shows("Add module"), "and not where it does nothing");
    display.run(Action::ShowTab(Tab::Settings));
    assert!(display.shows("Play or stop") && display.shows("Space"), "what works everywhere stays");
}

#[test]
fn leaving_with_changes_that_are_not_saved_asks_first() {
    let mut display = Display::new();
    display.add("noot.synth", [0.0, 0.0]);
    display.run(Action::Quit);
    assert!(display.shows("Leave and lose them"), "the question is on the screen");
    assert!(!display.app.quit);

    display.click_on("Go back");
    assert!(display.app.dialog.is_none() && !display.app.quit);

    display.run(Action::Quit);
    display.click_on("Leave and lose them");
    assert!(display.app.quit);
}

#[test]
fn keys_do_nothing_behind_a_question() {
    let mut display = Display::new();
    display.add("noot.synth", [0.0, 0.0]);
    display.run(Action::Quit);
    display.press(Key::Space);
    assert!(!display.app.playing());
    assert!(!display.app.live().enabled(), "and the note keys play nothing");
}

#[test]
fn a_project_is_saved_under_a_name_typed_into_the_file_list() {
    let mut display = Display::new();
    display.add("noot.synth", [0.0, 0.0]);
    display.click_on("Save as");
    assert!(display.shows("Save the project as"));
    display.run(Action::PickerGo(display.folder.clone()));

    display.click(display.find("Name") + vec2(80.0, 0.0));
    display.type_text("first song");
    display.click(display.beside("Name", "Save"));
    display.app.wait();
    display.settle();

    assert!(display.folder.join("first song.noot").exists());
    assert!(display.shows("first song") && display.shows("Saved"));
    assert!(display.app.picker.is_none());
}

#[test]
fn a_project_is_opened_by_clicking_it_in_the_file_list() {
    let mut display = Display::new();
    display.add("noot.synth", [0.0, 0.0]);
    display.run(Action::SaveAs(display.folder.join("kept.noot")));
    display.app.wait();
    display.run(Action::CreateProject { template: noot_app::EMPTY, name: String::new(), beside: false });
    assert_eq!(display.app.doc().modules.len(), 1);

    display.click_on("Open");
    display.run(Action::PickerGo(display.folder.clone()));
    display.click_on("kept.noot");
    display.app.wait();
    display.settle();
    assert_eq!(display.app.doc().modules.len(), 2, "the synth is back");
    assert!(display.shows("kept"));
}

#[test]
fn ctrl_z_undoes_and_ctrl_shift_z_redoes() {
    let mut display = Display::new();
    display.add("noot.synth", [0.0, 0.0]);
    display.press_with(CTRL, Key::Z);
    assert_eq!(display.app.doc().modules.len(), 1);
    display.press_with(CTRL | egui::Modifiers::SHIFT, Key::Z);
    assert_eq!(display.app.doc().modules.len(), 2);
}
