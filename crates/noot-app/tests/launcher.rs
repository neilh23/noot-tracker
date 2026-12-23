//! The launcher in a project: scenes and their slots, starting and stopping them, and the
//! recording of a performance into the song: what is started, the knobs that are turned
//! and the notes that are played.

mod common;

use common::{BEAT, ROW, Studio, peak};
use noot_app::{Action, NewController, Selected, Tab};
use noot_core::{TICKS_PER_BEAT, Tick};
use noot_doc::{FollowOn, FollowTo, Id, MidiTarget, Note, ParamRef, Timing};
use noot_modules::sine;

const BAR: usize = 4 * BEAT;
const BAR_TICKS: Tick = 4 * TICKS_PER_BEAT;

/// Two sines, each with two patterns of a bar that hold a note, and three scenes: the first
/// patterns of both, the second patterns of both, and one that is empty.
struct Stage {
    studio: Studio,
    lead: Id,
    bass: Id,
}

impl Stage {
    fn new() -> Self {
        let mut studio = Studio::new();
        let [lead, bass] = [0, 1].map(|_| {
            let sine = studio.add_wired("noot.sine");
            for _ in 0..2 {
                studio.run(Action::AddPattern(sine));
                studio.run(Action::SetRows(16));
                studio.run(Action::EnterNote(0));
            }
            sine
        });
        (0..3).for_each(|_| studio.run(Action::AddScene));
        studio.run(Action::ShowLauncher(true));
        studio.settle();
        Self { studio, lead, bass }
    }

    fn scene(&self, n: usize) -> Id {
        self.studio.app.doc().launcher.scenes[n].id
    }

    /// The patterns of a part, in the order they were made.
    fn patterns(&self, part: Id) -> Vec<Id> {
        self.studio.app.doc().patterns.iter().filter(|p| p.module == part).map(|p| p.id).collect()
    }

    fn launch(&mut self, n: usize, part: Id) {
        let scene = self.scene(n);
        self.studio.run(Action::Launch { scene, part });
    }

    /// Plays on, in steps as short as the screen is drawn in.
    fn play(&mut self, frames: usize) -> Vec<f32> {
        let steps = (0..frames).step_by(1200).map(|from| 1200.min(frames - from)).collect::<Vec<_>>();
        steps.into_iter().flat_map(|step| self.studio.sound(step)).collect()
    }

    /// What a lane plays: the number of the scene and of the pattern.
    fn plays(&mut self, part: Id) -> Option<(usize, usize)> {
        self.studio.app.tick();
        let playing = self.studio.app.lane_now(part).plays?;
        let scene = self.studio.app.doc().launcher.scenes.iter().position(|s| s.id == playing.scene)?;
        Some((scene, self.patterns(part).iter().position(|id| *id == playing.pattern)?))
    }

    /// Plays on until the song is this many frames from its start.
    fn play_to(&mut self, frame: usize) {
        let now = (self.studio.app.position() as f64 * BEAT as f64 / TICKS_PER_BEAT as f64).round() as usize;
        self.play(frame - now);
    }

    /// The corners of the automation track of a setting, as (where in beats, the knob in
    /// hundredths of its travel).
    fn corners(&self, module: Id, param: usize) -> Vec<(f64, i32)> {
        let track = self.studio.app.doc().automation_of(module, param).expect("an automation track");
        let beats = |tick: Tick| (tick as f64 / TICKS_PER_BEAT as f64 * 100.0).round() / 100.0;
        track.line.points.iter().map(|(tick, knob)| (beats(*tick), (knob * 100.0).round() as i32)).collect()
    }

    /// The notes of a track of a pattern: the row of each with its note.
    fn notes(&self, pattern: Id, track: usize) -> Vec<(u32, Note)> {
        let pattern = self.studio.app.doc().pattern(pattern).unwrap().clone();
        pattern.tracks[track].cells.iter().map(|(row, cell)| (*row, cell.note)).collect()
    }

    /// The blocks of a lane of the song, as (the number of the pattern, from, to, offset) in
    /// quarters of a bar.
    fn blocks(&self, part: Id) -> Vec<(usize, Tick, Tick, Tick)> {
        let patterns = self.patterns(part);
        let lane = self.studio.app.doc().lanes.iter().find(|lane| lane.module == part);
        let number = |id: Id| patterns.iter().position(|pattern| *pattern == id).unwrap();
        let quarters = |tick: Tick| (tick as f64 / TICKS_PER_BEAT as f64).round() as Tick;
        lane.map_or(Vec::new(), |lane| {
            let blocks = lane.blocks.iter();
            blocks.map(|b| (number(b.pattern), quarters(b.start), quarters(b.end()), quarters(b.offset))).collect()
        })
    }
}

#[test]
fn a_new_scene_takes_the_next_pattern_of_each_lane() {
    let stage = Stage::new();
    let (lead, bass) = (stage.patterns(stage.lead), stage.patterns(stage.bass));
    let scenes = &stage.studio.app.doc().launcher.scenes;
    assert_eq!(scenes.iter().map(|scene| scene.name.as_str()).collect::<Vec<_>>(), ["Scene 1", "Scene 2", "Scene 3"]);
    let slots = |n: usize| scenes[n].slots.values().map(|slot| slot.pattern).collect::<Vec<_>>();
    assert_eq!(slots(0), [lead[0], bass[0]]);
    assert_eq!(slots(1), [lead[1], bass[1]]);
    assert!(slots(2).is_empty(), "there are no more patterns");
    assert_eq!(stage.studio.app.launch_lanes(), [stage.lead, stage.bass]);
}

#[test]
fn starting_a_slot_starts_the_launcher_and_the_next_slot_comes_in_on_the_bar() {
    let mut stage = Stage::new();
    let lead = stage.lead;
    assert!(!stage.studio.app.launching());
    stage.launch(0, lead);
    assert!(stage.studio.app.launching());
    assert!(peak(&stage.play(BEAT)) > 0.1);
    assert_eq!(stage.plays(lead), Some((0, 0)));
    stage.launch(1, lead);
    stage.play(BEAT);
    assert_eq!(stage.plays(lead), Some((0, 0)), "until the bar ends");
    assert_eq!(stage.studio.app.lane_now(lead).waits, Some((Some(stage.scene(1)), BAR_TICKS)));
    stage.play(3 * BEAT);
    assert_eq!(stage.plays(lead), Some((1, 1)));
    assert_eq!(stage.studio.app.lane_now(lead).waits, None);
    stage.studio.run(Action::Stop);
    assert_eq!(stage.plays(lead), None);
}

#[test]
fn a_scene_starts_its_row_and_stops_the_lanes_it_has_nothing_for() {
    let mut stage = Stage::new();
    let (lead, bass) = (stage.lead, stage.bass);
    let second = stage.scene(1);
    stage.studio.run(Action::FillSlot { scene: second, part: bass, pattern: None });
    stage.studio.run(Action::LaunchScene(stage.scene(0)));
    stage.play(BEAT);
    assert_eq!((stage.plays(lead), stage.plays(bass)), (Some((0, 0)), Some((0, 0))));
    let scenes = stage.studio.app.doc().launcher.scenes.clone();
    assert!(stage.studio.app.scene_plays(&scenes[0]));
    stage.studio.run(Action::LaunchScene(second));
    stage.play(BAR);
    assert_eq!((stage.plays(lead), stage.plays(bass)), (Some((1, 1)), None));
    assert!(stage.studio.app.scene_plays(&scenes[1]) && !stage.studio.app.scene_plays(&scenes[0]));
    stage.studio.run(Action::StopLanes);
    stage.play(BAR);
    assert!(peak(&stage.play(BEAT)) < 0.01, "only the last of the notes that were let go");
    assert!(stage.studio.app.launching(), "the clock goes on");
}

#[test]
fn the_launcher_is_played_with_the_lock_on_and_its_slots_are_not_changed() {
    let mut stage = Stage::new();
    let lead = stage.lead;
    let scene = stage.scene(0);
    stage.studio.run(Action::ToggleLock);
    stage.launch(0, lead);
    stage.play(BEAT);
    assert_eq!(stage.plays(lead), Some((0, 0)));
    stage.studio.run(Action::FillSlot { scene, part: lead, pattern: None });
    assert!(stage.studio.app.doc().launcher.slot(scene, lead).is_some());
}

#[test]
fn record_in_the_launcher_asks_before_it_clears_the_song() {
    let mut stage = Stage::new();
    let lead = stage.lead;
    // The song has a block of the lead, and an automation track for its level.
    stage.studio.run(Action::AddBlock { pattern: stage.patterns(lead)[1], start: 0 });
    stage.studio.run(Action::AddAutomation { module: lead, param: sine::LEVEL });
    let (patterns, scenes) = (stage.studio.app.doc().patterns.len(), stage.studio.app.doc().launcher.scenes.len());

    stage.studio.run(Action::ToggleRecord);
    let asked = stage.studio.app.dialog.clone().expect("a question");
    assert_eq!(asked.title, "Clear the song and record a new one?");
    assert!(asked.text.contains("1 block and 1 automation track"), "{}", asked.text);
    assert!(!stage.studio.app.view.record, "nothing is done until the question is answered");
    assert_eq!(stage.blocks(lead), [(1, 0, 4, 0)]);

    // "Keep the song" changes nothing.
    assert_eq!(asked.choices[1].0, "Keep the song");
    stage.studio.run(asked.choices[1].1.clone());
    assert!(stage.studio.app.dialog.is_none() && !stage.studio.app.view.record);
    assert_eq!(stage.blocks(lead), [(1, 0, 4, 0)]);

    // "Clear the song and record" takes the blocks and the tracks out, and record is on.
    stage.studio.run(Action::ToggleRecord);
    assert_eq!(asked.choices[0].0, "Clear the song and record");
    stage.studio.run(asked.choices[0].1.clone());
    assert!(stage.studio.app.dialog.is_none() && stage.studio.app.view.record);
    assert!(stage.blocks(lead).is_empty() && stage.studio.app.doc().automation.is_empty());
    let doc = stage.studio.app.doc();
    assert_eq!((doc.patterns.len(), doc.launcher.scenes.len()), (patterns, scenes), "the patterns and scenes stay");

    // The song comes back in one step.
    assert_eq!(stage.studio.app.undo_label(), Some("Clear the song to record"));
    stage.studio.run(Action::Undo);
    assert_eq!(stage.blocks(lead), [(1, 0, 4, 0)]);
    assert_eq!(stage.studio.app.doc().automation.len(), 1);
}

#[test]
fn record_in_the_launcher_does_not_ask_about_a_song_that_holds_nothing() {
    let mut stage = Stage::new();
    stage.studio.run(Action::ToggleRecord);
    assert!(stage.studio.app.dialog.is_none() && stage.studio.app.view.record);
    assert_eq!(stage.studio.app.undo_label(), Some("Add Scene 3"), "no step is made of nothing");
}

#[test]
fn record_that_is_pressed_while_the_launcher_plays_stops_it_and_the_song_starts_at_bar_1() {
    let mut stage = Stage::new();
    let lead = stage.lead;
    stage.launch(0, lead);
    stage.play(BAR + BEAT);
    stage.studio.run(Action::ToggleRecord);
    assert!(!stage.studio.app.playing() && stage.studio.app.view.record);
    stage.launch(1, lead);
    stage.play(BAR);
    stage.studio.run(Action::Stop);
    assert_eq!(stage.blocks(lead), [(1, 0, 4, 0)]);
}

#[test]
fn a_performance_is_recorded_into_the_song_as_blocks() {
    let mut stage = Stage::new();
    let (lead, bass) = (stage.lead, stage.bass);
    // The lead has a block already, from bar 1 to bar 5. The recording takes its place.
    let old = stage.patterns(lead)[1];
    stage.studio.run(Action::AddBlock { pattern: old, start: 0 });
    let block = stage.studio.app.doc().lanes[0].blocks[0].id;
    stage.studio.run(Action::ResizeBlock { id: block, length: 5 * BAR_TICKS, done: true });
    stage.studio.run(Action::RecordFromLauncher { sure: true });
    stage.studio.settle();

    stage.launch(0, lead);
    stage.play(BAR / 2);
    assert!(stage.studio.app.recording_performance());
    stage.launch(1, lead);
    stage.launch(0, bass);
    stage.play(BAR);
    stage.studio.run(Action::StopLane(lead));
    stage.play(BAR);
    stage.studio.run(Action::Stop);
    // The lead: a bar of the first, a bar of the second, and nothing after it. The bass came
    // in on bar 2 and played until the stop, in the middle of bar 3.
    assert_eq!(stage.blocks(lead), [(0, 0, 4, 0), (1, 4, 8, 0)]);
    assert_eq!(stage.blocks(bass), [(0, 4, 10, 0)]);
    assert!(!stage.studio.app.view.record, "record goes off when the recording ends");
    assert_eq!(stage.studio.app.undo_label(), Some("Record the performance"));
    stage.studio.run(Action::Undo);
    assert!(stage.blocks(lead).is_empty() && stage.blocks(bass).is_empty());
    stage.studio.run(Action::Undo);
    assert_eq!(stage.blocks(lead), [(1, 0, 20, 0)], "the song that was cleared");

    // Played back from the timeline it is the same music.
    stage.studio.run(Action::Redo);
    stage.studio.run(Action::Redo);
    stage.studio.run(Action::ShowLauncher(false));
    stage.studio.run(Action::Play);
    assert!(!stage.studio.app.launching() && peak(&stage.play(BEAT)) > 0.1);
}

#[test]
fn a_knob_turned_in_a_recording_is_an_automation_track_that_starts_with_the_value_from_before() {
    let mut stage = Stage::new();
    let lead = stage.lead;
    stage.studio.run(Action::ToggleRecord);
    stage.launch(0, lead);
    // The level is 0.5. In bar 2 it is turned down to 0.2 in one even move, and in bar 3 it
    // is put up to 0.8 at once.
    stage.play_to(BAR);
    stage.studio.run(Action::SetParam { module: lead, param: sine::LEVEL, value: 0.4, done: false });
    stage.play_to(BAR + BEAT / 10);
    stage.studio.run(Action::SetParam { module: lead, param: sine::LEVEL, value: 0.3, done: false });
    stage.play_to(BAR + BEAT / 5);
    stage.studio.run(Action::SetParam { module: lead, param: sine::LEVEL, value: 0.2, done: true });
    stage.play_to(2 * BAR);
    stage.studio.run(Action::SetParam { module: lead, param: sine::LEVEL, value: 0.8, done: true });
    stage.play_to(3 * BAR);
    stage.studio.run(Action::Stop);

    // The level from before is at the start of the song and holds until the first move. A
    // move that comes after a pause is a step: the level holds until then. The middle of
    // the even move is on the straight line between its ends, so it needs no corner.
    let corners = stage.corners(lead, sine::LEVEL);
    assert_eq!(corners, [(0.0, 50), (4.0, 50), (4.0, 40), (4.2, 20), (8.0, 20), (8.0, 80)]);
    assert_eq!(stage.blocks(lead), [(0, 0, 12, 0)]);

    // Played back from the timeline, the level does what the hand did.
    stage.studio.run(Action::ShowLauncher(false));
    stage.studio.run(Action::Play);
    stage.play(BAR / 2);
    assert_eq!(stage.studio.app.moved(lead, sine::LEVEL), Some(0.5), "the knob is at 0.8, and the song has it at 0.5");
    stage.play(BAR);
    assert_eq!(stage.studio.app.moved(lead, sine::LEVEL), Some(0.2));
    stage.studio.run(Action::Stop);

    // The blocks and the track are one step.
    assert_eq!(stage.studio.app.undo_label(), Some("Record the performance"));
    stage.studio.run(Action::Undo);
    assert!(stage.studio.app.doc().automation.is_empty() && stage.blocks(lead).is_empty());
}

#[test]
fn a_recording_over_an_automation_track_keeps_its_line_before_and_after() {
    let mut stage = Stage::new();
    let lead = stage.lead;
    // The level goes from 0 at the start of the song to 1 at bar 5.
    stage.studio.run(Action::AddAutomation { module: lead, param: sine::LEVEL });
    let track = stage.studio.app.doc().automation[0].id;
    stage.studio.run(Action::SetAutomationPoint { track, point: Some(0), tick: 0, knob: 0.0, done: true });
    stage.studio.run(Action::SetAutomationPoint { track, point: None, tick: 4 * BAR_TICKS, knob: 1.0, done: true });
    // Record is switched on in the timeline, so the song is not cleared.
    stage.studio.run(Action::ShowLauncher(false));
    stage.studio.run(Action::ToggleRecord);
    stage.studio.run(Action::ShowLauncher(true));
    stage.launch(0, lead);
    stage.play_to(BAR);
    stage.studio.run(Action::SetParam { module: lead, param: sine::LEVEL, value: 0.6, done: true });
    stage.play_to(2 * BAR);
    stage.studio.run(Action::Stop);

    // Until the knob is turned the line is as it was drawn, a quarter of the way up at bar
    // 2. The knob holds to the end of the recording, and from there the old line goes on.
    let corners = stage.corners(lead, sine::LEVEL);
    assert_eq!(corners, [(0.0, 0), (4.0, 25), (4.0, 60), (8.0, 60), (8.0, 50), (16.0, 100)]);
}

#[test]
fn a_knob_that_is_turned_while_nothing_is_recorded_makes_no_track() {
    let mut stage = Stage::new();
    let lead = stage.lead;
    stage.launch(0, lead);
    stage.play(BAR);
    stage.studio.run(Action::SetParam { module: lead, param: sine::LEVEL, value: 0.2, done: true });
    stage.play(BAR);
    stage.studio.run(Action::Stop);
    assert!(stage.studio.app.doc().automation.is_empty());
}

#[test]
fn a_control_of_the_hardware_that_moves_a_setting_is_recorded_as_a_knob_is() {
    let mut stage = Stage::new();
    let lead = stage.lead;
    // The control with the number 21 has learned to move the level of the lead.
    stage.studio.run(Action::LearnMidi(MidiTarget::Param(ParamRef { module: lead, param: sine::LEVEL })));
    stage.studio.app.live().control(0, 21, 64);
    stage.play(BEAT);
    stage.studio.run(Action::ToggleRecord);
    stage.launch(0, lead);
    // At the start of bar 2 it is turned all the way down.
    stage.play_to(BAR);
    stage.studio.app.live().control(0, 21, 0);
    stage.play_to(2 * BAR);
    stage.studio.run(Action::Stop);

    let corners = stage.corners(lead, sine::LEVEL);
    assert_eq!(corners[0], (0.0, 50), "where the level was before is at the start of the song");
    assert_eq!(corners.last().unwrap().1, 0, "and it ends where the control put it");
    assert!(corners.iter().all(|(at, _)| *at == 0.0 || (4.0..4.5).contains(at)), "{corners:?}");
}

#[test]
fn a_control_of_the_hardware_that_is_turned_slowly_is_recorded_as_it_moves() {
    let mut stage = Stage::new();
    let lead = stage.lead;
    stage.studio.run(Action::LearnMidi(MidiTarget::Param(ParamRef { module: lead, param: sine::LEVEL })));
    stage.studio.app.live().control(0, 21, 64);
    stage.play(BEAT);
    stage.studio.run(Action::ToggleRecord);
    stage.launch(0, lead);
    // Through all of bar 2 it is turned down, a little at a time, and it never rests.
    for step in 0..=64 {
        stage.play_to(BAR + step * BEAT / 16);
        stage.studio.app.live().control(0, 21, 64 - step as u8);
    }
    stage.play_to(3 * BAR);
    stage.studio.run(Action::Stop);

    let track = stage.studio.app.doc().automation_of(lead, sine::LEVEL).expect("an automation track");
    let level = |beat: Tick| (track.line.at(beat * TICKS_PER_BEAT).unwrap() * 100.0).round() as i32;
    assert_eq!(level(4), 50, "it starts where it was");
    assert!((23..=28).contains(&level(6)), "in the middle of the turn it is half way down: {}", level(6));
    assert_eq!(level(9), 0, "and after the turn it is all the way down");
}

#[test]
fn a_time_that_is_held_in_beats_has_no_automation_track() {
    let mut stage = Stage::new();
    let lead = stage.lead;
    let delay = stage.studio.add_wired("noot.delay");
    stage.studio.run(Action::HoldInBeats { module: delay, param: 0, on: true });
    stage.studio.run(Action::AddAutomation { module: delay, param: 0 });
    assert_eq!(stage.studio.app.status, "Delay time is held in beats, and has no automation track");
    stage.studio.settle();

    // Turned in a recording, it makes no track.
    stage.studio.run(Action::ShowLauncher(true));
    stage.studio.run(Action::ToggleRecord);
    stage.launch(0, lead);
    stage.play_to(BAR);
    stage.studio.run(Action::SetBeats { module: delay, param: 0, beats: 0.25, done: true });
    stage.studio.run(Action::SetParam { module: delay, param: 0, value: 100.0, done: true });
    stage.play_to(2 * BAR);
    stage.studio.run(Action::Stop);
    assert!(stage.studio.app.doc().automation.is_empty());
    assert_eq!(stage.blocks(lead), [(0, 0, 8, 0)]);
}

#[test]
fn a_knob_of_a_module_that_is_deleted_in_the_recording_makes_no_track() {
    let mut stage = Stage::new();
    let (lead, bass) = (stage.lead, stage.bass);
    stage.studio.run(Action::ToggleRecord);
    stage.launch(0, lead);
    stage.play_to(BAR);
    stage.studio.run(Action::SetParam { module: bass, param: sine::LEVEL, value: 0.1, done: true });
    stage.studio.run(Action::SetParam { module: lead, param: sine::LEVEL, value: 0.1, done: true });
    stage.studio.run(Action::Select(Selected::Module(bass)));
    stage.studio.run(Action::DeleteSelected);
    stage.play_to(2 * BAR);
    stage.studio.run(Action::Stop);
    let tracks: Vec<Id> = stage.studio.app.doc().automation.iter().map(|track| track.module).collect();
    assert_eq!(tracks, [lead]);
}

/// The Z key is C-4, the note 60.
const Z: u32 = 0;
/// How long before a key goes down the sound it is played to was made. A note is put that
/// much earlier than it came.
const LATE: usize = 384;

#[test]
fn notes_played_over_a_pattern_go_into_a_variation_for_that_time_round() {
    let mut stage = Stage::new();
    let lead = stage.lead;
    let pattern = stage.patterns(lead)[0];
    stage.studio.run(Action::Select(Selected::Module(lead)));
    stage.studio.run(Action::ShowTab(Tab::Song));
    stage.studio.run(Action::ToggleRecord);
    stage.launch(0, lead);
    // The pattern is a bar long. In its second time round a key is down from row 4 to row 8.
    stage.play_to(BAR + 4 * ROW + LATE);
    stage.studio.live.key(Z, true);
    stage.play_to(BAR + 8 * ROW + LATE);
    stage.studio.live.key(Z, false);
    stage.play_to(3 * BAR);
    stage.studio.run(Action::Stop);

    // The second time round plays a variation, and the others the pattern as it was.
    let patterns = stage.patterns(lead);
    let variation = stage.studio.app.doc().pattern(patterns[2]).unwrap().clone();
    assert_eq!((variation.base, variation.number), (Some(pattern), 2));
    assert_eq!(stage.blocks(lead), [(0, 0, 4, 0), (2, 4, 8, 0), (0, 8, 12, 0)]);
    // The note is in a track of its own, so the notes of the pattern are all there still.
    assert_eq!(stage.notes(variation.id, 0), [(0, Note::On(60))]);
    assert_eq!(stage.notes(variation.id, 1), [(4, Note::On(60)), (8, Note::Off)]);
    assert_eq!(stage.notes(pattern, 0), [(0, Note::On(60))]);
    assert!(stage.notes(pattern, 1).is_empty(), "the pattern has the track, with nothing in it");

    assert_eq!(stage.studio.app.undo_label(), Some("Record the performance"));
    stage.studio.run(Action::Undo);
    assert_eq!(stage.patterns(lead).len(), 2, "the blocks, the variation and its notes are one step");
    assert!(stage.blocks(lead).is_empty());
}

#[test]
fn notes_played_where_the_lane_plays_nothing_go_into_a_new_pattern_of_whole_bars() {
    let mut stage = Stage::new();
    let (lead, bass) = (stage.lead, stage.bass);
    stage.studio.run(Action::Select(Selected::Module(bass)));
    stage.studio.run(Action::ShowTab(Tab::Song));
    stage.studio.run(Action::ToggleRecord);
    // The lead plays. The bass is started in no slot, and is played by hand in bar 2.
    stage.launch(0, lead);
    stage.play_to(BAR + 6 * ROW + LATE);
    stage.studio.live.key(Z, true);
    stage.play_to(BAR + 10 * ROW + LATE);
    stage.studio.live.key(Z, false);
    stage.play_to(3 * BAR + BAR / 2);
    stage.studio.run(Action::Stop);

    // A pattern as long as bar 2, with a block there.
    let patterns = stage.patterns(bass);
    let played = stage.studio.app.doc().pattern(patterns[2]).unwrap().clone();
    assert_eq!((played.name.as_str(), played.rows, played.base), ("Played 1", 16, None));
    assert_eq!(stage.blocks(bass), [(2, 4, 8, 0)]);
    assert_eq!(stage.notes(played.id, 0), [(6, Note::On(60)), (10, Note::Off)]);
}

#[test]
fn a_stretch_of_played_notes_that_is_longer_than_a_pattern_can_be_goes_into_two_patterns() {
    let mut stage = Stage::new();
    let (lead, bass) = (stage.lead, stage.bass);
    // The pattern that the bass loops has 16 rows to the beat, and a new pattern of the bass
    // has as many. A pattern has 1024 rows at the most, so such a pattern is 16 bars at the most.
    stage.studio.run(Action::SelectPattern(stage.patterns(bass)[1]));
    stage.studio.run(Action::SetRowsPerBeatAnyway(16));
    stage.studio.run(Action::ShowLauncher(true));
    stage.studio.run(Action::Select(Selected::Module(bass)));
    stage.studio.run(Action::ShowTab(Tab::Song));
    stage.studio.settle();
    stage.studio.run(Action::ToggleRecord);
    stage.launch(0, lead);
    // The bass is played in bar 1 and in bar 18.
    for bar in [0, 17] {
        stage.play_to(bar * BAR + 4 * ROW + LATE);
        stage.studio.live.key(Z, true);
        stage.play_to(bar * BAR + 8 * ROW + LATE);
        stage.studio.live.key(Z, false);
    }
    stage.play_to(19 * BAR);
    stage.studio.run(Action::Stop);

    let patterns = stage.patterns(bass);
    let made: Vec<(String, u32)> = patterns[2..]
        .iter()
        .map(|id| stage.studio.app.doc().pattern(*id).unwrap().clone())
        .map(|pattern| (pattern.name.clone(), pattern.rows))
        .collect();
    assert_eq!(made, [("Played 1".to_string(), 64), ("Played 2".to_string(), 64)], "a bar each");
    assert_eq!(stage.blocks(bass), [(2, 0, 4, 0), (3, 68, 72, 0)], "where it was played");
    assert_eq!(stage.notes(patterns[3], 0), [(16, Note::On(60)), (32, Note::Off)]);
}

#[test]
fn a_key_that_is_down_when_the_recording_ends_is_let_go_there() {
    let mut stage = Stage::new();
    let lead = stage.lead;
    stage.studio.run(Action::Select(Selected::Module(lead)));
    stage.studio.run(Action::ShowTab(Tab::Song));
    stage.studio.run(Action::ToggleRecord);
    stage.launch(0, lead);
    stage.play_to(4 * ROW + LATE);
    stage.studio.live.key(Z, true);
    stage.play_to(BAR / 2 + LATE);
    stage.studio.run(Action::Stop);
    let variation = stage.patterns(lead)[2];
    assert_eq!(stage.notes(variation, 1), [(4, Note::On(60)), (8, Note::Off)]);
}

#[test]
fn record_that_is_on_from_the_timeline_keeps_what_plays_from_there_and_clears_nothing() {
    let mut stage = Stage::new();
    let (lead, bass) = (stage.lead, stage.bass);
    stage.studio.run(Action::AddBlock { pattern: stage.patterns(bass)[0], start: 0 });
    stage.launch(0, lead);
    stage.play(BAR / 4);
    // Record is switched on in the timeline, while the launcher plays.
    stage.studio.run(Action::ShowLauncher(false));
    stage.studio.run(Action::ToggleRecord);
    stage.studio.run(Action::ShowLauncher(true));
    assert!(stage.studio.app.dialog.is_none() && stage.studio.app.launching());
    stage.play(BAR / 2);
    stage.studio.run(Action::ToggleRecord);
    stage.play(BEAT);
    assert!(!stage.studio.app.recording_performance() && stage.studio.app.launching());
    assert_eq!(stage.blocks(lead), [(0, 1, 3, 1)]);
    assert_eq!(stage.blocks(bass), [(0, 0, 4, 0)], "the block of the bass is there still");
}

#[test]
fn the_sound_of_a_module_is_recorded_with_a_performance() {
    let mut stage = Stage::new();
    let lead = stage.lead;
    stage.studio.run(Action::RecordsSoundOf(Some(lead)));
    stage.studio.run(Action::ToggleRecord);
    stage.launch(0, lead);
    stage.play(BAR);
    stage.studio.run(Action::Stop);
    stage.play(2048);
    stage.studio.app.wait();
    let doc = stage.studio.app.doc();
    let player = doc.modules.iter().find(|module| stage.studio.app.plays_files(module.id)).expect("a recording");
    let lane = doc.lanes.iter().find(|lane| lane.module == player.id).unwrap();
    assert_eq!((lane.blocks[0].start, lane.blocks[0].length), (0, BAR_TICKS));
    assert_eq!(stage.blocks(lead), [(0, 0, 4, 0)], "the performance is there as well");
}

#[test]
fn what_follows_a_slot_is_set_and_happens_by_itself() {
    let mut stage = Stage::new();
    let (lead, scene) = (stage.lead, stage.scene(0));
    let follow = Some(FollowOn { after: 2, to: FollowTo::NextSlot });
    stage.studio.run(Action::SetFollowOn { scene, part: lead, follow });
    assert_eq!(stage.studio.app.doc().launcher.slot(scene, lead).unwrap().follow, follow);
    stage.launch(0, lead);
    stage.play(2 * BAR - BEAT);
    assert_eq!(stage.plays(lead), Some((0, 0)));
    stage.play(2 * BEAT);
    assert_eq!(stage.plays(lead), Some((1, 1)));
}

#[test]
fn a_slot_is_empty_once_its_pattern_is_deleted_and_undo_fills_it_again() {
    let mut stage = Stage::new();
    let lead = stage.lead;
    let (scene, pattern) = (stage.scene(0), stage.patterns(lead)[0]);
    stage.studio.run(Action::DeletePattern(pattern));
    assert_eq!(stage.studio.app.doc().launcher.slot(scene, lead), None);
    stage.studio.run(Action::Undo);
    assert_eq!(stage.studio.app.doc().launcher.slot(scene, lead).unwrap().pattern, pattern);
    stage.studio.run(Action::ShowTab(Tab::Modules));
    stage.studio.run(Action::Select(Selected::Module(lead)));
    stage.studio.run(Action::DeleteSelected);
    assert_eq!(stage.studio.app.launch_lanes(), [stage.bass]);
    assert_eq!(stage.studio.app.doc().launcher.slot(scene, lead), None);
}

#[test]
fn a_button_of_the_controller_editor_starts_a_scene_or_starts_and_stops_a_slot() {
    let mut stage = Stage::new();
    let (lead, bass, scene) = (stage.lead, stage.bass, stage.scene(0));
    let mut add = |part| {
        stage.studio.run(Action::AddController { new: NewController::Launch { scene, part }, pos: None });
        let Selected::Controller(id) = stage.studio.app.view.selected else { panic!("no button") };
        id
    };
    let (row, slot) = (add(None), add(Some(lead)));
    stage.studio.settle();
    let press = |stage: &mut Stage, id| {
        stage.studio.run(Action::PlayController { id, at: [1.0, 0.0], done: true });
        stage.play(BAR);
    };
    press(&mut stage, row);
    assert_eq!((stage.plays(lead), stage.plays(bass)), (Some((0, 0)), Some((0, 0))));
    press(&mut stage, slot);
    assert_eq!((stage.plays(lead), stage.plays(bass)), (None, Some((0, 0))));
    press(&mut stage, slot);
    assert_eq!(stage.plays(lead), Some((0, 0)));

    // The button of a scene goes with it, and comes back with it.
    let buttons = |stage: &Stage| stage.studio.app.doc().desks[0].controllers.len();
    stage.studio.run(Action::DeleteScene(scene));
    assert_eq!(buttons(&stage), 0);
    stage.studio.run(Action::Undo);
    assert_eq!(buttons(&stage), 2);
}

#[test]
fn scenes_are_renamed_moved_and_deleted() {
    let mut stage = Stage::new();
    let names = |stage: &Stage| {
        stage.studio.app.doc().launcher.scenes.iter().map(|scene| scene.name.clone()).collect::<Vec<_>>()
    };
    stage.studio.run(Action::RenameScene { scene: stage.scene(0), name: " Intro ".into() });
    stage.studio.run(Action::MoveScene { scene: stage.scene(0), by: 1 });
    assert_eq!(names(&stage), ["Scene 2", "Intro", "Scene 3"]);
    stage.studio.run(Action::DeleteScene(stage.scene(0)));
    assert_eq!(names(&stage), ["Intro", "Scene 3"]);
    stage.studio.run(Action::SetLaunchTiming(Timing::Beat));
    assert_eq!(stage.studio.app.doc().launcher.timing, Timing::Beat);
}

#[test]
fn the_keys_choose_a_slot_and_start_and_stop_it() {
    let mut stage = Stage::new();
    let (lead, bass) = (stage.lead, stage.bass);
    assert_eq!(stage.studio.app.view.tab, Tab::Song);
    stage.studio.keys(&["Down", "Down", "Right"]);
    assert_eq!(stage.studio.app.view.clip, Some((stage.scene(1), bass)));
    stage.studio.keys(&["Enter"]);
    stage.play(BEAT);
    assert_eq!((stage.plays(lead), stage.plays(bass)), (None, Some((1, 1))));
    stage.studio.keys(&["S"]);
    stage.play(BAR);
    assert_eq!(stage.plays(bass), None);
    stage.studio.keys(&["Shift+Enter"]);
    stage.play(BAR);
    assert_eq!((stage.plays(lead), stage.plays(bass)), (Some((1, 1)), Some((1, 1))));
    stage.studio.keys(&["Delete"]);
    assert_eq!(stage.studio.app.doc().launcher.slot(stage.scene(1), bass), None);
}
