//! The pattern editor's commands: typing notes, the cursor, the clipboard, and playing.

mod common;

use common::*;
use noot_app::{Action, Cursor, Tab, effect_part};
use noot_doc::{Cell, Effect, Id, Note};

/// A sine wired to the output, with an empty pattern of 64 rows and 4 tracks in the editor.
fn with_pattern() -> (Studio, Id) {
    let mut studio = Studio::new();
    let sine = studio.add_wired("noot.sine");
    studio.run(Action::AddPattern(sine));
    studio.run(Action::ShowTab(Tab::Pattern));
    (studio, sine)
}

fn at(row: u32, track: usize, part: usize) -> Cursor {
    Cursor { row, track, part }
}

#[test]
fn a_new_pattern_is_shown_in_the_editor_and_played_by_its_module() {
    let (studio, sine) = with_pattern();
    let pattern = studio.app.pattern().unwrap();
    assert_eq!(
        (pattern.name.as_str(), pattern.rows, pattern.rows_per_beat, pattern.tracks.len()),
        ("Pattern 1", 64, 4, 4)
    );
    assert_eq!(studio.app.doc().module(sine).unwrap().pattern, Some(pattern.id));
}

#[test]
fn note_keys_write_notes_at_the_cursor_which_then_moves_down_by_the_edit_step() {
    let (mut studio, _) = with_pattern();
    studio.run(Action::EnterNote(0));
    studio.run(Action::EnterNote(4));
    assert_eq!((studio.cell(0, 0).note, studio.cell(0, 1).note), (Note::On(60), Note::On(64)), "C-4 then E-4");
    assert_eq!(studio.app.view.cursor, at(2, 0, 0));

    studio.keys(&["Ctrl+]", "Ctrl+]", "Ctrl+]"]);
    assert_eq!(studio.app.view.edit_step, 4);
    studio.keys(&["[", "["]);
    studio.run(Action::EnterNote(7));
    assert_eq!(studio.cell(0, 2).note, Note::On(43), "G-2: two octaves down");
    assert_eq!(studio.app.view.cursor.row, 6);
}

#[test]
fn what_is_typed_into_the_pattern_is_what_plays() {
    let (mut studio, _) = with_pattern();
    studio.run(Action::SetCursor { cursor: at(4, 0, 0), select: false });
    studio.run(Action::EnterNote(9));
    studio.run(Action::SetCursor { cursor: at(8, 0, 0), select: false });
    studio.keys(&["1"]);
    assert_eq!(studio.cell(0, 8).note, Note::Off);
    studio.settle();

    studio.keys(&["Space"]);
    assert!(studio.app.playing());
    let sound = studio.sound(16 * ROW);
    assert_eq!(peak(&sound[..4 * ROW]), 0.0, "nothing before row 4");
    assert!(peak(&sound[4 * ROW..8 * ROW]) > 0.4, "the note from row 4");
    assert!(peak(&sound[12 * ROW..]) < 0.02, "let go at row 8, and all but died away four rows later");

    studio.keys(&["Space"]);
    assert!(!studio.app.playing());
}

#[test]
fn playing_from_the_cursor_starts_at_its_row() {
    let (mut studio, _) = with_pattern();
    studio.run(Action::SetCursor { cursor: at(4, 0, 0), select: false });
    studio.run(Action::EnterNote(9));
    studio.settle();
    studio.run(Action::SetCursor { cursor: at(3, 0, 0), select: false });
    studio.keys(&["Shift+Space"]);
    let sound = studio.sound(2 * ROW);
    assert_eq!(peak(&sound[..ROW - 1]), 0.0, "row 3 is empty");
    assert!(peak(&sound[ROW..]) > 0.4, "and row 4 comes one row later");
}

#[test]
fn the_cursor_walks_through_the_parts_of_every_track_and_stops_at_the_edges() {
    let (mut studio, _) = with_pattern();
    studio.keys(&["Up", "Left"]);
    assert_eq!(studio.app.view.cursor, at(0, 0, 0));
    studio.keys(&["Down", "Right", "Right"]);
    assert_eq!(studio.app.view.cursor, at(1, 0, 2), "the second digit of the volume");
    studio.keys(&["Right", "Right", "Right", "Right"]);
    assert_eq!(studio.app.view.cursor, at(1, 1, 0), "past the effect and on to the next track");
    studio.keys(&["Tab", "Tab", "Tab", "Tab"]);
    assert_eq!(studio.app.view.cursor, at(1, 3, 0), "there are four tracks");
    studio.keys(&["Shift+Tab", "End"]);
    assert_eq!(studio.app.view.cursor, at(63, 2, 0));
    studio.keys(&["PageUp", "Home"]);
    assert_eq!(studio.app.view.cursor, at(0, 2, 0));
}

#[test]
fn the_volume_is_typed_as_two_digits_from_00_to_7f() {
    let (mut studio, _) = with_pattern();
    studio.run(Action::SetCursor { cursor: at(0, 0, 1), select: false });
    studio.run(Action::Type('4'));
    assert_eq!((studio.cell(0, 0).volume, studio.app.view.cursor), (Some(0x40), at(0, 0, 2)));
    studio.run(Action::Type('c'));
    assert_eq!((studio.cell(0, 0).volume, studio.app.view.cursor), (Some(0x4c), at(1, 0, 1)), "then down a row");

    studio.run(Action::Type('9'));
    assert_eq!(studio.cell(0, 1).volume, None);
    assert_eq!(studio.app.status, "The volume goes from 00 to 7F");
    assert!(!studio.app.key("1"), "in this column 1 is a digit, not note off");
}

#[test]
fn an_effect_is_typed_as_a_letter_and_two_digits() {
    let (mut studio, _) = with_pattern();
    studio.run(Action::SetCursor { cursor: at(0, 0, 4), select: false });
    studio.run(Action::Type('8'));
    assert_eq!((studio.cell(0, 0).effect, studio.app.status.as_str()), (None, "Type the letter of an effect first"));

    studio.run(Action::SetCursor { cursor: at(0, 0, 3), select: false });
    for typed in ['q', '8', '0'] {
        studio.run(Action::Type(typed));
    }
    assert_eq!(studio.cell(0, 0).effect, Some(Effect { command: 'Q', value: 0x80 }), "delay by half a row");
    assert_eq!(studio.app.view.cursor, at(1, 0, 3));
}

#[test]
fn delete_empties_the_part_of_the_cell_under_the_cursor() {
    let (mut studio, _) = with_pattern();
    studio.keys(&["Ctrl+["]);
    studio.run(Action::EnterNote(0));
    studio.run(Action::SetCursor { cursor: at(0, 0, 1), select: false });
    studio.run(Action::Type('4'));
    studio.run(Action::SetCursor { cursor: at(0, 0, 3), select: false });
    studio.run(Action::Type('C'));
    let effect = Some(Effect { command: 'C', value: 0 });
    let whole = Cell { note: Note::On(60), volume: Some(0x40), effect, ..Cell::default() };
    assert_eq!(studio.cell(0, 0), whole);

    studio.keys(&["."]);
    assert_eq!(studio.cell(0, 0), Cell { effect: None, ..whole });
    studio.run(Action::SetCursor { cursor: at(0, 0, 0), select: false });
    studio.keys(&["."]);
    assert_eq!(studio.cell(0, 0), Cell::default(), "a note takes its volume with it");
}

/// Notes on rows 0 and 1 of track 0 and on row 1 of track 1.
fn three_notes() -> Studio {
    let (mut studio, _) = with_pattern();
    studio.run(Action::EnterNote(0));
    studio.run(Action::EnterNote(2));
    studio.run(Action::SetCursor { cursor: at(1, 1, 0), select: false });
    studio.run(Action::EnterNote(4));
    studio.run(Action::SetCursor { cursor: at(0, 0, 0), select: false });
    studio
}

fn notes(studio: &Studio, track: usize, rows: std::ops::Range<u32>) -> Vec<Note> {
    rows.map(|row| studio.cell(track, row).note).collect()
}

#[test]
fn a_block_of_cells_is_selected_copied_and_pasted_somewhere_else() {
    let mut studio = three_notes();
    studio.keys(&["Shift+Down", "Shift+Right"]);
    let block = studio.app.selection().unwrap();
    assert_eq!((block.rows, block.tracks), (0..=1, 0..=1));
    studio.keys(&["Ctrl+C"]);
    assert_eq!(studio.app.status, "Copied 2 rows of 2 tracks");

    studio.run(Action::SetCursor { cursor: at(8, 2, 0), select: false });
    assert_eq!(studio.app.selection(), None, "moving without Shift ends the selection");
    studio.keys(&["Ctrl+V"]);
    assert_eq!(notes(&studio, 2, 8..10), [Note::On(60), Note::On(62)]);
    assert_eq!(notes(&studio, 3, 8..10), [Note::None, Note::On(64)]);
    studio.keys(&["Ctrl+Z"]);
    assert_eq!(notes(&studio, 2, 8..10), [Note::None, Note::None], "a paste is one step to undo");
}

#[test]
fn pasting_writes_the_empty_cells_of_the_block_too_and_stops_at_the_edges() {
    let mut studio = three_notes();
    studio.keys(&["Shift+Down", "Shift+Right", "Ctrl+C"]);
    studio.run(Action::SetCursor { cursor: at(1, 0, 0), select: false });
    studio.keys(&["Ctrl+V"]);
    assert_eq!(notes(&studio, 0, 0..3), [Note::On(60), Note::On(60), Note::On(62)]);
    assert_eq!(
        notes(&studio, 1, 0..3),
        [Note::None, Note::None, Note::On(64)],
        "row 1 of track 1 was overwritten with nothing"
    );

    studio.run(Action::SetCursor { cursor: at(63, 3, 0), select: false });
    studio.keys(&["Ctrl+V"]);
    assert_eq!(studio.cell(3, 63).note, Note::On(60), "only the corner of the block fits");
}

#[test]
fn cut_takes_the_cells_away_and_select_all_reaches_every_cell() {
    let mut studio = three_notes();
    studio.keys(&["Ctrl+X"]);
    assert_eq!(notes(&studio, 0, 0..2), [Note::None, Note::On(62)], "with nothing selected, the cell under the cursor");

    studio.keys(&["Ctrl+A", "Delete"]);
    assert!(studio.app.pattern().unwrap().tracks.iter().all(|track| track.cells.is_empty()));
    studio.keys(&["Ctrl+Z"]);
    assert_eq!(notes(&studio, 1, 0..2), [Note::None, Note::On(64)]);
}

#[test]
fn a_pattern_can_be_any_length_with_any_number_of_rows_to_the_beat() {
    let (mut studio, _) = with_pattern();
    studio.run(Action::SetCursor { cursor: at(60, 3, 0), select: false });
    studio.run(Action::SetRowsPerBeat(3));
    studio.run(Action::SetRows(12));
    studio.run(Action::SetTimeSignature(6, 8));
    studio.run(Action::SetTracks(2));
    studio.run(Action::RenamePattern("Waltz".into()));
    let pattern = studio.app.pattern().unwrap();
    assert_eq!((pattern.rows, pattern.rows_per_beat, pattern.time_signature), (12, 3, (6, 8)));
    assert_eq!((pattern.tracks.len(), pattern.name.as_str()), (2, "Waltz"));
    assert_eq!(studio.app.view.cursor, at(11, 1, 0), "the cursor stays inside the pattern");

    studio.run(Action::SetRows(0));
    studio.run(Action::SetTracks(99));
    studio.run(Action::SetTimeSignature(4, 5));
    let pattern = studio.app.pattern().unwrap();
    assert_eq!(
        (pattern.rows, pattern.tracks.len(), pattern.time_signature),
        (1, 32, (6, 8)),
        "kept to what makes sense"
    );
}

#[test]
fn a_track_is_added_after_the_others_until_there_are_as_many_as_a_pattern_can_have() {
    let (mut studio, _) = with_pattern();
    studio.run(Action::SetCursor { cursor: at(6, 1, 0), select: false });
    studio.run(Action::AddTrack);
    assert_eq!(studio.app.pattern().unwrap().tracks.len(), 5);
    assert_eq!(studio.app.view.cursor, at(6, 4, 0), "in the new track, in the same row");

    studio.run(Action::SetTracks(32));
    studio.run(Action::AddTrack);
    assert_eq!(studio.app.pattern().unwrap().tracks.len(), 32);
    assert_eq!(studio.app.status, "A pattern has 32 tracks at the most");
}

#[test]
fn a_module_plays_whichever_of_its_patterns_was_chosen_last() {
    let (mut studio, sine) = with_pattern();
    let first = studio.app.view.pattern.unwrap();
    studio.run(Action::EnterNote(0));
    studio.run(Action::AddPattern(sine));
    let second = studio.app.view.pattern.unwrap();
    assert_eq!(studio.app.pattern().unwrap().name, "Pattern 2");
    assert_eq!(studio.app.doc().module(sine).unwrap().pattern, Some(second));
    assert_eq!(studio.app.view.cursor, at(0, 0, 0), "a pattern is opened at its top");

    studio.run(Action::SelectPattern(first));
    assert_eq!(studio.app.doc().module(sine).unwrap().pattern, Some(first));
    assert_eq!(studio.cell(0, 0).note, Note::On(60));

    studio.run(Action::DeletePattern(first));
    assert_eq!(studio.app.view.pattern, Some(second), "the editor moves to the module's other pattern");
    assert_eq!(
        studio.app.doc().module(sine).unwrap().pattern,
        None,
        "and the module plays nothing until one is chosen"
    );
}

#[test]
fn the_pattern_editor_opens_on_the_selected_modules_pattern() {
    let mut studio = Studio::new();
    let (sine, synth) = (studio.add("noot.sine"), studio.add("noot.synth"));
    studio.run(Action::AddPattern(sine));
    studio.run(Action::AddPattern(synth));
    let of = |studio: &Studio, module: Id| studio.app.doc().module(module).unwrap().pattern;

    studio.run(Action::Select(noot_app::Selected::Module(sine)));
    studio.keys(&["F3"]);
    assert_eq!(studio.app.view.pattern, of(&studio, sine));
    studio.keys(&["F2"]);
    studio.run(Action::Select(noot_app::Selected::Module(synth)));
    studio.keys(&["F3"]);
    assert_eq!(studio.app.view.pattern, of(&studio, synth));
}

#[test]
fn in_the_pattern_editor_the_note_keys_play_the_patterns_module() {
    let (mut studio, _) = with_pattern();
    let other = studio.add("noot.synth");
    assert_eq!(studio.app.view.selected, noot_app::Selected::Module(other));
    studio.settle();
    studio.live.key(0, true);
    assert!(peak(&studio.sound(4800)) > 0.05, "the sine is heard: the synth is not wired to anything");
}

#[test]
fn a_kit_a_bass_and_a_synth_each_loop_a_pattern_of_their_own() {
    let mut studio = Studio::new();
    let (kit, bass, synth) =
        (studio.add_wired("noot.sampler"), studio.add_wired("noot.synth"), studio.add_wired("noot.synth"));
    let kick = studio.wav("kick.wav", 0.5, 2400);
    studio.run(Action::LoadSample { module: kit, slot: 0, path: kick });
    studio.app.wait();
    for (module, key, rows) in [(kit, 0, 4), (bass, 0, 8), (synth, 7, 12)] {
        studio.run(Action::AddPattern(module));
        studio.run(Action::ShowTab(Tab::Pattern));
        studio.run(Action::SetRows(rows));
        studio.run(Action::EnterNote(key));
    }
    studio.settle();
    studio.keys(&["Space"]);
    let together = peak(&studio.sound(24 * ROW));

    // Each on its own, to tell them apart.
    let mut alone = |module: Id| {
        studio.run(Action::Toggle(module, noot_app::Flag::Solo));
        studio.settle();
        studio.keys(&["Space", "Space"]);
        let sound = studio.sound(24 * ROW);
        studio.run(Action::Toggle(module, noot_app::Flag::Solo));
        sound
    };
    let kicks = alone(kit);
    let heard = (0..6).filter(|beat| kicks[beat * 4 * ROW + 200].abs() > 0.1).count();
    assert_eq!(heard, 6, "the kit's four rows come round six times in 24 rows");
    let (bass, synth) = (peak(&alone(bass)), peak(&alone(synth)));
    assert!(bass > 0.02 && synth > 0.02 && together > bass.max(synth), "{bass} and {synth}, {together} together");
    let telemetry = studio.app.telemetry();
    use std::sync::atomic::Ordering::Relaxed;
    assert_eq!((telemetry.events_dropped.load(Relaxed), telemetry.modules_failed.load(Relaxed)), (0, 0));
}

// ---- Rows to the beat

/// The rows that hold a note in the first track, with the step of each.
fn notes_at(studio: &Studio) -> Vec<(u32, i32)> {
    let cells = &studio.app.pattern().unwrap().tracks[0].cells;
    let on = |(row, cell): (&u32, &Cell)| match cell.note {
        Note::On(step) => Some((*row, step)),
        _ => None,
    };
    cells.iter().filter_map(on).collect()
}

/// A pattern at 4 rows to the beat with a note on each of the given rows of its first track:
/// C-4 on the first of them, C#4 on the next, and so on.
fn with_notes_on(rows: &[u32]) -> Studio {
    let (mut studio, _) = with_pattern();
    for (i, row) in rows.iter().enumerate() {
        studio.run(Action::SetCursor { cursor: at(*row, 0, 0), select: false });
        studio.run(Action::EnterNote(i as u32));
    }
    studio
}

#[test]
fn with_more_rows_to_the_beat_every_note_keeps_its_time_and_empty_rows_come_between() {
    let mut studio = with_notes_on(&[0, 2, 5]);
    studio.run(Action::SetCursor { cursor: at(5, 0, 0), select: false });
    studio.run(Action::SetRowsPerBeat(8));
    assert_eq!(notes_at(&studio), [(0, 60), (4, 61), (10, 62)]);
    let pattern = studio.app.pattern().unwrap();
    assert_eq!((pattern.rows, pattern.rows_per_beat), (128, 8), "the same 16 beats");
    assert_eq!(studio.app.view.cursor.row, 10, "the cursor stays on its note");
    assert_eq!(studio.app.dialog, None, "nothing moves, so nothing is asked");

    studio.keys(&["Ctrl+Z"]);
    assert_eq!(notes_at(&studio), [(0, 60), (2, 61), (5, 62)]);
}

#[test]
fn with_fewer_rows_to_the_beat_nothing_is_asked_while_every_note_still_has_a_row() {
    let mut studio = with_notes_on(&[0, 2, 8]);
    studio.run(Action::SetRowsPerBeat(2));
    assert_eq!(notes_at(&studio), [(0, 60), (1, 61), (4, 62)]);
    assert_eq!((studio.app.pattern().unwrap().rows, studio.app.dialog.clone()), (32, None));
}

#[test]
fn before_notes_are_moved_or_lost_the_user_is_told_how_many_and_can_say_no() {
    // At 2 rows to the beat, the notes on rows 1 and 3 are between two rows. The first goes
    // to the row of the note on row 2. The second has no free row to go to.
    let mut studio = with_notes_on(&[0, 1, 2, 3, 4]);
    studio.run(Action::SetRowsPerBeat(2));
    let asked = studio.app.dialog.clone().expect("a question");
    assert_eq!(asked.title, "Change Pattern 1 to 2 rows to the beat?");
    assert!(asked.text.contains("not on a row at 2 rows to the beat: 2"), "{}", asked.text);
    assert!(
        asked.text.contains("Moved to the nearest row: 0") && asked.text.contains("Lost, because that row is taken: 2")
    );
    assert_eq!(studio.app.pattern().unwrap().rows_per_beat, 4, "nothing has changed yet");

    let (_, cancel) = asked.choices[1].clone();
    studio.run(cancel);
    assert_eq!((studio.app.dialog.clone(), studio.app.pattern().unwrap().rows_per_beat), (None, 4));

    studio.run(Action::SetRowsPerBeat(2));
    let (label, change) = studio.app.dialog.clone().unwrap().choices[0].clone();
    assert_eq!(label, "Change");
    studio.run(change);
    assert_eq!(studio.app.dialog, None);
    assert_eq!(notes_at(&studio), [(0, 60), (1, 62), (2, 64)], "the notes that were in time are the ones kept");
    assert_eq!(studio.app.undo_label(), Some("Change rows per beat"));
}

#[test]
fn a_note_between_two_rows_moves_to_the_nearer_one() {
    // Rows 5 and 6 of 4 to the beat are 1.25 and 1.5 beats in. At 3 rows to the beat those
    // are rows 3.75 and 4.5.
    let mut studio = with_notes_on(&[5, 6]);
    studio.run(Action::SetRowsPerBeat(3));
    let (_, change) = studio.app.dialog.clone().expect("both would move").choices[0].clone();
    studio.run(change);
    assert_eq!(notes_at(&studio), [(4, 60), (5, 61)]);
}

#[test]
fn a_pattern_is_not_made_longer_than_the_most_rows_there_can_be() {
    let (mut studio, _) = with_pattern();
    studio.run(Action::SetRowsPerBeat(64));
    studio.run(Action::SetRows(1000));
    studio.run(Action::SetRowsPerBeat(1));
    studio.run(Action::SetRows(1000));
    studio.run(Action::SetRowsPerBeat(2));
    assert_eq!(studio.app.pattern().unwrap().rows_per_beat, 1);
    assert_eq!(studio.app.status, "At 2 rows to the beat this pattern would be 2000 rows long, and 1024 is the most");
}

// ---- Tools that work on the selection

/// Selects these rows of the first track, with the cursor left in this part of the cell.
fn select(studio: &mut Studio, rows: std::ops::RangeInclusive<u32>, part: usize) {
    studio.run(Action::SetCursor { cursor: at(*rows.start(), 0, part), select: false });
    studio.run(Action::SetCursor { cursor: at(*rows.end(), 0, part), select: true });
}

/// Types into a cell of the first track: "40" in part 1 is a volume, "Q80" in part 3 an effect.
fn type_at(studio: &mut Studio, row: u32, part: usize, typed: &str) {
    studio.run(Action::SetCursor { cursor: at(row, 0, part), select: false });
    typed.chars().for_each(|c| studio.run(Action::Type(c)));
}

#[test]
fn paste_mix_fills_the_empty_cells_and_keeps_what_is_there() {
    let mut studio = with_notes_on(&[0, 1, 4]);
    select(&mut studio, 0..=1, 0);
    studio.keys(&["Ctrl+C"]);
    studio.run(Action::SetCursor { cursor: at(4, 0, 0), select: false });
    studio.keys(&["Ctrl+M"]);
    assert_eq!(notes_at(&studio), [(0, 60), (1, 61), (4, 62), (5, 61)], "row 4 kept its own note");
    assert_eq!(studio.app.undo_label(), Some("Paste mix"));

    studio.keys(&["Ctrl+Z", "Ctrl+V"]);
    assert_eq!(notes_at(&studio), [(0, 60), (1, 61), (4, 60), (5, 61)], "a plain paste writes over it");
}

#[test]
fn the_selected_notes_are_moved_up_or_down_by_a_semitone_or_an_octave() {
    let mut studio = with_notes_on(&[0, 1, 2, 5]);
    studio.run(Action::SetCursor { cursor: at(3, 0, 0), select: false });
    studio.run(Action::NoteOff);
    select(&mut studio, 0..=3, 0);
    studio.keys(&["Ctrl+Up"]);
    assert_eq!(notes_at(&studio), [(0, 61), (1, 62), (2, 63), (5, 63)], "the note below the selection stays");
    assert_eq!(studio.cell(0, 3).note, Note::Off, "only notes have a pitch to move");
    assert_eq!(studio.app.undo_label(), Some("Transpose by +1"));

    // The selection is still there, so the keys can be pressed again and again.
    studio.keys(&["Ctrl+Shift+Down", "Ctrl+Down"]);
    assert_eq!(notes_at(&studio), [(0, 48), (1, 49), (2, 50), (5, 63)]);
}

#[test]
fn no_note_is_typed_or_moved_past_the_ends_of_the_range() {
    let mut studio = with_notes_on(&[0, 1]);
    select(&mut studio, 0..=1, 0);
    // Notes 60 and 61: five octaves up is 120 and 121, and a sixth would pass 127.
    studio.keys(&["Ctrl+Shift+Up", "Ctrl+Shift+Up", "Ctrl+Shift+Up", "Ctrl+Shift+Up", "Ctrl+Shift+Up"]);
    assert_eq!(notes_at(&studio), [(0, 120), (1, 121)]);
    studio.keys(&["Ctrl+Shift+Up"]);
    assert_eq!(notes_at(&studio), [(0, 120), (1, 121)], "neither note moves, so the tune is the same");
    assert_eq!(studio.app.status, "That would take a note past the lowest or the highest note there is");

    studio.app.view.octave = 8;
    studio.run(Action::SetCursor { cursor: at(4, 0, 0), select: false });
    studio.run(Action::EnterNote(24));
    assert_eq!(studio.app.status, "That key is above the highest note there is. Go down an octave");
    assert_eq!(notes_at(&studio).len(), 2);
}

#[test]
fn with_nothing_selected_the_note_under_the_cursor_is_the_one_moved() {
    let mut studio = with_notes_on(&[0, 1]);
    studio.run(Action::SetCursor { cursor: at(1, 0, 0), select: false });
    studio.keys(&["Ctrl+Shift+Up"]);
    assert_eq!(notes_at(&studio), [(0, 60), (1, 73)]);
}

#[test]
fn the_volumes_between_the_first_and_the_last_selected_row_are_filled_in_as_a_fade() {
    let mut studio = with_notes_on(&[0, 2, 4]);
    type_at(&mut studio, 0, 1, "10");
    type_at(&mut studio, 4, 1, "50");
    select(&mut studio, 0..=4, 1);
    studio.keys(&["Ctrl+I"]);
    let volumes: Vec<Option<u8>> = (0..5).map(|row| studio.cell(0, row).volume).collect();
    assert_eq!(volumes, [Some(0x10), Some(0x20), Some(0x30), Some(0x40), Some(0x50)]);
    assert_eq!(notes_at(&studio), [(0, 60), (2, 61), (4, 62)], "the notes are left as they were");
    assert_eq!(studio.app.undo_label(), Some("Fill volumes"));
}

#[test]
fn chances_are_filled_in_the_same_way_and_conditions_are_not_numbers_to_fill() {
    let mut studio = with_notes_on(&[0, 2, 4]);
    // The columns for the chance and the condition are switched on.
    (3..5).for_each(|column| studio.run(Action::ShowColumn { column, show: true }));
    type_at(&mut studio, 0, 12, "10");
    type_at(&mut studio, 4, 12, "50");
    select(&mut studio, 0..=4, 12);
    studio.keys(&["Ctrl+I"]);
    let chances: Vec<Option<u8>> = (0..5).map(|row| studio.cell(0, row).chance).collect();
    assert_eq!(chances, [Some(10), Some(20), Some(30), Some(40), Some(50)]);
    assert_eq!(studio.app.undo_label(), Some("Fill chances"));

    select(&mut studio, 0..=4, 14);
    studio.keys(&["Ctrl+I"]);
    assert_eq!(studio.app.status, "A condition is not a number: there is nothing between two of them to fill in");
    assert_eq!(studio.app.undo_label(), Some("Fill chances"), "nothing more was written");
}

#[test]
fn the_values_of_an_effect_are_filled_in_the_same_way() {
    let mut studio = with_notes_on(&[0]);
    type_at(&mut studio, 0, 3, "Q00");
    type_at(&mut studio, 4, 3, "Q80");
    select(&mut studio, 0..=4, 4);
    studio.keys(&["Ctrl+I"]);
    let effects: Vec<Option<Effect>> = (1..4).map(|row| studio.cell(0, row).effect).collect();
    let q = |value: u8| Some(Effect { command: 'Q', value });
    assert_eq!(effects, [q(0x20), q(0x40), q(0x60)]);
}

#[test]
fn filling_says_what_it_needs_when_the_ends_have_no_value() {
    let mut studio = with_notes_on(&[0, 4]);
    select(&mut studio, 0..=4, 1);
    studio.keys(&["Ctrl+I"]);
    assert_eq!(
        studio.app.status,
        "To fill the rows between, put a volume on the first and the last row of the selection"
    );
    assert_eq!(studio.cell(0, 2), Cell::default());
}

#[test]
fn stretching_a_selection_makes_it_twice_as_long_and_squashing_it_half_as_long() {
    let mut studio = with_notes_on(&[0, 1, 2, 10]);
    select(&mut studio, 0..=3, 0);
    studio.keys(&["Ctrl+E"]);
    assert_eq!(notes_at(&studio), [(0, 60), (2, 61), (4, 62), (10, 63)], "a row between each two");
    assert_eq!(studio.app.selection().unwrap().rows, 0..=7, "what was selected still is");

    studio.keys(&["Ctrl+Shift+E"]);
    assert_eq!(notes_at(&studio), [(0, 60), (1, 61), (2, 62), (10, 63)]);
    assert_eq!(studio.app.selection().unwrap().rows, 0..=3);
}

#[test]
fn stretching_keeps_what_is_on_the_rows_under_the_selection() {
    let mut studio = with_notes_on(&[0, 1, 5]);
    select(&mut studio, 0..=3, 0);
    studio.keys(&["Ctrl+E"]);
    assert_eq!(notes_at(&studio), [(0, 60), (2, 61), (5, 62)], "the note on row 5 is where it was");

    let mut studio = with_notes_on(&[0, 2, 4]);
    select(&mut studio, 0..=3, 0);
    studio.keys(&["Ctrl+E"]);
    assert_eq!(notes_at(&studio), [(0, 60), (4, 62)], "row 4 was taken");
    assert_eq!(studio.app.status, "1 cells had no row to go to and were left out");
}

#[test]
fn squashing_says_how_many_cells_had_no_row_to_go_to() {
    let mut studio = with_notes_on(&[0, 1, 2]);
    select(&mut studio, 0..=3, 0);
    studio.keys(&["Ctrl+Shift+E"]);
    assert_eq!(notes_at(&studio), [(0, 60), (1, 62)], "the note between two rows is the one left out");
    assert_eq!(studio.app.status, "1 cells had no row to go to and were left out");
}

#[test]
fn stretching_stops_at_the_end_of_the_pattern() {
    let mut studio = with_notes_on(&[60, 61, 63]);
    select(&mut studio, 60..=63, 0);
    studio.keys(&["Ctrl+E"]);
    assert_eq!(notes_at(&studio), [(60, 60), (62, 61)]);
    assert_eq!(studio.app.status, "1 cells had no row to go to and were left out");
}

#[test]
fn humanise_changes_the_volume_and_the_timing_of_each_selected_note_a_little() {
    let rows: Vec<u32> = (0..16).collect();
    let mut studio = with_notes_on(&rows);
    for row in 0..16 {
        type_at(&mut studio, row, 1, "40");
    }
    select(&mut studio, 0..=15, 0);
    studio.keys(&["Ctrl+H"]);
    let cells: Vec<Cell> = (0..16).map(|row| studio.cell(0, row)).collect();
    for cell in &cells {
        let (volume, delay) = (cell.volume.unwrap(), cell.delay.unwrap());
        assert!((0x40 - 10..=0x40 + 10).contains(&volume), "no more than 10 from where it was: {volume}");
        assert!(delay <= 25, "up to a tenth of a row late: {delay}");
    }
    let volumes: std::collections::HashSet<u8> = cells.iter().map(|cell| cell.volume.unwrap()).collect();
    assert!(volumes.len() > 4, "not every note the same way: {volumes:?}");
    assert_eq!(notes_at(&studio).len(), 16, "the notes themselves are untouched");
    assert_eq!(
        studio.app.columns()[..3],
        [false, true, false],
        "the delay column comes into view with what was written"
    );

    studio.keys(&["Ctrl+Z"]);
    assert_eq!(studio.cell(0, 3).delay, None, "one step to undo");
}

#[test]
fn humanise_leaves_the_effect_of_a_note_alone() {
    let mut studio = with_notes_on(&[0]);
    type_at(&mut studio, 0, 3, "C40");
    select(&mut studio, 0..=0, 0);
    studio.keys(&["Ctrl+H"]);
    assert_eq!(studio.cell(0, 0).effect, Some(Effect { command: 'C', value: 0x40 }));
    assert!(studio.cell(0, 0).volume.is_some() && studio.cell(0, 0).delay.is_some());
}

// ---- The pan, delay and fine-tune columns

const PAN: usize = 0;
const DELAY: usize = 1;
const TUNE: usize = 2;

/// A pattern with a note on its first row and all three of the extra columns in view.
fn with_every_column() -> Studio {
    let mut studio = with_notes_on(&[0]);
    for column in [PAN, DELAY, TUNE] {
        studio.run(Action::ShowColumn { column, show: true });
    }
    studio
}

#[test]
fn the_extra_columns_are_out_of_view_until_they_are_switched_on_and_the_cursor_passes_them_by() {
    let (mut studio, _) = with_pattern();
    assert_eq!(studio.app.columns(), [false; 5]);
    studio.run(Action::SetCursor { cursor: at(0, 0, 5), select: false });
    studio.keys(&["Right"]);
    assert_eq!(studio.app.view.cursor, at(0, 1, 0), "from the last place of the effect to the next track");

    studio.run(Action::ShowColumn { column: DELAY, show: true });
    studio.run(Action::SetCursor { cursor: at(0, 0, 5), select: false });
    studio.keys(&["Right"]);
    assert_eq!(studio.app.view.cursor, at(0, 0, 8), "the delay is the only one of the three in view");
    studio.keys(&["Right", "Right"]);
    assert_eq!(studio.app.view.cursor, at(0, 1, 0));
    studio.keys(&["Left"]);
    assert_eq!(studio.app.view.cursor, at(0, 0, 9));

    studio.run(Action::ShowColumn { column: DELAY, show: false });
    assert_eq!(studio.app.view.cursor, at(0, 0, 0), "the cursor does not stay in a column that has gone");
}

#[test]
fn a_pan_is_typed_as_two_digits_from_00_on_the_left_to_80_on_the_right() {
    let mut studio = with_every_column();
    type_at(&mut studio, 0, 6, "20");
    assert_eq!(studio.cell(0, 0).pan, Some(0x20));
    assert_eq!(studio.app.view.cursor, at(1, 0, 6), "down a row, at the first digit again");
    assert_eq!(studio.app.undo_label(), Some("Enter pan"));

    type_at(&mut studio, 0, 6, "8F");
    assert_eq!(studio.cell(0, 0).pan, Some(0x80), "no further than the right");
    type_at(&mut studio, 0, 6, "9");
    assert_eq!(studio.app.status, "The pan goes from 00 on the left to 80 on the right, and 40 is the middle");
    assert_eq!(studio.cell(0, 0).pan, Some(0x80));
}

#[test]
fn a_delay_is_typed_as_two_digits_of_256ths_of_a_row() {
    let mut studio = with_every_column();
    type_at(&mut studio, 0, 8, "C0");
    assert_eq!(studio.cell(0, 0).delay, Some(0xC0), "three quarters of a row late");
    assert_eq!(studio.app.undo_label(), Some("Enter delay"));
}

#[test]
fn a_fine_tune_is_typed_in_cents_and_the_minus_key_puts_it_below_the_note() {
    let mut studio = with_every_column();
    type_at(&mut studio, 0, 10, "25");
    assert_eq!(studio.cell(0, 0).tune, Some(25));
    type_at(&mut studio, 0, 10, "-");
    assert_eq!(studio.cell(0, 0).tune, Some(-25));
    type_at(&mut studio, 0, 11, "9");
    assert_eq!(studio.cell(0, 0).tune, Some(-29), "a digit changes its own place and keeps the sign");
    type_at(&mut studio, 0, 10, "-");
    assert_eq!(studio.cell(0, 0).tune, Some(29));

    type_at(&mut studio, 2, 10, "-15");
    assert_eq!(studio.cell(0, 2).tune, Some(-15), "the minus sign can be typed first");
    assert_eq!(studio.app.view.cursor, at(3, 0, 10));

    type_at(&mut studio, 0, 10, "A");
    assert_eq!(studio.app.status, "The fine tune is in cents, up to 99: type - for below the note, and the digits");
}

#[test]
fn a_full_stop_empties_the_column_the_cursor_is_in() {
    let mut studio = with_every_column();
    type_at(&mut studio, 0, 6, "20");
    type_at(&mut studio, 0, 8, "40");
    type_at(&mut studio, 0, 10, "15");
    studio.run(Action::SetCursor { cursor: at(0, 0, 9), select: false });
    studio.keys(&["."]);
    let cell = studio.cell(0, 0);
    assert_eq!((cell.note, cell.pan, cell.delay, cell.tune), (Note::On(60), Some(0x20), None, Some(15)));
}

#[test]
fn a_column_with_something_in_it_stays_in_view_when_it_is_switched_off() {
    let mut studio = with_every_column();
    type_at(&mut studio, 0, 6, "20");
    for column in [PAN, DELAY, TUNE] {
        studio.run(Action::ShowColumn { column, show: false });
    }
    assert_eq!(studio.app.columns()[..3], [true, false, false]);
    assert_eq!(studio.app.status, "The pan column has something in it, so it stays in view");

    studio.run(Action::SetCursor { cursor: at(0, 0, 6), select: false });
    studio.keys(&["."]);
    assert_eq!(studio.app.columns(), [false; 5], "emptied, it goes");
    assert_eq!(studio.app.view.cursor.part, 0);
}

#[test]
fn fill_between_works_in_the_pan_the_delay_and_the_fine_tune_columns_too() {
    let mut studio = with_every_column();
    for (part, first, last) in [(6, "00", "80"), (8, "10", "50"), (10, "10", "50")] {
        type_at(&mut studio, 0, part, first);
        type_at(&mut studio, 4, part, last);
        // 50 cents below on the last row, not above.
        if part == 10 {
            type_at(&mut studio, 4, part, "-");
        }
        select(&mut studio, 0..=4, part);
        studio.keys(&["Ctrl+I"]);
    }
    let cells: Vec<Cell> = (0..5).map(|row| studio.cell(0, row)).collect();
    assert_eq!(cells.iter().map(|c| c.pan.unwrap()).collect::<Vec<u8>>(), [0x00, 0x20, 0x40, 0x60, 0x80]);
    assert_eq!(cells.iter().map(|c| c.delay.unwrap()).collect::<Vec<u8>>(), [0x10, 0x20, 0x30, 0x40, 0x50]);
    assert_eq!(cells.iter().map(|c| c.tune.unwrap()).collect::<Vec<i8>>(), [10, -5, -20, -35, -50]);
    assert_eq!(studio.app.undo_label(), Some("Fill fine tunes"));
}

// ---- More than one effect in a row

fn effects_of(studio: &Studio, row: u32) -> Vec<String> {
    studio.cell(0, row).effects().map(|effect| format!("{}{:02X}", effect.command, effect.value)).collect()
}

#[test]
fn a_pattern_is_given_more_effect_columns_and_the_cursor_walks_through_them_after_the_first() {
    let (mut studio, _) = with_pattern();
    assert_eq!(studio.app.effect_columns(), 1);
    studio.run(Action::SetEffectColumns(0));
    assert_eq!(studio.app.status, "A track always has one effect column");

    studio.run(Action::SetEffectColumns(2));
    assert_eq!((studio.app.effect_columns(), studio.app.undo_label()), (2, Some("Add an effect column")));
    // Right of the last digit of the first effect is the letter of the second, and right of
    // the second effect is the next track.
    studio.run(Action::SetCursor { cursor: at(0, 0, 5), select: false });
    studio.keys(&["Right"]);
    assert_eq!(studio.app.view.cursor, at(0, 0, effect_part(1)));
    studio.keys(&["Right", "Right", "Right"]);
    assert_eq!(studio.app.view.cursor, at(0, 1, 0));
    studio.keys(&["Left", "Left", "Left", "Left"]);
    assert_eq!(studio.app.view.cursor, at(0, 0, 5));

    studio.run(Action::SetEffectColumns(9));
    assert_eq!(studio.app.effect_columns(), 4);
    studio.run(Action::SetEffectColumns(5));
    assert_eq!(studio.app.status, "A track has 4 effect columns at the most");
}

#[test]
fn a_second_effect_is_typed_beside_the_first_and_the_row_keeps_both() {
    let (mut studio, _) = with_pattern();
    studio.run(Action::SetEffectColumns(2));
    type_at(&mut studio, 0, 3, "Q80");
    type_at(&mut studio, 0, effect_part(1), "c40");
    assert_eq!(effects_of(&studio, 0), ["Q80", "C40"]);
    assert_eq!(studio.app.view.cursor, at(1, 0, effect_part(1)), "then down a row, in the same column");

    // A digit needs the letter of its own column.
    type_at(&mut studio, 2, 3, "S");
    type_at(&mut studio, 2, effect_part(1) + 1, "8");
    assert_eq!(
        (effects_of(&studio, 2), studio.app.status.as_str()),
        (vec!["S00".to_string()], "Type the letter of an effect first")
    );

    // Delete empties the effect under the cursor, and leaves the other.
    studio.keys(&["Ctrl+["]);
    studio.run(Action::SetCursor { cursor: at(0, 0, 4), select: false });
    studio.keys(&["."]);
    assert_eq!(effects_of(&studio, 0), ["C40"]);
    assert_eq!(studio.cell(0, 0).effect, None, "the second effect stays in its column");
}

#[test]
fn an_effect_column_that_is_taken_away_takes_its_effects_which_undo_brings_back() {
    let (mut studio, _) = with_pattern();
    studio.run(Action::SetEffectColumns(3));
    type_at(&mut studio, 0, 3, "Q80");
    type_at(&mut studio, 0, effect_part(2), "S04");
    studio.run(Action::SetCursor { cursor: at(0, 0, effect_part(2) + 1), select: false });

    studio.run(Action::SetEffectColumns(2));
    assert_eq!((studio.app.effect_columns(), effects_of(&studio, 0)), (2, vec!["Q80".to_string()]));
    assert_eq!(studio.app.view.cursor.part, effect_part(1), "the cursor does not stay in a column that has gone");
    assert_eq!(studio.app.undo_label(), Some("Remove an effect column"));
    studio.keys(&["Ctrl+Z"]);
    assert_eq!((studio.app.effect_columns(), effects_of(&studio, 0)), (3, vec!["Q80".to_string(), "S04".to_string()]));
}

#[test]
fn effects_that_are_pasted_into_a_pattern_with_fewer_effect_columns_are_in_view_there() {
    let (mut studio, sine) = with_pattern();
    studio.run(Action::SetEffectColumns(2));
    type_at(&mut studio, 0, effect_part(1), "C40");
    select(&mut studio, 0..=0, 0);
    studio.keys(&["Ctrl+C"]);
    studio.run(Action::AddPattern(sine));
    assert_eq!(studio.app.effect_columns(), 1, "a new pattern has one");
    studio.keys(&["Ctrl+V"]);
    assert_eq!((studio.app.pattern().unwrap().more_effects, studio.app.effect_columns()), (0, 2));
    // Taking the column away takes the effect that was pasted.
    studio.run(Action::SetEffectColumns(1));
    assert_eq!((studio.app.effect_columns(), effects_of(&studio, 0)), (1, vec![]));
}

#[test]
fn the_values_of_an_effect_in_a_later_column_are_filled_in_between_two_rows() {
    let (mut studio, _) = with_pattern();
    studio.run(Action::SetEffectColumns(2));
    type_at(&mut studio, 0, 3, "S02");
    type_at(&mut studio, 0, effect_part(1), "C00");
    type_at(&mut studio, 4, effect_part(1), "C40");
    select(&mut studio, 0..=4, effect_part(1));
    studio.keys(&["Ctrl+I"]);
    assert_eq!(
        (0..5).map(|row| studio.cell(0, row).more[0].unwrap().value).collect::<Vec<u8>>(),
        [0, 0x10, 0x20, 0x30, 0x40]
    );
    assert_eq!(effects_of(&studio, 0), ["S02", "C00"], "the first column is left alone");
    assert_eq!(studio.cell(0, 2).effect, None);
}

// ---- Swing

#[test]
fn a_pattern_has_the_swing_of_the_song_until_it_is_given_its_own() {
    let (mut studio, _) = with_pattern();
    assert_eq!((studio.app.pattern().unwrap().swing, studio.app.doc().swing), (None, 0));

    studio.run(Action::SetSongSwing(16));
    assert_eq!((studio.app.pattern().unwrap().swing, studio.app.doc().swing), (None, 16));
    assert_eq!(studio.app.undo_label(), Some("Change swing of the song"));

    studio.run(Action::SetSwing(Some(99)));
    assert_eq!(studio.app.pattern().unwrap().swing, Some(25), "25 is the most: half a row late");
    assert_eq!(studio.app.undo_label(), Some("Change swing"));
    studio.run(Action::SetSwing(None));
    assert_eq!(studio.app.pattern().unwrap().swing, None, "back to the swing of the song");
}
