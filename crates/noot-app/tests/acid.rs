//! The acid synth in a project: slide and accent are effects of a note in a pattern.

mod common;

use common::*;
use noot_app::{Action, Cursor, Tab};
use noot_modules::acid;

/// An acid synth wired to the output, with an empty pattern in the editor. Its filter is
/// set low and does not ring, so that the wave is plain enough to count.
fn with_a_pattern() -> Studio {
    let mut studio = Studio::new();
    let synth = studio.add_wired("noot.acid");
    for (param, value) in [(acid::CUTOFF, 200.0), (acid::RESONANCE, 0.0)] {
        studio.run(Action::SetParam { module: synth, param, value, done: true });
    }
    studio.run(Action::AddPattern(synth));
    studio.run(Action::ShowTab(Tab::Pattern));
    studio
}

/// Types a note key into a row of the first track.
fn note(studio: &mut Studio, row: u32, key: u32) {
    studio.run(Action::SetCursor { cursor: Cursor { row, track: 0, part: 0 }, select: false });
    studio.run(Action::EnterNote(key));
}

/// Types an effect into a row of the first track: its letter, and the digits of its value
/// if it is given one.
fn effect(studio: &mut Studio, row: u32, typed: &str) {
    const EFFECT: usize = 3;
    studio.run(Action::SetCursor { cursor: Cursor { row, track: 0, part: EFFECT }, select: false });
    typed.chars().for_each(|key| studio.run(Action::Type(key)));
}

/// The first rows of the pattern as they are heard.
fn played(studio: &mut Studio, rows: usize) -> Vec<f32> {
    studio.settle();
    studio.run(Action::Play);
    studio.sound(rows * ROW)
}

/// How many times the sound rises through zero.
fn cycles(sound: &[f32]) -> usize {
    sound.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count()
}

#[test]
fn the_box_of_a_new_acid_synth_has_the_knobs_that_are_turned_most() {
    let mut studio = Studio::new();
    let synth = studio.add("noot.acid");
    let knobs = studio.app.descriptor("noot.acid").unwrap().params.as_slice();
    let module = studio.app.doc().module(synth).unwrap().clone();
    let on_the_box: Vec<&str> = module.small.iter().map(|p| knobs[*p].name.as_str()).collect();
    assert_eq!((module.name.as_str(), on_the_box), ("Acid synth", vec!["cutoff", "resonance", "envelope"]));
}

#[test]
fn the_effect_column_of_an_acid_synth_offers_slide_and_accent() {
    let studio = with_a_pattern();
    let offered: Vec<(char, &str)> = studio.app.effects().into_iter().map(|(letter, name, _)| (letter, name)).collect();
    assert!(offered.contains(&('G', "Slide")) && offered.contains(&('A', "Accent")), "{offered:?}");
}

#[test]
fn a_note_with_the_slide_effect_glides_from_the_note_before() {
    // The A above middle C (440 Hz) on the first row, and the A above that on the third,
    // with an effect or without. What is given is the third row.
    let third_row = |typed: Option<&str>| {
        let mut studio = with_a_pattern();
        note(&mut studio, 0, 9);
        note(&mut studio, 2, 21);
        typed.into_iter().for_each(|typed| effect(&mut studio, 2, typed));
        played(&mut studio, 3)[2 * ROW..].to_vec()
    };
    // How many times the wave goes round in the first hundredth of a second: 8.8 at 880 Hz.
    assert!(cycles(&third_row(None)[..480]) >= 8, "a plain note is at its pitch at once");
    let slid = third_row(Some("G"));
    assert!(cycles(&slid[..480]) <= 6, "a note that slides starts from the pitch of the note before");
    assert!(cycles(&slid[ROW - 480..]) >= 8, "and gets to its own");
}

#[test]
fn a_note_with_the_accent_effect_is_louder() {
    let first_row = |typed: Option<&str>| {
        let mut studio = with_a_pattern();
        note(&mut studio, 0, 9);
        typed.into_iter().for_each(|typed| effect(&mut studio, 0, typed));
        played(&mut studio, 1)
    };
    let (plain, accented) = (peak(&first_row(None)), peak(&first_row(Some("A"))));
    assert!(plain > 0.01 && accented > 1.3 * plain, "{accented} and {plain}");
}

#[test]
fn either_effect_with_a_number_makes_a_note_that_slides_and_is_accented() {
    // As the slide test, and how loud the third row is.
    let third_row = |typed: &str| {
        let mut studio = with_a_pattern();
        note(&mut studio, 0, 9);
        note(&mut studio, 2, 21);
        effect(&mut studio, 2, typed);
        played(&mut studio, 3)[2 * ROW..].to_vec()
    };
    let slid = peak(&third_row("G"));
    for both in ["G01", "A01"] {
        let sound = third_row(both);
        assert!(cycles(&sound[..480]) <= 6, "{both} slides");
        assert!(peak(&sound) > 1.2 * slid, "{both} is accented");
    }
}
