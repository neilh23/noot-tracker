//! Patterns that follow the chords of the song, the pattern as it is heard under them, the
//! chord helper and scale lock.

mod common;

use common::*;
use noot_app::{Action, Cursor, KeyFor, KeyPicker, Selected, Tab, Tone, note_name};
use noot_core::TICKS_PER_BEAT as BEATS;
use noot_doc::{Cell, FollowMode, Id, Note, OwnMapping, Pattern};
use noot_music::{Chord, Key};
use std::sync::Arc;

const BAR: i64 = 4 * BEATS;

/// The top line of the pad of the mockups, as keys of the note keyboard in octave 4 and as
/// a tracker writes the notes: the fifth of A minor, a passing note, the third and the root.
const TOP_LINE: [(u32, &str); 4] = [(16, "E-5"), (14, "D-5"), (12, "C-5"), (9, "A-4")];

fn chord(name: &str) -> Chord {
    name.parse().unwrap()
}

fn a_minor() -> Key {
    "A minor".parse().unwrap()
}

/// A sine with a pattern of one bar: the top line, a note to the beat. Returns the pattern.
fn top_line() -> (Studio, Id) {
    let mut studio = Studio::new();
    let sine = studio.add_wired("noot.sine");
    studio.run(Action::AddPattern(sine));
    studio.run(Action::SetRows(16));
    for (beat, (key, _)) in TOP_LINE.iter().enumerate() {
        on_beat(&mut studio, beat as u32);
        studio.run(Action::EnterNote(*key));
    }
    let pattern = studio.app.pattern().unwrap().id;
    (studio, pattern)
}

/// The top line in a song in A minor: a bar each of these chords, with a block of the
/// pattern under each.
fn pad(chords: [&str; 4]) -> (Studio, Id) {
    let (mut studio, pattern) = top_line();
    studio.run(Action::ShowKeyPicker(KeyFor::Song));
    let picker = studio.app.key_picker.unwrap();
    studio.run(Action::SetKeyPicker(KeyPicker { key: a_minor(), ..picker }));
    studio.run(Action::ChooseKey);
    for (bar, name) in chords.iter().enumerate() {
        studio.run(Action::AddChord { start: bar as i64 * BAR, length: BAR, chord: chord(name) });
        studio.run(Action::AddBlock { pattern, start: bar as i64 * BAR });
    }
    (studio, pattern)
}

/// Puts the cursor on the note of a beat of the pattern.
fn on_beat(studio: &mut Studio, beat: u32) {
    studio.run(Action::SetCursor { cursor: Cursor { row: 4 * beat, track: 0, part: 0 }, select: false });
}

fn pattern(studio: &Studio) -> Arc<Pattern> {
    studio.app.pattern().unwrap().clone()
}

fn cell(studio: &Studio, beat: u32) -> Cell {
    pattern(studio).tracks[0].cells[&(4 * beat)]
}

/// The four notes of the pattern as the pattern editor shows them heard, in the time round
/// that begins at a bar of the song.
fn shown(studio: &Studio, bar: i64) -> Vec<String> {
    let pattern = pattern(studio);
    let heard = |beat: u32| studio.app.heard_step(&pattern, bar * BAR, 4 * beat, &cell(studio, beat)).unwrap();
    (0..4).map(|beat| note_name(heard(beat))).collect()
}

/// The note of a sound, from how many times it rises through zero.
fn note_of(sound: &[f32]) -> String {
    let cycles = sound.windows(2).filter(|pair| pair[0] < 0.0 && pair[1] >= 0.0).count();
    let hz = cycles as f64 * RATE as f64 / sound.len() as f64;
    note_name((69.0 + 12.0 * (hz / 440.0).log2()).round() as i32)
}

#[test]
fn a_pattern_follows_no_chords_until_it_is_told_to_and_then_it_was_written_against_the_chord_under_it() {
    let (mut studio, _) = pad(["Am", "F", "C", "G"]);
    assert_eq!(pattern(&studio).follow.mode, FollowMode::Off);
    assert_eq!(pattern(&studio).follow.reference, None);

    studio.run(Action::SetFollow(FollowMode::Smart));
    let follow = pattern(&studio).follow.clone();
    assert_eq!(
        (follow.mode, follow.reference, follow.close),
        (FollowMode::Smart, Some((chord("Am"), a_minor())), true)
    );
    assert_eq!(studio.app.status, "Follow chords: Smart, written against Am in A minor");
    assert_eq!(studio.app.undo_label(), Some("Follow chords: Smart"));

    // Another way of following keeps the chord it was written against.
    studio.run(Action::SetFollow(FollowMode::Lock));
    assert_eq!(pattern(&studio).follow.reference, Some((chord("Am"), a_minor())));
}

#[test]
fn the_ways_of_following_chords_come_one_after_the_other() {
    let (mut studio, _) = pad(["Am", "F", "C", "G"]);
    let mut seen = Vec::new();
    for _ in 0..4 {
        studio.run(Action::NextFollow);
        seen.push(pattern(&studio).follow.mode.name());
    }
    assert_eq!(seen, ["Lock", "Shift", "Smart", "Off"]);
}

#[test]
fn in_a_song_with_no_chords_a_pattern_that_follows_them_plays_as_written() {
    let (mut studio, pattern_id) = top_line();
    studio.run(Action::AddBlock { pattern: pattern_id, start: 0 });
    studio.run(Action::SetFollow(FollowMode::Shift));
    assert_eq!(pattern(&studio).follow.reference, None);
    assert_eq!(studio.app.status, "Follow chords: Shift. The song has no chords yet, so it plays as written");
    assert_eq!(shown(&studio, 0), TOP_LINE.map(|(_, name)| name));
}

#[test]
fn the_pattern_as_heard_is_what_the_engine_plays_under_each_chord() {
    let (mut studio, _) = pad(["Am", "F", "C", "G"]);
    studio.run(Action::SetFollow(FollowMode::Smart));
    let as_heard: Vec<Vec<String>> = (0..4).map(|bar| shown(&studio, bar)).collect();
    let expected = [
        ["E-5", "D-5", "C-5", "A-4"],
        ["C-5", "B-4", "A-4", "F-4"],
        ["G-5", "F-5", "E-5", "C-5"],
        ["D-5", "C-5", "B-4", "G-4"],
    ];
    assert_eq!(as_heard, expected, "the notes of the mockup of the pattern as heard");

    // The sine plays each note for a beat. Its pitch is taken from the middle of the beat.
    studio.settle();
    studio.run(Action::SetSongMode(true));
    studio.run(Action::PlayFromCursor);
    let sound = studio.sound(16 * BEAT);
    let played: Vec<String> = sound.chunks(BEAT).map(|beat| note_of(&beat[BEAT / 4..BEAT * 3 / 4])).collect();
    assert_eq!(played, as_heard.concat());
}

#[test]
fn the_last_chorus_goes_up_a_tone_in_one_step_with_what_plays_under_it() {
    // Two bars, and then the same two bars again: the last chorus.
    let (mut studio, _) = pad(["Am", "F", "Am", "F"]);
    studio.run(Action::SetFollow(FollowMode::Smart));
    studio.run(Action::ShowKeyPicker(KeyFor::New(2 * BAR)));
    let picker = studio.app.key_picker.unwrap();
    studio.run(Action::SetKeyPicker(KeyPicker { key: "B minor".parse().unwrap(), ..picker }));
    studio.run(Action::ChooseKey);

    let first = [["E-5", "D-5", "C-5", "A-4"], ["C-5", "B-4", "A-4", "F-4"]];
    let last = [["F#5", "E-5", "D-5", "B-4"], ["D-5", "C#5", "B-4", "G-4"]];
    let as_heard: Vec<Vec<String>> = (0..4).map(|bar| shown(&studio, bar)).collect();
    assert_eq!(as_heard[..2], first);
    assert_eq!(as_heard[2..], last, "each note a tone up");

    studio.run(Action::Undo);
    let as_heard: Vec<Vec<String>> = (0..4).map(|bar| shown(&studio, bar)).collect();
    assert_eq!(as_heard, [first, first].concat(), "one step to undo");
}

#[test]
fn the_pattern_is_heard_under_the_first_place_it_plays_or_another_that_is_chosen() {
    let (mut studio, _) = pad(["Am", "F", "C", "G"]);
    studio.run(Action::SetFollow(FollowMode::Smart));
    let passes = studio.app.passes(&pattern(&studio));
    assert_eq!(passes, [0, BAR, 2 * BAR, 3 * BAR], "each time round of each block");
    assert_eq!(studio.app.heard_from(), Some(0));
    assert_eq!(studio.app.chords_under(BAR, BAR), "F");

    studio.run(Action::HearUnder(2 * BAR));
    assert_eq!(studio.app.heard_from(), Some(2 * BAR));
    // A place where the song does not play the pattern is not a time round of it.
    studio.run(Action::HearUnder(7 * BAR));
    assert_eq!(studio.app.heard_from(), Some(0));
    assert_eq!(studio.app.chords_under(7 * BAR, BAR), "no chord");
}

#[test]
fn a_block_longer_than_its_pattern_has_a_time_round_for_each_time_the_pattern_plays() {
    let (mut studio, pattern_id) = top_line();
    studio.run(Action::AddBlock { pattern: pattern_id, start: 2 * BAR });
    let Selected::Block(id) = studio.app.view.selected else { panic!("no block") };
    studio.run(Action::ResizeBlock { id, length: 3 * BAR, done: true });
    assert_eq!(studio.app.passes(&pattern(&studio)), [2 * BAR, 3 * BAR, 4 * BAR]);
}

#[test]
fn the_pattern_cannot_be_changed_while_it_is_shown_as_heard() {
    let (mut studio, _) = pad(["Am", "F", "C", "G"]);
    studio.run(Action::ShowTab(Tab::Pattern));
    studio.keys(&["Ctrl+Shift+W"]);
    assert!(studio.app.view.as_heard);

    on_beat(&mut studio, 0);
    let before = pattern(&studio);
    for action in [Action::EnterNote(0), Action::Clear, Action::Transpose(1), Action::PinNote] {
        studio.run(action);
        let refused = "This is the pattern as it is heard, which cannot be changed. Go back to As written";
        assert_eq!(studio.app.status, refused);
    }
    assert_eq!(pattern(&studio), before);

    studio.keys(&["Ctrl+Shift+W"]);
    studio.run(Action::EnterNote(0));
    assert_eq!(
        note_name(match cell(&studio, 0).note {
            noot_doc::Note::On(step) => step,
            _ => panic!("no note"),
        }),
        "C-4"
    );
}

#[test]
fn a_pinned_note_is_never_changed_by_the_chords() {
    let (mut studio, _) = pad(["Am", "F", "C", "G"]);
    studio.run(Action::SetFollow(FollowMode::Smart));
    studio.run(Action::ShowTab(Tab::Pattern));
    on_beat(&mut studio, 3);
    studio.keys(&["P"]);
    assert!(cell(&studio, 3).pin);
    assert_eq!(studio.app.status, "The note is pinned: the chords never change it");
    assert_eq!(studio.app.undo_label(), Some("Pin note"));
    assert_eq!(shown(&studio, 3), ["D-5", "C-5", "B-4", "A-4"], "under G, all but the last note");

    studio.keys(&["P"]);
    assert!(!cell(&studio, 3).pin);
    assert_eq!(shown(&studio, 3), ["D-5", "C-5", "B-4", "G-4"]);

    // A row with no note has nothing to pin.
    studio.run(Action::SetCursor { cursor: Cursor { row: 1, track: 0, part: 0 }, select: false });
    studio.keys(&["P"]);
    assert_eq!(studio.app.status, "Put the cursor on a note to pin it");
    assert_eq!(pattern(&studio).tracks[0].cells.get(&1), None);
}

#[test]
fn a_mapping_of_my_own_starts_as_the_note_that_is_heard_and_is_changed_from_there() {
    let (mut studio, _) = pad(["Am", "F", "C", "G"]);
    studio.run(Action::SetFollow(FollowMode::Smart));
    on_beat(&mut studio, 0);
    studio.run(Action::AddOwnMapping(chord("G")));
    // The E is the fifth of A minor, and under G it is heard as the fifth of G: D.
    assert_eq!(pattern(&studio).follow.own, [OwnMapping { under: chord("G"), from: 4, to: 2 }]);

    // "Under G, play F instead."
    studio.run(Action::SetOwnMapping { which: 0, to: 5 });
    assert_eq!(shown(&studio, 3), ["F-5", "C-5", "B-4", "G-4"]);
    assert_eq!(shown(&studio, 1), ["C-5", "B-4", "A-4", "F-4"], "under F it goes by the rule");

    studio.run(Action::AddOwnMapping(chord("G")));
    assert_eq!(studio.app.status, "That note has a mapping under that chord already");
    studio.run(Action::SetCursor { cursor: Cursor { row: 1, track: 0, part: 0 }, select: false });
    studio.run(Action::AddOwnMapping(chord("F")));
    assert_eq!(studio.app.status, "Put the cursor on the note that is to play as another under that chord");
    assert_eq!(pattern(&studio).follow.own.len(), 1);

    studio.run(Action::RemoveOwnMapping(0));
    assert_eq!(shown(&studio, 3), ["D-5", "C-5", "B-4", "G-4"]);
}

#[test]
fn the_chord_a_pattern_was_written_against_is_chosen_from_the_chords_of_the_song() {
    let (mut studio, _) = pad(["Am", "F", "C", "G"]);
    studio.run(Action::SetFollow(FollowMode::Smart));
    let names: Vec<String> = studio.app.harmonies().iter().map(|(chord, key)| format!("{chord} in {key}")).collect();
    assert_eq!(names, ["Am in A minor", "F in A minor", "C in A minor", "G in A minor"]);

    studio.run(Action::SetReference(chord("F"), a_minor()));
    assert_eq!(studio.app.undo_label(), Some("Written against F in A minor"));
    assert_eq!(shown(&studio, 1), TOP_LINE.map(|(_, name)| name), "under F it is as it was written");
}

#[test]
fn without_keep_notes_close_a_note_goes_the_way_the_root_goes() {
    // From A the root goes up half an octave to Eb, and the third of the chord with it.
    let (mut studio, _) = pad(["Am", "F", "C", "Eb"]);
    studio.run(Action::SetFollow(FollowMode::Smart));
    assert_eq!(shown(&studio, 3)[2], "G-4", "kept close: the G nearest to the C that was written");

    studio.run(Action::SetKeepClose(false));
    assert_eq!(shown(&studio, 3)[2], "G-5");
    assert_eq!(studio.app.undo_label(), Some("Let notes go the way the root goes"));
}

#[test]
fn a_block_is_to_be_checked_by_ear_when_a_chord_under_it_is_outside_the_key() {
    // E major has a G#, which A minor has not.
    let (mut studio, _) = pad(["Am", "F", "C", "E"]);
    let blocks = studio.app.doc().lanes[0].blocks.clone();
    let guessed = |studio: &Studio| blocks.iter().map(|block| studio.app.guessed(block)).collect::<Vec<_>>();
    assert_eq!(guessed(&studio), [false; 4], "a pattern that does not follow chords has no scale to guess");

    studio.run(Action::SetFollow(FollowMode::Smart));
    assert_eq!(guessed(&studio), [false, false, false, true]);
    studio.run(Action::SetFollow(FollowMode::Shift));
    assert_eq!(guessed(&studio), [false; 4], "shift uses no scale");
}

#[test]
fn moving_a_chord_moves_the_blocks_that_are_locked_to_it_in_one_step() {
    let (mut studio, _) = pad(["Am", "F", "C", "G"]);
    let starts = |studio: &Studio| {
        let doc = studio.app.doc();
        let bars = |ticks: &mut dyn Iterator<Item = i64>| ticks.map(|tick| tick / BAR).collect::<Vec<_>>();
        (bars(&mut doc.chords.iter().map(|c| c.start)), bars(&mut doc.lanes[0].blocks.iter().map(|b| b.start)))
    };
    let g = studio.app.doc().chords[3].id;

    // A pattern that is off stays where it is.
    studio.run(Action::MoveChord { id: g, start: 5 * BAR, done: true });
    assert_eq!(starts(&studio), (vec![0, 1, 2, 5], vec![0, 1, 2, 3]));
    studio.run(Action::Undo);

    studio.run(Action::SetFollow(FollowMode::Lock));
    studio.run(Action::MoveChord { id: g, start: 5 * BAR, done: true });
    assert_eq!(starts(&studio), (vec![0, 1, 2, 5], vec![0, 1, 2, 5]));
    studio.run(Action::Undo);
    assert_eq!(starts(&studio), (vec![0, 1, 2, 3], vec![0, 1, 2, 3]));
}

// ---- The chord helper and scale lock

/// What the chord helper goes by: the chord, the key, and whether they are those the
/// pattern was written against.
fn helping(studio: &Studio) -> (Option<String>, Option<String>, bool) {
    let helper = studio.app.helper();
    (helper.chord.map(|chord| chord.to_string()), helper.key.map(|key| key.name()), helper.reference)
}

/// The note of a beat of the pattern, as a tracker writes it.
fn note_at(studio: &Studio, beat: u32) -> String {
    match cell(studio, beat).note {
        Note::On(step) => note_name(step),
        _ => "no note".into(),
    }
}

/// The song goes into another key at this place. Its chords stay as they are.
fn change_key(studio: &mut Studio, tick: i64, key: &str) {
    studio.run(Action::ShowKeyPicker(KeyFor::New(tick)));
    let picker = studio.app.key_picker.unwrap();
    studio.run(Action::SetKeyPicker(KeyPicker { key: key.parse().unwrap(), chords: false, ..picker }));
    studio.run(Action::ChooseKey);
}

#[test]
fn the_chord_helper_goes_by_the_chord_and_the_key_where_the_row_at_the_cursor_plays_in_the_song() {
    let (mut studio, _) = pad(["Am", "F", "C", "G"]);
    on_beat(&mut studio, 0);
    assert_eq!(helping(&studio), (Some("Am".into()), Some("A minor".into()), false));

    // The song plays the pattern again a bar later, under F.
    studio.run(Action::HearUnder(BAR));
    assert_eq!(helping(&studio).0, Some("F".into()));

    // A change of key half way through that bar: the rows from there on are in the new key.
    change_key(&mut studio, BAR + 2 * BEATS, "A Dorian");
    assert_eq!(helping(&studio).1, Some("A minor".into()));
    on_beat(&mut studio, 2);
    assert_eq!(helping(&studio), (Some("F".into()), Some("A Dorian".into()), false));
}

#[test]
fn for_a_pattern_the_song_does_not_play_the_helper_goes_by_the_cursor_of_the_song_editor() {
    let (mut studio, _) = pad(["Am", "F", "C", "G"]);
    let sine = pattern(&studio).module;
    studio.run(Action::AddPattern(sine));
    studio.run(Action::SetSongCursor(2 * BAR));
    assert_eq!(helping(&studio), (Some("C".into()), Some("A minor".into()), false));
    studio.run(Action::SetSongCursor(9 * BAR));
    assert_eq!(helping(&studio), (None, Some("A minor".into()), false), "past the last chord");
}

#[test]
fn for_a_pattern_that_changes_pitch_the_helper_goes_by_what_it_was_written_against() {
    let (mut studio, _) = pad(["Am", "F", "C", "G"]);
    studio.run(Action::SetFollow(FollowMode::Smart));
    studio.run(Action::HearUnder(2 * BAR));
    assert_eq!(helping(&studio), (Some("Am".into()), Some("A minor".into()), true), "not the C it is heard under");

    studio.run(Action::SetFollow(FollowMode::Lock));
    assert_eq!(helping(&studio), (Some("C".into()), Some("A minor".into()), false));
}

#[test]
fn the_helper_says_which_notes_are_in_the_chord_and_which_are_only_in_the_key() {
    let (studio, _) = pad(["Am", "F", "C", "G"]);
    let helper = studio.app.helper();
    let (chord, key, neither) = (Tone::InChord, Tone::InKey, Tone::Outside);
    // The twelve notes from C up, under A minor in A minor: C, C#, D, D#, E, F, F#, G, G#, A, A#, B.
    let tones: Vec<Tone> = (60..72).map(|step| helper.tone(step)).collect();
    assert_eq!(tones, [chord, neither, key, neither, chord, key, neither, key, neither, chord, neither, key]);
}

#[test]
fn scale_lock_lets_only_the_notes_of_the_key_be_typed() {
    let (mut studio, _) = pad(["Am", "F", "C", "G"]);
    studio.run(Action::ShowTab(Tab::Pattern));
    studio.keys(&["Alt+L"]);
    assert!(studio.app.view.scale_lock);
    assert_eq!(studio.app.status, "Scale lock is on: only the notes of A minor can be typed here");

    // The second note key is C#, which A minor has not. The note that was there stays.
    on_beat(&mut studio, 0);
    studio.run(Action::EnterNote(1));
    assert_eq!(studio.app.status, "Scale lock: C# is not in A minor");
    assert_eq!(note_at(&studio, 0), "E-5");
    studio.run(Action::EnterNote(2));
    assert_eq!(note_at(&studio, 0), "D-4");

    studio.keys(&["Alt+L"]);
    assert_eq!(studio.app.status, "Scale lock is off");
    on_beat(&mut studio, 0);
    studio.run(Action::EnterNote(1));
    assert_eq!(note_at(&studio, 0), "C#4");
}

#[test]
fn scale_lock_goes_by_the_reference_key_of_a_pattern_that_changes_pitch() {
    // From its second bar the song is in A Dorian, which has an F#.
    let (mut studio, _) = pad(["Am", "F", "C", "G"]);
    change_key(&mut studio, BAR, "A Dorian");
    studio.run(Action::HearUnder(BAR));
    studio.run(Action::ToggleScaleLock);
    on_beat(&mut studio, 0);
    studio.run(Action::EnterNote(6));
    assert_eq!(note_at(&studio, 0), "F#4", "in the key where the row plays");

    // Written against A minor in A minor, where the pattern first plays.
    studio.run(Action::SetFollow(FollowMode::Smart));
    on_beat(&mut studio, 1);
    studio.run(Action::EnterNote(6));
    assert_eq!(studio.app.status, "Scale lock: F# is not in A minor");
    assert_eq!(note_at(&studio, 1), "D-5");
}

#[test]
fn where_there_is_no_key_scale_lock_lets_every_note_through() {
    let (mut studio, _) = top_line();
    studio.run(Action::ToggleScaleLock);
    assert_eq!(studio.app.status, "Scale lock is on. There is no key here yet, so every note can be typed");
    on_beat(&mut studio, 0);
    studio.run(Action::EnterNote(1));
    assert_eq!(note_at(&studio, 0), "C#4");
}
