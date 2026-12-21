//! Putting the parts of several modules together into one part of their group.

use noot_core::{TICKS_PER_BEAT as BEAT, Tick};
use noot_doc::{Cell, Document, Edit, Follow, FollowMode, Id, Note, Pattern, Plays};

fn note(step: i32) -> Cell {
    Cell { note: Note::On(step), ..Cell::default() }
}

/// A kick and a bass in a group with nothing written yet. Gives (edit, kick, bass, group).
fn two_in_a_group() -> (Edit, Id, Id, Id) {
    let mut e = Edit::new(&Document::new("Test"));
    let kick = e.add_module("noot.drums", "Kick", vec![], 0, [0.0; 2]);
    let bass = e.add_module("noot.synth", "Bass", vec![], 0, [0.0; 2]);
    let group = e.add_group("Group", &[kick, bass]).unwrap();
    (e, kick, bass, group)
}

/// A pattern for a module with one track, with notes on these rows.
fn pattern(e: &mut Edit, module: Id, name: &str, (rows, per_beat): (u32, u32), notes: &[u32]) -> Id {
    let id = e.add_pattern(module, name, rows, per_beat, 1).unwrap();
    e.set_cells(id, 0, notes.iter().map(|row| (*row, note(60 + *row as i32))).collect()).unwrap();
    id
}

fn block(e: &mut Edit, pattern: Id, start: Tick, beats: Tick) -> Id {
    e.add_block(pattern, start * BEAT, beats * BEAT).unwrap()
}

/// The rows with a note on a track.
fn notes(pattern: &Pattern, track: usize) -> Vec<u32> {
    pattern.tracks[track].cells.keys().copied().collect()
}

/// The blocks of a part: the name of the pattern, and in beats the start, the length and how
/// far into the pattern the block begins.
fn song(doc: &Document, part: Id) -> Vec<(String, Tick, Tick, Tick)> {
    let blocks = doc.lanes.iter().filter(|lane| lane.module == part).flat_map(|lane| &lane.blocks);
    let name = |id: Id| doc.pattern(id).unwrap().name.clone();
    blocks.map(|b| (name(b.pattern), b.start / BEAT, b.length / BEAT, b.offset / BEAT)).collect()
}

#[test]
fn the_tracks_of_each_module_stand_side_by_side_and_are_played_by_that_module_alone() {
    let (mut e, kick, bass, group) = two_in_a_group();
    let beat = pattern(&mut e, kick, "Beat", (4, 4), &[0]);
    let line = pattern(&mut e, bass, "Line", (8, 4), &[0, 6]);
    e.set_looped(kick, Some(beat)).unwrap();
    e.set_looped(bass, Some(line)).unwrap();
    e.join_parts(&[kick, bass], group).unwrap();

    let doc = e.finish("").0;
    let [joined] = &doc.patterns[..] else { panic!("there is one pattern") };
    assert_eq!((joined.name.as_str(), joined.module, joined.rows), ("Beat + Line", group, 8));
    assert_eq!(notes(joined, 0), [0, 4], "the shorter one goes round until the longer one ends");
    assert_eq!(notes(joined, 1), [0, 6]);
    let players: Vec<Option<Id>> = joined.tracks.iter().map(|track| track.player).collect();
    assert_eq!(players, [Some(kick), Some(bass)]);
    assert_eq!(doc.looped(group), Some(joined.id));
    for module in [kick, bass] {
        assert_eq!(doc.module(module).unwrap().plays, Plays::Part(group));
    }
}

#[test]
fn the_song_is_cut_where_a_block_of_either_starts_or_ends() {
    let (mut e, kick, bass, group) = two_in_a_group();
    let beat = pattern(&mut e, kick, "Beat", (16, 4), &[0]);
    let (one, two) = (pattern(&mut e, bass, "One", (16, 4), &[0]), pattern(&mut e, bass, "Two", (32, 4), &[0]));
    block(&mut e, beat, 0, 24);
    block(&mut e, one, 4, 4);
    block(&mut e, two, 8, 12);
    e.join_parts(&[kick, bass], group).unwrap();

    let doc = e.finish("").0;
    let named = |name: &str, start, length, offset| (name.to_string(), start, length, offset);
    assert_eq!(
        song(&doc, group),
        [
            named("Beat", 0, 4, 0),
            named("Beat + One", 4, 4, 0),
            named("Beat + Two", 8, 12, 0),
            // The bass is silent here, and the beat goes on where it was.
            named("Beat", 20, 4, 0),
        ]
    );
    assert!(doc.lanes.iter().all(|lane| lane.module == group || lane.blocks.is_empty()));
}

#[test]
fn rows_of_different_lengths_are_made_to_fit_both() {
    let (mut e, kick, bass, group) = two_in_a_group();
    pattern(&mut e, kick, "Threes", (3, 3), &[0, 1, 2]);
    pattern(&mut e, bass, "Fours", (4, 4), &[0, 1]);
    e.join_parts(&[kick, bass], group).unwrap();
    let doc = e.finish("").0;
    let joined = &doc.patterns[0];
    assert_eq!((joined.rows, joined.rows_per_beat), (12, 12));
    assert_eq!((notes(joined, 0), notes(joined, 1)), (vec![0, 4, 8], vec![0, 3]));
}

#[test]
fn what_cannot_be_put_together_as_it_sounds_is_refused_with_the_reason() {
    type Change = fn(&mut Pattern);
    let follow = |p: &mut Pattern| p.follow = Follow { mode: FollowMode::Lock, ..Follow::default() };
    let cases: [(Change, &str); 4] = [
        (|p| p.swing = Some(10), "Beat and Line do not have the same swing"),
        (|p| p.fit = Some((3, 4)), "Beat and Line do not have the same fit to the beat"),
        (follow, "Beat and Line do not have the same way of following the chords"),
        (|p| p.rows = 1023, "Beat and Line: 16368 rows are needed to line up"),
    ];
    for (change, reason) in cases {
        let (mut e, kick, bass, group) = two_in_a_group();
        pattern(&mut e, kick, "Beat", (16, 4), &[0]);
        let line = pattern(&mut e, bass, "Line", (16, 4), &[0]);
        e.change_pattern(line, change).unwrap();
        assert_eq!(e.join_parts(&[kick, bass], group), Err(reason.into()));
    }
}

#[test]
fn a_track_played_by_one_module_is_played_by_all_when_its_pattern_goes_to_another_part() {
    let (mut e, kick, bass, group) = two_in_a_group();
    pattern(&mut e, kick, "Beat", (16, 4), &[0]);
    pattern(&mut e, bass, "Line", (16, 4), &[0]);
    e.join_parts(&[kick, bass], group).unwrap();
    let lead = e.add_module("noot.synth", "Lead", vec![], 0, [0.0; 2]);
    let joined = e.doc().patterns[0].id;
    let copy = e.copy_pattern_to(joined, lead, "Copy").unwrap();
    let players = |e: &Edit, id| e.doc().pattern(id).unwrap().tracks.iter().map(|t| t.player).collect::<Vec<_>>();
    assert_eq!(players(&e, copy), [None, None]);
    assert_eq!(players(&e, joined), [Some(kick), Some(bass)]);
}
