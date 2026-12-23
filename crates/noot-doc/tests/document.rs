use noot_core::TICKS_PER_BEAT as BEAT;
use noot_doc::{
    Bar, BlockDisplay, Cell, ChangeTo, Condition, ControllerKind, Corners, Curve, Document, Edit, Effect, Follow,
    FollowMode, GROUP_OUT, Gate, History, HistoryStep, Id, Line, LinkKind, MidiLink, MidiTarget, Note, Op, OwnMapping,
    ParamColumn, ParamRef, Plays, Position, Way, over,
};
use noot_music::{Chord, Key};
use std::sync::Arc;

/// A synth wired to an output, with one pattern. Returns (document, synth, output, link, pattern).
fn small_project() -> (Document, Id, Id, Id, Id) {
    let mut edit = Edit::new(&Document::new("Test"));
    let synth = edit.add_module("noot.synth", "Bass", vec![0.5, 0.2], 0, [0.0, 0.0]);
    let out = edit.add_module("noot.out", "Out", vec![0.0], 0, [300.0, 0.0]);
    let link = edit.add_link(LinkKind::Audio, (synth, 0), (out, 0)).unwrap();
    let pattern = edit.add_pattern(synth, "Verse", 64, 4, 2).unwrap();
    (edit.finish("Set up").0, synth, out, link, pattern)
}

fn note(step: i32) -> Cell {
    Cell { note: Note::On(step), ..Cell::default() }
}

/// Makes one edit and records it, as a command does.
fn edit(doc: &Document, history: &mut History, label: &str, change: impl FnOnce(&mut Edit)) -> Document {
    let mut edit = Edit::new(doc);
    change(&mut edit);
    let (doc, step) = edit.finish(label);
    history.record(step, false);
    doc
}

#[test]
fn an_edit_makes_a_new_document_and_leaves_the_old_one_alone() {
    let (before, synth, ..) = small_project();
    let mut edit = Edit::new(&before);
    edit.change_module(synth, |m| m.name = "Lead".into()).unwrap();
    let (after, _) = edit.finish("Rename");

    assert_eq!(before.module(synth).unwrap().name, "Bass");
    assert_eq!(after.module(synth).unwrap().name, "Lead");
}

#[test]
fn what_an_edit_did_not_touch_is_shared_not_copied() {
    let (before, synth, out, _, pattern) = small_project();
    let mut edit = Edit::new(&before);
    edit.change_module(synth, |m| m.params[0] = 0.9).unwrap();
    let (after, _) = edit.finish("Turn a knob");

    assert!(Arc::ptr_eq(before.module(out).unwrap(), after.module(out).unwrap()));
    assert!(Arc::ptr_eq(before.pattern(pattern).unwrap(), after.pattern(pattern).unwrap()));
    assert!(!Arc::ptr_eq(before.module(synth).unwrap(), after.module(synth).unwrap()));
}

#[test]
fn writing_in_one_track_leaves_the_other_tracks_shared() {
    let (before, .., pattern) = small_project();
    let mut edit = Edit::new(&before);
    edit.set_cells(pattern, 0, vec![(4, note(60))]).unwrap();
    let (after, _) = edit.finish("Note");

    let (old, new) = (before.pattern(pattern).unwrap(), after.pattern(pattern).unwrap());
    assert_eq!(new.tracks[0].cells[&4], note(60));
    assert!(Arc::ptr_eq(&old.tracks[1], &new.tracks[1]));
}

#[test]
fn only_rows_that_hold_something_are_stored() {
    let (doc, .., pattern) = small_project();
    let mut edit = Edit::new(&doc);
    edit.set_cells(pattern, 0, vec![(0, note(60)), (8, note(64))]).unwrap();
    edit.set_cells(pattern, 0, vec![(0, Cell::default())]).unwrap();
    let (doc, _) = edit.finish("Write and clear");

    let rows: Vec<u32> = doc.pattern(pattern).unwrap().tracks[0].cells.keys().copied().collect();
    assert_eq!(rows, [8]);
}

#[test]
fn removing_a_module_takes_its_links_and_patterns_with_it() {
    let (doc, synth, out, ..) = small_project();
    let mut edit = Edit::new(&doc);
    edit.remove_module(synth).unwrap();
    let (doc, _) = edit.finish("Delete module");

    assert_eq!(doc.modules.iter().map(|m| m.id).collect::<Vec<_>>(), [out]);
    assert!(doc.links.is_empty());
    assert!(doc.patterns.is_empty());
}

#[test]
fn removing_a_pattern_stops_its_module_playing_it() {
    let (doc, synth, .., pattern) = small_project();
    let mut edit = Edit::new(&doc);
    edit.change_module(synth, |m| m.pattern = Some(pattern)).unwrap();
    edit.remove_pattern(pattern).unwrap();
    let (doc, _) = edit.finish("Delete pattern");

    assert_eq!(doc.module(synth).unwrap().pattern, None);
}

#[test]
fn a_second_link_between_the_same_two_ports_is_refused() {
    let (doc, synth, out, ..) = small_project();
    let mut edit = Edit::new(&doc);
    assert_eq!(edit.add_link(LinkKind::Audio, (synth, 0), (out, 0)), Err("these two are already linked".into()));
    assert_eq!(edit.add_link(LinkKind::Audio, (synth, 0), (999, 0)), Err("there is no module 999".into()));
}

#[test]
fn undo_takes_back_a_whole_edit_and_redo_brings_it_back() {
    let (start, synth, ..) = small_project();
    let mut history = History::default();
    let deleted = edit(&start, &mut history, "Delete module", |e| e.remove_module(synth).unwrap());
    assert_ne!(deleted, start);

    let undone = history.undo(&deleted).unwrap();
    assert_eq!(undone, start, "the module, its link and its pattern are all back, in their old places");

    let redone = history.redo(&undone).unwrap();
    assert_eq!(redone, deleted);
    assert_eq!(history.redo(&redone), None, "nothing more to redo");
}

#[test]
fn a_new_edit_after_an_undo_forgets_what_was_undone() {
    let (start, synth, ..) = small_project();
    let mut history = History::default();
    let renamed = edit(&start, &mut history, "Rename", |e| e.change_module(synth, |m| m.name = "Lead".into()).unwrap());
    let undone = history.undo(&renamed).unwrap();
    let moved = edit(&undone, &mut history, "Move", |e| e.change_module(synth, |m| m.pos = [50.0, 50.0]).unwrap());

    assert_eq!(history.redo(&moved), None);
    assert_eq!(history.done.iter().map(|s| s.label.as_str()).collect::<Vec<_>>(), ["Move"]);
}

#[test]
fn the_steps_of_one_drag_are_undone_together() {
    let (start, synth, ..) = small_project();
    let mut history = History::default();
    let mut doc = start.clone();
    for value in [0.6, 0.7, 0.8] {
        let mut edit = Edit::new(&doc);
        edit.change_module(synth, |m| m.params[0] = value).unwrap();
        let (next, step) = edit.finish("Turn a knob");
        history.record(step, true);
        doc = next;
    }
    assert_eq!(history.done.len(), 1);
    assert_eq!(history.undo(&doc).unwrap(), start);
}

#[test]
fn a_whole_document_can_be_put_in_place_of_another_as_one_step_that_undoes() {
    let (start, synth, ..) = small_project();
    let mut history = History::default();
    let renamed = edit(&start, &mut history, "Rename", |e| e.change_module(synth, |m| m.name = "Lead".into()).unwrap());
    let back = edit(&renamed, &mut history, "Go back", |e| e.apply(Op::SetDocument(Box::new(start.clone()))).unwrap());
    assert_eq!(back, start);
    assert_eq!(history.done.len(), 2, "going back is a step like any other: nothing before it is lost");

    let undone = history.undo(&back).unwrap();
    assert_eq!(undone, renamed);
    assert_eq!(history.redo(&undone).unwrap(), start);
}

#[test]
fn a_step_that_is_added_to_takes_the_time_of_its_last_part() {
    let (start, synth, ..) = small_project();
    let mut history = History::default();
    let mut doc = start;
    for (value, at) in [(0.6, 100), (0.7, 101)] {
        let mut edit = Edit::new(&doc);
        edit.change_module(synth, |m| m.params[0] = value).unwrap();
        let (next, step) = edit.finish("Turn a knob");
        history.record(HistoryStep { at, ..step }, true);
        doc = next;
    }
    assert_eq!((history.done.len(), history.done[0].at), (1, 101));
}

#[test]
fn an_id_is_never_used_twice_even_after_undo() {
    let (start, ..) = small_project();
    let mut history = History::default();
    let mut first = 0;
    let added = edit(&start, &mut history, "Add", |e| first = e.add_module("noot.sine", "A", vec![], 0, [0.0, 0.0]));
    let undone = history.undo(&added).unwrap();
    let mut second = 0;
    edit(&undone, &mut history, "Add", |e| second = e.add_module("noot.sine", "B", vec![], 0, [0.0, 0.0]));

    assert_ne!(first, second);
}

#[test]
fn a_document_reads_back_from_json_as_it_was_written() {
    let (doc, .., pattern) = small_project();
    let mut edit = Edit::new(&doc);
    let effect = Some(Effect { command: 'D', value: 128 });
    let delayed = Cell { note: Note::On(60), volume: Some(100), effect, ..Cell::default() };
    edit.set_cells(pattern, 0, vec![(0, delayed), (4, Cell { note: Note::Off, ..Cell::default() })]).unwrap();
    let (doc, _) = edit.finish("Notes");

    let json = serde_json::to_string(&doc).unwrap();
    assert_eq!(serde_json::from_str::<Document>(&json).unwrap(), doc);
    assert!(json.contains(r#""4":{"note":"Off"}"#), "an empty column takes no room: {json}");
}

/// A small repeatable source of numbers, so the test below makes the same edits every time.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 33) % sides
    }
}

#[test]
fn any_run_of_edits_can_be_undone_step_by_step_back_to_the_start() {
    let (start, ..) = small_project();
    let mut dice = Dice(7);
    let mut history = History::default();
    let mut seen = vec![start.clone()];
    let mut doc = start;
    for _ in 0..300 {
        doc = edit(&doc, &mut history, "Edit", |e| {
            let pick = |e: &Edit, dice: &mut Dice| e.doc().modules[dice.roll(e.doc().modules.len() as u64) as usize].id;
            match dice.roll(9) {
                0 => drop(e.add_module("noot.synth", "New", vec![0.0; 3], 1, [0.0, 0.0])),
                1 if e.doc().modules.len() > 1 => e.remove_module(pick(e, &mut dice)).unwrap(),
                2 => drop(e.add_link(LinkKind::Audio, (pick(e, &mut dice), 0), (pick(e, &mut dice), 0))),
                3 => drop(e.add_pattern(pick(e, &mut dice), "Pattern", 16, 4, 2).unwrap()),
                4 if !e.doc().patterns.is_empty() => {
                    let pattern = e.doc().patterns[dice.roll(e.doc().patterns.len() as u64) as usize].id;
                    let cell = if dice.roll(3) == 0 { Cell::default() } else { note(dice.roll(96) as i32) };
                    e.set_cells(pattern, dice.roll(2) as usize, vec![(dice.roll(16) as u32, cell)]).unwrap();
                }
                5 if !e.doc().patterns.is_empty() => {
                    // Refused when it lands on a block that is already there.
                    let pattern = e.doc().patterns[dice.roll(e.doc().patterns.len() as u64) as usize].id;
                    drop(e.add_block(pattern, dice.roll(32) as i64 * BEAT, (1 + dice.roll(8)) as i64 * BEAT));
                }
                6 if e.doc().song_end() > 0 => {
                    let blocks: Vec<Id> = e.doc().lanes.iter().flat_map(|l| &l.blocks).map(|b| b.id).collect();
                    e.remove_block(blocks[dice.roll(blocks.len() as u64) as usize]).unwrap();
                }
                7 => match dice.roll(6) {
                    0 => drop(e.add_marker(dice.roll(32) as i64 * BEAT, "Verse")),
                    1 => drop(e.add_change(dice.roll(32) as i64 * BEAT, ChangeTo::Tempo(60.0 + dice.roll(120) as f64))),
                    2 => drop(e.add_change(dice.roll(8) as i64 * 4 * BEAT, ChangeTo::Signature(3, 4))),
                    3 => drop(e.insert_time(dice.roll(32) as i64 * BEAT, (1 + dice.roll(4)) as i64 * BEAT)),
                    4 => drop(e.remove_time(dice.roll(16) as i64 * BEAT, (16 + dice.roll(16)) as i64 * BEAT)),
                    _ => drop(e.copy_time(0, (1 + dice.roll(8)) as i64 * BEAT, dice.roll(32) as i64 * BEAT)),
                },
                _ => e.set_project("Test", 60.0 + dice.roll(120) as f64),
            }
        });
        // An edit that changed nothing (a refused link) leaves no step behind.
        if history.done.len() == seen.len() {
            seen.push(doc.clone());
        }
    }
    let same =
        |a: &Document, b: &Document| Document { next_id: 0, ..a.clone() } == Document { next_id: 0, ..b.clone() };
    while let Some(earlier) = history.undo(&doc) {
        doc = earlier;
        assert!(same(&doc, &seen[history.done.len()]), "after undoing down to step {}", history.done.len());
    }
    assert_eq!(history.done.len(), 0);
}

#[test]
fn a_pattern_lasts_its_rows_at_its_rows_to_the_beat() {
    let (doc, _, _, _, pattern) = small_project();
    assert_eq!(doc.pattern(pattern).unwrap().length(), 16 * BEAT, "64 rows at 4 to the beat");
    let mut edit = Edit::new(&doc);
    edit.change_pattern(pattern, |p| (p.rows, p.rows_per_beat) = (9, 3)).unwrap();
    assert_eq!(edit.doc().pattern(pattern).unwrap().length(), 3 * BEAT);
}

#[test]
fn a_block_goes_on_the_lane_of_its_patterns_module_and_the_first_one_makes_the_lane() {
    let (doc, synth, _, _, pattern) = small_project();
    assert!(doc.lanes.is_empty() && doc.song_end() == 0);

    let mut edit = Edit::new(&doc);
    let later = edit.add_block(pattern, 16 * BEAT, 16 * BEAT).unwrap();
    let first = edit.add_block(pattern, 0, 16 * BEAT).unwrap();
    let doc = edit.finish("Add blocks").0;

    assert_eq!(doc.lanes.len(), 1, "one lane for the synth, however many blocks");
    assert_eq!(doc.lanes[0].module, synth);
    let order: Vec<Id> = doc.lanes[0].blocks.iter().map(|b| b.id).collect();
    assert_eq!(order, [first, later], "kept in the order they play");
    assert_eq!(doc.song_end(), 32 * BEAT);
}

#[test]
fn two_blocks_on_one_lane_may_touch_but_not_overlap() {
    let (doc, _, _, _, pattern) = small_project();
    let mut edit = Edit::new(&doc);
    let first = edit.add_block(pattern, 0, 4 * BEAT).unwrap();
    edit.add_block(pattern, 4 * BEAT, 4 * BEAT).unwrap();

    assert_eq!(edit.add_block(pattern, 2 * BEAT, BEAT).unwrap_err(), "there is another block in the way");
    assert_eq!(edit.change_block(first, |b| b.length = 5 * BEAT).unwrap_err(), "there is another block in the way");
    assert!(edit.change_block(first, |b| b.start = -BEAT).is_err(), "nothing starts before the song does");
    assert_eq!(edit.doc().lanes[0].blocks.len(), 2, "a refused change leaves everything as it was");

    edit.change_block(first, |b| b.start = 8 * BEAT).unwrap();
    assert_eq!(edit.doc().block(first).unwrap().1.start, 8 * BEAT);
}

#[test]
fn removing_a_pattern_or_a_module_takes_its_part_of_the_song_with_it() {
    let (doc, synth, _, _, pattern) = small_project();
    let mut edit = Edit::new(&doc);
    let other = edit.add_pattern(synth, "Chorus", 16, 4, 2).unwrap();
    edit.add_block(pattern, 0, 4 * BEAT).unwrap();
    let kept = edit.add_block(other, 4 * BEAT, 4 * BEAT).unwrap();
    let doc = edit.finish("Arrange").0;

    let mut edit = Edit::new(&doc);
    edit.remove_pattern(pattern).unwrap();
    let blocks: Vec<Id> = edit.doc().lanes[0].blocks.iter().map(|b| b.id).collect();
    assert_eq!(blocks, [kept], "the blocks that played the pattern have gone");

    let mut history = History::default();
    let without = self::edit(&doc, &mut history, "Delete", |e| e.remove_module(synth).unwrap());
    assert!(without.lanes.is_empty());
    assert_eq!(history.undo(&without).unwrap(), doc, "and undo puts the lane back with the module");
}

/// The song used by the tests of time: a 4 beat pattern for the synth, in blocks.
/// Returns (document, pattern).
fn song(blocks: &[(i64, i64)]) -> (Document, Id) {
    let (doc, _, _, _, pattern) = small_project();
    let mut edit = Edit::new(&doc);
    edit.change_pattern(pattern, |p| p.rows = 16).unwrap();
    for (start, length) in blocks {
        edit.add_block(pattern, start * BEAT, length * BEAT).unwrap();
    }
    (edit.finish("Arrange").0, pattern)
}

/// The blocks of the first lane as (start, length, offset into the pattern), in beats.
fn blocks(doc: &Document) -> Vec<(i64, i64, i64)> {
    doc.lanes[0].blocks.iter().map(|b| (b.start / BEAT, b.length / BEAT, b.offset / BEAT)).collect()
}

fn markers(doc: &Document) -> Vec<(i64, &str)> {
    doc.markers.iter().map(|m| (m.tick / BEAT, m.name.as_str())).collect()
}

#[test]
fn markers_are_kept_in_the_order_they_come_in_the_song() {
    let mut edit = Edit::new(&song(&[]).0);
    let chorus = edit.add_marker(16 * BEAT, "Chorus").unwrap();
    edit.add_marker(0, "Intro").unwrap();
    let verse = edit.add_marker(32 * BEAT, "Verse").unwrap();
    assert_eq!(markers(edit.doc()), [(0, "Intro"), (16, "Chorus"), (32, "Verse")]);

    edit.change_marker(verse, |m| (m.tick, m.name) = (8 * BEAT, "Verse 1".into())).unwrap();
    edit.remove_marker(chorus).unwrap();
    assert_eq!(markers(edit.doc()), [(0, "Intro"), (8, "Verse 1")]);
}

#[test]
fn the_tempo_at_a_place_is_that_of_the_last_change_before_it() {
    let mut edit = Edit::new(&song(&[]).0);
    edit.add_change(8 * BEAT, ChangeTo::Tempo(90.0)).unwrap();
    edit.add_change(16 * BEAT, ChangeTo::Tempo(140.0)).unwrap();
    let doc = edit.finish("Tempo").0;
    let tempos = [0, 7, 8, 15, 16, 100].map(|beat| doc.tempo_at(beat * BEAT));
    assert_eq!(tempos, [120.0, 120.0, 90.0, 90.0, 140.0, 140.0]);
}

#[test]
fn a_change_takes_the_place_of_one_of_its_kind_at_the_same_place_and_one_at_the_start_sets_how_the_song_begins() {
    let mut edit = Edit::new(&song(&[]).0);
    edit.add_change(8 * BEAT, ChangeTo::Tempo(90.0)).unwrap();
    edit.add_change(8 * BEAT, ChangeTo::Signature(3, 4)).unwrap();
    let moved = edit.add_change(12 * BEAT, ChangeTo::Tempo(100.0)).unwrap();
    assert_eq!(edit.doc().changes.len(), 3, "a tempo and a time signature can change in the same place");

    edit.change_change(moved, |c| c.tick = 8 * BEAT).unwrap();
    assert_eq!(edit.doc().changes.len(), 2);
    assert_eq!(edit.doc().tempo_at(8 * BEAT), 100.0, "the one that was moved there stays");

    edit.add_change(0, ChangeTo::Tempo(77.0)).unwrap();
    edit.add_change(0, ChangeTo::Signature(6, 8)).unwrap();
    assert_eq!((edit.doc().tempo, edit.doc().time_signature), (77.0, (6, 8)));
    assert_eq!(edit.doc().changes.len(), 2, "nothing is kept at the start: it is how the song begins");

    assert!(edit.add_change(4 * BEAT, ChangeTo::Tempo(900.0)).is_err());
    assert!(edit.add_change(4 * BEAT, ChangeTo::Signature(4, 5)).is_err());
}

#[test]
fn bars_are_counted_in_the_time_signature_in_force_and_a_new_one_starts_a_new_bar() {
    let mut edit = Edit::new(&song(&[]).0);
    // Two and a half bars of 4/4, then 3/4, then 7/8 after two bars of that.
    edit.add_change(10 * BEAT, ChangeTo::Signature(3, 4)).unwrap();
    edit.add_change(16 * BEAT, ChangeTo::Signature(7, 8)).unwrap();
    let doc = edit.finish("Signatures").0;
    let bar = |number, start: i64, length: i64, time_signature| Bar { number, start, length, time_signature };

    assert_eq!(doc.bar_at(0), bar(0, 0, 4 * BEAT, (4, 4)));
    assert_eq!(doc.bar_at(5 * BEAT), bar(1, 4 * BEAT, 4 * BEAT, (4, 4)));
    assert_eq!(doc.bar_at(9 * BEAT), bar(2, 8 * BEAT, 2 * BEAT, (4, 4)), "cut short by the change to 3/4");
    assert_eq!(doc.bar_at(10 * BEAT), bar(3, 10 * BEAT, 3 * BEAT, (3, 4)));
    assert_eq!(doc.bar_at(15 * BEAT), bar(4, 13 * BEAT, 3 * BEAT, (3, 4)));
    assert_eq!(doc.bar_at(20 * BEAT), bar(6, 16 * BEAT + 7 * BEAT / 2, 7 * BEAT / 2, (7, 8)));
}

#[test]
fn putting_time_in_moves_everything_after_it_later_and_cuts_a_block_that_plays_through_it() {
    let (doc, _) = song(&[(0, 4), (4, 4), (8, 4)]);
    let mut edit = Edit::new(&doc);
    edit.add_marker(4 * BEAT, "Verse").unwrap();
    edit.add_marker(8 * BEAT, "Chorus").unwrap();
    edit.add_change(8 * BEAT, ChangeTo::Tempo(90.0)).unwrap();
    edit.set_loop(Some((4 * BEAT, 12 * BEAT))).unwrap();

    edit.insert_time(6 * BEAT, 2 * BEAT).unwrap();
    assert_eq!(blocks(edit.doc()), [(0, 4, 0), (4, 2, 0), (8, 2, 2), (10, 4, 0)], "the cut half goes on from beat 2");
    assert_eq!(markers(edit.doc()), [(4, "Verse"), (10, "Chorus")]);
    assert_eq!(edit.doc().changes[0].tick, 10 * BEAT);
    assert_eq!(edit.doc().loop_region, Some((4 * BEAT, 14 * BEAT)), "the loop holds the new time");
}

#[test]
fn the_second_half_of_a_block_that_is_cut_goes_on_with_the_time_round_that_it_was_in() {
    // The pattern is 4 beats long. A cut 9 beats into a block comes in its third time round:
    // the half after the cut is not at its first again, so its order and its conditions go on.
    let (doc, _) = song(&[(0, 12)]);
    let mut edit = Edit::new(&doc);
    edit.insert_time(9 * BEAT, 2 * BEAT).unwrap();
    assert_eq!(blocks(edit.doc()), [(0, 9, 0), (11, 3, 9)]);

    // A pattern of 6 beats that starts again at every bar is 1 beat in at beat 9, and has
    // started three times: once at the start of the block and once at each bar after it.
    let (doc, pattern) = song(&[(0, 12)]);
    let mut edit = Edit::new(&doc);
    edit.change_pattern(pattern, |p| p.rows = 24).unwrap();
    let block = edit.doc().lanes[0].blocks[0].id;
    edit.change_block(block, |b| b.restart = 1).unwrap();
    edit.insert_time(9 * BEAT, 2 * BEAT).unwrap();
    assert_eq!(blocks(edit.doc()), [(0, 9, 0), (11, 3, 2 * 6 + 1)]);
}

#[test]
fn taking_time_out_takes_what_was_in_it_and_closes_the_gap() {
    let (doc, _) = song(&[(0, 4), (4, 4), (8, 4), (12, 4)]);
    let mut edit = Edit::new(&doc);
    edit.add_marker(4 * BEAT, "Verse").unwrap();
    edit.add_marker(8 * BEAT, "Bridge").unwrap();
    edit.add_marker(12 * BEAT, "Chorus").unwrap();
    edit.add_change(8 * BEAT, ChangeTo::Tempo(90.0)).unwrap();
    edit.set_loop(Some((8 * BEAT, 16 * BEAT))).unwrap();

    edit.remove_time(6 * BEAT, 12 * BEAT).unwrap();
    assert_eq!(blocks(edit.doc()), [(0, 4, 0), (4, 2, 0), (6, 4, 0)]);
    assert_eq!(markers(edit.doc()), [(4, "Verse"), (6, "Chorus")]);
    assert_eq!(edit.doc().tempo_at(6 * BEAT), 90.0, "what follows keeps the tempo it had");
    assert_eq!(edit.doc().loop_region, Some((6 * BEAT, 10 * BEAT)));
}

#[test]
fn a_stretch_of_the_song_can_be_copied_to_another_place_with_what_is_in_it() {
    let (doc, _) = song(&[(0, 4), (4, 8)]);
    let mut edit = Edit::new(&doc);
    edit.add_marker(0, "Intro").unwrap();
    edit.add_marker(4 * BEAT, "Verse").unwrap();

    // The first two beats of the verse, copied to the very start.
    edit.copy_time(4 * BEAT, 6 * BEAT, 0).unwrap();
    assert_eq!(blocks(edit.doc()), [(0, 2, 0), (2, 4, 0), (6, 8, 0)]);
    assert_eq!(markers(edit.doc()), [(0, "Verse"), (2, "Intro"), (6, "Verse")]);

    // Beats 9 to 11 are in the middle of the long block: the copy starts 3 beats into the pattern.
    edit.copy_time(9 * BEAT, 11 * BEAT, 14 * BEAT).unwrap();
    assert_eq!(blocks(edit.doc()).last(), Some(&(14, 2, 3)));
}

#[test]
fn a_copy_of_a_pattern_is_a_pattern_of_its_own() {
    let (doc, synth, _, _, pattern) = small_project();
    let mut edit = Edit::new(&doc);
    edit.set_cells(pattern, 0, vec![(0, note(60))]).unwrap();
    let copy = edit.copy_pattern(pattern, "Verse 2").unwrap();
    edit.set_cells(copy, 0, vec![(4, note(64))]).unwrap();

    let doc = edit.finish("Copy").0;
    let (first, second) = (doc.pattern(pattern).unwrap(), doc.pattern(copy).unwrap());
    assert_eq!((second.name.as_str(), second.module, second.rows), ("Verse 2", synth, first.rows));
    assert_eq!(first.tracks[0].cells.len(), 1, "the first has not changed");
    assert_eq!(second.tracks[0].cells.len(), 2);
    assert!(Arc::ptr_eq(&first.tracks[1], &second.tracks[1]), "what they still have in common is shared");
}

#[test]
fn a_note_of_a_pattern_lasts_until_the_next_note_or_note_off_of_its_track() {
    let (doc, .., pattern) = small_project();
    let mut edit = Edit::new(&doc);
    let off = Cell { note: Note::Off, ..Cell::default() };
    let quiet_and_late = Cell { note: Note::On(67), volume: Some(64), delay: Some(128), ..Cell::default() };
    edit.set_cells(pattern, 0, vec![(0, note(60)), (4, note(62)), (6, off)]).unwrap();
    edit.set_cells(pattern, 1, vec![(60, quiet_and_late)]).unwrap();
    let doc = edit.finish("Notes").0;

    let notes = doc.pattern(pattern).unwrap().notes();
    let notes: Vec<_> = notes.iter().map(|n| (n.track, n.start, n.length, n.step, n.volume)).collect();
    let until_the_next_note = (0, 0.0, 4.0, 60, 127);
    let until_the_note_off = (0, 4.0, 2.0, 62, 127);
    let half_a_row_late_and_until_the_end = (1, 60.5, 3.5, 67, 64);
    assert_eq!(notes, [until_the_next_note, until_the_note_off, half_a_row_late_and_until_the_end]);

    // The delay command makes a note off late as the delay column does, and the note longer.
    let half_a_row = Effect { command: noot_doc::DELAY, value: 128 };
    let off_late = Cell { note: Note::Off, effect: Some(half_a_row), ..Cell::default() };
    let mut edit = Edit::new(&doc);
    edit.set_cells(pattern, 0, vec![(6, off_late)]).unwrap();
    let doc = edit.finish("Late").0;
    let second = doc.pattern(pattern).unwrap().notes()[1];
    assert_eq!((second.start, second.length), (4.0, 2.5));
}

#[test]
fn a_lane_draws_its_blocks_as_the_project_does_unless_it_has_a_choice_of_its_own() {
    let (start, synth, ..) = small_project();
    assert_eq!(start.display_of(synth), BlockDisplay::Name, "as a project starts");

    let mut history = History::default();
    let project = edit(&start, &mut history, "Set block display", |e| {
        e.set_block_display(BlockDisplay::Rhythm).unwrap();
    });
    assert_eq!(project.display_of(synth), BlockDisplay::Rhythm);

    let lane = edit(&project, &mut history, "Set lane block display", |e| {
        e.set_lane_display(synth, Some(BlockDisplay::Roll)).unwrap();
    });
    assert_eq!(lane.display_of(synth), BlockDisplay::Roll, "the lane has its own, with no block on it yet");
    let json = serde_json::to_string(&lane).unwrap();
    assert_eq!(serde_json::from_str::<Document>(&json).unwrap(), lane, "both are saved with the project");

    let same = edit(&lane, &mut history, "Set lane block display", |e| e.set_lane_display(synth, None).unwrap());
    assert_eq!(same.display_of(synth), BlockDisplay::Rhythm, "the same as the project again");

    let undone = history.undo(&same).unwrap();
    assert_eq!(undone.display_of(synth), BlockDisplay::Roll, "and each is undone like any other edit");
}

#[test]
fn a_control_link_to_a_parameter_is_not_a_second_link_to_the_input_of_the_same_number() {
    let (doc, synth, out, ..) = small_project();
    let mut edit = Edit::new(&doc);
    let control = edit.add_link(LinkKind::Control, (synth, 0), (out, 0)).unwrap();
    assert_eq!(edit.doc().link(control).unwrap().control, None, "it moves the whole of the range until it is told");
    assert!(edit.add_link(LinkKind::Control, (synth, 0), (out, 0)).is_err(), "but one of a kind is enough");
}

/// The small project with a parameter column in its pattern for the first parameter of the
/// output, with a cell on rows 4 and 6.
fn with_a_parameter_column() -> (Document, Id, Id) {
    let (doc, _, out, _, pattern) = small_project();
    let mut edit = Edit::new(&doc);
    let column = ParamColumn { module: out, param: 0, cells: [(4, 0x40), (6, 0x80)].into() };
    edit.change_pattern(pattern, |p| p.columns.push(column)).unwrap();
    (edit.finish("Add a column").0, out, pattern)
}

#[test]
fn removing_a_module_takes_the_parameter_columns_that_set_it_out_of_every_pattern() {
    let (doc, out, pattern) = with_a_parameter_column();
    let mut edit = Edit::new(&doc);
    edit.remove_module(out).unwrap();
    assert!(edit.doc().pattern(pattern).unwrap().columns.is_empty());
}

#[test]
fn another_number_of_rows_to_the_beat_keeps_the_cells_of_a_parameter_column_in_time() {
    let (doc, _, pattern) = with_a_parameter_column();
    let (twice_as_fine, moved, lost) = doc.pattern(pattern).unwrap().with_rows_per_beat(8);
    assert_eq!(twice_as_fine.columns[0].cells, [(8, 0x40), (12, 0x80)].into());
    assert_eq!((moved, lost), (0, 0));

    let (coarse, moved, lost) = doc.pattern(pattern).unwrap().with_rows_per_beat(1);
    assert_eq!(coarse.columns[0].cells, [(1, 0x40), (2, 0x80)].into(), "row 6 goes to the nearest row that is free");
    assert_eq!((moved, lost), (1, 0));
}

#[test]
fn a_line_runs_straight_from_corner_to_corner_and_level_outside_them() {
    let line = Line { param: 0, points: vec![(100, 0.2), (200, 0.6), (300, 0.0)] };
    assert_eq!(line.at(0), Some(0.2), "level before the first corner");
    assert_eq!(line.at(100), Some(0.2));
    assert!((line.at(150).unwrap() - 0.4).abs() < 1e-6, "half way between two corners");
    assert_eq!(line.at(200), Some(0.6));
    assert!((line.at(275).unwrap() - 0.15).abs() < 1e-6);
    assert_eq!(line.at(1000), Some(0.0), "level after the last");
    assert_eq!(Line { param: 0, points: vec![] }.at(50), None, "a line with no corners is nowhere");
}

#[test]
fn the_lines_of_a_pattern_are_saved_with_it_and_a_pattern_saved_without_any_has_none() {
    let (doc, synth, ..) = small_project();
    let mut edit = Edit::new(&doc);
    let pattern = edit.add_pattern(synth, "Sweep", 16, 4, 4).unwrap();
    let line = Line { param: 2, points: vec![(0, 0.25), (480, 1.0)] };
    edit.change_pattern(pattern, |p| p.lines.push(line.clone())).unwrap();
    let doc = edit.finish("").0;
    let json = serde_json::to_string(&doc).unwrap();
    let back = serde_json::from_str::<Document>(&json).unwrap();
    assert_eq!(back.pattern(pattern).unwrap().lines, [line]);

    let without = json.replace(r#","lines":[{"param":2,"points":[[0,0.25],[480,1.0]]}]"#, "");
    assert_ne!(without, json);
    assert!(serde_json::from_str::<Document>(&without).unwrap().pattern(pattern).unwrap().lines.is_empty());
}

/// A way for the first setting of a module, over 0 to 1.
fn way(module: Id) -> Way {
    Way { target: ParamRef { module, param: 0 }, from: 0.0, to: 1.0, curve: Curve::Linear }
}

/// The small project with a view of the controller editor called Mix, and on it a knob for
/// the synth and a meter of the output. Returns (document, synth, output, view).
fn with_a_desk() -> (Document, Id, Id, Id) {
    let (doc, synth, out, ..) = small_project();
    let mut edit = Edit::new(&doc);
    edit.set_tagged(vec![ParamRef { module: synth, param: 0 }, ParamRef { module: out, param: 0 }]).unwrap();
    let desk = edit.add_desk("Mix");
    edit.add_controller(desk, "Bass level", [20.0, 20.0], [112.0, 161.0], ControllerKind::Knob(way(synth))).unwrap();
    edit.add_controller(desk, "Out", [140.0, 20.0], [96.0, 330.0], ControllerKind::Meter(out)).unwrap();
    (edit.finish("Set up the desk").0, synth, out, desk)
}

#[test]
fn a_view_of_the_controller_editor_holds_its_controllers_and_undo_takes_one_back() {
    let (start, synth, _, desk) = with_a_desk();
    let names = |doc: &Document| -> Vec<String> {
        doc.desk(desk).unwrap().controllers.iter().map(|controller| controller.name.clone()).collect()
    };
    assert_eq!(names(&start), ["Bass level", "Out"]);

    let mut history = History::default();
    let slider = ControllerKind::Slider(way(synth));
    let added = edit(&start, &mut history, "Add a slider", |e| {
        e.add_controller(desk, "Bass fader", [0.0, 200.0], [86.0, 330.0], slider).unwrap();
    });
    assert_eq!(names(&added), ["Bass level", "Out", "Bass fader"]);
    let fader = added.desk(desk).unwrap().controllers[2].id;
    assert_eq!(added.controller(fader).map(|(on, controller)| (on.id, controller.pos)), Some((desk, [0.0, 200.0])));

    assert_eq!(history.undo(&added).unwrap().desks, start.desks);
}

#[test]
fn removing_a_module_takes_its_tags_and_its_part_in_the_controllers_with_it() {
    let (doc, synth, out, desk) = with_a_desk();
    let of = |module: Id| ParamRef { module, param: 0 };
    let mut edit = Edit::new(&doc);
    let both_ends = ControllerKind::CrossFader { ends: [Some(way(synth)), Some(way(out))], at: 0.5 };
    edit.add_controller(desk, "Blend", [0.0, 400.0], [420.0, 132.0], both_ends).unwrap();
    let corners = |module| Corners { target: of(module), values: [0.0, 1.0, 0.0, 1.0] };
    let pad =
        ControllerKind::Viewport { sets: vec![corners(synth), corners(out)], curves: [Curve::Linear; 2], at: [0.5; 2] };
    edit.add_controller(desk, "Space", [0.0, 600.0], [368.0, 330.0], pad).unwrap();
    let positions = vec![Position { name: "On".into(), sets: vec![(of(synth), 1.0), (of(out), 0.5)] }];
    edit.add_controller(desk, "Section", [0.0, 900.0], [300.0, 220.0], ControllerKind::Switch { positions, at: 0 })
        .unwrap();
    edit.remove_module(synth).unwrap();
    let doc = edit.finish("Delete the synth").0;

    assert_eq!(doc.tagged, [of(out)]);
    let left: Vec<(&str, Vec<ParamRef>)> =
        doc.desk(desk).unwrap().controllers.iter().map(|c| (c.name.as_str(), c.kind.targets())).collect();
    // The knob of the synth is gone. What had other settings as well keeps those.
    let kept = [("Out", vec![]), ("Blend", vec![of(out)]), ("Space", vec![of(out)]), ("Section", vec![of(out)])];
    assert_eq!(left, kept);
    let blend = &doc.desk(desk).unwrap().controllers[1].kind;
    assert_eq!(
        *blend,
        ControllerKind::CrossFader { ends: [None, Some(way(out))], at: 0.5 },
        "the other end stays where it was"
    );

    let mut edit = Edit::new(&doc);
    edit.remove_module(out).unwrap();
    let names: Vec<String> = edit.finish("").0.desk(desk).unwrap().controllers.iter().map(|c| c.name.clone()).collect();
    assert_eq!(names, ["Blend", "Space", "Section"], "the meter of the output went with it");
}

#[test]
fn a_controller_that_keeps_a_place_of_its_own_is_put_inside_its_travel() {
    let mut fader = ControllerKind::CrossFader { ends: [None, None], at: 0.5 };
    assert_eq!(fader.put([1.4, 0.0]), [1.0, 0.0], "no further than its end");
    assert_eq!(fader.place(), Some([1.0, 0.0]));

    let position = |name: &str| Position { name: name.into(), sets: Vec::new() };
    let mut switch = ControllerKind::Switch { positions: vec![position("On"), position("Off")], at: 0 };
    assert_eq!(switch.put([5.0, 0.0]), [1.0, 0.0], "a switch is put in a position it has");
    assert_eq!(switch.place(), Some([1.0, 0.0]));

    let (_, synth, ..) = small_project();
    let mut knob = ControllerKind::Knob(way(synth));
    assert_eq!((knob.put([0.25, 0.0]), knob.place()), ([0.25, 0.0], None), "a knob stands where its setting is");
}

#[test]
fn a_scene_sets_nothing_itself_and_outlives_the_modules_its_controllers_were_for() {
    let (doc, synth, _, desk) = with_a_desk();
    let knob = doc.desk(desk).unwrap().controllers[0].id;
    let scene = ControllerKind::Scene { places: vec![(knob, [0.5, 0.0])], fade: 2.0 };
    assert_eq!(scene.targets(), []);

    let mut edit = Edit::new(&doc);
    edit.add_controller(desk, "Verse", [20.0, 400.0], [112.0, 80.0], scene.clone()).unwrap();
    edit.remove_module(synth).unwrap();
    let (after, _) = edit.finish("Delete the synth");
    let left: Vec<&ControllerKind> = after.desk(desk).unwrap().controllers.iter().map(|c| &c.kind).collect();
    assert_eq!(left.last(), Some(&&scene), "the knob went with the synth, and the scene stays as it was");
    assert_eq!(left.len(), 2);
}

#[test]
fn a_curve_can_be_followed_backwards() {
    for curve in Curve::ALL {
        for x in [0.0, 0.1, 0.25, 0.5, 0.8, 1.0] {
            let back = curve.unshape(curve.shape(x));
            assert!((back - x).abs() < 1e-3, "{} at {x} comes back as {back}", curve.name());
        }
    }
}

#[test]
fn a_project_saved_before_there_were_controllers_has_no_tags_and_no_views() {
    let (doc, ..) = with_a_desk();
    let json = serde_json::to_value(&doc).unwrap();
    assert_eq!(serde_json::from_value::<Document>(json.clone()).unwrap(), doc, "they are saved with the project");

    let mut before = json;
    before.as_object_mut().unwrap().retain(|key, _| key != "tagged" && key != "desks");
    let opened = serde_json::from_value::<Document>(before).unwrap();
    assert!(opened.tagged.is_empty() && opened.desks.is_empty());
}

/// The desk, with a control of MIDI hardware learned for the knob of the synth, for the first
/// setting of the synth, and for the first setting of the output.
fn with_learned_controls() -> (Document, Id, Id, Id, [MidiLink; 3]) {
    let (doc, synth, out, desk) = with_a_desk();
    let knob = doc.desk(desk).unwrap().controllers[0].id;
    let links = [
        MidiLink { channel: 0, control: 20, target: MidiTarget::Controller { id: knob, axis: 0 } },
        MidiLink { channel: 0, control: 21, target: MidiTarget::Param(ParamRef { module: synth, param: 0 }) },
        MidiLink { channel: 1, control: 7, target: MidiTarget::Param(ParamRef { module: out, param: 0 }) },
    ];
    let mut edit = Edit::new(&doc);
    edit.set_midi(links.to_vec()).unwrap();
    (edit.finish("MIDI learn").0, synth, desk, knob, links)
}

#[test]
fn the_midi_controls_that_were_learned_are_part_of_the_project_and_undo_takes_one_back() {
    let (start, _, _, _, links) = with_learned_controls();
    assert_eq!(start.midi, links);
    let json = serde_json::to_value(&start).unwrap();
    assert_eq!(serde_json::from_value::<Document>(json).unwrap().midi, links, "they are saved with the project");

    let mut history = History::default();
    let fewer = edit(&start, &mut history, "Forget a control", |e| e.set_midi(links[..2].to_vec()).unwrap());
    assert_eq!(fewer.midi, links[..2]);
    assert_eq!(history.undo(&fewer).unwrap().midi, links);
}

#[test]
fn a_midi_control_goes_with_the_controller_or_the_module_it_was_learned_for() {
    let (doc, synth, desk, knob, links) = with_learned_controls();
    let mut edit = Edit::new(&doc);
    edit.remove_controller(desk, knob).unwrap();
    assert_eq!(edit.doc().midi, links[1..], "the control of the knob went with the knob");
    edit.remove_module(synth).unwrap();
    assert_eq!(edit.doc().midi, links[2..], "and the control of the setting with its module");

    let mut edit = Edit::new(&doc);
    edit.remove_desk(desk).unwrap();
    assert_eq!(edit.doc().midi, links[1..], "a view takes the controls of its controllers with it");
}

#[test]
fn a_project_saved_before_midi_learn_has_no_learned_controls() {
    let (doc, ..) = with_learned_controls();
    let mut before = serde_json::to_value(&doc).unwrap();
    before.as_object_mut().unwrap().remove("midi");
    assert!(serde_json::from_value::<Document>(before).unwrap().midi.is_empty());
}

fn chord(name: &str) -> Chord {
    name.parse().unwrap()
}

fn key(name: &str) -> Key {
    name.parse().unwrap()
}

/// The chord track as (start, length, name), in beats.
fn chords(doc: &Document) -> Vec<(i64, i64, String)> {
    doc.chords.iter().map(|c| (c.start / BEAT, c.length / BEAT, c.chord.to_string())).collect()
}

/// The changes of key as (place in beats, key).
fn keys(doc: &Document) -> Vec<(i64, String)> {
    doc.key_changes.iter().map(|c| (c.tick / BEAT, c.key.to_string())).collect()
}

fn names(doc: &Document) -> String {
    doc.chords.iter().map(|c| c.chord.to_string()).collect::<Vec<_>>().join(" ")
}

/// A song in A minor with a chord every 4 beats: Am F C G, twice. Returns the edit.
fn with_chords() -> Edit {
    let mut edit = Edit::new(&song(&[]).0);
    edit.set_key(Some(key("A minor")), false).unwrap();
    for (n, name) in ["Am", "F", "C", "G", "Am", "F", "C", "G"].iter().enumerate() {
        edit.add_chord(n as i64 * 4 * BEAT, 4 * BEAT, chord(name)).unwrap();
    }
    edit
}

#[test]
fn the_chord_track_keeps_its_chords_in_the_order_they_play_and_two_may_touch_but_not_overlap() {
    let mut edit = Edit::new(&song(&[]).0);
    let f = edit.add_chord(4 * BEAT, 4 * BEAT, chord("F")).unwrap();
    edit.add_chord(0, 4 * BEAT, chord("Am")).unwrap();
    assert_eq!(chords(edit.doc()), [(0, 4, "Am".into()), (4, 4, "F".into())]);

    assert!(edit.add_chord(6 * BEAT, 4 * BEAT, chord("C")).is_err(), "F plays until beat 8");
    assert!(edit.change_chord(f, |c| c.start = 2 * BEAT).is_err(), "Am plays until beat 4");
    assert!(edit.add_chord(8 * BEAT, 0, chord("C")).is_err(), "a chord lasts some time");

    edit.change_chord(f, |c| (c.chord, c.length) = (chord("Dm7"), 8 * BEAT)).unwrap();
    assert_eq!(chords(edit.doc()), [(0, 4, "Am".into()), (4, 8, "Dm7".into())]);
    edit.remove_chord(f).unwrap();
    assert_eq!(names(edit.doc()), "Am");
}

#[test]
fn the_chord_at_a_place_is_the_one_that_plays_there_and_there_may_be_none() {
    let mut edit = Edit::new(&song(&[]).0);
    edit.add_chord(4 * BEAT, 4 * BEAT, chord("F")).unwrap();
    let doc = edit.finish("Chord").0;
    let at = |beat: i64| doc.chord_at(beat * BEAT).map(|c| c.chord.to_string());
    assert_eq!([at(3), at(4), at(7), at(8)], [None, Some("F".into()), Some("F".into()), None]);
}

#[test]
fn the_key_at_a_place_is_that_of_the_last_change_of_key_before_it() {
    let mut edit = Edit::new(&song(&[]).0);
    assert_eq!(edit.doc().key_at(0), None, "a song has no key until it is given one");
    edit.add_key_change(16 * BEAT, key("B minor"), false).unwrap();
    assert_eq!(edit.doc().key_at(8 * BEAT), None);

    edit.set_key(Some(key("A minor")), false).unwrap();
    let moved = edit.add_key_change(32 * BEAT, key("D Dorian"), false).unwrap();
    let at = |edit: &Edit, beat: i64| edit.doc().key_at(beat * BEAT).unwrap().to_string();
    assert_eq!(
        [0, 15, 16, 31, 32].map(|beat| at(&edit, beat)),
        ["A minor", "A minor", "B minor", "B minor", "D Dorian"]
    );

    edit.change_key_change(moved, |c| c.tick = 16 * BEAT).unwrap();
    assert_eq!(keys(edit.doc()), [(16, "D Dorian".into())], "the one that was moved there stays");

    edit.add_key_change(0, key("E Phrygian dominant"), false).unwrap();
    assert_eq!(edit.doc().key, Some(key("E Phrygian dominant")), "one at the start is the key the song starts in");
    assert_eq!(edit.doc().key_changes.len(), 1);

    edit.remove_key_change(moved).unwrap();
    assert_eq!(at(&edit, 100), "E Phrygian dominant");
}

#[test]
fn a_change_of_key_can_take_the_chords_after_it_with_it_up_to_the_end_of_the_section() {
    let mut edit = with_chords();
    edit.add_marker(0, "Verse").unwrap();
    edit.add_marker(16 * BEAT, "Chorus").unwrap();
    edit.add_marker(24 * BEAT, "Outro").unwrap();

    // The chorus up a tone.
    let change = edit.add_key_change(16 * BEAT, key("B minor"), true).unwrap();
    assert_eq!(names(edit.doc()), "Am F C G Bm G C G", "the two chords of the chorus, and not the outro");

    // Another key for the change that is there: down a tone from where it started.
    edit.set_key_change(change, key("G minor"), true).unwrap();
    assert_eq!(names(edit.doc()), "Am F C G Gm Eb C G");

    // A change of scale alone moves no chord.
    edit.set_key_change(change, key("G Dorian"), true).unwrap();
    assert_eq!(names(edit.doc()), "Am F C G Gm Eb C G");
}

#[test]
fn the_chords_that_go_with_a_change_of_key_stop_at_the_next_change_of_key() {
    let mut edit = with_chords();
    edit.add_key_change(24 * BEAT, key("A Dorian"), false).unwrap();
    edit.add_key_change(8 * BEAT, key("C minor"), true).unwrap();
    assert_eq!(names(edit.doc()), "Am F Eb Bb Cm Ab C G");

    // The key the song starts in takes the chords up to the first change of key.
    edit.set_key(Some(key("G minor")), true).unwrap();
    assert_eq!(names(edit.doc()), "Gm Eb Eb Bb Cm Ab C G");
    // Without the chords, only the key changes.
    edit.set_key(Some(key("A minor")), false).unwrap();
    assert_eq!(names(edit.doc()), "Gm Eb Eb Bb Cm Ab C G");
}

#[test]
fn putting_time_in_and_taking_it_out_moves_the_chords_and_the_changes_of_key() {
    let mut edit = with_chords();
    edit.add_key_change(16 * BEAT, key("B minor"), false).unwrap();

    // Two beats go in half way through the second chord: it is cut in two.
    edit.insert_time(6 * BEAT, 2 * BEAT).unwrap();
    let start: Vec<_> = chords(edit.doc()).into_iter().take(4).collect();
    assert_eq!(start, [(0, 4, "Am".into()), (4, 2, "F".into()), (8, 2, "F".into()), (10, 4, "C".into())]);
    assert_eq!(keys(edit.doc()), [(18, "B minor".into())]);

    // From the middle of that C to the middle of the C after the change of key.
    edit.remove_time(12 * BEAT, 28 * BEAT).unwrap();
    let end: Vec<_> = chords(edit.doc()).into_iter().skip(3).collect();
    assert_eq!(end, [(10, 2, "C".into()), (12, 2, "C".into()), (14, 4, "G".into())]);
    assert_eq!(keys(edit.doc()), [(12, "B minor".into())], "what follows keeps the key it had");
}

#[test]
fn a_copy_of_a_stretch_of_the_song_takes_its_chords_and_its_key_with_it() {
    let mut edit = with_chords();
    edit.add_key_change(16 * BEAT, key("B minor"), true).unwrap();
    assert_eq!(names(edit.doc()), "Am F C G Bm G D A");

    // Beats 20 to 28, which are in B minor, copied to the start of the song.
    edit.copy_time(20 * BEAT, 28 * BEAT, 0).unwrap();
    assert_eq!(names(edit.doc()), "G D Am F C G Bm G D A");
    assert_eq!(edit.doc().key, Some(key("B minor")), "the copy is in the key it was written in");
    assert_eq!(keys(edit.doc()), [(8, "A minor".into()), (24, "B minor".into())], "and what follows is as it was");

    // A stretch that is copied to a place in its own key needs no change of key.
    edit.copy_time(8 * BEAT, 12 * BEAT, 12 * BEAT).unwrap();
    assert_eq!(names(edit.doc()), "G D Am Am F C G Bm G D A");
    assert_eq!(keys(edit.doc()), [(8, "A minor".into()), (28, "B minor".into())]);
}

#[test]
fn chords_and_keys_are_saved_by_name_and_undo_takes_them_back() {
    let (doc, _) = song(&[]);
    let mut history = History::default();
    let with = edit(&doc, &mut history, "Chords", |e| {
        e.set_key(Some(key("A minor")), false).unwrap();
        e.add_chord(0, 4 * BEAT, chord("Am7")).unwrap();
        e.add_key_change(16 * BEAT, key("B minor"), false).unwrap();
    });
    let json = serde_json::to_value(&with).unwrap();
    assert_eq!(json["key"], "A minor");
    assert_eq!(json["chords"][0]["chord"], "Am7");
    assert_eq!(json["key_changes"][0]["key"], "B minor");
    assert_eq!(serde_json::from_value::<Document>(json).unwrap(), with);

    // Ids are never used twice, so undo does not wind the next one back.
    assert_eq!(history.undo(&with), Some(Document { next_id: with.next_id, ..doc }));
}

#[test]
fn a_project_saved_before_there_was_a_chord_track_has_no_key_and_no_chords() {
    let mut json = serde_json::to_value(with_chords().finish("Chords").0).unwrap();
    for part in ["key", "chords", "key_changes"] {
        json.as_object_mut().unwrap().remove(part);
    }
    let old: Document = serde_json::from_value(json).unwrap();
    assert_eq!((old.key, old.chords.len(), old.key_changes.len()), (None, 0, 0));
}

// ---- Following chords

/// How a pattern follows chords in this way, when it was written against A minor in the key
/// of A minor.
fn follow(mode: FollowMode) -> Follow {
    Follow { mode, reference: Some((chord("Am"), key("A minor"))), ..Follow::default() }
}

/// A chord in the key of A minor, to hear a note under.
fn under(name: &str) -> Option<(Chord, Key)> {
    Some((chord(name), key("A minor")))
}

#[test]
fn a_note_is_heard_as_the_way_its_pattern_follows_the_chords_makes_it() {
    // Step 60 is middle C: these are the E, the C and the G above it.
    let (e5, c5, g4) = (76, 72, 67);
    assert_eq!(follow(FollowMode::Off).heard(e5, false, under("F")), e5);
    assert_eq!(follow(FollowMode::Lock).heard(e5, false, under("F")), e5);
    assert_eq!(follow(FollowMode::Shift).heard(e5, false, under("F")), e5 - 4, "as far as from A down to F");
    assert_eq!(follow(FollowMode::Smart).heard(e5, false, under("F")), c5, "the fifth of A minor is the fifth of F");

    // Kept close, a note goes to the octave nearest to where it was written.
    let from_am7 = Follow { reference: Some((chord("Am7"), key("A minor"))), ..follow(FollowMode::Smart) };
    assert_eq!(from_am7.heard(g4, false, under("D")), g4 - 5);
    assert_eq!(Follow { close: false, ..from_am7 }.heard(g4, false, under("D")), g4 + 7, "the way the root goes");
}

#[test]
fn a_note_is_as_written_where_there_is_no_chord_or_no_reference_chord_and_when_it_is_pinned() {
    let smart = follow(FollowMode::Smart);
    assert_eq!(smart.heard(76, false, None), 76);
    assert_eq!(smart.heard(76, true, under("F")), 76, "a pinned note");
    assert_eq!(Follow { reference: None, ..smart }.heard(76, false, under("F")), 76);
}

#[test]
fn a_mapping_of_the_users_own_comes_before_the_rule_under_its_chord_and_no_other() {
    // Under G, an E plays as F.
    let own = OwnMapping { under: chord("G"), from: 4, to: 5 };
    let follow = Follow { own: vec![own], ..follow(FollowMode::Smart) };
    assert_eq!(follow.heard(76, false, under("G")), 77, "the F next to it");
    assert_eq!(follow.heard(64, false, under("G")), 65, "in any octave");
    assert_eq!(follow.heard(72, false, under("G")), 71, "another note goes by the rule: the third of G");
    assert_eq!(follow.heard(76, false, under("F")), 72, "and so does an E under another chord");
}

#[test]
fn the_song_is_cut_into_stretches_of_one_chord_in_one_key() {
    let mut edit = with_chords();
    edit.add_key_change(6 * BEAT, key("A Dorian"), false).unwrap();
    let doc = edit.finish("Chords").0;
    let stretches: Vec<(i64, i64, String, String)> = doc
        .harmony()
        .iter()
        .map(|(start, end, (c, k))| (start / BEAT, end / BEAT, c.to_string(), k.to_string()))
        .collect();
    let expected = [(0, 4, "Am", "A minor"), (4, 6, "F", "A minor"), (6, 8, "F", "A Dorian"), (8, 12, "C", "A Dorian")];
    assert_eq!(stretches[..4], expected.map(|(start, end, c, k)| (start, end, c.to_string(), k.to_string())));
    assert_eq!(doc.harmony_at(5 * BEAT), Some((chord("F"), key("A minor"))));
    assert_eq!(doc.harmony_at(7 * BEAT), Some((chord("F"), key("A Dorian"))));
    assert_eq!(doc.harmony_at(100 * BEAT), None, "past the last chord");

    // A song with chords and no key is taken to be in C major.
    let mut edit = Edit::new(&song(&[]).0);
    edit.add_chord(0, 4 * BEAT, chord("G")).unwrap();
    assert_eq!(edit.doc().harmony_at(0), Some((chord("G"), key("C major"))));
}

#[test]
fn moving_a_chord_takes_the_blocks_that_are_locked_to_it() {
    // A block of four beats at the start of the song, and one four beats in, under the chord.
    let (doc, pattern) = song(&[(0, 4), (4, 4)]);
    let mut edit = Edit::new(&doc);
    let f = edit.add_chord(4 * BEAT, 4 * BEAT, chord("F")).unwrap();

    // A pattern that does not follow chords stays where it is.
    edit.move_chord(f, 12 * BEAT).unwrap();
    assert_eq!(blocks(edit.doc()), [(0, 4, 0), (4, 4, 0)]);
    edit.move_chord(f, 4 * BEAT).unwrap();

    edit.change_pattern(pattern, |p| p.follow.mode = FollowMode::Lock).unwrap();
    edit.move_chord(f, 12 * BEAT).unwrap();
    assert_eq!(chords(edit.doc()), [(12, 4, "F".to_string())]);
    assert_eq!(blocks(edit.doc()), [(0, 4, 0), (12, 4, 0)], "the block that starts under the chord goes with it");

    // Where another block is in the way, the chord cannot go there.
    let mut back = Edit::new(edit.doc());
    assert_eq!(back.move_chord(f, 2 * BEAT), Err("there is another block in the way".into()));
}

#[test]
fn a_note_starts_on_its_row_late_by_the_swing_and_by_its_delay() {
    let (doc, pattern) = song(&[]);
    // Four rows to the beat.
    let row = BEAT / 4;
    let pattern = doc.pattern(pattern).unwrap();
    let late = |delay, effect| Cell { delay, effect, ..note(60) };
    assert_eq!(pattern.note_tick(2, &note(60), 0), 2 * row);
    assert_eq!(pattern.note_tick(2, &late(Some(128), None), 0), 2 * row + row / 2, "half a row late");
    let command = Some(Effect { command: 'Q', value: 64 });
    assert_eq!(pattern.note_tick(2, &late(Some(128), command), 0), 2 * row + row * 3 / 4, "the two add up");
    // The second row of each pair is late by the swing, a share of the pair.
    assert_eq!(pattern.note_tick(3, &note(60), 25), 3 * row + row / 2);
    assert_eq!(pattern.note_tick(2, &note(60), 25), 2 * row);
}

#[test]
fn the_way_a_pattern_follows_chords_and_its_pinned_notes_are_saved_and_an_older_pattern_has_neither() {
    let (doc, pattern) = song(&[]);
    let mut edit = Edit::new(&doc);
    let own = OwnMapping { under: chord("G"), from: 4, to: 5 };
    edit.change_pattern(pattern, |p| p.follow = Follow { own: vec![own], ..follow(FollowMode::Smart) }).unwrap();
    edit.set_cells(pattern, 0, vec![(0, Cell { pin: true, ..note(60) }), (1, note(62))]).unwrap();
    let doc = edit.finish("Follow").0;

    let mut json = serde_json::to_value(&doc).unwrap();
    let again: Document = serde_json::from_value(json.clone()).unwrap();
    assert_eq!(again, doc);
    let saved = &mut json["patterns"][0];
    assert_eq!(saved["follow"]["reference"], serde_json::json!(["Am", "A minor"]));
    assert_eq!(saved["tracks"][0]["cells"]["0"]["pin"], true);
    assert!(saved["tracks"][0]["cells"]["1"].get("pin").is_none(), "a note that is not pinned says nothing about it");

    saved.as_object_mut().unwrap().remove("follow");
    let old: Document = serde_json::from_value(json).unwrap();
    assert_eq!(old.pattern(pattern).unwrap().follow, Follow::default());
    assert_eq!(Follow::default().mode, FollowMode::Off);
}

// ---- Variations

/// A cell with a note and a volume.
fn loud(step: i32, volume: u8) -> Cell {
    Cell { volume: Some(volume), ..note(step) }
}

/// A pattern called Beat of 16 rows with a note on rows 0, 4 and 8 of its first track, and a
/// variation of it. Returns (edit, the original, the variation).
fn with_a_variation() -> (Edit, Id, Id) {
    let (doc, _, _, _, original) = small_project();
    let mut edit = Edit::new(&doc);
    edit.change_pattern(original, |p| (p.name, p.rows) = ("Beat".into(), 16)).unwrap();
    edit.set_cells(original, 0, vec![(0, loud(60, 100)), (4, loud(62, 100)), (8, loud(64, 100))]).unwrap();
    let variation = edit.add_variation(original).unwrap();
    (edit, original, variation)
}

/// The first track of a pattern as (row, note, volume) for each row that holds something.
/// A note that is left out is "left out".
fn track(doc: &Document, pattern: Id) -> Vec<(u32, String, Option<u8>)> {
    let cells = &doc.pattern(pattern).unwrap().tracks[0].cells;
    let written = |cell: &Cell| match cell.note {
        Note::On(step) => step.to_string(),
        _ if cell.over & over::NOTE != 0 => "left out".into(),
        _ => "-".into(),
    };
    cells.iter().map(|(row, cell)| (*row, written(cell), cell.volume)).collect()
}

/// The rows of the first track of a variation that it has overwritten, with the parts.
fn overwritten(doc: &Document, pattern: Id) -> Vec<(u32, u8)> {
    let cells = &doc.pattern(pattern).unwrap().tracks[0].cells;
    cells.iter().filter(|(_, cell)| cell.over != 0).map(|(row, cell)| (*row, cell.over)).collect()
}

fn as_written(cells: &[(u32, &str, Option<u8>)]) -> Vec<(u32, String, Option<u8>)> {
    cells.iter().map(|(row, note, volume)| (*row, note.to_string(), *volume)).collect()
}

#[test]
fn a_variation_starts_as_its_original_and_keeps_only_what_is_changed_in_it() {
    let (mut edit, original, variation) = with_a_variation();
    assert_eq!(track(edit.doc(), variation), track(edit.doc(), original));
    assert_eq!(overwritten(edit.doc(), variation), [], "every note in it is a ghost");

    // A note typed over a ghost, and one typed where there was nothing.
    edit.set_cells(variation, 0, vec![(4, loud(65, 100)), (12, loud(67, 90))]).unwrap();
    let expected = [(0, "60", Some(100)), (4, "65", Some(100)), (8, "64", Some(100)), (12, "67", Some(90))];
    assert_eq!(track(edit.doc(), variation), as_written(&expected));
    assert_eq!(overwritten(edit.doc(), variation), [(4, over::NOTE), (12, over::NOTE | over::VOLUME)]);
    assert_eq!(track(edit.doc(), original).len(), 3, "the original is as it was");
}

#[test]
fn a_change_to_the_original_is_a_change_to_its_variations_but_for_what_they_have_overwritten() {
    let (mut edit, original, variation) = with_a_variation();
    // Only the volume of the note on row 4 is the variation's own.
    edit.set_cells(variation, 0, vec![(4, loud(62, 40))]).unwrap();
    assert_eq!(overwritten(edit.doc(), variation), [(4, over::VOLUME)]);

    // The kick of the original is changed, and so is the note whose volume was overwritten.
    edit.set_cells(original, 0, vec![(0, loud(48, 127)), (4, loud(50, 127)), (10, loud(52, 127))]).unwrap();
    let expected = [(0, "48", Some(127)), (4, "50", Some(40)), (8, "64", Some(100)), (10, "52", Some(127))];
    assert_eq!(track(edit.doc(), variation), as_written(&expected), "it has the new note, at its own volume");

    // A note taken out of the original goes from the variation too.
    edit.set_cells(original, 0, vec![(8, Cell::default())]).unwrap();
    assert_eq!(track(edit.doc(), variation).iter().map(|cell| cell.0).collect::<Vec<_>>(), [0, 4, 10]);
}

#[test]
fn a_note_of_the_original_can_be_left_out_of_a_variation_and_comes_back_when_that_is_cleared() {
    let (mut edit, original, variation) = with_a_variation();
    edit.set_cells(variation, 0, vec![(4, Cell::default())]).unwrap();
    assert_eq!(track(edit.doc(), variation)[1], (4, "left out".to_string(), None), "its volume goes with it");
    assert_eq!(track(edit.doc(), original)[1], (4, "62".to_string(), Some(100)));

    // The original has another note there now: it is still left out.
    edit.set_cells(original, 0, vec![(4, loud(70, 100))]).unwrap();
    assert_eq!(track(edit.doc(), variation)[1].1, "left out");

    // A cell that is put back as the original has it is no overwrite any more.
    let ghost = edit.doc().pattern(original).unwrap().tracks[0].cells[&4];
    edit.set_cells(variation, 0, vec![(4, ghost)]).unwrap();
    assert_eq!(overwritten(edit.doc(), variation), []);
    assert_eq!(track(edit.doc(), variation), track(edit.doc(), original));
}

#[test]
fn the_settings_of_a_pattern_are_those_of_all_its_variations() {
    let (mut edit, original, variation) = with_a_variation();
    edit.set_cells(variation, 0, vec![(4, loud(65, 100))]).unwrap();

    // A change that is made in a variation is made to the pattern.
    edit.change_pattern(variation, |p| (p.name, p.rows, p.swing) = ("Groove".into(), 32, Some(20))).unwrap();
    for id in [original, variation] {
        let pattern = edit.doc().pattern(id).unwrap();
        assert_eq!((pattern.name.as_str(), pattern.rows, pattern.swing), ("Groove", 32, Some(20)));
    }
    assert_eq!(overwritten(edit.doc(), variation), [(4, over::NOTE)], "what it overwrote is still its own");

    // Twice the rows to the beat: the overwrite keeps its time, as the notes of the original do.
    let double = edit.doc().pattern(original).unwrap().with_rows_per_beat(8).0;
    edit.change_pattern(original, |p| *p = double).unwrap();
    let expected = [(0, "60", Some(100)), (8, "65", Some(100)), (16, "64", Some(100))];
    assert_eq!(track(edit.doc(), variation), as_written(&expected));
    assert_eq!(overwritten(edit.doc(), variation), [(8, over::NOTE)]);
}

#[test]
fn a_pattern_with_variations_is_shown_with_numbers_and_a_number_stays_with_its_variation() {
    let (mut edit, original, second) = with_a_variation();
    let names = |edit: &Edit| -> Vec<String> {
        edit.doc().patterns.iter().map(|pattern| edit.doc().pattern_name(pattern)).collect()
    };
    assert_eq!(names(&edit), ["Beat #1", "Beat #2"]);
    // A variation of a variation is another variation of the original.
    let third = edit.add_variation(second).unwrap();
    assert_eq!(edit.doc().pattern(third).unwrap().base, Some(original));
    assert_eq!(names(&edit), ["Beat #1", "Beat #2", "Beat #3"]);

    edit.change_pattern(original, |p| p.name = "Kit".into()).unwrap();
    assert_eq!(names(&edit), ["Kit #1", "Kit #2", "Kit #3"], "renaming the pattern renames them all");

    edit.remove_pattern(second).unwrap();
    assert_eq!(names(&edit), ["Kit #1", "Kit #3"], "deleting #2 does not turn #3 into #2");
    edit.remove_pattern(third).unwrap();
    assert_eq!(names(&edit), ["Kit"], "with only the original left, it has the plain name again");
}

/// The patterns the blocks of the first lane play, by the names they are shown by.
fn played(doc: &Document) -> Vec<String> {
    doc.lanes[0].blocks.iter().map(|block| doc.pattern_name(doc.pattern(block.pattern).unwrap())).collect()
}

#[test]
fn a_variation_that_is_deleted_leaves_its_original_in_the_song_and_an_original_takes_its_variations() {
    let (mut edit, original, variation) = with_a_variation();
    edit.add_block(original, 0, 4 * BEAT).unwrap();
    edit.add_block(variation, 4 * BEAT, 4 * BEAT).unwrap();
    assert_eq!(played(edit.doc()), ["Beat #1", "Beat #2"]);

    let mut without = Edit::new(edit.doc());
    without.remove_pattern(variation).unwrap();
    assert_eq!(played(without.doc()), ["Beat", "Beat"], "the block that played the variation plays the original");

    edit.remove_pattern(original).unwrap();
    assert_eq!(edit.doc().patterns.len(), 0, "the variation went with its original");
    assert_eq!(edit.doc().lanes[0].blocks.len(), 0);
}

#[test]
fn a_variation_can_be_made_a_pattern_of_its_own_with_every_ghost_note_made_real() {
    let (mut edit, original, variation) = with_a_variation();
    edit.set_cells(variation, 0, vec![(4, Cell::default()), (12, loud(67, 90))]).unwrap();
    edit.make_real(variation, "Fill").unwrap();
    let fill = edit.doc().pattern(variation).unwrap();
    assert_eq!((fill.name.as_str(), fill.base, fill.number), ("Fill", None, 0));
    let expected = [(0, "60", Some(100)), (8, "64", Some(100)), (12, "67", Some(90))];
    assert_eq!(track(edit.doc(), variation), as_written(&expected), "without the note that was left out");
    assert_eq!(overwritten(edit.doc(), variation), []);

    // It follows the original no longer.
    edit.set_cells(original, 0, vec![(0, loud(48, 127))]).unwrap();
    assert_eq!(track(edit.doc(), variation)[0], (0, "60".to_string(), Some(100)));
    assert_eq!(edit.doc().pattern_name(edit.doc().pattern(original).unwrap()), "Beat");
}

#[test]
fn a_row_put_into_the_original_or_taken_out_moves_what_its_variations_overwrote_below_it() {
    let (mut edit, original, variation) = with_a_variation();
    edit.set_cells(variation, 0, vec![(8, loud(64, 30)), (12, loud(67, 90))]).unwrap();

    // A row is put in at row 2: everything from there on is a row later.
    edit.shift_rows(original, 0, 2, 1).unwrap();
    let rows = |edit: &Edit, id: Id| track(edit.doc(), id).iter().map(|cell| cell.0).collect::<Vec<u32>>();
    assert_eq!(rows(&edit, original), [0, 5, 9]);
    assert_eq!(rows(&edit, variation), [0, 5, 9, 13]);
    assert_eq!(overwritten(edit.doc(), variation), [(9, over::VOLUME), (13, over::NOTE | over::VOLUME)]);

    // Row 5 is taken out: its note goes, and what is below comes up.
    edit.shift_rows(original, 0, 5, -1).unwrap();
    assert_eq!(rows(&edit, original), [0, 8]);
    assert_eq!(overwritten(edit.doc(), variation), [(8, over::VOLUME), (12, over::NOTE | over::VOLUME)]);

    // In a variation the notes that move are its own from then on, and where a note of the
    // original was, that note is left out.
    edit.shift_rows(variation, 0, 0, 1).unwrap();
    assert_eq!(rows(&edit, original), [0, 8]);
    let expected =
        [(0, "left out", None), (1, "60", Some(100)), (8, "left out", None), (9, "64", Some(30)), (13, "67", Some(90))];
    assert_eq!(track(edit.doc(), variation), as_written(&expected));
}

#[test]
fn only_what_a_variation_has_overwritten_is_saved_and_it_opens_as_it_was() {
    let (mut edit, _, variation) = with_a_variation();
    edit.set_cells(variation, 0, vec![(4, loud(62, 40)), (8, Cell::default())]).unwrap();
    let doc = edit.finish("Vary").0;

    let json = serde_json::to_value(&doc).unwrap();
    let saved = &json["patterns"][1];
    assert_eq!((&saved["base"], &saved["number"]), (&serde_json::json!(doc.patterns[0].id), &serde_json::json!(2)));
    let cells = saved["tracks"][0]["cells"].as_object().unwrap();
    assert_eq!(cells.keys().collect::<Vec<_>>(), ["4", "8"], "no ghost note is saved");
    assert_eq!(cells["4"], serde_json::json!({ "volume": 40, "over": 2 }), "of the cell, only the volume");
    assert_eq!(cells["8"], serde_json::json!({ "over": 3 }), "a note that is left out");

    let opened: Document = serde_json::from_value(json).unwrap();
    assert_eq!(opened, doc);
}

// ---- More than one effect in a row

/// An effect in the first effect column, and in the columns after it.
fn with_effects(first: Option<(char, u8)>, more: [Option<(char, u8)>; 3]) -> Cell {
    let effect = |(command, value): (char, u8)| Effect { command, value };
    Cell { effect: first.map(effect), more: more.map(|more| more.map(effect)), ..note(60) }
}

#[test]
fn a_cell_holds_an_effect_for_each_effect_column_and_gives_them_in_the_order_of_the_columns() {
    let cell = with_effects(Some(('G', 0)), [None, Some(('W', 3)), None]);
    let letters: Vec<char> = cell.effects().map(|effect| effect.command).collect();
    assert_eq!(letters, ['G', 'W'], "an empty column is passed over");
    assert_eq!(
        (cell.effect_at(0).unwrap().command, cell.effect_at(1), cell.effect_at(2).unwrap().value),
        ('G', None, 3)
    );
    assert_eq!(cell.effect_columns(), 3, "up to the last column with something in it");
    assert_eq!((note(60).effect_columns(), with_effects(Some(('G', 0)), [None; 3]).effect_columns()), (0, 1));

    // A cell with one effect is saved as it always was, and a second effect is saved beside it.
    let saved = |cell: &Cell| serde_json::to_value(cell).unwrap();
    let one = with_effects(Some(('G', 0)), [None; 3]);
    assert_eq!(saved(&one), serde_json::json!({ "note": { "On": 60 }, "effect": { "command": "G", "value": 0 } }));
    assert!(saved(&cell)["more"].is_array());
    assert_eq!(serde_json::from_value::<Cell>(saved(&cell)).unwrap(), cell);
}

#[test]
fn a_delay_command_in_any_effect_column_makes_its_note_late() {
    let (doc, pattern) = song(&[]);
    let row = BEAT / 4;
    let pattern = doc.pattern(pattern).unwrap();
    let late = with_effects(Some(('G', 0)), [None, Some(('Q', 128)), None]);
    assert_eq!(pattern.note_tick(2, &late, 0), 2 * row + row / 2);
}

#[test]
fn a_pattern_is_given_more_effect_columns_and_a_column_that_is_taken_away_takes_its_effects() {
    let (mut edit, original, variation) = with_a_variation();
    let columns = |edit: &Edit, pattern: Id| edit.doc().pattern(pattern).unwrap().more_effects;
    let cell =
        |edit: &Edit, pattern: Id, row: u32| edit.doc().pattern(pattern).unwrap().tracks[0].cells.get(&row).copied();
    edit.set_more_effects(variation, 2).unwrap();
    assert_eq!(
        (columns(&edit, original), columns(&edit, variation)),
        (2, 2),
        "a variation has the columns of its original"
    );

    // The original has an effect in each of its three columns, and one alone in a row with no note.
    let three = Cell { volume: Some(100), ..with_effects(Some(('G', 0)), [Some(('W', 2)), Some(('C', 64)), None]) };
    let alone = Cell { more: [None, Some(Effect { command: 'W', value: 1 }), None], ..Cell::default() };
    edit.set_cells(original, 0, vec![(0, three), (2, alone)]).unwrap();
    // The variation has its own effects in a row. They are overwritten together.
    let own = Cell { volume: Some(100), ..with_effects(Some(('G', 0)), [Some(('Y', 1)), Some(('C', 32)), None]) };
    edit.set_cells(variation, 0, vec![(0, own)]).unwrap();
    assert_eq!(overwritten(edit.doc(), variation), [(0, over::EFFECT)]);
    assert_eq!(cell(&edit, variation, 2), Some(alone), "and it has the rest from its original");

    // The third column is taken away, from the original and from the variation.
    edit.set_more_effects(original, 1).unwrap();
    assert_eq!((columns(&edit, original), columns(&edit, variation)), (1, 1));
    assert_eq!(cell(&edit, original, 0).unwrap().more, [Some(Effect { command: 'W', value: 2 }), None, None]);
    assert_eq!(cell(&edit, variation, 0).unwrap().more, [Some(Effect { command: 'Y', value: 1 }), None, None]);
    assert_eq!((cell(&edit, original, 2), cell(&edit, variation, 2)), (None, None), "a row with nothing left is empty");

    // No more than three columns after the first.
    edit.set_more_effects(original, 9).unwrap();
    assert_eq!(columns(&edit, original), 3);
}

#[test]
fn a_block_can_play_the_variations_of_its_pattern_in_turn() {
    let (mut edit, original, second) = with_a_variation();
    let third = edit.add_variation(original).unwrap();
    let block = edit.add_block(original, 0, 16 * BEAT).unwrap();
    let in_turn = |edit: &Edit| -> Vec<Id> {
        let (_, block) = edit.doc().block(block).unwrap();
        (0..6).map(|turn| edit.doc().pattern_in_turn(block, turn)).collect()
    };
    assert_eq!(in_turn(&edit), [original; 6], "a block with no order plays its pattern every time");

    // "1 1 2 3": it goes round again for as long as the block lasts.
    edit.change_block(block, |b| b.order[..4].copy_from_slice(&[1, 1, 2, 3])).unwrap();
    assert_eq!(in_turn(&edit), [original, original, second, third, original, original]);

    // A variation that is not there any more is played as the original.
    edit.remove_pattern(second).unwrap();
    assert_eq!(in_turn(&edit)[..4], [original, original, original, third]);
}

// ---- Chance and condition

#[test]
fn a_condition_names_the_times_round_that_its_cell_plays() {
    let third_of_four = Condition::Every { turn: 3, of: 4 };
    let names = [Condition::First.name(), third_of_four.name(), Condition::Fill.name()];
    assert_eq!(names, ["1ST", "3:4", "FIL"]);

    // The times round are counted from 0.
    let rounds = |condition: Condition| (0..8).filter(|round| condition.plays(*round, false)).collect::<Vec<i64>>();
    assert_eq!(rounds(Condition::First), [0]);
    assert_eq!(rounds(third_of_four), [2, 6]);
    assert_eq!(rounds(Condition::Every { turn: 2, of: 2 }), [1, 3, 5, 7]);
    assert!(rounds(Condition::Fill).is_empty(), "fill is not held");
    assert!(Condition::Fill.plays(5, true));
}

#[test]
fn a_chance_and_a_condition_are_saved_with_their_cell_and_an_older_cell_has_neither() {
    let cell = Cell { chance: Some(75), condition: Some(Condition::Every { turn: 2, of: 4 }), ..note(60) };
    let saved = serde_json::to_string(&cell).unwrap();
    assert_eq!(serde_json::from_str::<Cell>(&saved).unwrap(), cell);

    let older: Cell = serde_json::from_str(&serde_json::to_string(&note(60)).unwrap()).unwrap();
    assert_eq!((older.chance, older.condition), (None, None));
    assert!(!serde_json::to_string(&note(60)).unwrap().contains("chance"), "nothing is saved for a cell without");
}

// ---- Groups

/// A kick, a snare and a compressor they both feed. Returns (document, kick, snare, compressor).
fn drums() -> (Document, Id, Id, Id) {
    let mut edit = Edit::new(&Document::new("Test"));
    let kick = edit.add_module("noot.synth", "Kick", vec![0.5, 0.2], 0, [0.0, 0.0]);
    let snare = edit.add_module("noot.synth", "Snare", vec![0.5, 0.2], 0, [0.0, 120.0]);
    let bus = edit.add_module("noot.compressor", "Bus", vec![0.0], 0, [260.0, 60.0]);
    edit.add_link(LinkKind::Audio, (kick, 0), (bus, 0)).unwrap();
    edit.add_link(LinkKind::Audio, (snare, 0), (bus, 0)).unwrap();
    (edit.finish("Set up").0, kick, snare, bus)
}

fn inside(doc: &Document, group: Id) -> Vec<&str> {
    doc.members(group).map(|module| module.name.as_str()).collect()
}

/// The sound links of a document, each as the names of the two modules it joins. The output of
/// a group is named after its group: "out of Drums".
fn wires(doc: &Document) -> Vec<String> {
    let name = |id: Id| match doc.group_with_out(id) {
        Some(group) => format!("out of {}", doc.group(group).unwrap().name),
        None => doc.module(id).unwrap().name.clone(),
    };
    let sound = doc.links.iter().filter(|link| link.kind == LinkKind::Audio);
    let mut wires: Vec<String> = sound.map(|link| format!("{} > {}", name(link.from), name(link.to))).collect();
    wires.sort();
    wires
}

#[test]
fn a_group_is_made_with_an_output_and_the_sound_that_left_it_goes_through_that() {
    let (before, kick, snare, bus) = drums();
    assert_eq!(wires(&before), ["Kick > Bus", "Snare > Bus"]);
    let mut edit = Edit::new(&before);
    let group = edit.add_group("Drums", &[kick, snare]).unwrap();
    let (doc, _) = edit.finish("Group");

    let made = doc.group(group).unwrap();
    assert_eq!((made.name.as_str(), made.parent, made.kept_open, made.split), ("Drums", None, false, false));
    assert_eq!(made.pos, [0.0, 0.0], "it is put where the first module in it is");
    assert_eq!(inside(&doc, group), ["Kick", "Snare"], "the output is part of the group, not a module that was put in");
    assert_eq!(doc.module(bus).unwrap().group, None);

    let out = doc.module(doc.out_of(group).unwrap()).unwrap();
    assert_eq!((out.kind.as_str(), out.name.as_str(), out.group), (GROUP_OUT, "Out", Some(group)));
    assert!(out.pos[0] > doc.module(kick).unwrap().pos[0], "to the right of what is in the group");
    assert_eq!(wires(&doc), ["Kick > out of Drums", "Snare > out of Drums", "out of Drums > Bus"]);
    assert!(Edit::new(&doc).add_group("Nothing", &[]).is_err());
}

#[test]
fn a_link_that_is_led_to_the_output_of_a_group_keeps_what_was_set_on_it() {
    let (before, kick, snare, bus) = drums();
    let mut edit = Edit::new(&before);
    let quiet = before.links.iter().find(|link| link.from == kick).unwrap().id;
    edit.change_link(quiet, |link| (link.volume, link.pan) = (-6.0, 0.25)).unwrap();
    let group = edit.add_group("Drums", &[kick, snare]).unwrap();
    let (doc, _) = edit.finish("Group");
    let out = doc.out_of(group).unwrap();
    let set = |from: Id, to: Id| {
        let link = doc.links.iter().find(|link| (link.from, link.to) == (from, to)).unwrap();
        (link.volume, link.pan)
    };
    assert_eq!(set(kick, out), (-6.0, 0.25));
    assert_eq!((set(snare, out), set(out, bus)), ((0.0, 0.0), (0.0, 0.0)), "and the way on changes nothing");
}

#[test]
fn what_is_in_a_group_is_linked_only_to_what_is_in_the_group_and_to_its_output() {
    let (doc, kick, snare, bus) = drums();
    let mut edit = Edit::new(&doc);
    let group = edit.add_group("Drums", &[kick, snare]).unwrap();
    let out = edit.doc().out_of(group).unwrap();
    let lfo = edit.add_module("noot.lfo", "Wobble", vec![0.5], 0, [0.0; 2]);
    edit.move_to_group(lfo, Some(group)).unwrap();

    let refused = edit.add_link(LinkKind::Audio, (kick, 0), (bus, 1)).unwrap_err();
    assert_eq!(refused, "Kick is in Drums: link it to the output of the group, and the output to Bus");
    let refused = edit.add_link(LinkKind::Note, (kick, 0), (bus, 0)).unwrap_err();
    assert_eq!(refused, "Kick is in Drums: it plays and moves only what is in the group");
    assert!(edit.add_link(LinkKind::Control, (lfo, 0), (bus, 0)).is_err());
    // Inside the group all of these are free, and so is what comes into the group.
    edit.add_link(LinkKind::Note, (kick, 0), (snare, 0)).unwrap();
    edit.add_link(LinkKind::Control, (lfo, 0), (snare, 0)).unwrap();
    edit.add_link(LinkKind::Audio, (bus, 0), (snare, 0)).unwrap();

    // The output takes only the sound of what is in its group, and sends it only outside.
    let refused = edit.add_link(LinkKind::Audio, (bus, 0), (out, 0)).unwrap_err();
    assert_eq!(refused, "Only the sound of what is in Drums goes to its output");
    assert!(edit.add_link(LinkKind::Note, (kick, 0), (out, 0)).is_err());
    let refused = edit.add_link(LinkKind::Audio, (out, 0), (kick, 0)).unwrap_err();
    assert_eq!(refused, "The output of Drums goes to what is outside the group");
    edit.add_link(LinkKind::Audio, (out, 0), (bus, 1)).unwrap();
}

#[test]
fn two_modules_of_a_group_that_went_to_different_places_both_go_to_both() {
    let (before, kick, snare, _) = drums();
    let mut edit = Edit::new(&before);
    let echo = edit.add_module("noot.delay", "Echo", vec![0.5], 0, [260.0, 200.0]);
    let to_bus = before.links.iter().find(|link| link.from == snare).unwrap().id;
    edit.remove_link(to_bus).unwrap();
    edit.add_link(LinkKind::Audio, (snare, 0), (echo, 0)).unwrap();
    assert_eq!(wires(edit.doc()), ["Kick > Bus", "Snare > Echo"]);
    edit.add_group("Drums", &[kick, snare]).unwrap();
    let after = ["Kick > out of Drums", "Snare > out of Drums", "out of Drums > Bus", "out of Drums > Echo"];
    assert_eq!(wires(edit.doc()), after);
}

#[test]
fn a_second_link_of_a_module_keeps_what_was_set_on_it_on_the_way_from_the_output() {
    let (before, kick, snare, _) = drums();
    let mut edit = Edit::new(&before);
    let echo = edit.add_module("noot.delay", "Echo", vec![0.5], 0, [260.0, 200.0]);
    let send = edit.add_link(LinkKind::Audio, (kick, 0), (echo, 0)).unwrap();
    let gate = Some(Gate { level: -40.0, release: 100.0 });
    edit.change_link(send, |link| (link.volume, link.gate) = (-9.0, gate)).unwrap();
    let group = edit.add_group("Drums", &[kick, snare]).unwrap();
    let doc = edit.doc();
    let out = doc.out_of(group).unwrap();
    let link = |from: Id, to: Id| doc.links.iter().find(|link| (link.from, link.to) == (from, to)).unwrap();
    assert_eq!((link(kick, out).volume, link(kick, out).gate), (0.0, None), "as its link with nothing on it was");
    assert_eq!((link(out, echo).volume, link(out, echo).gate), (-9.0, gate));
}

#[test]
fn taking_a_group_apart_links_its_modules_straight_to_where_its_output_went() {
    let (before, kick, snare, _) = drums();
    let mut edit = Edit::new(&before);
    let group = edit.add_group("Drums", &[kick, snare]).unwrap();
    let out = edit.doc().out_of(group).unwrap();
    let (into, onward) = {
        let link = |from: Id| edit.doc().links.iter().find(|link| link.from == from).unwrap().id;
        (link(kick), link(out))
    };
    edit.change_link(into, |link| (link.volume, link.pan) = (-6.0, -0.5)).unwrap();
    edit.change_link(onward, |link| (link.volume, link.pan) = (-3.0, 0.25)).unwrap();

    edit.remove_group(group).unwrap();
    let doc = edit.doc();
    assert_eq!(wires(doc), ["Kick > Bus", "Snare > Bus"]);
    assert!(doc.module(out).is_none() && doc.modules.iter().all(|module| module.kind != GROUP_OUT));
    let of_kick = doc.links.iter().find(|link| link.from == kick).unwrap();
    assert_eq!((of_kick.volume, of_kick.pan), (-9.0, -0.25), "as loud and as far to a side as the two links together");
}

#[test]
fn the_output_of_a_group_goes_with_its_group_and_not_by_itself() {
    let (before, kick, snare, _) = drums();
    let mut edit = Edit::new(&before);
    let group = edit.add_group("Drums", &[kick, snare]).unwrap();
    let out = edit.doc().out_of(group).unwrap();
    let refused = edit.remove_module(out).unwrap_err();
    assert_eq!(refused, "The output of a group goes when the group does: delete the group, or take it apart");
    assert_eq!(edit.move_to_group(out, None).unwrap_err(), "The output of a group stays in its group");

    // A group with nothing in it but its output goes, and the output with it.
    edit.remove_module(kick).unwrap();
    assert!(edit.doc().group(group).is_some() && edit.doc().module(out).is_some());
    edit.remove_module(snare).unwrap();
    assert!(edit.doc().group(group).is_none() && edit.doc().module(out).is_none());
    assert_eq!(wires(edit.doc()), [] as [&str; 0]);
}

#[test]
fn the_output_of_a_group_inside_a_group_goes_to_the_output_of_the_one_around_it() {
    let (before, kick, snare, _) = drums();
    let mut edit = Edit::new(&before);
    let inner = edit.add_group("Low", &[kick]).unwrap();
    edit.add_group("Drums", &[inner, snare]).unwrap();
    let after = ["Kick > out of Low", "Snare > out of Drums", "out of Drums > Bus", "out of Low > out of Drums"];
    assert_eq!(wires(edit.doc()), after);
}

#[test]
fn a_module_that_is_taken_out_of_a_group_goes_on_to_where_the_output_went() {
    let (before, kick, snare, _) = drums();
    let mut edit = Edit::new(&before);
    edit.add_group("Drums", &[kick, snare]).unwrap();
    edit.move_to_group(kick, None).unwrap();
    assert_eq!(wires(edit.doc()), ["Kick > Bus", "Snare > out of Drums", "out of Drums > Bus"]);
}

#[test]
fn a_module_that_is_put_into_the_group_that_fed_it_is_fed_from_inside_the_group() {
    let (before, kick, snare, bus) = drums();
    let mut edit = Edit::new(&before);
    let card = edit.add_module("noot.out", "Main out", vec![0.0], 0, [600.0, 0.0]);
    edit.add_link(LinkKind::Audio, (bus, 0), (card, 0)).unwrap();
    let group = edit.add_group("Drums", &[kick, snare]).unwrap();
    assert_eq!(
        wires(edit.doc()),
        ["Bus > Main out", "Kick > out of Drums", "Snare > out of Drums", "out of Drums > Bus"]
    );
    edit.move_to_group(bus, Some(group)).unwrap();
    assert_eq!(wires(edit.doc()), ["Bus > out of Drums", "Kick > Bus", "Snare > Bus", "out of Drums > Main out"]);
}

#[test]
fn a_group_can_be_inside_a_group() {
    let (doc, kick, snare, bus) = drums();
    let mut edit = Edit::new(&doc);
    let hits = edit.add_group("Hits", &[kick, snare]).unwrap();
    let drums = edit.add_group("Drums", &[hits, bus]).unwrap();
    let (doc, _) = edit.finish("Group");

    assert_eq!(doc.group(hits).unwrap().parent, Some(drums));
    assert_eq!(doc.groups_of(kick), [hits, drums], "from the innermost out");
    assert_eq!(inside(&doc, drums), ["Kick", "Snare", "Bus"], "with what is in the groups inside it");
    assert_eq!(inside(&doc, hits), ["Kick", "Snare"]);

    // What goes into a group together is in the same group to start with.
    let refused = Edit::new(&doc).add_group("Mixed", &[kick, bus]).unwrap_err();
    assert_eq!(refused, "what goes into a group must be in the same group to start with");
    // A group made inside a group stays inside it.
    let mut edit = Edit::new(&doc);
    let one = edit.add_group("One", &[kick]).unwrap();
    assert_eq!(edit.doc().group(one).unwrap().parent, Some(hits));
}

#[test]
fn a_group_that_is_taken_away_leaves_what_was_in_it_in_the_group_around_it() {
    let (doc, kick, snare, bus) = drums();
    let mut edit = Edit::new(&doc);
    let hits = edit.add_group("Hits", &[kick, snare]).unwrap();
    let drums = edit.add_group("Drums", &[hits, bus]).unwrap();
    edit.remove_group(hits).unwrap();
    let (doc, _) = edit.finish("Ungroup");

    assert!(doc.group(hits).is_none());
    assert_eq!(doc.module(kick).unwrap().group, Some(drums));
    assert_eq!(inside(&doc, drums), ["Kick", "Snare", "Bus"]);
}

#[test]
fn a_group_has_one_lane_in_the_song_until_it_is_split_out() {
    let (doc, kick, snare, bus) = drums();
    let mut edit = Edit::new(&doc);
    let hits = edit.add_group("Hits", &[kick, snare]).unwrap();
    let drums = edit.add_group("Drums", &[hits, bus]).unwrap();
    assert_eq!(edit.doc().lane_group(kick), Some(drums));

    // Split out, what is inside has lanes of its own: the group inside it has one.
    edit.change_group(drums, |group| group.split = true).unwrap();
    assert_eq!((edit.doc().lane_group(kick), edit.doc().lane_group(bus)), (Some(hits), None));
    edit.change_group(hits, |group| group.split = true).unwrap();
    assert_eq!(edit.doc().lane_group(kick), None);
}

#[test]
fn a_module_that_goes_takes_its_knobs_off_the_group_and_the_last_one_takes_the_group() {
    let (doc, kick, snare, _) = drums();
    let mut edit = Edit::new(&doc);
    let group = edit.add_group("Drums", &[kick, snare]).unwrap();
    let shown = vec![ParamRef { module: kick, param: 0 }, ParamRef { module: snare, param: 1 }];
    edit.change_group(group, |group| group.shown = shown).unwrap();

    edit.remove_module(kick).unwrap();
    assert_eq!(edit.doc().group(group).unwrap().shown, [ParamRef { module: snare, param: 1 }]);
    // Taken out of the group, the snare leaves it empty.
    edit.move_to_group(snare, None).unwrap();
    assert!(edit.doc().groups.is_empty());
    assert_eq!(edit.doc().module(snare).unwrap().group, None);
}

#[test]
fn a_module_can_be_put_into_a_group_that_is_there() {
    let (doc, kick, snare, bus) = drums();
    let mut edit = Edit::new(&doc);
    let group = edit.add_group("Drums", &[kick, snare]).unwrap();
    edit.move_to_group(bus, Some(group)).unwrap();
    assert_eq!(inside(edit.doc(), group), ["Kick", "Snare", "Bus"]);
    assert!(edit.move_to_group(bus, Some(group + 100)).is_err());
}

#[test]
fn a_group_can_be_put_into_another_and_taken_out_but_not_into_itself() {
    let (doc, kick, snare, bus) = drums();
    let mut edit = Edit::new(&doc);
    let drums = edit.add_group("Drums", &[kick, snare]).unwrap();
    let all = edit.add_group("All", &[bus]).unwrap();
    edit.move_to_group(drums, Some(all)).unwrap();
    assert_eq!(edit.doc().group(drums).unwrap().parent, Some(all));
    assert_eq!(edit.doc().members(all).count(), 3);
    assert_eq!(edit.move_to_group(all, Some(drums)), Err("a group cannot go into itself".into()));
    assert!(edit.move_to_group(all, Some(all)).is_err());

    edit.move_to_group(drums, None).unwrap();
    assert_eq!(edit.doc().group(drums).unwrap().parent, None);
    assert_eq!(inside(edit.doc(), all), ["Bus"]);
    // With nothing but a group in it, the outer one goes when that is taken out.
    edit.move_to_group(drums, Some(all)).unwrap();
    edit.remove_module(bus).unwrap();
    edit.move_to_group(drums, None).unwrap();
    assert!(edit.doc().group(all).is_none() && edit.doc().members(drums).count() == 2);
}

#[test]
fn a_group_that_is_taken_out_takes_the_patterns_of_the_outer_group_along_if_it_alone_plays_them() {
    let (doc, kick, snare, bus) = drums();
    for others_play in [false, true] {
        let mut edit = Edit::new(&doc);
        let drums = edit.add_group("Drums", &[kick, snare]).unwrap();
        let all = edit.add_group("All", &[drums, bus]).unwrap();
        let players = if others_play { vec![kick, snare, bus] } else { vec![kick, snare] };
        players.iter().for_each(|id| edit.set_plays(*id, Plays::Part(all)).unwrap());
        let pattern = edit.add_pattern(all, "Beat", 16, 4, 1).unwrap();
        edit.move_to_group(drums, None).unwrap();
        let doc = edit.doc();
        let plays = [kick, snare, bus].map(|id| doc.part_of(id));
        match others_play {
            // The kick has the pattern now, and the snare goes on playing it.
            false => assert_eq!((doc.pattern(pattern).unwrap().module, &plays[..2]), (kick, &[Some(kick); 2][..])),
            true => {
                assert_eq!((doc.pattern(pattern).unwrap().module, plays), (all, [Some(kick), Some(snare), Some(all)]))
            }
        }
    }
}

// ---- Whose part a module plays

/// The kick and the snare in a group whose patterns play both, with one pattern that has a
/// variation, and a block for each of the two. Gives the group and the pattern.
fn a_group_with_patterns() -> (Document, Id, Id, Id, Id) {
    let (doc, kick, snare, _) = drums();
    let mut edit = Edit::new(&doc);
    let group = edit.add_group("Drums", &[kick, snare]).unwrap();
    edit.set_plays(kick, Plays::Part(group)).unwrap();
    edit.set_plays(snare, Plays::Part(group)).unwrap();
    let beat = edit.add_pattern(group, "Beat", 16, 4, 1).unwrap();
    let varied = edit.add_variation(beat).unwrap();
    edit.set_looped(group, Some(varied)).unwrap();
    edit.add_block(beat, 0, 100).unwrap();
    edit.add_block(varied, 100, 100).unwrap();
    (edit.finish("Group").0, kick, snare, group, beat)
}

#[test]
fn a_module_plays_its_own_part_or_that_of_another_or_of_a_group_or_none() {
    let (doc, kick, snare, group, _) = a_group_with_patterns();
    assert_eq!((doc.part_of(kick), doc.part_of(snare), doc.part_of(group)), (Some(group), Some(group), Some(group)));
    let mut edit = Edit::new(&doc);
    edit.set_plays(kick, Plays::Own).unwrap();
    edit.set_plays(snare, Plays::Part(kick)).unwrap();
    assert_eq!((edit.doc().part_of(kick), edit.doc().part_of(snare)), (Some(kick), Some(kick)));
    // Where the other plays the part of a third, it is the part of that one.
    edit.set_plays(kick, Plays::Part(group)).unwrap();
    assert_eq!(edit.doc().part_of(snare), Some(group));
    edit.set_plays(kick, Plays::Nothing).unwrap();
    assert_eq!((edit.doc().part_of(kick), edit.doc().part_of(snare)), (None, None));

    // Two modules cannot play the parts of each other, and there must be something to play.
    assert!(edit.set_plays(kick, Plays::Part(snare)).is_err());
    assert!(edit.set_plays(kick, Plays::Part(kick)).is_err());
    assert!(edit.set_plays(kick, Plays::Part(999)).is_err());
}

#[test]
fn a_ring_of_parts_that_a_file_came_with_is_refused_too_and_does_not_hold_the_program_up() {
    let (mut doc, kick, snare, bus) = drums();
    // No edit makes this: the kick plays the part of the snare, and the snare that of the kick.
    for (module, other) in [(kick, snare), (snare, kick)] {
        let at = doc.modules.iter().position(|m| m.id == module).unwrap();
        std::sync::Arc::make_mut(&mut doc.modules[at]).plays = Plays::Part(other);
    }
    let mut edit = Edit::new(&doc);
    assert!(edit.set_plays(bus, Plays::Part(kick)).is_err());
    assert_eq!(edit.doc().module(bus).unwrap().plays, Plays::Own);
}

#[test]
fn a_group_that_goes_leaves_its_patterns_to_the_first_module_that_plays_them() {
    let (doc, kick, snare, group, beat) = a_group_with_patterns();
    let mut edit = Edit::new(&doc);
    edit.remove_group(group).unwrap();
    let after = edit.doc();
    assert!(after.patterns.iter().all(|pattern| pattern.module == kick));
    assert_eq!(after.module(kick).unwrap().pattern, doc.group(group).unwrap().pattern, "it loops the same one");
    assert_eq!(after.module(snare).unwrap().plays, Plays::Part(kick));
    let lanes: Vec<(Id, usize)> = after.lanes.iter().map(|lane| (lane.module, lane.blocks.len())).collect();
    assert_eq!(lanes, [(kick, 2)]);
    assert_eq!(after.pattern(beat).unwrap().name, "Beat");
}

#[test]
fn a_pattern_is_moved_with_its_variations_and_its_blocks_to_the_lane_of_the_other_part() {
    let (doc, kick, _, group, beat) = a_group_with_patterns();
    let mut edit = Edit::new(&doc);
    // Asked for by its variation, it is the whole family that moves.
    let varied = doc.variations(beat).next().unwrap().id;
    edit.move_pattern(varied, kick).unwrap();
    let after = edit.doc();
    assert!(after.patterns.iter().all(|pattern| pattern.module == kick));
    assert_eq!((after.looped(group), after.looped(kick)), (None, Some(varied)));
    let blocks = |of: Id| after.lanes.iter().find(|lane| lane.module == of).map_or(0, |lane| lane.blocks.len());
    assert_eq!((blocks(group), blocks(kick)), (0, 2));
}

#[test]
fn a_pattern_with_lines_drawn_in_it_stays_with_its_module() {
    let (doc, kick, _, _, beat) = a_group_with_patterns();
    let mut edit = Edit::new(&doc);
    edit.change_pattern(beat, |pattern| pattern.lines.push(Line { param: 0, points: vec![(0, 0.5)] })).unwrap();
    let why = "a pattern with lines drawn in it is for the settings of its own module";
    assert_eq!(edit.move_pattern(beat, kick).unwrap_err(), why);
    assert_eq!(edit.copy_pattern_to(beat, kick, "Beat").unwrap_err(), why);
}

#[test]
fn groups_are_saved_with_the_document_and_grouping_can_be_undone() {
    let (before, kick, snare, _) = drums();
    let mut history = History::default();
    let doc = edit(&before, &mut history, "Group", |e| {
        e.add_group("Drums", &[kick, snare]).unwrap();
    });
    let json = serde_json::to_string(&doc).unwrap();
    assert_eq!(serde_json::from_str::<Document>(&json).unwrap(), doc);

    // A document from before there were groups has none.
    let older = serde_json::to_string(&before).unwrap().replace(",\"groups\":[]", "");
    assert!(!older.contains("groups"));
    assert_eq!(serde_json::from_str::<Document>(&older).unwrap(), before);

    let undone = history.undo(&doc).unwrap();
    assert_eq!((&undone.groups, &undone.modules), (&before.groups, &before.modules));
}

// ---- Polymeter and fit

#[test]
fn a_pattern_that_is_fitted_plays_its_own_beats_in_the_time_of_other_beats_of_the_song() {
    let (doc, _, _, _, pattern) = small_project();
    let mut edit = Edit::new(&doc);
    // Three beats, four rows to the beat, played in the time of four beats of the song.
    edit.change_pattern(pattern, |p| (p.rows, p.fit) = (12, Some((3, 4)))).unwrap();
    let fitted = edit.doc().pattern(pattern).unwrap().clone();
    assert_eq!(fitted.length(), 4 * BEAT, "three against four");
    assert_eq!((fitted.beat(), fitted.bar()), (4 * BEAT / 3, 16 * BEAT / 3), "its own beat and its bar of 4/4");
    assert_eq!(fitted.row_start(4), 4 * BEAT / 3, "the second beat of the pattern");
    assert_eq!(fitted.note_tick(6, &note(60), 0), 2 * BEAT, "half way through the pattern is half way");
    assert_eq!((fitted.row_at(2 * BEAT), fitted.row_at(2 * BEAT - 1)), (6, 5));
    // Swing is a share of a pair of rows of the pattern, whatever the pattern is fitted to.
    let pair = 2 * BEAT / 3;
    assert_eq!(fitted.note_tick(1, &note(60), 25), pair / 2 + pair / 4);

    // A pattern that is not fitted is as it always was.
    let plain = doc.pattern(pattern).unwrap();
    assert_eq!((plain.fit, plain.beat(), plain.bar(), plain.row_at(BEAT)), (None, BEAT, 4 * BEAT, 4));
}

#[test]
fn the_fit_of_a_pattern_is_shared_by_its_variations_and_saved_and_an_older_pattern_has_none() {
    let (doc, _, _, _, pattern) = small_project();
    let mut edit = Edit::new(&doc);
    let variation = edit.add_variation(pattern).unwrap();
    edit.change_pattern(variation, |p| p.fit = Some((3, 4))).unwrap();
    for id in [pattern, variation] {
        assert_eq!(edit.doc().pattern(id).unwrap().fit, Some((3, 4)));
    }
    let fitted = edit.finish("Fit").0;
    let json = serde_json::to_string(&fitted).unwrap();
    assert!(json.contains("\"fit\":[3,4]"));
    assert_eq!(serde_json::from_str::<Document>(&json).unwrap(), fitted);

    let older = serde_json::to_string(&doc).unwrap();
    assert!(!older.contains("fit") && !older.contains("restart"), "nothing is written where there is none");
    assert_eq!(serde_json::from_str::<Document>(&older).unwrap(), doc);
}

/// A song in 4/4 with a pattern of three and a half beats (7/8) in a block of four bars.
fn seven_eight() -> (Document, Id, Id) {
    let (doc, pattern) = song(&[]);
    let mut edit = Edit::new(&doc);
    edit.change_pattern(pattern, |p| (p.rows, p.rows_per_beat, p.time_signature) = (7, 2, (7, 8))).unwrap();
    let block = edit.add_block(pattern, 0, 16 * BEAT).unwrap();
    (edit.finish("Seven eight").0, pattern, block)
}

#[test]
fn a_pattern_that_drifts_against_the_bars_says_after_how_many_bars_it_lines_up_again() {
    let (doc, pattern, block) = seven_eight();
    let lines_up = |doc: &Document| doc.lines_up(doc.block(block).unwrap().1);
    assert_eq!(lines_up(&doc), Some(7), "seven bars of 4/4 are eight times round a pattern of 7/8");

    // A pattern of a whole number of bars does not drift, and nor does one that fits a
    // whole number of times into a bar.
    let with_rows = |rows: u32| {
        let mut edit = Edit::new(&doc);
        edit.change_pattern(pattern, |p| p.rows = rows).unwrap();
        edit.finish("Rows").0
    };
    assert_eq!((lines_up(&with_rows(16)), lines_up(&with_rows(4)), lines_up(&with_rows(2))), (None, None, None));
    assert_eq!(lines_up(&with_rows(12)), Some(3), "six beats: twice round in three bars");

    // Three against four is as long as a bar. Three beats in the time of two are not.
    let fitted = |fit| {
        let mut edit = Edit::new(&doc);
        edit.change_pattern(pattern, |p| (p.rows, p.fit) = (6, Some(fit))).unwrap();
        edit.finish("Fit").0
    };
    assert_eq!((lines_up(&fitted((3, 4))), lines_up(&fitted((3, 2)))), (None, None));
    assert_eq!(lines_up(&fitted((3, 5))), Some(5), "five beats of the song: four times round in five bars");
}

#[test]
fn a_block_that_starts_its_pattern_again_on_the_bar_is_a_run_from_each_of_those_bars() {
    let (doc, _, block) = seven_eight();
    let runs = |doc: &Document| doc.runs(doc.block(block).unwrap().1);
    assert_eq!(runs(&doc), [(0, 16 * BEAT, 0)], "left to drift, it goes round from where the block starts");

    let change = |doc: &Document, change: &dyn Fn(&mut noot_doc::Block)| {
        let mut edit = Edit::new(doc);
        edit.change_block(block, change).unwrap();
        edit.finish("Block").0
    };
    // Every bar: each bar is a new time round, so the origin of each run is a whole number
    // of times round before it. The pattern is three and a half beats long.
    let every_bar = change(&doc, &|b| b.restart = 1);
    let round = 7 * BEAT / 2;
    let run = |bar: i64| (bar * 4 * BEAT, (bar + 1) * 4 * BEAT, bar * 4 * BEAT - 2 * bar * round);
    assert_eq!(runs(&every_bar), [run(0), run(1), run(2), run(3)], "two times round start in each bar");
    assert_eq!(every_bar.lines_up(every_bar.block(block).unwrap().1), None, "it does not drift");

    // Every two bars, in a block that starts in the middle of a bar and a beat into its pattern.
    let later = change(&doc, &|b| (b.restart, b.start, b.length, b.offset) = (2, 2 * BEAT, 10 * BEAT, BEAT));
    assert_eq!(runs(&later), [(2 * BEAT, 8 * BEAT, BEAT), (8 * BEAT, 12 * BEAT, 8 * BEAT - 2 * round)]);

    // The bars are those of the song: after a change to 3/4 they are three beats long.
    let mut edit = Edit::new(&every_bar);
    edit.add_change(8 * BEAT, ChangeTo::Signature(3, 4)).unwrap();
    let starts: Vec<i64> = runs(&edit.finish("Signature").0).iter().map(|(start, ..)| start / BEAT).collect();
    assert_eq!(starts, [0, 4, 8, 11, 14]);
}

/// The small project with an automation track for the second setting of its synth: 0.2 at
/// the start of the song, and 0.8 from beat 8 on. Returns (document, synth, pattern, track).
fn with_automation() -> (Document, Id, Id, Id) {
    let (doc, synth, .., pattern) = small_project();
    let mut edit = Edit::new(&doc);
    let track = edit.add_automation(synth, 1, vec![(8 * BEAT, 0.8), (0, 0.2)]).unwrap();
    (edit.finish("Automation").0, synth, pattern, track)
}

/// The corners of the first automation track, in beats, with the knob in hundredths.
fn corners(doc: &Document) -> Vec<(f64, i32)> {
    let beats = |tick: i64| (tick as f64 / BEAT as f64 * 100.0).round() / 100.0;
    doc.automation[0].line.points.iter().map(|(tick, knob)| (beats(*tick), (knob * 100.0).round() as i32)).collect()
}

#[test]
fn an_automation_track_is_a_line_across_the_song_for_one_setting_and_undo_takes_it_back() {
    let (doc, synth, ..) = small_project();
    let mut history = History::default();
    let with = edit(&doc, &mut history, "Automation", |e| {
        e.add_automation(synth, 1, vec![(8 * BEAT, 0.8), (0, 0.2)]).unwrap();
    });
    let track = with.automation_of(synth, 1).expect("the track of the setting");
    assert_eq!(track.line.points, [(0, 0.2), (8 * BEAT, 0.8)], "the corners are in the order of the song");
    assert_eq!(track.line.at(4 * BEAT), Some(0.5), "the line is straight from corner to corner");
    assert_eq!(track.line.at(20 * BEAT), Some(0.8), "and level after the last");
    assert_eq!(with.automation_of(synth, 0), None);

    // A setting has one track, and a track is of a module that is there.
    let mut again = Edit::new(&with);
    assert_eq!(
        again.add_automation(synth, 1, vec![(0, 0.5)]),
        Err("this setting has an automation track already".into())
    );
    assert!(again.add_automation(999, 0, vec![(0, 0.5)]).is_err());

    let saved = serde_json::to_string(&with).unwrap();
    assert_eq!(serde_json::from_str::<Document>(&saved).unwrap(), with);
    let back = history.undo(&with).unwrap();
    assert!(back.automation.is_empty());
    assert_eq!(history.redo(&back).unwrap(), with);
}

#[test]
fn the_corners_of_an_automation_track_stay_in_the_song_and_on_the_knob() {
    let (doc, .., track) = with_automation();
    let mut edit = Edit::new(&doc);
    edit.set_automation(track, vec![(4 * BEAT, 1.5), (-BEAT, -0.5), (4 * BEAT, 0.6)]).unwrap();
    assert_eq!(corners(edit.doc()), [(0.0, 0), (4.0, 60)], "of two corners at one place the later one stays");
    assert_eq!(edit.set_automation(track, Vec::new()), Err("an automation track has a corner at least".into()));
    edit.remove_automation(track).unwrap();
    assert!(edit.doc().automation.is_empty());
}

#[test]
fn removing_a_module_takes_its_automation_tracks_with_it() {
    let (doc, synth, ..) = with_automation();
    let mut edit = Edit::new(&doc);
    edit.remove_module(synth).unwrap();
    assert!(edit.doc().automation.is_empty());
}

#[test]
fn putting_time_in_and_taking_it_out_moves_the_corners_of_an_automation_track() {
    let (doc, ..) = with_automation();
    // Two beats go in at beat 4, where the line is half way up: it is level through them.
    let mut edit = Edit::new(&doc);
    edit.insert_time(4 * BEAT, 2 * BEAT).unwrap();
    assert_eq!(corners(edit.doc()), [(0.0, 20), (4.0, 50), (6.0, 50), (10.0, 80)]);

    // Those two beats come out again, and the line is as it was.
    edit.remove_time(4 * BEAT, 6 * BEAT).unwrap();
    assert_eq!(edit.doc().automation[0].line.at(2 * BEAT), doc.automation[0].line.at(2 * BEAT));
    assert_eq!(edit.doc().automation[0].line.at(6 * BEAT), doc.automation[0].line.at(6 * BEAT));

    // Beats 2 to 6 come out of the rise: the line steps from where it was to where it goes on.
    let mut edit = Edit::new(&doc);
    edit.remove_time(2 * BEAT, 6 * BEAT).unwrap();
    assert_eq!(corners(edit.doc()), [(0.0, 20), (2.0, 35), (2.0, 65), (4.0, 80)]);
}

#[test]
fn a_copy_of_a_stretch_of_the_song_takes_its_automation_with_it() {
    let (doc, ..) = with_automation();
    // Beats 4 to 8, the second half of the rise, copied to beat 12, where the line is level.
    let mut edit = Edit::new(&doc);
    edit.copy_time(4 * BEAT, 8 * BEAT, 12 * BEAT).unwrap();
    let line = &edit.doc().automation[0].line;
    let at = |beat: i64| (line.at(beat * BEAT).unwrap() * 100.0).round() as i32;
    assert_eq!([at(0), at(4), at(8), at(11)], [20, 50, 80, 80], "what was before the copy is as it was");
    assert_eq!([at(12), at(14), at(16)], [50, 65, 80], "the copy rises as the stretch did");
    assert_eq!(at(20), 80, "and what was after it is as it was, four beats later");
}

#[test]
fn clearing_the_song_takes_out_every_block_and_every_automation_track_and_nothing_else() {
    let (doc, synth, pattern, _) = with_automation();
    let mut history = History::default();
    let song = edit(&doc, &mut history, "Song", |e| {
        e.add_block(pattern, 0, 16 * BEAT).unwrap();
        e.add_marker(16 * BEAT, "Chorus").unwrap();
        e.add_change(16 * BEAT, ChangeTo::Tempo(140.0)).unwrap();
    });
    let cleared = edit(&song, &mut history, "Clear", |e| e.clear_song().unwrap());
    assert!(cleared.automation.is_empty() && cleared.lanes.iter().all(|lane| lane.blocks.is_empty()));
    assert!(cleared.pattern(pattern).is_some() && cleared.module(synth).is_some());
    assert_eq!((cleared.markers.len(), cleared.changes.len()), (1, 1), "the markers and the changes stay");
    assert_eq!(history.undo(&cleared).unwrap(), song);
}

// ---- A module that becomes another version of itself

/// The small project with a second input on its output, and with one of everything that
/// points at a setting of its synth, for each of the two settings of the synth. A modulator
/// moves both. Returns (document, synth, output, modulator).
fn with_all_that_points_at_a_setting() -> (Document, Id, Id, Id) {
    let (doc, synth, out, _, pattern) = small_project();
    let mut edit = Edit::new(&doc);
    let lfo = edit.add_module("noot.lfo", "Wobble", vec![1.0], 0, [0.0, 200.0]);
    let desk = edit.add_desk("Mix");
    for param in 0..2 {
        let target = ParamRef { module: synth, param };
        edit.add_link(LinkKind::Control, (lfo, 0), (synth, param)).unwrap();
        edit.add_automation(synth, param, vec![(0, 0.25 + param as f32 / 2.0)]).unwrap();
        let way = Way { target, ..way(synth) };
        edit.add_controller(desk, "Knob", [0.0, 0.0], [112.0, 161.0], ControllerKind::Knob(way)).unwrap();
        edit.change_pattern(pattern, |pattern| {
            pattern.columns.push(ParamColumn { module: synth, param, cells: [(param as u32, 9)].into() });
            pattern.lines.push(Line { param, points: vec![(0, param as f32)] });
        })
        .unwrap();
    }
    let both = [0, 1].map(|param| ParamRef { module: synth, param });
    edit.set_tagged(both.to_vec()).unwrap();
    edit.set_midi(both.map(|target| MidiLink { channel: 0, control: 20, target: MidiTarget::Param(target) }).to_vec())
        .unwrap();
    edit.change_module(synth, |synth| (synth.small, synth.beats) = (vec![0, 1], [(1, 2.0)].into())).unwrap();
    edit.add_link(LinkKind::Audio, (synth, 0), (out, 1)).unwrap();
    (edit.finish("Point at the settings").0, synth, out, lfo)
}

/// The numbers of the settings of a module that each kind of thing points at, in order:
/// control links, automation tracks, columns and lines of patterns, tags, controllers,
/// controls of MIDI hardware, the knobs on its box, and the settings held in beats.
fn pointed_at(doc: &Document, module: Id) -> [Vec<usize>; 9] {
    let of = |targets: Vec<ParamRef>| targets.iter().filter(|t| t.module == module).map(|t| t.param).collect();
    let control = |link: &&Arc<noot_doc::Link>| link.kind == LinkKind::Control && link.to == module;
    let learned = |link: &MidiLink| match link.target {
        MidiTarget::Param(target) => Some(target),
        MidiTarget::Controller { .. } => None,
    };
    let patterns = || doc.patterns.iter().filter(|pattern| pattern.module == module);
    [
        doc.links.iter().filter(control).map(|link| link.to_port).collect(),
        doc.automation.iter().filter(|track| track.module == module).map(|track| track.line.param).collect(),
        patterns().flat_map(|pattern| pattern.columns.iter().map(|column| column.param)).collect(),
        patterns().flat_map(|pattern| pattern.lines.iter().map(|line| line.param)).collect(),
        of(doc.tagged.clone()),
        of(doc.desks.iter().flat_map(|desk| desk.controllers.iter().flat_map(|c| c.kind.targets())).collect()),
        of(doc.midi.iter().filter_map(learned).collect()),
        doc.module(module).unwrap().small.clone(),
        doc.module(module).unwrap().beats.keys().copied().collect(),
    ]
}

#[test]
fn a_module_that_becomes_another_version_keeps_what_points_at_a_setting_that_the_version_has() {
    let (doc, synth, ..) = with_all_that_points_at_a_setting();
    let both = || vec![0, 1];
    assert_eq!(pointed_at(&doc, synth), [both(), both(), both(), both(), both(), both(), both(), both(), vec![1]]);

    // In the other version the two settings have changed places.
    let mut history = History::default();
    let swapped = edit(&doc, &mut history, "Use version 2", |e| {
        e.use_kind(synth, "noot.synth.v2", vec![0.2, 0.5], 0, [0, 1], &[Some(1), Some(0)]).unwrap()
    });
    let other = || vec![1, 0];
    let at = pointed_at(&swapped, synth);
    assert_eq!(at, [other(), other(), other(), other(), other(), other(), other(), other(), vec![0]]);
    // Each still holds what it held: the track of the first setting is now a track of the second.
    assert_eq!(swapped.automation[0].line, Line { param: 1, points: vec![(0, 0.25)] });
    assert_eq!(swapped.patterns[0].columns[0].cells, [(0, 9)].into());

    let module = swapped.module(synth).unwrap();
    assert_eq!(
        (module.kind.as_str(), module.name.as_str(), &module.params),
        ("noot.synth.v2", "Bass", &vec![0.2, 0.5])
    );
    assert_eq!(history.undo(&swapped).unwrap(), doc, "it is one step, and undo takes all of it back");
}

#[test]
fn what_points_at_a_setting_or_a_port_that_the_other_version_does_not_have_is_taken_away() {
    let (doc, synth, out, lfo) = with_all_that_points_at_a_setting();
    let mut edit = Edit::new(&doc);
    // The other version has one setting, which is the second of this one. It has no output.
    edit.use_kind(synth, "noot.synth.v2", vec![0.2], 2, [0, 0], &[None, Some(0)]).unwrap();
    let less = edit.finish("Use version 2").0;
    let one = || vec![0];
    assert_eq!(pointed_at(&less, synth), [one(), one(), one(), one(), one(), one(), one(), one(), one()]);
    assert_eq!(less.automation[0].line, Line { param: 0, points: vec![(0, 0.75)] }, "the track of the second");
    assert_eq!(less.desks[0].controllers.len(), 1, "a knob for a setting that is gone goes too");

    assert!(!less.links.iter().any(|link| link.from == synth), "it has no output, so nothing comes from it");
    assert!(less.module(out).is_some() && less.module(lfo).is_some());
    let module = less.module(synth).unwrap();
    assert_eq!(module.samples, [None, None], "it has the sample slots of the other version");
    assert_eq!(less.patterns[0].module, synth, "its pattern stays");
}

#[test]
fn a_link_of_sound_stays_where_the_other_version_has_its_port() {
    let (doc, synth, out, ..) = with_all_that_points_at_a_setting();
    let mut edit = Edit::new(&doc);
    edit.use_kind(synth, "noot.synth.v2", vec![0.5, 0.2], 0, [0, 1], &[Some(0), Some(1)]).unwrap();
    let same = edit.finish("Use version 2").0;
    let sound =
        |doc: &Document| doc.links.iter().filter(|l| l.kind == LinkKind::Audio).map(|l| l.id).collect::<Vec<_>>();
    assert_eq!((sound(&same).len(), sound(&same)), (2, sound(&doc)));

    // The output loses its second input: the link that went there goes, and the other stays.
    let mut edit = Edit::new(&doc);
    edit.use_kind(out, "noot.out.v2", vec![0.0], 0, [1, 0], &[Some(0)]).unwrap();
    let narrower = edit.finish("Use version 2").0;
    assert_eq!(sound(&narrower), sound(&doc)[..1]);
}

#[test]
fn a_controller_that_sets_several_settings_keeps_those_that_the_other_version_has() {
    let (doc, synth, out, desk) = with_a_desk();
    let of = |param: usize| ParamRef { module: synth, param };
    let to = |param: usize| Way { target: of(param), ..way(synth) };
    let mut edit = Edit::new(&doc);
    let both_ends = ControllerKind::CrossFader { ends: [Some(to(0)), Some(to(1))], at: 0.5 };
    edit.add_controller(desk, "Blend", [0.0, 400.0], [420.0, 132.0], both_ends).unwrap();
    let corners = |param| Corners { target: of(param), values: [0.0, 1.0, 0.0, 1.0] };
    let pad = ControllerKind::Viewport { sets: vec![corners(0), corners(1)], curves: [Curve::Linear; 2], at: [0.5; 2] };
    edit.add_controller(desk, "Space", [0.0, 600.0], [368.0, 330.0], pad).unwrap();
    let positions = vec![Position { name: "On".into(), sets: vec![(of(0), 1.0), (of(1), 0.5)] }];
    edit.add_controller(desk, "Section", [0.0, 900.0], [300.0, 220.0], ControllerKind::Switch { positions, at: 0 })
        .unwrap();
    let targets = |doc: &Document| -> Vec<(String, Vec<usize>)> {
        let of_the_synth = |c: &noot_doc::Controller| c.kind.targets().iter().map(|target| target.param).collect();
        doc.desk(desk).unwrap().controllers.iter().map(|c| (c.name.clone(), of_the_synth(c))).collect()
    };
    let named = |sets: [&[usize]; 5]| -> Vec<(String, Vec<usize>)> {
        let names = ["Bass level", "Out", "Blend", "Space", "Section"];
        names.iter().zip(sets).map(|(name, sets)| (name.to_string(), sets.to_vec())).collect()
    };
    assert_eq!(targets(edit.doc()), named([&[0], &[], &[0, 1], &[0, 1], &[0, 1]]));

    // The two settings change places.
    let mut swapped = Edit::new(edit.doc());
    swapped.use_kind(synth, "noot.synth.v2", vec![0.2, 0.5], 0, [0, 1], &[Some(1), Some(0)]).unwrap();
    assert_eq!(targets(swapped.doc()), named([&[1], &[], &[1, 0], &[1, 0], &[1, 0]]));
    // The desk came with a tag on the first setting of the synth and one on that of the
    // output. The settings of the output are where they were.
    let tagged = [ParamRef { module: synth, param: 1 }, ParamRef { module: out, param: 0 }];
    assert_eq!(swapped.doc().tagged, tagged);

    // The other version has the second setting only: the knob for the first goes, and what
    // set both sets the one that is left.
    edit.use_kind(synth, "noot.synth.v2", vec![0.2], 0, [0, 1], &[None, Some(0)]).unwrap();
    let mut left = named([&[], &[], &[0], &[0], &[0]]);
    left.remove(0);
    assert_eq!(targets(edit.doc()), left);
    let blend = &edit.doc().desk(desk).unwrap().controllers[1].kind;
    assert_eq!(*blend, ControllerKind::CrossFader { ends: [None, Some(to(0))], at: 0.5 }, "its end stays its end");
}

#[test]
fn the_knobs_on_the_box_of_a_group_and_a_recorder_follow_a_module_to_its_other_version() {
    let (doc, synth, ..) = small_project();
    let mut edit = Edit::new(&doc);
    let group = edit.add_group("Rack", &[synth]).unwrap();
    let both = [0, 1].map(|param| ParamRef { module: synth, param });
    edit.change_group(group, |group| group.shown = both.to_vec()).unwrap();
    let recorder = edit.add_module("noot.recorder", "Rec", vec![], 0, [0.0, 0.0]);
    edit.change_module(synth, |synth| synth.samples = vec![None, None]).unwrap();
    edit.change_module(recorder, |recorder| recorder.records_into = Some((synth, 1))).unwrap();
    let doc = edit.finish("Set up").0;

    // The other version has the second setting only, and both sample slots.
    let mut edit = Edit::new(&doc);
    edit.use_kind(synth, "noot.synth.v2", vec![0.2], 2, [0, 1], &[None, Some(0)]).unwrap();
    let kept = edit.finish("Use version 2").0;
    assert_eq!(kept.group(group).unwrap().shown, [ParamRef { module: synth, param: 0 }]);
    assert_eq!(kept.module(recorder).unwrap().records_into, Some((synth, 1)));

    // With one sample slot, the slot that the recorder records into is gone.
    let mut edit = Edit::new(&doc);
    edit.use_kind(synth, "noot.synth.v2", vec![0.2], 1, [0, 1], &[None, Some(0)]).unwrap();
    assert_eq!(edit.finish("Use version 2").0.module(recorder).unwrap().records_into, None);
}
