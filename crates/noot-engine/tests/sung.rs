//! Text slots: a module that sings is handed what the program read from its lines of words,
//! and is told which line each note sings.
// Tests are not real-time code.
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

mod common;

use common::*;
use noot_doc::{Cell, Effect, Id, Plays};
use noot_engine::LiveNote;
use noot_module_api::{sung::WORDS, table};

// In a debug build, any allocation inside `assert_no_alloc` aborts the test run.
#[cfg(debug_assertions)]
#[global_allocator]
static ALLOC: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

/// The frames in a row of the patterns here: 4 rows to the beat.
const ROW: usize = BEAT / 4;

/// A module with four text slots, and these lines in the first of them.
fn a_singer(lines: &[&str]) -> (Rig, Id) {
    let mut rig = Rig::new();
    let singer = rig.add(table::<Sings>());
    let text = lines.iter().map(|line| line.to_string()).collect();
    rig.edit(|e| e.change_module(singer, |m| m.text = text).unwrap());
    (rig, singer)
}

/// What the module says at a frame: the slot the note there sings, counted from 1, and how
/// many notes the line in that slot has.
fn said_at(sound: &[f32], frame: usize) -> (f32, f32) {
    (sound[2 * frame], sound[2 * frame + 1])
}

#[test]
fn a_module_with_text_slots_is_handed_its_lines_as_notes_to_sing() {
    // Three syllables in the first slot, one in the second, and nothing in the others.
    let (mut rig, singer) = a_singer(&["Hello world", "Ooh"]);
    rig.pattern(singer, 16, 4, &[(0, 0, note(60)), (1, 1, note(60)), (2, 2, note(60))]);
    rig.play();
    let sound = rig.stereo(4 * ROW);
    assert_eq!(said_at(&sound, 0), (1.0, 3.0));
    assert_eq!(said_at(&sound, ROW), (2.0, 1.0));
    assert_eq!(said_at(&sound, 2 * ROW), (3.0, 0.0));

    // The words are changed while it plays: the next time round there are four syllables.
    rig.edit(|e| e.change_module(singer, |m| m.text[0] = "Hello hello".into()).unwrap());
    rig.settle();
    let sound = rig.stereo(16 * ROW);
    let again = sound.chunks(2).position(|frame| frame[0] == 1.0).unwrap();
    assert_eq!(said_at(&sound, again), (1.0, 4.0));
}

#[test]
fn a_track_sings_the_slot_it_was_given_or_else_the_slot_of_its_own_number() {
    let (mut rig, singer) = a_singer(&[]);
    // The first track is given the third slot. The second is given none.
    rig.edit(|e| e.change_module(singer, |m| m.sings = vec![2]).unwrap());
    rig.pattern(singer, 16, 4, &[(0, 0, note(60)), (1, 1, note(60))]);
    rig.play();
    let sound = rig.stereo(2 * ROW);
    assert_eq!(said_at(&sound, 0).0, 3.0);
    assert_eq!(said_at(&sound, ROW).0, 2.0);
}

/// The effect that gives a track another slot, in a row with no note: `W03` is the third.
fn words(number: u8) -> Cell {
    Cell { effect: Some(Effect { command: WORDS, value: number }), ..Cell::default() }
}

#[test]
fn an_effect_gives_the_notes_of_its_track_another_slot_until_the_pattern_comes_round() {
    let (mut rig, singer) = a_singer(&[]);
    let on_a_note = Cell { effect: words(2).effect, ..note(60) };
    let first_track = [(0, 0, note(60)), (0, 1, words(3)), (0, 2, note(60)), (0, 3, note(60)), (0, 4, on_a_note)];
    let back_to_its_own = [(0, 5, words(0)), (0, 6, note(60))];
    let second_track = [(1, 7, note(60))];
    rig.pattern(singer, 8, 4, &[&first_track[..], &back_to_its_own, &second_track].concat());
    rig.play();
    let sound = rig.stereo(9 * ROW);
    let slots = [0, 2, 3, 4, 6, 7, 8].map(|row| said_at(&sound, row * ROW).0);
    assert_eq!(slots, [1.0, 3.0, 3.0, 2.0, 1.0, 2.0, 1.0], "the second track has its own slot, and so has row 8");
}

#[test]
fn the_effect_that_changes_the_slot_can_be_in_any_effect_column_of_its_row() {
    let (mut rig, singer) = a_singer(&[]);
    let another = Some(Effect { command: 'G', value: 0 });
    let in_the_third = Cell { effect: another, more: [None, words(4).effect, None], ..note(60) };
    rig.pattern(singer, 8, 4, &[(0, 0, note(60)), (0, 1, in_the_third), (0, 2, note(60))]);
    rig.play();
    let sound = rig.stereo(3 * ROW);
    assert_eq!([0, 1, 2].map(|row| said_at(&sound, row * ROW).0), [1.0, 4.0, 4.0]);
}

#[test]
fn a_pattern_that_is_played_from_a_later_row_sings_the_slot_it_would_have_got_to() {
    let (mut rig, singer) = a_singer(&[]);
    rig.pattern(singer, 8, 4, &[(0, 1, words(3)), (0, 4, note(60))]);
    rig.play();
    rig.controller.play(4 * noot_core::TICKS_PER_BEAT / 4);
    assert_eq!(said_at(&rig.stereo(ROW), 0).0, 3.0);
}

#[test]
fn an_effect_that_does_not_play_this_time_leaves_the_slot_as_it_was() {
    let (mut rig, singer) = a_singer(&[]);
    let never = Cell { chance: Some(0), ..words(4) };
    rig.pattern(singer, 8, 4, &[(0, 0, words(3)), (0, 1, never), (0, 2, note(60))]);
    rig.play();
    assert_eq!(said_at(&rig.stereo(3 * ROW), 2 * ROW).0, 3.0);
}

#[test]
fn a_module_that_plays_the_part_of_another_sings_the_slot_the_pattern_says() {
    let (mut rig, first) = a_singer(&[]);
    let second = rig.add(table::<Sings>());
    rig.edit(|e| e.change_module(second, |m| m.sings = vec![1]).unwrap());
    rig.edit(|e| e.set_plays(second, Plays::Part(first)).unwrap());
    rig.pattern(first, 8, 4, &[(0, 0, note(60)), (0, 1, words(4)), (0, 2, note(60))]);
    rig.play();
    let sound = rig.stereo(3 * ROW);
    assert_eq!(said_at(&sound, 0).0, 1.0 + 2.0, "each its own slot, added up");
    assert_eq!(said_at(&sound, 2 * ROW).0, 4.0 + 4.0, "both the fourth");
}

#[test]
fn a_track_with_no_slot_of_its_number_sings_the_last_slot() {
    let (mut rig, singer) = a_singer(&[]);
    rig.pattern(singer, 16, 4, &[(5, 0, note(60))]);
    rig.play();
    assert_eq!(said_at(&rig.stereo(ROW), 0).0, 4.0);
}

#[test]
fn a_note_played_by_hand_sings_the_slot_it_is_played_with() {
    let (mut rig, singer) = a_singer(&["", "", "", "Ooh"]);
    rig.sync().unwrap();
    rig.run(1024);
    let key_down =
        LiveNote { module: singer, on: true, key: 5, step: 69, velocity: 1.0, at: None, slot: 3, effect: None };
    rig.notes.push(key_down).ok().unwrap();
    assert_eq!(said_at(&rig.stereo(256), 0), (4.0, 1.0));
}

#[test]
fn a_word_that_was_put_right_is_read_as_it_was_put() {
    let (mut rig, singer) = a_singer(&["Hello"]);
    rig.pattern(singer, 16, 4, &[(0, 0, note(60))]);
    rig.play();
    assert_eq!(said_at(&rig.stereo(ROW), 0), (1.0, 2.0), "hel-lo");

    // Drawn out to three syllables, for every module of the project that sings.
    rig.edit(|e| e.set_said([("hello".to_string(), "h e - l oh - oh".to_string())].into()).unwrap());
    rig.settle();
    let sound = rig.stereo(16 * ROW);
    let again = sound.chunks(2).position(|frame| frame[0] == 1.0).unwrap();
    assert_eq!(said_at(&sound, again), (1.0, 3.0));
}

/// The frames at which the left side is 1: where `Tops` was told a pattern was at its top.
fn tops(sound: &[f32]) -> Vec<usize> {
    sound.chunks(2).enumerate().filter(|(_, frame)| frame[0] == 1.0).map(|(at, _)| at).collect()
}

#[test]
fn a_note_is_told_whether_its_slot_is_sung_one_syllable_for_each_note() {
    let mut rig = Rig::new();
    let singer = rig.add(table::<Tops>());
    // The second slot is sung a syllable for each note. The first is sung as a line.
    rig.edit(|e| e.change_module(singer, |m| m.by_note = vec![1]).unwrap());
    rig.pattern(singer, 16, 4, &[(0, 0, note(60)), (1, 1, note(60))]);
    rig.play();
    let sound = rig.stereo(2 * ROW);
    assert_eq!((sound[1], sound[2 * ROW + 1]), (1.0, 2.0));

    // And so is a note that is played by hand with that slot.
    let key_down =
        LiveNote { module: singer, on: true, key: 5, step: 69, velocity: 1.0, at: None, slot: 1, effect: None };
    rig.notes.push(key_down).ok().unwrap();
    assert_eq!(rig.stereo(256)[1], 2.0);
}

#[test]
fn a_module_that_sings_is_told_each_time_a_pattern_of_its_own_is_at_its_top() {
    let mut rig = Rig::new();
    let singer = rig.add(table::<Tops>());
    // A pattern of four rows, with its one note in the second row.
    rig.pattern(singer, 4, 4, &[(0, 1, note(60))]);
    rig.play();
    assert_eq!(tops(&rig.stereo(9 * ROW)), [0, 4 * ROW, 8 * ROW]);
}

#[test]
fn a_module_that_sings_the_part_of_another_is_told_when_the_pattern_is_at_its_top_too() {
    let mut rig = Rig::new();
    let first = rig.add(table::<Heard>());
    let singer = rig.add(table::<Tops>());
    rig.edit(|e| e.set_plays(singer, Plays::Part(first)).unwrap());
    rig.pattern(first, 4, 4, &[]);
    rig.play();
    assert_eq!(tops(&rig.stereo(9 * ROW)), [0, 4 * ROW, 8 * ROW]);
}

#[test]
fn a_block_of_the_song_tells_its_module_when_its_pattern_starts_and_each_time_it_goes_round() {
    let mut rig = Rig::new();
    let singer = rig.add(table::<Tops>());
    let pattern = rig.pattern(singer, 4, 4, &[(0, 0, note(60))]);
    // The block starts a beat into the song and plays its pattern twice.
    rig.block(pattern, 1, 2);
    rig.play_song();
    assert_eq!(tops(&rig.stereo(16 * ROW)), [4 * ROW, 8 * ROW]);
}

#[test]
fn a_module_with_no_text_slots_is_told_no_slot() {
    // `Heard` adds up the step of each note on, and would count a slot as nothing: this
    // checks only that a plain module still gets its notes as before.
    let mut rig = Rig::new();
    let heard = rig.add(table::<Heard>());
    rig.pattern(heard, 16, 4, &[(0, 0, note(60))]);
    rig.play();
    assert_eq!(rig.run(ROW)[0], 60.0);
}
