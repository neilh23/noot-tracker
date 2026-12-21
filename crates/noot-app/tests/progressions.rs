//! The chord progression editor: a series of chords that is written and heard on its own,
//! kept with the project, and put on the chord track of the song.

mod common;

use common::*;
use noot_app::{Action, Audition, COMMON, KeyFor, KeyPicker, Tab};
use noot_core::TICKS_PER_BEAT as BEATS;
use noot_doc::{Progression, ProgressionChord};
use std::f64::consts::TAU;

const BAR: i64 = 4 * BEATS;

fn typed(studio: &mut Studio, names: &[&str]) {
    for name in names {
        studio.run(Action::TypeChord(name.to_string()));
    }
}

/// A progression with a bar of each of these chords.
fn a_bar_each(name: &str, chords: &[&str]) -> Progression {
    let chords = chords.iter().map(|chord| ProgressionChord { chord: chord.parse().unwrap(), length: BAR });
    Progression { name: name.into(), chords: chords.collect() }
}

/// The chords of a progression, each with how many bars it lasts.
fn bars_of(progression: &Progression) -> String {
    let chords = progression.chords.iter().map(|c| format!("{} {}", c.chord, c.length as f64 / BAR as f64));
    chords.collect::<Vec<_>>().join(", ")
}

/// The progression that is being written.
fn written(studio: &Studio) -> String {
    bars_of(&studio.app.view.progression)
}

/// The chord track as (chord, the bar it starts in counted from 1, how many bars).
fn track(studio: &Studio) -> Vec<(String, i64, i64)> {
    studio.app.doc().chords.iter().map(|c| (c.chord.to_string(), c.start / BAR + 1, c.length / BAR)).collect()
}

fn set_key(studio: &mut Studio, name: &str) {
    studio.run(Action::ShowKeyPicker(KeyFor::Song));
    let picker = studio.app.key_picker.expect("the key picker is open");
    studio.run(Action::SetKeyPicker(KeyPicker { key: name.parse().unwrap(), ..picker }));
    studio.run(Action::ChooseKey);
}

/// How much of a pitch there is in a sound.
fn level_of(sound: &[f32], hz: f64) -> f64 {
    let turn = |frame: usize| TAU * hz * frame as f64 / RATE as f64;
    let with = |wave: fn(f64) -> f64| sound.iter().enumerate().map(|(i, s)| *s as f64 * wave(turn(i))).sum::<f64>();
    with(f64::sin).hypot(with(f64::cos)) * 2.0 / sound.len() as f64
}

#[test]
fn the_chord_editor_is_opened_and_shut_with_c_in_the_song_editor() {
    let mut studio = Studio::new();
    studio.run(Action::ShowTab(Tab::Song));
    assert!(!studio.app.view.chord_editor);
    studio.keys(&["C"]);
    assert!(studio.app.view.chord_editor);
    studio.keys(&["C"]);
    assert!(!studio.app.view.chord_editor);
}

#[test]
fn chords_are_typed_by_their_names_and_each_lasts_a_bar() {
    let mut studio = Studio::new();
    typed(&mut studio, &["E major", "C minor 7", "F add6", "G/B"]);
    assert_eq!(written(&studio), "E 1, Cm7 1, F6 1, G/B 1");

    typed(&mut studio, &["H minor"]);
    assert_eq!(
        studio.app.status,
        "\"H minor\" is not a chord. A chord is typed as E major, C minor 7, Cm7, F add6 or G/B"
    );
    assert_eq!(written(&studio), "E 1, Cm7 1, F6 1, G/B 1", "nothing is added");
}

#[test]
fn a_chord_that_is_clicked_goes_on_the_end_of_the_progression() {
    let mut studio = Studio::new();
    typed(&mut studio, &["Am"]);
    studio.run(Action::AddToProgression("F".parse().unwrap()));
    assert_eq!(written(&studio), "Am 1, F 1");
}

#[test]
fn the_common_progressions_are_listed_by_name_with_their_numerals() {
    let listed: Vec<(&str, String)> = COMMON.iter().map(|common| (common.name, common.numerals())).collect();
    let expected = [
        ("Minor pop", "i - VI - III - VII"),
        ("Four chords", "I - V - vi - IV"),
        ("Jazz turnaround", "ii7 - V7 - Imaj7"),
        ("Andalusian cadence", "i - VII - VI - V"),
        ("12-bar blues", "I - IV - I - V - IV - I"),
        ("Fifties", "I - vi - IV - V"),
    ];
    assert_eq!(listed, expected.map(|(name, numerals)| (name, numerals.to_string())));
}

#[test]
fn a_common_progression_is_taken_up_on_the_home_note_of_the_key() {
    let common = |name: &str| COMMON.iter().position(|common| common.name == name).unwrap();
    let mut studio = Studio::new();
    studio.run(Action::LoadCommon(common("Four chords")));
    assert_eq!(written(&studio), "C 1, G 1, Am 1, F 1", "on C in a song with no key");
    assert_eq!(studio.app.view.progression.name, "Four chords");

    set_key(&mut studio, "E minor");
    studio.run(Action::LoadCommon(common("Andalusian cadence")));
    assert_eq!(written(&studio), "Em 1, D 1, C 1, B 1");

    studio.run(Action::LoadCommon(common("12-bar blues")));
    assert_eq!(written(&studio), "E 4, A 2, E 2, B 1, A 1, E 2");
    assert_eq!(studio.app.view.progression.length(), 12 * BAR);
}

#[test]
fn a_progression_is_kept_with_the_project_under_its_name() {
    let mut studio = Studio::new();
    typed(&mut studio, &["Am", "F"]);
    studio.run(Action::SaveProgression);
    assert_eq!(studio.app.status, "a chord progression needs a name to be saved");
    assert!(studio.app.doc().progressions.is_empty());

    let verse = a_bar_each("Verse", &["Am", "F"]);
    studio.run(Action::SetProgression(verse.clone()));
    studio.run(Action::SaveProgression);
    assert_eq!(studio.app.doc().progressions, std::slice::from_ref(&verse));
    assert_eq!(studio.app.undo_label(), Some("Save chord progression Verse"));

    // Another name is another progression. The same name again takes the place of the first.
    studio.run(Action::SetProgression(a_bar_each("Chorus", &["F", "G"])));
    studio.run(Action::SaveProgression);
    studio.run(Action::SetProgression(a_bar_each("Verse", &["Am", "G", "F"])));
    studio.run(Action::SaveProgression);
    let saved: Vec<(&str, String)> = studio.app.doc().progressions.iter().map(|p| (&*p.name, bars_of(p))).collect();
    assert_eq!(saved, [("Verse", "Am 1, G 1, F 1".to_string()), ("Chorus", "F 1, G 1".to_string())]);

    studio.run(Action::Undo);
    assert_eq!(studio.app.doc().progressions[0], verse);
    assert_eq!(written(&studio), "Am 1, G 1, F 1", "what is being written is not part of the project");

    studio.run(Action::DeleteProgression("Chorus".into()));
    assert_eq!(studio.app.doc().progressions, [verse]);
}

#[test]
fn a_progression_goes_on_the_chord_track_at_the_cursor_in_place_of_what_was_there() {
    let mut studio = Studio::new();
    studio.run(Action::ShowTab(Tab::Song));
    for (bar, name) in ["Am", "C"].iter().enumerate() {
        studio.run(Action::AddChord { start: bar as i64 * 2 * BAR, length: 2 * BAR, chord: name.parse().unwrap() });
    }
    assert_eq!(track(&studio), [("Am".to_string(), 1, 2), ("C".to_string(), 3, 2)]);

    studio.run(Action::SetProgression(a_bar_each("Lift", &["F", "G"])));
    studio.run(Action::SetSongCursor(BAR));
    studio.run(Action::DropProgressionHere);
    let expected = [("Am", 1, 1), ("F", 2, 1), ("G", 3, 1), ("C", 4, 1)];
    assert_eq!(track(&studio), expected.map(|(name, bar, bars)| (name.to_string(), bar, bars)));
    assert_eq!(studio.app.status, "Lift: on the chord track from bar 2");

    studio.run(Action::Undo);
    assert_eq!(track(&studio), [("Am".to_string(), 1, 2), ("C".to_string(), 3, 2)], "one step to undo");
}

#[test]
fn a_progression_is_heard_on_its_own_chord_after_chord() {
    // Which of these notes are in a sound. Step 60 is middle C.
    let heard = |sound: &[f32], steps: &[i32]| -> Vec<bool> {
        steps.iter().map(|step| level_of(sound, 440.0 * 2f64.powf((step - 69) as f64 / 12.0)) > 0.01).collect()
    };
    let (c3, c_sharp3, e3, g3, a3, c4, c_sharp4, e4) = (48, 49, 52, 55, 57, 60, 61, 64);
    let mut studio = Studio::new();
    studio.run(Action::SetProgression(a_bar_each("", &["Am", "C"])));
    assert_eq!(studio.app.progression_playing(), None);

    // At 120 to the minute a bar lasts two seconds.
    studio.run(Action::PlayProgression);
    let first = studio.sound(RATE);
    assert_eq!(studio.app.auditioning().map(|(of, _)| of.clone()), Some(Audition::Progression));
    assert_eq!(studio.app.progression_playing(), Some(0));
    assert_eq!(heard(&first, &[a3, c4, e4]), [true, true, true], "A minor is A, C and E, from its root up");
    assert_eq!(heard(&first, &[c_sharp4, g3]), [false, false]);
    assert_eq!(heard(&first, &[a3 - 12]), [true], "over an A in the bass");

    studio.sound(RATE);
    let second = studio.sound(RATE);
    assert_eq!(studio.app.progression_playing(), Some(1));
    assert_eq!(heard(&second, &[c3, e3, g3]), [true, true, true], "C major is C, E and G");
    assert_eq!(heard(&second, &[c_sharp3, a3]), [false, false]);

    // It stops by itself at its end.
    studio.sound(RATE + 256);
    studio.app.tick();
    assert_eq!(studio.app.auditioning(), None);
    assert_eq!(peak(&studio.sound(256)), 0.0);
}

#[test]
fn play_progression_stops_one_that_is_playing() {
    let mut studio = Studio::new();
    studio.run(Action::PlayProgression);
    assert_eq!(studio.app.auditioning(), None, "there is nothing to play yet");

    studio.run(Action::SetProgression(a_bar_each("", &["Am"])));
    studio.run(Action::PlayProgression);
    assert!(peak(&studio.sound(4800)) > 0.1);
    studio.run(Action::PlayProgression);
    assert_eq!(studio.app.auditioning(), None);
    let fading = studio.sound(4800);
    assert!(peak(&fading[2400..]) == 0.0 && biggest_step(&fading) < 0.1, "it fades away");
}
