//! Playing: patterns, notes by hand, the transport, and what the engine reports.
// Tests are not real-time code.
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

mod common;

use common::*;
use noot_core::TICKS_PER_BEAT;
use noot_doc::{Cell, Effect, Note};
use noot_engine::{LiveNote, MAX_EVENTS, offline};
use noot_module_api::{Module, table};
use noot_modules::{Sampler, Sine, Synth, sampler, sine};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;

// In a debug build, any allocation inside `assert_no_alloc` aborts the test run.
#[cfg(debug_assertions)]
#[global_allocator]
static ALLOC: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

#[test]
fn nothing_plays_until_the_song_is_started() {
    let mut rig = Rig::new();
    let clicks = rig.add(table::<Clicks>());
    rig.rows(clicks, 4, &[60, 60]);
    rig.sync().unwrap();
    assert_eq!(peak(&rig.run(BEAT)), 0.0);
    assert!(!rig.controller.telemetry().playing.load(Relaxed));

    rig.controller.play(0);
    assert_eq!(clicks_in(&rig.run(BEAT / 2)), [0, 6000]);
    assert!(rig.controller.telemetry().playing.load(Relaxed));
}

/// The frames of the clicks at full level.
fn clicks_in(sound: &[f32]) -> Vec<usize> {
    sound.iter().enumerate().filter(|(_, s)| **s > 0.99).map(|(i, _)| i).collect()
}

#[test]
fn a_note_starts_on_the_exact_frame_of_its_row() {
    let mut rig = Rig::new();
    let clicks = rig.add(table::<Clicks>());
    rig.pattern(clicks, 16, 4, &[(0, 0, note(60)), (0, 3, note(60)), (0, 10, note(60))]);
    rig.play();
    // 4 rows to the beat at 120 beats a minute: 6000 frames to the row.
    assert_eq!(clicks_in(&rig.run(4 * BEAT)), [0, 18_000, 60_000]);
}

#[test]
fn a_pattern_loops_without_drift() {
    let mut rig = Rig::new();
    let clicks = rig.add(table::<Clicks>());
    rig.pattern(clicks, 3, 3, &[(0, 0, note(60))]);
    rig.play();
    let expected: Vec<usize> = (0..200).map(|beat| beat * BEAT).collect();
    assert_eq!(clicks_in(&rig.run(200 * BEAT)), expected);
}

#[test]
fn seven_rows_to_the_beat_go_to_the_nearest_frames() {
    let mut rig = Rig::new();
    let clicks = rig.add(table::<Clicks>());
    rig.rows(clicks, 7, &[60; 7]);
    rig.play();
    let expected: Vec<usize> = (0..21).map(|row| (row as f64 * BEAT as f64 / 7.0).round() as usize).collect();
    assert_eq!(clicks_in(&rig.run(3 * BEAT)), expected);
}

#[test]
fn patterns_of_different_lengths_each_loop_at_their_own_length() {
    let mut rig = Rig::new();
    let (three, four) = (rig.add(table::<Clicks>()), rig.add(table::<Clicks>()));
    rig.pattern(three, 3, 1, &[(0, 0, note(60))]);
    rig.pattern(four, 4, 1, &[(0, 0, Cell { volume: Some(128), ..note(60) })]);
    rig.play();
    let sound = rig.run(12 * BEAT + 1);
    let loud_and_quiet_together: Vec<usize> = (0..=12 * BEAT).filter(|&i| sound[i] > 1.4).collect();
    assert_eq!(loud_and_quiet_together, [0, 12 * BEAT], "3 beats against 4 line up again after 12");
}

#[test]
fn a_note_sounds_at_the_pitch_of_its_step() {
    let mut rig = Rig::new();
    let sine = rig.add(table::<Sine>());
    rig.pattern(sine, 16, 4, &[(0, 0, note(69))]);
    rig.play();
    assert!(cycles(&rig.run(48_000)).abs_diff(440) <= 1);
}

/// One sine note at the top of a 16-row pattern, with something in `row`.
fn sine_with(row: u32, cell: Cell) -> Rig {
    let mut rig = Rig::new();
    let sine = rig.add(table::<Sine>());
    rig.set(sine, sine::RELEASE, 1.0);
    rig.pattern(sine, 16, 4, &[(0, 0, note(69)), (0, row, cell)]);
    rig.play();
    rig
}

#[test]
fn a_note_lasts_until_it_is_let_go_or_cut() {
    for end in [Note::Off, Note::Cut] {
        let sound = sine_with(4, Cell { note: end, ..Cell::default() }).run(2 * BEAT);
        assert!(peak(&sound[BEAT - 1000..BEAT]) > 0.4, "sounding up to row 4");
        assert_eq!(peak(&sound[BEAT + 2400..]), 0.0, "and silent soon after");
    }
}

#[test]
fn a_delay_on_the_row_of_a_note_off_or_a_cut_ends_the_note_that_much_later() {
    for end in [Note::Off, Note::Cut] {
        // Half a row late, by the command and by the column: a row is 6000 frames.
        let by_command =
            Cell { note: end, effect: Some(Effect { command: noot_doc::DELAY, value: 128 }), ..Cell::default() };
        let by_column = Cell { note: end, delay: Some(128), ..Cell::default() };
        for late in [by_command, by_column] {
            let sound = sine_with(4, late).run(2 * BEAT);
            assert!(peak(&sound[BEAT + 2000..BEAT + 3000]) > 0.4, "sounding for half a row more");
            assert_eq!(peak(&sound[BEAT + 3000 + 2400..]), 0.0, "and silent soon after");
        }
    }
}

#[test]
fn a_new_note_in_a_track_lets_the_last_one_go() {
    let sound = sine_with(4, note(81)).run(2 * BEAT);
    assert!(
        cycles(&sound[BEAT + 2400..2 * BEAT]).abs_diff(880 * 21_600 / 48_000) <= 1,
        "only the new note, an octave up"
    );
}

#[test]
fn the_volume_column_sets_how_hard_a_note_is_played_and_can_change_it_later() {
    let mut rig = Rig::new();
    let sine = rig.add(table::<Sine>());
    let half = Cell { volume: Some(0x80), ..Cell::default() };
    rig.pattern(sine, 16, 4, &[(0, 0, Cell { volume: Some(0xFF), ..note(69) }), (0, 8, half)]);
    rig.play();
    let sound = rig.run(4 * BEAT);
    let (before, after) = (peak(&sound[BEAT..2 * BEAT]), peak(&sound[3 * BEAT..]));
    assert!((after / before - 128.0 / 255.0).abs() < 0.01, "{before} then {after}");
}

#[test]
fn the_delay_command_plays_a_note_part_of_a_row_late() {
    let mut rig = Rig::new();
    let clicks = rig.add(table::<Clicks>());
    let half_a_row_late = Cell { effect: Some(Effect { command: noot_doc::DELAY, value: 128 }), ..note(60) };
    rig.pattern(clicks, 16, 4, &[(0, 2, half_a_row_late)]);
    rig.play();
    assert_eq!(clicks_in(&rig.run(BEAT)), [2 * 6000 + 3000]);
}

#[test]
fn the_delay_column_does_the_same_and_the_two_add_up() {
    let mut rig = Rig::new();
    let clicks = rig.add(table::<Clicks>());
    let half_a_row_late = Cell { delay: Some(128), ..note(60) };
    let a_quarter_and_a_quarter =
        Cell { delay: Some(64), effect: Some(Effect { command: noot_doc::DELAY, value: 64 }), ..note(60) };
    rig.pattern(clicks, 16, 4, &[(0, 0, half_a_row_late), (0, 2, a_quarter_and_a_quarter)]);
    rig.play();
    assert_eq!(clicks_in(&rig.run(BEAT)), [3000, 2 * 6000 + 3000]);
}

#[test]
fn the_fine_tune_column_bends_a_note_by_so_many_cents() {
    let mut rig = Rig::new();
    let sine = rig.add(table::<Sine>());
    let (sharp, flat) = (Cell { tune: Some(50), ..note(69) }, Cell { tune: Some(-50), ..note(69) });
    rig.pattern(sine, 16, 4, &[(0, 0, sharp), (0, 8, flat)]);
    rig.play();
    let sound = rig.run(4 * BEAT);
    assert!(cycles(&sound[..2 * BEAT]).abs_diff(453) <= 1, "a quarter tone above 440 Hz, for a second");
    assert!(cycles(&sound[2 * BEAT..]).abs_diff(427) <= 1, "and a quarter tone below");
}

#[test]
fn the_pan_column_places_a_note_once_it_has_started_and_can_move_it_while_it_sounds() {
    let mut rig = Rig::new();
    let placed = rig.add(table::<Placed>());
    let on_the_right = Cell { pan: Some(0x80), ..note(60) };
    let half_way_left = Cell { pan: Some(0x20), ..Cell::default() };
    rig.pattern(placed, 16, 4, &[(0, 0, on_the_right), (0, 2, half_way_left)]);
    rig.play();
    let sound = rig.run(BEAT);
    let places: Vec<(usize, f32)> =
        sound.iter().enumerate().filter(|(_, s)| **s != 0.0).map(|(i, s)| (i, s - 10.0)).collect();
    assert_eq!(places, [(0, 1.0), (12_000, -0.5)]);
}

#[test]
fn an_effect_goes_to_the_note_of_its_own_track_when_two_tracks_play_on_one_row() {
    let mut rig = Rig::new();
    let effected = rig.add(table::<Effected>());
    let with_an_effect = Cell { effect: Some(Effect { command: 'O', value: 0x40 }), ..note(64) };
    rig.pattern(effected, 16, 4, &[(0, 0, note(60)), (1, 0, with_an_effect)]);
    rig.play();
    let sound = rig.stereo(64);
    assert_eq!((sound[0], sound[1]), (1.0, 65.0), "the note of the first track has no effect, the other has 40");
}

fn effect(command: char, value: u8) -> Option<Effect> {
    Some(Effect { command, value })
}

/// A pattern of 16 rows, 4 to the beat, that plays this module. With a note of full volume
/// in its second row that has these effects. A row is 6000 frames.
fn with_effects<M: Module>(effects: [Option<Effect>; 3]) -> Rig {
    let mut rig = Rig::new();
    let module = rig.add(table::<M>());
    rig.pattern(module, 16, 4, &[(0, 1, Cell { more: effects, ..note(60) })]);
    rig.play();
    rig
}

/// The frames that are not silent, each with what is in it.
fn heard(sound: &[f32]) -> Vec<(usize, f32)> {
    sound.iter().enumerate().filter(|(_, s)| **s != 0.0).map(|(i, s)| (i, *s)).collect()
}

#[test]
fn a_retrigger_plays_the_note_again_evenly_through_its_row_as_often_as_its_second_digit_says() {
    let clicks =
        |number: u8| clicks_in(&with_effects::<Clicks>([effect(noot_doc::RETRIGGER, number), None, None]).run(BEAT));
    assert_eq!(clicks(0x04), [6000, 7500, 9000, 10_500], "S04: four times");
    assert_eq!(clicks(0x00), (0..16).map(|at| 6000 + 375 * at).collect::<Vec<_>>(), "S00: sixteen times");
    assert_eq!(clicks(0x0F).len(), 15);
    assert_eq!(clicks(0x01), [6000], "S01: the note as it is");
}

#[test]
fn the_first_digit_of_a_retrigger_makes_the_note_louder_or_softer_each_time() {
    let hard = |number: u8, volume: u8| {
        let mut rig = Rig::new();
        let clicks = rig.add(table::<Clicks>());
        let again = Cell { volume: Some(volume), effect: effect(noot_doc::RETRIGGER, number), ..note(60) };
        rig.pattern(clicks, 16, 4, &[(0, 0, again)]);
        rig.play();
        heard(&rig.run(6000)).iter().map(|(_, hard)| *hard).collect::<Vec<f32>>()
    };
    assert_eq!(hard(0x04, 0xFF), [1.0; 4], "S04: as it is");
    assert_eq!(hard(0x74, 0xFF), [1.0, 0.5, 0.25, 0.125], "S74: half each time");
    assert_eq!(hard(0x34, 0xFF), [1.0, 0.9375, 0.875, 0.8125], "S34: softer by 4 of 64 each time");
    let quiet = 0x40 as f32 / 255.0;
    assert_eq!(hard(0xF4, 0x40), [quiet, 2.0 * quiet, 1.0, 1.0], "SF4: twice each time, and no more than full");
}

#[test]
fn each_time_a_retrigger_plays_the_note_again_the_other_effects_of_its_row_come_with_it() {
    let mut rig = with_effects::<Effected>([effect(noot_doc::RETRIGGER, 4), effect('G', 0x40), None]);
    let sound = rig.run(BEAT);
    assert_eq!(heard(&sound), [(6000, 65.0), (7500, 65.0), (9000, 65.0), (10_500, 65.0)], "each has the 40 of G");
}

#[test]
fn the_set_panning_effect_places_a_note_and_places_it_again_each_time_a_retrigger_plays_it() {
    let mut rig = Rig::new();
    let placed = rig.add(table::<Placed>());
    let on_the_left = Cell { effect: effect(noot_doc::PAN, 0x00), ..note(60) };
    let to_the_middle = Cell { effect: effect(noot_doc::PAN, 0x80), ..Cell::default() };
    let twice_on_the_right =
        Cell { more: [effect(noot_doc::PAN, 0xFF), effect(noot_doc::RETRIGGER, 2), None], ..note(60) };
    rig.pattern(placed, 16, 4, &[(0, 0, on_the_left), (0, 1, to_the_middle), (0, 2, twice_on_the_right)]);
    rig.play();
    let places: Vec<(usize, f32)> = heard(&rig.run(BEAT)).iter().map(|(at, placed)| (*at, placed - 10.0)).collect();
    assert_eq!(places, [(0, -1.0), (6000, 0.0), (12_000, 1.0), (15_000, 1.0)]);
}

/// A click module playing a pattern of 16 rows, 4 to the beat, with a note on each of the
/// first four rows.
fn four_rows_of_clicks() -> (Rig, noot_doc::Id) {
    let mut rig = Rig::new();
    let clicks = rig.add(table::<Clicks>());
    let pattern = rig.pattern(clicks, 16, 4, &[(0, 0, note(60)), (0, 1, note(60)), (0, 2, note(60)), (0, 3, note(60))]);
    (rig, pattern)
}

#[test]
fn swing_plays_the_second_row_of_each_pair_late() {
    let (mut rig, pattern) = four_rows_of_clicks();
    // The most there is: a quarter of the pair, which is half a row.
    rig.edit(|e| e.change_pattern(pattern, |p| p.swing = Some(25)).unwrap());
    rig.play();
    assert_eq!(clicks_in(&rig.run(BEAT)), [0, 6000 + 3000, 12_000, 18_000 + 3000]);
}

#[test]
fn a_pattern_has_the_swing_of_the_song_unless_it_has_its_own() {
    let (mut rig, pattern) = four_rows_of_clicks();
    rig.edit(|e| e.set_swing(25).unwrap());
    rig.play();
    assert_eq!(clicks_in(&rig.run(BEAT)), [0, 9000, 12_000, 21_000]);

    rig.edit(|e| e.change_pattern(pattern, |p| p.swing = Some(0)).unwrap());
    rig.play();
    assert_eq!(clicks_in(&rig.run(BEAT)), [0, 6000, 12_000, 18_000], "its own is straight time");
}

#[test]
fn changing_the_swing_of_the_song_is_heard_the_next_time_round() {
    let (mut rig, _) = four_rows_of_clicks();
    rig.play();
    assert_eq!(clicks_in(&rig.run(BEAT)), [0, 6000, 12_000, 18_000]);
    rig.edit(|e| e.set_swing(25).unwrap());
    rig.sync().unwrap();
    rig.run(3 * BEAT);
    assert_eq!(clicks_in(&rig.run(BEAT)), [0, 9000, 12_000, 21_000]);
}

#[test]
fn the_cut_command_stops_a_note_part_of_the_way_through_its_row() {
    let a_quarter_in = Cell { effect: Some(Effect { command: noot_doc::CUT, value: 64 }), ..note(69) };
    let mut rig = Rig::new();
    let sine = rig.add(table::<Sine>());
    rig.set(sine, sine::RELEASE, 1.0);
    rig.pattern(sine, 16, 4, &[(0, 0, a_quarter_in)]);
    rig.play();
    let sound = rig.run(6000);
    assert!(peak(&sound[1000..1500]) > 0.4);
    assert_eq!(peak(&sound[1500 + 1200..]), 0.0);
}

#[test]
fn every_effect_of_a_row_acts_whichever_effect_column_it_is_in() {
    // Half a row late, in the second effect column, and cut three quarters of a row in, in the
    // third. A row is 6000 frames.
    let effect = |command, value| Some(Effect { command, value });
    let late_and_cut = Cell { more: [effect(noot_doc::DELAY, 128), effect(noot_doc::CUT, 192), None], ..note(69) };
    let mut rig = Rig::new();
    let sine = rig.add(table::<Sine>());
    rig.set(sine, sine::RELEASE, 1.0);
    rig.pattern(sine, 16, 4, &[(0, 0, late_and_cut)]);
    rig.play();
    let sound = rig.run(12_000);
    assert_eq!(peak(&sound[..2900]), 0.0, "the note is late");
    assert!(peak(&sound[3500..4400]) > 0.4);
    assert_eq!(peak(&sound[4500 + 1200..]), 0.0, "and it is cut");
}

#[test]
fn the_sound_is_the_same_at_any_block_size() {
    let play = |block: usize| {
        let mut rig = Rig::new();
        rig.block = block;
        let sine = rig.add(table::<Sine>());
        rig.rows(sine, 7, &[57, 60, 64, 69, 64, 60, 57]);
        assert!(rig.sync().unwrap());
        // The same number of frames before the song starts, whatever the block size.
        rig.block = 64;
        rig.run(1024);
        rig.block = block;
        rig.controller.play(0);
        rig.run(BEAT)
    };
    let reference = play(64);
    for block in [1, 37, 256, 1024] {
        assert!(play(block) == reference, "block of {block}");
    }
}

#[test]
fn stopping_lets_every_note_go_and_holds_the_position() {
    let mut rig = Rig::new();
    let sine = rig.add(table::<Sine>());
    rig.set(sine, sine::RELEASE, 1.0);
    rig.pattern(sine, 16, 4, &[(0, 0, note(69))]);
    rig.play();
    rig.run(BEAT);

    rig.controller.stop();
    let after = rig.run(BEAT);
    assert_eq!(peak(&after[2400..]), 0.0);
    let position = rig.controller.telemetry().position.load(Relaxed);
    assert!((position - TICKS_PER_BEAT).abs() < TICKS_PER_BEAT / 100, "still about one beat in");
}

#[test]
fn the_song_can_be_started_from_any_point() {
    let mut rig = Rig::new();
    let clicks = rig.add(table::<Clicks>());
    rig.pattern(clicks, 16, 4, &[(0, 0, note(60)), (0, 9, note(60))]);
    rig.sync().unwrap();
    rig.run(1024);
    rig.controller.play(2 * TICKS_PER_BEAT);
    assert_eq!(clicks_in(&rig.run(BEAT)), [6000], "row 9 is the first note after beat 2");
}

#[test]
fn a_change_of_tempo_is_heard_from_then_on() {
    let mut rig = Rig::new();
    let clicks = rig.add(table::<Clicks>());
    rig.rows(clicks, 1, &[60]);
    rig.play();
    assert_eq!(clicks_in(&rig.run(BEAT)), [0]);

    rig.edit(|e| e.set_project("Test", 240.0));
    rig.sync().unwrap();
    assert_eq!(clicks_in(&rig.run(BEAT)), [0, BEAT / 2], "twice as fast");
}

#[test]
fn the_song_position_is_published_for_the_screen() {
    let mut rig = Rig::new();
    rig.play();
    rig.run(BEAT + BEAT / 2);
    let position = rig.controller.telemetry().position.load(Relaxed);
    let a_frame = TICKS_PER_BEAT / BEAT as i64;
    assert!((position - TICKS_PER_BEAT * 3 / 2).abs() < a_frame, "a beat and a half in, to the frame");
}

fn key(module: u64, key: u32, on: bool) -> LiveNote {
    LiveNote { module, on, key, step: 69, velocity: 1.0, at: None, slot: 0, effect: None }
}

const MS: u64 = 1_000_000;
/// When the block that the timed notes are heard in starts, in nanoseconds.
const BLOCK_STARTS: u64 = 50 * MS;

/// A sine, and a key that went down 4 ms into the block before the one that starts at
/// `BLOCK_STARTS`. A block of 480 frames lasts 10 ms, so that is 192 frames into it.
fn with_a_key_played_at_a_time() -> Rig {
    let mut rig = Rig::new();
    let sine = rig.add(table::<Sine>());
    rig.sync().unwrap();
    rig.run(1024);
    let played = BLOCK_STARTS - 10 * MS + 4 * MS + MS / 100;
    rig.notes.push(LiveNote { at: Some(played), ..key(sine, 5, true) }).ok().unwrap();
    rig
}

#[test]
fn in_even_mode_a_note_is_heard_one_block_after_it_was_played_to_the_frame() {
    let mut rig = with_a_key_played_at_a_time();
    rig.controller.set_even(true);
    let sound = rig.block_at(480, BLOCK_STARTS);
    assert_eq!(peak(&sound[..192]), 0.0, "nothing for the first 4 ms of the block");
    assert!(peak(&sound[193..200]) > 0.0, "and the note from frame 192");
}

#[test]
fn out_of_even_mode_a_note_is_heard_at_the_start_of_the_next_block_whenever_it_was_played() {
    let mut rig = with_a_key_played_at_a_time();
    let sound = rig.block_at(480, BLOCK_STARTS);
    assert!(peak(&sound[1..8]) > 0.0);
}

#[test]
fn in_even_mode_a_note_that_does_not_say_when_it_was_played_is_heard_at_the_start_of_the_block() {
    let mut rig = Rig::new();
    let sine = rig.add(table::<Sine>());
    rig.sync().unwrap();
    rig.run(1024);
    rig.controller.set_even(true);
    rig.notes.push(key(sine, 5, true)).ok().unwrap();
    let sound = rig.block_at(480, BLOCK_STARTS);
    assert!(peak(&sound[1..8]) > 0.0);
}

#[test]
fn a_note_played_by_hand_sounds_from_the_next_block_until_the_key_goes_up() {
    let mut rig = Rig::new();
    let sine = rig.add(table::<Sine>());
    rig.set(sine, sine::RELEASE, 1.0);
    rig.sync().unwrap();
    rig.run(1024);

    rig.notes.push(key(sine, 5, true)).ok().unwrap();
    assert!(peak(&rig.run(4800)) > 0.4, "with the song stopped");
    rig.notes.push(key(sine, 5, false)).ok().unwrap();
    assert_eq!(peak(&rig.run(4800)[2400..]), 0.0);
}

#[test]
fn a_key_that_goes_down_and_up_between_two_blocks_leaves_no_note_sounding() {
    let mut rig = Rig::new();
    let sine = rig.add(table::<Sine>());
    rig.set(sine, sine::RELEASE, 1.0);
    rig.sync().unwrap();
    rig.run(1024);

    rig.notes.push(key(sine, 5, true)).ok().unwrap();
    rig.notes.push(key(sine, 5, false)).ok().unwrap();
    assert_eq!(peak(&rig.run(4800)[2400..]), 0.0, "the key going up is acted on after the key going down");
}

#[test]
fn a_key_going_up_does_not_stop_a_note_from_the_pattern() {
    let mut rig = Rig::new();
    let sine = rig.add(table::<Sine>());
    rig.pattern(sine, 16, 4, &[(0, 0, note(57))]);
    rig.play();
    rig.notes.push(key(sine, 0, true)).ok().unwrap();
    rig.run(4800);
    rig.notes.push(key(sine, 0, false)).ok().unwrap();
    assert!(peak(&rig.run(9600)[4800..]) > 0.4, "the pattern's note is in track 0, and the key was number 0 too");
}

#[test]
fn a_module_that_fails_is_turned_off_and_the_rest_plays_on() {
    let mut rig = Rig::new();
    let (broken, steady) = (rig.add(table::<Panics>()), rig.add(table::<Steady>()));
    rig.trap = false;
    rig.set(steady, 0, 0.25);
    rig.sync().unwrap();
    let sound = rig.run(2048);
    assert!((sound[2047] - 0.25).abs() < 1e-6, "only the working module is heard");
    assert!(rig.controller.failed(broken) && !rig.controller.failed(steady));
    assert_eq!(rig.controller.telemetry().modules_failed.load(Relaxed), 1);
}

#[test]
fn events_beyond_the_limit_for_one_chunk_are_dropped_and_counted() {
    let mut rig = Rig::new();
    let clicks = rig.add(table::<Clicks>());
    let chord: Vec<_> = (0..200).map(|track| (track, 0, note(60))).collect();
    rig.pattern(clicks, 16, 4, &chord);
    rig.play();
    rig.run(64);
    // Each note is a "let go" and a "start": 400 events on one frame, after the two that say
    // where the song has started from and that the pattern is at its top.
    assert_eq!(rig.controller.telemetry().events_dropped.load(Relaxed) as usize, 402 - MAX_EVENTS);
}

#[test]
fn each_module_has_a_level_meter_and_a_load_meter() {
    let mut rig = Rig::new();
    let (loud, quiet) = (rig.add(table::<Steady>()), rig.add(table::<Steady>()));
    rig.set(quiet, 0, -0.1);
    rig.sync().unwrap();
    rig.run(1024);
    assert_eq!((rig.controller.peaks(loud), rig.controller.peaks(quiet)), ([1.0; 2], [0.1; 2]));
    assert_eq!(rig.controller.peaks(loud), [0.0; 2], "reading a meter starts it again");
    let load = rig.controller.load(loud);
    assert!(load > 0.0 && load < 1.0, "a share of the chunk's time: {load}");
}

#[test]
fn samples_reach_the_sample_player_and_a_sample_still_loading_is_silence() {
    let mut rig = Rig::new();
    let player = rig.add(table::<Sampler>());
    rig.set(player, sampler::VOLUME, 0.0);
    let kick = noot_doc::SampleRef {
        hash: "abc".into(),
        name: "Kick".into(),
        loop_points: None,
        slices: Vec::new(),
        original: String::new(),
        ..Default::default()
    };
    rig.edit(|e| e.change_module(player, |m| m.samples[0] = Some(kick)).unwrap());
    rig.pattern(player, 4, 4, &[(0, 0, note(60))]);
    rig.play();
    assert_eq!(peak(&rig.run(BEAT)), 0.0, "the sample is not in the store yet");

    rig.samples.insert(
        "abc".into(),
        Arc::new(noot_core::Sample { channels: 1, rate: RATE, bits: 32, data: vec![0.5; 4800], state: Vec::new() }),
    );
    rig.sync().unwrap();
    let sound = rig.run(BEAT);
    assert!((sound[100] - 0.5).abs() < 1e-3 && sound[5000] == 0.0);
}

#[test]
fn the_sample_of_a_module_that_plays_tables_reaches_it_cut_into_shapes() {
    use noot_modules::{Wavetable, wavetable};
    let mut rig = Rig::new();
    let synth = rig.add(table::<Wavetable>());
    rig.set(synth, wavetable::VOLUME, 0.0);
    rig.set(synth, wavetable::TABLE, wavetable::FROM_SAMPLE as f32);
    rig.set(synth, wavetable::POSITION, 0.0);
    rig.pattern(synth, 4, 4, &[(0, 0, note(60))]);
    let wave = noot_doc::SampleRef { hash: "abc".into(), name: "Waves".into(), ..Default::default() };
    rig.edit(|e| e.change_module(synth, |m| m.samples[0] = Some(wave)).unwrap());
    rig.play();
    assert_eq!(peak(&rig.run(BEAT)), 0.0, "the sample is not in the store yet");

    // A sound of two shapes of 2048 frames: one turn of a sine wave, and then five turns.
    let turns =
        |turns: usize| (0..2048).map(move |frame| (std::f32::consts::TAU * (turns * frame) as f32 / 2048.0).sin());
    let data: Vec<f32> = turns(1).chain(turns(5)).collect();
    rig.samples.insert(
        "abc".into(),
        Arc::new(noot_core::Sample { channels: 1, rate: RATE, bits: 32, data, state: Vec::new() }),
    );
    rig.sync().unwrap();
    rig.run(4 * BEAT - BEAT);
    // The first shape is played at the pitch of the note: middle C is 261.6 Hz.
    let first = rig.run(BEAT);
    assert!((129..=132).contains(&cycles(&first[..BEAT])), "{}", cycles(&first));
    // At the far end of the table is the second shape: the same note has five times the turns.
    rig.set(synth, wavetable::POSITION, 1.0);
    rig.sync().unwrap();
    rig.run(4 * BEAT);
    let last = rig.run(BEAT);
    assert!((649..=658).contains(&cycles(&last)), "{}", cycles(&last));
    // Where it is in the table is read as it is now, however often it is asked.
    assert_eq!([rig.controller.read(synth, 0), rig.controller.read(synth, 0)], [1.0, 1.0]);
    rig.set(synth, wavetable::POSITION, 0.25);
    rig.sync().unwrap();
    rig.run(4 * BEAT);
    assert!((rig.controller.read(synth, 0) - 0.25).abs() < 1e-3, "and it comes down as soon as the position does");
}

#[test]
fn the_loop_points_of_a_sample_reach_the_sample_player() {
    let mut rig = Rig::new();
    let player = rig.add(table::<Sampler>());
    rig.set(player, sampler::VOLUME, 0.0);
    rig.set(player, sampler::LOOP, 1.0);
    // Loud for its first 2400 frames, then quiet. The loop is the loud part.
    let data = [vec![0.5; 2400], vec![0.125; 2400]].concat();
    rig.samples.insert(
        "abc".into(),
        Arc::new(noot_core::Sample { channels: 1, rate: RATE, bits: 32, data, state: Vec::new() }),
    );
    let tone = noot_doc::SampleRef {
        hash: "abc".into(),
        name: "Tone".into(),
        loop_points: Some((0, 2400)),
        slices: Vec::new(),
        original: String::new(),
        ..Default::default()
    };
    rig.edit(|e| e.change_module(player, |m| m.samples[0] = Some(tone)).unwrap());
    rig.pattern(player, 16, 4, &[(0, 0, note(60))]);
    rig.play();
    let sound = rig.run(BEAT);
    assert!(sound[100..].iter().all(|s| (s - 0.5).abs() < 1e-3), "round the loud part, and never on to the quiet");
}

#[test]
fn a_loop_that_goes_back_and_forth_reaches_the_sample_player() {
    let mut rig = Rig::new();
    let player = rig.add(table::<Sampler>());
    rig.set(player, sampler::VOLUME, 0.0);
    rig.set(player, sampler::LOOP, 1.0);
    // The sound rises for 100 frames, and then it is silent. The loop is the rise.
    let data = (0..4800).map(|frame| if frame < 100 { frame as f32 / 200.0 } else { 0.0 }).collect();
    rig.samples.insert(
        "abc".into(),
        Arc::new(noot_core::Sample { channels: 1, rate: RATE, bits: 32, data, state: Vec::new() }),
    );
    let rise = noot_doc::SampleRef {
        hash: "abc".into(),
        name: "Rise".into(),
        loop_points: Some((0, 100)),
        back_and_forth: true,
        ..Default::default()
    };
    rig.edit(|e| e.change_module(player, |m| m.samples[0] = Some(rise)).unwrap());
    rig.pattern(player, 16, 4, &[(0, 0, note(60))]);
    rig.play();
    let sound = rig.run(BEAT);
    // A loop that starts again would fall from the top to 0 in one frame, every 100 frames.
    let steepest = sound[100..2000].windows(2).map(|pair| (pair[1] - pair[0]).abs()).fold(0.0, f32::max);
    assert!(steepest < 0.006, "it rises and falls, frame by frame: {steepest}");
    assert!((sound[150] - 0.245).abs() < 2e-3, "on its way down: {}", sound[150]);
}

// ---- The preview voice

/// A sample that rises by a thousandth of full level a frame, and one frame at a time.
fn ramp(frames: usize, rate: f64) -> Arc<noot_core::Sample> {
    let data = (0..frames).map(|i| i as f32 / 1000.0).collect();
    Arc::new(noot_core::Sample { channels: 1, rate, bits: 32, data, state: Vec::new() })
}

#[test]
fn a_sample_is_previewed_straight_to_the_sound_card_past_the_graph() {
    let mut rig = Rig::new();
    assert_eq!(rig.controller.previewing(), None);
    rig.controller.preview(ramp(300, RATE), 0..300, false);
    assert_eq!(rig.controller.previewing(), Some(0), "on its way");

    let sound = rig.stereo(256);
    assert_eq!(sound[2 * 100..][..2], [0.1, 0.1], "one channel goes to both sides");
    assert_eq!(rig.controller.previewing(), Some(256));

    let sound = rig.run(256);
    assert_eq!((sound[43], sound[44]), (0.299, 0.0), "the last frame, and then nothing");
    assert_eq!(rig.controller.previewing(), None);
}

#[test]
fn a_preview_plays_only_the_frames_it_was_asked_for() {
    let mut rig = Rig::new();
    rig.controller.preview(ramp(300, RATE), 100..200, false);
    let sound = rig.run(256);
    assert_eq!((sound[0], sound[99], sound[100]), (0.1, 0.199, 0.0));
}

#[test]
fn a_stereo_sample_is_previewed_with_each_side_where_it_belongs() {
    let mut rig = Rig::new();
    let data = [vec![0.25; 100], vec![-0.5; 100]].concat();
    let sample = Arc::new(noot_core::Sample { channels: 2, rate: RATE, bits: 32, data, state: Vec::new() });
    rig.controller.preview(sample, 0..100, false);
    assert_eq!(rig.stereo(256)[2 * 50..][..2], [0.25, -0.5]);
}

#[test]
fn a_sample_recorded_at_half_the_rate_of_the_sound_card_is_previewed_at_its_own_speed() {
    let mut rig = Rig::new();
    rig.controller.preview(ramp(100, RATE / 2.0), 0..100, false);
    let sound = rig.run(256);
    assert!((sound[100] - 0.05).abs() < 1e-6, "frame 50 of the sample is heard at frame 100: {}", sound[100]);
    assert!((sound[101] - 0.0505).abs() < 1e-6, "and half way to the next at the frame after: {}", sound[101]);
    assert_eq!((sound[199] > 0.0, sound[200]), (true, 0.0));
}

#[test]
fn a_sample_is_previewed_as_a_note_faster_or_slower_than_it_was_recorded() {
    let mut rig = Rig::new();
    rig.controller.preview_note(ramp(200, RATE), 2.0, None);
    let sound = rig.run(256);
    assert!((sound[50] - 0.1).abs() < 1e-6, "an octave up, frame 100 is heard at frame 50: {}", sound[50]);
    assert_eq!((sound[99] > 0.0, sound[100]), (true, 0.0), "and it is over in half the time");

    rig.controller.preview_note(ramp(200, RATE), 0.5, None);
    let sound = rig.run(512);
    assert!((sound[100] - 0.05).abs() < 1e-6, "an octave down: {}", sound[100]);
    assert_eq!((sound[399] > 0.0, sound[400]), (true, 0.0));
}

#[test]
fn a_note_of_a_sample_with_a_loop_goes_round_the_loop_until_it_is_stopped() {
    let mut rig = Rig::new();
    rig.controller.preview_note(ramp(300, RATE), 1.0, Some((100, 200, false)));
    let sound = rig.run(1024);
    assert_eq!((sound[199], sound[200], sound[299], sound[300]), (0.199, 0.1, 0.199, 0.1), "round and round");
    assert_eq!(rig.controller.previewing(), Some(100 + (1024 - 200) % 100), "the place is a frame of the sample");

    // Back and forth: the last frame of the loop again, down to the first, and up again.
    rig.controller.preview_note(ramp(300, RATE), 1.0, Some((100, 200, true)));
    let sound = rig.run(1024);
    assert_eq!((sound[199], sound[200], sound[299], sound[300], sound[399]), (0.199, 0.199, 0.1, 0.1, 0.199));

    rig.controller.stop_preview();
    let sound = rig.run(1024);
    assert!(sound[0] > 0.0 && sound[1023] == 0.0, "it fades away when it is stopped");
    assert_eq!(rig.controller.previewing(), None);
}

#[test]
fn a_preview_is_added_to_what_the_project_is_playing() {
    let mut rig = Rig::new();
    let steady = rig.add(table::<Steady>());
    rig.pattern(steady, 16, 4, &[(0, 0, note(60))]);
    rig.play();
    let alone = rig.run(256)[255];
    rig.controller.preview(ramp(1000, RATE), 500..1000, false);
    let both = rig.run(256)[0];
    assert!((both - alone - 0.5).abs() < 1e-6, "{alone} and then {both}");
}

#[test]
fn a_preview_that_is_stopped_fades_away_in_5_ms() {
    let mut rig = Rig::new();
    let level =
        Arc::new(noot_core::Sample { channels: 1, rate: RATE, bits: 32, data: vec![0.5; 48_000], state: Vec::new() });
    rig.controller.preview(level, 0..48_000, false);
    rig.run(256);
    rig.controller.stop_preview();
    let sound = rig.run(512);
    assert_eq!(sound[0], 0.5);
    assert!((sound[120] - 0.25).abs() < 0.01, "half way down after 2.5 ms: {}", sound[120]);
    assert_eq!(sound[241], 0.0);
    assert!(sound.windows(2).all(|pair| (pair[0] - pair[1]).abs() < 0.01), "and with no step in it");
    assert_eq!(rig.controller.previewing(), None);
}

#[test]
fn a_new_preview_takes_the_place_of_the_one_before() {
    let mut rig = Rig::new();
    rig.controller.preview(ramp(1000, RATE), 0..1000, false);
    rig.run(256);
    let level =
        Arc::new(noot_core::Sample { channels: 1, rate: RATE, bits: 32, data: vec![-0.5; 100], state: Vec::new() });
    rig.controller.preview(level.clone(), 0..100, false);
    // The audio thread lets go of the first sample here: `run` stops the test if it frees it.
    let sound = rig.run(256);
    assert_eq!((sound[0], sound[99], sound[100]), (-0.5, -0.5, 0.0));

    // Nothing but the test holds on to a sample once the audio thread has taken up another.
    rig.controller.preview(ramp(10, RATE), 0..10, false);
    rig.run(256);
    rig.controller.preview(ramp(10, RATE), 0..10, false);
    assert_eq!(Arc::strong_count(&level), 1);
}

#[test]
fn a_preview_in_time_with_the_song_waits_for_the_next_beat() {
    let mut rig = Rig::new();
    rig.play();
    rig.run(1000);
    rig.controller.preview(ramp(300, RATE), 100..300, true);
    let sound = rig.run(BEAT);
    let first = sound.iter().position(|s| *s != 0.0).unwrap();
    assert_eq!((first, sound[first]), (BEAT - 1000, 0.1), "on the beat, from its first frame");
}

#[test]
fn a_preview_in_time_with_the_song_starts_at_once_while_the_song_is_not_playing() {
    let mut rig = Rig::new();
    rig.controller.preview(ramp(300, RATE), 100..300, true);
    assert_eq!(rig.run(256)[0], 0.1);
}

#[test]
fn a_preview_that_is_waiting_for_the_beat_can_be_stopped() {
    let mut rig = Rig::new();
    rig.play();
    rig.run(1000);
    rig.controller.preview(ramp(300, RATE), 100..300, true);
    rig.run(256);
    assert_eq!(rig.controller.previewing(), Some(100), "waiting at its first frame");
    rig.controller.stop_preview();
    assert_eq!(peak(&rig.run(BEAT)), 0.0);
    assert_eq!(rig.controller.previewing(), None);
}

// ---- What is played, for whoever records it

#[test]
fn a_key_that_goes_down_or_up_while_the_patterns_play_is_told_with_where_the_song_was() {
    let mut rig = Rig::new();
    let sine = rig.add(table::<Sine>());
    rig.sync().unwrap();
    rig.notes.push(key(sine, 5, true)).ok().unwrap();
    rig.run(1024);
    assert!(!rig.controller.played()[0].running, "nothing is playing, so there is nowhere the song is");

    rig.controller.play(0);
    rig.run(BEAT);
    rig.notes.push(key(sine, 5, false)).ok().unwrap();
    rig.run(BEAT / 2);
    rig.notes.push(LiveNote { velocity: 0.5, ..key(sine, 7, true) }).ok().unwrap();
    rig.run(1024);
    let played = rig.controller.played();
    let told: Vec<_> = played.iter().map(|note| (note.module, note.on, note.key, note.velocity, note.timed)).collect();
    assert_eq!(told, [(sine, false, 5, 1.0, false), (sine, true, 7, 0.5, false)]);
    assert!(played.iter().all(|note| note.running));
    let beat = TICKS_PER_BEAT as f64;
    assert!((played[0].at - beat).abs() < 0.01 && (played[1].at - 1.5 * beat).abs() < 0.01, "{played:?}");
    assert!(rig.controller.played().is_empty(), "each is told once");
}

#[test]
fn with_nothing_playing_the_time_from_key_to_key_is_told_at_the_tempo_of_the_project() {
    let mut rig = Rig::new();
    let sine = rig.add(table::<Sine>());
    rig.sync().unwrap();
    rig.run(1000);
    rig.notes.push(key(sine, 5, true)).ok().unwrap();
    rig.run(3 * BEAT / 2);
    rig.notes.push(key(sine, 5, false)).ok().unwrap();
    rig.run(1024);
    let played = rig.controller.played();
    assert_eq!(played.iter().map(|note| (note.on, note.running)).collect::<Vec<_>>(), [(true, false), (false, false)]);
    let beats = (played[1].at - played[0].at) / TICKS_PER_BEAT as f64;
    assert!((beats - 1.5).abs() < 0.001, "{beats}");
}

#[test]
fn a_note_that_says_when_it_was_played_is_told_where_it_was_heard_to_the_frame() {
    let mut rig = with_a_key_played_at_a_time();
    rig.controller.set_even(true);
    rig.controller.play(0);
    rig.block_at(480, BLOCK_STARTS);
    let played = rig.controller.played();
    let frame = TICKS_PER_BEAT as f64 / BEAT as f64;
    assert!((played[0].at - 192.0 * frame).abs() < frame, "192 frames into the block the patterns start in");
    assert!(played[0].timed, "so whoever records it knows it was played a block before that, to the frame");
}

// ---- The count-in

#[test]
fn patterns_started_from_before_their_start_are_counted_in_and_nothing_of_them_plays_until_they_start() {
    let mut rig = Rig::new();
    let sine = rig.add(table::<Sine>());
    // A note half way through the bar: a pattern that went round would play it in the count.
    rig.pattern(sine, 16, 4, &[(0, 8, note(72))]);
    assert!(rig.sync().unwrap());
    rig.run(1024);
    rig.controller.play_counted(-4 * TICKS_PER_BEAT, (4, 4));
    let count = rig.run(4 * BEAT);
    assert_eq!(tones(&count), [0, BEAT, 2 * BEAT, 3 * BEAT], "a tone on each beat of the bar before");
    assert_eq!([0, 1, 2, 3].map(|beat| pitch(&count, beat * BEAT)), [20, 10, 10, 10], "the first is the high one");
    assert_eq!(peak(&count[2 * BEAT + BEAT / 2..3 * BEAT]), 0.0, "the pattern does not play in the count");

    let bar = rig.run(4 * BEAT);
    assert_eq!(peak(&bar[..2 * BEAT]), 0.0, "the count is over when the pattern starts: no tone on its first beat");
    assert!(peak(&bar[2 * BEAT..]) > 0.1, "and the pattern plays from its start");
}

#[test]
fn a_metronome_that_is_on_starts_where_the_patterns_do_after_the_count() {
    let mut rig = Rig::new();
    rig.controller.set_metronome(Some((4, 4)));
    assert!(rig.sync().unwrap());
    rig.controller.play_counted(-4 * TICKS_PER_BEAT, (4, 4));
    let sound = rig.run(6 * BEAT);
    assert_eq!(tones(&sound), [0, 1, 2, 3, 4, 5].map(|beat| beat * BEAT));
    assert!(peak(&sound) < 0.31, "one tone to a beat, not two at once");
    assert_eq!([3, 4, 5].map(|beat| pitch(&sound, beat * BEAT)), [10, 20, 10], "bar 1 starts where the patterns do");
}

// ---- The metronome

/// The frames at which a tone of the metronome starts: sound after a stretch of silence.
fn tones(sound: &[f32]) -> Vec<usize> {
    let loud = clicks(sound);
    let starts = |n: &usize| *n == 0 || loud[*n] - loud[*n - 1] > 1000;
    (0..loud.len()).filter(starts).map(|n| loud[n]).collect()
}

/// How many cycles the tone that starts at a frame goes through in its first 10 ms.
fn pitch(sound: &[f32], at: usize) -> usize {
    cycles(&sound[at..at + 492])
}

#[test]
fn the_metronome_sounds_on_every_beat_while_the_patterns_play_and_higher_on_the_first_beat_of_a_bar() {
    let mut rig = Rig::new();
    rig.controller.set_metronome(Some((3, 4)));
    assert_eq!(peak(&rig.run(BEAT)), 0.0, "nothing is playing, so there is nothing to count");

    rig.play();
    let sound = rig.run(6 * BEAT);
    assert_eq!(tones(&sound), [0, BEAT, 2 * BEAT, 3 * BEAT, 4 * BEAT, 5 * BEAT]);
    let pitches = [0, 1, 2, 3].map(|beat| pitch(&sound, beat * BEAT));
    assert_eq!(pitches, [20, 10, 10, 20], "three beats to the bar: 2000 Hz on the first, 1000 Hz on the others");
    assert!((0.2..0.31).contains(&peak(&sound)), "quieter than a note at full level: {}", peak(&sound));
    assert_eq!(peak(&sound[BEAT / 2..BEAT]), 0.0, "a tone is over long before the next beat");
}

#[test]
fn the_metronome_counts_the_note_that_gets_a_beat() {
    let mut rig = Rig::new();
    rig.controller.set_metronome(Some((6, 8)));
    rig.play();
    let sound = rig.run(4 * BEAT);
    let eighth = BEAT / 2;
    assert_eq!(tones(&sound), (0..8).map(|n| n * eighth).collect::<Vec<_>>(), "in 6/8 a beat is an eighth note");
    assert_eq!([0, 5, 6, 7].map(|n| pitch(&sound, n * eighth)), [20, 10, 20, 10]);
}

#[test]
fn the_metronome_is_in_time_from_wherever_play_starts_and_stops_when_it_is_switched_off() {
    let mut rig = Rig::new();
    rig.controller.set_metronome(Some((4, 4)));
    assert!(rig.sync().unwrap());
    rig.controller.play(3 * TICKS_PER_BEAT + TICKS_PER_BEAT / 2);
    let sound = rig.run(2 * BEAT);
    assert_eq!(tones(&sound), [BEAT / 2, BEAT + BEAT / 2], "from half way through beat 4");
    assert_eq!([0, 1].map(|n| pitch(&sound, BEAT / 2 + n * BEAT)), [20, 10], "the first of them starts bar 2");

    rig.controller.set_metronome(None);
    assert_eq!(peak(&rig.run(2 * BEAT)), 0.0);
}

#[test]
fn the_metronome_is_the_same_at_any_block_size() {
    let sound_at = |block: usize| {
        let mut rig = Rig::new();
        rig.block = block;
        rig.controller.set_metronome(Some((4, 4)));
        rig.play();
        rig.run(3 * BEAT)
    };
    let reference = sound_at(256);
    assert_eq!(sound_at(64), reference);
    assert_eq!(sound_at(1000), reference);
}

fn reference(name: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/reference").join(name)
}

#[test]
fn the_sine_arpeggio_matches_the_stored_reference() {
    let mut rig = Rig::new();
    let sine = rig.add(table::<Sine>());
    rig.rows(sine, 4, &[57, 60, 64, 69, 64, 60]);
    rig.play();
    offline::check_reference(&reference("sine-arpeggio.f32"), &rig.stereo(BEAT), 1e-5).unwrap();
}

#[test]
fn the_synth_bass_line_matches_the_stored_reference() {
    let mut rig = Rig::new();
    let synth = rig.add(table::<Synth>());
    // The reference was made when a new synth had a release of 150 ms.
    rig.set(synth, noot_modules::synth::RELEASE, 150.0);
    let off = Cell { note: Note::Off, ..Cell::default() };
    rig.pattern(synth, 8, 4, &[(0, 0, note(33)), (0, 2, off), (0, 3, note(45)), (0, 4, note(36)), (0, 7, off)]);
    rig.play();
    offline::check_reference(&reference("synth-bass.f32"), &rig.stereo(BEAT), 1e-5).unwrap();
}

#[test]
fn the_sample_kit_matches_the_stored_reference() {
    let mut rig = Rig::new();
    let kit = rig.add(table::<Sampler>());
    // A falling thump and a burst of noise stand in for a kick and a hat.
    let kick: Vec<f32> =
        (0..2400).map(|i| (i as f32 * 0.05 * (1.0 - i as f32 / 4800.0)).sin() * (1.0 - i as f32 / 2400.0)).collect();
    let mut seed = 1u32;
    let hat: Vec<f32> = (0..1200)
        .map(|i| {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (seed >> 16) as f32 / 32768.0 * (1.0 - i as f32 / 1200.0) - (1.0 - i as f32 / 1200.0)
        })
        .collect();
    for (slot, (name, data)) in [("kick", kick), ("hat", hat)].into_iter().enumerate() {
        rig.samples.insert(
            name.into(),
            Arc::new(noot_core::Sample { channels: 1, rate: RATE, bits: 32, data, state: Vec::new() }),
        );
        let sample = noot_doc::SampleRef {
            hash: name.into(),
            name: name.into(),
            loop_points: None,
            slices: Vec::new(),
            original: String::new(),
            ..Default::default()
        };
        rig.edit(|e| e.change_module(kit, |m| m.samples[slot] = Some(sample)).unwrap());
    }
    rig.pattern(kit, 8, 4, &[(0, 0, note(60)), (0, 4, note(60)), (1, 2, note(61)), (1, 6, note(61)), (1, 7, note(61))]);
    rig.play();
    offline::check_reference(&reference("sample-kit.f32"), &rig.stereo(BEAT), 1e-5).unwrap();
}
