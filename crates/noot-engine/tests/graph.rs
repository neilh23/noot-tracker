//! The graph: links, their levels, and changing the project while it plays.
// Tests are not real-time code.
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

mod common;

use common::*;
use noot_doc::{Dynamics, Gate, Id, LinkKind};
use noot_engine::{FADE, LiveNote};
use noot_module_api::table;
use noot_modules::Sine;
use std::sync::atomic::Ordering::Relaxed;

#[cfg(debug_assertions)]
#[global_allocator]
static ALLOC: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

/// The level a rig settles at.
fn level(rig: &mut Rig) -> f32 {
    rig.settle();
    rig.run(1)[0]
}

#[test]
fn a_link_carries_sound_at_its_volume() {
    let mut rig = Rig::new();
    let steady = rig.add_alone(table::<Steady>());
    let link = rig.link(steady, rig.out);
    assert_eq!(level(&mut rig), 1.0, "0 dB");

    rig.edit(|e| e.set_link_volume(link, -6.0).unwrap());
    assert!((level(&mut rig) - 0.501).abs() < 0.001, "-6 dB is half");

    rig.edit(|e| e.set_link_volume(link, -60.0).unwrap());
    assert_eq!(level(&mut rig), 0.0, "the bottom of the control is silence");
}

#[test]
fn links_into_one_input_add_up_and_the_module_processes_the_sum() {
    let mut rig = Rig::new();
    let (a, b, gain) = (rig.add_alone(table::<Steady>()), rig.add_alone(table::<Steady>()), rig.add(table::<Gain>()));
    rig.set(a, 0, 0.25);
    rig.set(b, 0, 0.5);
    rig.set(gain, 0, 2.0);
    rig.link(a, gain);
    rig.link(b, gain);
    assert_eq!(level(&mut rig), 1.5);
}

#[test]
fn a_link_to_the_second_input_of_a_module_feeds_that_input_and_not_the_first() {
    // A gate lets its first input through while its second, the key, is loud enough.
    let mut rig = Rig::new();
    let (steady, gate) = (rig.add_alone(table::<Steady>()), rig.add(table::<noot_modules::Gate>()));
    rig.link(steady, gate);
    rig.set(gate, noot_modules::gate::LISTEN, 1.0);
    assert_eq!(level(&mut rig), 0.0, "nothing is linked to the key, so the gate is shut");

    let key = rig.add_alone(table::<Steady>());
    rig.edit(|e| e.add_link(LinkKind::Audio, (key, 0), (gate, noot_modules::gate::KEY)).unwrap());
    let open = level(&mut rig);
    assert!(open > 0.0, "the key opens the gate");
    rig.link(key, gate);
    assert_eq!(level(&mut rig), 2.0 * open, "linked to the first input, the same sound is let through as well");
}

#[test]
fn a_sound_at_the_key_input_of_a_compressor_turns_down_the_sound_that_goes_through_it() {
    use noot_modules::compressor;
    // A bass that is under the threshold of the compressor: -26 dB under -18 dB.
    let mut rig = Rig::new();
    let (bass, squeeze) = (rig.add_alone(table::<Steady>()), rig.add(table::<noot_modules::Compressor>()));
    rig.set(bass, 0, 0.05);
    rig.link(bass, squeeze);
    rig.set(squeeze, compressor::LISTEN, 1.0);
    assert_eq!(level(&mut rig), 0.05, "with nothing at the key, the bass is left alone");

    // A kick at full level is 18 dB over. At 4 to 1 it turns the bass down by 13.5 dB.
    let kick = rig.add_alone(table::<Steady>());
    rig.edit(|e| e.add_link(LinkKind::Audio, (kick, 0), (squeeze, compressor::KEY)).unwrap());
    let ducked = level(&mut rig);
    assert!((ducked - 0.0106).abs() < 0.001, "the bass came out at {ducked}");
}

#[test]
fn modules_run_in_the_order_of_their_links_however_they_were_added() {
    let mut rig = Rig::new();
    // Added last to first: the gain modules exist before the source that feeds them.
    let (second, first, source) =
        (rig.add(table::<Gain>()), rig.add_alone(table::<Gain>()), rig.add_alone(table::<Steady>()));
    rig.set(first, 0, 0.5);
    rig.set(second, 0, 0.5);
    rig.link(first, second);
    rig.link(source, first);
    assert_eq!(level(&mut rig), 0.25);
}

#[test]
fn a_loop_of_links_is_refused_and_the_old_sound_carries_on() {
    let mut rig = Rig::new();
    let (a, b) = (rig.add(table::<Gain>()), rig.add_alone(table::<Gain>()));
    let steady = rig.add(table::<Steady>());
    rig.link(a, b);
    assert_eq!(level(&mut rig), 1.0);

    rig.edit(|e| e.change_module(b, |m| m.name = "Echo".into()).unwrap());
    rig.link(b, a);
    let refused = rig.sync().unwrap_err();
    assert!(refused.starts_with("the links make a loop through"), "{refused}");
    assert_eq!(rig.run(1024)[1023], 1.0);
    let _ = steady;
}

#[test]
fn a_link_between_different_numbers_of_channels_is_refused() {
    let mut rig = Rig::new();
    rig.add(table::<MonoOut>());
    assert_eq!(rig.sync().unwrap_err(), "a link joins 1 channels to 2");
}

#[test]
fn a_module_of_a_kind_the_program_does_not_have_is_silent_and_the_rest_plays() {
    let mut rig = Rig::new();
    rig.add(table::<Steady>());
    let mystery = rig.edit(|e| e.add_module("someone.elses", "Mystery", vec![], 0, [0.0; 2]));
    rig.link(mystery, rig.out);
    rig.sync().unwrap();
    assert_eq!(rig.run(1024)[1023], 1.0);
}

#[test]
fn a_module_added_while_the_music_plays_fades_in_without_a_click() {
    let mut rig = Rig::new();
    rig.play();
    rig.add(table::<Steady>());
    rig.sync().unwrap();
    let sound = rig.run(1024);
    assert!(biggest_step(&sound) <= 1.0 / FADE as f32 + 1e-6, "the level rises a little each frame");
    assert_eq!(sound[0], 1.0 / FADE as f32, "starting on the very next frame");
    assert_eq!(sound[FADE..], [1.0; 1024 - FADE]);
}

#[test]
fn a_module_taken_away_while_the_music_plays_fades_out_first() {
    let mut rig = Rig::new();
    let steady = rig.add(table::<Steady>());
    rig.play();
    rig.edit(|e| e.remove_module(steady).unwrap());
    rig.sync().unwrap();
    let sound = rig.run(1024);
    assert!(biggest_step(&sound) <= 1.0 / FADE as f32 + 1e-6);
    assert_eq!(sound[FADE..], [0.0; 1024 - FADE]);
}

#[test]
fn a_change_of_link_volume_is_smooth() {
    let mut rig = Rig::new();
    let steady = rig.add_alone(table::<Steady>());
    let link = rig.link(steady, rig.out);
    rig.play();
    rig.edit(|e| e.set_link_volume(link, -12.0).unwrap());
    rig.sync().unwrap();
    let sound = rig.run(1024);
    assert!(biggest_step(&sound) <= 1.0 / FADE as f32 + 1e-6);
    assert!((sound[1023] - 0.251).abs() < 0.001);
}

#[test]
fn what_an_edit_does_not_touch_plays_on_exactly_as_it_would_have() {
    let play = |edit_half_way: bool| {
        let mut rig = Rig::new();
        let sine = rig.add(table::<Sine>());
        rig.rows(sine, 4, &[57, 60, 64, 69]);
        rig.play();
        let mut sound = rig.run(BEAT / 2);
        if edit_half_way {
            let other = rig.add_alone(table::<Steady>());
            rig.edit(|e| e.change_module(other, |m| m.name = "Not wired yet".into()).unwrap());
            rig.sync().unwrap();
        }
        sound.extend(rig.run(BEAT / 2));
        sound
    };
    assert!(play(true) == play(false));
}

#[test]
fn the_engine_takes_one_plan_at_a_time_and_says_when_it_is_busy() {
    let mut rig = Rig::new();
    assert_eq!(rig.sync(), Ok(true));
    rig.add(table::<Steady>());
    assert_eq!(rig.sync(), Ok(false), "the audio thread has not run since the last plan");
    rig.run(64);
    assert_eq!(rig.sync(), Ok(true));
    rig.run(1024);
    assert_eq!(rig.controller.telemetry().plans.load(Relaxed), 2);
}

/// Three steady sources at different levels into the output, to tell which are heard.
fn three_sources() -> (Rig, [u64; 3]) {
    let mut rig = Rig::new();
    let ids = [0.1, 0.2, 0.4].map(|level| {
        let id = rig.add(table::<Steady>());
        rig.set(id, 0, level);
        id
    });
    (rig, ids)
}

#[test]
fn a_muted_module_is_not_heard() {
    let (mut rig, [_, b, _]) = three_sources();
    assert!((level(&mut rig) - 0.7).abs() < 1e-6);
    rig.edit(|e| e.change_module(b, |m| m.mute = true).unwrap());
    assert!((level(&mut rig) - 0.5).abs() < 1e-6);
}

#[test]
fn solo_leaves_only_the_soloed_modules_to_be_heard() {
    let (mut rig, [a, b, _]) = three_sources();
    rig.edit(|e| e.change_module(b, |m| m.solo = true).unwrap());
    assert!((level(&mut rig) - 0.2).abs() < 1e-6);
    rig.edit(|e| e.change_module(a, |m| m.solo = true).unwrap());
    assert!((level(&mut rig) - 0.3).abs() < 1e-6, "two solos are heard together");
}

#[test]
fn soloing_an_effect_keeps_what_feeds_it() {
    let (mut rig, [a, _, _]) = three_sources();
    let effect = rig.add(table::<Gain>());
    rig.link(a, effect);
    assert!((level(&mut rig) - 0.8).abs() < 1e-6, "0.1 twice, once through the effect, with 0.2 and 0.4");

    rig.edit(|e| e.change_module(effect, |m| m.solo = true).unwrap());
    assert!((level(&mut rig) - 0.1).abs() < 1e-6, "only what goes through the effect");
}

#[test]
fn a_bypassed_effect_passes_its_input_straight_through() {
    let mut rig = Rig::new();
    let (source, effect) = (rig.add_alone(table::<Steady>()), rig.add(table::<Gain>()));
    rig.set(effect, 0, 0.5);
    rig.link(source, effect);
    assert_eq!(level(&mut rig), 0.5);

    rig.edit(|e| e.change_module(effect, |m| m.bypass = true).unwrap());
    rig.sync().unwrap();
    let sound = rig.run(1024);
    assert!(biggest_step(&sound) <= 0.5 / FADE as f32 + 1e-6, "crossing over smoothly");
    assert_eq!(sound[1023], 1.0);
}

#[test]
fn an_echo_that_was_bypassed_does_not_play_what_it_held_from_before_when_the_bypass_ends() {
    use noot_modules::{Delay, delay};
    let mut rig = Rig::new();
    let (source, echo) = (rig.add_alone(table::<Steady>()), rig.add(table::<Delay>()));
    rig.link(source, echo);
    // Only the echo is heard, once, half a second after the sound.
    for (param, to) in [(delay::TIME, 500.0), (delay::FEEDBACK, 0.0), (delay::MIX, 1.0)] {
        rig.set(echo, param, to);
    }
    rig.settle();
    // The sound stops, and the echo is bypassed while it still holds the last half second.
    rig.set(source, 0, 0.0);
    rig.edit(|e| e.change_module(echo, |m| m.bypass = true).unwrap());
    rig.settle();
    assert_eq!(peak(&rig.run(48_000)), 0.0, "bypassed, it lets the silence through");

    rig.edit(|e| e.change_module(echo, |m| m.bypass = false).unwrap());
    assert!(rig.sync().unwrap());
    assert_eq!(peak(&rig.run(48_000)), 0.0, "a second later that half second is over, and not kept for now");
}

#[test]
fn a_bypassed_module_with_more_outputs_is_silent_on_all_but_the_first() {
    let mut rig = Rig::new();
    let (source, splitter) = (rig.add_alone(table::<Steady>()), rig.add_alone(table::<noot_modules::Splitter>()));
    rig.link(source, splitter);
    // Only the second output of the splitter is heard, and the splitter is turned up.
    let out = rig.out;
    rig.edit(|e| e.add_link(LinkKind::Audio, (splitter, 1), (out, 0)).unwrap());
    rig.edit(|e| e.change_module(splitter, |m| m.volume = 6.0).unwrap());
    assert!((level(&mut rig) - 2.0).abs() < 0.01, "6 dB up");

    rig.edit(|e| e.change_module(splitter, |m| m.bypass = true).unwrap());
    assert_eq!(level(&mut rig), 0.0, "the sound that comes in leaves by the first output only");
}

#[test]
fn a_sample_that_is_not_a_number_goes_no_further_than_the_module_that_made_it() {
    let mut rig = Rig::new();
    let (breaks, delay) = (rig.add_alone(table::<Breaks>()), rig.add(table::<noot_modules::Delay>()));
    rig.link(breaks, delay);
    // Time for the echoes to build up to the level they stay at.
    rig.settle();
    rig.run(8 * BEAT);
    let before = level(&mut rig);
    assert!(before > 0.1);

    let note = LiveNote { module: breaks, on: true, key: 1, step: 60, velocity: 1.0, slot: 0, at: None, effect: None };
    rig.notes.push(note).unwrap();
    assert!(rig.run(4096).iter().all(|sample| sample.is_finite()));
    // The delay keeps what it is given and feeds it back: it would be broken from then on.
    rig.run(8 * BEAT);
    assert!((level(&mut rig) - before).abs() < 0.01, "the echoes are as they were");
}

#[test]
fn note_links_carry_nothing_yet() {
    let mut rig = Rig::new();
    let (steady, gain) = (rig.add_alone(table::<Steady>()), rig.add(table::<Gain>()));
    rig.edit(|e| e.add_link(LinkKind::Note, (steady, 0), (gain, 0)).unwrap());
    assert_eq!(level(&mut rig), 0.0);
}

/// The left and the right level a rig settles at.
fn sides(rig: &mut Rig) -> (f32, f32) {
    rig.settle();
    let frame = rig.stereo(1);
    (frame[0], frame[1])
}

/// A steady level into the sound card through one link. Returns (rig, source, link).
fn one_link() -> (Rig, Id, Id) {
    let mut rig = Rig::new();
    let steady = rig.add_alone(table::<Steady>());
    let link = rig.link(steady, rig.out);
    (rig, steady, link)
}

/// Frames of sound for a length of time in milliseconds.
fn ms(ms: usize) -> usize {
    ms * RATE as usize / 1000
}

#[test]
fn a_link_is_panned_by_turning_the_other_side_down() {
    let (mut rig, _, link) = one_link();
    assert_eq!(sides(&mut rig), (1.0, 1.0), "the middle leaves both sides as they are");
    rig.edit(|e| e.change_link(link, |l| l.pan = -0.5).unwrap());
    assert_eq!(sides(&mut rig), (1.0, 0.5));
    rig.edit(|e| e.change_link(link, |l| l.pan = 1.0).unwrap());
    assert_eq!(sides(&mut rig), (0.0, 1.0), "all of it on the right");
}

#[test]
fn a_muted_link_is_silent_and_its_sound_goes_and_comes_back_smoothly() {
    let (mut rig, _, link) = one_link();
    rig.play();
    for (muted, ends_at) in [(true, 0.0), (false, 1.0)] {
        rig.edit(|e| e.change_link(link, |l| l.muted = muted).unwrap());
        rig.sync().unwrap();
        let sound = rig.run(1024);
        assert!(biggest_step(&sound) <= 1.0 / FADE as f32 + 1e-6);
        assert_eq!(sound[1023], ends_at);
    }
}

/// `one_link` with a gate on the link that shuts below -40 dB, which is a level of 0.01.
fn gated(release: f32) -> (Rig, Id, Id) {
    let (mut rig, steady, link) = one_link();
    rig.edit(|e| e.change_link(link, |l| l.gate = Some(Gate { level: -40.0, release })).unwrap());
    (rig, steady, link)
}

#[test]
fn the_gate_of_a_link_shuts_while_the_sound_is_below_its_level() {
    let (mut rig, steady, link) = gated(10.0);
    rig.set(steady, 0, 0.5);
    assert_eq!(level(&mut rig), 0.5, "sound above the level passes just as it is");
    assert!(!rig.controller.shut(link));

    rig.set(steady, 0, 0.005);
    rig.settle();
    rig.run(ms(200));
    assert_eq!(rig.run(1)[0], 0.0, "nothing at all gets through a shut gate");
    assert!(rig.controller.shut(link), "the screen can see that it is shut");

    rig.set(steady, 0, 0.5);
    assert_eq!(level(&mut rig), 0.5, "and it opens when the sound comes back");
    assert!(!rig.controller.shut(link));
}

#[test]
fn a_gate_opens_with_a_short_fade_and_not_a_click() {
    let (mut rig, steady, _) = gated(10.0);
    rig.set(steady, 0, 0.0);
    rig.settle();
    rig.run(ms(200));
    rig.set(steady, 0, 0.5);
    rig.sync().unwrap();
    let sound = rig.run(ms(20));
    assert!(biggest_step(&sound) < 0.06, "the sound came in at {} a frame", biggest_step(&sound));
    assert_eq!(sound[ms(20) - 1], 0.5, "it is fully open a few milliseconds later");
}

#[test]
fn a_gate_takes_its_release_time_to_shut() {
    let after_the_sound_drops = |release: f32| {
        let (mut rig, steady, _) = gated(release);
        rig.set(steady, 0, 0.5);
        rig.settle();
        rig.set(steady, 0, 0.005);
        rig.sync().unwrap();
        rig.run(ms(150))[ms(150) - 1]
    };
    assert_eq!(after_the_sound_drops(10.0), 0.0, "a quick gate has shut");
    let slow = after_the_sound_drops(1000.0);
    assert!((0.002..0.005).contains(&slow), "a slow one is still shutting: {slow}");
}

#[test]
fn a_gate_stays_open_through_a_low_note_whose_wave_dips_below_its_level() {
    let low_note = |gate: Option<Gate>| {
        let mut rig = Rig::new();
        let sine = rig.add_alone(table::<Sine>());
        let link = rig.link(sine, rig.out);
        rig.edit(|e| e.change_link(link, |l| l.gate = gate).unwrap());
        // The A at 55 Hz, held.
        rig.rows(sine, 1, &[33]);
        rig.play();
        rig.run(ms(100));
        rig.run(ms(200))
    };
    let (plain, gated) = (low_note(None), low_note(Some(Gate { level: -20.0, release: 50.0 })));
    assert!(peak(&plain) > 0.4);
    assert!(plain == gated, "the wave crosses zero 110 times a second, and the gate does not follow it down");
}

#[test]
fn a_gate_that_is_switched_off_while_shut_lets_the_sound_back_smoothly() {
    let (mut rig, steady, link) = gated(10.0);
    rig.set(steady, 0, 0.005);
    rig.settle();
    rig.run(ms(200));
    assert_eq!(rig.run(1)[0], 0.0);

    rig.edit(|e| e.change_link(link, |l| l.gate = None).unwrap());
    rig.sync().unwrap();
    let sound = rig.run(ms(20));
    assert!(biggest_step(&sound) < 0.0006, "the sound came back at {} a frame", biggest_step(&sound));
    assert_eq!(sound[ms(20) - 1], 0.005);
}

#[test]
fn the_limiter_of_a_link_lets_nothing_past_its_ceiling() {
    let (mut rig, steady, link) = one_link();
    rig.edit(|e| e.change_link(link, |l| l.dynamics = Some(Dynamics::Limiter { ceiling: -6.0 })).unwrap());
    rig.set(steady, 0, 0.25);
    assert_eq!(level(&mut rig), 0.25, "sound below the ceiling passes just as it is");

    // The sound jumps to full level from one frame to the next.
    rig.set(steady, 0, 1.0);
    rig.sync().unwrap();
    let sound = rig.run(ms(50));
    let ceiling = 0.5012;
    assert!(peak(&sound) <= ceiling, "not even the first frame gets past: {}", peak(&sound));
    assert!((sound[ms(50) - 1] - ceiling).abs() < 0.0005, "it is held at -6 dB");
}

#[test]
fn the_compressor_of_a_link_turns_down_what_is_over_its_threshold_by_its_ratio() {
    let (mut rig, steady, link) = one_link();
    let four_to_one = Dynamics::Compressor { threshold: -20.0, ratio: 4.0, makeup: 0.0 };
    rig.edit(|e| e.change_link(link, |l| l.dynamics = Some(four_to_one)).unwrap());
    rig.set(steady, 0, 0.05);
    assert_eq!(level(&mut rig), 0.05, "-26 dB is under the threshold and passes just as it is");

    rig.set(steady, 0, 1.0);
    rig.settle();
    rig.run(ms(300));
    let db = 20.0 * rig.run(1)[0].log10();
    assert!((db - -15.0).abs() < 0.05, "0 dB is 20 dB over, and comes out 5 dB over: {db} dB");
}

#[test]
fn the_volume_of_a_link_comes_after_its_gate_and_its_limiter() {
    // Turned well down, the sound is far below the level of the gate. The gate judged it
    // before it was turned down, so it still passes.
    let (mut rig, steady, link) = gated(10.0);
    rig.set(steady, 0, 0.5);
    rig.edit(|e| e.set_link_volume(link, -40.0).unwrap());
    rig.settle();
    rig.run(ms(300));
    assert!((rig.run(1)[0] - 0.005).abs() < 0.00001);

    // Turned up by 6 dB, what the limiter held at -6 dB comes out at full level.
    let (mut rig, _, link) = one_link();
    rig.edit(|e| {
        e.change_link(link, |l| (l.dynamics, l.volume) = (Some(Dynamics::Limiter { ceiling: -6.0 }), 6.0)).unwrap()
    });
    rig.settle();
    rig.run(ms(300));
    assert!((rig.run(1)[0] - 1.0).abs() < 0.001);
}

/// Clicks on every beat that reach the sound card two ways: straight, and through a module
/// whose output is `LATE` frames late. Returns the rig and the two links into the output.
fn two_ways_to_the_output() -> (Rig, Id, Id) {
    let mut rig = Rig::new();
    let clicks = rig.add_alone(table::<Clicks>());
    let late = rig.add_alone(table::<Late>());
    let straight = rig.link(clicks, rig.out);
    rig.link(clicks, late);
    let through = rig.link(late, rig.out);
    rig.rows(clicks, 1, &[60]);
    (rig, straight, through)
}

#[test]
fn a_shorter_way_into_a_module_is_held_back_so_that_both_ways_arrive_together() {
    let (mut rig, _, _) = two_ways_to_the_output();
    assert!(rig.sync().unwrap());
    assert_eq!(rig.controller.made_up(), LATE, "the sound card hears everything this many frames late");
    rig.run(1024);
    rig.controller.play(0);
    let sound = rig.run(2 * BEAT);
    assert_eq!(clicks(&sound), [LATE, BEAT + LATE], "one click a beat, not two a little apart");
    assert_eq!(sound[LATE], 2.0, "the two ways add up on the same frame");
}

#[test]
fn nothing_is_held_back_where_no_module_is_late() {
    let mut rig = Rig::new();
    let source = rig.add(table::<Clicks>());
    rig.rows(source, 1, &[60]);
    rig.play();
    assert_eq!(rig.controller.made_up(), 0);
    assert_eq!(clicks(&rig.run(BEAT)), [0]);
}

#[test]
fn late_modules_one_after_another_add_up() {
    let mut rig = Rig::new();
    let source = rig.add(table::<Clicks>());
    let (first, second) = (rig.add_alone(table::<Late>()), rig.add_alone(table::<Late>()));
    rig.link(source, first);
    rig.link(first, second);
    rig.link(second, rig.out);
    rig.rows(source, 1, &[60]);
    rig.play();
    assert_eq!(rig.controller.made_up(), 2 * LATE);
    let sound = rig.run(BEAT);
    assert_eq!((clicks(&sound), sound[2 * LATE]), (vec![2 * LATE], 2.0));
}

#[test]
fn two_outputs_are_lined_up_with_each_other_at_the_sound_card() {
    let mut rig = Rig::new();
    let source = rig.add(table::<Clicks>());
    let late = rig.add_alone(table::<Late>());
    let second_out = rig.add_alone(table::<noot_modules::Out>());
    rig.link(source, late);
    rig.link(late, second_out);
    rig.rows(source, 1, &[60]);
    rig.play();
    let sound = rig.run(BEAT);
    assert_eq!((clicks(&sound), sound[LATE]), (vec![LATE], 2.0));
}

#[test]
fn a_way_in_that_comes_to_be_held_back_changes_over_without_a_click() {
    // A steady level straight to the output. Then a late way to the output is added beside
    // it, so the straight way has to be held back from then on.
    let mut rig = Rig::new();
    let steady = rig.add(table::<Steady>());
    rig.play();
    let late = rig.add_alone(table::<Late>());
    rig.link(steady, late);
    rig.link(late, rig.out);
    rig.sync().unwrap();
    let sound = rig.run(4096);
    // Three links fade in at once at the most: the two into the output, and the one into the
    // late module, whose fade comes out of it as the other two are still going.
    assert!(biggest_step(&sound) <= 3.0 / FADE as f32, "the biggest step was {}", biggest_step(&sound));
    assert_eq!(sound[4095], 2.0, "both ways are heard in the end");
}

#[test]
fn a_held_back_link_that_was_muted_has_nothing_old_in_it_when_it_is_heard_again() {
    let (mut rig, straight, _) = two_ways_to_the_output();
    rig.play();
    rig.run(BEAT / 2);
    rig.edit(|e| e.change_link(straight, |l| l.muted = true).unwrap());
    rig.settle();
    // The next click goes by while the link is muted. It is not kept for later.
    rig.run(BEAT);
    rig.edit(|e| e.change_link(straight, |l| l.muted = false).unwrap());
    rig.sync().unwrap();
    let sound = rig.run(BEAT / 4);
    assert_eq!(peak(&sound), 0.0, "no click falls in this quarter of a beat");
}

#[test]
fn a_late_module_that_is_bypassed_passes_its_input_through_just_as_late() {
    // Otherwise the way through it would come to be early, and the two ways a little apart.
    let (mut rig, _, through) = two_ways_to_the_output();
    let late = rig.doc.links.iter().find(|l| l.id == through).unwrap().from;
    rig.edit(|e| e.change_module(late, |m| m.bypass = true).unwrap());
    rig.play();
    rig.run(4 * BEAT);
    let sound = rig.run(BEAT);
    assert_eq!((clicks(&sound), sound[LATE]), (vec![LATE], 2.0));
}

// ---- A module's own volume and pan: its fader in the mixer view

#[test]
fn a_module_puts_out_sound_at_its_own_volume_whatever_its_links_do() {
    let (mut rig, steady, link) = one_link();
    rig.edit(|e| e.change_module(steady, |m| m.volume = -6.0206).unwrap());
    let half = sides(&mut rig);
    assert!((half.0 - 0.5).abs() < 1e-4 && (half.1 - 0.5).abs() < 1e-4, "{half:?}");

    // The volume of the link is a second one, after it.
    rig.edit(|e| e.set_link_volume(link, -6.0206).unwrap());
    assert!((sides(&mut rig).0 - 0.25).abs() < 1e-4);
}

#[test]
fn a_module_at_the_bottom_of_its_fader_is_not_heard_at_all() {
    let (mut rig, steady, _) = one_link();
    rig.edit(|e| e.change_module(steady, |m| m.volume = noot_doc::SILENT).unwrap());
    assert_eq!(sides(&mut rig), (0.0, 0.0));
}

#[test]
fn a_module_is_panned_by_turning_down_the_side_it_is_moved_away_from() {
    let (mut rig, steady, _) = one_link();
    rig.edit(|e| e.change_module(steady, |m| m.pan = -0.5).unwrap());
    assert_eq!(sides(&mut rig), (1.0, 0.5), "half way to the left");
    rig.edit(|e| e.change_module(steady, |m| m.pan = 1.0).unwrap());
    assert_eq!(sides(&mut rig), (0.0, 1.0), "all the way to the right");
}

#[test]
fn moving_the_fader_of_a_module_never_clicks() {
    let (mut rig, steady, _) = one_link();
    rig.settle();
    rig.edit(|e| e.change_module(steady, |m| m.volume = noot_doc::SILENT).unwrap());
    rig.sync().unwrap();
    let sound = rig.run(1024);
    assert!(biggest_step(&sound) <= 1.0 / FADE as f32 + 1e-6, "the biggest step was {}", biggest_step(&sound));
    assert_eq!(sound[1023], 0.0);
}

#[test]
fn a_module_with_one_channel_out_follows_its_volume_and_not_its_pan() {
    let mut rig = Rig::new();
    let mono = rig.add_alone(table::<MonoOut>());
    rig.edit(|e| e.change_module(mono, |m| (m.volume, m.pan) = (-6.0206, -1.0)).unwrap());
    rig.sync().unwrap();
    rig.run(256);
    let [left, right] = rig.controller.peaks(mono);
    assert!((left - 0.5).abs() < 1e-4 && left == right, "one channel is shown on both sides: {left} {right}");
}

#[test]
fn the_meter_of_a_module_reads_each_side_after_its_volume_and_pan() {
    let (mut rig, steady, _) = one_link();
    rig.edit(|e| e.change_module(steady, |m| m.pan = 0.5).unwrap());
    rig.settle();
    rig.controller.peaks(steady);
    rig.run(256);
    assert_eq!(rig.controller.peaks(steady), [0.5, 1.0]);
}

// ---- What the sound card is sent, kept for the meters

#[test]
fn what_the_sound_card_is_sent_can_be_picked_up_afterwards_for_the_meters() {
    let (mut rig, steady, _) = one_link();
    rig.edit(|e| e.change_module(steady, |m| m.pan = -0.5).unwrap());
    rig.settle();
    let mut heard = Vec::new();
    rig.controller.heard(&mut heard);
    heard.clear();

    let sent = rig.stereo(300);
    rig.controller.heard(&mut heard);
    assert_eq!(heard, sent, "left and right in turn, as the sound card had them");
    assert_eq!(&heard[..2], [1.0, 0.5]);

    heard.clear();
    rig.controller.heard(&mut heard);
    assert!(heard.is_empty(), "it is given once");
}

#[test]
fn no_more_than_the_last_two_seconds_are_kept_for_the_meters() {
    let (mut rig, _, _) = one_link();
    rig.run(3 * RATE as usize);
    let mut heard = Vec::new();
    rig.controller.heard(&mut heard);
    assert!(heard.len() <= 2 * 2 * RATE as usize, "{} samples", heard.len());
    assert!(heard.len() > 2 * RATE as usize, "and most of two seconds is");
}
