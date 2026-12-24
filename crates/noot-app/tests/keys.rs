//! The keys the user gives to commands, the command search, and how the program is shown.

mod common;

use common::*;
use noot_app::{Action, COMMANDS, Command, HelpSize, Selected, Tab};

fn command(id: &str) -> &'static Command {
    COMMANDS.iter().find(|c| c.id == id).unwrap()
}

fn set_key(studio: &mut Studio, command: &'static str, key: &str) {
    studio.run(Action::SetKey { command, key: key.into() });
}

#[test]
fn a_command_is_given_another_key_and_the_key_it_came_with_stops_working() {
    let mut studio = Studio::new();
    set_key(&mut studio, "play.metronome", "Ctrl+M");
    assert_eq!(studio.app.status, "Ctrl+M is Metronome");
    assert_eq!(studio.app.key_of(command("play.metronome")), "Ctrl+M");

    assert!(studio.app.key("Ctrl+M") && studio.app.metronome());
    assert!(!studio.app.key("F8"), "F8 does nothing now");
}

#[test]
fn a_key_that_another_command_had_in_the_same_place_is_taken_from_it_and_the_status_says_so() {
    let mut studio = Studio::new();
    set_key(&mut studio, "edit.redo", "Ctrl+Z");
    assert_eq!(studio.app.status, "Ctrl+Z is Redo. Undo has no key now");
    assert_eq!(studio.app.key_of(command("edit.undo")), "");

    studio.add("noot.synth");
    studio.run(Action::Undo);
    studio.keys(&["Ctrl+Z"]);
    assert_eq!(studio.app.doc().modules.len(), 2, "Ctrl+Z did the synth again");
}

#[test]
fn the_same_key_can_be_used_by_commands_that_work_in_different_places() {
    let mut studio = Studio::new();
    set_key(&mut studio, "pattern.humanise", "Ctrl+J");
    set_key(&mut studio, "song.delete", "Ctrl+J");
    assert_eq!(studio.app.status, "Ctrl+J is Delete");
    assert_eq!(studio.app.key_of(command("pattern.humanise")), "Ctrl+J", "one is of the pattern, one of the song");
}

#[test]
fn a_key_can_be_taken_away_and_every_key_can_be_put_back_as_it_came() {
    let mut studio = Studio::new();
    set_key(&mut studio, "play.metronome", "");
    assert_eq!(studio.app.status, "Metronome has no key now");
    assert!(!studio.app.key("F8"));

    set_key(&mut studio, "play.metronome", "F8");
    assert!(studio.app.settings().keys.is_empty(), "the key it came with is not kept as a change");

    set_key(&mut studio, "play.metronome", "Ctrl+M");
    set_key(&mut studio, "play.tap", "Ctrl+Y");
    studio.run(Action::ResetKeys);
    assert_eq!(studio.app.status, "Every command has the key it came with");
    assert_eq!(studio.app.key_of(command("play.tap")), "Ctrl+T");
    assert!(studio.app.key("F8"));
}

#[test]
fn the_keys_and_the_look_are_remembered_for_the_next_session() {
    let mut studio = Studio::new();
    set_key(&mut studio, "play.metronome", "Ctrl+M");
    studio.run(Action::SetHelp(HelpSize::Panel));
    studio.run(Action::SetTooltips(false));
    studio.run(Action::SetHeavierText(true));
    studio.run(Action::SetScale(125));

    let mut next = Studio::in_folder(studio.folder.clone());
    assert!(next.app.key("Ctrl+M") && next.app.metronome());
    let settings = next.app.settings();
    assert_eq!((settings.help, settings.no_tooltips, settings.heavier_text), (HelpSize::Panel, true, true));
    assert_eq!(next.app.scale(), 1.25);
}

#[test]
fn the_program_is_shown_at_one_of_a_few_sizes() {
    let mut studio = Studio::new();
    assert_eq!(studio.app.scale(), 1.0, "as it starts");
    studio.run(Action::SetScale(150));
    assert_eq!(studio.app.scale(), 1.5);
    studio.run(Action::SetScale(1000));
    assert_eq!(studio.app.scale(), 1.5, "a size that is not offered is not taken");
}

#[test]
fn f1_makes_the_help_area_bigger_then_hides_it_then_shows_it_again() {
    let mut studio = Studio::new();
    assert_eq!(studio.app.settings().help, HelpSize::Strip, "one line, as it starts");
    studio.keys(&["F1"]);
    assert_eq!(studio.app.settings().help, HelpSize::Panel);
    studio.keys(&["F1"]);
    assert_eq!(studio.app.settings().help, HelpSize::Hidden);
    assert_eq!(studio.app.status, "The help area is hidden. F1 shows it again");
    studio.keys(&["F1"]);
    assert_eq!(studio.app.settings().help, HelpSize::Strip);
}

#[test]
fn f11_gives_the_editor_the_whole_window_until_it_is_pressed_again() {
    let mut studio = Studio::new();
    studio.keys(&["F11"]);
    assert!(studio.app.view.full_screen);
    studio.keys(&["F3"]);
    studio.start_empty();
    assert!(studio.app.view.full_screen, "it stays on in another workspace and another project");
    studio.keys(&["F11"]);
    assert!(!studio.app.view.full_screen);
}

fn names(studio: &Studio, words: &str) -> Vec<String> {
    studio.app.search(words).into_iter().map(|found| found.name).collect()
}

#[test]
fn the_command_search_finds_what_can_be_done_by_the_words_of_its_name_or_its_help() {
    let studio = Studio::new();
    assert_eq!(names(&studio, "tap tempo"), ["Tap tempo"]);
    assert_eq!(names(&studio, "TEMPO tap"), ["Tap tempo"], "in any order, in capitals or not");
    assert_eq!(names(&studio, "click every beat"), ["Metronome"], "by what it does");
    assert!(names(&studio, "no such thing at all").is_empty());
    assert_eq!(names(&studio, "").len(), studio.app.searchable(), "with nothing typed, everything");

    let found = &studio.app.search("tap tempo")[0];
    assert_eq!((found.key.as_str(), found.place, found.here), ("Ctrl+T", "Anywhere", true));
}

#[test]
fn the_search_shows_the_key_the_user_gave_a_command() {
    let mut studio = Studio::new();
    set_key(&mut studio, "play.tap", "Ctrl+Y");
    assert_eq!(studio.app.search("tap tempo")[0].key, "Ctrl+Y");
}

#[test]
fn what_works_where_the_user_is_comes_first_and_the_rest_says_where_it_works() {
    let mut studio = Studio::new();
    let found = studio.app.search("delete");
    let listed: Vec<(&str, bool)> = found.iter().map(|f| (f.place, f.here)).collect();
    let elsewhere = ["Controller editor", "Song editor", "Sample editor", "Pattern editor"].map(|place| (place, false));
    assert_eq!(listed, [vec![("Module editor", true)], elsewhere.to_vec()].concat());

    let of_the_song = found.into_iter().find(|f| f.place == "Song editor").unwrap();
    studio.run(Action::ShowSearch(true));
    studio.app.run_found(of_the_song);
    assert_eq!(studio.app.status, "Delete works in the song editor");
    assert!(!studio.app.view.searching, "and the search is shut");
}

#[test]
fn what_is_found_is_run_and_the_search_shuts() {
    let mut studio = Studio::new();
    studio.keys(&["Ctrl+K"]);
    assert!(studio.app.view.searching);
    let metronome = studio.app.search("metronome").remove(0);
    studio.app.run_found(metronome);
    assert!(studio.app.metronome() && !studio.app.view.searching);
}

#[test]
fn a_module_of_any_kind_is_added_from_the_search_in_the_module_editor() {
    let mut studio = Studio::new();
    assert_eq!(names(&studio, "add simple synth"), ["Add module: Simple synth"]);
    assert_eq!(names(&studio, "add arp"), ["Add module: Arpeggiator"]);
    // The output of a group is made with its group, and is not added by hand.
    assert!(names(&studio, "add module group out").is_empty());
    let synth = studio.app.search("add simple synth").remove(0);
    assert!(synth.here);
    studio.app.run_found(synth);
    assert_eq!(studio.app.doc().modules.last().unwrap().kind, "noot.synth");

    studio.run(Action::ShowTab(Tab::Pattern));
    assert!(!studio.app.search("add simple synth")[0].here, "not from the pattern editor");
}

#[test]
fn shift_f1_opens_the_help_page_of_the_selected_module() {
    let mut studio = Studio::new();
    studio.run(Action::Select(Selected::Nothing));
    studio.keys(&["Shift+F1"]);
    assert_eq!(studio.app.status, "Select a module to see its help page");
    assert!(studio.app.help_page().is_none());

    let filter = studio.add("noot.filter");
    studio.run(Action::Select(Selected::Module(filter)));
    studio.keys(&["Shift+F1"]);
    let page = studio.app.help_page().unwrap();
    assert_eq!(page.name, "Filter");
    assert_eq!(page.about, "Takes part of the sound away: the high end, the low end, or all but a band.");

    let listed: Vec<(&str, &str)> = page.settings.iter().map(|s| (s.name.as_str(), s.range.as_str())).collect();
    assert_eq!(
        listed,
        [("type", "low pass, band pass, high pass"), ("cutoff", "20 Hz to 20.00 kHz"), ("resonance", "0 % to 100 %")]
    );
    assert_eq!(page.settings[1].does, "Where the filter works.");

    studio.run(Action::ShowHelpPage(None));
    assert!(studio.app.help_page().is_none(), "and it is shut again");
}

#[test]
fn the_help_page_of_every_kind_of_module_is_found_by_the_search() {
    let mut studio = Studio::new();
    assert_eq!(names(&studio, "help page reverb"), ["Help page: Reverb"]);
    let found = studio.app.search("help page reverb").remove(0);
    studio.app.run_found(found);
    assert_eq!(studio.app.help_page().unwrap().name, "Reverb");
}
