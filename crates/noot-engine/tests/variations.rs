//! Variations of a pattern, and blocks that play them in turn.
// Tests are not real-time code.
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

mod common;

use common::*;
use noot_core::TICKS_PER_BEAT as BEATS;
use noot_doc::{Cell, Id, Note};
use noot_module_api::table;

// In a debug build, any allocation inside `assert_no_alloc` aborts the test run.
#[cfg(debug_assertions)]
#[global_allocator]
static ALLOC: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

/// The steps of the notes that a module was played, for each bar of four beats.
fn heard(sound: &[f32]) -> Vec<Vec<i32>> {
    let bars = sound.chunks(4 * BEAT);
    bars.map(|bar| bar.iter().filter(|level| **level != 0.0).map(|level| level.round() as i32).collect()).collect()
}

const BEAT_OF_THE_ORIGINAL: [i32; 4] = [60, 62, 64, 65];
/// The variation has a fill on the last beat.
const BEAT_OF_THE_VARIATION: [i32; 4] = [60, 62, 64, 72];

/// A module that says which notes it is played, with a pattern of one bar that has a note
/// to the beat, and a variation of it with another last note. Returns (rig, original,
/// variation).
fn with_a_variation() -> (Rig, Id, Id) {
    let mut rig = Rig::new();
    let module = rig.add(table::<Heard>());
    let original = rig.rows(module, 1, &BEAT_OF_THE_ORIGINAL);
    let variation = rig.edit(|e| {
        let variation = e.add_variation(original).unwrap();
        e.set_cells(variation, 0, vec![(3, Cell { note: Note::On(72), ..Cell::default() })]).unwrap();
        variation
    });
    (rig, original, variation)
}

#[test]
fn a_variation_plays_as_its_original_but_for_what_it_has_overwritten() {
    let (mut rig, original, variation) = with_a_variation();
    rig.block(original, 0, 4);
    rig.block(variation, 4, 4);
    rig.play_song();
    assert_eq!(heard(&rig.run(8 * BEAT)), [BEAT_OF_THE_ORIGINAL, BEAT_OF_THE_VARIATION]);
}

#[test]
fn a_change_to_the_original_is_heard_in_its_variation() {
    let (mut rig, original, variation) = with_a_variation();
    rig.block(variation, 0, 12);
    rig.play_song();
    assert_eq!(heard(&rig.run(4 * BEAT)), [BEAT_OF_THE_VARIATION]);

    rig.edit(|e| e.set_cells(original, 0, vec![(0, Cell { note: Note::On(48), ..Cell::default() })]).unwrap());
    // Giving the engine the change takes the first 1024 frames of the second time round.
    rig.settle();
    rig.run(4 * BEAT - 1024);
    assert_eq!(heard(&rig.run(4 * BEAT)), [[48, 62, 64, 72]], "the new first note, and its own last note");
}

#[test]
fn a_block_with_an_order_plays_a_variation_each_time_round() {
    let (mut rig, original, _) = with_a_variation();
    let block = rig.block(original, 0, 20);
    // "1 1 2": the original twice, then the variation, and round again.
    rig.edit(|e| e.change_block(block, |b| b.order[..3].copy_from_slice(&[1, 1, 2])).unwrap());
    rig.play_song();
    let (first, second) = (BEAT_OF_THE_ORIGINAL, BEAT_OF_THE_VARIATION);
    assert_eq!(heard(&rig.run(20 * BEAT)), [first, first, second, first, first]);
}

#[test]
fn a_block_that_starts_part_of_the_way_into_its_pattern_goes_to_the_next_in_its_order_where_the_pattern_comes_round() {
    let (mut rig, original, _) = with_a_variation();
    let block = rig.block(original, 0, 6);
    // It starts half a bar into the pattern, and plays "1 2".
    rig.edit(|e| e.change_block(block, |b| (b.offset, b.order[0], b.order[1]) = (2 * BEATS, 1, 2)).unwrap());
    rig.play_song();
    let sound = rig.run(6 * BEAT);
    assert_eq!(heard(&sound[..2 * BEAT]), [[64, 65]], "the second half of the original");
    assert_eq!(heard(&sound[2 * BEAT..]), [BEAT_OF_THE_VARIATION]);
}
