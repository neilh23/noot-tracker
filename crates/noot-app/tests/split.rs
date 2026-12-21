//! Split and layer: the keys play several modules at once.

mod common;

use common::*;
use noot_app::{Action, NewController, Selected};
use noot_doc::{Id, KeyZone, MidiTarget, Note};

/// Two sines, Low and High, with the keys split between them at C-4: Low is played an octave
/// higher than its keys.
fn split() -> (Studio, [Id; 2]) {
    let mut studio = Studio::new();
    let sines = ["Low", "High"].map(|name| {
        let id = studio.add_wired("noot.sine");
        studio.run(Action::RenameModule { id, name: name.into() });
        id
    });
    studio.run(Action::Select(Selected::Module(sines[0])));
    studio.run(Action::PlaySplit(true));
    studio.run(Action::AddZone(sines[1]));
    let [low, high] = [(0, 59, 12), (60, 127, 0)];
    for (at, (low, high, up)) in [low, high].into_iter().enumerate() {
        studio.run(Action::SetZone { at, zone: KeyZone { plays: sines[at], low, high, up }, done: true });
    }
    studio.settle();
    (studio, sines)
}

/// A key of a MIDI keyboard goes down or up.
fn key(studio: &mut Studio, key: u8, down: bool) {
    studio.live.midi(key, 100, down, 0);
    studio.sound(2048);
    studio.app.tick();
}

/// How loud each module is now.
fn loud(studio: &mut Studio, modules: [Id; 2]) -> [bool; 2] {
    // The meters fall back slowly.
    studio.sound(BEAT);
    (0..60).for_each(|_| drop(studio.sound(256)));
    modules.map(|module| studio.app.meter(module).peak > 0.05)
}

#[test]
fn each_key_plays_the_module_of_its_stretch_and_a_key_in_both_plays_both() {
    let (mut studio, [low, high]) = split();
    assert_eq!(studio.app.keys_play_name().as_deref(), Some("Low + High"));
    key(&mut studio, 48, true);
    assert_eq!(studio.live.held(low), [60], "an octave up");
    assert!(studio.live.held(high).is_empty());
    assert_eq!(loud(&mut studio, [low, high]), [true, false]);
    key(&mut studio, 48, false);
    key(&mut studio, 60, true);
    assert_eq!((studio.live.held(low).len(), studio.live.held(high)), (0, vec![60]));
    key(&mut studio, 60, false);

    // Layers: High has all the keys.
    let zone = KeyZone { plays: high, low: 0, high: 127, up: 0 };
    studio.run(Action::SetZone { at: 1, zone, done: true });
    key(&mut studio, 48, true);
    assert_eq!(loud(&mut studio, [low, high]), [true; 2]);
    // What went down goes up again, though the split has changed meanwhile.
    studio.run(Action::PlaySplit(false));
    key(&mut studio, 48, false);
    assert!(studio.live.held(low).is_empty() && studio.live.held(high).is_empty());
    assert_eq!(loud(&mut studio, [low, high]), [false; 2]);
}

#[test]
fn the_note_keys_of_the_computer_play_the_split_too_and_the_selected_module_without_it() {
    let (mut studio, [low, high]) = split();
    studio.live.key(0, true);
    assert_eq!(studio.live.held(high), [60]);
    studio.live.key(0, false);
    studio.run(Action::PlaySplit(false));
    assert_eq!(studio.app.keys_play_name().as_deref(), Some("Low"));
    studio.live.key(0, true);
    assert_eq!(studio.live.held(low), [60]);
    assert_eq!(studio.app.doc().keyboard.len(), 2, "it is kept, to be switched on again");
}

#[test]
fn what_is_played_on_a_split_is_captured_as_a_pattern_for_each_module() {
    let (mut studio, [low, high]) = split();
    for note in [48, 64] {
        key(&mut studio, note, true);
        studio.sound(BEAT);
        key(&mut studio, note, false);
    }
    studio.run(Action::Capture);
    assert_eq!(studio.app.status, "Captured 1 bar of Low and High: 2 notes");
    let first = |module: Id| {
        let pattern = studio.app.doc().patterns.iter().find(|pattern| pattern.module == module).unwrap();
        pattern.tracks[0].cells.iter().next().map(|(row, cell)| (*row, cell.note)).unwrap()
    };
    assert_eq!(first(low), (0, Note::On(60)));
    assert_eq!(first(high), (4, Note::On(64)));
}

#[test]
fn a_module_that_goes_takes_its_keys_with_it() {
    let (mut studio, [low, high]) = split();
    studio.run(Action::Select(Selected::Module(low)));
    studio.run(Action::DeleteSelected);
    assert_eq!(studio.app.doc().keyboard.iter().map(|zone| zone.plays).collect::<Vec<_>>(), [high]);
    studio.run(Action::Undo);
    assert_eq!(studio.app.doc().keyboard.len(), 2);
}

#[test]
fn a_pedal_changes_what_the_keys_play() {
    let (mut studio, [low, _]) = split();
    studio.run(Action::PlaySplit(false));
    let buttons = [Some(low), None].map(|plays| {
        studio.run(Action::AddController { new: NewController::Play(plays), pos: None });
        let Selected::Controller(id) = studio.app.view.selected else { panic!("no button") };
        id
    });
    for (number, id) in (64..).zip(buttons) {
        studio.run(Action::LearnMidi(MidiTarget::Controller { id, axis: 0 }));
        studio.app.live().control(0, number, 127);
        (0..10).for_each(|_| drop(studio.sound(256)));
        studio.app.live().control(0, number, 0);
        (0..10).for_each(|_| drop(studio.sound(256)));
    }
    let mut press = |number| {
        for value in [127, 0] {
            studio.app.live().control(0, number, value);
            (0..10).for_each(|_| drop(studio.sound(256)));
        }
        (studio.app.keys_play_name().unwrap(), studio.app.keys_are_on(None))
    };
    assert_eq!(press(65), ("Low + High".into(), true));
    assert_eq!(press(64), ("Low".into(), false));
}

#[test]
fn a_project_with_a_split_opens_with_it_on() {
    let (mut studio, _) = split();
    let path = studio.folder.join("split.noot");
    studio.run(Action::SaveAs(path.clone()));
    studio.app.wait();
    studio.start_empty();
    assert!(!studio.app.plays_split());
    studio.run(Action::Open(path));
    studio.app.wait();
    assert!(studio.app.plays_split() && studio.app.doc().keyboard.len() == 2);
}
