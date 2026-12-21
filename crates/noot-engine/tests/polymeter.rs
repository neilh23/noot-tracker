//! Polymeter and fit: a pattern that goes round at its own length and drifts against the
//! bars of the song, a block that starts its pattern again on the bar, and a pattern whose
//! beats are fitted into another number of beats of the song.
// Tests are not real-time code.
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

mod common;

use common::*;
use noot_core::TICKS_PER_BEAT;
use noot_doc::{Cell, ChangeTo, Condition, Id};
use noot_module_api::table;

// In a debug build, any allocation inside `assert_no_alloc` aborts the test run.
#[cfg(debug_assertions)]
#[global_allocator]
static ALLOC: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

/// A click at half level, to tell it from one at full level.
fn soft() -> Cell {
    Cell { volume: Some(64), ..note(60) }
}

/// The clicks in a sound, each as (where it is, in beats of the song, 'L' for loud or 's' for soft).
fn heard(sound: &[f32]) -> Vec<(f64, char)> {
    let clicks = sound.iter().enumerate().filter(|(_, level)| **level != 0.0);
    clicks.map(|(frame, level)| (frame as f64 / BEAT as f64, if *level > 0.9 { 'L' } else { 's' })).collect()
}

/// A click module with a pattern in 7/8: seven rows, two to the beat, which is three and a
/// half beats. A loud click on its first row, and a soft one three beats in.
fn seven_eight() -> (Rig, Id) {
    let mut rig = Rig::new();
    let clicks = rig.add(table::<Clicks>());
    let pattern = rig.pattern(clicks, 7, 2, &[(0, 0, note(60)), (0, 6, soft())]);
    (rig, pattern)
}

#[test]
fn a_pattern_goes_round_at_its_own_length_and_drifts_against_the_bars_of_the_song() {
    let (mut rig, pattern) = seven_eight();
    rig.block(pattern, 0, 32);
    rig.play_song();
    let loud: Vec<f64> =
        heard(&rig.run(32 * BEAT)).iter().filter(|click| click.1 == 'L').map(|click| click.0).collect();
    // Every three and a half beats. After seven bars of 4/4 it is at its top on a bar line again.
    assert_eq!(loud, [0.0, 3.5, 7.0, 10.5, 14.0, 17.5, 21.0, 24.5, 28.0, 31.5]);
}

#[test]
fn a_riff_in_seven_eight_lines_up_with_the_bars_every_seven_bars_however_long_it_plays() {
    let (mut rig, pattern) = seven_eight();
    // Four hours at 120 beats a minute.
    let bars = 7_200;
    rig.block(pattern, 0, bars * 4);
    assert!(rig.sync().unwrap());
    rig.run(1024);
    // From seven bars in, from the middle of the song, and near its end.
    for bar in [7, 7 * 500, 7 * 1_027] {
        rig.controller.play_song(bar * 4 * TICKS_PER_BEAT);
        let sound = rig.run(29 * BEAT);
        let on_a_bar = |click: &(f64, char)| click.1 == 'L' && click.0 % 4.0 == 0.0;
        let lined_up: Vec<f64> = heard(&sound).iter().filter(|click| on_a_bar(click)).map(|click| click.0).collect();
        assert_eq!(lined_up, [0.0, 28.0], "from bar {bar}: on the bar line to the frame, and next after seven bars");
    }
}

#[test]
fn a_block_can_start_its_pattern_again_at_every_bar_of_the_song() {
    let (mut rig, pattern) = seven_eight();
    let block = rig.block(pattern, 0, 12);
    rig.edit(|e| e.change_block(block, |b| b.restart = 1).unwrap());
    rig.play_song();
    // In each bar: the top, the soft click, and the top again half a beat before the bar
    // ends. The next bar starts the pattern again.
    let bar = |at: f64| [(at, 'L'), (at + 3.0, 's'), (at + 3.5, 'L')];
    assert_eq!(heard(&rig.run(13 * BEAT)), [bar(0.0), bar(4.0), bar(8.0)].concat());
}

#[test]
fn a_block_can_start_its_pattern_again_at_every_few_bars() {
    let (mut rig, pattern) = seven_eight();
    let block = rig.block(pattern, 0, 16);
    rig.edit(|e| e.change_block(block, |b| b.restart = 2).unwrap());
    rig.play_song();
    let two_bars = |at: f64| [(at, 'L'), (at + 3.0, 's'), (at + 3.5, 'L'), (at + 6.5, 's'), (at + 7.0, 'L')];
    assert_eq!(heard(&rig.run(16 * BEAT)), [two_bars(0.0), two_bars(8.0)].concat());
}

#[test]
fn the_bars_a_pattern_starts_again_on_are_the_bars_of_the_song() {
    let (mut rig, pattern) = seven_eight();
    let block = rig.block(pattern, 0, 10);
    rig.edit(|e| e.change_block(block, |b| b.restart = 1).unwrap());
    // A bar of 4/4, and then bars of 3/4: the soft click, three beats in, is never reached there.
    rig.edit(|e| e.add_change(4 * TICKS_PER_BEAT, ChangeTo::Signature(3, 4)).unwrap());
    rig.play_song();
    assert_eq!(heard(&rig.run(10 * BEAT)), [(0.0, 'L'), (3.0, 's'), (3.5, 'L'), (4.0, 'L'), (7.0, 'L')]);
}

/// A click module with a pattern of three beats, one row to the beat, in a block of five
/// bars of 4/4 that starts the pattern again at every bar. So each bar has two times round:
/// one from its first beat, and one from its fourth beat that is cut off after a beat.
fn three_beats_in_bars_of_four(first_row: Cell) -> (Rig, Id, Id) {
    let mut rig = Rig::new();
    let clicks = rig.add(table::<Clicks>());
    let pattern = rig.pattern(clicks, 3, 1, &[(0, 0, first_row)]);
    let block = rig.block(pattern, 0, 20);
    rig.edit(|e| e.change_block(block, |b| b.restart = 1).unwrap());
    (rig, pattern, block)
}

#[test]
fn a_pattern_that_starts_again_on_the_bar_goes_on_counting_its_times_round() {
    // A click on one time round in three: the first, the fourth, the seventh and the tenth.
    let every_third = Cell { condition: Some(Condition::Every { turn: 1, of: 3 }), ..note(60) };
    let (mut rig, ..) = three_beats_in_bars_of_four(every_third);
    rig.play_song();
    let clicks: Vec<f64> = heard(&rig.run(20 * BEAT)).iter().map(|click| click.0).collect();
    assert_eq!(clicks, [0.0, 7.0, 12.0, 19.0]);
}

#[test]
fn a_block_that_plays_variations_in_turn_goes_on_through_them_where_its_pattern_starts_again() {
    let (mut rig, pattern, block) = three_beats_in_bars_of_four(note(60));
    // The second variation is soft. The order is the original twice, and then the variation.
    rig.edit(|e| {
        let variation = e.add_variation(pattern).unwrap();
        e.set_cells(variation, 0, vec![(0, soft())]).unwrap();
        e.change_block(block, |b| b.order[..3].copy_from_slice(&[1, 1, 2])).unwrap();
    });
    rig.play_song();
    let turns: String = heard(&rig.run(12 * BEAT)).iter().map(|click| click.1).collect();
    assert_eq!(turns, "LLsLLs", "two times round in each bar");
}

/// A click module with a pattern of three beats and a click on each, fitted so that its
/// three beats are played in the time of four beats of the song.
fn three_against_four() -> (Rig, Id) {
    let mut rig = Rig::new();
    let clicks = rig.add(table::<Clicks>());
    let pattern = rig.pattern(clicks, 3, 1, &[(0, 0, note(60)), (0, 1, soft()), (0, 2, soft())]);
    rig.edit(|e| e.change_pattern(pattern, |p| p.fit = Some((3, 4))).unwrap());
    (rig, pattern)
}

/// A third of a bar of four beats is 32 000 frames.
const THIRD: usize = 4 * BEAT / 3;

#[test]
fn a_pattern_that_is_fitted_plays_its_beats_evenly_in_the_beats_of_the_song_it_is_fitted_to() {
    let (mut rig, pattern) = three_against_four();
    rig.block(pattern, 4, 8);
    rig.play_song();
    let sound = rig.run(12 * BEAT);
    let frames: Vec<usize> = (0..6).map(|beat| 4 * BEAT + beat * THIRD).collect();
    assert_eq!(clicks(&sound), frames, "three even clicks in each bar of the block");
    assert_eq!(heard(&sound).iter().map(|click| click.1).collect::<String>(), "LssLss");
}

#[test]
fn a_pattern_that_is_fitted_plays_at_its_fitted_speed_by_itself_too() {
    let (mut rig, _) = three_against_four();
    rig.play();
    assert_eq!(clicks(&rig.run(8 * BEAT)), (0..6).map(|beat| beat * THIRD).collect::<Vec<_>>());
}
