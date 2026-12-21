//! Freezing: a recording of a module is played in its place, until it is unfrozen.

mod common;

use common::*;
use noot_app::{Action, Flag, Selected, Tab};
use noot_doc::{Id, LinkKind, Plays};
use noot_modules::sine;

/// A song of 16 beats: a sine that holds a note all the way through, into an echo, which
/// goes to the output. Returns (studio, the sine, the echo).
fn song() -> (Studio, Id, Id) {
    let mut studio = Studio::new();
    let echo = studio.add_wired("noot.delay");
    let sine = studio.add("noot.sine");
    studio.run(Action::AddLink { from: sine, to: echo });
    studio.run(Action::Select(Selected::Module(sine)));
    studio.run(Action::AddPattern(sine));
    studio.run(Action::ShowTab(Tab::Pattern));
    studio.run(Action::EnterNote(0));
    let pattern = studio.app.pattern().unwrap().id;
    studio.run(Action::AddBlock { pattern, start: 0 });
    studio.run(Action::ShowTab(Tab::Modules));
    studio.run(Action::SetSongMode(true));
    (studio, sine, echo)
}

fn freeze(studio: &mut Studio, module: Id) {
    studio.run(Action::Freeze(module));
    studio.app.wait();
    assert!(studio.app.is_frozen(module), "{}", studio.app.status);
}

/// The first two beats of the song, or of the pattern in pattern mode.
fn played(studio: &mut Studio) -> Vec<f32> {
    studio.settle();
    studio.run(Action::Play);
    let sound = (0..2 * BEAT / 1000).flat_map(|_| studio.sound(1000)).collect();
    studio.run(Action::Stop);
    // What rings on is over before the next thing is played.
    (0..100).for_each(|_| _ = studio.sound(4800));
    sound
}

fn furthest_apart(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max)
}

#[test]
fn a_frozen_module_sounds_the_same_in_the_song() {
    let (mut studio, sine, _) = song();
    // Its volume and its pan are not in the recording, so that they can still be changed.
    studio.run(Action::SetModuleVolume { id: sine, volume: -6.0, done: true });
    let before = played(&mut studio);
    assert!(peak(&before) > 0.1);

    freeze(&mut studio, sine);
    assert_eq!(
        studio.app.status, "Sine is frozen: its recording plays in the song until you unfreeze it",
        "it says what it did"
    );
    let file = studio.app.doc().module(sine).unwrap().frozen.clone().unwrap();
    assert!(file.ends_with("recordings/Sine frozen 1.wav"), "{file}");
    let frozen = played(&mut studio);
    assert!(furthest_apart(&before, &frozen) < 1e-4, "{}", furthest_apart(&before, &frozen));

    // It is the recording that plays: the module itself would be heard in pattern mode.
    studio.run(Action::SetSongMode(false));
    assert!(peak(&played(&mut studio)) < 1e-6);
    studio.run(Action::Freeze(sine));
    assert!(!studio.app.is_frozen(sine));
    assert!(peak(&played(&mut studio)) > 0.1);
}

#[test]
fn freezing_the_last_effect_spares_everything_before_it() {
    let (mut studio, sine, echo) = song();
    let before = played(&mut studio);
    assert!(studio.app.meter(sine).peak > 0.0);
    freeze(&mut studio, echo);
    played(&mut studio);
    studio.app.meter(sine);
    let frozen = played(&mut studio);
    assert!(furthest_apart(&before, &frozen) < 1e-4, "{}", furthest_apart(&before, &frozen));
    assert!(studio.app.meter(sine).peak < 1e-6, "the sine does not run");
}

#[test]
fn what_a_frozen_module_plays_cannot_be_changed() {
    let (mut studio, sine, echo) = song();
    let other = studio.add("noot.synth");
    freeze(&mut studio, echo);
    let refused = |studio: &mut Studio, what: &str, action: Action| {
        let before = studio.app.doc().clone();
        studio.run(action);
        assert_eq!(*studio.app.doc(), before, "{what}");
        assert_eq!(studio.app.status, "Delay is frozen, and that would change its sound. Unfreeze it first", "{what}");
    };
    let level = |value| Action::SetParam { module: sine, param: sine::LEVEL, value, done: true };
    refused(&mut studio, "a setting of what goes into it", level(0.2));
    refused(&mut studio, "another module going into it", Action::AddLink { from: other, to: echo });
    refused(&mut studio, "the tempo", Action::SetTempo { tempo: 90.0, done: true });
    studio.run(Action::Select(Selected::Module(sine)));
    studio.run(Action::ShowTab(Tab::Pattern));
    refused(&mut studio, "a note", Action::EnterNote(4));

    // What becomes of its sound after that can be changed, and so can everything else.
    let changes = |studio: &mut Studio, what: &str, action: Action| {
        let before = studio.app.doc().clone();
        studio.run(action);
        assert!(*studio.app.doc() != before && studio.app.is_frozen(echo), "{what}: {}", studio.app.status);
    };
    changes(&mut studio, "its volume", Action::SetModuleVolume { id: echo, volume: -3.0, done: true });
    changes(&mut studio, "its mute", Action::Toggle(echo, Flag::Mute));
    changes(&mut studio, "where it is", Action::MoveModule { id: sine, pos: [9.0, 9.0], done: true });
    changes(&mut studio, "another module", Action::Toggle(other, Flag::Bypass));

    studio.run(Action::Freeze(echo));
    studio.run(level(0.2));
    assert_eq!(studio.app.doc().module(sine).unwrap().params[sine::LEVEL], 0.2, "unfrozen, it can be changed");
}

#[test]
fn freezing_is_one_step_to_undo() {
    let (mut studio, sine, _) = song();
    freeze(&mut studio, sine);
    assert_eq!(studio.app.undo_label(), Some("Freeze Sine"));
    studio.run(Action::Undo);
    assert!(!studio.app.is_frozen(sine));
    studio.run(Action::Redo);
    assert!(studio.app.is_frozen(sine), "the recording is still there");
}

#[test]
fn a_project_opens_with_what_was_frozen_and_plays_the_module_where_the_recording_is_gone() {
    let (mut studio, sine, _) = song();
    let file = studio.folder.join("Tune.noot");
    studio.run(Action::SaveAs(file.clone()));
    studio.app.wait();
    freeze(&mut studio, sine);
    let recording = studio.app.doc().module(sine).unwrap().frozen.clone().unwrap();
    assert_eq!(recording, studio.folder.join("Tune.recordings/Sine frozen 1.wav").to_string_lossy());
    let before = played(&mut studio);
    studio.run(Action::Save);
    studio.app.wait();

    let mut again = Studio::in_folder(studio.folder.clone());
    again.run(Action::Open(file.clone()));
    again.app.wait();
    again.run(Action::SetSongMode(true));
    assert!(again.app.is_frozen(sine), "{}", again.app.status);
    assert!(furthest_apart(&before, &played(&mut again)) < 1e-4);

    std::fs::remove_file(&recording).unwrap();
    let mut without = Studio::in_folder(studio.folder.clone());
    without.run(Action::Open(file));
    without.app.wait();
    assert!(!without.app.is_frozen(sine));
    let said = &without.app.status;
    assert!(said.starts_with("Sine frozen 1.wav was not found: Sine plays itself, not frozen"), "{said}");
    without.run(Action::SetSongMode(true));
    assert!(furthest_apart(&before, &played(&mut without)) < 1e-4);
}

#[test]
fn what_has_no_sound_of_its_own_to_keep_is_not_frozen() {
    let (mut studio, sine, echo) = song();
    let refused = |studio: &mut Studio, module: Id, why: &str| {
        studio.run(Action::Freeze(module));
        studio.app.wait();
        assert_eq!(studio.app.status, why);
        assert!(!studio.app.is_frozen(module));
    };
    let (out, lfo) = (studio.main_out(), studio.add("noot.lfo"));
    let names = [out, lfo].map(|id| studio.app.doc().module(id).unwrap().name.clone());
    for (module, name) in [out, lfo].into_iter().zip(names) {
        let why = format!("{name} cannot be frozen: only a module with one way out for its sound can");
        refused(&mut studio, module, &why);
    }
    let second = studio.add_wired("noot.synth");
    studio.run(Action::SetPlays { module: second, plays: Plays::Part(sine) });
    let name = studio.app.doc().module(second).unwrap().name.clone();
    refused(&mut studio, sine, &format!("Sine cannot be frozen: {name} plays its patterns"));

    let microphone = studio.add("noot.in");
    studio.run(Action::AddLink { from: microphone, to: echo });
    assert!(studio.app.doc().links.iter().any(|l| l.kind == LinkKind::Audio && l.from == microphone));
    refused(&mut studio, echo, "Delay cannot be frozen: it hears the sound card");
}
