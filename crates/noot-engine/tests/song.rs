//! Playing the song: blocks on lanes, the loop, and where it ends.
// Tests are not real-time code.
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

mod common;

use common::*;
use noot_core::TICKS_PER_BEAT;
use noot_doc::{Cell, ChangeTo, Id};
use noot_module_api::table;
use noot_modules::{Sine, sine};
use std::sync::atomic::Ordering::Relaxed;

// In a debug build, any allocation inside `assert_no_alloc` aborts the test run.
#[cfg(debug_assertions)]
#[global_allocator]
static ALLOC: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

/// A click at full level.
fn loud() -> Cell {
    note(60)
}

/// A click at half level, to tell it from a loud one.
fn soft() -> Cell {
    Cell { volume: Some(64), ..note(60) }
}

/// The clicks in a sound, as (beat, 'L' for loud or 's' for soft). Every click in these tests
/// is on a beat.
fn beats(sound: &[f32]) -> Vec<(usize, char)> {
    let clicks = sound.iter().enumerate().filter(|(_, level)| **level != 0.0);
    clicks
        .map(|(frame, level)| {
            assert_eq!(frame % BEAT, 0, "a click at frame {frame} is not on a beat");
            (frame / BEAT, if *level > 0.9 { 'L' } else { 's' })
        })
        .collect()
}

/// A click module with a pattern of one row to the beat: a click on each row that has one.
fn clicks_with(rows: &[Option<Cell>]) -> (Rig, Id) {
    let mut rig = Rig::new();
    let clicks = rig.add(table::<Clicks>());
    let cells: Vec<_> = rows.iter().enumerate().filter_map(|(row, cell)| Some((0, row as u32, (*cell)?))).collect();
    let pattern = rig.pattern(clicks, rows.len() as u32, 1, &cells);
    (rig, pattern)
}

#[test]
fn a_module_plays_its_blocks_where_they_sit_in_the_song_and_nothing_between() {
    let (mut rig, pattern) = clicks_with(&[Some(loud()), Some(soft())]);
    rig.block(pattern, 1, 2);
    rig.block(pattern, 5, 2);
    rig.play_song();
    assert_eq!(beats(&rig.run(8 * BEAT)), [(1, 'L'), (2, 's'), (5, 'L'), (6, 's')]);
}

#[test]
fn a_block_longer_than_its_pattern_plays_the_pattern_again() {
    let (mut rig, pattern) = clicks_with(&[Some(loud()), Some(soft())]);
    rig.block(pattern, 0, 5);
    rig.play_song();
    assert_eq!(beats(&rig.run(6 * BEAT)), [(0, 'L'), (1, 's'), (2, 'L'), (3, 's'), (4, 'L')]);
}

#[test]
fn a_block_shorter_than_its_pattern_plays_only_the_start_of_it() {
    let (mut rig, pattern) = clicks_with(&[Some(loud()), Some(soft()), Some(soft())]);
    rig.block(pattern, 0, 1);
    rig.play_song();
    assert_eq!(beats(&rig.run(4 * BEAT)), [(0, 'L')]);
}

#[test]
fn a_block_with_its_start_trimmed_begins_part_of_the_way_into_the_pattern() {
    let (mut rig, pattern) = clicks_with(&[Some(loud()), Some(soft()), None]);
    let block = rig.block(pattern, 4, 4);
    rig.edit(|e| e.change_block(block, |b| b.offset = TICKS_PER_BEAT).unwrap());
    rig.play_song();
    assert_eq!(beats(&rig.run(9 * BEAT)), [(4, 's'), (6, 'L'), (7, 's')], "from row 1, then round from row 0");
}

#[test]
fn each_lane_plays_its_own_blocks() {
    let (mut rig, pattern) = clicks_with(&[Some(loud())]);
    let other = rig.add(table::<Clicks>());
    let quiet = rig.pattern(other, 1, 1, &[(0, 0, soft())]);
    rig.block(pattern, 0, 1);
    rig.block(quiet, 2, 1);
    rig.play_song();
    assert_eq!(beats(&rig.run(4 * BEAT)), [(0, 'L'), (2, 's')]);
}

/// A sine that holds one long note from the top of a 4 beat pattern, in a 2 beat block.
fn held_note() -> (Rig, Id) {
    let mut rig = Rig::new();
    let sine = rig.add(table::<Sine>());
    rig.set(sine, sine::RELEASE, 1.0);
    let pattern = rig.pattern(sine, 4, 1, &[(0, 0, note(69))]);
    rig.block(pattern, 0, 2);
    (rig, pattern)
}

#[test]
fn a_note_is_let_go_where_its_block_ends() {
    let (mut rig, _) = held_note();
    rig.play_song();
    let sound = rig.run(3 * BEAT);
    assert!(peak(&sound[2 * BEAT - 1000..2 * BEAT]) > 0.4, "sounding to the end of the block");
    assert_eq!(peak(&sound[2 * BEAT + 2400..]), 0.0, "and silent soon after");
}

#[test]
fn a_note_rings_on_into_a_block_that_follows_straight_on() {
    let (mut rig, pattern) = held_note();
    let empty = rig.edit(|e| e.add_pattern(e.doc().pattern(pattern).unwrap().module, "Rest", 2, 1, 1).unwrap());
    rig.block(empty, 2, 2);
    rig.play_song();
    let sound = rig.run(5 * BEAT);
    assert!(peak(&sound[3 * BEAT..4 * BEAT - 1000]) > 0.4, "still sounding through the block that follows");
    assert_eq!(peak(&sound[4 * BEAT + 2400..]), 0.0, "and let go where that one ends");
}

#[test]
fn a_note_on_a_track_that_the_block_that_follows_does_not_have_is_let_go_where_its_block_ends() {
    // The held note is on the second track, and the pattern that follows has one track.
    let mut rig = Rig::new();
    let sine = rig.add(table::<Sine>());
    rig.set(sine, sine::RELEASE, 1.0);
    let pattern = rig.pattern(sine, 4, 1, &[(1, 0, note(69))]);
    rig.block(pattern, 0, 2);
    let rest = rig.edit(|e| e.add_pattern(sine, "Rest", 2, 1, 1).unwrap());
    rig.block(rest, 2, 2);
    rig.play_song();
    let sound = rig.run(5 * BEAT);
    assert!(peak(&sound[2 * BEAT - 1000..2 * BEAT]) > 0.4, "sounding to the end of its block");
    assert_eq!(peak(&sound[2 * BEAT + 2400..]), 0.0, "and not into the block that has no such track");
}

#[test]
fn the_song_stops_by_itself_once_its_last_block_has_played() {
    let (mut rig, pattern) = clicks_with(&[Some(loud())]);
    rig.block(pattern, 0, 2);
    rig.play_song();
    rig.run(BEAT);
    assert!(rig.controller.telemetry().playing.load(Relaxed));

    rig.run(2 * BEAT);
    assert!(!rig.controller.telemetry().playing.load(Relaxed));
    let position = rig.controller.telemetry().position.load(Relaxed);
    assert!((position - 2 * TICKS_PER_BEAT).abs() < TICKS_PER_BEAT / 50, "it stays at the end: {position}");
}

/// Four beats of clicks, loud on the first: L s s s.
fn four_beats() -> (Rig, Id) {
    let (mut rig, pattern) = clicks_with(&[Some(loud()), Some(soft()), Some(soft()), Some(soft())]);
    rig.block(pattern, 0, 4);
    rig.block(pattern, 4, 4);
    (rig, pattern)
}

#[test]
fn the_loop_plays_its_stretch_of_the_song_round_and_round() {
    let (mut rig, _) = four_beats();
    rig.edit(|e| e.set_loop(Some((3 * TICKS_PER_BEAT, 5 * TICKS_PER_BEAT))).unwrap());
    rig.play_song();
    let heard = beats(&rig.run(9 * BEAT));
    let once_through = [(0, 'L'), (1, 's'), (2, 's')];
    let round_and_round = [(3, 's'), (4, 'L'), (5, 's'), (6, 'L'), (7, 's'), (8, 'L')];
    assert_eq!(heard, [&once_through[..], &round_and_round[..]].concat(), "beats 3 and 4 of the song, over and over");
    assert!(rig.controller.telemetry().playing.load(Relaxed), "a loop does not come to an end");
}

#[test]
fn the_loop_falls_on_the_same_frames_whatever_the_block_size() {
    let sound_at = |block: usize| {
        let (mut rig, _) = four_beats();
        rig.edit(|e| e.set_loop(Some((TICKS_PER_BEAT, 3 * TICKS_PER_BEAT))).unwrap());
        rig.block = block;
        rig.play_song();
        rig.run(8 * BEAT)
    };
    assert!(sound_at(64) == sound_at(1000));
}

#[test]
fn the_loop_is_taken_when_the_song_speeds_up_on_the_frame_before_its_end() {
    // At 101 beats a minute, ten beats end 0.51 of a frame after frame 285 148: that frame is
    // the last one before the end of the loop. A little faster, and the end is on it.
    let (mut rig, pattern) = clicks_with(&[Some(loud())]);
    rig.block(pattern, 0, 12);
    rig.edit(|e| e.set_project("Test", 101.0));
    rig.edit(|e| e.set_loop(Some((0, 10 * TICKS_PER_BEAT))).unwrap());
    rig.play_song();
    rig.run(285_148);
    rig.controller.nudge_tempo(1.03);
    rig.run(3 * BEAT);
    assert!(rig.controller.telemetry().playing.load(Relaxed), "it went round, and did not play on to the end");
}

#[test]
fn a_song_started_after_its_loop_plays_on_to_the_end() {
    let (mut rig, _) = four_beats();
    rig.edit(|e| e.set_loop(Some((0, 2 * TICKS_PER_BEAT))).unwrap());
    rig.sync().unwrap();
    rig.run(1024);
    rig.controller.play_song(6 * TICKS_PER_BEAT);
    assert_eq!(beats(&rig.run(4 * BEAT)), [(0, 's'), (1, 's')], "beats 6 and 7 of the song, then the end");
    assert!(!rig.controller.telemetry().playing.load(Relaxed));
}

#[test]
fn going_round_the_loop_lets_go_of_the_notes_of_the_block_it_leaves() {
    let mut rig = Rig::new();
    let sine = rig.add(table::<Sine>());
    rig.set(sine, sine::RELEASE, 1.0);
    // The note starts on beat 1. The loop goes back to beat 0, where nothing starts.
    let pattern = rig.pattern(sine, 4, 1, &[(0, 1, note(69))]);
    rig.block(pattern, 0, 4);
    rig.edit(|e| e.set_loop(Some((0, 2 * TICKS_PER_BEAT))).unwrap());
    rig.play_song();
    let sound = rig.run(3 * BEAT);
    assert!(peak(&sound[BEAT + 2400..2 * BEAT]) > 0.4, "the note sounds to the end of the loop");
    assert_eq!(peak(&sound[2 * BEAT + 2400..3 * BEAT]), 0.0, "and is not left ringing on the way round");
}

#[test]
fn jumping_to_another_place_lets_go_of_what_was_sounding() {
    let (mut rig, _) = held_note();
    rig.play_song();
    rig.run(BEAT);
    rig.controller.play_song(TICKS_PER_BEAT * 3 / 2);
    let sound = rig.run(BEAT / 2);
    assert_eq!(peak(&sound[2400..]), 0.0, "the note began before the place it jumped to");
}

/// Each time a module was told where the song is, as (the frame, the place in beats, the tempo).
fn told(sound: &[f32]) -> Vec<(usize, f32, f32)> {
    told_where(sound, |left| left > 0.0)
}

/// As `told`, for each time it was told that the song goes on at another tempo.
fn told_of_tempos(sound: &[f32]) -> Vec<(usize, f32, f32)> {
    told_where(sound, |left| left < 0.0)
}

fn told_where(sound: &[f32], wanted: fn(f32) -> bool) -> Vec<(usize, f32, f32)> {
    let frames = sound.chunks(2).enumerate().filter(|(_, sides)| wanted(sides[0]));
    // To the nearest hundredth of a beat: the way to the sound card is not quite at full level.
    let beats = |left: f32| ((left.abs() - 100.0) * 100.0).round() / 100.0;
    frames.map(|(frame, sides)| (frame, beats(sides[0]), sides[1].round())).collect()
}

#[test]
fn a_module_is_told_where_the_song_is_when_it_starts_and_when_it_jumps() {
    let mut rig = Rig::new();
    rig.add(table::<Told>());
    rig.play();
    assert_eq!(told(&rig.stereo(BEAT)), [(0, 0.0, 120.0)], "once, at the start");

    rig.controller.play(TICKS_PER_BEAT * 5 / 2);
    assert_eq!(told(&rig.stereo(BEAT)), [(0, 2.5, 120.0)], "and again when it is sent somewhere else");
    rig.controller.stop();
    assert_eq!(told(&rig.stereo(BEAT)), [], "not while it stands still");
}

#[test]
fn a_module_is_told_each_time_the_loop_goes_back_and_at_the_tempo_of_that_place() {
    // A song of 8 beats. Beat 2 on is at 240, and the loop is beats 1 and 2: a slow beat and a fast one.
    let mut rig = Rig::new();
    let told_it = rig.add(table::<Told>());
    let pattern = rig.pattern(told_it, 1, 1, &[]);
    rig.block(pattern, 0, 8);
    rig.edit(|e| e.add_change(2 * TICKS_PER_BEAT, ChangeTo::Tempo(240.0)).unwrap());
    rig.edit(|e| e.set_loop(Some((TICKS_PER_BEAT, 3 * TICKS_PER_BEAT))).unwrap());
    rig.sync().unwrap();
    rig.run(1024);
    rig.controller.play_song(2 * TICKS_PER_BEAT);
    // Half a beat of the slow tempo to the end of the loop, and then a beat and a half each time round.
    let places = told(&rig.stereo(3 * BEAT));
    assert_eq!(places, [(0, 2.0, 240.0), (BEAT / 2, 1.0, 120.0), (2 * BEAT, 1.0, 120.0)]);
}

#[test]
fn pattern_mode_plays_each_modules_own_pattern_whatever_the_song_holds() {
    let (mut rig, pattern) = clicks_with(&[Some(loud()), Some(soft())]);
    rig.block(pattern, 4, 2);
    rig.play();
    assert_eq!(beats(&rig.run(4 * BEAT)), [(0, 'L'), (1, 's'), (2, 'L'), (3, 's')]);
    assert!(rig.controller.telemetry().playing.load(Relaxed), "and it does not stop at the end of the song");
}

#[test]
fn a_block_edited_while_the_song_plays_is_heard_at_its_new_place() {
    let (mut rig, pattern) = clicks_with(&[Some(loud())]);
    let block = rig.block(pattern, 2, 1);
    rig.block(pattern, 7, 1);
    rig.play_song();
    assert_eq!(beats(&rig.run(BEAT)), []);

    rig.edit(|e| e.change_block(block, |b| b.start = 3 * TICKS_PER_BEAT).unwrap());
    rig.sync().unwrap();
    assert_eq!(beats(&rig.run(4 * BEAT)), [(2, 'L')], "beat 3 of the song, 2 beats after the edit");
}

#[test]
fn a_block_whose_pattern_has_gone_is_passed_over() {
    let (mut rig, pattern) = clicks_with(&[Some(loud())]);
    rig.block(pattern, 0, 1);
    // Not something an edit does: `remove_pattern` takes the blocks too. A file might hold it.
    rig.doc.patterns.clear();
    rig.play_song();
    assert_eq!(beats(&rig.run(2 * BEAT)), []);
}

/// A click on every beat for 8 beats, with the tempo doubled from beat 2 and back at beat 6.
fn with_a_fast_stretch() -> Rig {
    let (mut rig, pattern) = clicks_with(&[Some(loud())]);
    rig.block(pattern, 0, 8);
    rig.edit(|e| e.add_change(2 * TICKS_PER_BEAT, ChangeTo::Tempo(240.0)).unwrap());
    rig.edit(|e| e.add_change(6 * TICKS_PER_BEAT, ChangeTo::Tempo(120.0)).unwrap());
    rig
}

#[test]
fn the_tempo_changes_where_the_song_says_it_does() {
    let mut rig = with_a_fast_stretch();
    rig.play_song();
    let heard = clicks(&rig.run(7 * BEAT)).iter().map(|frame| *frame as f64 / BEAT as f64).collect::<Vec<_>>();
    assert_eq!(heard, [0.0, 1.0, 2.0, 2.5, 3.0, 3.5, 4.0, 5.0], "beats 2 to 5 of the song go by twice as fast");
    assert!(!rig.controller.telemetry().playing.load(Relaxed), "8 beats of song took 6 beats of time");
    assert_eq!(rig.controller.telemetry().song_ends.load(Relaxed), 1);
}

#[test]
fn a_note_on_the_row_where_the_tempo_changes_plays_once_whatever_the_two_tempos_are() {
    // A click on every beat of 40, and another tempo at every second beat: none of them has
    // a whole number of frames to the beat, so a change falls anywhere inside a frame.
    let (mut rig, pattern) = clicks_with(&[Some(loud())]);
    rig.block(pattern, 0, 40);
    rig.edit(|e| e.set_project("Test", 130.0));
    for (i, beat) in (2..40).step_by(2).enumerate() {
        let tempo = [110.0, 150.0, 97.3, 201.7, 61.9, 133.1][i % 6];
        rig.edit(|e| e.add_change(beat * TICKS_PER_BEAT, ChangeTo::Tempo(tempo)).unwrap());
    }
    rig.play_song();
    // Time enough for the slow stretches: the song stops by itself at its end.
    let sound = rig.run(80 * BEAT);
    let heard: Vec<f32> = clicks(&sound).iter().map(|frame| sound[*frame]).collect();
    assert_eq!(heard, vec![1.0; 40], "each beat clicks once, at full level");
}

#[test]
fn a_module_is_told_where_the_song_goes_on_at_another_tempo() {
    let mut rig = Rig::new();
    let told_it = rig.add(table::<Told>());
    let pattern = rig.pattern(told_it, 1, 1, &[]);
    rig.block(pattern, 0, 8);
    rig.edit(|e| e.add_change(2 * TICKS_PER_BEAT, ChangeTo::Tempo(240.0)).unwrap());
    rig.edit(|e| e.add_change(6 * TICKS_PER_BEAT, ChangeTo::Tempo(120.0)).unwrap());
    rig.play_song();
    let sound = rig.stereo(6 * BEAT);
    assert_eq!(told_of_tempos(&sound), [(2 * BEAT, 2.0, 240.0), (4 * BEAT, 6.0, 120.0)]);
    assert_eq!(told(&sound), [(0, 0.0, 120.0)], "which is not a jump");
}

#[test]
fn a_nudge_plays_the_song_faster_for_as_long_as_it_lasts() {
    let (mut rig, pattern) = clicks_with(&[Some(loud())]);
    rig.block(pattern, 0, 16);
    rig.play_song();
    rig.controller.nudge_tempo(2.0);
    let fast = clicks(&rig.run(2 * BEAT));
    assert_eq!(fast, [0, BEAT / 2, BEAT, BEAT * 3 / 2], "twice as fast");
    rig.controller.nudge_tempo(1.0);
    assert_eq!(clicks(&rig.run(2 * BEAT)), [0, BEAT], "and then as it was");
}

#[test]
fn a_change_of_tempo_falls_on_the_same_frame_whatever_the_block_size() {
    let sound_at = |block: usize| {
        let mut rig = with_a_fast_stretch();
        rig.block = block;
        rig.play_song();
        rig.run(7 * BEAT)
    };
    assert!(sound_at(64) == sound_at(1000));
}

#[test]
fn a_song_started_part_of_the_way_through_plays_at_the_tempo_of_that_place() {
    let mut rig = with_a_fast_stretch();
    rig.sync().unwrap();
    rig.run(1024);
    rig.controller.play_song(4 * TICKS_PER_BEAT);
    assert_eq!(clicks(&rig.run(2 * BEAT)), [0, BEAT / 2, BEAT], "beats 4 and 5 at the fast tempo, then beat 6");
}

#[test]
fn the_loop_goes_back_to_the_tempo_of_its_start() {
    let mut rig = with_a_fast_stretch();
    rig.edit(|e| e.set_loop(Some((TICKS_PER_BEAT, 3 * TICKS_PER_BEAT))).unwrap());
    rig.play_song();
    // Beat 1 is slow and beat 2 is fast, so each time round takes a beat and a half.
    let heard = clicks(&rig.run(5 * BEAT)).iter().map(|frame| *frame as f64 / BEAT as f64).collect::<Vec<_>>();
    assert_eq!(heard, [0.0, 1.0, 2.0, 2.5, 3.5, 4.0]);
}

#[test]
fn pattern_mode_keeps_to_the_tempo_the_song_starts_at() {
    let mut rig = with_a_fast_stretch();
    rig.play();
    assert_eq!(clicks(&rig.run(4 * BEAT)), [0, BEAT, 2 * BEAT, 3 * BEAT]);
}

/// A click on the first beat of a two beat song, heard only as its echo: through a delay
/// that is held at one beat, with no feedback.
fn with_an_echo_a_beat_long() -> Rig {
    let mut rig = Rig::new();
    let clicks = rig.add_alone(table::<Clicks>());
    let pattern = rig.rows(clicks, 1, &[60, 60]);
    rig.edit(|e| e.set_cells(pattern, 0, vec![(1, Cell::default())]).unwrap());
    rig.block(pattern, 0, 2);
    let delay = rig.add(table::<noot_modules::Delay>());
    rig.link(clicks, delay);
    rig.set(delay, noot_modules::delay::FEEDBACK, 0.0);
    rig.set(delay, noot_modules::delay::MIX, 1.0);
    rig.hold(delay, noot_modules::delay::TIME, 1.0);
    rig
}

#[test]
fn a_time_setting_held_in_beats_lasts_that_many_beats_at_the_tempo_of_the_song() {
    let mut rig = with_an_echo_a_beat_long();
    rig.play_song();
    assert_eq!(clicks(&rig.run(2 * BEAT)), [BEAT], "at 120 beats a minute the echo is half a second late");

    let mut slow = with_an_echo_a_beat_long();
    slow.edit(|e| e.set_project("Test", 60.0));
    slow.play_song();
    assert_eq!(clicks(&slow.run(4 * BEAT)), [2 * BEAT], "at 60 it is a second late");
}

#[test]
fn a_time_setting_held_in_beats_stays_within_what_the_module_can_do() {
    let mut rig = with_an_echo_a_beat_long();
    // 16 beats at 20 beats a minute would be 48 seconds. The delay holds 4.
    rig.edit(|e| e.set_project("Test", 20.0));
    let delay = rig.doc.modules.last().unwrap().id;
    rig.hold(delay, noot_modules::delay::TIME, 16.0);
    rig.play_song();
    assert_eq!(clicks(&rig.run(10 * BEAT)), [8 * BEAT], "4 seconds late");
}

/// The frames at which a tone of the metronome starts: sound after a stretch of silence.
fn tones(sound: &[f32]) -> Vec<usize> {
    let loud = clicks(sound);
    let starts = |n: &usize| *n == 0 || loud[*n] - loud[*n - 1] > 1000;
    (0..loud.len()).filter(starts).map(|n| loud[n]).collect()
}

#[test]
fn in_the_song_the_metronome_follows_the_time_signatures_of_the_song() {
    let mut rig = Rig::new();
    let quiet = rig.add(table::<Clicks>());
    let rest = rig.pattern(quiet, 8, 1, &[]);
    rig.block(rest, 0, 8);
    rig.edit(|e| e.set_signature(2, 4).unwrap());
    rig.edit(|e| e.add_change(3 * TICKS_PER_BEAT, ChangeTo::Signature(3, 8)).unwrap());
    // The patterns would be counted in fives: the song has its own bars.
    rig.controller.set_metronome(Some((5, 4)));
    rig.play_song();
    let sound = rig.run(6 * BEAT);
    let eighth = BEAT / 2;
    let high = |at: usize| cycles(&sound[at..at + 492]) == 20;
    let heard: Vec<(usize, bool)> = tones(&sound).into_iter().map(|at| (at, high(at))).collect();
    let expected = [
        (0, true),
        (BEAT, false),
        (2 * BEAT, true),
        // The new time signature starts a bar of its own, one beat into the bar before.
        (3 * BEAT, true),
        (3 * BEAT + eighth, false),
        (4 * BEAT, false),
        (4 * BEAT + eighth, true),
        (5 * BEAT, false),
        (5 * BEAT + eighth, false),
    ];
    assert_eq!(heard, expected);
}

/// A steady level of 1 through a gain with an automation track: the gain is 0 at the start
/// of the song and 2, the top of its knob, from beat 4 on. Its knob is at 1. The song is 8
/// beats long: the gain has a block of an empty pattern.
fn gain_with_a_track() -> (Rig, Id) {
    let mut rig = Rig::new();
    let steady = rig.add_alone(table::<Steady>());
    let gain = rig.add(table::<Gain>());
    rig.link(steady, gain);
    rig.edit(|e| e.add_automation(gain, 0, vec![(0, 0.0), (4 * TICKS_PER_BEAT, 1.0)]).unwrap());
    let pattern = rig.pattern(gain, 4, 1, &[]);
    rig.block(pattern, 0, 8);
    (rig, gain)
}

/// The level at each of these beats, to a tenth.
fn levels(sound: &[f32], beats: [usize; 4]) -> [f32; 4] {
    beats.map(|beat| (sound[beat * BEAT] * 10.0).round() / 10.0)
}

#[test]
fn an_automation_track_has_its_setting_while_the_song_plays() {
    let (mut rig, _) = gain_with_a_track();
    rig.play_song();
    assert_eq!(levels(&rig.run(7 * BEAT), [1, 2, 4, 6]), [0.5, 1.0, 2.0, 2.0]);
}

#[test]
fn an_automation_track_has_its_setting_while_the_launcher_plays() {
    let (mut rig, _) = gain_with_a_track();
    rig.settle();
    rig.controller.play_launcher(0);
    assert_eq!(levels(&rig.run(7 * BEAT), [1, 2, 4, 6]), [0.5, 1.0, 2.0, 2.0]);
}

#[test]
fn an_automation_track_does_nothing_while_patterns_play_and_the_knob_has_the_setting() {
    let (mut rig, gain) = gain_with_a_track();
    rig.play();
    assert_eq!(levels(&rig.run(7 * BEAT), [1, 2, 4, 6]), [1.0; 4]);
    rig.set(gain, 0, 0.5);
    rig.settle();
    assert_eq!(levels(&rig.run(7 * BEAT), [1, 2, 4, 6]), [0.5; 4]);
}

#[test]
fn a_knob_that_is_turned_while_the_song_plays_goes_back_to_its_automation_track() {
    let (mut rig, gain) = gain_with_a_track();
    rig.play_song();
    rig.run(5 * BEAT);
    rig.set(gain, 0, 0.5);
    rig.settle();
    assert_eq!(levels(&rig.run(2 * BEAT), [0, 1, 1, 1]), [2.0; 4]);
}
