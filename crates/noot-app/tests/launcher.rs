//! The launcher in a project: scenes and their slots, starting and stopping them, and the
//! recording of a performance into the song.

mod common;

use common::{BEAT, Studio, peak};
use noot_app::{Action, NewController, Selected, Tab};
use noot_core::{TICKS_PER_BEAT, Tick};
use noot_doc::{FollowOn, FollowTo, Id, Timing};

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
fn a_performance_is_recorded_into_the_song_as_blocks() {
    let mut stage = Stage::new();
    let (lead, bass) = (stage.lead, stage.bass);
    // The lead has a block already, from bar 1 to bar 5.
    let old = stage.patterns(lead)[1];
    stage.studio.run(Action::AddBlock { pattern: old, start: 0 });
    let block = stage.studio.app.doc().lanes[0].blocks[0].id;
    stage.studio.run(Action::ResizeBlock { id: block, length: 5 * BAR_TICKS, done: true });
    stage.studio.run(Action::ToggleRecord);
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
    // The lead: a bar of the first, a bar of the second, nothing until the stop, and then
    // what was there. The bass came in on bar 2 and played until the stop, in the middle of
    // bar 3.
    assert_eq!(stage.blocks(lead), [(0, 0, 4, 0), (1, 4, 8, 0), (1, 10, 20, 10)]);
    assert_eq!(stage.blocks(bass), [(0, 4, 10, 0)]);
    assert_eq!(stage.studio.app.undo_label(), Some("Record the performance"));
    stage.studio.run(Action::Undo);
    assert_eq!(stage.blocks(lead), [(1, 0, 20, 0)]);

    // Played back from the timeline it is the same music.
    stage.studio.run(Action::Redo);
    stage.studio.run(Action::ToggleRecord);
    stage.studio.run(Action::ShowLauncher(false));
    stage.studio.run(Action::Play);
    assert!(!stage.studio.app.launching() && peak(&stage.play(BEAT)) > 0.1);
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
fn record_that_is_switched_on_late_keeps_what_plays_from_there() {
    let mut stage = Stage::new();
    let lead = stage.lead;
    stage.launch(0, lead);
    stage.play(BAR / 4);
    stage.studio.run(Action::ToggleRecord);
    stage.play(BAR / 2);
    stage.studio.run(Action::ToggleRecord);
    stage.play(BEAT);
    assert!(!stage.studio.app.recording_performance() && stage.studio.app.launching());
    assert_eq!(stage.blocks(lead), [(0, 1, 3, 1)]);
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
