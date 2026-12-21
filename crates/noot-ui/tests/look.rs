//! Help in its three sizes, tooltips, the help pages of the modules, command search, the keys
//! and the look on the settings page, and full-screen editing.

mod common;

use common::Display;
use egui::{Key, Modifiers};
use noot_app::{Action, COMMANDS, HelpSize, Tab};

fn key_of(display: &Display, id: &str) -> String {
    display.app.key_of(COMMANDS.iter().find(|c| c.id == id).unwrap()).to_string()
}

fn settings() -> Display {
    let mut display = Display::new();
    display.run(Action::ShowTab(Tab::Settings));
    display
}

/// The settings page, turned down to the part with this heading.
fn settings_at(heading: &str) -> Display {
    let mut display = settings();
    display.turn_to(heading);
    display
}

const TIP: &str = "Ctrl+K finds anything by its name. F1 changes the size of this help.";

#[test]
fn f1_makes_the_help_area_bigger_then_hides_it_then_brings_it_back() {
    let mut display = Display::new();
    assert!(display.shows("play the selected module") && !display.shows(TIP), "one line, as it starts");
    assert!(!display.shows("Leaves only the selected module to be heard"));

    display.press(Key::F1);
    assert!(display.shows(TIP));
    let listed = ["Play or stop", "Mute", "Solo", "Bypass", "Undo", "Redo", "Command search", "Full-screen editing"];
    for name in listed {
        assert!(display.shows(name), "{name} has a key here, and the bigger help has room for it");
    }

    display.press(Key::F1);
    assert!(!display.shows("play the selected module") && !display.shows(TIP), "hidden");
    assert_eq!(display.app.status, "The help area is hidden. F1 shows it again");
    display.press(Key::F1);
    assert!(display.shows("play the selected module"));
}

#[test]
fn the_bigger_help_lists_the_effect_commands_in_the_pattern_editor() {
    let mut display = Display::new();
    display.run(Action::SetHelp(HelpSize::Panel));
    assert!(!display.shows("Qxx"));
    display.run(Action::ShowTab(Tab::Pattern));
    assert!(display.shows("Qxx") && display.shows("late by xx/256 of a row"));
    assert!(display.shows("Cxx") && display.shows("cut xx/256 of a row in"));
}

#[test]
fn the_size_of_the_help_area_and_tooltips_are_chosen_on_the_settings_page() {
    let mut display = settings_at("HELP");
    display.click_on("Bigger");
    assert_eq!(display.app.settings().help, HelpSize::Panel);
    display.click_on("Hidden");
    assert_eq!(display.app.settings().help, HelpSize::Hidden);
    display.click_on("One line");
    assert_eq!(display.app.settings().help, HelpSize::Strip);

    display.click(display.beside("Tooltips", "Off"));
    assert!(display.app.settings().no_tooltips);
    display.click(display.beside("Tooltips", "On"));
    assert!(!display.app.settings().no_tooltips);
}

#[test]
fn resting_the_pointer_on_a_button_says_what_it_does_and_its_key() {
    let mut display = Display::new();
    let save = display.find("Save");
    assert!(!display.shows("Saves the project (Ctrl+S)"));
    display.rest_on(save);
    assert!(display.shows("Saves the project (Ctrl+S)"));

    display.rest_on(display.find("Click"));
    assert!(display.shows("Switches the click on every beat on or off (F8)"));
}

#[test]
fn a_tooltip_shows_the_key_the_user_gave_and_none_come_up_when_they_are_switched_off() {
    let mut display = Display::new();
    display.run(Action::SetKey { command: "play.metronome", key: "Ctrl+M".into() });
    display.rest_on(display.find("Click"));
    assert!(display.shows("Switches the click on every beat on or off (Ctrl+M)"));

    display.run(Action::SetTooltips(false));
    display.rest_on(display.find("Save"));
    assert!(!display.shows("Saves the project (Ctrl+S)"));
}

#[test]
fn a_key_is_changed_by_clicking_it_on_the_settings_page_and_pressing_the_new_one() {
    let mut display = settings_at("HELP");
    assert!(display.shows("KEYS") && display.shows("Click a key and press the new one. Esc leaves it as it is."));
    display.click(display.beside("Metronome", "F8"));
    assert!(display.shows("Press a key"));

    display.press_with(Modifiers::COMMAND, Key::M);
    assert_eq!(key_of(&display, "play.metronome"), "Ctrl+M");
    assert!(!display.app.metronome(), "the key was taken as the new key, not as a command");
    assert!(!display.shows("Press a key") && display.shows("As it came"));

    display.press_with(Modifiers::COMMAND, Key::M);
    assert!(display.app.metronome(), "and from then on it is the key");
}

#[test]
fn the_keys_of_the_controller_editor_are_at_the_foot_of_the_list_to_be_changed_like_the_rest() {
    let mut display = settings();
    display.scroll(egui::pos2(900.0, 500.0), 10_000.0);
    assert!(display.shows("Controller editor"));
    display.click(display.beside("Record moves", "R"));
    display.press_with(Modifiers::COMMAND, Key::M);
    assert_eq!(key_of(&display, "controllers.record"), "Ctrl+M");
}

#[test]
fn escape_leaves_a_key_as_it_was() {
    let mut display = settings_at("HELP");
    display.click(display.beside("Metronome", "F8"));
    display.press(Key::Escape);
    assert_eq!(key_of(&display, "play.metronome"), "F8");
    assert!(!display.shows("Press a key"));
    display.press(Key::F8);
    assert!(display.app.metronome(), "the keys work again");
}

#[test]
fn a_key_is_taken_away_with_none_and_given_back_as_it_came() {
    let mut display = settings_at("HELP");
    // A command that comes without a key says so too.
    let without = display.count("no key");
    display.click(display.beside("Metronome", "None"));
    assert_eq!(key_of(&display, "play.metronome"), "");
    assert_eq!(display.count("no key"), without + 1);

    display.click(display.beside("Metronome", "As it came"));
    assert_eq!(key_of(&display, "play.metronome"), "F8");
    assert!(display.count("no key") == without && !display.shows("As it came"));
}

#[test]
fn every_key_is_put_back_as_it_came_with_one_button() {
    let mut display = settings_at("HELP");
    display.run(Action::SetKey { command: "play.metronome", key: "Ctrl+M".into() });
    display.click_on("Every key as it came");
    assert_eq!(key_of(&display, "play.metronome"), "F8");
}

#[test]
fn the_text_weight_and_the_size_of_the_program_are_chosen_on_the_settings_page() {
    let mut display = settings();
    // The look of the program is below the sound card and the MIDI ports.
    display.turn_to("LOOK");
    display.click_on("Regular");
    assert!(display.app.settings().heavier_text);
    display.click(display.beside("Text weight", "Light"));
    assert!(!display.app.settings().heavier_text);

    assert_eq!(display.zoom(), 1.0);
    display.click_on("125 %");
    assert_eq!((display.app.scale(), display.zoom()), (1.25, 1.25));
    display.click_on("100 %");
    assert_eq!(display.zoom(), 1.0);
}

#[test]
fn f11_leaves_only_the_editor_on_the_screen_and_f11_or_escape_goes_back() {
    let mut display = Display::new();
    display.add("noot.synth", [300.0, 200.0]);
    let bars = ["Save as", "BPM", "+ Add module", "play the selected module", "Not saved"];
    assert!(bars.iter().all(|text| display.shows(text)));

    display.press(Key::F11);
    for text in bars {
        assert!(!display.shows(text), "{text} is on a bar that is hidden");
    }
    assert!(display.shows("Simple synth"), "the editor is still there");
    assert!(display.shows("Full-screen editing - F11 or Esc to go back"));
    display.press(Key::Space);
    assert!(display.app.playing(), "play still works from its key");

    display.press(Key::Escape);
    assert!(bars.iter().all(|text| display.shows(text)));
    display.press(Key::F11);
    display.press(Key::F11);
    assert!(!display.app.view.full_screen);
}

#[test]
fn in_full_screen_the_panels_beside_the_editors_are_hidden_as_well() {
    let mut display = Display::new();
    let synth = display.add("noot.synth", [300.0, 200.0]);
    display.run(Action::AddPattern(synth));
    display.settle();
    assert!(display.shows("Delete module"), "the panel of the selected module");
    display.press(Key::F11);
    assert!(!display.shows("Delete module") && display.shows("Simple synth"), "only the floor is left");

    display.press(Key::F3);
    assert!(!display.shows("Length in rows") && display.shows("NOTE"), "the grid without its panels");
    display.press(Key::F4);
    assert!(!display.shows("Add a marker") && display.shows("BARS"), "the lanes without their panel");

    display.press(Key::F11);
    assert!(display.shows("Add a marker"));
    display.press(Key::F3);
    assert!(display.shows("Length in rows"));
}

#[test]
fn in_full_screen_what_the_status_line_would_say_shows_for_a_moment() {
    let mut display = Display::new();
    display.press(Key::F11);
    display.press_with(Modifiers::COMMAND, Key::Z);
    assert!(display.shows("Nothing to undo"));
    (0..300).for_each(|_| display.settle());
    assert!(!display.shows("Nothing to undo"), "it goes away by itself");
    assert!(!display.shows("Full-screen editing - F11 or Esc to go back"), "and so does the way back");
}

/// The program with the command search open, as Ctrl+K opens it.
fn searching() -> Display {
    let mut display = Display::new();
    display.press_with(Modifiers::COMMAND, Key::K);
    (0..30).for_each(|_| display.settle());
    display
}

fn found(display: &Display, n: usize) -> bool {
    display.shows(&format!("{n} of {} actions", display.app.searchable()))
}

#[test]
fn ctrl_k_opens_the_command_search_with_everything_listed() {
    let display = searching();
    assert!(display.shows("Type what you want to do"));
    assert!(found(&display, display.app.searchable()));
    assert!(display.shows("Enter runs it. Up and Down choose. Esc closes."));
    assert!(display.shows("Anywhere") && display.shows("Module editor"), "each with where it works");
}

#[test]
fn typing_narrows_the_list_and_enter_runs_what_is_chosen() {
    let mut display = searching();
    display.type_text("metro");
    display.settle();
    assert!(found(&display, 1));
    assert!(display.shows("Switches the click on every beat on or off"), "with what it does");

    display.press(Key::Enter);
    assert!(display.app.metronome());
    assert!(!display.app.view.searching && !display.shows("Type what you want to do"));
}

#[test]
fn down_chooses_the_next_line_and_what_does_not_work_here_says_where_it_does() {
    let mut display = searching();
    display.type_text("delete");
    display.settle();
    assert!(found(&display, 5), "in the editors of modules, controllers, the song, samples and patterns");
    display.press(Key::ArrowDown);
    display.press(Key::Enter);
    assert_eq!(display.app.status, "Delete works in the controller editor");
}

#[test]
fn a_line_of_the_search_is_run_with_a_click() {
    let mut display = searching();
    display.type_text("tap tempo");
    display.settle();
    display.click_on("Tap it on the beat to set the tempo");
    assert_eq!(display.app.status, "Tap again, on the beat, to set the tempo");
}

#[test]
fn a_module_is_added_from_the_search() {
    let mut display = searching();
    display.type_text("add drum");
    display.press(Key::Enter);
    let added = display.app.doc().modules.last().unwrap();
    assert_eq!(added.kind, "noot.drums");
    assert!(display.shows("Drum synth"), "it is on the floor, where there was room");
}

#[test]
fn escape_shuts_the_search_and_nothing_is_run() {
    let mut display = searching();
    display.type_text("metro");
    display.press(Key::Escape);
    assert!(!display.app.view.searching && !display.app.metronome());
}

const ABOUT_THE_FILTER: &str = "Takes part of the sound away: the high end, the low end, or all but a band.";

#[test]
fn how_the_blocks_of_a_new_project_are_drawn_is_chosen_on_the_settings_page() {
    let mut display = settings_at("LOOK");
    display.click(display.beside("Blocks in new projects", "Hit grid"));
    assert_eq!(display.app.settings().block_display, noot_doc::BlockDisplay::Hits);
    display.click(display.beside("Preview of a block", "Off"));
    assert!(display.app.settings().no_block_preview);
}

#[test]
fn the_question_mark_on_a_module_opens_its_help_page() {
    let mut display = Display::new();
    display.add("noot.filter", [0.0, 0.0]);
    display.settle();
    display.click_on("?");
    (0..30).for_each(|_| display.settle());

    assert!(display.shows(ABOUT_THE_FILTER));
    for text in ["cutoff", "20 Hz to 20.00 kHz", "Where the filter works."] {
        assert!(display.shows(text), "{text}: each setting with the values it can have and what it does");
    }
    assert!(display.shows("low pass, band pass, high pass"), "a switch with its positions");

    display.press(Key::Delete);
    assert_eq!(display.app.doc().modules.len(), 2, "the page has the keys");
    display.click_on("Close");
    assert!(display.app.help_page().is_none() && !display.shows(ABOUT_THE_FILTER));
}

#[test]
fn shift_f1_opens_the_help_page_of_the_selected_module_and_escape_shuts_it() {
    let mut display = Display::new();
    display.add("noot.filter", [0.0, 0.0]);
    display.press_with(Modifiers::SHIFT, Key::F1);
    (0..30).for_each(|_| display.settle());
    assert!(display.shows(ABOUT_THE_FILTER));
    display.press(Key::Escape);
    assert!(!display.shows(ABOUT_THE_FILTER));
}

#[test]
fn the_help_page_of_any_kind_of_module_is_opened_from_the_search() {
    let mut display = searching();
    display.type_text("help page limiter");
    display.press(Key::Enter);
    (0..30).for_each(|_| display.settle());
    assert!(!display.app.view.searching);
    assert!(display.shows("Limiter") && display.shows("The level nothing gets above."));
}
