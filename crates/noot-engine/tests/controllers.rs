//! The control map: controllers taken from place to place on the audio thread.
// Tests are not real-time code.
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

mod common;

use common::*;
use noot_doc::{ControllerKind, Curve, Id, KNOB_TOP, MidiLink, MidiTarget, ParamColumn, ParamRef, Position, Way};
use noot_engine::LiveControl;
use noot_module_api::table;

// In a debug build, any allocation inside `assert_no_alloc` aborts the test run.
#[cfg(debug_assertions)]
#[global_allocator]
static ALLOC: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

/// A tenth of a second.
const TENTH: usize = 4800;

/// A steady level of 1 through a gain that is set to 1 and can go from 0 to 2, and a view
/// for controllers. What is heard is the gain. Returns (rig, the gain as a setting, view).
fn a_gain_and_a_view() -> (Rig, ParamRef, Id) {
    let mut rig = Rig::new();
    let (source, gain) = (rig.add_alone(table::<Steady>()), rig.add(table::<Gain>()));
    rig.link(source, gain);
    let view = rig.edit(|e| e.add_desk("View 1"));
    (rig, ParamRef { module: gain, param: 0 }, view)
}

fn controller(rig: &mut Rig, view: Id, kind: ControllerKind) -> Id {
    let id = rig.edit(|e| e.add_controller(view, "Controller", [0.0; 2], [100.0; 2], kind).unwrap());
    rig.settle();
    id
}

/// A knob that takes the gain over the whole of its range.
fn a_knob() -> (Rig, Id, Id) {
    let (mut rig, gain, view) = a_gain_and_a_view();
    let whole = Way { target: gain, from: 0.0, to: 2.0, curve: Curve::Linear };
    let knob = controller(&mut rig, view, ControllerKind::Knob(whole));
    (rig, knob, view)
}

/// The level that is heard after this many more frames.
fn level_after(rig: &mut Rig, frames: usize) -> f32 {
    *rig.run(frames).last().unwrap()
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.03
}

#[test]
fn a_controller_is_taken_to_a_place_on_the_audio_thread_and_sets_its_setting_there() {
    let (mut rig, knob, _) = a_knob();
    assert_eq!(level_after(&mut rig, 256), 1.0, "the gain as the project has it");

    rig.controller.move_controller(knob, [0.25, 0.0], 0);
    assert_eq!(level_after(&mut rig, 256), 0.5, "a quarter of the way from 0 to 2, with no new plan");
    assert_eq!(rig.controller.landed(knob), Some([0.25, 0.0]), "the audio thread says where it took it");
    assert_eq!(rig.controller.landed(knob), None, "and says so once");
}

#[test]
fn a_controller_that_is_given_time_gets_there_evenly_and_says_where_it_is_on_the_way() {
    let (mut rig, knob, _) = a_knob();
    rig.controller.move_controller(knob, [1.0, 0.0], TENTH as u32);
    let half_way = level_after(&mut rig, TENTH / 2);
    assert!(close(half_way, 1.5), "from 1, where the gain was, half of the way to 2: {half_way}");
    let [at, _] = rig.controller.moving(knob).unwrap();
    assert!(close(at, 0.75), "{at}");
    assert_eq!(rig.controller.landed(knob), None, "not there yet");

    assert_eq!(level_after(&mut rig, TENTH / 2 + 256), 2.0);
    assert_eq!((rig.controller.moving(knob), rig.controller.landed(knob)), (None, Some([1.0, 0.0])));
}

#[test]
fn a_controller_that_the_user_takes_hold_of_on_its_way_is_where_the_hand_puts_it_and_goes_no_further() {
    let (mut rig, knob, _) = a_knob();
    rig.controller.move_controller(knob, [1.0, 0.0], TENTH as u32);
    level_after(&mut rig, TENTH / 2);
    rig.controller.take_controller(knob, [0.25, 0.0]);
    assert_eq!(level_after(&mut rig, TENTH), 0.5);
    assert_eq!((rig.controller.moving(knob), rig.controller.landed(knob)), (None, None));
}

#[test]
fn a_value_set_in_the_project_after_a_controller_has_moved_is_the_one_that_counts() {
    let (mut rig, knob, _) = a_knob();
    rig.controller.move_controller(knob, [0.25, 0.0], 0);
    assert_eq!(level_after(&mut rig, 256), 0.5);
    let gain = rig.doc.modules[2].id;
    rig.set(gain, 0, 1.25);
    rig.settle();
    assert_eq!(level_after(&mut rig, 256), 1.25, "whoever wrote last has the setting");
}

#[test]
fn a_cross_fader_sets_out_from_where_it_stands_in_the_project() {
    let (mut rig, gain, view) = a_gain_and_a_view();
    // With the fader at the left, the setting of its left end is at the top of its way.
    let left = Some(Way { target: gain, from: 0.0, to: 2.0, curve: Curve::Linear });
    let fader = controller(&mut rig, view, ControllerKind::CrossFader { ends: [left, None], at: 0.0 });
    rig.controller.move_controller(fader, [1.0, 0.0], TENTH as u32);
    let half_way = level_after(&mut rig, TENTH / 2);
    assert!(close(half_way, 1.0), "half of the way from 2 down to 0: {half_way}");
    assert_eq!(level_after(&mut rig, TENTH / 2 + 256), 0.0);
}

#[test]
fn a_scene_takes_each_controller_to_its_place_in_the_time_of_the_scene() {
    let (mut rig, knob, view) = a_knob();
    let scene = ControllerKind::Scene { places: vec![(knob, [0.0, 0.0])], fade: 0.1 };
    let scene = controller(&mut rig, view, scene);
    rig.controller.move_controller(scene, [0.0; 2], 0);
    let half_way = level_after(&mut rig, TENTH / 2);
    assert!(close(half_way, 0.5), "half of the way from 1 down to 0: {half_way}");
    assert_eq!(level_after(&mut rig, TENTH / 2 + 256), 0.0);
    assert_eq!(rig.controller.landed(knob), Some([0.0, 0.0]));
    assert_eq!(rig.controller.landed(scene), None, "the scene itself goes nowhere");
}

#[test]
fn a_switch_never_rests_in_between_so_a_scene_that_fades_puts_it_over_at_once() {
    let (mut rig, gain, view) = a_gain_and_a_view();
    let position = |name: &str, value| Position { name: name.into(), sets: vec![(gain, value)] };
    let positions = vec![position("Quiet", 0.5), position("Loud", 1.5)];
    let switch = controller(&mut rig, view, ControllerKind::Switch { positions, at: 0 });
    assert_eq!(level_after(&mut rig, 256), 1.0, "a switch sets nothing until it is thrown");

    let scene = controller(&mut rig, view, ControllerKind::Scene { places: vec![(switch, [1.0, 0.0])], fade: 0.1 });
    rig.controller.move_controller(scene, [0.0; 2], 0);
    assert_eq!(level_after(&mut rig, 256), 1.5);
    assert_eq!(rig.controller.landed(switch), Some([1.0, 0.0]));
}

#[test]
fn a_controller_on_its_way_carries_on_when_the_project_changes() {
    let (mut rig, knob, _) = a_knob();
    rig.controller.move_controller(knob, [1.0, 0.0], TENTH as u32);
    level_after(&mut rig, TENTH / 2);
    // Something else in the project changes: a new plan, with the gain still set to 1 in it.
    rig.add(table::<Steady>());
    rig.settle();
    assert_eq!(level_after(&mut rig, TENTH / 2), 2.0 + 1.0, "the gain got to 2, beside the new steady 1");
}

#[test]
fn a_controller_sets_out_from_what_the_project_was_given_just_before_it_was_told_to_go() {
    let (mut rig, knob, _) = a_knob();
    let gain = rig.doc.modules[2].id;
    // The project changes and the controller is told to go, before any more sound is made.
    rig.set(gain, 0, 2.0);
    assert!(rig.sync().unwrap());
    rig.controller.move_controller(knob, [0.0, 0.0], TENTH as u32);
    let half_way = level_after(&mut rig, TENTH / 2);
    assert!(close(half_way, 1.0), "half of the way from 2 down to 0: {half_way}");
}

/// Gives a view a pattern of four beats, four rows to the beat, with a column of moves for
/// a controller, and a block that plays it from the start of the song.
fn moves(rig: &mut Rig, view: Id, controller: Id, cells: &[(u32, u8)]) {
    let column = ParamColumn { module: controller, param: 0, cells: cells.iter().copied().collect() };
    let pattern = rig.edit(|e| {
        let pattern = e.add_pattern(view, "Moves 1", 16, 4, 0).unwrap();
        e.change_pattern(pattern, |pattern| pattern.columns.push(column)).unwrap();
        pattern
    });
    rig.block(pattern, 0, 4);
}

#[test]
fn the_moves_recorded_on_a_view_put_its_controllers_where_they_were_as_the_song_plays() {
    let (mut rig, knob, view) = a_knob();
    // At the bottom of its travel at the start, and at the top from the second beat.
    moves(&mut rig, view, knob, &[(0, 0), (4, KNOB_TOP)]);
    rig.play_song();
    assert_eq!(level_after(&mut rig, 256), 0.0, "the knob takes the gain down to 0");
    assert_eq!(level_after(&mut rig, BEAT), 2.0, "and a beat later up to 2");
    assert_eq!(rig.controller.driven(knob), Some([1.0, 0.0]), "the screen is told where the pattern has it");
    assert_eq!(rig.controller.moving(knob), None, "it is not on its way anywhere");
    assert_eq!(rig.controller.landed(knob), None, "the project is not written to: it is the pattern's doing");
}

#[test]
fn the_moves_of_a_view_belong_to_the_song_and_not_to_the_patterns_played_round_and_round() {
    let (mut rig, knob, view) = a_knob();
    moves(&mut rig, view, knob, &[(0, 0)]);
    rig.play();
    assert_eq!(level_after(&mut rig, BEAT), 1.0);
}

#[test]
fn a_move_of_a_switch_is_the_number_of_the_position_it_was_put_in() {
    let (mut rig, gain, view) = a_gain_and_a_view();
    let position = |name: &str, value| Position { name: name.into(), sets: vec![(gain, value)] };
    let positions = vec![position("Quiet", 0.5), position("Loud", 1.5)];
    let switch = controller(&mut rig, view, ControllerKind::Switch { positions, at: 0 });
    moves(&mut rig, view, switch, &[(0, 1), (4, 0)]);
    rig.play_song();
    assert_eq!(level_after(&mut rig, 256), 1.5, "position 1");
    assert_eq!(level_after(&mut rig, BEAT), 0.5, "and position 0 a beat later");
}

#[test]
fn a_controller_that_a_pattern_has_put_somewhere_is_where_the_hand_puts_it_once_the_user_takes_hold_of_it() {
    let (mut rig, knob, view) = a_knob();
    moves(&mut rig, view, knob, &[(0, 0)]);
    rig.play_song();
    assert_eq!(level_after(&mut rig, 256), 0.0);
    // The project has the gain at 1 already, so it has nothing new to say.
    rig.controller.take_controller(knob, [0.5, 0.0]);
    assert_eq!(level_after(&mut rig, 256), 1.0);
    assert_eq!(rig.controller.driven(knob), None);
}

#[test]
fn a_controller_that_a_pattern_has_put_somewhere_is_the_users_again_once_the_project_puts_it_elsewhere() {
    let (mut rig, gain, view) = a_gain_and_a_view();
    let way = |to| Some(Way { target: gain, from: 0.0, to, curve: Curve::Linear });
    let fader = controller(&mut rig, view, ControllerKind::CrossFader { ends: [None, way(2.0)], at: 0.5 });
    moves(&mut rig, view, fader, &[(0, KNOB_TOP)]);
    rig.play_song();
    assert_eq!(level_after(&mut rig, 256), 2.0);
    assert_eq!(rig.controller.driven(fader), Some([1.0, 0.0]));
    rig.edit(|e| {
        let put = |c: &mut noot_doc::Controller| {
            c.kind.put([0.25, 0.0]);
        };
        e.change_controller(view, fader, put).unwrap();
        e.change_module(gain.module, |m| m.params[gain.param] = 0.5).unwrap();
    });
    rig.sync().unwrap();
    assert_eq!(level_after(&mut rig, 256), 0.5);
    assert_eq!(rig.controller.driven(fader), None);
}

/// Learns a control of MIDI hardware for a target: the controller of this number on the
/// first channel.
fn learn(rig: &mut Rig, control: u8, target: MidiTarget) {
    let mut links = rig.doc.midi.clone();
    links.push(MidiLink { channel: 0, control, target });
    rig.edit(|e| e.set_midi(links).unwrap());
    rig.settle();
}

/// The hardware moves a control on the first channel to a place from 0 to 127.
fn turn(rig: &mut Rig, number: u8, value: u8) {
    rig.controls.push(LiveControl { channel: 0, number, value }).ok().unwrap();
}

#[test]
fn a_learned_control_of_midi_hardware_moves_its_controller_on_the_audio_thread() {
    let (mut rig, knob, _) = a_knob();
    let target = MidiTarget::Controller { id: knob, axis: 0 };
    learn(&mut rig, 20, target);
    assert_eq!(rig.controller.hardware(target), None, "it has not been moved yet");

    turn(&mut rig, 20, 127);
    assert_eq!(level_after(&mut rig, 256), 2.0, "all the way up, with no new plan");
    assert_eq!(rig.controller.hardware(target), Some((1, 1.0)), "the screen is told: one move, to the top");
    turn(&mut rig, 20, 0);
    assert_eq!(level_after(&mut rig, 256), 0.0);
    assert_eq!(rig.controller.hardware(target), Some((2, 0.0)));
}

#[test]
fn a_control_that_was_not_learned_or_is_on_another_channel_moves_nothing() {
    let (mut rig, knob, _) = a_knob();
    learn(&mut rig, 20, MidiTarget::Controller { id: knob, axis: 0 });
    turn(&mut rig, 21, 127);
    rig.controls.push(LiveControl { channel: 1, number: 20, value: 127 }).ok().unwrap();
    assert_eq!(level_after(&mut rig, 256), 1.0);
}

#[test]
fn a_learned_control_takes_hold_of_a_controller_that_is_on_its_way() {
    let (mut rig, knob, _) = a_knob();
    learn(&mut rig, 20, MidiTarget::Controller { id: knob, axis: 0 });
    rig.controller.move_controller(knob, [0.0, 0.0], TENTH as u32);
    rig.run(TENTH / 2);
    turn(&mut rig, 20, 127);
    assert_eq!(level_after(&mut rig, TENTH), 2.0, "where the hardware put it, and it goes no further");
    assert_eq!(rig.controller.moving(knob), None);
}

#[test]
fn a_learned_control_moves_a_setting_along_the_whole_travel_of_its_knob() {
    let (mut rig, gain, _) = a_gain_and_a_view();
    learn(&mut rig, 7, MidiTarget::Param(gain));
    turn(&mut rig, 7, 127);
    assert_eq!(level_after(&mut rig, 256), 2.0, "the gain goes from 0 to 2");
    turn(&mut rig, 7, 0);
    assert_eq!(level_after(&mut rig, 256), 0.0);
    assert_eq!(rig.controller.hardware(MidiTarget::Param(gain)), Some((2, 0.0)));
}

#[test]
fn a_learned_control_throws_a_switch_to_the_position_for_its_part_of_the_travel() {
    let (mut rig, gain, view) = a_gain_and_a_view();
    let position = |name: &str, value| Position { name: name.into(), sets: vec![(gain, value)] };
    let positions = vec![position("Quiet", 0.5), position("Even", 1.0), position("Loud", 1.5)];
    let switch = controller(&mut rig, view, ControllerKind::Switch { positions, at: 1 });
    learn(&mut rig, 20, MidiTarget::Controller { id: switch, axis: 0 });
    for (value, level) in [(0, 0.5), (127, 1.5), (64, 1.0), (20, 0.5)] {
        turn(&mut rig, 20, value);
        assert_eq!(level_after(&mut rig, 256), level, "with the control at {value}");
    }
}

#[test]
fn a_learned_control_goes_to_a_scene_when_it_is_past_the_middle_of_its_travel() {
    let (mut rig, knob, view) = a_knob();
    let scene = controller(&mut rig, view, ControllerKind::Scene { places: vec![(knob, [0.0, 0.0])], fade: 0.0 });
    learn(&mut rig, 30, MidiTarget::Controller { id: scene, axis: 0 });
    turn(&mut rig, 30, 0);
    assert_eq!(level_after(&mut rig, 256), 1.0, "a button of the hardware that is let go does nothing");
    turn(&mut rig, 30, 127);
    assert_eq!(level_after(&mut rig, 256), 0.0, "pressed, it takes the knob where the scene has it");
    assert_eq!(rig.controller.landed(knob), Some([0.0, 0.0]));
}

// ---- Soft takeover

/// A knob for a gain from 0 to 2 that stands in the middle, with a control learned for it
/// that has to catch up with the knob before it moves it.
fn a_knob_to_catch_up_with() -> (Rig, MidiTarget) {
    let (mut rig, knob, _) = a_knob();
    let target = MidiTarget::Controller { id: knob, axis: 0 };
    learn(&mut rig, 20, target);
    rig.controller.set_soft_takeover(true);
    (rig, target)
}

#[test]
fn a_control_that_is_somewhere_else_moves_nothing_until_it_has_caught_up_with_the_value() {
    let (mut rig, target) = a_knob_to_catch_up_with();
    for (control, level, why) in [
        (127, 1.0, "at the top, with the knob in the middle: nothing jumps"),
        (90, 1.0, "nearer"),
        (40, 80.0 / 127.0, "past the knob, so from here on it moves it"),
        (127, 2.0, "and goes on to, however quickly it is turned"),
    ] {
        turn(&mut rig, 20, control);
        let heard = level_after(&mut rig, 256);
        assert!((heard - level).abs() < 1e-5, "{why}: {heard}");
    }
    assert_eq!(rig.controller.hardware(target), Some((2, 1.0)), "two of the four moves counted");
}

#[test]
fn the_screen_is_told_where_a_control_is_that_has_yet_to_catch_up() {
    let (mut rig, target) = a_knob_to_catch_up_with();
    assert_eq!(rig.controller.hardware_waiting(target), None, "it has not been moved");
    turn(&mut rig, 20, 127);
    rig.run(256);
    assert_eq!(rig.controller.hardware_waiting(target), Some(1.0));
    turn(&mut rig, 20, 64);
    rig.run(256);
    assert_eq!(rig.controller.hardware_waiting(target), None, "it has caught up");
}

#[test]
fn a_control_that_is_already_where_the_value_is_moves_it_at_once() {
    let (mut rig, _) = a_knob_to_catch_up_with();
    turn(&mut rig, 20, 65);
    let heard = level_after(&mut rig, 256);
    assert!((heard - 130.0 / 127.0).abs() < 1e-5, "{heard}");
}

#[test]
fn once_something_else_has_moved_the_value_the_control_has_to_catch_up_again() {
    let (mut rig, target) = a_knob_to_catch_up_with();
    turn(&mut rig, 20, 64);
    turn(&mut rig, 20, 127);
    assert_eq!(level_after(&mut rig, 256), 2.0);
    let MidiTarget::Controller { id: knob, .. } = target else { unreachable!() };
    rig.controller.move_controller(knob, [0.0, 0.0], 0);
    rig.controller.let_go_of_hardware(target);
    turn(&mut rig, 20, 120);
    assert_eq!(level_after(&mut rig, 256), 0.0, "the knob is at the bottom now, and the control at the top");
}

#[test]
fn a_control_learned_for_a_switch_throws_it_at_once() {
    let (mut rig, gain, view) = a_gain_and_a_view();
    let position = |name: &str, value| Position { name: name.into(), sets: vec![(gain, value)] };
    let positions = vec![position("Off", 0.0), position("Full", 2.0)];
    let switch = controller(&mut rig, view, ControllerKind::Switch { positions, at: 0 });
    learn(&mut rig, 20, MidiTarget::Controller { id: switch, axis: 0 });
    rig.controller.set_soft_takeover(true);
    turn(&mut rig, 20, 127);
    assert_eq!(level_after(&mut rig, 256), 2.0, "a button has nowhere to catch up from");
}
