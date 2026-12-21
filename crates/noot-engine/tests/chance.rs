//! The chance and condition columns: cells that play only some of the times their pattern
//! comes round.
// Tests are not real-time code.
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

mod common;

use common::*;
use noot_doc::{Cell, Condition, Note};
use noot_module_api::table;

// In a debug build, any allocation inside `assert_no_alloc` aborts the test run.
#[cfg(debug_assertions)]
#[global_allocator]
static ALLOC: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

const C: i32 = 60;
const G: i32 = 67;

/// A module that says which notes it is played, with a pattern of one beat: a C on the
/// beat, which always plays, and a G half way through it, which plays as `sometimes` says.
/// The song has a block of the pattern that plays it this many times.
fn with_a_g_that_plays(sometimes: Cell, times: i64) -> Rig {
    let mut rig = Rig::new();
    let module = rig.add(table::<Heard>());
    let pattern = rig.rows(module, 2, &[C, G]);
    rig.edit(|e| e.set_cells(pattern, 0, vec![(1, Cell { note: Note::On(G), ..sometimes })]).unwrap());
    rig.block(pattern, 0, times);
    rig
}

fn chance(of_a_hundred: u8) -> Cell {
    Cell { chance: Some(of_a_hundred), ..Cell::default() }
}

fn when(condition: Condition) -> Cell {
    Cell { condition: Some(condition), ..Cell::default() }
}

/// For each time round of the pattern, whether this note was played in it.
fn played(sound: &[f32], step: i32) -> Vec<bool> {
    sound.chunks(BEAT).map(|round| round.iter().any(|level| level.round() as i32 == step)).collect()
}

fn count(played: &[bool]) -> usize {
    played.iter().filter(|played| **played).count()
}

#[test]
fn a_note_with_a_chance_plays_about_that_often_and_the_note_before_it_every_time() {
    let mut rig = with_a_g_that_plays(chance(50), 200);
    rig.play_song();
    let sound = rig.run(200 * BEAT);
    assert_eq!(count(&played(&sound, C)), 200);
    let sometimes = count(&played(&sound, G));
    assert!((70..=130).contains(&sometimes), "the G played {sometimes} times in 200");
}

#[test]
fn a_chance_of_none_in_a_hundred_never_plays_and_a_small_chance_seldom() {
    let mut rig = with_a_g_that_plays(chance(0), 100);
    rig.play_song();
    assert_eq!(count(&played(&rig.run(100 * BEAT), G)), 0);

    let mut rig = with_a_g_that_plays(chance(10), 200);
    rig.play_song();
    let seldom = count(&played(&rig.run(200 * BEAT), G));
    assert!((5..=40).contains(&seldom), "the G played {seldom} times in 200");
}

#[test]
fn the_same_choices_are_made_each_time_a_song_is_rendered() {
    let rendered = || {
        let mut rig = with_a_g_that_plays(chance(50), 64);
        rig.play_song();
        played(&rig.run(64 * BEAT), G)
    };
    assert_eq!(rendered(), rendered(), "so that the stems of a render add up to its mix");
}

#[test]
fn the_choices_are_made_again_each_time_play_starts_and_each_time_the_loop_comes_round() {
    let mut rig = with_a_g_that_plays(chance(50), 32);
    rig.play_song();
    let first = played(&rig.run(32 * BEAT), G);
    rig.controller.play_song(0);
    let second = played(&rig.run(32 * BEAT), G);
    assert_ne!(first, second, "played again from the start");

    let mut rig = with_a_g_that_plays(chance(50), 32);
    rig.edit(|e| e.set_loop(Some((0, 32 * noot_core::TICKS_PER_BEAT))).unwrap());
    rig.play_song();
    let sound = rig.run(64 * BEAT);
    assert_ne!(played(&sound[..32 * BEAT], G), played(&sound[32 * BEAT..], G), "the second time through the loop");
}

#[test]
fn a_note_with_a_condition_plays_on_the_times_round_that_it_names() {
    let heard = |condition: Condition| {
        let mut rig = with_a_g_that_plays(when(condition), 8);
        rig.play_song();
        let sound = rig.run(8 * BEAT);
        assert_eq!(count(&played(&sound, C)), 8, "the note with no condition plays every time");
        played(&sound, G).iter().map(|played| if *played { 'x' } else { '-' }).collect::<String>()
    };
    assert_eq!(heard(Condition::First), "x-------");
    assert_eq!(heard(Condition::Every { turn: 2, of: 2 }), "-x-x-x-x");
    assert_eq!(heard(Condition::Every { turn: 3, of: 4 }), "--x---x-");
    assert_eq!(heard(Condition::Every { turn: 1, of: 3 }), "x--x--x-");
}

#[test]
fn the_times_round_are_counted_in_each_block_from_where_its_pattern_starts() {
    let mut rig = with_a_g_that_plays(when(Condition::First), 3);
    let pattern = rig.doc.patterns[0].id;
    rig.block(pattern, 4, 3);
    rig.play_song();
    let heard: String = played(&rig.run(7 * BEAT), G).iter().map(|played| if *played { 'x' } else { '-' }).collect();
    assert_eq!(heard, "x---x--", "the first time round of each of the two blocks");
}

#[test]
fn a_pattern_that_plays_on_its_own_counts_its_times_round_from_the_start() {
    let mut rig = with_a_g_that_plays(when(Condition::Every { turn: 2, of: 2 }), 1);
    rig.play();
    assert_eq!(played(&rig.run(4 * BEAT), G), [false, true, false, true]);
}

#[test]
fn a_note_for_fills_plays_only_while_fill_is_held() {
    let mut rig = with_a_g_that_plays(when(Condition::Fill), 6);
    rig.play_song();
    assert_eq!(played(&rig.run(2 * BEAT), G), [false, false]);
    rig.controller.set_fill(true);
    assert_eq!(played(&rig.run(2 * BEAT), G), [true, true]);
    rig.controller.set_fill(false);
    assert_eq!(played(&rig.run(2 * BEAT), G), [false, false]);
}
