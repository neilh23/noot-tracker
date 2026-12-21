//! The chord track: the key of the song, its chords and its changes of key.

mod common;

use common::*;
use noot_app::{Action, KeyFor, KeyPicker, Selected, Tab};
use noot_core::TICKS_PER_BEAT as BEATS;
use noot_doc::Id;
use noot_music::{Chord, Key};

fn chord(name: &str) -> Chord {
    name.parse().unwrap()
}

fn key(name: &str) -> Key {
    name.parse().unwrap()
}

/// The chord track as the names of its chords.
fn names(studio: &Studio) -> String {
    studio.app.doc().chords.iter().map(|c| c.chord.to_string()).collect::<Vec<_>>().join(" ")
}

/// The changes of key as (place in beats, key).
fn key_changes(studio: &Studio) -> Vec<(i64, String)> {
    studio.app.doc().key_changes.iter().map(|c| (c.tick / BEATS, c.key.to_string())).collect()
}

/// Opens the key picker, chooses a key in it and says whether the chords go too.
fn choose(studio: &mut Studio, target: KeyFor, name: &str, chords: bool) {
    studio.run(Action::ShowKeyPicker(target));
    let picker = studio.app.key_picker.expect("the key picker is open");
    studio.run(Action::SetKeyPicker(KeyPicker { key: key(name), chords, ..picker }));
    studio.run(Action::ChooseKey);
}

/// A song in A minor with a bar each of Am F C G, twice over.
fn in_a_minor() -> Studio {
    let mut studio = Studio::new();
    studio.run(Action::ShowTab(Tab::Song));
    choose(&mut studio, KeyFor::Song, "A minor", false);
    for (bar, name) in ["Am", "F", "C", "G", "Am", "F", "C", "G"].iter().enumerate() {
        studio.run(Action::AddChord { start: bar as i64 * 4 * BEATS, length: 4 * BEATS, chord: chord(name) });
    }
    studio
}

fn selected_chord(studio: &Studio) -> Id {
    match studio.app.view.selected {
        Selected::Chord(id) => id,
        _ => panic!("no chord is selected: {}", studio.app.status),
    }
}

#[test]
fn a_song_has_no_key_until_it_is_given_one_in_the_key_picker() {
    let mut studio = Studio::new();
    assert_eq!(studio.app.key_now(), None);

    studio.run(Action::SetSongKey);
    let picker = studio.app.key_picker.unwrap();
    assert_eq!((picker.target, picker.key.name().as_str()), (KeyFor::Song, "C major"), "it starts on C major");
    studio.run(Action::SetKeyPicker(KeyPicker { key: key("D Dorian"), ..picker }));
    assert_eq!(studio.app.doc().key, None, "nothing is changed until the key is chosen");
    studio.run(Action::ChooseKey);

    assert_eq!(studio.app.doc().key, Some(key("D Dorian")));
    assert_eq!(studio.app.key_picker, None);
    assert_eq!(studio.app.undo_label(), Some("Set the key to D Dorian"));
    assert_eq!(studio.app.status, "Key: D Dorian");
}

#[test]
fn closing_the_key_picker_changes_nothing() {
    let mut studio = in_a_minor();
    studio.run(Action::ShowKeyPicker(KeyFor::Song));
    let picker = studio.app.key_picker.unwrap();
    assert_eq!(picker.key, key("A minor"), "it opens on the key in force");
    studio.run(Action::SetKeyPicker(KeyPicker { key: key("B minor"), ..picker }));
    studio.run(Action::CloseKeyPicker);
    assert_eq!((studio.app.key_picker, studio.app.doc().key), (None, Some(key("A minor"))));
}

#[test]
fn a_chord_is_added_at_the_cursor_for_a_bar_and_named_by_typing() {
    let mut studio = in_a_minor();
    studio.run(Action::SetSongCursor(32 * BEATS));
    studio.run(Action::AddChordHere);
    assert_eq!(names(&studio), "Am F C G Am F C G Am", "the home chord of the key");
    let new = selected_chord(&studio);
    let added = *studio.app.doc().chords.last().unwrap();
    assert_eq!((added.id, added.start, added.length), (new, 32 * BEATS, 4 * BEATS));

    studio.run(Action::NameChord { id: new, name: "E major".into() });
    assert_eq!(names(&studio), "Am F C G Am F C G E");
    assert_eq!(studio.app.undo_label(), Some("Change chord to E"));

    studio.run(Action::NameChord { id: new, name: "E wobbly".into() });
    assert_eq!(names(&studio), "Am F C G Am F C G E", "what is not a chord changes nothing");
    assert!(studio.app.status.starts_with("\"E wobbly\" is not a chord"), "{}", studio.app.status);
}

#[test]
fn a_new_chord_stops_where_the_next_one_starts() {
    let mut studio = Studio::new();
    studio.run(Action::AddChord { start: 2 * BEATS, length: 4 * BEATS, chord: chord("F") });
    studio.run(Action::AddChordAt(0));
    let first = studio.app.doc().chords[0];
    assert_eq!((first.chord, first.length), (chord("C"), 2 * BEATS), "C major in a song with no key");
}

#[test]
fn a_chord_is_moved_resized_and_deleted_and_cannot_be_put_on_another() {
    let mut studio = in_a_minor();
    let last = studio.app.doc().chords[7].id;
    studio.run(Action::MoveChord { id: last, start: 36 * BEATS, done: true });
    studio.run(Action::ResizeChord { id: last, length: 8 * BEATS, done: true });
    let moved = studio.app.doc().chords[7];
    assert_eq!((moved.start, moved.length), (36 * BEATS, 8 * BEATS));

    studio.run(Action::MoveChord { id: last, start: 2 * BEATS, done: true });
    assert_eq!(studio.app.doc().chords[7].start, 36 * BEATS);
    assert_eq!(studio.app.status, "there is another chord in the way");

    studio.run(Action::Select(Selected::Chord(last)));
    studio.run(Action::DeleteSelected);
    assert_eq!(names(&studio), "Am F C G Am F C");
    assert_eq!(studio.app.view.selected, Selected::Nothing);
}

#[test]
fn a_change_of_key_is_added_at_the_cursor_and_takes_the_chords_after_it_up_a_tone() {
    let mut studio = in_a_minor();
    studio.run(Action::SetSongCursor(16 * BEATS));
    studio.run(Action::AddKeyChangeHere);
    let picker = studio.app.key_picker.unwrap();
    assert_eq!((picker.target, picker.key, picker.chords), (KeyFor::New(16 * BEATS), key("A minor"), true));

    // What would be moved is shown before anything is.
    let picker = KeyPicker { key: key("B minor"), ..picker };
    studio.run(Action::SetKeyPicker(picker));
    let moved: Vec<String> =
        studio.app.chords_moved_by(picker).iter().map(|(was, to)| format!("{} {to}", was.chord)).collect();
    assert_eq!(moved, ["Am Bm", "F G", "C D", "G A"]);
    assert_eq!(names(&studio), "Am F C G Am F C G");

    studio.run(Action::ChooseKey);
    assert_eq!(names(&studio), "Am F C G Bm G D A");
    assert_eq!(key_changes(&studio), [(16, "B minor".into())]);
    assert_eq!(studio.app.status, "Key: A minor to B minor, 4 chords moved with it");
    assert!(matches!(studio.app.view.selected, Selected::KeyChange(_)));

    studio.run(Action::Undo);
    assert_eq!((names(&studio).as_str(), key_changes(&studio)), ("Am F C G Am F C G", vec![]), "one step");
}

#[test]
fn a_change_of_key_can_leave_the_chords_where_they_are() {
    let mut studio = in_a_minor();
    choose(&mut studio, KeyFor::New(16 * BEATS), "A Dorian", false);
    assert_eq!(names(&studio), "Am F C G Am F C G");
    assert_eq!(key_changes(&studio), [(16, "A Dorian".into())]);
    assert_eq!(studio.app.status, "Key: A minor to A Dorian");
}

#[test]
fn a_change_of_key_is_given_another_key_moved_and_deleted() {
    let mut studio = in_a_minor();
    choose(&mut studio, KeyFor::New(16 * BEATS), "B minor", true);
    let Selected::KeyChange(change) = studio.app.view.selected else { panic!("no change of key was added") };

    studio.run(Action::ShowKeyPicker(KeyFor::Change(change)));
    assert_eq!(studio.app.key_picker.unwrap().key, key("B minor"), "it opens on the key of the change");
    assert!(!studio.app.key_picker.unwrap().chords, "the chords stay unless they are asked for");
    choose(&mut studio, KeyFor::Change(change), "C minor", true);
    assert_eq!(names(&studio), "Am F C G Cm Ab Eb Bb");

    studio.run(Action::MoveKeyChange { id: change, tick: 24 * BEATS, done: true });
    assert_eq!(key_changes(&studio), [(24, "C minor".into())]);
    assert_eq!(names(&studio), "Am F C G Cm Ab Eb Bb", "moving a change of key moves no chord");

    studio.run(Action::DeleteSelected);
    assert_eq!(key_changes(&studio), []);
}

#[test]
fn a_change_of_key_at_the_very_start_is_the_key_of_the_song() {
    let mut studio = in_a_minor();
    studio.run(Action::SetSongCursor(0));
    studio.run(Action::AddKeyChangeHere);
    assert_eq!(studio.app.key_picker.unwrap().target, KeyFor::Song);
}

#[test]
fn the_transport_has_the_key_and_the_chord_at_the_cursor_or_where_the_song_has_got_to() {
    let mut studio = in_a_minor();
    choose(&mut studio, KeyFor::New(16 * BEATS), "B minor", true);
    let now =
        |studio: &Studio| (studio.app.key_now().map(|k| k.short_name()), studio.app.chord_now().map(|c| c.to_string()));

    studio.run(Action::SetSongCursor(4 * BEATS));
    assert_eq!(now(&studio), (Some("A min".into()), Some("F".into())));
    studio.run(Action::SetSongCursor(20 * BEATS));
    assert_eq!(now(&studio), (Some("B min".into()), Some("G".into())));
    studio.run(Action::SetSongCursor(64 * BEATS));
    assert_eq!(now(&studio), (Some("B min".into()), None), "past the last chord");

    // While the song plays it is where the song is: a second at 120 is two beats. The song
    // needs a block to play through, or it would stop at once.
    let sine = studio.add_wired("noot.sine");
    studio.run(Action::AddPattern(sine));
    let pattern = studio.app.pattern().unwrap().id;
    studio.run(Action::AddBlock { pattern, start: 16 * BEATS });
    studio.settle();
    studio.run(Action::SetSongMode(true));
    studio.run(Action::SetSongCursor(15 * BEATS));
    studio.run(Action::PlayFromCursor);
    studio.sound(RATE);
    studio.app.tick();
    assert_eq!(now(&studio), (Some("B min".into()), Some("Bm".into())), "two beats on, in the next bar");
}

#[test]
fn moving_a_part_of_the_song_takes_its_chords_and_its_change_of_key_with_it() {
    let mut studio = in_a_minor();
    choose(&mut studio, KeyFor::New(16 * BEATS), "B minor", true);
    // The second half, which is in B minor, goes to the start.
    studio.run(Action::MoveTime { from: 16 * BEATS, to: 32 * BEATS, at: 0 });
    assert_eq!(names(&studio), "Bm G D A Am F C G");
    assert_eq!(studio.app.doc().key, Some(key("B minor")));
    // The first half keeps the key it had, and so does whatever comes after the end.
    assert_eq!(key_changes(&studio), [(16, "A minor".into()), (32, "B minor".into())]);
}

#[test]
fn the_commands_of_the_chord_track_are_found_by_the_command_search() {
    let studio = Studio::new();
    for name in ["Set the key of the song", "Add key change", "Add chord"] {
        assert!(noot_app::COMMANDS.iter().any(|command| command.name == name), "{name}");
    }
    assert_eq!(studio.app.key_picker, None);
}
