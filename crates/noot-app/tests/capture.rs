//! Capture: what was just played on the keys becomes a pattern, though nothing was recording.

mod common;

use common::*;
use noot_app::Action;
use noot_core::TICKS_PER_BEAT;
use noot_doc::{FollowMode, Id, Note, Pattern};

/// The notes of the first octave of the keys, from C-4.
const C: u32 = 0;
const D: u32 = 2;
const E: u32 = 4;
/// How long before a key goes down the sound it is played to was made: a block and a half.
const LATE: usize = 384;

/// Plays keys one after the other: each with how long it is held and how long until the
/// next, in frames.
fn play(studio: &mut Studio, keys: &[(u32, usize, usize)]) {
    for (key, held, then) in keys {
        studio.live.key(*key, true);
        studio.sound(*held);
        studio.live.key(*key, false);
        studio.sound(*then);
    }
    studio.sound(256);
    studio.app.tick();
}

/// What the captured pattern in the editor holds: (track, row, note).
fn notes(pattern: &Pattern) -> Vec<(usize, u32, Note)> {
    let tracks = pattern.tracks.iter().enumerate();
    tracks.flat_map(|(n, track)| track.cells.iter().map(move |(row, cell)| (n, *row, cell.note))).collect()
}

fn captured(studio: &Studio) -> &Pattern {
    studio.app.pattern().expect("a pattern is in the editor")
}

fn with_a_sine() -> (Studio, Id) {
    let mut studio = Studio::new();
    let sine = studio.add_wired("noot.sine");
    studio.settle();
    (studio, sine)
}

#[test]
fn what_was_played_with_nothing_going_on_becomes_a_pattern_of_whole_bars() {
    let (mut studio, sine) = with_a_sine();
    // Not on any beat of the program: the first note is where the first bar starts.
    studio.sound(12_345);
    play(&mut studio, &[(C, BEAT / 2, BEAT / 2), (D, BEAT / 2, BEAT / 2), (E, 2 * BEAT, 0)]);
    studio.keys(&["Ctrl+Shift+F10"]);
    assert_eq!(studio.app.status, "Captured 1 bar of Sine: 3 notes");
    let pattern = captured(&studio);
    assert_eq!((pattern.module, pattern.rows, pattern.rows_per_beat), (sine, 16, 4));
    let note = |key: u32| Note::On(60 + key as i32);
    let off = Note::Off;
    // The last note is held to the end of the bar.
    let wanted = [(0, 0, note(C)), (0, 2, off), (0, 4, note(D)), (0, 6, off), (0, 8, note(E)), (0, 15, off)];
    assert_eq!(notes(pattern), wanted);
    assert_eq!(studio.app.doc().looped(sine), Some(pattern.id), "it is what the module plays in pattern mode");
    studio.run(Action::Undo);
    assert!(studio.app.doc().patterns.is_empty(), "one step");
    // It is still remembered.
    studio.run(Action::Capture);
    assert_eq!(studio.app.doc().patterns.len(), 1);
}

#[test]
fn a_chord_goes_across_the_tracks() {
    let (mut studio, _) = with_a_sine();
    [C, E].iter().for_each(|key| studio.live.key(*key, true));
    studio.sound(BEAT);
    [C, E].iter().for_each(|key| studio.live.key(*key, false));
    studio.sound(256);
    studio.run(Action::Capture);
    let on = |note: &(usize, u32, Note)| matches!(note.2, Note::On(_));
    let notes: Vec<_> = notes(captured(&studio)).into_iter().filter(on).collect();
    assert_eq!(notes, [(0, 0, Note::On(60)), (1, 0, Note::On(64))]);
}

#[test]
fn a_long_pause_is_where_it_starts_and_what_goes_round_is_kept_once() {
    let (mut studio, _) = with_a_sine();
    play(&mut studio, &[(E, BEAT, 12 * BEAT)]);
    // A bar of three notes, three times.
    let bar = [(C, BEAT / 2, BEAT / 2), (D, BEAT / 2, BEAT / 2), (C, BEAT / 2, 3 * BEAT / 2 - 256)];
    (0..3).for_each(|_| play(&mut studio, &bar));
    studio.run(Action::Capture);
    assert_eq!(studio.app.status, "Captured 1 bar of Sine: 3 notes");
}

#[test]
fn what_was_played_to_the_patterns_keeps_its_place_in_the_bar() {
    let (mut studio, sine) = with_a_sine();
    studio.run(Action::AddPattern(sine));
    studio.run(Action::SetRows(16));
    studio.settle();
    studio.run(Action::Play);
    // On the second beat of the third time round.
    studio.sound(9 * BEAT + LATE);
    play(&mut studio, &[(E, BEAT, 0)]);
    studio.run(Action::Capture);
    assert_eq!(captured(&studio).rows, 16);
    assert_eq!(notes(captured(&studio)), [(0, 4, Note::On(64)), (0, 8, Note::Off)]);
}

#[test]
fn what_was_played_with_the_song_keeps_its_place_in_the_bar_and_its_chord() {
    let (mut studio, sine) = with_a_sine();
    studio.run(Action::AddPattern(sine));
    studio.run(Action::SetRows(16));
    let bar = 4 * TICKS_PER_BEAT;
    let [reference, under] = ["Am", "F"].map(|name| name.parse().unwrap());
    studio.run(Action::AddChord { chord: reference, start: 0, length: bar });
    studio.run(Action::AddChord { chord: under, start: bar, length: 3 * bar });
    studio.run(Action::SetFollow(FollowMode::Smart));
    let first = studio.app.view.pattern.unwrap();
    studio.run(Action::AddBlock { pattern: first, start: 0 });
    let block = studio.app.doc().lanes[0].blocks[0].id;
    studio.run(Action::ResizeBlock { id: block, length: 4 * bar, done: true });
    studio.run(Action::SetSongMode(true));
    studio.settle();
    studio.run(Action::Play);
    // On the third beat of the second bar.
    studio.sound(6 * BEAT + LATE);
    play(&mut studio, &[(C, BEAT / 2, 0)]);
    studio.run(Action::Capture);
    let pattern = captured(&studio);
    assert_eq!(pattern.rows, 16);
    assert_eq!(notes(pattern), [(0, 8, Note::On(60)), (0, 10, Note::Off)]);
    assert_eq!(pattern.follow.mode, FollowMode::Smart);
    assert_eq!(pattern.follow.reference.map(|(chord, _)| chord), Some(under));
}

#[test]
fn in_the_launcher_it_goes_into_a_slot_and_starts_on_the_next_bar() {
    let (mut studio, sine) = with_a_sine();
    studio.run(Action::AddPattern(sine));
    studio.run(Action::AddScene);
    studio.run(Action::ShowLauncher(true));
    studio.settle();
    let first = studio.app.doc().launcher.scenes[0].id;
    studio.run(Action::Launch { scene: first, part: sine });
    studio.sound(BEAT + LATE);
    play(&mut studio, &[(D, BEAT / 2, 0)]);
    studio.run(Action::Capture);
    assert_eq!(studio.app.status, "Captured 1 bar of Sine: 1 note, in Scene 2", "the first has no room");
    let scene = studio.app.doc().launcher.scenes[1].clone();
    assert_eq!(scene.slots[&sine].pattern, captured(&studio).id);
    studio.settle();
    studio.sound(4 * BEAT);
    studio.app.tick();
    assert_eq!(studio.app.lane_now(sine).plays.unwrap().scene, scene.id);
}

#[test]
fn it_works_with_the_lock_on_and_says_so_when_nothing_was_played() {
    let (mut studio, _) = with_a_sine();
    studio.run(Action::Capture);
    assert!(studio.app.status.starts_with("Nothing has been played yet"), "{}", studio.app.status);
    studio.run(Action::ToggleLock);
    play(&mut studio, &[(C, BEAT / 2, 0)]);
    studio.run(Action::Capture);
    assert_eq!(studio.app.doc().patterns.len(), 1);
    assert!(studio.app.locked());
}
