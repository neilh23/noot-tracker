//! Patterns that follow the chords of the song.
// Tests are not real-time code.
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

mod common;

use common::*;
use noot_core::TICKS_PER_BEAT as BEATS;
use noot_doc::{Cell, Follow, FollowMode, Id, OwnMapping};
use noot_module_api::table;

// In a debug build, any allocation inside `assert_no_alloc` aborts the test run.
#[cfg(debug_assertions)]
#[global_allocator]
static ALLOC: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

const NAMES: [&str; 12] = ["C-", "C#", "D-", "D#", "E-", "F-", "F#", "G-", "G#", "A-", "A#", "B-"];
const BAR: i64 = 4 * BEATS;

/// A note as a tracker writes it: "C-4" is middle C, step 60.
fn step(name: &str) -> i32 {
    let note = NAMES.iter().position(|known| *known == &name[..2]).unwrap() as i32;
    note + 12 * (name[2..].parse::<i32>().unwrap() + 1)
}

/// The notes that a module was played, as a tracker writes them, for each bar of four beats.
fn heard(sound: &[f32]) -> Vec<String> {
    let name = |level: &f32| {
        let step = level.round() as i32;
        format!("{}{}", NAMES[step.rem_euclid(12) as usize], step.div_euclid(12) - 1)
    };
    let bars = sound.chunks(4 * BEAT);
    bars.map(|bar| bar.iter().filter(|level| **level != 0.0).map(name).collect::<Vec<_>>().join(" ")).collect()
}

/// A song in A minor with a bar of each of these chords, and a module that says which notes
/// it is played. Its pattern is a bar long, with these notes a beat each, and is played for
/// as long as the chords last. It was written against A minor, and follows the chords in
/// this way.
fn following(mode: FollowMode, notes: &str, chords: &[&str]) -> (Rig, Id) {
    let mut rig = Rig::new();
    let module = rig.add(table::<Heard>());
    let steps: Vec<i32> = notes.split(' ').map(step).collect();
    let pattern = rig.rows(module, 1, &steps);
    rig.block(pattern, 0, 4 * chords.len() as i64);
    rig.edit(|e| {
        e.set_key(Some("A minor".parse().unwrap()), false).unwrap();
        for (bar, chord) in chords.iter().enumerate() {
            e.add_chord(bar as i64 * BAR, BAR, chord.parse().unwrap()).unwrap();
        }
        let reference = Some(("Am".parse().unwrap(), "A minor".parse().unwrap()));
        e.change_pattern(pattern, |p| p.follow = Follow { mode, reference, ..Follow::default() }).unwrap();
    });
    (rig, pattern)
}

/// The top line of the pad of the mockups: the fifth of A minor, a passing note, the third
/// and the root.
const TOP_LINE: &str = "E-5 D-5 C-5 A-4";

#[test]
fn a_part_written_against_a_minor_plays_right_under_f_c_and_g() {
    let (mut rig, _) = following(FollowMode::Smart, TOP_LINE, &["Am", "F", "C", "G"]);
    rig.play_song();
    let bars = heard(&rig.run(16 * BEAT));
    assert_eq!(bars, [TOP_LINE, "C-5 B-4 A-4 F-4", "G-5 F-5 E-5 C-5", "D-5 C-5 B-4 G-4"]);
}

#[test]
fn shift_moves_every_note_as_far_as_the_root_of_the_chord_moved() {
    let (mut rig, _) = following(FollowMode::Shift, TOP_LINE, &["Am", "F", "C", "G"]);
    rig.play_song();
    let bars = heard(&rig.run(16 * BEAT));
    // Four semitones down to F, three up to C, two down to G.
    assert_eq!(bars, [TOP_LINE, "C-5 A#4 G#4 F-4", "G-5 F-5 D#5 C-5", "D-5 C-5 A#4 G-4"]);
}

#[test]
fn a_pattern_that_is_off_or_only_locked_never_changes_pitch() {
    for mode in [FollowMode::Off, FollowMode::Lock] {
        let (mut rig, _) = following(mode, TOP_LINE, &["Am", "F"]);
        rig.play_song();
        assert_eq!(heard(&rig.run(8 * BEAT)), [TOP_LINE, TOP_LINE], "{mode:?}");
    }
}

#[test]
fn a_pattern_with_no_reference_chord_plays_as_written() {
    let (mut rig, pattern) = following(FollowMode::Smart, TOP_LINE, &["Am", "F"]);
    rig.edit(|e| e.change_pattern(pattern, |p| p.follow.reference = None).unwrap());
    rig.play_song();
    assert_eq!(heard(&rig.run(8 * BEAT)), [TOP_LINE, TOP_LINE]);
}

#[test]
fn where_the_song_has_no_chord_the_pattern_plays_as_written() {
    let (mut rig, _) = following(FollowMode::Smart, TOP_LINE, &["F"]);
    // The chord is moved on a bar, and the block made two bars long.
    rig.edit(|e| {
        let (chord, block) = (e.doc().chords[0].id, e.doc().lanes[0].blocks[0].id);
        e.change_chord(chord, |c| c.start = BAR).unwrap();
        e.change_block(block, |b| b.length = 2 * BAR).unwrap();
    });
    rig.play_song();
    assert_eq!(heard(&rig.run(8 * BEAT)), [TOP_LINE, "C-5 B-4 A-4 F-4"]);
}

#[test]
fn each_note_has_the_chord_it_starts_under() {
    let (mut rig, _) = following(FollowMode::Smart, TOP_LINE, &["Am"]);
    // Half a bar of A minor and then half a bar of F, under one pass of the pattern.
    rig.edit(|e| {
        let chord = e.doc().chords[0].id;
        e.change_chord(chord, |c| c.length = BAR / 2).unwrap();
        e.add_chord(BAR / 2, BAR / 2, "F".parse().unwrap()).unwrap();
    });
    rig.play_song();
    assert_eq!(heard(&rig.run(4 * BEAT)), ["E-5 D-5 A-4 F-4"]);
}

#[test]
fn each_note_has_the_key_in_force_where_it_starts() {
    // A passing note one note of the key above the fifth of A minor: F, and in A Dorian F#.
    let (mut rig, _) = following(FollowMode::Smart, "E-4 F-4 E-4 A-4", &["Am", "Am"]);
    rig.edit(|e| e.add_key_change(BAR, "A Dorian".parse().unwrap(), false).unwrap());
    rig.play_song();
    assert_eq!(heard(&rig.run(8 * BEAT)), ["E-4 F-4 E-4 A-4", "E-4 F#4 E-4 A-4"]);
}

#[test]
fn a_pinned_note_is_never_changed_and_a_mapping_of_the_users_own_comes_first() {
    let (mut rig, pattern) = following(FollowMode::Smart, TOP_LINE, &["Am", "G"]);
    rig.edit(|e| {
        // The last note, the A, is pinned. Under G, an E plays as F.
        e.set_cells(pattern, 0, vec![(3, Cell { pin: true, ..note(step("A-4")) })]).unwrap();
        let own = OwnMapping { under: "G".parse().unwrap(), from: 4, to: 5 };
        e.change_pattern(pattern, |p| p.follow.own.push(own)).unwrap();
    });
    rig.play_song();
    assert_eq!(heard(&rig.run(8 * BEAT)), [TOP_LINE, "F-5 C-5 B-4 A-4"]);
}

#[test]
fn a_pattern_played_on_its_own_is_under_no_chord() {
    let (mut rig, _) = following(FollowMode::Smart, TOP_LINE, &["F", "C"]);
    rig.play();
    assert_eq!(heard(&rig.run(8 * BEAT)), [TOP_LINE, TOP_LINE]);
}

#[test]
fn a_chord_that_is_changed_is_heard_the_next_time_round() {
    let (mut rig, _) = following(FollowMode::Smart, TOP_LINE, &["Am", "F"]);
    rig.play_song();
    assert_eq!(heard(&rig.run(8 * BEAT))[1], "C-5 B-4 A-4 F-4");

    rig.edit(|e| {
        let chord = e.doc().chords[1].id;
        e.change_chord(chord, |c| c.chord = "G".parse().unwrap()).unwrap();
        e.add_chord(2 * BAR, BAR, "C".parse().unwrap()).unwrap();
    });
    rig.settle();
    rig.controller.play_song(0);
    assert_eq!(heard(&rig.run(8 * BEAT))[1], "D-5 C-5 B-4 G-4");
}
