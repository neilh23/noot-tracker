//! The controller editor: settings are tagged for it, and the controllers on its views play them.

mod common;

use common::*;
use noot_app::{Action, NewController, Selected, Tab};
use noot_doc::{ControllerKind, Corners, Curve, Id, ParamRef, Position, Way};
use noot_modules::{filter, sine};

/// A sine and a filter. Returns (studio, the level of the sine, the cutoff of the filter,
/// the resonance of the filter).
fn with_two_modules() -> (Studio, ParamRef, ParamRef, ParamRef) {
    let mut studio = Studio::new();
    let (sine, filter) = (studio.add_wired("noot.sine"), studio.add_wired("noot.filter"));
    let level = ParamRef { module: sine, param: sine::LEVEL };
    let of_filter = |param| ParamRef { module: filter, param };
    (studio, level, of_filter(filter::CUTOFF), of_filter(filter::RESONANCE))
}

/// Puts a controller on the view that is shown, and returns it.
fn add(studio: &mut Studio, new: NewController) -> Id {
    studio.run(Action::AddController { new, pos: None });
    match studio.app.view.selected {
        Selected::Controller(id) => id,
        _ => panic!("no controller was added: {}", studio.app.status),
    }
}

/// Changes what a controller does.
fn set(studio: &mut Studio, id: Id, kind: ControllerKind) {
    studio.run(Action::SetController { id, kind, done: true });
}

/// Moves a controller to a place, as a player does.
fn play(studio: &mut Studio, id: Id, across: f32, down: f32) {
    studio.run(Action::PlayController { id, at: [across, down], done: true });
}

/// What a setting is set to in the project.
fn value(studio: &Studio, of: ParamRef) -> f32 {
    studio.app.doc().module(of.module).unwrap().params[of.param]
}

fn kind(studio: &Studio, id: Id) -> ControllerKind {
    studio.app.doc().controller(id).unwrap().1.kind.clone()
}

fn way(target: ParamRef, from: f32, to: f32) -> Way {
    Way { target, from, to, curve: Curve::Linear }
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-4
}

#[test]
fn a_setting_is_tagged_for_the_controller_editor_and_the_tag_is_taken_off_again() {
    let (mut studio, level, ..) = with_two_modules();
    let tag = |on| Action::TagParam { module: level.module, param: level.param, on };
    studio.run(tag(true));
    assert_eq!(studio.app.doc().tagged, [level]);
    assert_eq!(studio.app.undo_label(), Some("Tag Sine level for the controller editor"));

    studio.run(tag(true));
    assert_eq!(studio.app.doc().tagged, [level], "it has one tag, however often it is tagged");

    studio.run(tag(false));
    assert_eq!(studio.app.doc().tagged, []);
    assert_eq!(studio.app.undo_label(), Some("Take the tag off Sine level"));
}

#[test]
fn the_first_controller_makes_the_first_view_and_a_new_knob_goes_over_the_whole_range_of_its_setting() {
    let (mut studio, _, cutoff, _) = with_two_modules();
    assert!(studio.app.desk().is_none(), "a project starts with no views");
    add(&mut studio, NewController::Knob(cutoff));
    let desk = studio.app.desk().unwrap();
    assert_eq!((desk.name.as_str(), desk.controllers.len()), ("View 1", 1));
    let knob = &desk.controllers[0];
    assert_eq!((knob.name.as_str(), knob.pos, knob.size), ("Filter cutoff", [20.0, 20.0], [112.0, 161.0]));
    assert_eq!(knob.kind, ControllerKind::Knob(way(cutoff, 20.0, 20_000.0)));
    assert_eq!(studio.app.undo_label(), Some("Add the controller Filter cutoff"));

    let label = add(&mut studio, NewController::Label);
    assert_eq!(studio.app.doc().controller(label).unwrap().1.pos, [20.0, 201.0], "below what is there already");
    studio.run(Action::AddController { new: NewController::Label, pos: Some([400.0, 60.0]) });
    assert_eq!(studio.app.desk().unwrap().controllers[2].pos, [400.0, 60.0], "or where it is put");
}

#[test]
fn a_knob_moves_its_setting_along_the_travel_of_the_knob_of_the_setting() {
    let (mut studio, _, cutoff, _) = with_two_modules();
    let knob = add(&mut studio, NewController::Knob(cutoff));
    play(&mut studio, knob, 0.5, 0.0);
    let hz = value(&studio, cutoff);
    assert!((hz - 632.5).abs() < 0.5, "half way from 20 Hz to 20 kHz by ratio, as the knob of the filter goes: {hz}");
    assert_eq!(studio.app.status, "Filter cutoff: 632 Hz");
    assert_eq!(studio.app.undo_label(), Some("Set Filter cutoff"));

    play(&mut studio, knob, 3.0, 0.0);
    assert_eq!(value(&studio, cutoff), 20_000.0, "the end of its travel is as far as it goes");
}

#[test]
fn all_of_a_drag_of_a_controller_is_one_step_to_undo() {
    let (mut studio, level, ..) = with_two_modules();
    let knob = add(&mut studio, NewController::Knob(level));
    for (at, done) in [(0.2, false), (0.6, false), (0.9, true)] {
        studio.run(Action::PlayController { id: knob, at: [at, 0.0], done });
    }
    assert_eq!(value(&studio, level), 0.9);
    studio.keys(&["Ctrl+Z"]);
    assert_eq!(value(&studio, level), 0.5, "back where it was before the drag");
}

#[test]
fn a_knob_with_a_range_and_a_curve_of_its_own_keeps_its_setting_to_them() {
    let (mut studio, level, ..) = with_two_modules();
    let knob = add(&mut studio, NewController::Knob(level));
    let slow_to_start = Way { curve: Curve::Exp, ..way(level, 0.2, 0.8) };
    set(&mut studio, knob, ControllerKind::Knob(slow_to_start));
    assert_eq!(studio.app.undo_label(), Some("Change the controller Sine level"));

    play(&mut studio, knob, 0.0, 0.0);
    assert!(close(value(&studio, level), 0.2));
    play(&mut studio, knob, 1.0, 0.0);
    assert!(close(value(&studio, level), 0.8));
    play(&mut studio, knob, 0.5, 0.0);
    assert!(close(value(&studio, level), 0.35), "a quarter of the way up: the curve is slow to start");
}

#[test]
fn a_knob_stands_where_its_setting_is_whoever_set_it() {
    let (mut studio, level, ..) = with_two_modules();
    let knob = add(&mut studio, NewController::Knob(level));
    let stands = |studio: &Studio| studio.app.controller_at(studio.app.doc().controller(knob).unwrap().1)[0];
    assert!(close(stands(&studio), 0.5), "a new sine is at half level");

    studio.run(Action::SetParam { module: level.module, param: level.param, value: 0.75, done: true });
    assert!(close(stands(&studio), 0.75), "the knob of the module was turned, and this one went with it");

    set(&mut studio, knob, ControllerKind::Slider(way(level, 0.5, 1.0)));
    assert!(close(stands(&studio), 0.5), "half way along a way from 0.5 to 1");
    studio.run(Action::SetParam { module: level.module, param: level.param, value: 0.1, done: true });
    assert_eq!(stands(&studio), 0.0, "a setting outside the way leaves it at the end");
}

#[test]
fn a_button_puts_its_setting_at_one_value_while_it_is_on_and_at_another_while_it_is_off() {
    let (mut studio, level, ..) = with_two_modules();
    let button = add(&mut studio, NewController::Knob(level));
    set(&mut studio, button, ControllerKind::Button { way: way(level, 0.1, 0.9), toggle: false });
    play(&mut studio, button, 1.0, 0.0);
    assert!(close(value(&studio, level), 0.9));
    assert_eq!(studio.app.controller_at(studio.app.doc().controller(button).unwrap().1)[0], 1.0, "it is on");
    play(&mut studio, button, 0.0, 0.0);
    assert!(close(value(&studio, level), 0.1));
}

#[test]
fn a_cross_fader_brings_one_setting_up_as_it_takes_the_other_down() {
    let (mut studio, level, _, resonance) = with_two_modules();
    let fader = add(&mut studio, NewController::CrossFader);
    assert_eq!(kind(&studio, fader), ControllerKind::CrossFader { ends: [None, None], at: 0.5 });
    let ends = [Some(way(level, 0.0, 1.0)), Some(way(resonance, 0.0, 0.5))];
    set(&mut studio, fader, ControllerKind::CrossFader { ends, at: 0.5 });

    play(&mut studio, fader, 0.0, 0.0);
    assert_eq!(
        (value(&studio, level), value(&studio, resonance)),
        (1.0, 0.0),
        "at the left, the first is all the way up"
    );
    play(&mut studio, fader, 1.0, 0.0);
    assert_eq!((value(&studio, level), value(&studio, resonance)), (0.0, 0.5), "and at the right, the second");
    play(&mut studio, fader, 0.25, 0.0);
    assert!(close(value(&studio, level), 0.75) && close(value(&studio, resonance), 0.125));
    assert_eq!(kind(&studio, fader), ControllerKind::CrossFader { ends, at: 0.25 }, "it keeps where it stands");
    assert_eq!(studio.app.undo_label(), Some("Set Cross-fader"));
}

#[test]
fn a_viewport_blends_its_settings_between_the_values_they_have_at_its_four_corners() {
    let (mut studio, level, _, resonance) = with_two_modules();
    let pad = add(&mut studio, NewController::Viewport);
    // The level is up at the top and down at the bottom. The resonance goes up from left to right.
    let sets = vec![
        Corners { target: level, values: [1.0, 1.0, 0.0, 0.0] },
        Corners { target: resonance, values: [0.0, 1.0, 0.0, 1.0] },
    ];
    set(&mut studio, pad, ControllerKind::Viewport { sets: sets.clone(), curves: [Curve::Linear; 2], at: [0.5; 2] });
    let both = |studio: &Studio| (value(studio, level), value(studio, resonance));

    play(&mut studio, pad, 0.0, 0.0);
    assert_eq!(both(&studio), (1.0, 0.0), "the top left corner");
    play(&mut studio, pad, 1.0, 1.0);
    assert_eq!(both(&studio), (0.0, 1.0), "the bottom right corner");
    play(&mut studio, pad, 0.5, 0.25);
    assert!(close(both(&studio).0, 0.75) && close(both(&studio).1, 0.5), "{:?}", both(&studio));

    // Each way across the box has a curve of its own.
    set(&mut studio, pad, ControllerKind::Viewport { sets, curves: [Curve::Linear, Curve::Exp], at: [0.5; 2] });
    play(&mut studio, pad, 0.5, 0.5);
    assert!(close(both(&studio).0, 0.75), "half way down counts as a quarter: {:?}", both(&studio));
}

#[test]
fn a_switch_sets_what_the_position_it_is_put_in_names_and_leaves_the_rest_alone() {
    let (mut studio, level, _, resonance) = with_two_modules();
    let switch = add(&mut studio, NewController::Switch);
    let positions = vec![
        Position { name: "Verse".into(), sets: vec![(level, 0.3)] },
        Position { name: "Chorus".into(), sets: vec![(level, 0.9), (resonance, 0.6)] },
    ];
    set(&mut studio, switch, ControllerKind::Switch { positions: positions.clone(), at: 0 });

    play(&mut studio, switch, 1.0, 0.0);
    assert_eq!((value(&studio, level), value(&studio, resonance)), (0.9, 0.6));
    assert_eq!(studio.app.status, "Switch: Chorus");
    assert_eq!(kind(&studio, switch), ControllerKind::Switch { positions, at: 1 });

    play(&mut studio, switch, 0.0, 0.0);
    assert_eq!(
        (value(&studio, level), value(&studio, resonance)),
        (0.3, 0.6),
        "Verse says nothing about the resonance"
    );
}

#[test]
fn a_controller_is_moved_resized_renamed_and_deleted() {
    let (mut studio, level, ..) = with_two_modules();
    let knob = add(&mut studio, NewController::Knob(level));
    let now = |studio: &Studio| {
        let controller = studio.app.doc().controller(knob).unwrap().1;
        (controller.name.clone(), controller.pos, controller.size)
    };
    studio.run(Action::MoveController { id: knob, pos: [-40.0, 60.0], done: true });
    studio.run(Action::ResizeController { id: knob, size: [10.0, 200.0], done: true });
    studio.run(Action::RenameController { id: knob, name: "Loud".into() });
    assert_eq!(
        now(&studio),
        ("Loud".into(), [0.0, 60.0], [40.0, 200.0]),
        "it stays on the desk, and big enough to see"
    );
    assert_eq!(studio.app.undo_label(), Some("Rename the controller Sine level to Loud"));

    studio.run(Action::DeleteSelected);
    assert!(studio.app.desk().unwrap().controllers.is_empty());
    assert_eq!(studio.app.undo_label(), Some("Delete the controller Loud"));
    assert_eq!(studio.app.view.selected, Selected::Nothing);
}

#[test]
fn views_are_added_shown_renamed_and_deleted_with_what_is_on_them() {
    let (mut studio, level, ..) = with_two_modules();
    add(&mut studio, NewController::Knob(level));
    let first = studio.app.desk().unwrap().id;
    studio.run(Action::AddDesk);
    let second = studio.app.desk().unwrap().id;
    assert_eq!(studio.app.desk().unwrap().name, "View 2", "the new view is the one that is shown");
    add(&mut studio, NewController::Label);
    assert_eq!(studio.app.doc().desk(second).unwrap().controllers.len(), 1, "a new controller goes on the view shown");

    studio.run(Action::ShowDesk(first));
    assert_eq!(studio.app.desk().unwrap().id, first);
    assert_eq!(studio.app.view.selected, Selected::Nothing, "the label that was selected is not on this view");

    studio.run(Action::RenameDesk { id: first, name: "Mix".into() });
    assert_eq!(studio.app.desk().unwrap().name, "Mix");
    studio.run(Action::DeleteDesk(first));
    assert_eq!(studio.app.undo_label(), Some("Delete the view Mix"));
    assert_eq!(studio.app.desk().unwrap().id, second, "the view that is left is shown");

    studio.keys(&["Ctrl+Z"]);
    assert_eq!(studio.app.doc().desk(first).unwrap().controllers.len(), 1, "it comes back with its knob");
}

#[test]
fn deleting_a_module_takes_its_tags_and_its_controllers_with_it() {
    let (mut studio, level, cutoff, _) = with_two_modules();
    studio.run(Action::TagParam { module: level.module, param: level.param, on: true });
    studio.run(Action::TagParam { module: cutoff.module, param: cutoff.param, on: true });
    add(&mut studio, NewController::Knob(level));
    add(&mut studio, NewController::Knob(cutoff));
    add(&mut studio, NewController::Meter(level.module));

    studio.run(Action::Select(Selected::Module(level.module)));
    studio.run(Action::DeleteSelected);
    assert_eq!(studio.app.doc().tagged, [cutoff]);
    let left: Vec<&str> = studio.app.desk().unwrap().controllers.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(left, ["Filter cutoff"], "the knob and the meter of the sine are gone");
}

#[test]
fn what_a_controller_sets_is_what_is_heard() {
    let (mut studio, level, ..) = with_two_modules();
    let knob = add(&mut studio, NewController::Knob(level));
    // The note keys play the sine.
    studio.run(Action::Select(Selected::Module(level.module)));
    studio.settle();
    studio.live.key(9, true);
    studio.sound(BEAT);
    let before = peak(&studio.sound(BEAT));
    play(&mut studio, knob, 0.0, 0.0);
    studio.sound(BEAT);
    let after = peak(&studio.sound(BEAT));
    assert!(before > 0.1 && after < 0.001, "the level went from {before} to {after}");
}

/// A knob for the level of the sine and a cross-fader with that level at its left end, and
/// a scene that was stored with the knob at 25 %. Returns (studio, level, knob, fader, scene).
fn with_a_scene() -> (Studio, ParamRef, Id, Id, Id) {
    let (mut studio, level, cutoff, _) = with_two_modules();
    let knob = add(&mut studio, NewController::Knob(level));
    let fader = add(&mut studio, NewController::CrossFader);
    set(&mut studio, fader, ControllerKind::CrossFader { ends: [None, Some(way(cutoff, 100.0, 1000.0))], at: 0.0 });
    play(&mut studio, knob, 0.25, 0.0);
    let scene = add(&mut studio, NewController::Scene);
    (studio, level, knob, fader, scene)
}

/// Gives a scene a time to fade in.
fn fade(studio: &mut Studio, scene: Id, seconds: f32) {
    let ControllerKind::Scene { places, .. } = kind(studio, scene) else { panic!("not a scene") };
    set(studio, scene, ControllerKind::Scene { places, fade: seconds });
}

#[test]
fn a_new_scene_keeps_where_the_controllers_of_its_view_stand() {
    let (mut studio, _, knob, fader, scene) = with_a_scene();
    let ControllerKind::Scene { places, fade } = kind(&studio, scene) else { panic!("not a scene") };
    assert_eq!((places, fade), (vec![(knob, [0.25, 0.0]), (fader, [0.0, 0.0])], 0.0));
    assert_eq!(studio.app.doc().controller(scene).unwrap().1.name, "Scene 1");

    let second = add(&mut studio, NewController::Scene);
    assert_eq!(studio.app.doc().controller(second).unwrap().1.name, "Scene 2");
    let ControllerKind::Scene { places, .. } = kind(&studio, second) else { panic!("not a scene") };
    assert_eq!(places.len(), 2, "a scene has no place for a scene");
}

#[test]
fn a_scene_takes_the_controllers_back_to_where_they_stood_as_one_step() {
    let (mut studio, level, knob, fader, scene) = with_a_scene();
    play(&mut studio, knob, 0.9, 0.0);
    play(&mut studio, fader, 1.0, 0.0);
    play(&mut studio, scene, 1.0, 0.0);
    assert_eq!(value(&studio, level), 0.25);
    assert_eq!(kind(&studio, fader).place(), Some([0.0, 0.0]));
    assert_eq!(studio.app.undo_label(), Some("Go to the scene Scene 1"));

    studio.keys(&["Ctrl+Z"]);
    assert_eq!((value(&studio, level), kind(&studio, fader).place()), (0.9, Some([1.0, 0.0])));
}

#[test]
fn a_scene_is_stored_again_with_where_the_controllers_stand_now() {
    let (mut studio, level, knob, _, scene) = with_a_scene();
    play(&mut studio, knob, 0.6, 0.0);
    studio.run(Action::StoreScene(scene));
    assert_eq!(studio.app.undo_label(), Some("Store the scene Scene 1"));
    assert_eq!(studio.app.status, "The scene Scene 1 has where 2 controllers stand now");

    play(&mut studio, knob, 0.1, 0.0);
    play(&mut studio, scene, 1.0, 0.0);
    assert!(close(value(&studio, level), 0.6));
}

#[test]
fn a_scene_with_a_fade_is_gone_to_on_the_audio_thread_and_the_project_follows_when_it_gets_there() {
    let (mut studio, level, knob, _, scene) = with_a_scene();
    fade(&mut studio, scene, 0.1);
    play(&mut studio, knob, 0.75, 0.0);
    studio.settle();

    play(&mut studio, scene, 1.0, 0.0);
    assert_eq!(studio.app.status, "Going to the scene Scene 1 in 0.1 s");
    assert_eq!(value(&studio, level), 0.75, "nothing has moved yet");

    // Half of the tenth of a second later.
    studio.sound(RATE / 20);
    studio.app.tick();
    assert!(studio.app.controllers_moving());
    let [at, _] = studio.app.controller_at(&studio.app.doc().controller(knob).unwrap().1.clone());
    assert!((at - 0.5).abs() < 0.02, "half of the way from 75 % back to 25 %: {at}");
    assert_eq!(
        studio.app.shown(level),
        format!("{:.0} %", at * 100.0),
        "the screen says where the audio thread has it"
    );
    assert_eq!(value(&studio, level), 0.75, "the project is not written to on the way");

    studio.sound(RATE / 10);
    studio.app.tick();
    assert!(!studio.app.controllers_moving());
    assert_eq!(value(&studio, level), 0.25);
    assert_eq!(studio.app.undo_label(), Some("Go to the scene Scene 1"));

    studio.keys(&["Ctrl+Z"]);
    assert_eq!(value(&studio, level), 0.75, "the whole way there is one step");
}

#[test]
fn a_controller_the_user_takes_hold_of_while_a_scene_fades_stays_with_the_user() {
    let (mut studio, level, knob, fader, scene) = with_a_scene();
    fade(&mut studio, scene, 0.1);
    play(&mut studio, knob, 0.75, 0.0);
    play(&mut studio, fader, 1.0, 0.0);
    studio.settle();
    play(&mut studio, scene, 1.0, 0.0);
    studio.sound(RATE / 20);
    studio.app.tick();

    play(&mut studio, knob, 0.9, 0.0);
    studio.sound(RATE / 10);
    studio.app.tick();
    assert_eq!(value(&studio, level), 0.9, "the knob is where the user put it");
    assert_eq!(kind(&studio, fader).place(), Some([0.0, 0.0]), "and the fader went on to where the scene has it");
}

#[test]
fn performance_mode_shows_the_controllers_to_play_and_goes_back() {
    let (mut studio, ..) = with_a_scene();
    studio.run(Action::ShowTab(Tab::Modules));
    studio.run(Action::ToggleLayout);
    studio.keys(&["F12"]);
    let view = &studio.app.view;
    assert_eq!((view.performing, view.tab, view.layout), (true, Tab::Controllers, false));
    assert_eq!(studio.app.status, "Performance mode: Esc goes back");

    studio.keys(&["F12"]);
    assert!(!studio.app.view.performing);
}
