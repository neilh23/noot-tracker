//! MIDI learn: a control of MIDI hardware is given something to move, and moves it.

mod common;

use common::*;
use noot_app::{Action, LiveSettings, NewController, Selected, Tab};
use noot_doc::{Id, MidiLink, MidiTarget, ParamRef};
use noot_modules::sine;

/// A sine called Sine, and on the first view of the controller editor, which is shown, a knob
/// for its level over the whole of its range. Returns (studio, the level, the knob).
fn on_stage(studio: &mut Studio) -> (ParamRef, Id) {
    let sine = studio.add_wired("noot.sine");
    studio.run(Action::ShowTab(Tab::Controllers));
    let level = ParamRef { module: sine, param: sine::LEVEL };
    studio.run(Action::AddController { new: NewController::Knob(level), pos: None });
    let Selected::Controller(knob) = studio.app.view.selected else { panic!("no knob: {}", studio.app.status) };
    studio.settle();
    (level, knob)
}

/// The level of the sine, as the project has it.
fn level_in_the_project(studio: &Studio, level: ParamRef) -> f32 {
    studio.app.doc().module(level.module).unwrap().params[level.param]
}

/// Where the knob is shown.
fn shown_at(studio: &Studio, knob: Id) -> f32 {
    let (_, controller) = studio.app.doc().controller(knob).unwrap();
    studio.app.controller_at(controller)[0]
}

/// The hardware moves the controller of this number on its first channel, to a place from 0 to 127.
fn turn(studio: &Studio, number: u8, to: u8) {
    studio.app.live().control(0, number, to);
}

/// A moment goes by, as the screen is drawn and sound is made: long enough for a control
/// that has stopped to count as resting.
fn a_moment(studio: &mut Studio) {
    for _ in 0..10 {
        studio.sound(256);
    }
}

/// Learns the control of this number for a target, as the user does: asks, and moves it.
fn learn(studio: &mut Studio, number: u8, target: MidiTarget) {
    studio.run(Action::LearnMidi(target));
    turn(studio, number, 64);
    a_moment(studio);
}

#[test]
fn the_control_that_is_moved_while_learn_waits_moves_the_controller_from_then_on() {
    let mut studio = Studio::new();
    let (_, knob) = on_stage(&mut studio);
    let target = MidiTarget::Controller { id: knob, axis: 0 };
    studio.run(Action::LearnMidi(target));
    assert_eq!(studio.app.learning(), Some(target));
    assert_eq!(studio.app.status, "Move a control of the MIDI hardware: it will move Sine level");

    turn(&studio, 20, 64);
    studio.sound(256);
    assert_eq!(studio.app.learned(target), Some(&MidiLink { channel: 0, control: 20, target }));
    assert_eq!(studio.app.status, "CC 20 on channel 1 moves Sine level");
    assert_eq!(studio.app.learning(), None, "one control is learned, and learn is over");

    studio.keys(&["Ctrl+Z"]);
    assert_eq!(studio.app.learned(target), None, "it is a step like any other");
}

#[test]
fn a_pad_of_the_hardware_presses_a_button_of_the_launcher() {
    let mut studio = Studio::new();
    let sine = studio.add_wired("noot.sine");
    studio.run(Action::AddPattern(sine));
    studio.run(Action::AddScene);
    let scene = studio.app.doc().launcher.scenes[0].id;
    let new = NewController::Launch { scene, part: Some(sine) };
    studio.run(Action::AddController { new, pos: None });
    let Selected::Controller(button) = studio.app.view.selected else { panic!("no button") };
    studio.settle();
    // The press that is learned does not press the button yet.
    learn(&mut studio, 36, MidiTarget::Controller { id: button, axis: 0 });
    turn(&studio, 36, 0);
    a_moment(&mut studio);
    assert!(!studio.app.launching());

    turn(&studio, 36, 127);
    a_moment(&mut studio);
    assert_eq!(studio.app.lane_now(sine).plays.map(|playing| playing.scene), Some(scene));
    // Let go and pressed again, it stops the lane on the next bar.
    turn(&studio, 36, 0);
    a_moment(&mut studio);
    assert_eq!(studio.app.lane_now(sine).waits, None);
    turn(&studio, 36, 127);
    a_moment(&mut studio);
    assert!(matches!(studio.app.lane_now(sine).waits, Some((None, _))));
}

#[test]
fn a_control_that_was_moved_before_learn_was_asked_for_is_not_learned() {
    let mut studio = Studio::new();
    let (_, knob) = on_stage(&mut studio);
    let target = MidiTarget::Controller { id: knob, axis: 0 };
    turn(&studio, 20, 64);
    studio.run(Action::LearnMidi(target));
    studio.sound(256);
    assert_eq!((studio.app.learned(target), studio.app.learning()), (None, Some(target)), "still waiting");

    studio.run(Action::LearnMidi(target));
    assert_eq!(studio.app.learning(), None, "asked for again, learn stops waiting");
    assert_eq!(studio.app.status, "MIDI learn is off");
}

#[test]
fn a_control_that_was_learned_again_is_the_only_one_that_moves_its_target() {
    let mut studio = Studio::new();
    let (_, knob) = on_stage(&mut studio);
    let target = MidiTarget::Controller { id: knob, axis: 0 };
    learn(&mut studio, 20, target);
    learn(&mut studio, 21, target);
    assert_eq!(studio.app.doc().midi, [MidiLink { channel: 0, control: 21, target }]);
}

#[test]
fn the_hardware_moves_a_controller_at_once_and_the_project_has_it_when_the_control_rests() {
    let mut studio = Studio::new();
    let (level, knob) = on_stage(&mut studio);
    // The value jumps to the control. The tests of `live.rs` have it catch up first.
    studio.run(Action::SetLive(LiveSettings { soft_takeover: false, ..Default::default() }));
    learn(&mut studio, 20, MidiTarget::Controller { id: knob, axis: 0 });
    studio.run(Action::SetParam { module: level.module, param: level.param, value: 0.25, done: true });
    studio.settle();

    turn(&studio, 20, 127);
    studio.sound(256);
    studio.sound(256);
    assert_eq!(shown_at(&studio, knob), 1.0, "the knob is shown where the audio thread has it");
    assert_eq!(level_in_the_project(&studio, level), 0.25, "the project is not told of every step on the way");

    a_moment(&mut studio);
    assert_eq!(level_in_the_project(&studio, level), 1.0, "it is told where the control was left");
    assert_eq!(shown_at(&studio, knob), 1.0);
    studio.keys(&["Ctrl+Z"]);
    assert_eq!(level_in_the_project(&studio, level), 0.25, "and that is a step to undo");
}

#[test]
fn a_control_learned_for_a_setting_of_a_module_moves_it_along_the_whole_travel_of_its_knob() {
    let mut studio = Studio::new();
    let (level, _) = on_stage(&mut studio);
    let target = MidiTarget::Param(level);
    studio.run(Action::LearnMidi(target));
    assert_eq!(studio.app.status, "Move a control of the MIDI hardware: it will move Sine level");
    turn(&studio, 21, 64);
    a_moment(&mut studio);
    assert_eq!(studio.app.learned(target).map(|link| link.control), Some(21));

    turn(&studio, 21, 0);
    a_moment(&mut studio);
    assert_eq!(level_in_the_project(&studio, level), 0.0);
    turn(&studio, 21, 127);
    a_moment(&mut studio);
    assert_eq!(level_in_the_project(&studio, level), 1.0);
}

#[test]
fn a_control_that_is_forgotten_moves_nothing_any_more() {
    let mut studio = Studio::new();
    let (level, knob) = on_stage(&mut studio);
    let target = MidiTarget::Controller { id: knob, axis: 0 };
    learn(&mut studio, 20, target);
    let before = level_in_the_project(&studio, level);

    studio.run(Action::ForgetMidi(target));
    assert_eq!(studio.app.learned(target), None);
    assert_eq!(studio.app.status, "No control of the MIDI hardware moves Sine level any more");
    turn(&studio, 20, 0);
    a_moment(&mut studio);
    assert_eq!(level_in_the_project(&studio, level), before);
}

#[test]
fn l_in_the_controller_editor_learns_a_control_for_the_selected_controller() {
    let mut studio = Studio::new();
    let (_, knob) = on_stage(&mut studio);
    studio.keys(&["L"]);
    assert_eq!(studio.app.learning(), Some(MidiTarget::Controller { id: knob, axis: 0 }));

    studio.run(Action::LearnSelected);
    studio.run(Action::Select(Selected::Nothing));
    studio.keys(&["L"]);
    assert_eq!(studio.app.learning(), None);
    assert_eq!(studio.app.status, "Select a controller, then a control of the MIDI hardware can learn to move it");
}

/// A project with a control learned for the knob and one for the level itself, saved as the
/// setup "Desk".
fn with_a_setup() -> Studio {
    let mut studio = Studio::new();
    let (level, knob) = on_stage(&mut studio);
    learn(&mut studio, 20, MidiTarget::Controller { id: knob, axis: 0 });
    learn(&mut studio, 21, MidiTarget::Param(ParamRef { module: level.module, param: sine::RELEASE }));
    studio.run(Action::SaveSetup("Desk".into()));
    assert_eq!(studio.app.status, "Saved the setup Desk: 2 controls");
    studio
}

#[test]
fn the_learned_controls_are_saved_as_a_setup_and_used_in_another_project_by_the_names_of_what_they_move() {
    let first = with_a_setup();

    // Another session, and a project of its own with a module and a controller of the same names.
    let mut next = Studio::in_folder(first.folder.clone());
    next.add("noot.filter");
    let (level, knob) = on_stage(&mut next);
    next.run(Action::ShowTab(Tab::Settings));
    assert_eq!(next.app.setups(), ["Desk"]);

    next.run(Action::UseSetup("Desk".into()));
    assert_eq!(next.app.status, "Desk: 2 of 2 controls matched by name in this project");
    let release = MidiTarget::Param(ParamRef { module: level.module, param: sine::RELEASE });
    let learned = [
        MidiLink { channel: 0, control: 20, target: MidiTarget::Controller { id: knob, axis: 0 } },
        MidiLink { channel: 0, control: 21, target: release },
    ];
    assert_eq!(next.app.doc().midi, learned);
    next.keys(&["Ctrl+Z"]);
    assert!(next.app.doc().midi.is_empty(), "using a setup is a step to undo");
}

#[test]
fn a_setup_saved_when_a_setting_had_another_name_still_finds_it() {
    let mut first = Studio::new();
    let gate = first.add("noot.gate");
    let threshold = MidiTarget::Param(ParamRef { module: gate, param: noot_modules::gate::LEVEL });
    learn(&mut first, 22, threshold);
    first.run(Action::SaveSetup("Gates".into()));
    // The threshold of a gate was its "level" once: the setup is written as it was then.
    let file = first.folder.join("config/setups/Gates.nootsetup");
    let saved = std::fs::read_to_string(&file).unwrap();
    assert!(saved.contains("\"threshold\""), "{saved}");
    std::fs::write(&file, saved.replace("\"threshold\"", "\"level\"")).unwrap();

    let mut next = Studio::in_folder(first.folder.clone());
    let gate = next.add("noot.gate");
    next.run(Action::ShowTab(Tab::Settings));
    next.run(Action::UseSetup("Gates".into()));
    assert_eq!(next.app.status, "Gates: 1 of 1 control matched by name in this project");
    let threshold = MidiTarget::Param(ParamRef { module: gate, param: noot_modules::gate::LEVEL });
    assert_eq!(next.app.doc().midi, [MidiLink { channel: 0, control: 22, target: threshold }]);
}

#[test]
fn a_setup_says_how_many_of_its_controls_found_nothing_to_move() {
    let first = with_a_setup();
    let mut next = Studio::in_folder(first.folder.clone());
    next.add_wired("noot.sine");
    next.run(Action::UseSetup("Desk".into()));
    assert_eq!(next.app.status, "Desk: 1 of 2 controls matched by name in this project");
    assert_eq!(next.app.doc().midi.len(), 1, "the release of the sine: there is no view with the knob");
}

#[test]
fn a_setup_needs_a_name_and_a_learned_control_to_save() {
    let mut studio = Studio::new();
    let (_, knob) = on_stage(&mut studio);
    studio.run(Action::SaveSetup("Desk".into()));
    let nothing = "There is nothing to save: no control of MIDI hardware is learned in this project";
    assert_eq!(studio.app.status, nothing);

    learn(&mut studio, 20, MidiTarget::Controller { id: knob, axis: 0 });
    studio.run(Action::SaveSetup("".into()));
    assert_eq!(studio.app.status, "A setup needs a name, with no / in it");
    assert!(studio.app.setups().is_empty());
}

/// How much is heard of a note of the piano a second after its key went up, with the
/// sustain pedal of the keyboard (controller 64) at this place.
fn left_of_a_note_with_the_pedal_at(studio: &mut Studio, place: u8) -> f32 {
    turn(studio, 64, place);
    a_moment(studio);
    studio.live.key(0, true);
    studio.sound(4800);
    studio.live.key(0, false);
    studio.sound(RATE);
    peak(&studio.sound(4800))
}

#[test]
fn the_sustain_pedal_of_a_keyboard_that_has_learned_the_pedal_of_a_piano_holds_its_notes() {
    let mut studio = Studio::new();
    let piano = studio.add_wired("noot.piano");
    let pedal = ParamRef { module: piano, param: noot_modules::piano::PEDAL };
    learn(&mut studio, 64, MidiTarget::Param(pedal));

    let damped = left_of_a_note_with_the_pedal_at(&mut studio, 0);
    assert!(damped < 0.0005, "the pedal is up, and the damper stops the note: {damped}");
    let held = left_of_a_note_with_the_pedal_at(&mut studio, 127);
    assert!(held > 0.005, "the pedal is down, and the note rings on: {held}");
    assert_eq!(studio.app.doc().module(piano).unwrap().params[pedal.param], noot_modules::piano::DOWN);
}
