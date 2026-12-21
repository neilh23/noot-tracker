//! The mixer view: the same modules as the graph, each with a fader and a pan of its own, and
//! the meters of what the sound card is sent.

mod common;

use common::*;
use noot_app::{Action, Selected};
use noot_doc::Id;

/// A sine wired to the output and selected, so the note keys play it.
fn a_sine() -> (Studio, Id) {
    let mut studio = Studio::new();
    let sine = studio.add_wired("noot.sine");
    (studio, sine)
}

fn volume(studio: &Studio, module: Id) -> f32 {
    studio.app.doc().module(module).unwrap().volume
}

#[test]
fn the_fader_of_a_module_turns_its_sound_down_in_one_step_however_far_it_was_dragged() {
    let (mut studio, sine) = a_sine();
    studio.settle();
    studio.live.key(9, true);
    studio.sound(RATE / 10);
    let before = peak(&studio.sound(RATE / 10));

    studio.run(Action::SetModuleVolume { id: sine, volume: -2.0, done: false });
    studio.run(Action::SetModuleVolume { id: sine, volume: -6.0206, done: true });
    assert_eq!(studio.app.undo_label(), Some("Change module volume"));
    studio.settle();
    let after = peak(&studio.sound(RATE / 10));
    assert!((after / before - 0.5).abs() < 0.01, "6 dB down is half: {before} to {after}");

    studio.keys(&["Ctrl+Z"]);
    assert_eq!(volume(&studio, sine), 0.0, "one undo takes the whole drag back");
}

#[test]
fn a_fader_stops_at_its_ends_and_at_the_bottom_the_module_is_silent() {
    let (mut studio, sine) = a_sine();
    studio.run(Action::SetModuleVolume { id: sine, volume: 40.0, done: true });
    assert_eq!(volume(&studio, sine), 6.0);
    studio.run(Action::SetModuleVolume { id: sine, volume: -400.0, done: true });
    assert_eq!(volume(&studio, sine), noot_doc::SILENT);

    studio.settle();
    studio.live.key(9, true);
    assert_eq!(peak(&studio.sound(RATE / 10)), 0.0);
}

#[test]
fn the_pan_of_a_module_moves_its_sound_to_one_side() {
    let (mut studio, sine) = a_sine();
    studio.run(Action::SetModulePan { id: sine, pan: 5.0, done: true });
    assert_eq!(studio.app.doc().module(sine).unwrap().pan, 1.0, "all the way to the right is as far as it goes");
    assert_eq!(studio.app.undo_label(), Some("Change module pan"));

    studio.settle();
    studio.live.key(9, true);
    studio.sound(RATE / 10);
    studio.app.tick();
    let meter = studio.app.meter(sine);
    assert!(meter.sides[0] == 0.0 && meter.sides[1] > 0.3, "its meter shows each side: {:?}", meter.sides);
}

#[test]
fn the_strips_run_from_left_to_right_as_the_modules_stand_in_the_graph_with_the_outputs_last() {
    let mut studio = Studio::new();
    let mut add = |kind: &str, x: f32| {
        studio.run(Action::AddModule { kind: kind.into(), pos: [x, 100.0] });
        match studio.app.view.selected {
            Selected::Module(id) => id,
            _ => unreachable!(),
        }
    };
    // The main output stands at 640.
    let (far, near, middle) = (add("noot.reverb", 900.0), add("noot.sine", 50.0), add("noot.delay", 300.0));
    let second_out = add("noot.out", 10.0);
    assert_eq!(studio.app.strips(), [near, middle, far, second_out, studio.main_out()]);
}

#[test]
fn the_key_of_the_module_editor_pressed_again_goes_between_the_graph_and_the_mixer() {
    let (mut studio, _) = a_sine();
    assert!(!studio.app.view.mixer, "the graph comes first");
    studio.keys(&["F2"]);
    assert!(studio.app.view.mixer);
    studio.keys(&["F3", "F2"]);
    assert!(studio.app.view.mixer, "coming back from another screen keeps the view it had");
    studio.keys(&["F2"]);
    assert!(!studio.app.view.mixer);
}

#[test]
fn in_the_mixer_the_arrow_keys_go_from_strip_to_strip_and_move_the_fader() {
    let (mut studio, sine) = a_sine();
    assert!(!studio.app.key("Up"), "in the graph the arrow keys do nothing");

    studio.run(Action::ShowMixer(true));
    studio.keys(&["Down", "Down", "Down"]);
    assert_eq!(volume(&studio, sine), -3.0, "1 dB a press");
    studio.keys(&["Up"]);
    assert_eq!(volume(&studio, sine), -2.0);

    studio.keys(&["Right"]);
    assert_eq!(studio.app.view.selected, Selected::Module(studio.main_out()));
    studio.keys(&["Right"]);
    assert_eq!(studio.app.view.selected, Selected::Module(studio.main_out()), "the last strip is the end");
    studio.keys(&["Left"]);
    assert_eq!(studio.app.view.selected, Selected::Module(sine));
}

#[test]
fn the_meters_show_what_the_sound_card_is_sent() {
    let (mut studio, _) = a_sine();
    studio.settle();
    assert_eq!(studio.app.heard().peaks(), [0.0; 2], "nothing is playing");

    studio.live.key(9, true);
    let sound = studio.sound(RATE / 2);
    studio.app.tick();
    let heard = studio.app.heard();
    assert_eq!(heard.peaks()[0], peak(&sound), "the very peak the sound card had");
    assert!(heard.momentary() > -30.0 && heard.correlation() > 0.99, "a sine in the middle");
}

#[test]
fn the_loudness_and_the_count_of_clips_start_again_when_play_starts_or_when_asked() {
    let (mut studio, sine) = a_sine();
    // A sine at its full level, with its fader pushed up by 6 dB, is twice full level.
    studio.run(Action::SetParam { module: sine, param: 0, value: 1.0, done: true });
    studio.run(Action::SetModuleVolume { id: sine, volume: 6.0, done: true });
    studio.settle();
    studio.live.key(9, true);
    studio.sound(RATE);
    studio.app.tick();
    assert!(studio.app.heard().clips() > 0 && studio.app.heard().integrated() > -20.0);

    studio.run(Action::ResetMeters);
    assert_eq!(studio.app.heard().clips(), 0);

    studio.sound(RATE);
    studio.app.tick();
    assert!(studio.app.heard().clips() > 0);
    studio.keys(&["Space"]);
    assert_eq!(studio.app.heard().clips(), 0, "the figures are of one playing of the song");
}
