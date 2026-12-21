//! The panel of an SF2 player, and SoundFont files in the browser, worked with the mouse.
//! The file the tests use is the one `sound_font::tiny` makes.

mod common;
#[path = "../../noot-storage/tests/common/sound_font.rs"]
mod sound_font;

use common::Display;
use egui::{pos2, vec2};
use noot_app::{Action, Purpose, SF2_PLAYER, Selected};
use noot_doc::Id;

/// Lets what is being read from the disk arrive, and draws it.
fn wait(display: &mut Display) {
    display.app.wait();
    display.settle();
}

/// An SF2 player called Keys, selected, with nothing loaded. The folder of samples holds
/// the file `Tiny.sf2`.
fn with_a_player() -> (Display, Id) {
    let mut display = Display::new();
    let samples = display.folder.join("samples");
    std::fs::create_dir_all(&samples).unwrap();
    std::fs::write(samples.join("Tiny.sf2"), sound_font::tiny().bytes()).unwrap();
    let keys = display.add(SF2_PLAYER, [200.0, 200.0]);
    display.run(Action::RenameModule { id: keys, name: "Keys".into() });
    (display, keys)
}

/// The same, with `Tiny.sf2` loaded through the file list, and its instruments listed.
fn playing_tiny() -> (Display, Id) {
    let (mut display, keys) = with_a_player();
    display.run(Action::Browse(Purpose::Sample { module: keys, slot: 0 }));
    display.run(Action::PickerChoose(display.folder.join("samples/Tiny.sf2")));
    wait(&mut display);
    // The instrument has arrived. Now the file is looked through for the list.
    wait(&mut display);
    (display, keys)
}

fn instrument(display: &Display, player: Id) -> String {
    let slot = display.app.doc().module(player).unwrap().samples[0].clone();
    slot.map_or("none".into(), |instrument| instrument.name)
}

fn choose(display: &mut Display, player: Id, instrument: usize) {
    display.run(Action::ChooseInstrument { module: player, instrument });
    wait(display);
}

#[test]
fn the_panel_of_an_sf2_player_with_nothing_loaded_says_what_to_load() {
    let (mut display, keys) = with_a_player();
    assert!(display.shows("INSTRUMENT") && display.shows("none") && !display.shows("SAMPLES"));
    assert!(display.shows("Load a SoundFont file (.sf2) to play one of its instruments"));
    assert!(!display.shows("Clear"), "there is nothing to take out");

    // Load opens the file list, which shows SoundFont files.
    display.click_on("Load");
    let purpose = display.app.picker.as_ref().map(|picker| picker.purpose.clone());
    assert_eq!(purpose, Some(Purpose::Sample { module: keys, slot: 0 }));
    display.run(Action::PickerGo(display.folder.join("samples")));
    assert!(display.shows("Tiny.sf2"));
}

#[test]
fn the_panel_of_an_sf2_player_names_its_instrument_and_lists_those_of_the_file() {
    let (display, _) = playing_tiny();
    assert!(display.shows("From Tiny.sf2"));
    for (number, name) in [("000:001", "Quiet tone"), ("000:002", "Soft and loud"), ("128:000", "Kit")] {
        let (number, name) = (display.find(number), display.find(name));
        assert!(number.x < name.x && (number.y - name.y).abs() < 2.0, "{number} and {name} are on one row");
    }
    // The one that is loaded is named over the list, and is in the list.
    let tones = display.all("Tone");
    let (first, in_list) = (display.find("000:000"), display.find("000:001"));
    assert!(tones.iter().any(|at| (at.y - first.y).abs() < 2.0), "{tones:?}");
    assert!(tones.iter().any(|at| at.y < first.y && at.x > first.x - 40.0), "{tones:?}");
    assert!(first.y < in_list.y, "in the order of bank and number");
}

#[test]
fn a_click_on_an_instrument_in_the_list_chooses_it() {
    let (mut display, keys) = playing_tiny();
    display.click_on("Soft and loud");
    wait(&mut display);
    assert_eq!(instrument(&display, keys), "Soft and loud");
    assert_eq!(display.count("Soft and loud"), 2, "named over the list, and in the list");
    assert!(display.shows("000:000"), "the list is still there");

    display.click_on("Clear");
    assert_eq!(instrument(&display, keys), "none");
    assert!(!display.shows("000:000") && display.shows("none"));
}

#[test]
fn a_list_of_instruments_that_is_longer_than_the_panel_is_scrolled() {
    let (mut display, keys) = with_a_player();
    let mut made = sound_font::tiny();
    made.instruments = (0..200).map(|number| ("Tone", 0, number, vec![vec![(sound_font::LAYER, 0)]])).collect();
    let file = display.folder.join("samples/Many.sf2");
    std::fs::write(&file, made.bytes()).unwrap();
    display.run(Action::LoadSample { module: keys, slot: 0, path: file });
    wait(&mut display);
    wait(&mut display);
    assert!(display.shows("000:000") && !display.shows("000:199"));
    display.scroll(display.find("INSTRUMENT"), 6000.0);
    assert!(display.shows("000:199") && !display.shows("000:000"));
}

#[test]
fn a_soundfont_file_in_the_browser_says_what_it_is_and_what_using_it_does() {
    let (mut display, _) = playing_tiny();
    display.click_on("Browser");
    wait(&mut display);
    // Each kind of thing has a button. They are in two rows, so that all of them are on
    // the panel of the browser.
    let (first, sound_fonts, projects) = (display.find("All"), display.find("SF2"), display.find("Projects"));
    let on_the_panel = |at: egui::Pos2| at.x + 30.0 < noot_ui::browser::WIDTH;
    assert!(on_the_panel(sound_fonts) && on_the_panel(projects), "{sound_fonts} and {projects}");
    assert!(sound_fonts.y > first.y + 20.0, "{first} and then {sound_fonts}");
    display.click_on("SF2");
    display.click_on("Tiny.sf2");
    assert!(display.shows("SoundFont file in samples") && display.shows("Load into an SF2 player"));
}

#[test]
fn a_soundfont_file_dragged_onto_the_floor_gets_an_sf2_player_where_it_is_dropped() {
    let (mut display, keys) = playing_tiny();
    display.click_on("Browser");
    wait(&mut display);
    display.click_on("SF2");
    display.drag(display.find("Tiny.sf2"), pos2(1100.0, 700.0));
    wait(&mut display);
    let Selected::Module(new) = display.app.view.selected else { panic!("the new module is selected") };
    assert_ne!(new, keys);
    assert_eq!(display.app.doc().module(new).unwrap().kind, SF2_PLAYER);
    assert_eq!(instrument(&display, new), "Tone");
}

#[test]
fn a_soundfont_file_dragged_onto_an_sf2_player_or_onto_the_instrument_in_its_panel_goes_into_it() {
    let (mut display, keys) = playing_tiny();
    display.click_on("Browser");
    wait(&mut display);
    display.click_on("SF2");

    choose(&mut display, keys, 3);
    assert_eq!(instrument(&display, keys), "Kit");
    display.drag(display.find("Tiny.sf2"), display.find("INSTRUMENT") + vec2(40.0, 30.0));
    wait(&mut display);
    assert_eq!(instrument(&display, keys), "Tone", "dropped on the row of the instrument");

    choose(&mut display, keys, 3);
    display.run(Action::Select(Selected::Nothing));
    display.drag(display.find("Tiny.sf2"), display.find("Keys") + vec2(20.0, 40.0));
    wait(&mut display);
    assert_eq!(instrument(&display, keys), "Tone", "dropped on its box on the floor");
    assert_eq!(display.app.doc().modules.len(), 2, "no module was added");
}
