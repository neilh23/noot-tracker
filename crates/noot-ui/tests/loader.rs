//! The sample loader on the screen, worked with the mouse and the keys.

mod common;
#[path = "../../noot-storage/tests/common/tracker.rs"]
mod tracker_files;

use common::Display;
use egui::{Event, Key, Modifiers, Pos2};
use noot_app::{Action, Purpose};
use noot_doc::Id;
use std::path::PathBuf;
use tracker_files::Given;

/// Writes a wav file of a tenth of a second at a steady level.
fn wav(path: &std::path::Path, level: f32) {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 48_000,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let mut wav = hound::WavWriter::create(path, spec).unwrap();
    (0..4800).for_each(|_| wav.write_sample(level).unwrap());
    wav.finalize().unwrap();
}

/// A Sample player called Kit, and the loader open for its first slot in a folder `samples`
/// with `Kick.wav`, `Snare.wav` and a folder `toms` with `Tom.wav`.
fn loading() -> (Display, Id, PathBuf) {
    let mut display = Display::new();
    let samples = display.folder.join("samples");
    std::fs::create_dir_all(samples.join("toms")).unwrap();
    for (name, level) in [("Kick.wav", 0.5), ("Snare.wav", 0.25), ("toms/Tom.wav", 0.125)] {
        wav(&samples.join(name), level);
    }
    let kit = display.add("noot.sampler", [200.0, 200.0]);
    display.run(Action::RenameModule { id: kit, name: "Kit".into() });
    display.run(Action::Browse(Purpose::Sample { module: kit, slot: 2 }));
    display.run(Action::PickerGo(samples.clone()));
    display.settle();
    (display, kit, samples)
}

/// Lets what is being read from the disk arrive, and draws it.
fn wait(display: &mut Display) {
    display.app.wait();
    display.settle();
}

fn in_slot(display: &Display, module: Id, slot: usize) -> Option<String> {
    display.app.doc().module(module).unwrap().samples[slot].as_ref().map(|sample| sample.name.clone())
}

/// The button "Load" of the loader. The panel of the Sample player behind it has buttons of
/// that name too.
fn load_button(display: &Display) -> Pos2 {
    let foot = display.find("Cancel").y;
    display.all("Load").into_iter().find(|at| (at.y - foot).abs() < 10.0).expect("the loader is open")
}

fn key(display: &mut Display, key: Key, pressed: bool) {
    let event = Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE };
    display.frame(vec![event], Modifiers::NONE);
    display.settle();
}

#[test]
fn the_loader_shows_the_folder_with_the_places_beside_it() {
    let (display, _, samples) = loading();
    for text in ["Load a sample into slot 3 of Kit", "Up", "Bookmark", "BOOKMARKS", "PLACES", "Home"] {
        assert!(display.shows(text), "{text}");
    }
    assert!(display.shows(&samples.display().to_string()), "the folder that is shown");
    assert!(display.shows("toms/") && display.shows("Kick.wav") && display.shows("Snare.wav"));
    assert!(display.find("toms/").y < display.find("Kick.wav").y, "folders come first");
    assert!(display.shows("Click a file to choose it. Double-click to load it."));
    assert!(!display.shows("LOADED LATELY"), "nothing was loaded yet, so there is no heading for it");
}

#[test]
fn a_click_chooses_a_file_and_plays_it_and_the_button_load_loads_it() {
    let (mut display, kit, _) = loading();
    display.click_on("Kick.wav");
    wait(&mut display);
    assert!(display.shows("0.100 s   48000 Hz   1 channel") && display.shows("No loop"));
    assert!(display.shows("Stop"), "it plays");
    assert!(display.shows("The note keys play it. Z is its own pitch."));
    assert_eq!(in_slot(&display, kit, 2), None, "nothing is loaded by one click");

    display.click_on("Stop");
    assert!(display.shows("Play") && display.app.auditioning().is_none());
    display.click(load_button(&display));
    wait(&mut display);
    assert_eq!(in_slot(&display, kit, 2), Some("Kick.wav".into()));
    assert!(!display.shows("BOOKMARKS"), "the loader is closed");
}

#[test]
fn a_double_click_loads_a_file_and_a_click_opens_a_folder() {
    let (mut display, kit, samples) = loading();
    display.click_on("toms/");
    assert!(display.shows(&samples.join("toms").display().to_string()) && display.shows("Tom.wav"));
    display.double_click(display.find("Tom.wav"));
    wait(&mut display);
    assert_eq!(in_slot(&display, kit, 2), Some("Tom.wav".into()));
    assert!(!display.shows("BOOKMARKS"));
}

#[test]
fn the_loader_is_worked_with_the_keys() {
    let (mut display, kit, samples) = loading();
    display.press(Key::ArrowDown);
    display.press(Key::Enter);
    assert!(display.shows(&samples.join("toms").display().to_string()), "Enter opens the chosen folder");
    display.press(Key::Backspace);
    assert!(display.shows("Kick.wav"), "Backspace goes up one folder");

    display.press(Key::ArrowDown);
    display.press(Key::ArrowDown);
    wait(&mut display);
    assert!(display.shows("0.100 s   48000 Hz   1 channel") && display.shows("Stop"), "a file that is reached plays");
    display.press(Key::Space);
    assert!(display.shows("Play") && display.app.auditioning().is_none(), "Space stops it");
    display.press(Key::Space);
    assert!(display.app.auditioning().is_some(), "and plays it");

    display.press(Key::Enter);
    wait(&mut display);
    assert_eq!(in_slot(&display, kit, 2), Some("Kick.wav".into()), "Enter loads the chosen file");
}

#[test]
fn after_a_click_on_a_file_space_stops_it_and_enter_loads_it() {
    let (mut display, kit, _) = loading();
    display.click_on("Kick.wav");
    wait(&mut display);
    assert!(display.app.auditioning().is_some(), "the click plays the file");
    // The click does not give the row the keyboard: Space is not one more click on it.
    display.press(Key::Space);
    assert!(display.app.auditioning().is_none(), "Space stops it");
    display.press(Key::Space);
    assert!(display.app.auditioning().is_some(), "and plays it");

    display.press(Key::Enter);
    wait(&mut display);
    assert_eq!(in_slot(&display, kit, 2), Some("Kick.wav".into()));
    assert!(display.app.picker.is_none(), "the loader closes when the file is loaded");
}

#[test]
fn esc_closes_the_loader_and_loads_nothing() {
    let (mut display, kit, _) = loading();
    display.click_on("Kick.wav");
    wait(&mut display);
    display.press(Key::Escape);
    assert!(!display.shows("BOOKMARKS") && display.app.picker.is_none());
    assert_eq!((in_slot(&display, kit, 2), display.app.auditioning()), (None, None));
}

#[test]
fn a_note_key_plays_the_chosen_sample_and_a_loop_lasts_as_long_as_the_key_is_down() {
    let (mut display, _, samples) = loading();
    let sound: Vec<i16> = (0..4800).map(|frame| (frame % 100) as i16 * 200).collect();
    let tone = Given {
        wide: true,
        rate: 48_000,
        round: Some((960, 3840)),
        back_and_forth: true,
        ..Given::new("tone", &sound)
    };
    std::fs::write(samples.join("tune.xm"), tracker_files::xm_file("Tune", &[("Lead", &[tone])], (0, 0))).unwrap();
    display.run(Action::SetPlayWhenChosen(false));
    display.run(Action::PickerGo(samples.clone()));
    display.settle();
    display.click_on("tune.xm/");
    display.click_on("01 tone");
    wait(&mut display);
    assert!(display.shows("Loop: 0.115 s to 0.459 s, back and forth"), "{:?}", display.containing("Loop"));
    assert!(display.shows("It goes round its loop while the key is down."));
    assert!(display.app.auditioning().is_none(), "\"Play when chosen\" is off");

    key(&mut display, Key::Q, true);
    display.play_on(48_000);
    assert!(display.app.auditioning().is_some(), "after a second it still goes round");
    // Another key that goes up changes nothing.
    key(&mut display, Key::W, false);
    assert!(display.app.auditioning().is_some());
    key(&mut display, Key::Q, false);
    display.play_on(2048);
    assert!(display.app.auditioning().is_none(), "the key is up");
}

#[test]
fn a_folder_is_kept_with_the_button_bookmark_and_reached_from_the_left() {
    let (mut display, _, samples) = loading();
    assert!(display.shows("\"Bookmark\" keeps a folder here."));
    display.click_on("Bookmark");
    assert_eq!(display.app.settings().bookmarks, std::slice::from_ref(&samples));
    assert!(!display.shows("\"Bookmark\" keeps a folder here."));
    assert_eq!(display.count("samples"), 1, "the name of the folder, under BOOKMARKS");

    display.click_on("toms/");
    assert!(!display.shows("Kick.wav"));
    display.click_on("samples");
    assert!(display.shows("Kick.wav"), "a click on the bookmark goes there");
    display.click_on("Bookmark");
    assert_eq!(display.app.settings().bookmarks, [] as [PathBuf; 0], "in a folder that is kept, it lets go");
}

#[test]
fn a_file_that_was_loaded_lately_is_two_clicks_away_from_any_folder() {
    let (mut display, kit, samples) = loading();
    display.run(Action::PickerChoose(samples.join("Snare.wav")));
    wait(&mut display);
    display.run(Action::Browse(Purpose::Sample { module: kit, slot: 0 }));
    display.run(Action::PickerGo(samples.join("toms")));
    display.settle();
    assert!(display.shows("LOADED LATELY") && display.shows("Snare.wav"));
    display.double_click(display.find("Snare.wav"));
    wait(&mut display);
    assert_eq!(in_slot(&display, kit, 0), Some("Snare.wav".into()));
}

#[test]
fn a_file_that_cannot_be_played_says_why_at_the_foot_of_the_loader() {
    let (mut display, _, samples) = loading();
    std::fs::write(samples.join("Broken.wav"), b"no sound in here").unwrap();
    display.run(Action::PickerGo(samples));
    display.settle();
    display.click_on("Broken.wav");
    wait(&mut display);
    let said = display.containing("Broken.wav cannot be played: ");
    assert_eq!(said.len(), 2, "at the foot of the loader, and in the status line behind it: {said:?}");
}

#[test]
fn no_text_of_the_loader_lies_over_other_text_with_long_names_in_it() {
    let (mut display, kit, samples) = loading();
    let long = "A kick with a much longer name than most files in a folder of samples have.wav";
    wav(&samples.join(long), 0.5);
    display.run(Action::RenameModule { id: kit, name: "Kit with a much longer name than most".into() });
    display.run(Action::PickerChoose(samples.join(long)));
    wait(&mut display);
    display.run(Action::Browse(Purpose::Sample { module: kit, slot: 0 }));
    display.run(Action::ToggleBookmark);
    display.click_on("Snare.wav");
    wait(&mut display);
    assert_eq!(display.over_each_other(), Vec::<String>::new());
    // The slot of the panel behind the loader ends the long name before its buttons.
    display.run(Action::ClosePicker);
    display.settle();
    assert_eq!(display.over_each_other(), Vec::<String>::new());
}
