//! The sample recorder in a project: its switch, the sample slot it records into, and the
//! recording that is in the slot when the switch goes off.

mod common;

use common::{ROW, Studio};
use noot_app::{Action, Cursor, Selected, Tab};
use noot_doc::Id;
use noot_modules::sample_recorder::{OFF, ON, RECORD};

/// What is played at frame `n`: a number that says which frame it is.
fn played(n: usize) -> f32 {
    0.1 + n as f32 / 1e7
}

/// A sample recorder that hears the sound card, a sample player with a sample in its first
/// slot, and what has been played so far.
struct Stage {
    studio: Studio,
    recorder: Id,
    player: Id,
    frame: usize,
}

impl Stage {
    fn new() -> Self {
        let mut studio = Studio::new();
        let input = studio.add("noot.in");
        let player = studio.add_wired("noot.sampler");
        let path = studio.wav("kick.wav", 0.5, 2000);
        studio.run(Action::LoadSample { module: player, slot: 0, path });
        studio.app.wait();
        let recorder = studio.add("noot.sample_recorder");
        studio.run(Action::AddLink { from: input, to: recorder });
        studio.settle();
        Self { studio, recorder, player, frame: 0 }
    }

    fn records_into(mut self, into: Id, slot: usize) -> Self {
        self.studio.run(Action::RecordInto { module: self.recorder, into: Some((into, slot)) });
        self
    }

    /// Plays on for this many frames.
    fn play(&mut self, frames: usize) {
        let sound: Vec<f32> = (self.frame..self.frame + frames).map(played).collect();
        self.frame += frames;
        self.studio.with(&sound);
    }

    fn flick(&mut self, to: f32) {
        self.studio.run(Action::SetParam { module: self.recorder, param: RECORD, value: to, done: true });
    }

    /// Records the next `frames` that are played, and plays on until the recording is in
    /// the project.
    fn record(&mut self, frames: usize) {
        self.flick(ON);
        self.play(frames);
        self.flick(OFF);
        self.play(4096);
        self.studio.app.wait();
        self.studio.app.tick();
    }

    /// The name of the sample in a slot of the player, and its sound.
    fn slot(&self, slot: usize) -> Option<(String, Vec<f32>)> {
        let sample = self.studio.app.doc().module(self.player).unwrap().samples[slot].clone()?;
        Some((sample.name, self.studio.app.sample(self.player, slot).unwrap().data.clone()))
    }

    fn undo_label(&self) -> String {
        self.studio.app.undo_label().unwrap_or_default().into()
    }
}

#[test]
fn when_the_switch_goes_off_the_slot_holds_what_came_in_while_it_was_on() {
    let mut stage = Stage::new();
    let player = stage.player;
    stage = stage.records_into(player, 0);
    assert_eq!(stage.undo_label(), "Sample recorder records into slot 1 of Sample player");
    assert_eq!(stage.slot(0).unwrap().0, "kick.wav");

    stage.play(1024);
    let from = stage.frame;
    stage.flick(ON);
    stage.play(2048);
    assert_eq!(stage.studio.app.recording_into(stage.recorder), Some(2048.0 / 48_000.0));
    assert_eq!(stage.slot(0).unwrap().0, "kick.wav", "the slot keeps its sample while it records");
    stage.play(2048);
    stage.flick(OFF);
    stage.play(4096);
    stage.studio.app.wait();
    stage.studio.app.tick();

    let (name, sound) = stage.slot(0).unwrap();
    assert_eq!(name, "Recorded by Sample recorder");
    assert_eq!(sound, (from..from + 4096).map(played).collect::<Vec<f32>>());
    assert_eq!(stage.studio.app.recording_into(stage.recorder), None);
    assert_eq!(stage.undo_label(), "Record into slot 1 of Sample player");

    stage.studio.run(Action::Undo);
    assert_eq!(stage.slot(0).unwrap().0, "kick.wav");
}

#[test]
fn each_recording_takes_the_place_of_the_one_before_in_the_slot_that_is_chosen() {
    let mut stage = Stage::new();
    let player = stage.player;
    stage = stage.records_into(player, 2);
    stage.record(1024);
    let first = stage.slot(2).unwrap().1;
    stage.play(1024);
    stage.record(3072);
    let second = stage.slot(2).unwrap().1;
    assert_eq!((first.len(), second.len()), (1024, 3072));
    assert_eq!(stage.slot(0).unwrap().0, "kick.wav", "the other slots are as they were");
}

#[test]
fn a_column_of_a_pattern_flicks_the_switch_and_the_recording_is_kept_with_the_lock_on() {
    let mut stage = Stage::new();
    let player = stage.player;
    stage = stage.records_into(player, 1);
    stage.studio.run(Action::AddPattern(player));
    stage.studio.run(Action::ShowTab(Tab::Pattern));
    stage.studio.run(Action::AddParamColumn { module: stage.recorder, param: RECORD });
    let column = stage.studio.app.view.cursor.track;
    // On at the first row, and off at the fifth.
    for (row, typed) in [(0, "FF"), (4, "00")] {
        stage.studio.run(Action::SetCursor { cursor: Cursor { row, track: column, part: 1 }, select: false });
        typed.chars().for_each(|c| stage.studio.run(Action::Type(c)));
    }
    stage.studio.settle();
    stage.studio.run(Action::ToggleLock);
    stage.studio.run(Action::Play);
    stage.play(8 * ROW);
    stage.studio.app.wait();
    stage.studio.app.tick();
    assert_eq!(stage.slot(1).unwrap().1.len(), 4 * ROW);
}

#[test]
fn with_no_slot_chosen_a_recording_goes_nowhere_and_the_status_line_says_why() {
    let mut stage = Stage::new();
    stage.record(1024);
    assert_eq!(stage.studio.app.status, "Sample recorder has no sample slot to record into: choose one in its panel");
    assert_eq!(stage.slot(0).unwrap().0, "kick.wav");
}

#[test]
fn it_records_into_the_modules_that_keep_samples_in_the_project() {
    let mut stage = Stage::new();
    let slicer = stage.studio.add("noot.slicer");
    let file = stage.studio.add("noot.file");
    let fonts = stage.studio.add("noot.sf2");
    let singer = stage.studio.add("noot.uta");
    let synth = stage.studio.add("noot.synth");
    let looper = stage.studio.add("noot.looper");
    let takes = stage.studio.app.takes_recordings();
    assert_eq!(takes, vec![(stage.player, 16), (slicer, 1)]);

    for other in [file, fonts, singer, synth, looper] {
        stage.studio.run(Action::RecordInto { module: stage.recorder, into: Some((other, 0)) });
    }
    stage.studio.run(Action::RecordInto { module: stage.recorder, into: Some((slicer, 1)) });
    assert_eq!(stage.studio.app.doc().module(stage.recorder).unwrap().records_into, None, "none of those is a slot");

    stage.studio.run(Action::RecordInto { module: stage.recorder, into: Some((slicer, 0)) });
    assert_eq!(stage.undo_label(), "Sample recorder records into slot 1 of Beat slicer");
    stage.studio.run(Action::RecordInto { module: stage.recorder, into: None });
    assert_eq!(stage.undo_label(), "Sample recorder records into no slot");
}

#[test]
fn when_the_module_it_records_into_is_removed_it_records_into_no_slot() {
    let mut stage = Stage::new();
    let player = stage.player;
    stage = stage.records_into(player, 0);
    stage.studio.run(Action::Select(Selected::Module(player)));
    stage.studio.run(Action::DeleteSelected);
    assert_eq!(stage.studio.app.doc().module(stage.recorder).unwrap().records_into, None);
    stage.studio.run(Action::Undo);
    assert_eq!(stage.studio.app.doc().module(stage.recorder).unwrap().records_into, Some((player, 0)));
}
