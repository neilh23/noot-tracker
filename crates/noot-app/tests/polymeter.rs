//! Polymeter and fit, as they are set in the song: a fit that is typed, a block whose end is
//! dragged to fit its pattern to another length, and a block that starts its pattern again
//! on the bar.

mod common;

use common::*;
use noot_app::{Action, Selected, Tab, play_row};
use noot_core::TICKS_PER_BEAT as BEATS;
use noot_doc::{Block, Id, Pattern};

/// A sine with a pattern of three beats, four rows to the beat, shown in the song editor.
/// Returns (studio, pattern).
fn three_beats() -> (Studio, Id) {
    let mut studio = Studio::new();
    let sine = studio.add_wired("noot.sine");
    studio.run(Action::AddPattern(sine));
    studio.run(Action::SetRows(12));
    let pattern = studio.app.pattern().unwrap().id;
    studio.run(Action::ShowTab(Tab::Song));
    (studio, pattern)
}

/// Puts a block of the pattern at the start of the song, this many beats long.
fn block_of(studio: &mut Studio, pattern: Id, beats: i64) -> Id {
    studio.run(Action::AddBlock { pattern, start: 0 });
    let Selected::Block(id) = studio.app.view.selected else { panic!("no block was added: {}", studio.app.status) };
    studio.run(Action::ResizeBlock { id, length: beats * BEATS, done: true });
    id
}

fn pattern_of(studio: &Studio, id: Id) -> Pattern {
    Pattern::clone(studio.app.doc().pattern(id).unwrap())
}

fn block(studio: &Studio, id: Id) -> Block {
    *studio.app.doc().block(id).unwrap().1
}

#[test]
fn a_fit_is_typed_as_two_numbers_and_the_pattern_lasts_that_many_beats_of_the_song() {
    let (mut studio, pattern) = three_beats();
    let typed = |studio: &mut Studio, fit: &str| {
        studio.run(Action::SetFit { pattern, fit: fit.into() });
        pattern_of(studio, pattern).fit
    };
    assert_eq!(typed(&mut studio, "3:4"), Some((3, 4)));
    assert_eq!(pattern_of(&studio, pattern).length(), 4 * BEATS, "its three beats in the time of four");
    assert_eq!(studio.app.undo_label(), Some("Fit Pattern 1 3:4"));
    // It is kept in its lowest terms, and spaces do not matter.
    assert_eq!((typed(&mut studio, "6:8"), typed(&mut studio, " 2 : 3 ")), (Some((3, 4)), Some((2, 3))));

    // Nothing, or the same number twice, is a pattern at the beat of the song.
    assert_eq!(typed(&mut studio, ""), None);
    assert_eq!(studio.app.undo_label(), Some("Play Pattern 1 at the beat of the song"));
    assert_eq!((typed(&mut studio, "5:7"), typed(&mut studio, "4:4")), (Some((5, 7)), None));
}

#[test]
fn a_fit_that_makes_no_sense_is_refused_and_says_how_one_is_written() {
    let (mut studio, pattern) = three_beats();
    studio.run(Action::SetFit { pattern, fit: "3:4".into() });
    for wrong in ["three", "3", "3:", "0:4", "3:0", "3:4:5"] {
        studio.run(Action::SetFit { pattern, fit: wrong.into() });
        assert!(studio.app.status.starts_with("A fit is two numbers, as in 3:4"), "{wrong}: {}", studio.app.status);
        assert_eq!(pattern_of(&studio, pattern).fit, Some((3, 4)), "{wrong} changes nothing");
    }
    studio.run(Action::SetFit { pattern, fit: "65:2".into() });
    assert_eq!(studio.app.status, "That is a fit of 65:2. Neither number of a fit can be more than 64");
    assert_eq!(pattern_of(&studio, pattern).fit, Some((3, 4)));
}

#[test]
fn the_end_of_a_block_dragged_with_the_fit_key_fits_its_pattern_to_the_new_length() {
    let (mut studio, pattern) = three_beats();
    let id = block_of(&mut studio, pattern, 3);
    // Dragged from three beats to four, by way of three and a half.
    studio.run(Action::FitBlock { id, end: 7 * BEATS / 2, done: false });
    studio.run(Action::FitBlock { id, end: 4 * BEATS, done: true });
    assert_eq!((block(&studio, id).length, pattern_of(&studio, pattern).fit), (4 * BEATS, Some((3, 4))));
    assert_eq!(pattern_of(&studio, pattern).length(), 4 * BEATS, "the block still plays its pattern once");
    // The drag is one step to undo.
    assert_eq!(studio.app.undo_label(), Some("Fit block"));
    studio.run(Action::Undo);
    assert_eq!((block(&studio, id).length, pattern_of(&studio, pattern).fit), (3 * BEATS, None));

    // A block that plays its pattern twice still plays it twice.
    studio.run(Action::ResizeBlock { id, length: 6 * BEATS, done: true });
    studio.run(Action::FitBlock { id, end: 8 * BEATS, done: true });
    assert_eq!((block(&studio, id).length, pattern_of(&studio, pattern).fit), (8 * BEATS, Some((3, 4))));
    // Dragged back to where it was, the pattern is at the beat of the song again.
    studio.run(Action::FitBlock { id, end: 6 * BEATS, done: true });
    assert_eq!((block(&studio, id).length, pattern_of(&studio, pattern).fit), (6 * BEATS, None));
}

#[test]
fn a_block_that_starts_part_of_the_way_into_its_pattern_still_does_when_it_is_fitted() {
    let (mut studio, pattern) = three_beats();
    let id = block_of(&mut studio, pattern, 6);
    // The block starts a beat and a half later: half way through its pattern.
    studio.run(Action::TrimBlock { id, start: 3 * BEATS / 2, done: true });
    assert_eq!((block(&studio, id).length, block(&studio, id).offset), (9 * BEATS / 2, 3 * BEATS / 2));
    studio.run(Action::FitBlock { id, end: 3 * BEATS / 2 + 6 * BEATS, done: true });
    assert_eq!(pattern_of(&studio, pattern).fit, Some((3, 4)));
    assert_eq!(block(&studio, id).offset, 2 * BEATS, "half way through a pattern that now lasts four beats");
}

#[test]
fn a_block_is_not_fitted_to_a_length_that_no_small_numbers_say() {
    let (mut studio, pattern) = three_beats();
    let id = block_of(&mut studio, pattern, 3);
    studio.run(Action::FitBlock { id, end: 3 * BEATS + BEATS / 128, done: true });
    assert_eq!(studio.app.status, "That is a fit of 384:385. Neither number of a fit can be more than 64");
    assert_eq!((block(&studio, id).length, pattern_of(&studio, pattern).fit), (3 * BEATS, None));
}

#[test]
fn a_block_can_be_told_to_start_its_pattern_again_at_every_bar_or_every_few_bars() {
    let (mut studio, pattern) = three_beats();
    let id = block_of(&mut studio, pattern, 8);
    assert_eq!(block(&studio, id).restart, 0, "a new block lets its pattern go round at its own length");
    let beats = |studio: &Studio| -> Vec<i64> {
        studio.app.passes(&pattern_of(studio, pattern)).iter().map(|pass| pass / BEATS).collect()
    };
    assert_eq!(beats(&studio), [0, 3, 6], "each time round begins where the last one ends");

    studio.run(Action::SetBlockRestart { id, bars: 1 });
    assert_eq!(studio.app.undo_label(), Some("A block of Pattern 1 starts again at every bar"));
    assert_eq!((block(&studio, id).restart, beats(&studio)), (1, vec![0, 3, 4, 7]));

    studio.run(Action::SetBlockRestart { id, bars: 2 });
    assert_eq!(studio.app.undo_label(), Some("A block of Pattern 1 starts again every 2 bars"));
    assert_eq!(beats(&studio), [0, 3, 6]);

    studio.run(Action::SetBlockRestart { id, bars: 0 });
    assert_eq!(studio.app.undo_label(), Some("A block of Pattern 1 goes round at its own length"));
    assert_eq!(block(&studio, id).restart, 0);
}

#[test]
fn a_copy_of_a_block_starts_its_pattern_again_as_often_as_the_block_it_was_copied_from() {
    let (mut studio, pattern) = three_beats();
    let id = block_of(&mut studio, pattern, 8);
    studio.run(Action::SetBlockRestart { id, bars: 1 });
    studio.run(Action::CopyBlock { id, start: 8 * BEATS });
    let restarts: Vec<u8> = studio.app.doc().lanes.iter().flat_map(|lane| &lane.blocks).map(|b| b.restart).collect();
    assert_eq!(restarts, [1, 1]);
}

#[test]
fn the_row_that_is_playing_in_a_fitted_pattern_is_found_from_its_own_rows() {
    let (mut studio, pattern) = three_beats();
    studio.run(Action::SetFit { pattern, fit: "3:4".into() });
    let fitted = pattern_of(&studio, pattern);
    // Twelve rows in four beats of the song: three rows to each beat of the song.
    assert_eq!((play_row(&fitted, 0), play_row(&fitted, 2 * BEATS), play_row(&fitted, 4 * BEATS)), (0, 6, 0));
    assert_eq!(noot_app::row_ticks(&fitted), BEATS / 3);

    // Played from the cursor, the pattern starts where that row is in the song.
    studio.run(Action::ShowTab(Tab::Pattern));
    studio.run(Action::SetSongMode(false));
    let cursor = noot_app::Cursor { row: 6, ..studio.app.view.cursor };
    studio.run(Action::SetCursor { cursor, select: false });
    studio.run(Action::PlayFromCursor);
    studio.sound(256);
    let beats = studio.app.position() as f64 / BEATS as f64;
    assert!((2.0..2.02).contains(&beats), "two beats into the song, and the 256 frames that were played: {beats}");
}

#[test]
fn the_block_of_a_long_file_is_not_fitted() {
    let mut studio = Studio::new();
    let player = studio.add_wired("noot.file");
    let take = studio.wav("take.wav", 0.5, 2 * RATE);
    studio.run(Action::LoadSample { module: player, slot: 0, path: take });
    studio.app.wait();
    studio.run(Action::AddBlockOn { module: player, start: 0 });
    let Selected::Block(id) = studio.app.view.selected else { panic!("no block was added: {}", studio.app.status) };
    let before = block(&studio, id);

    studio.run(Action::FitBlock { id, end: 8 * BEATS, done: true });
    assert_eq!(studio.app.status, "A long file plays at its own speed: its block cannot be fitted");
    assert_eq!(block(&studio, id), before);
    assert_eq!(pattern_of(&studio, before.pattern).fit, None);
}
