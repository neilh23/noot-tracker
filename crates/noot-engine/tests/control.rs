//! What moves a parameter besides its knob: control links from modulators, and the parameter
//! columns of patterns.
// Tests are not real-time code.
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

mod common;

use common::*;
use noot_doc::{Control, Curve, Id, KNOB_TOP, Line, LinkKind, ParamColumn};
use noot_module_api::table;

// In a debug build, any allocation inside `assert_no_alloc` aborts the test run.
#[cfg(debug_assertions)]
#[global_allocator]
static ALLOC: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

/// The only parameter of `Steady` (its level, from -1 to 1) and of `Gain` (from 0 to 2).
const PARAM: usize = 0;

/// A steady level of 1 through a gain that is set to 1, and a modulator that is not linked
/// to anything yet. The modulator is a steady level too, of 0. What is heard is the gain.
/// Returns (rig, modulator, gain).
fn a_gain_and_a_modulator() -> (Rig, Id, Id) {
    let mut rig = Rig::new();
    let (source, gain) = (rig.add_alone(table::<Steady>()), rig.add(table::<Gain>()));
    rig.link(source, gain);
    let modulator = rig.add_alone(table::<Steady>());
    rig.set(modulator, PARAM, 0.0);
    (rig, modulator, gain)
}

/// A control link from the output of a module to the parameter of another.
fn control(rig: &mut Rig, from: Id, to: Id) -> Id {
    rig.edit(|e| e.add_link(LinkKind::Control, (from, 0), (to, PARAM)).unwrap())
}

/// The level a rig settles at.
fn level(rig: &mut Rig) -> f32 {
    rig.settle();
    rig.run(1)[0]
}

/// What the gain is moved to by a modulator at this level, through a link with these settings.
fn moved_to(modulator_at: f32, settings: Control) -> f32 {
    let (mut rig, modulator, gain) = a_gain_and_a_modulator();
    let link = control(&mut rig, modulator, gain);
    rig.edit(|e| e.change_link(link, |l| l.control = Some(settings)).unwrap());
    rig.set(modulator, PARAM, modulator_at);
    level(&mut rig)
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-5
}

#[test]
fn a_modulator_moves_a_parameter_away_from_its_base_value_and_does_not_change_the_base() {
    let (mut rig, modulator, gain) = a_gain_and_a_modulator();
    let link = control(&mut rig, modulator, gain);
    assert_eq!(level(&mut rig), 1.0, "a modulator at 0 leaves the parameter where it is set");

    rig.set(modulator, PARAM, 0.5);
    assert!(close(level(&mut rig), 1.5), "at a half it is half of the way to the top of its range");
    rig.set(modulator, PARAM, -1.0);
    assert_eq!(level(&mut rig), 0.0, "at -1 it is at the bottom");
    assert_eq!(rig.doc.module(gain).unwrap().params[PARAM], 1.0, "the project still holds the base value");

    rig.edit(|e| e.remove_link(link).unwrap());
    assert_eq!(level(&mut rig), 1.0, "with the link gone the parameter is back at its base value");
}

#[test]
fn a_control_link_carries_no_sound() {
    let mut rig = Rig::new();
    let (steady, gain) = (rig.add_alone(table::<Steady>()), rig.add(table::<Gain>()));
    control(&mut rig, steady, gain);
    assert_eq!(level(&mut rig), 0.0);
}

#[test]
fn each_control_link_has_a_range_a_multiplier_and_a_curve_of_its_own() {
    let whole = Control { min: 0.0, max: 2.0, multiplier: 1.0, curve: Curve::Linear };
    assert!(close(moved_to(1.0, whole), 2.0));

    let narrow = Control { min: 0.75, max: 1.5, ..whole };
    assert!(close(moved_to(1.0, narrow), 1.5), "up to the top of the range of the link");
    assert!(close(moved_to(-1.0, narrow), 0.75), "and down to the bottom of it");
    assert!(close(moved_to(0.0, narrow), 1.0), "from the base value, which is between them");

    assert!(close(moved_to(1.0, Control { multiplier: 0.25, ..whole }), 1.25), "a quarter of the way");
    assert!(close(moved_to(1.0, Control { multiplier: -0.25, ..whole }), 0.75), "below 0, the other way");

    let at_a_half = |curve| moved_to(0.5, Control { curve, ..whole });
    assert!(close(at_a_half(Curve::Linear), 1.5));
    assert!(close(at_a_half(Curve::Exp), 1.25), "slow to start");
    assert!(close(at_a_half(Curve::Log), 1.75), "fast to start");
    assert!(close(at_a_half(Curve::S), 1.5), "slow at both ends, and half of the way in the middle");
    assert!(close(moved_to(0.25, Control { curve: Curve::S, ..whole }), 1.15625));
}

#[test]
fn the_links_into_one_parameter_add_up() {
    let (mut rig, first, gain) = a_gain_and_a_modulator();
    let second = rig.add_alone(table::<Steady>());
    rig.set(first, PARAM, 0.25);
    rig.set(second, PARAM, 0.5);
    control(&mut rig, first, gain);
    control(&mut rig, second, gain);
    assert!(close(level(&mut rig), 1.75));
}

#[test]
fn a_muted_modulator_and_a_muted_link_move_nothing() {
    let (mut rig, modulator, gain) = a_gain_and_a_modulator();
    let link = control(&mut rig, modulator, gain);
    rig.set(modulator, PARAM, 0.5);
    assert!(close(level(&mut rig), 1.5));

    rig.edit(|e| e.change_link(link, |l| l.muted = true).unwrap());
    assert_eq!(level(&mut rig), 1.0);
    rig.edit(|e| e.change_link(link, |l| l.muted = false).unwrap());
    rig.edit(|e| e.change_module(modulator, |m| m.mute = true).unwrap());
    assert_eq!(level(&mut rig), 1.0);
}

#[test]
fn a_modulator_runs_before_what_it_moves_however_they_were_added() {
    // The gain was added before the modulator, and no sound goes from one to the other.
    let (mut rig, modulator, gain) = a_gain_and_a_modulator();
    control(&mut rig, modulator, gain);
    assert_eq!(level(&mut rig), 1.0);

    rig.set(modulator, PARAM, 0.5);
    assert!(rig.sync().unwrap());
    assert!(close(rig.run(1)[0], 1.5), "the gain has the new value in the very chunk the modulator makes it");
}

#[test]
fn control_links_may_go_round_in_a_ring() {
    let mut rig = Rig::new();
    let (a, b) = (rig.add(table::<Steady>()), rig.add_alone(table::<Steady>()));
    rig.set(a, PARAM, 0.0);
    rig.set(b, PARAM, 0.5);
    control(&mut rig, a, b);
    control(&mut rig, b, a);
    // B puts out a half, which takes A half of the way up from 0. A then takes B further up,
    // and so on round, a chunk at a time, until both are at the top.
    assert!(rig.sync().is_ok(), "a ring of control links is not a loop of sound");
    rig.run(2048);
    assert!(close(level(&mut rig), 1.0));
}

#[test]
fn a_module_can_move_a_parameter_of_its_own_and_reads_itself_a_chunk_late() {
    let mut rig = Rig::new();
    let steady = rig.add(table::<Steady>());
    rig.set(steady, PARAM, 0.5);
    control(&mut rig, steady, steady);
    assert!(rig.sync().unwrap());
    // Each chunk of 64 frames it goes up from a half by half of what it put out in the chunk
    // before, which was nothing at first.
    let mut chunk_by_chunk = Vec::new();
    for _ in 0..3 {
        rig.run(64);
        chunk_by_chunk.push(rig.controller.value(steady, PARAM).unwrap());
    }
    assert_eq!(chunk_by_chunk, [0.5, 0.75, 0.875]);
    assert!(close(level(&mut rig), 1.0), "and it ends at the top");
}

#[test]
fn what_a_parameter_has_been_moved_to_can_be_read_for_the_screen() {
    let (mut rig, modulator, gain) = a_gain_and_a_modulator();
    control(&mut rig, modulator, gain);
    rig.set(modulator, PARAM, 0.5);
    assert!(rig.sync().unwrap());
    assert_eq!(rig.controller.value(gain, PARAM), None, "nothing until the module has run");

    rig.run(64);
    assert!(close(rig.controller.value(gain, PARAM).unwrap(), 1.5));
    assert_eq!(rig.controller.value(modulator, PARAM), Some(0.5), "a parameter nothing moves is at its base value");
}

#[test]
fn what_a_meter_of_a_module_reads_can_be_asked_for_the_screen() {
    let (mut rig, _, gain) = a_gain_and_a_modulator();
    rig.set(gain, PARAM, 0.5);
    rig.settle();
    assert_eq!(rig.controller.read(gain, 0), 0.5);
    assert_eq!(rig.controller.read(gain, 0), 0.0, "what it has read since it was last asked: nothing");

    rig.set(gain, PARAM, 1.5);
    rig.settle();
    rig.set(gain, PARAM, 0.25);
    rig.settle();
    assert_eq!(rig.controller.read(gain, 0), 1.5, "the most it read, so that a short peak is not missed");
    assert_eq!(rig.controller.read(gain, 1), 0.0, "a meter it does not have reads nothing");
}

#[test]
fn a_bypassed_module_reads_nothing_on_its_meters() {
    let (mut rig, _, gain) = a_gain_and_a_modulator();
    rig.edit(|e| e.change_module(gain, |m| m.bypass = true).unwrap());
    rig.settle();
    rig.controller.read(gain, 0);
    rig.run(64);
    assert_eq!(rig.controller.read(gain, 0), 0.0);
}

#[test]
fn how_far_the_output_of_a_module_swings_can_be_asked_for_the_screen() {
    let (mut rig, modulator, gain) = a_gain_and_a_modulator();
    rig.set(modulator, PARAM, -0.5);
    assert!(rig.sync().unwrap());
    assert_eq!(rig.controller.swing(modulator), None, "nothing until the module has run");

    rig.run(64);
    rig.set(modulator, PARAM, 0.25);
    rig.settle();
    assert_eq!(rig.controller.swing(modulator), Some([-0.5, 0.25]), "the lowest and the highest it has been");
    assert_eq!(rig.controller.swing(modulator), None, "since it was last asked");
    assert_eq!(rig.controller.swing(gain), None, "a module whose wave is not drawn has none");
}

#[test]
fn a_time_that_is_held_in_beats_is_moved_from_where_the_tempo_puts_it() {
    use noot_modules::delay::TIME;
    let mut rig = Rig::new();
    let delay = rig.add(table::<noot_modules::Delay>());
    let modulator = rig.add_alone(table::<Steady>());
    rig.hold(delay, TIME, 1.0);
    let link = rig.edit(|e| e.add_link(LinkKind::Control, (modulator, 0), (delay, TIME)).unwrap());
    let down_to_125_ms = Control { min: 125.0, max: 500.0, multiplier: 1.0, curve: Curve::Linear };
    rig.edit(|e| e.change_link(link, |l| l.control = Some(down_to_125_ms)).unwrap());

    rig.set(modulator, PARAM, 0.0);
    rig.settle();
    let near = |ms: f32| (rig.controller.value(delay, TIME).unwrap() - ms).abs() < 0.01;
    assert!(near(500.0), "one beat at 120 beats a minute");
    rig.set(modulator, PARAM, -1.0);
    rig.settle();
    let near = |ms: f32| (rig.controller.value(delay, TIME).unwrap() - ms).abs() < 0.01;
    assert!(near(125.0), "and down from there");
}

/// A steady level of a half that is heard, and a pattern of four beats, one row to the beat,
/// with a parameter column for the level: the top of the knob on the second row and the
/// bottom of it on the third. The pattern is the steady level's own, or that of another
/// module. Returns (rig, the steady level, pattern).
fn a_column_for_the_level(of_another_module: bool) -> (Rig, Id, Id) {
    let mut rig = Rig::new();
    let steady = rig.add(table::<Steady>());
    rig.set(steady, PARAM, 0.5);
    let player = if of_another_module { rig.add_alone(table::<Clicks>()) } else { steady };
    let pattern = rig.pattern(player, 4, 1, &[]);
    let column = ParamColumn { module: steady, param: PARAM, cells: [(1, KNOB_TOP), (2, 0)].into() };
    rig.edit(|e| e.change_pattern(pattern, |p| p.columns.push(column)).unwrap());
    (rig, steady, pattern)
}

/// The level at the start of each beat, for a number of beats.
fn beat_by_beat(rig: &mut Rig, beats: usize) -> Vec<f32> {
    rig.run(beats * BEAT).iter().step_by(BEAT).copied().collect()
}

#[test]
fn a_parameter_column_sets_a_parameter_at_its_row_and_it_stays_there() {
    let (mut rig, ..) = a_column_for_the_level(false);
    rig.play();
    // The second time round nothing is written on the first row, so the level stays.
    assert_eq!(beat_by_beat(&mut rig, 6), [0.5, 1.0, -1.0, -1.0, -1.0, 1.0]);
}

#[test]
fn a_parameter_column_can_set_a_parameter_of_another_module() {
    let (mut rig, ..) = a_column_for_the_level(true);
    rig.play();
    assert_eq!(beat_by_beat(&mut rig, 3), [0.5, 1.0, -1.0]);
}

#[test]
fn turning_the_knob_takes_the_parameter_back_from_the_pattern_and_other_changes_do_not() {
    let (mut rig, steady, _) = a_column_for_the_level(false);
    rig.play();
    rig.run(3 * BEAT);
    assert_eq!(rig.run(1)[0], -1.0, "where the pattern put it");

    rig.add_alone(table::<Gain>());
    assert_eq!(level(&mut rig), -1.0, "the project has changed, but not this parameter");

    rig.set(steady, PARAM, 0.25);
    assert_eq!(level(&mut rig), 0.25, "whoever wrote last has it");
}

#[test]
fn in_the_song_a_parameter_column_is_played_where_its_block_sits() {
    let (mut rig, _, pattern) = a_column_for_the_level(false);
    rig.block(pattern, 2, 4);
    rig.play_song();
    assert_eq!(beat_by_beat(&mut rig, 5), [0.5, 0.5, 0.5, 1.0, -1.0]);
}

#[test]
fn a_parameter_column_is_swung_with_the_rows_of_its_pattern() {
    let (mut rig, _, pattern) = a_column_for_the_level(false);
    rig.edit(|e| e.change_pattern(pattern, |p| p.swing = Some(25)).unwrap());
    rig.play();
    let sound = rig.run(2 * BEAT);
    // The second row of the pair is late by a quarter of the pair, which is half a beat. A
    // parameter changes at the start of the chunk of 64 frames that its row falls in.
    let chunk = (BEAT + BEAT / 2) / 64 * 64;
    assert_eq!((sound[chunk - 1], sound[chunk]), (0.5, 1.0));
}

// ---- Lines drawn in a pattern

/// A steady level of 0 that is heard, with a pattern of four beats and a line drawn in it
/// for the level: from the bottom of the knob at the start, up to the top at beat 2, and
/// half way back down by beat 3. Returns (rig, the steady level, pattern).
fn a_line_for_the_level() -> (Rig, Id, Id) {
    let mut rig = Rig::new();
    let steady = rig.add(table::<Steady>());
    rig.set(steady, PARAM, 0.0);
    let pattern = rig.pattern(steady, 4, 1, &[]);
    let beat = noot_core::TICKS_PER_BEAT;
    let line = Line { param: PARAM, points: vec![(0, 0.0), (2 * beat, 1.0), (3 * beat, 0.5)] };
    rig.edit(|e| e.change_pattern(pattern, |p| p.lines.push(line)).unwrap());
    (rig, steady, pattern)
}

/// The level every half beat, for a number of beats.
fn half_beat_by_half_beat(rig: &mut Rig, beats: usize) -> Vec<f32> {
    rig.run(beats * BEAT).iter().step_by(BEAT / 2).copied().collect()
}

/// A line is followed a chunk at a time, so the level is right to within what the line
/// moves in a chunk.
fn follows(heard: &[f32], drawn: &[f32]) -> bool {
    heard.len() == drawn.len() && heard.iter().zip(drawn).all(|(a, b)| (a - b).abs() < 0.005)
}

#[test]
fn a_parameter_follows_a_line_drawn_in_the_pattern_from_corner_to_corner() {
    let (mut rig, ..) = a_line_for_the_level();
    rig.play();
    // The level goes from -1 to 1, so the bottom of the knob is -1 and half way up is 0.
    let heard = half_beat_by_half_beat(&mut rig, 4);
    assert!(follows(&heard, &[-1.0, -0.5, 0.0, 0.5, 1.0, 0.5, 0.0, 0.0]), "{heard:?}");
}

#[test]
fn the_line_starts_again_each_time_the_pattern_does() {
    let (mut rig, ..) = a_line_for_the_level();
    rig.play();
    rig.run(4 * BEAT);
    let heard = half_beat_by_half_beat(&mut rig, 1);
    assert!(follows(&heard, &[-1.0, -0.5]), "{heard:?}");
}

#[test]
fn in_the_song_a_line_is_followed_where_the_block_of_its_pattern_sits() {
    let (mut rig, _, pattern) = a_line_for_the_level();
    rig.block(pattern, 1, 2);
    rig.play_song();
    // Nothing moves the level before the block. The block plays the first two beats of the
    // line, and after it the level stays where the line left it.
    let heard = half_beat_by_half_beat(&mut rig, 4);
    assert!(follows(&heard, &[0.0, 0.0, -1.0, -0.5, 0.0, 0.5, 1.0, 1.0]), "{heard:?}");
}

#[test]
fn a_modulator_still_moves_a_parameter_from_where_the_line_puts_it() {
    let (mut rig, steady, _) = a_line_for_the_level();
    let modulator = rig.add_alone(table::<Steady>());
    rig.set(modulator, PARAM, 0.5);
    let link = control(&mut rig, modulator, steady);
    let settings = Control { min: -1.0, max: 1.0, multiplier: 1.0, curve: Curve::Linear };
    rig.edit(|e| e.change_link(link, |l| l.control = Some(settings)).unwrap());
    rig.play();
    // Half of the way from the line to the top: from -1 that is 0, from -0.5 it is 0.25, and
    // from 0 it is 0.5.
    let heard = half_beat_by_half_beat(&mut rig, 2);
    assert!(follows(&heard[..3], &[0.0, 0.25, 0.5]), "{heard:?}");
}
