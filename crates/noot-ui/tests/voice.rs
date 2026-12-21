//! AutoNoot on the screen: the notes of its recording in its full view, and what is sung
//! drawn beside the rows of its pattern.

mod common;

use common::{Display, SCREEN};
use egui::{Key, Pos2, vec2};
use noot_app::{Action, Cursor, Tab};
use noot_doc::Id;
use noot_modules::autonoot;
use std::f64::consts::TAU;

const RATE: usize = 48_000;

/// Four seconds of a tone with overtones, like a voice: 57.3 for two beats, 60.2 for two beats,
/// a beat of silence and 63.8 for three beats, at 120.
const SUNG: [(f64, f64, f64); 3] = [(0.0, 2.0, 57.3), (2.0, 4.0, 60.2), (5.0, 8.0, 63.8)];

/// An AutoNoot with that recording, whose full view is in the panel.
fn with_a_voice() -> (Display, Id) {
    let mut display = Display::new();
    let module = display.add("noot.vocalnoot", [200.0, 200.0]);
    assert!(display.shows("Load a recording of one voice into the sample slot below"));
    let path = display.folder.join("verse.wav");
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: RATE as u32,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let mut wav = hound::WavWriter::create(&path, spec).unwrap();
    let mut turn = 0.0;
    for n in 0..4 * RATE {
        let beat = n as f64 * 2.0 / RATE as f64;
        let note = SUNG.iter().find(|(from, to, _)| (*from..*to).contains(&beat));
        turn += note.map_or(0.0, |(.., pitch)| 440.0 * 2f64.powf((pitch - 69.0) / 12.0) / RATE as f64);
        let tone: f64 = (1..=8).map(|over| (TAU * turn * over as f64).sin() / over as f64).sum();
        wav.write_sample(if note.is_some() { tone as f32 * 0.3 } else { 0.0 }).unwrap();
    }
    wav.finalize().unwrap();
    display.run(Action::LoadSample { module, slot: 0, path });
    display.app.wait();
    (0..3).for_each(|_| display.play_on(1024));
    (display, module)
}

/// The lines with many places that are drawn right of `left`: the pitch of each note.
fn pitch_lines(display: &Display, left: f32) -> Vec<&Vec<Pos2>> {
    display.curves.iter().filter(|line| line.len() > 20 && line.iter().all(|at| at.x > left)).collect()
}

#[test]
fn the_full_view_draws_the_notes_that_were_found_and_makes_a_pattern_of_them() {
    let (mut display, module) = with_a_voice();
    assert!(display.shows("RECORDING") && display.shows("3 notes"));
    // For each note a line as it was sung, and one as it is heard, which is the same so far.
    let lines = pitch_lines(&display, SCREEN.x - 380.0);
    assert_eq!(lines.len(), 6);
    assert!((lines[0][10].y - lines[1][10].y).abs() < 0.5);
    let sung = lines[2][10].y;
    assert!(sung < lines[0][10].y, "a higher note is higher up");

    // Put right to the nearest note, the second note is heard a little lower: 60.2 is 60.
    display.run(Action::SetParam { module, param: autonoot::CORRECT, value: 1.0, done: true });
    let lines = pitch_lines(&display, SCREEN.x - 380.0);
    assert!(lines[2][10].y == sung && lines[3][10].y > sung + 0.5);

    display.click_on("Make a pattern of its notes");
    assert_eq!(display.app.view.tab, Tab::Pattern);
    assert!(display.shows("A-3") && display.shows("C-4") && display.shows("E-4"));
}

#[test]
fn beside_the_rows_of_its_pattern_is_what_is_sung_as_it_was_recorded_and_as_it_is_played() {
    let (mut display, module) = with_a_voice();
    display.run(Action::PatternOfVoice(module));
    display.run(Action::SetParam { module, param: autonoot::SPEED, value: 0.0, done: true });
    display.run(Action::ShowTab(Tab::Pattern));
    (0..3).for_each(|_| display.play_on(1024));
    let head = display.find("WHAT IS SUNG");
    assert!(display.shows("recorded") && display.shows("played"));
    let lines = pitch_lines(&display, head.x - 60.0);
    assert_eq!(lines.len(), 6, "three notes as they were recorded, and then as they are played");
    let (recorded, played) = (lines[0], lines[3]);
    // Time goes down: the first note starts at the first row and lasts two beats of four rows.
    assert!((played[played.len() - 1].y - played[0].y - 8.0 * 24.0).abs() < 10.0);
    // It was sung 57.3 and is played as 57: further to the left.
    assert!(recorded[100].x > played[100].x + 2.0);

    // Emptied, the track can be filled again from the recording.
    display.run(Action::SelectAll);
    display.run(Action::Clear);
    assert!(display.app.pattern().unwrap().tracks[0].cells.is_empty());
    display.click_on("Fill track 1");
    let notes = display.app.pattern().unwrap().tracks[0].cells.len();
    assert_eq!(notes, 4, "three notes, and a note off after the second. The last lasts to the end");
}

#[test]
fn another_module_has_nothing_drawn_beside_its_pattern() {
    let mut display = Display::new();
    let synth = display.add("noot.synth", [200.0, 200.0]);
    display.run(Action::AddPattern(synth));
    display.run(Action::ShowTab(Tab::Pattern));
    assert!(!display.shows("WHAT IS SUNG"));
}

#[test]
fn on_the_page_with_the_notes_a_note_is_dragged_to_another_pitch_and_two_clicks_put_it_back() {
    let (mut display, module) = with_a_voice();
    display.click_on("Edit notes");
    assert!(display.shows("Notes in the recording") && !display.shows("+ Add module to the floor"));
    let hand = |display: &Display| display.app.doc().module(module).unwrap().by_hand.clone();
    let page = |display: &Display, name: &str| {
        display.all(name).into_iter().find(|at| at.x > 70.0).unwrap_or_else(|| panic!("no note {name}"))
    };
    // The name of a note is over its left end. The names of the steps are at the left edge.
    let note = page(&display, "C-4") + vec2(40.0, 16.0);
    let step = {
        let at = |name: &str| display.all(name).into_iter().find(|at| at.x < 70.0).unwrap().y;
        at("C-4") - at("C#4")
    };
    display.drag(note, note - vec2(0.0, 2.0 * step));
    (0..3).for_each(|_| display.play_on(1024));
    assert_eq!(hand(&display).iter().map(|hand| hand.pitch).collect::<Vec<_>>(), [Some(62.0)]);
    let moved = page(&display, "D-4") + vec2(40.0, 16.0);
    display.click(moved);
    display.click_on("Silence");
    (0..3).for_each(|_| display.play_on(1024));
    assert!(hand(&display)[0].silent && display.shows("D-4 silent"));
    display.click(display.beside("Vibrato", "-"));
    assert_eq!(hand(&display)[0].keeps, [Some(0.9), None, None]);
    display.press(Key::Delete);
    assert!(display.app.doc().module(module).is_some(), "Delete is not for the module here");
    display.double_click(moved);
    assert!(hand(&display).is_empty());

    // A click chooses where it is cut.
    display.click(moved + vec2(0.0, 2.0 * step));
    display.click_on("Cut in two");
    (0..3).for_each(|_| display.play_on(1024));
    assert_eq!(display.all("C-4").into_iter().filter(|at| at.x > 70.0).count(), 2 + 1, "and one in the panel");
    display.click_on("Join to the next");
    (0..3).for_each(|_| display.play_on(1024));
    assert_eq!(display.all("C-4").into_iter().filter(|at| at.x > 70.0).count(), 1 + 1);

    // A drag of its left end has it start later.
    let end = page(&display, "C-4") + vec2(-13.0, 16.0);
    display.drag(end, end + vec2(60.0, 0.0));
    let [moved] = hand(&display)[..] else { panic!("{:?}", hand(&display)) };
    assert!(moved.pitch.is_none() && moved.moved[0] > 0.05 && moved.moved[1] == 0.0, "{moved:?}");
    (0..3).for_each(|_| display.play_on(1024));
    assert!((page(&display, "C-4").x - end.x - 73.0).abs() < 4.0);

    display.click_on("Close");
    assert!(!display.shows("Notes in the recording"));
}

#[test]
fn the_wheel_and_the_buttons_go_closer_to_the_notes_and_a_drag_beside_them_moves_along() {
    let (mut display, _) = with_a_voice();
    display.click_on("Edit notes");
    let shown = |display: &Display| display.app.view.voice.as_ref().unwrap().shown;
    let (_, all) = shown(&display);
    display.click(display.beside("Make a pattern", "+"));
    assert_eq!(shown(&display), (all / 4.0, all * 0.75));
    let empty = Pos2::new(700.0, 1000.0);
    display.drag(empty, empty - vec2(200.0, 0.0));
    let (from, to) = shown(&display);
    assert!(from > all / 4.0 + 20.0 && (to - from - all / 2.0).abs() < 0.01, "{from} {to}");
    display.scroll(empty, -200.0);
    let (closer_from, closer_to) = shown(&display);
    assert!(closer_to - closer_from < to - from);
    display.click_on("Fit");
    assert_eq!(shown(&display), (0.0, all));
}

#[test]
fn a_place_is_marked_with_a_flag_that_is_dragged_and_two_clicks_take_it_away() {
    let (mut display, module) = with_a_voice();
    display.click_on("Edit notes");
    let beats = |display: &Display| -> Vec<f64> {
        let slices = &display.app.doc().module(module).unwrap().samples[0].as_ref().unwrap().slices;
        slices.iter().map(|at| *at as f64 * 2.0 / RATE as f64).collect()
    };
    assert!(display.shows("P01") && !display.shows("P02"), "the start is always a place");
    let note = display.all("C-4").into_iter().find(|at| at.x > 70.0).unwrap() + vec2(40.0, 16.0);
    display.click(note);
    display.click_on("Mark a place");
    (0..3).for_each(|_| display.play_on(1024));
    assert!(display.shows("P02") && (beats(&display)[0] - 2.0).abs() < 0.05, "{:?}", beats(&display));

    // From the first flag to this one are two beats.
    let [start, flag] = ["P01", "P02"].map(|name| display.all(name)[0]);
    let beat = (flag.x - start.x) / 2.0;
    display.drag(flag, flag + vec2(beat, 0.0));
    (0..3).for_each(|_| display.play_on(1024));
    let moved = beats(&display)[0];
    assert!(moved > 2.8 && moved < 3.2, "{moved}");
    assert!(display.app.doc().module(module).unwrap().by_hand.is_empty(), "no note was moved with it");
    display.double_click(display.all("P02")[0]);
    assert!(beats(&display).is_empty() && !display.shows("P02"));
}

#[test]
fn beside_the_rows_a_phrase_that_is_sung_again_is_drawn_again() {
    let (mut display, module) = with_a_voice();
    display.run(Action::AddPattern(module));
    display.run(Action::ShowTab(Tab::Pattern));
    (0..3).for_each(|_| display.play_on(1024));
    let lines = |display: &Display| pitch_lines(display, 300.0).len();
    let before = lines(&display);
    // From beat 4, which is silent, the recording starts again: after its first two notes come
    // all three.
    display.run(Action::SetCursor { cursor: Cursor { row: 16, track: 0, part: 3 }, select: false });
    ['O', '0', '1'].into_iter().for_each(|key| display.run(Action::Type(key)));
    (0..3).for_each(|_| display.play_on(1024));
    // Each has a line as it was recorded and one as it is played.
    assert_eq!((before, lines(&display)), (2 * 3, 2 * (2 + 3)));
}
