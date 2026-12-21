//! Patterns that follow the chords of the song: the panel of the pattern, the pattern as it
//! is heard, what the song editor says of a block, and the chord helper with scale lock.

mod common;

use common::Display;
use egui::{Key, Modifiers, Pos2};
use noot_app::{Action, Cursor, KeyFor, KeyPicker, Selected, Tab};
use noot_core::TICKS_PER_BEAT as BEAT;
use noot_doc::{Follow, FollowMode, OwnMapping};

const BAR: i64 = 4 * BEAT;

/// A synth with a pattern of one bar, shown in the pattern editor: E-5 D-5 C-5 A-4, a note
/// to the beat. The song is in A minor, with a bar each of these chords and a block of the
/// pattern under each. The cursor is on the first note.
fn pad(chords: [&str; 4]) -> Display {
    let mut display = Display::new();
    let synth = display.add("noot.synth", [200.0, 200.0]);
    display.run(Action::AddPattern(synth));
    display.run(Action::SetRows(16));
    for (beat, key) in [16, 14, 12, 9].into_iter().enumerate() {
        display.run(Action::SetCursor { cursor: Cursor { row: 4 * beat as u32, track: 0, part: 0 }, select: false });
        display.run(Action::EnterNote(key));
    }
    display.run(Action::SetCursor { cursor: Cursor { row: 0, track: 0, part: 0 }, select: false });
    let pattern = display.app.pattern().unwrap().id;
    display.run(Action::ShowKeyPicker(KeyFor::Song));
    let picker = display.app.key_picker.unwrap();
    display.run(Action::SetKeyPicker(KeyPicker { key: "A minor".parse().unwrap(), ..picker }));
    display.run(Action::ChooseKey);
    for (bar, name) in chords.iter().enumerate() {
        display.run(Action::AddChord { start: bar as i64 * BAR, length: BAR, chord: name.parse().unwrap() });
        display.run(Action::AddBlock { pattern, start: bar as i64 * BAR });
    }
    display.run(Action::ShowTab(Tab::Pattern));
    display
}

fn follow(display: &Display) -> Follow {
    display.app.pattern().unwrap().follow.clone()
}

/// A row of the menu that is open: the copy of its name under the heading of the menu.
fn in_menu(display: &Display, heading: &str, name: &str) -> Pos2 {
    let heading = display.find(heading);
    let under = display.all(name).into_iter().find(|at| at.y > heading.y && (at.x - heading.x).abs() < 120.0);
    under.unwrap_or_else(|| panic!("{name} is not in the menu"))
}

/// Which of these notes are in the grid.
fn in_grid(display: &Display, notes: [&str; 4]) -> [bool; 4] {
    notes.map(|note| display.shows(note))
}

#[test]
fn the_way_a_pattern_follows_the_chords_is_chosen_in_its_panel() {
    let mut display = pad(["Am", "F", "C", "G"]);
    assert!(display.shows("FOLLOW CHORDS") && display.shows("Never moves or changes pitch"));
    assert!(!display.shows("Written against"), "a pattern that keeps its pitch was written against nothing");

    display.click_on("Smart");
    assert_eq!(follow(&display).mode, FollowMode::Smart);
    assert!(display.shows("Each note keeps its job in the chord"));
    assert!(display.shows("Am in A min"), "written against the chord under the first place it plays");

    display.click_on("Shift");
    assert!(display.shows("All of it moves as far as the root") && display.shows("Am in A min"));
    // The transport bar has a "Lock" too, above this one.
    let lock = display.all("Lock").into_iter().find(|at| at.y > display.find("FOLLOW CHORDS").y).unwrap();
    display.click(lock);
    assert!(display.shows("Moves with the chords, pitch stays") && !display.shows("Written against"));
}

#[test]
fn the_pattern_is_shown_as_it_is_heard_under_the_chords_of_one_of_the_places_it_plays() {
    let mut display = pad(["Am", "F", "C", "G"]);
    display.click_on("Smart");
    assert_eq!(in_grid(&display, ["E-5", "D-5", "C-5", "A-4"]), [true; 4]);

    display.click_on("As heard");
    assert!(display.app.view.as_heard);
    assert!(display.shows("at bar 1.1: Am"), "the first place the song plays it");
    assert_eq!(in_grid(&display, ["E-5", "D-5", "C-5", "A-4"]), [true; 4], "under the chord it was written against");

    display.click_on("at bar 1.1: Am");
    assert!(display.shows("HEAR IT UNDER") && display.shows("bar 4.1"));
    display.click(in_menu(&display, "HEAR IT UNDER", "bar 2.1"));
    assert!(display.shows("at bar 2.1: F"));
    assert_eq!(
        in_grid(&display, ["C-5", "B-4", "A-4", "F-4"]),
        [true; 4],
        "the fifth, a passing note, the third, the root"
    );
    assert!(!display.shows("E-5"));

    display.click_on("As written");
    assert_eq!(in_grid(&display, ["E-5", "D-5", "C-5", "A-4"]), [true; 4]);
    assert!(!display.shows("at bar 2.1: F"));
}

#[test]
fn a_note_key_changes_nothing_in_the_pattern_as_heard_and_the_status_line_says_why() {
    let mut display = pad(["Am", "F", "C", "G"]);
    display.click_on("As heard");
    let before = display.app.pattern().unwrap().clone();
    display.press(Key::Z);
    assert_eq!(display.app.pattern().unwrap(), &before);
    assert!(display.shows("This is the pattern as it is heard, which cannot be changed. Go back to As written"));
}

#[test]
fn the_chord_a_pattern_was_written_against_is_picked_from_the_chords_of_the_song() {
    let mut display = pad(["Am", "F", "C", "G"]);
    display.click_on("Smart");
    display.click_on("Am in A min");
    let heading = "THE CHORD IT WAS WRITTEN AGAINST";
    assert!(display.shows(heading));
    display.click(in_menu(&display, heading, "C"));
    assert_eq!(follow(&display).reference, Some(("C".parse().unwrap(), "A minor".parse().unwrap())));
    assert!(display.shows("C in A min"));
}

#[test]
fn keep_notes_close_is_switched_off_and_on_in_the_panel() {
    let mut display = pad(["Am", "F", "C", "G"]);
    display.click_on("Smart");
    display.click(display.beside("Keep notes close", "On"));
    assert!(!follow(&display).close);
    display.click(display.beside("Keep notes close", "Off"));
    assert!(follow(&display).close);
}

#[test]
fn a_mapping_of_my_own_is_made_for_the_note_at_the_cursor_and_stepped_to_the_note_it_is_to_play() {
    let mut display = pad(["Am", "F", "C", "G"]);
    display.click_on("Smart");
    display.click(display.beside("Own mappings", "+"));
    display.click(in_menu(&display, "THE NOTE AT THE CURSOR, UNDER", "G"));
    // The E at the cursor is the fifth of A minor: under G it is heard as the fifth of G.
    assert_eq!(follow(&display).own, [OwnMapping { under: "G".parse().unwrap(), from: 4, to: 2 }]);
    assert!(display.shows("Under G, E plays"));

    // Up from D to F, a semitone at a time.
    for _ in 0..3 {
        display.click(display.beside("Under G, E plays", "+"));
    }
    assert_eq!(follow(&display).own[0].to, 5);
    display.click_on("As heard");
    display.click_on("at bar 1.1: Am");
    display.click(in_menu(&display, "HEAR IT UNDER", "bar 4.1"));
    assert_eq!(in_grid(&display, ["F-5", "C-5", "B-4", "G-4"]), [true; 4]);

    display.click(display.beside("Under G, E plays", "x"));
    assert!(follow(&display).own.is_empty() && !display.shows("Under G, E plays"));
}

#[test]
fn p_pins_the_note_at_the_cursor_and_the_panel_counts_the_pinned_notes() {
    let mut display = pad(["Am", "F", "C", "G"]);
    display.click_on("Smart");
    assert!(display.shows("Pinned notes, never changed: 0"));
    display.press(Key::P);
    assert!(display.app.pattern().unwrap().tracks[0].cells[&0].pin);
    assert!(display.shows("Pinned notes, never changed: 1"));

    // Under F the pinned E stays, and the notes after it go by the rule.
    display.click_on("As heard");
    display.click_on("at bar 1.1: Am");
    display.click(in_menu(&display, "HEAR IT UNDER", "bar 2.1"));
    assert_eq!(in_grid(&display, ["E-5", "B-4", "A-4", "F-4"]), [true; 4]);
}

#[test]
fn the_song_editor_says_of_a_block_how_it_follows_the_chords_and_when_it_is_to_be_checked_by_ear() {
    // E major has a G#, which A minor has not.
    let mut display = pad(["Am", "F", "C", "E"]);
    let blocks = display.app.doc().lanes[0].blocks.clone();
    display.run(Action::ShowTab(Tab::Song));
    display.run(Action::Select(Selected::Block(blocks[3].id)));
    assert!(!display.shows("Follows the chords: Smart") && !display.shows("Check by ear: a chord under it is"));
    assert_eq!(display.count("!"), 1, "the warning sign of the chord that is outside the key");

    display.run(Action::SetFollow(FollowMode::Smart));
    assert!(display.shows("Follows the chords: Smart"));
    assert!(display.shows("Check by ear: a chord under it is"), "under E, the scale for the passing notes was guessed");
    assert_eq!(display.count("!"), 2, "and now the warning sign of the block under it");

    display.run(Action::Select(Selected::Block(blocks[0].id)));
    assert!(display.shows("Follows the chords: Smart") && !display.shows("Check by ear: a chord under it is"));
}

// ---- The chord helper and scale lock

/// Whether a label of the chord helper has this value on its line. The transport has a KEY
/// of its own, higher up: the label of the helper is the lowest copy.
fn beside_label(display: &Display, label: &str, value: &str) -> bool {
    let lowest = display.all(label).into_iter().max_by(|a, b| a.y.total_cmp(&b.y));
    let label = lowest.unwrap_or_else(|| panic!("\"{label}\" is not on the screen"));
    display.all(value).into_iter().any(|at| (at.y - label.y).abs() < 4.0 && at.x > label.x)
}

#[test]
fn the_chord_helper_shows_the_chord_and_the_key_where_the_row_at_the_cursor_plays() {
    let mut display = pad(["Am", "F", "C", "G"]);
    assert!(!display.shows("TYPING KEYS - OCTAVE 4"));
    display.click_on("Chord helper");
    assert!(display.app.view.chord_helper);
    assert!(display.shows("The chord and the key where this row plays in the song"));
    assert!(beside_label(&display, "CHORD", "Am") && beside_label(&display, "KEY", "A minor"));
    assert!(display.shows("TYPING KEYS - OCTAVE 5") && display.shows("TYPING KEYS - OCTAVE 4"));
    assert!(display.shows("in the chord") && display.shows("in the key"));

    // Alt+C shuts it and opens it.
    display.press_with(Modifiers::ALT, Key::C);
    assert!(!display.app.view.chord_helper && !display.shows("TYPING KEYS - OCTAVE 4"));
}

#[test]
fn for_a_pattern_that_changes_pitch_the_helper_says_what_the_note_at_the_cursor_is_and_becomes() {
    let mut display = pad(["Am", "F", "C", "G"]);
    display.click_on("Smart");
    display.click_on("Chord helper");
    assert!(display.shows("The chord and the key the pattern was written against"));
    assert!(beside_label(&display, "REFERENCE CHORD", "Am") && beside_label(&display, "REFERENCE KEY", "A minor"));
    assert!(display.shows("AT THE CURSOR - ROW 0, TRACK 1"));
    assert!(beside_label(&display, "You typed", "E-5") && beside_label(&display, "Its job in Am", "the fifth"));
    assert!(beside_label(&display, "Heard at bar 1.1, under Am", "E-5 (fifth of Am)"));

    // The places the song plays the pattern, with the track as it is heard in each. A click
    // on one makes it the place the pattern is heard under.
    assert!(display.shows("TRACK 1 AS HEARD IN THE SONG"));
    assert!(
        beside_label(&display, "bar 2.1", "C-5 B-4 A-4 F-4") && beside_label(&display, "bar 4.1", "D-5 C-5 B-4 G-4")
    );
    display.click_on("bar 2.1");
    assert_eq!(display.app.heard_from(), Some(BAR));
    assert!(beside_label(&display, "Heard at bar 2.1, under F", "C-5 (fifth of F)"));

    // The D on the second beat is in neither chord: it keeps its place in the key.
    display.run(Action::SetCursor { cursor: Cursor { row: 4, track: 0, part: 0 }, select: false });
    assert!(beside_label(&display, "Its job in Am", "a passing note"));
    assert!(beside_label(&display, "Heard at bar 2.2, under F", "B-4"));
}

#[test]
fn scale_lock_is_switched_on_in_the_helper_and_keeps_out_the_notes_the_key_has_not() {
    let mut display = pad(["Am", "F", "C", "G"]);
    display.click_on("Chord helper");
    display.click(display.beside("Scale lock", "Off"));
    assert!(display.app.view.scale_lock);

    // S is the C# above the C of the Z key.
    display.press(Key::S);
    assert!(display.shows("Scale lock: C# is not in A minor"));
    assert!(display.shows("E-5"), "the note at the cursor is as it was");
    display.press(Key::Z);
    assert!(display.shows("C-4") && !display.shows("E-5"));
}
