//! Control links: a modulator that moves the settings of other modules.

mod common;

use common::*;
use noot_app::{Action, Selected, show_value, to_knob, whole_range};
use noot_doc::{Control, Curve, Id, Link, LinkKind};
use noot_modules::{delay, filter, lfo, sine};

/// A sine that is heard, with its level at a half, and an LFO whose wave takes a second to
/// go round. Returns (studio, LFO, sine).
fn an_lfo_and_a_sine() -> (Studio, Id, Id) {
    let mut studio = Studio::new();
    let sine = studio.add_wired("noot.sine");
    let lfo = studio.add("noot.lfo");
    (studio, lfo, sine)
}

fn control_links(studio: &Studio) -> Vec<Link> {
    let links = studio.app.doc().links.iter();
    links.filter(|link| link.kind == LinkKind::Control).map(|link| Link::clone(link)).collect()
}

/// The least and the most a setting is while the wave of the LFO goes once round.
fn swing(studio: &mut Studio, module: Id, param: usize) -> (f32, f32) {
    studio.settle();
    let mut values = Vec::new();
    for _ in 0..100 {
        studio.sound(RATE / 100);
        values.push(studio.app.moved(module, param).unwrap());
    }
    (values.iter().copied().fold(f32::MAX, f32::min), values.iter().copied().fold(f32::MIN, f32::max))
}

#[test]
fn a_modulator_moves_a_switch_from_one_of_its_positions_to_the_next_and_never_between_two() {
    let (mut studio, lfo, _) = an_lfo_and_a_sine();
    let filter = studio.add("noot.filter");
    studio.run(Action::AddControl { from: lfo, to: filter, param: filter::KIND });
    studio.settle();
    let mut positions = Vec::new();
    for _ in 0..100 {
        studio.sound(RATE / 100);
        positions.push(studio.app.moved(filter, filter::KIND).unwrap());
    }
    positions.sort_by(f32::total_cmp);
    positions.dedup();
    assert_eq!(positions, [0.0, 1.0, 2.0], "low pass, band pass and high pass");
}

#[test]
fn a_modulator_linked_to_a_setting_moves_it_and_the_knob_stays_where_it_is_set() {
    let (mut studio, lfo, sine) = an_lfo_and_a_sine();
    studio.run(Action::AddControl { from: lfo, to: sine, param: sine::LEVEL });
    assert_eq!(studio.app.status, "Link LFO to Sine level");
    let [link] = &control_links(&studio)[..] else { panic!("one control link") };
    assert_eq!((link.from, link.to, link.to_port), (lfo, sine, sine::LEVEL));
    assert_eq!(studio.app.view.selected, Selected::Link(link.id), "ready to be set");

    let (least, most) = swing(&mut studio, sine, sine::LEVEL);
    assert!(least < 0.01 && most > 0.99, "the level goes from the bottom of its range to the top: {least} to {most}");
    assert_eq!(studio.app.doc().module(sine).unwrap().params[sine::LEVEL], 0.5, "the base value has not changed");
    assert_eq!(studio.app.moved(sine, sine::ATTACK), None, "nothing moves the other settings");
}

#[test]
fn one_modulator_moves_many_settings_each_by_its_own_amount() {
    let (mut studio, lfo, sine) = an_lfo_and_a_sine();
    let (filter, delay) = (studio.add("noot.filter"), studio.add("noot.delay"));
    let moved = [(sine, sine::LEVEL, 1.0), (filter, filter::CUTOFF, 0.5), (delay, delay::MIX, 0.25)];
    for (module, param, multiplier) in moved {
        studio.run(Action::AddControl { from: lfo, to: module, param });
        let Selected::Link(id) = studio.app.view.selected else { panic!("{}", studio.app.status) };
        let (_, _, _, about) = studio.app.control(id).unwrap();
        studio.run(Action::SetControl { id, control: Control { multiplier, ..whole_range(about) }, done: true });
    }

    for (module, param, multiplier) in moved {
        let (_, most) = swing(&mut studio, module, param);
        let m = studio.app.doc().module(module).unwrap();
        let about = &studio.app.descriptor(&m.kind).unwrap().params.as_slice()[param];
        // With the wave at its top, each has gone its own share of the way up its knob from
        // where it is set.
        let base = to_knob(about, m.params[param]);
        let share = (to_knob(about, most) - base) / (1.0 - base);
        assert!((share - multiplier).abs() < 0.01, "{} {}: {share}", m.name, about.name.as_str());
    }
}

#[test]
fn how_a_link_moves_its_setting_is_kept_within_what_the_setting_can_do() {
    let (mut studio, lfo, sine) = an_lfo_and_a_sine();
    studio.run(Action::AddControl { from: lfo, to: sine, param: sine::LEVEL });
    let id = control_links(&studio)[0].id;
    assert_eq!(
        control_links(&studio)[0].control,
        Some(Control { min: 0.0, max: 1.0, multiplier: 1.0, curve: Curve::Linear })
    );

    let wanted = Control { min: -3.0, max: 0.75, multiplier: 7.0, curve: Curve::S };
    studio.run(Action::SetControl { id, control: wanted, done: true });
    let kept = Control { min: 0.0, max: 0.75, multiplier: 1.0, curve: Curve::S };
    assert_eq!(control_links(&studio)[0].control, Some(kept));
    assert_eq!(studio.app.undo_label(), Some("Change how LFO moves Sine"));

    studio.keys(&["Ctrl+Z"]);
    assert_eq!(control_links(&studio)[0].control.unwrap().max, 1.0);
}

#[test]
fn a_setting_is_linked_to_a_modulator_once_and_a_modulator_may_move_itself() {
    let (mut studio, lfo, sine) = an_lfo_and_a_sine();
    studio.run(Action::AddControl { from: lfo, to: sine, param: sine::LEVEL });
    studio.run(Action::AddControl { from: lfo, to: sine, param: sine::LEVEL });
    assert_eq!((control_links(&studio).len(), studio.app.status.as_str()), (1, "LFO already moves Sine level"));

    studio.run(Action::AddControl { from: lfo, to: lfo, param: noot_modules::lfo::DEPTH });
    assert_eq!((control_links(&studio).len(), studio.app.status.as_str()), (2, "Link LFO to LFO depth"));
}

#[test]
fn a_modulator_dropped_on_a_module_and_not_on_a_knob_makes_no_link_and_says_what_to_do() {
    let (mut studio, lfo, _) = an_lfo_and_a_sine();
    let filter = studio.add("noot.filter");
    let links = studio.app.doc().links.len();
    studio.run(Action::AddLink { from: lfo, to: filter });
    assert_eq!(studio.app.doc().links.len(), links);
    assert_eq!(studio.app.status, "Drop LFO on a knob of Filter to move that setting with it");
}

#[test]
fn a_control_link_is_muted_and_deleted_like_any_link() {
    let (mut studio, lfo, sine) = an_lfo_and_a_sine();
    studio.run(Action::AddControl { from: lfo, to: sine, param: sine::LEVEL });
    let id = control_links(&studio)[0].id;

    studio.run(Action::MuteLink { id, muted: true });
    assert_eq!(swing(&mut studio, sine, sine::LEVEL), (0.5, 0.5), "a muted link leaves the setting where it is set");

    studio.run(Action::Select(Selected::Link(id)));
    studio.run(Action::DeleteSelected);
    assert!(control_links(&studio).is_empty());
    studio.settle();
    assert_eq!(studio.app.moved(sine, sine::LEVEL), None);
}

#[test]
fn control_links_are_saved_with_the_project() {
    let (mut studio, lfo, sine) = an_lfo_and_a_sine();
    studio.run(Action::AddControl { from: lfo, to: sine, param: sine::LEVEL });
    let id = control_links(&studio)[0].id;
    let half_way = Control { min: 0.25, max: 0.75, multiplier: 0.5, curve: Curve::Exp };
    studio.run(Action::SetControl { id, control: half_way, done: true });
    let file = studio.folder.join("Moving.noot");
    studio.run(Action::SaveAs(file.clone()));
    studio.app.wait();

    let mut next = Studio::in_folder(studio.folder.clone());
    next.run(Action::Open(file));
    next.app.wait();
    assert_eq!(control_links(&next)[0].control, Some(half_way));
    let (least, most) = swing(&mut next, sine, sine::LEVEL);
    assert!((least - 0.375).abs() < 0.01 && (most - 0.625).abs() < 0.01, "and it moves the setting again");
}

// ---- Modulators that listen to another module

/// A sine that is heard, a modulator of the given kind that listens to it, and a filter
/// whose resonance the modulator moves. Returns (studio, modulator, filter).
fn listening_to_a_sine(kind: &str) -> (Studio, Id, Id) {
    let mut studio = Studio::new();
    let sine = studio.add_wired("noot.sine");
    let (listener, filter) = (studio.add(kind), studio.add("noot.filter"));
    studio.run(Action::AddLink { from: sine, to: listener });
    studio.run(Action::AddControl { from: listener, to: filter, param: filter::RESONANCE });
    // The note keys play the sine.
    studio.run(Action::Select(Selected::Module(sine)));
    studio.settle();
    (studio, listener, filter)
}

#[test]
fn a_follower_moves_a_setting_up_while_the_module_it_listens_to_sounds_and_lets_it_back_after() {
    let (mut studio, _, filter) = listening_to_a_sine("noot.follower");
    let resonance = |studio: &Studio| studio.app.moved(filter, filter::RESONANCE).unwrap();
    assert_eq!(resonance(&studio), 0.2, "where the knob is set, while there is nothing to follow");

    studio.live.key(9, true);
    studio.sound(RATE / 4);
    let loud = resonance(&studio);
    assert!(loud > 0.45, "well up from 0.2 while the sine sounds at half level: {loud}");

    studio.live.key(9, false);
    studio.sound(RATE);
    assert!(resonance(&studio) < 0.21, "and back when it has died away: {}", resonance(&studio));
}

#[test]
fn a_level_gate_puts_a_setting_at_the_far_end_of_its_link_while_the_module_it_listens_to_sounds() {
    let (mut studio, _, filter) = listening_to_a_sine("noot.level_gate");
    let resonance = |studio: &Studio| studio.app.moved(filter, filter::RESONANCE).unwrap();
    assert_eq!(resonance(&studio), 0.2);

    studio.live.key(9, true);
    studio.sound(RATE / 4);
    assert!(resonance(&studio) > 0.99, "all the way up: {}", resonance(&studio));

    studio.live.key(9, false);
    studio.sound(RATE);
    assert!(resonance(&studio) < 0.21, "and back down: {}", resonance(&studio));
}

#[test]
fn the_sound_a_follower_listens_to_does_not_pass_through_it() {
    let (mut studio, follower, _) = listening_to_a_sine("noot.follower");
    studio.run(Action::AddLink { from: follower, to: studio.main_out() });
    assert!(studio.app.status.starts_with("Drop Follower on a knob"), "{}", studio.app.status);
}

/// The level of the sine a beat after playing starts, twice over, with the LFO that moves it
/// left to run on in between for a time that is no round part of its cycle.
fn a_beat_in_twice(studio: &mut Studio, sine: Id) -> (f32, f32) {
    let mut a_beat_in = || {
        studio.run(Action::Play);
        studio.sound(BEAT);
        let level = studio.app.moved(sine, sine::LEVEL).unwrap();
        studio.run(Action::Stop);
        studio.sound(7001);
        level
    };
    (a_beat_in(), a_beat_in())
}

#[test]
fn an_lfo_is_at_the_same_place_each_time_the_song_is_played_from_the_same_place() {
    let (mut studio, lfo, sine) = an_lfo_and_a_sine();
    studio.run(Action::AddControl { from: lfo, to: sine, param: sine::LEVEL });
    studio.settle();
    let (first, second) = a_beat_in_twice(&mut studio, sine);
    assert!((first - second).abs() < 1e-3, "{first} and {second}");
}

#[test]
fn an_lfo_set_to_run_free_is_wherever_it_has_got_to() {
    let (mut studio, lfo, sine) = an_lfo_and_a_sine();
    studio.run(Action::AddControl { from: lfo, to: sine, param: sine::LEVEL });
    studio.run(Action::SetParam { module: lfo, param: lfo::PHASE, value: lfo::FREE as f32, done: true });
    studio.settle();
    let (first, second) = a_beat_in_twice(&mut studio, sine);
    assert!((first - second).abs() > 0.05, "{first} and {second}");
}

// ---- A link works from the moment it is made

#[test]
fn with_a_module_soloed_a_modulator_still_moves_the_effects_its_sound_goes_through() {
    // A sine through a filter. The sine is soloed, which leaves the filter on.
    let mut studio = Studio::new();
    let (sine, filter) = (studio.add("noot.sine"), studio.add_wired("noot.filter"));
    studio.run(Action::AddLink { from: sine, to: filter });
    studio.run(Action::Select(Selected::Module(sine)));
    studio.keys(&["Alt+S"]);

    let lfo = studio.add("noot.lfo");
    studio.run(Action::AddControl { from: lfo, to: filter, param: filter::CUTOFF });
    let (least, most) = swing(&mut studio, filter, filter::CUTOFF);
    assert!(least < 100.0 && most > 10_000.0, "the cutoff goes from {least} Hz to {most} Hz");

    // A second LFO that moves the first is left on as well: the first now goes round faster and slower.
    let second = studio.add("noot.lfo");
    studio.run(Action::AddControl { from: second, to: lfo, param: lfo::DEPTH });
    let (least, most) = swing(&mut studio, lfo, lfo::DEPTH);
    assert!(least < 0.1 && most > 0.9, "the depth of the first LFO goes from {least} to {most}");
}

#[test]
fn with_a_module_soloed_a_modulator_of_a_module_that_is_silenced_stays_off() {
    let mut studio = Studio::new();
    let (sine, other) = (studio.add_wired("noot.sine"), studio.add_wired("noot.sine"));
    studio.run(Action::Select(Selected::Module(sine)));
    studio.keys(&["Alt+S"]);
    let lfo = studio.add("noot.lfo");
    studio.run(Action::AddControl { from: lfo, to: other, param: sine::LEVEL });
    assert_eq!(swing(&mut studio, other, sine::LEVEL), (0.5, 0.5), "the other sine is not on a soloed way");
}

#[test]
fn a_link_from_a_modulator_moves_its_setting_at_once_however_it_is_made_and_whatever_is_going_on() {
    // The starter kit: drums, a bass and a synth, each with a pattern.
    let kit = || {
        let mut studio = Studio::new();
        studio.run(Action::CreateProject { template: 1, name: String::new(), beside: false });
        let bass = studio.app.doc().modules.iter().find(|m| m.name == "Bass").unwrap().id;
        (studio, bass)
    };
    let cutoff = noot_modules::synth::CUTOFF;
    let moves = |studio: &mut Studio, bass: Id, when: &str| {
        let (least, most) = swing(studio, bass, cutoff);
        assert!(least < 100.0 && most > 10_000.0, "{when}: the cutoff goes from {least} Hz to {most} Hz");
    };

    let (mut studio, bass) = kit();
    let lfo = studio.add("noot.lfo");
    studio.run(Action::AddControl { from: lfo, to: bass, param: cutoff });
    moves(&mut studio, bass, "dragged from the port of an LFO onto the knob, with the song stopped");
    studio.keys(&["Ctrl+Z"]);
    studio.settle();
    assert_eq!(studio.app.moved(bass, cutoff), None, "undone, nothing moves it");
    studio.keys(&["Ctrl+Shift+Z"]);
    moves(&mut studio, bass, "done again after an undo");

    let (mut studio, bass) = kit();
    studio.run(Action::AddLfoFor { module: bass, param: cutoff });
    moves(&mut studio, bass, "with \"Add an LFO here\"");

    let (mut studio, bass) = kit();
    studio.keys(&["Space"]);
    studio.sound(RATE);
    studio.run(Action::AddLfoFor { module: bass, param: cutoff });
    moves(&mut studio, bass, "while the patterns play");

    let (mut studio, bass) = kit();
    studio.run(Action::Select(Selected::Module(bass)));
    studio.keys(&["Alt+S"]);
    studio.run(Action::AddLfoFor { module: bass, param: cutoff });
    moves(&mut studio, bass, "with the module soloed");

    let (mut studio, bass) = kit();
    studio.run(Action::Select(Selected::Module(bass)));
    studio.run(Action::GroupSelected);
    studio.run(Action::Select(Selected::Nothing));
    studio.run(Action::AddLfoFor { module: bass, param: cutoff });
    moves(&mut studio, bass, "with the module in a group that is shut");

    let (mut studio, bass) = kit();
    studio.run(Action::OpenPattern(bass));
    studio.run(Action::AddParamColumn { module: bass, param: cutoff });
    studio.keys(&["Space"]);
    studio.run(Action::AddLfoFor { module: bass, param: cutoff });
    moves(&mut studio, bass, "with a column for the same setting in a pattern that plays");
}

// ---- Linking made easy to find

#[test]
fn add_an_lfo_here_makes_a_new_lfo_that_moves_the_setting_already() {
    let mut studio = Studio::new();
    let sine = studio.add_wired("noot.sine");
    studio.run(Action::AddLfoFor { module: sine, param: sine::LEVEL });
    let [link] = &control_links(&studio)[..] else { panic!("one control link: {}", studio.app.status) };
    let lfo = studio.app.doc().module(link.from).unwrap().clone();
    assert_eq!((lfo.kind.as_str(), lfo.name.as_str()), ("noot.lfo", "LFO"));
    assert_eq!((link.to, link.to_port), (sine, sine::LEVEL));
    assert_eq!(studio.app.view.selected, Selected::Link(link.id), "the link is shown, to set how far it goes");
    let at = studio.app.doc().module(sine).unwrap().pos;
    assert_eq!(lfo.pos, [at[0], at[1] + 150.0], "the LFO stands under the module it moves");
    assert_eq!(studio.app.undo_label(), Some("Add LFO to move Sine level"));

    // The next one stands beside the first.
    studio.run(Action::AddLfoFor { module: sine, param: sine::ATTACK });
    let second = studio.app.doc().modules.last().unwrap().clone();
    assert_eq!((second.name.as_str(), second.pos), ("LFO 2", [at[0] + 180.0, at[1] + 150.0]));

    // One undo takes an LFO out with its link.
    studio.keys(&["Ctrl+Z", "Ctrl+Z"]);
    assert!(control_links(&studio).is_empty());
    assert!(studio.app.doc().modules.iter().all(|m| m.kind != "noot.lfo"));
}

#[test]
fn a_modulator_tells_what_it_moves_with_how_far_each_link_takes_its_setting() {
    let (mut studio, lfo, sine) = an_lfo_and_a_sine();
    assert!(studio.app.moves(lfo).is_empty());

    studio.run(Action::AddControl { from: lfo, to: sine, param: sine::LEVEL });
    let [link] = &control_links(&studio)[..] else { panic!("one control link") };
    let about = &studio.app.descriptor("noot.sine").unwrap().params.as_slice()[sine::LEVEL];
    let whole = format!("{} to {}", show_value(about, about.min), show_value(about, about.max));
    assert_eq!(studio.app.moves(lfo), [(link.id, "Sine level".to_string(), whole)]);

    let control = Control { min: 0.25, max: 0.5, ..whole_range(about) };
    studio.run(Action::SetControl { id: link.id, control, done: true });
    let part = format!("{} to {}", show_value(about, 0.25), show_value(about, 0.5));
    assert_eq!(studio.app.moves(lfo)[0].2, part);
    assert!(studio.app.moves(sine).is_empty(), "the sine moves nothing");
}

#[test]
fn a_setting_tells_which_modulators_move_it() {
    let (mut studio, lfo, sine) = an_lfo_and_a_sine();
    assert_eq!(studio.app.moved_by(sine, sine::LEVEL), None);

    studio.run(Action::AddControl { from: lfo, to: sine, param: sine::LEVEL });
    assert_eq!(studio.app.moved_by(sine, sine::LEVEL).as_deref(), Some("Moved by LFO"));
    assert_eq!(studio.app.moved_by(sine, sine::ATTACK), None);

    studio.run(Action::AddLfoFor { module: sine, param: sine::LEVEL });
    assert_eq!(studio.app.moved_by(sine, sine::LEVEL).as_deref(), Some("Moved by LFO and LFO 2"));
}
