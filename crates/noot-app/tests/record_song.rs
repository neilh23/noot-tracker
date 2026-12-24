//! Record in the song editor: the song starts, and the knobs that are turned and the notes
//! that are played go into it while it plays.

mod common;

use common::{BEAT, ROW, Studio};
use noot_app::{Action, Selected, Tab};
use noot_core::{TICKS_PER_BEAT, Tick};
use noot_doc::{Id, Note};
use noot_modules::sine;

const BAR: usize = 4 * BEAT;
const BAR_TICKS: Tick = 4 * TICKS_PER_BEAT;

/// The Z key is C-4, the note 60, and the key beside it is C#4, the note 61.
const Z: u32 = 0;
const X: u32 = 1;
/// How long before a key goes down the sound it is played to was made. A note is put that
/// much earlier than it came.
const LATE: usize = 384;

/// A sine with a pattern of a bar that holds one note, and the song editor in front.
struct Stage {
    studio: Studio,
    lead: Id,
    pattern: Id,
}

impl Stage {
    fn new() -> Self {
        let mut studio = Studio::new();
        let lead = studio.add_wired("noot.sine");
        studio.run(Action::AddPattern(lead));
        studio.run(Action::SetRows(16));
        studio.run(Action::EnterNote(0));
        let pattern = studio.app.doc().patterns[0].id;
        studio.run(Action::Select(Selected::Module(lead)));
        studio.run(Action::ShowTab(Tab::Song));
        studio.settle();
        Self { studio, lead, pattern }
    }

    /// With the second bar of the song as the part that goes round.
    fn with_a_loop() -> Self {
        let mut stage = Self::new();
        stage.studio.run(Action::SetLoop { region: Some((BAR_TICKS, 2 * BAR_TICKS)), done: true });
        stage
    }

    /// Plays on, in steps as short as the screen is drawn in.
    fn play(&mut self, frames: usize) {
        let steps = (0..frames).step_by(1200).map(|from| 1200.min(frames - from)).collect::<Vec<_>>();
        steps.into_iter().for_each(|step| _ = self.studio.sound(step));
    }

    /// Where the song is, in frames from its start.
    fn now(&self) -> usize {
        (self.studio.app.position() as f64 * BEAT as f64 / TICKS_PER_BEAT as f64).round() as usize
    }

    /// Plays on until the song is this many frames from its start.
    fn play_to(&mut self, frame: usize) {
        self.play(frame - self.now());
    }

    fn turn(&mut self, value: f32, done: bool) {
        self.studio.run(Action::SetParam { module: self.lead, param: sine::LEVEL, value, done });
    }

    /// The corners of the automation track of the level, as (where in beats, the knob in
    /// hundredths of its travel).
    fn corners(&self) -> Vec<(f64, i32)> {
        let track = self.studio.app.doc().automation_of(self.lead, sine::LEVEL).expect("an automation track");
        let beats = |tick: Tick| (tick as f64 / TICKS_PER_BEAT as f64 * 100.0).round() / 100.0;
        track.line.points.iter().map(|(tick, knob)| (beats(*tick), (knob * 100.0).round() as i32)).collect()
    }

    /// The patterns of the lead, in the order they were made.
    fn patterns(&self) -> Vec<Id> {
        self.studio.app.doc().patterns.iter().filter(|p| p.module == self.lead).map(|p| p.id).collect()
    }

    /// The notes of a track of a pattern: the row of each with its note.
    fn notes(&self, pattern: Id, track: usize) -> Vec<(u32, Note)> {
        let pattern = self.studio.app.doc().pattern(pattern).unwrap().clone();
        pattern.tracks.get(track).map_or(Vec::new(), |t| t.cells.iter().map(|(row, cell)| (*row, cell.note)).collect())
    }

    /// The blocks of the lane of the lead, as (the number of the pattern, from, to) in beats.
    fn blocks(&self) -> Vec<(usize, Tick, Tick)> {
        let patterns = self.patterns();
        let lane = self.studio.app.doc().lanes.iter().find(|lane| lane.module == self.lead);
        let number = |id: Id| patterns.iter().position(|pattern| *pattern == id).unwrap();
        lane.map_or(Vec::new(), |lane| {
            let blocks = lane.blocks.iter();
            blocks.map(|b| (number(b.pattern), b.start / TICKS_PER_BEAT, b.end() / TICKS_PER_BEAT)).collect()
        })
    }
}

#[test]
fn record_starts_the_song_at_the_cursor_and_record_again_ends_the_recording_while_the_song_plays_on() {
    let mut stage = Stage::new();
    // The song is four bars long.
    for bar in 0..4 {
        stage.studio.run(Action::AddBlock { pattern: stage.pattern, start: bar * BAR_TICKS });
    }
    stage.studio.run(Action::SetSongCursor(2 * BAR_TICKS));
    stage.studio.run(Action::Record);
    stage.play(BEAT);
    assert!(stage.studio.app.recording() && stage.studio.app.recording_performance());
    assert_eq!(stage.now(), 2 * BAR + BEAT, "it started at the cursor");

    stage.studio.run(Action::Record);
    stage.play(BEAT);
    assert!(!stage.studio.app.view.record && !stage.studio.app.recording_performance());
    assert_eq!(stage.now(), 2 * BAR + 2 * BEAT, "the song plays on");

    // A song that plays already is recorded from where it is.
    stage.studio.run(Action::Record);
    stage.play(BEAT);
    assert!(stage.studio.app.recording_performance());
    assert_eq!(stage.now(), 2 * BAR + 3 * BEAT);
    stage.studio.run(Action::Stop);
    assert!(!stage.studio.app.view.record, "stop ends the recording too");
}

#[test]
fn a_song_that_is_recorded_plays_on_past_its_end_and_stops_there_when_it_is_only_played() {
    let mut stage = Stage::new();
    stage.studio.run(Action::AddBlock { pattern: stage.pattern, start: 0 });
    stage.studio.run(Action::Record);
    stage.play(2 * BAR);
    assert_eq!(stage.now(), 2 * BAR, "a bar past the end of the song");
    assert!(stage.studio.app.recording());
    // Record again ends the recording. The song is past its end, so it stops.
    stage.studio.run(Action::Record);
    stage.play(BEAT);
    assert!(!stage.studio.app.playing());
}

#[test]
fn record_from_the_start_starts_the_song_at_its_start_or_at_the_start_of_the_part_that_goes_round() {
    let mut stage = Stage::new();
    stage.studio.run(Action::SetSongCursor(2 * BAR_TICKS));
    stage.studio.run(Action::RecordFromStart);
    stage.play(BEAT);
    assert!(stage.studio.app.recording());
    assert_eq!(stage.now(), BEAT, "with no loop, the start of the song");
    // Pressed while the song plays, it starts the song again.
    stage.studio.run(Action::Record);
    stage.studio.run(Action::RecordFromStart);
    stage.play(BEAT);
    assert_eq!(stage.now(), BEAT);
    stage.studio.run(Action::Stop);

    let mut stage = Stage::with_a_loop();
    stage.studio.run(Action::SetSongCursor(BAR_TICKS + 2 * TICKS_PER_BEAT));
    stage.studio.run(Action::Record);
    stage.play(BEAT);
    assert_eq!(stage.now(), BAR + 3 * BEAT, "the cursor is in the loop: the song starts at the cursor");
    stage.play(2 * BEAT);
    assert_eq!(stage.now(), BAR + BEAT, "and goes round the loop");
    stage.studio.run(Action::Stop);

    stage.studio.run(Action::RecordFromStart);
    stage.play(BEAT);
    assert_eq!(stage.now(), BAR + BEAT, "with Shift: the start of the loop");
    stage.studio.run(Action::Stop);

    stage.studio.run(Action::SetSongCursor(0));
    stage.studio.run(Action::Record);
    stage.play(BEAT);
    assert_eq!(stage.now(), BAR + BEAT, "the cursor is not in the loop: the start of the loop");
}

#[test]
fn a_knob_that_is_turned_while_the_song_is_recorded_is_an_automation_track() {
    let mut stage = Stage::new();
    stage.studio.run(Action::Record);
    // The level is 0.5. In bar 2 it is turned down to 0.2 in one even move, and in bar 3 it
    // is put up to 0.8 at once.
    stage.play_to(BAR);
    stage.turn(0.4, false);
    stage.play_to(BAR + BEAT / 10);
    stage.turn(0.3, false);
    stage.play_to(BAR + BEAT / 5);
    stage.turn(0.2, true);
    stage.play_to(2 * BAR);
    stage.turn(0.8, true);
    // The track is there while the song is recorded, and holds the knob where it was put.
    assert_eq!(stage.corners(), [(0.0, 50), (4.0, 50), (4.0, 40), (4.2, 20), (8.0, 20), (8.0, 80)]);
    stage.play_to(3 * BAR);
    stage.studio.run(Action::Stop);
    assert_eq!(stage.corners(), [(0.0, 50), (4.0, 50), (4.0, 40), (4.2, 20), (8.0, 20), (8.0, 80)]);
    assert_eq!(stage.studio.app.status, "The recording is in the song now: 1 automation track");

    // The whole recording is one step: the track, and the knob where it was.
    assert_eq!(stage.studio.app.undo_label(), Some("Record in the song"));
    stage.studio.run(Action::Undo);
    assert!(stage.studio.app.doc().automation.is_empty());
    assert_eq!(stage.studio.app.doc().module(stage.lead).unwrap().params[sine::LEVEL], 0.5);
    assert_ne!(stage.studio.app.undo_label(), Some("Record in the song"));
}

#[test]
fn a_recording_over_an_automation_track_keeps_its_line_before_the_first_move_and_after_the_stop() {
    let mut stage = Stage::new();
    let lead = stage.lead;
    // The level goes from 0 at the start of the song to 1 at bar 5.
    stage.studio.run(Action::AddAutomation { module: lead, param: sine::LEVEL });
    let track = stage.studio.app.doc().automation[0].id;
    stage.studio.run(Action::SetAutomationPoint { track, point: Some(0), tick: 0, knob: 0.0, done: true });
    stage.studio.run(Action::SetAutomationPoint { track, point: None, tick: 4 * BAR_TICKS, knob: 1.0, done: true });
    stage.studio.run(Action::Record);
    stage.play_to(BAR);
    stage.turn(0.6, true);
    stage.play_to(2 * BAR);
    stage.studio.run(Action::Stop);
    // Until the knob is turned the line is as it was drawn, a quarter of the way up at bar
    // 2. The knob holds to the place where the song stopped, and from there the old line goes on.
    assert_eq!(stage.corners(), [(0.0, 0), (4.0, 25), (4.0, 60), (8.0, 60), (8.0, 50), (16.0, 100)]);
}

#[test]
fn each_time_round_plays_the_knobs_of_the_time_before_and_a_knob_that_is_turned_again_takes_their_place() {
    let mut stage = Stage::with_a_loop();
    let lead = stage.lead;
    stage.studio.run(Action::Record);
    // The first time round: the level goes down to 0.2 at the second beat of the bar.
    stage.play_to(BAR + BEAT);
    stage.turn(0.2, true);
    stage.play_to(BAR + 3 * BEAT);
    // The knob holds to the end of the loop. After it the level is where it was before.
    assert_eq!(stage.corners(), [(0.0, 50), (5.0, 50), (5.0, 20), (8.0, 20), (8.0, 50)]);

    // The second time round. Before the second beat the song has the level where it was.
    stage.play(BEAT + BEAT / 2);
    assert_eq!(stage.now(), BAR + BEAT / 2, "the song has gone round");
    assert_eq!(stage.studio.app.moved(lead, sine::LEVEL), Some(0.5), "the knob is at 0.2, and the song has it at 0.5");
    stage.play_to(BAR + BEAT + BEAT / 2);
    assert_eq!(stage.studio.app.moved(lead, sine::LEVEL), None, "from the second beat it is at 0.2, as the knob is");
    // At the third beat it is turned up to 0.9: the move of the first time round stays.
    stage.play_to(BAR + 2 * BEAT);
    stage.turn(0.9, true);
    stage.play_to(BAR + 3 * BEAT);
    stage.studio.run(Action::Stop);
    assert_eq!(stage.corners(), [(0.0, 50), (5.0, 50), (5.0, 20), (6.0, 20), (6.0, 90), (8.0, 90), (8.0, 50)]);

    // All the times round are one step.
    stage.studio.run(Action::Undo);
    assert!(stage.studio.app.doc().automation.is_empty());
}

#[test]
fn a_knob_that_is_held_takes_the_place_of_the_earlier_moves_that_the_song_comes_to() {
    let mut stage = Stage::with_a_loop();
    stage.studio.run(Action::Record);
    // The first time round: two moves, at the second and at the third beat.
    stage.play_to(BAR + BEAT);
    stage.turn(0.2, true);
    stage.play_to(BAR + 2 * BEAT);
    stage.turn(0.9, true);
    stage.play_to(BAR + 3 * BEAT);
    // The second time round: the knob is taken hold of half a beat in, and held to the last beat.
    stage.play(BEAT + BEAT / 2);
    stage.turn(0.7, false);
    stage.play_to(BAR + 3 * BEAT);
    stage.turn(0.7, true);
    stage.play_to(BAR + 3 * BEAT + BEAT / 2);
    stage.studio.run(Action::Stop);
    assert_eq!(stage.corners(), [(0.0, 50), (4.5, 50), (4.5, 70), (8.0, 70), (8.0, 50)]);
}

#[test]
fn notes_played_over_a_block_go_into_a_variation_and_the_next_time_round_adds_to_it() {
    let mut stage = Stage::with_a_loop();
    let pattern = stage.pattern;
    // The pattern is in bars 1 to 3 of the song. The loop is bar 2.
    for bar in 0..3 {
        stage.studio.run(Action::AddBlock { pattern, start: bar * BAR_TICKS });
    }
    assert_eq!(stage.blocks(), [(0, 0, 4), (0, 4, 8), (0, 8, 12)]);
    stage.studio.run(Action::Record);
    // The first time round: a key is down from row 4 to row 8.
    stage.play_to(BAR + 4 * ROW + LATE);
    stage.studio.live.key(Z, true);
    stage.play_to(BAR + 8 * ROW + LATE);
    stage.studio.live.key(Z, false);
    stage.play_to(BAR + 15 * ROW);
    // The song goes round. The block of bar 2 plays a variation now, which has the note.
    stage.play(3 * ROW);
    let variation = stage.patterns()[1];
    assert_eq!(stage.studio.app.doc().pattern(variation).unwrap().base, Some(pattern));
    assert_eq!(stage.blocks(), [(0, 0, 4), (1, 4, 8), (0, 8, 12)]);
    assert_eq!(stage.notes(variation, 1), [(4, Note::On(60)), (8, Note::Off)]);

    // The second time round: another key, from row 10 to row 12. It goes into the same variation.
    stage.play_to(BAR + 10 * ROW + LATE);
    stage.studio.live.key(X, true);
    stage.play_to(BAR + 12 * ROW + LATE);
    stage.studio.live.key(X, false);
    stage.play_to(BAR + 14 * ROW);
    stage.studio.run(Action::Stop);
    assert_eq!(stage.patterns().len(), 2, "one variation, and no more");
    assert_eq!(stage.notes(variation, 1), [(4, Note::On(60)), (8, Note::Off)]);
    assert_eq!(stage.notes(variation, 2), [(10, Note::On(61)), (12, Note::Off)]);
    // The pattern is as it was, and so are the blocks beside the loop.
    assert_eq!(stage.notes(pattern, 0), [(0, Note::On(60))]);
    assert!(stage.notes(pattern, 1).is_empty());

    assert_eq!(stage.studio.app.undo_label(), Some("Record in the song"));
    stage.studio.run(Action::Undo);
    assert_eq!(stage.patterns().len(), 1, "the variation, its notes and its block are one step");
    assert_eq!(stage.blocks(), [(0, 0, 4), (0, 4, 8), (0, 8, 12)]);
}

#[test]
fn a_key_that_comes_a_little_early_for_the_start_of_the_loop_is_of_the_next_time_round() {
    let mut stage = Stage::with_a_loop();
    stage.studio.run(Action::AddBlock { pattern: stage.pattern, start: BAR_TICKS });
    stage.studio.run(Action::Record);
    // The key goes down 10 ms before the song goes round, and up two rows later.
    stage.play_to(2 * BAR - 480 + LATE);
    stage.studio.live.key(Z, true);
    stage.play(2 * ROW);
    stage.studio.live.key(Z, false);
    stage.play_to(BAR + 8 * ROW);
    stage.studio.run(Action::Stop);
    let variation = stage.patterns()[1];
    assert_eq!(stage.notes(variation, 1), [(0, Note::On(60)), (2, Note::Off)]);
}

#[test]
fn a_key_that_is_down_when_the_song_goes_round_is_let_go_at_the_end_of_the_loop() {
    let mut stage = Stage::with_a_loop();
    stage.studio.run(Action::AddBlock { pattern: stage.pattern, start: BAR_TICKS });
    stage.studio.run(Action::Record);
    stage.play_to(BAR + 12 * ROW + LATE);
    stage.studio.live.key(Z, true);
    stage.play_to(BAR + 15 * ROW);
    stage.play(4 * ROW);
    stage.studio.live.key(Z, false);
    stage.play_to(BAR + 8 * ROW);
    stage.studio.run(Action::Stop);
    // The note sounds from row 12 to the last row of the pattern, and the next time round has no note.
    let variation = stage.patterns()[1];
    assert_eq!(stage.notes(variation, 1), [(12, Note::On(60)), (15, Note::Off)]);
    assert_eq!(stage.patterns().len(), 2);
}

#[test]
fn notes_played_where_the_lane_has_no_block_go_into_a_new_pattern_of_whole_bars() {
    let mut stage = Stage::new();
    stage.studio.run(Action::Record);
    stage.play_to(BAR + 4 * ROW + LATE);
    stage.studio.live.key(Z, true);
    stage.play_to(BAR + 8 * ROW + LATE);
    stage.studio.live.key(Z, false);
    stage.play_to(2 * BAR + BEAT);
    stage.studio.run(Action::Stop);
    let played = stage.patterns()[1];
    assert_eq!(stage.studio.app.doc().pattern(played).unwrap().name, "Played 1");
    assert_eq!(stage.blocks(), [(1, 4, 8)], "the bar of the note");
    assert_eq!(stage.studio.app.status, "The recording is in the song now: 1 played note");
    assert_eq!(stage.notes(played, 0), [(4, Note::On(60)), (8, Note::Off)]);
}
