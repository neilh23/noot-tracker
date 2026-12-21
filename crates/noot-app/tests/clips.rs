//! The clip player in a project: how long its clips last, a pattern made from a clip, and a
//! clip that keeps to the tempo of the song.

mod common;

use common::*;
use noot_app::{Action, ClipLength, SampleEdit};
use noot_doc::{Id, Note};
use noot_module_api::clip;
use std::f64::consts::TAU;

/// A clip player linked to the output, with a tone in its third slot: "break.wav", two
/// seconds long, which is four beats at 120.
fn with_a_clip() -> (Studio, Id) {
    let mut studio = Studio::new();
    let player = studio.add_wired("noot.clip");
    let path = studio.folder.join("break.wav");
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: RATE as u32,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let mut wav = hound::WavWriter::create(&path, spec).unwrap();
    let tone = |n: usize| (0.5 * (TAU * 220.0 * n as f64 / RATE as f64).sin()) as f32;
    (0..2 * RATE).for_each(|n| wav.write_sample(tone(n)).unwrap());
    wav.finalize().unwrap();
    studio.run(Action::LoadSample { module: player, slot: 2, path });
    studio.app.wait();
    (studio, player)
}

#[test]
fn the_length_of_a_clip_is_worked_out_until_it_is_set() {
    let (mut studio, player) = with_a_clip();
    assert_eq!(studio.app.clip(player, 0), None, "the slot is empty");
    assert_eq!(studio.app.clip(player, 2), Some(ClipLength { beats: 4.0, set: false, tempo: 120.0 }));
    studio.run(Action::SetParam { module: player, param: clip::BEATS + 2, value: 3.0, done: true });
    assert_eq!(studio.app.clip(player, 2), Some(ClipLength { beats: 3.0, set: true, tempo: 90.0 }));
}

#[test]
fn the_length_of_a_clip_is_that_of_the_part_between_its_loop_points() {
    let (mut studio, player) = with_a_clip();
    studio.run(Action::EditSample { module: player, slot: 2 });
    studio.run(Action::SetSampleSnap(false));
    studio.run(Action::SelectInSample { from: 0, to: RATE });
    studio.run(Action::SetSampleLoop(true));
    assert_eq!(studio.app.clip(player, 2).unwrap().beats, 2.0);
    // And an edit of its sound makes it shorter too.
    studio.run(Action::SetSampleLoop(false));
    studio.run(Action::SelectInSample { from: 0, to: RATE / 2 });
    studio.run(Action::Sample(SampleEdit::Trim));
    assert_eq!(studio.app.clip(player, 2).unwrap().beats, 1.0);
}

#[test]
fn a_pattern_is_made_as_long_as_the_clip_with_the_note_that_plays_it() {
    let (mut studio, player) = with_a_clip();
    studio.run(Action::PatternOfClip { module: player, slot: 2 });
    let pattern = studio.app.pattern().unwrap().clone();
    assert_eq!((pattern.name.as_str(), pattern.rows, pattern.rows_per_beat), ("break", 16, 4));
    let cells: Vec<_> = pattern.tracks[0].cells.iter().map(|(row, cell)| (*row, cell.note)).collect();
    assert_eq!(cells, [(0, Note::On(62))], "the first slot is on C-4, and the third two notes up");
    assert_eq!(studio.app.doc().looped(player), Some(pattern.id));
    studio.run(Action::Undo);
    assert!(studio.app.doc().patterns.is_empty(), "one step");
}

#[test]
fn a_clip_is_heard_for_the_whole_of_its_pattern_at_any_tempo_and_at_its_own_pitch() {
    let (mut studio, player) = with_a_clip();
    studio.run(Action::PatternOfClip { module: player, slot: 2 });
    for tempo in [90.0, 150.0] {
        studio.run(Action::SetTempo { tempo, done: true });
        studio.settle();
        studio.run(Action::Play);
        let sound = studio.sound((4.0 * 60.0 / tempo * RATE as f64) as usize);
        studio.run(Action::Stop);
        let up = (1..sound.len()).filter(|n| sound[n - 1] < 0.0 && sound[*n] >= 0.0).count();
        let hz = up as f64 * RATE as f64 / sound.len() as f64;
        assert!((hz - 220.0).abs() < 3.0, "at {tempo}: {hz} Hz");
    }
}
