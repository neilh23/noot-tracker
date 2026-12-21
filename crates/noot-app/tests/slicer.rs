//! The beat slicer: slice markers in the sample editor, slices played as notes, and the
//! effects of the pattern editor that act on a note.

mod common;

use common::*;
use noot_app::{Action, Cursor, Pick, SampleEdit, Selected, Tab};
use noot_doc::Id;
use std::f32::consts::TAU;

/// How far apart the hits of the loop are: a quarter of a second.
const HIT: usize = 12_000;

/// A loop of a second: four hits of a low tone that die away, each as loud as this.
fn hits(levels: [f32; 4]) -> Vec<f32> {
    let hit = |frame: usize| {
        let (number, into) = (frame / HIT, (frame % HIT) as f32);
        levels[number] * (TAU * 220.0 * into / RATE as f32).sin() * (-into / 1440.0).exp()
    };
    (0..4 * HIT).map(hit).collect()
}

/// A drum loop: the first hit at a fifth of full level and each one a fifth louder than the
/// one before.
fn drum_loop() -> Vec<f32> {
    hits([0.2, 0.4, 0.6, 0.8])
}

/// A beat slicer at full volume, wired to the output, with the drum loop in its slot. The
/// loop is open in the sample editor, and snapping to zero crossings is off, so that a test
/// can say exactly which frames it means. The first slice is on C-4, the note of the Z key.
fn slicing() -> (Studio, Id) {
    slicing_this(drum_loop())
}

fn slicing_this(sound: Vec<f32>) -> (Studio, Id) {
    let mut studio = Studio::new();
    let slicer = studio.add_wired("noot.slicer");
    let path = studio.folder.join("loop.wav");
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: RATE as u32,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let mut wav = hound::WavWriter::create(&path, spec).unwrap();
    sound.into_iter().for_each(|value| wav.write_sample(value).unwrap());
    wav.finalize().unwrap();
    studio.run(Action::LoadSample { module: slicer, slot: 0, path });
    studio.app.wait();
    const VOLUME: usize = 4;
    studio.run(Action::SetParam { module: slicer, param: VOLUME, value: 0.0, done: true });
    studio.run(Action::EditSample { module: slicer, slot: 0 });
    studio.run(Action::SetSampleSnap(false));
    (studio, slicer)
}

fn slices(studio: &Studio) -> Vec<u32> {
    studio.app.sample_in_editor().unwrap().0.slices.clone()
}

fn cursor_at(studio: &mut Studio, frame: usize) {
    studio.run(Action::SelectInSample { from: frame, to: frame });
}

/// The slicer with its loop cut at the hits, and a pattern in the editor that plays the
/// last and loudest slice on its first row.
fn with_a_pattern() -> Studio {
    let (mut studio, slicer) = slicing();
    studio.run(Action::SliceEvenly(4));
    studio.run(Action::CloseSample);
    studio.run(Action::AddPattern(slicer));
    studio.run(Action::ShowTab(Tab::Pattern));
    studio.run(Action::EnterNote(3));
    studio
}

/// Types an effect into the first row: its letter and the two digits of its value.
fn effect(studio: &mut Studio, typed: &str) {
    const EFFECT: usize = 3;
    studio.run(Action::SetCursor { cursor: Cursor { row: 0, track: 0, part: EFFECT }, select: false });
    typed.chars().for_each(|key| studio.run(Action::Type(key)));
}

/// The first row of the pattern as it is heard: a quarter of a beat.
fn first_row(studio: &mut Studio) -> Vec<f32> {
    studio.settle();
    studio.run(Action::Play);
    let sound = studio.sound(ROW);
    studio.run(Action::Stop);
    sound
}

#[test]
fn slice_markers_are_found_at_the_hits_of_a_drum_loop() {
    let (mut studio, _) = slicing();
    studio.run(Action::FindSlices);
    let found = slices(&studio);
    assert_eq!(found.len(), 3, "the first slice starts where the loop does: {found:?}");
    for (marker, hit) in found.iter().zip([HIT, 2 * HIT, 3 * HIT]) {
        assert!((hit..hit + 16).contains(&(*marker as usize)), "a marker at {marker} for the hit at {hit}");
    }
    assert_eq!(studio.app.undo_label(), Some("Find slices (4)"));

    studio.run(Action::Undo);
    assert!(slices(&studio).is_empty());
}

#[test]
fn a_sample_with_no_hits_in_it_gets_no_markers() {
    let (mut studio, _) = slicing();
    // What is left is the first hit as it dies away.
    studio.run(Action::SelectInSample { from: 100, to: HIT });
    studio.run(Action::Sample(SampleEdit::Trim));
    studio.run(Action::FindSlices);
    assert!(slices(&studio).is_empty());
    assert_eq!(
        studio.app.status,
        "No hits were found in the sample: turn the sensitivity up, put markers in by hand, or slice it evenly"
    );
}

#[test]
fn a_slice_marker_is_put_in_by_hand_moved_and_taken_away() {
    let (mut studio, _) = slicing();
    studio.run(Action::AddSlice);
    assert_eq!(studio.app.status, "Click on the wave where the slice is to start first");

    cursor_at(&mut studio, 6000);
    studio.keys(&["K"]);
    assert_eq!((slices(&studio), studio.app.undo_label()), (vec![6000], Some("Add slice marker")));
    studio.run(Action::AddSlice);
    assert_eq!(studio.app.status, "There is a slice marker there already");

    cursor_at(&mut studio, 20_000);
    studio.run(Action::AddSlice);
    // A marker moves no further than the one beside it.
    studio.run(Action::MoveSlice { slice: 0, to: 7000, done: false });
    studio.run(Action::MoveSlice { slice: 0, to: 30_000, done: true });
    assert_eq!(slices(&studio), [19_999, 20_000]);
    studio.run(Action::Undo);
    assert_eq!(slices(&studio), [6000, 20_000], "a drag is one step to undo");

    studio.run(Action::RemoveSlice(0));
    assert_eq!((slices(&studio), studio.app.undo_label()), (vec![20_000], Some("Remove slice marker")));
}

#[test]
fn a_sample_is_cut_into_slices_of_the_same_length_and_the_markers_are_cleared() {
    let (mut studio, _) = slicing();
    studio.run(Action::SliceEvenly(4));
    assert_eq!((slices(&studio), studio.app.undo_label()), (vec![12_000, 24_000, 36_000], Some("Slice into 4")));
    studio.run(Action::ClearSlices);
    assert!(slices(&studio).is_empty());
}

#[test]
fn slice_markers_move_with_the_sound_when_the_sample_is_edited() {
    let (mut studio, _) = slicing();
    studio.run(Action::SliceEvenly(4));
    studio.run(Action::SelectInSample { from: 0, to: 18_000 });
    studio.run(Action::Sample(SampleEdit::Delete));
    assert_eq!(slices(&studio), [6000, 18_000], "the marker in what was taken out went with it");
}

#[test]
fn each_note_from_the_first_note_up_plays_one_slice() {
    let (mut studio, slicer) = slicing();
    studio.run(Action::SliceEvenly(4));
    studio.run(Action::Select(Selected::Module(slicer)));
    studio.settle();
    let mut heard = |key: u32| {
        studio.live.key(key, true);
        let sound = studio.sound(HIT);
        studio.live.key(key, false);
        studio.sound(2 * HIT);
        (peak(&sound), peak(&sound[HIT - 2400..]))
    };
    let (first, _) = heard(0);
    let (third, tail) = heard(2);
    assert!((third / first - 3.0).abs() < 0.05, "the third hit is three times as loud as the first");
    assert!(tail < third / 20.0, "and it has died away at the end of its slice");
    assert_eq!(heard(4).0, 0.0, "there is no fifth slice");
}

#[test]
fn the_reverse_effect_in_a_pattern_plays_the_slice_backwards() {
    let mut studio = with_a_pattern();
    let forwards = first_row(&mut studio);
    assert!(peak(&forwards[..1000]) > 4.0 * peak(&forwards[5000..]), "a hit is loudest where it starts");

    effect(&mut studio, "R");
    let backwards = first_row(&mut studio);
    assert!(peak(&backwards[..1000]) < peak(&backwards[5000..]) / 4.0, "backwards, it swells");
}

#[test]
fn a_note_link_passes_on_the_effect_of_a_note() {
    let (mut studio, slicer) = slicing();
    studio.run(Action::SliceEvenly(4));
    studio.run(Action::CloseSample);
    // A sine that is not heard plays the slicer. Its pattern has the note of the last slice.
    let sine = studio.add("noot.sine");
    studio.run(Action::AddNoteLink { from: sine, to: slicer });
    studio.run(Action::AddPattern(sine));
    studio.run(Action::ShowTab(Tab::Pattern));
    studio.run(Action::EnterNote(3));
    let forwards = first_row(&mut studio);
    assert!(peak(&forwards[..1000]) > 4.0 * peak(&forwards[5000..]), "a hit is loudest where it starts");

    effect(&mut studio, "R");
    let backwards = first_row(&mut studio);
    assert!(peak(&backwards[..1000]) < peak(&backwards[5000..]) / 4.0, "the slicer plays it backwards");
}

#[test]
fn the_stutter_effect_plays_the_note_of_a_row_several_times_in_the_row() {
    let mut studio = with_a_pattern();
    let once = first_row(&mut studio);
    effect(&mut studio, "S04");
    let stuttered = first_row(&mut studio);
    // Each quarter of the row starts with the hit again, as loud as it was the first time.
    let at_first = peak(&once[..400]);
    for quarter in 1..4 {
        let part = quarter * ROW / 4..quarter * ROW / 4 + 400;
        let (again, plain) = (peak(&stuttered[part.clone()]), peak(&once[part]));
        assert!(again > 0.9 * at_first, "quarter {quarter}: {again}, and {at_first} at first");
        assert!(again > 1.5 * plain, "quarter {quarter}: {again}, and {plain} without the stutter");
    }
}

#[test]
fn the_stutter_effect_works_on_any_module() {
    let mut studio = Studio::new();
    let synth = studio.add_wired("noot.synth");
    // A synth whose notes are short blips: they die away at once, to nothing.
    let setting = |studio: &Studio, name: &str| {
        let params = studio.app.descriptor("noot.synth").unwrap().params.as_slice();
        params.iter().position(|param| param.name.as_str() == name).unwrap()
    };
    let (decay, sustain) = (setting(&studio, "decay"), setting(&studio, "sustain"));
    studio.run(Action::SetParam { module: synth, param: decay, value: 5.0, done: true });
    studio.run(Action::SetParam { module: synth, param: sustain, value: 0.0, done: true });
    studio.run(Action::AddPattern(synth));
    studio.run(Action::ShowTab(Tab::Pattern));
    studio.run(Action::EnterNote(0));
    let once = first_row(&mut studio);
    effect(&mut studio, "S02");
    let twice = first_row(&mut studio);
    // Half way through the row the blip is heard again.
    let second_half = ROW / 2..ROW / 2 + 600;
    let (again, plain) = (peak(&twice[second_half.clone()]), peak(&once[second_half]));
    assert!(again > 0.5 * peak(&once[..600]) && again > 5.0 * plain, "{again}, and {plain} without the stutter");
}

// ---- What testing asked for

/// Where the markers are, as the number of the hit each is at.
fn marked_hits(studio: &Studio) -> Vec<usize> {
    slices(studio).iter().map(|at| *at as usize / HIT + 1).collect()
}

#[test]
fn the_sensitivity_sets_how_many_hits_are_found_and_a_drag_of_it_is_one_step() {
    // A loud hit, a very quiet one, a loud one and a middling one.
    let (mut studio, _) = slicing_this(hits([0.8, 0.03, 0.8, 0.3]));
    assert_eq!(studio.app.view.sample.as_ref().unwrap().sensitivity, 0.5);
    studio.run(Action::FindSlices);
    assert_eq!(
        marked_hits(&studio),
        [3, 4],
        "the first slice starts where the loop does, and the second hit is too quiet"
    );

    studio.run(Action::SetSliceSensitivity { sensitivity: 0.8, done: false });
    assert_eq!(marked_hits(&studio), [2, 3, 4], "every small one");
    studio.run(Action::SetSliceSensitivity { sensitivity: 0.0, done: true });
    assert_eq!(marked_hits(&studio), [3], "only the loudest");
    assert_eq!(studio.app.undo_label(), Some("Find slices"));

    studio.run(Action::Undo);
    assert_eq!(marked_hits(&studio), [3, 4], "as they were before the slider was touched");
    // The button finds with the sensitivity the slider was left at.
    studio.run(Action::FindSlices);
    assert_eq!(marked_hits(&studio), [3]);
}

fn selected(studio: &Studio) -> Vec<usize> {
    let mut slices = studio.app.view.sample.as_ref().unwrap().slices.clone();
    slices.sort_unstable();
    slices
}

fn select_slice(studio: &mut Studio, slice: usize, how: Pick) {
    studio.run(Action::SelectSlice { slice, how });
}

#[test]
fn slices_are_selected_one_at_a_time_in_a_run_or_one_more() {
    let (mut studio, _) = slicing();
    studio.run(Action::SliceEvenly(8));
    select_slice(&mut studio, 2, Pick::Only);
    assert_eq!(selected(&studio), [2]);
    select_slice(&mut studio, 5, Pick::Through);
    assert_eq!(selected(&studio), [2, 3, 4, 5], "from the one picked last to this one");
    select_slice(&mut studio, 0, Pick::Through);
    assert_eq!(selected(&studio), [0, 1, 2], "the run still starts at the slice that was clicked first");

    select_slice(&mut studio, 6, Pick::Toggle);
    select_slice(&mut studio, 1, Pick::Toggle);
    assert_eq!(selected(&studio), [0, 2, 6], "one more, and one fewer");
    select_slice(&mut studio, 4, Pick::Only);
    assert_eq!(selected(&studio), [4]);

    select_slice(&mut studio, 8, Pick::Only);
    assert_eq!(selected(&studio), [4], "there are eight slices, 0 to 7");
}

#[test]
fn a_stretch_of_the_wave_is_selected_or_slices_are_and_slices_that_are_gone_are_let_go() {
    let (mut studio, _) = slicing();
    studio.run(Action::SliceEvenly(4));
    select_slice(&mut studio, 1, Pick::Only);
    select_slice(&mut studio, 3, Pick::Toggle);
    studio.run(Action::SelectInSample { from: 100, to: 900 });
    assert!(selected(&studio).is_empty());

    select_slice(&mut studio, 3, Pick::Only);
    assert_eq!(studio.app.view.sample.as_ref().unwrap().selection, (100, 100), "and the other way round");
    studio.run(Action::SliceEvenly(2));
    assert!(selected(&studio).is_empty(), "there is no fourth slice any more");
}

#[test]
fn in_the_sample_editor_the_note_keys_play_the_slices_and_the_editor_knows_which() {
    let (mut studio, slicer) = slicing();
    studio.run(Action::SliceEvenly(4));
    // Whatever is selected on the floor, it is the module of the sample that is played.
    studio.run(Action::Select(Selected::Module(studio.main_out())));
    assert_eq!(studio.app.played().map(|module| module.id), Some(slicer));
    assert_eq!(studio.app.first_slice_note(), Some(60), "C-4, the Z key");
    studio.settle();

    studio.live.key(3, true);
    let sound = studio.sound(HIT);
    assert!((0.7..0.8).contains(&peak(&sound)), "the fourth slice, the loudest: {}", peak(&sound));
    assert_eq!(studio.app.slices_played(), [3]);
    studio.live.key(3, false);
    assert!(studio.app.slices_played().is_empty());

    // The octave key moves the keys off the slices, and the first note of the slicer back on.
    studio.run(Action::ChangeOctave(-1));
    studio.live.key(3, true);
    assert!(studio.app.slices_played().is_empty(), "a note below the first slice");
    const FIRST_NOTE: usize = 0;
    studio.run(Action::SetParam { module: slicer, param: FIRST_NOTE, value: 48.0, done: true });
    assert_eq!(studio.app.slices_played(), [3]);
}

#[test]
fn only_a_beat_slicer_has_a_note_for_each_slice() {
    let mut studio = Studio::new();
    let sampler = studio.add("noot.sampler");
    let path = studio.wav("hit.wav", 0.5, 4800);
    studio.run(Action::LoadSample { module: sampler, slot: 0, path });
    studio.app.wait();
    studio.run(Action::EditSample { module: sampler, slot: 0 });
    assert_eq!(studio.app.first_slice_note(), None);
    assert!(studio.app.slices_played().is_empty());
}
