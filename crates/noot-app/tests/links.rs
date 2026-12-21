//! What a link can do to the sound it carries: pan, mute, a gate, and a limiter or compressor.

mod common;

use common::*;
use noot_app::{Action, Selected};
use noot_doc::{Dynamics, Gate, Id};

/// A sine wired to the output. The sine is selected, so the note keys play it.
/// Returns (studio, sine, link).
fn a_sine_and_its_link() -> (Studio, Id, Id) {
    let mut studio = Studio::new();
    let sine = studio.add_wired("noot.sine");
    let link = studio.app.doc().links[0].id;
    (studio, sine, link)
}

#[test]
fn a_link_is_panned_in_one_step_however_far_the_knob_was_dragged() {
    let (mut studio, _, link) = a_sine_and_its_link();
    studio.run(Action::SetLinkPan { id: link, pan: -0.2, done: false });
    studio.run(Action::SetLinkPan { id: link, pan: -0.6, done: false });
    studio.run(Action::SetLinkPan { id: link, pan: -3.0, done: true });
    assert_eq!(studio.app.doc().link(link).unwrap().pan, -1.0, "all the way to the left is as far as it goes");
    assert_eq!(studio.app.undo_label(), Some("Change link pan"));
    studio.keys(&["Ctrl+Z"]);
    assert_eq!(studio.app.doc().link(link).unwrap().pan, 0.0);
}

#[test]
fn the_mute_key_mutes_the_selected_link_and_the_sound_stops() {
    let (mut studio, _, link) = a_sine_and_its_link();
    studio.settle();
    studio.live.key(9, true);
    assert!(peak(&studio.sound(RATE / 10)) > 0.3);

    studio.run(Action::Select(Selected::Link(link)));
    studio.keys(&["Alt+M"]);
    assert!(studio.app.doc().link(link).unwrap().muted);
    assert_eq!(studio.app.undo_label(), Some("Mute link"));
    studio.settle();
    assert_eq!(peak(&studio.sound(RATE / 10)), 0.0);

    studio.keys(&["Alt+M"]);
    assert_eq!(studio.app.undo_label(), Some("Mute link off"));
    studio.settle();
    assert!(peak(&studio.sound(RATE / 10)) > 0.3, "the link was never taken away");
}

#[test]
fn the_gate_of_a_link_is_switched_on_changed_within_its_range_and_switched_off() {
    let (mut studio, _, link) = a_sine_and_its_link();
    let gate = |studio: &Studio| studio.app.doc().link(link).unwrap().gate;
    assert_eq!(gate(&studio), None, "a link has no gate until it is asked for");

    studio.run(Action::SetLinkGate { id: link, gate: Some(Gate { level: -40.0, release: 100.0 }), done: true });
    assert_eq!(studio.app.undo_label(), Some("Switch link gate on"));
    studio.run(Action::SetLinkGate { id: link, gate: Some(Gate { level: -200.0, release: 9000.0 }), done: true });
    assert_eq!(gate(&studio), Some(Gate { level: -70.0, release: 2000.0 }));
    assert_eq!(studio.app.undo_label(), Some("Change link gate"));
    studio.run(Action::SetLinkGate { id: link, gate: None, done: true });
    assert_eq!((gate(&studio), studio.app.undo_label()), (None, Some("Switch link gate off")));
}

#[test]
fn a_shut_gate_can_be_seen() {
    let (mut studio, _, link) = a_sine_and_its_link();
    studio.run(Action::SetLinkGate { id: link, gate: Some(Gate { level: -40.0, release: 10.0 }), done: true });
    studio.settle();
    studio.live.key(9, true);
    studio.sound(RATE / 10);
    assert!(!studio.app.gate_shut(link), "a note is sounding");

    studio.live.key(9, false);
    studio.sound(RATE);
    assert!(studio.app.gate_shut(link), "the note has died away");
}

#[test]
fn a_link_has_a_limiter_or_a_compressor_and_changing_from_one_to_the_other_says_so() {
    let (mut studio, _, link) = a_sine_and_its_link();
    let dynamics = |studio: &Studio| studio.app.doc().link(link).unwrap().dynamics;
    let set = |studio: &mut Studio, dynamics| studio.run(Action::SetLinkDynamics { id: link, dynamics, done: true });

    set(&mut studio, Some(Dynamics::Limiter { ceiling: 12.0 }));
    assert_eq!(dynamics(&studio), Some(Dynamics::Limiter { ceiling: 0.0 }), "full level is the highest ceiling");
    assert_eq!(studio.app.undo_label(), Some("Switch link limiter on"));
    set(&mut studio, Some(Dynamics::Limiter { ceiling: -3.0 }));
    assert_eq!(studio.app.undo_label(), Some("Change link limiter"));

    set(&mut studio, Some(Dynamics::Compressor { threshold: -18.0, ratio: 100.0, makeup: 99.0 }));
    assert_eq!(dynamics(&studio), Some(Dynamics::Compressor { threshold: -18.0, ratio: 20.0, makeup: 24.0 }));
    assert_eq!(studio.app.undo_label(), Some("Switch link compressor on"));
    set(&mut studio, None);
    assert_eq!((dynamics(&studio), studio.app.undo_label()), (None, Some("Switch link compressor off")));
}

#[test]
fn the_limiter_of_a_link_holds_a_loud_note_at_its_ceiling() {
    let (mut studio, _, link) = a_sine_and_its_link();
    studio.run(Action::SetLinkDynamics { id: link, dynamics: Some(Dynamics::Limiter { ceiling: -20.0 }), done: true });
    studio.settle();
    studio.live.key(9, true);
    studio.sound(RATE / 10);
    let loudest = peak(&studio.sound(RATE / 10));
    assert!((0.09..=0.1001).contains(&loudest), "a note of half level comes out at -20 dB, which is 0.1: {loudest}");
}
