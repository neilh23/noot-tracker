//! The launcher: patterns that are started by hand, on the bar, while the song clock runs.
// Tests are not real-time code.
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

mod common;

use common::*;
use noot_core::TICKS_PER_BEAT;
use noot_doc::{Cell, ChangeTo, FollowOn, FollowTo, Id, Slot, Timing};
use noot_engine::Launched;
use noot_module_api::table;

// In a debug build, any allocation inside `assert_no_alloc` aborts the test run.
#[cfg(debug_assertions)]
#[global_allocator]
static ALLOC: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

/// A click at a level of so many hundredths, to tell the patterns apart.
fn at(level: u8) -> Cell {
    Cell { volume: Some((level as u32 * 128 / 100) as u8), ..note(60) }
}

/// The clicks in a sound, as (beat, level to the nearest five hundredths).
fn beats(sound: &[f32]) -> Vec<(usize, u32)> {
    let clicks = sound.iter().enumerate().filter(|(_, level)| **level != 0.0);
    clicks
        .map(|(frame, level)| {
            assert_eq!(frame % BEAT, 0, "a click at frame {frame} is not on a beat");
            (frame / BEAT, (level * 20.0).round() as u32 * 5)
        })
        .collect()
}

/// A click module with three scenes. Each slot has a pattern that clicks on its first row
/// only, at 25, 50 and 75 hundredths, of 4, 2 and 3 beats.
struct Stage {
    rig: Rig,
    clicks: Id,
    scenes: [Id; 3],
    patterns: [Id; 3],
}

impl Stage {
    fn new() -> Self {
        let mut rig = Rig::new();
        let clicks = rig.add(table::<Clicks>());
        let patterns =
            [(4, 25), (2, 50), (3, 75)].map(|(rows, level)| rig.pattern(clicks, rows, 1, &[(0, 0, at(level))]));
        let scenes = rig.edit(|e| {
            patterns.map(|pattern| {
                let scene = e.add_scene("Scene");
                e.put_in_slot(scene, Slot { pattern, follow: None }).unwrap();
                scene
            })
        });
        Self { rig, clicks, scenes, patterns }
    }

    fn follow(&mut self, scene: usize, after: u32, to: FollowTo) {
        let slot = Slot { pattern: self.patterns[scene], follow: Some(FollowOn { after, to }) };
        self.rig.edit(|e| e.put_in_slot(self.scenes[scene], slot).unwrap());
    }

    fn play(&mut self) {
        self.rig.settle();
        self.rig.controller.play_launcher(0);
    }

    fn launch(&mut self, scene: Option<usize>, timing: Timing) {
        self.rig.controller.launch(self.clicks, scene.map(|scene| self.scenes[scene]), timing);
    }

    /// Plays this many beats and gives the clicks.
    fn beats(&mut self, many: usize) -> Vec<(usize, u32)> {
        beats(&self.rig.run(many * BEAT))
    }
}

#[test]
fn nothing_plays_until_it_is_launched_and_the_blocks_of_the_song_stay_silent() {
    let mut stage = Stage::new();
    stage.rig.block(stage.patterns[2], 0, 16);
    stage.play();
    assert_eq!(stage.beats(4), []);
    stage.launch(Some(0), Timing::Bar);
    assert_eq!(stage.beats(8), [(0, 25), (4, 25)], "it goes round until it is stopped");
}

#[test]
fn a_pattern_starts_on_the_next_bar_and_the_one_before_plays_until_then() {
    let mut stage = Stage::new();
    stage.play();
    stage.launch(Some(1), Timing::Bar);
    // Both are counted from the beat that the run starts at.
    assert_eq!(stage.beats(3), [(0, 50), (2, 50)]);
    stage.launch(Some(2), Timing::Bar);
    assert_eq!(stage.beats(5), [(1, 75), (4, 75)], "on beat 4, and then at its own length of 3");
}

#[test]
fn the_timing_can_be_the_beat_or_the_end_of_the_pattern_that_plays() {
    let mut stage = Stage::new();
    stage.play();
    stage.launch(Some(2), Timing::Bar);
    stage.beats(1);
    stage.rig.run(BEAT / 2);
    stage.launch(Some(0), Timing::Pattern);
    stage.rig.run(BEAT / 2);
    assert_eq!(stage.beats(4), [(1, 25)], "the pattern of three beats ends on beat 3");
    stage.rig.run(BEAT / 2);
    stage.launch(Some(1), Timing::Beat);
    stage.rig.run(BEAT / 2);
    assert_eq!(stage.beats(2), [(0, 50)]);
}

#[test]
fn stopping_a_lane_lets_its_notes_go_on_the_bar() {
    let mut rig = Rig::new();
    let sine = rig.add(table::<noot_modules::Sine>());
    let held = rig.pattern(sine, 16, 1, &[(0, 0, note(69))]);
    let scene = rig.edit(|e| {
        let scene = e.add_scene("Scene");
        e.put_in_slot(scene, Slot { pattern: held, follow: None }).unwrap();
        scene
    });
    rig.settle();
    rig.controller.play_launcher(0);
    rig.controller.launch(sine, Some(scene), Timing::Bar);
    assert!(peak(&rig.run(2 * BEAT)) > 0.1);
    rig.controller.launch(sine, None, Timing::Bar);
    assert!(peak(&rig.run(2 * BEAT)[BEAT..]) > 0.1, "it sounds until the bar ends");
    assert!(peak(&rig.run(8 * BEAT)[6 * BEAT..]) < 1e-6, "it has rung out");
}

#[test]
fn a_slot_goes_over_to_the_next_one_by_itself_after_so_many_times_round() {
    let mut stage = Stage::new();
    stage.follow(0, 1, FollowTo::NextSlot);
    stage.follow(1, 2, FollowTo::NextSlot);
    stage.follow(2, 1, FollowTo::Stop);
    stage.play();
    stage.launch(Some(0), Timing::Bar);
    assert_eq!(stage.beats(16), [(0, 25), (4, 50), (6, 50), (8, 75)]);
}

#[test]
fn a_slot_steps_through_the_variations_of_its_pattern() {
    let mut stage = Stage::new();
    let first = stage.patterns[1];
    for level in [60, 70] {
        stage.rig.edit(|e| {
            let variation = e.add_variation(first).unwrap();
            e.set_cells(variation, 0, vec![(0, at(level))]).unwrap();
        });
    }
    stage.follow(1, 1, FollowTo::NextVariation);
    stage.play();
    stage.launch(Some(1), Timing::Bar);
    let levels: Vec<u32> = stage.beats(8).into_iter().map(|(_, level)| level).collect();
    assert_eq!(levels, [50, 60, 70, 50]);

    stage.follow(1, 1, FollowTo::RandomVariation);
    assert!(stage.rig.sync().unwrap());
    let levels: Vec<u32> = stage.beats(60).into_iter().map(|(_, level)| level).collect();
    assert!(levels.windows(2).all(|pair| pair[0] != pair[1]), "always another one: {levels:?}");
    assert!([50, 60, 70].iter().all(|level| levels.contains(level)), "{levels:?}");
}

#[test]
fn what_is_started_by_hand_goes_before_what_follows_by_itself() {
    let mut stage = Stage::new();
    stage.follow(0, 1, FollowTo::NextSlot);
    stage.play();
    stage.launch(Some(0), Timing::Bar);
    stage.beats(2);
    stage.launch(Some(2), Timing::Bar);
    assert_eq!(stage.beats(4), [(2, 75)], "both are due on beat 4");
}

#[test]
fn the_program_is_told_what_waits_and_what_has_started() {
    let mut stage = Stage::new();
    stage.follow(0, 1, FollowTo::Stop);
    stage.play();
    stage.beats(1);
    stage.launch(Some(0), Timing::Bar);
    stage.beats(1);
    let plays = Some((stage.scenes[0], stage.patterns[0]));
    let told = Launched { part: stage.clicks, plays, at: 4 * TICKS_PER_BEAT, waits: true };
    assert_eq!(stage.rig.controller.launched(), [told]);
    stage.beats(8);
    let stopped = Launched { plays: None, at: 8 * TICKS_PER_BEAT, waits: false, ..told };
    assert_eq!(stage.rig.controller.launched(), [Launched { waits: false, ..told }, stopped]);
}

#[test]
fn a_pattern_goes_on_playing_while_the_project_is_changed_and_stops_when_its_slot_is_emptied() {
    let mut stage = Stage::new();
    stage.play();
    stage.launch(Some(1), Timing::Bar);
    stage.beats(3);
    stage.rig.edit(|e| e.add_scene("Another"));
    assert!(stage.rig.sync().unwrap());
    assert_eq!(stage.beats(3), [(1, 50)], "in its place");
    let scene = stage.scenes[1];
    stage.rig.edit(|e| e.change_launcher(|l| l.scenes.retain(|s| s.id != scene)).unwrap());
    assert!(stage.rig.sync().unwrap());
    assert_eq!(stage.beats(4), []);
    assert_eq!(stage.rig.controller.launched().last().unwrap().plays, None);
}

#[test]
fn bars_follow_the_time_signatures_of_the_song() {
    let mut stage = Stage::new();
    stage.rig.edit(|e| e.add_change(4 * TICKS_PER_BEAT, ChangeTo::Signature(3, 4)).unwrap());
    stage.play();
    stage.beats(5);
    stage.launch(Some(1), Timing::Bar);
    assert_eq!(stage.beats(4), [(2, 50)], "on beat 7");
}

#[test]
fn a_group_plays_what_is_launched_in_its_lane_to_every_module_of_its_part() {
    let mut rig = Rig::new();
    let (a, b) = (rig.add(table::<Clicks>()), rig.add(table::<Clicks>()));
    let group = rig.edit(|e| {
        let group = e.add_group("Both", &[a, b]).unwrap();
        for module in [a, b] {
            e.change_module(module, |m| m.plays = noot_doc::Plays::Part(group)).unwrap();
        }
        group
    });
    let scene = rig.edit(|e| {
        let pattern = e.add_pattern(group, "Both", 4, 1, 1).unwrap();
        e.set_cells(pattern, 0, vec![(0, at(25))]).unwrap();
        let scene = e.add_scene("Scene");
        e.put_in_slot(scene, Slot { pattern, follow: None }).unwrap();
        scene
    });
    rig.settle();
    rig.controller.play_launcher(0);
    rig.controller.launch(group, Some(scene), Timing::Bar);
    assert_eq!(beats(&rig.run(4 * BEAT)), [(0, 50)], "two at a quarter");
}

// ---- An engine for the headphones, which follows the one that plays the song

/// Two stages with the same patterns: the song, and what is heard on the headphones.
struct Pair {
    song: Stage,
    phones: Stage,
}

impl Pair {
    fn new() -> Self {
        let mut pair = Self { song: Stage::new(), phones: Stage::new() };
        pair.song.rig.settle();
        pair.phones.rig.settle();
        pair
    }

    /// Plays this many frames on both, as the sound card asks for them.
    fn run(&mut self, frames: usize) -> [Vec<f32>; 2] {
        let mut heard = [Vec::new(), Vec::new()];
        while heard[0].len() < frames {
            let mut block = vec![0.0; 2 * 250.min(frames - heard[0].len())];
            self.song.rig.engine.process(&mut block);
            heard[0].extend(block.iter().step_by(2));
            let (song, phones) = (&self.song.rig.engine, &mut self.phones.rig.engine);
            assert_no_alloc::assert_no_alloc(|| {
                phones.follow(song);
                phones.process(&mut block);
            });
            heard[1].extend(block.iter().step_by(2));
        }
        heard
    }

    fn listen(&mut self, scene: Option<usize>) {
        self.phones.rig.controller.listen(scene.map(|scene| self.phones.scenes[scene]));
    }
}

#[test]
fn a_slot_that_is_listened_to_comes_in_at_once_in_step_with_the_song() {
    let mut pair = Pair::new();
    pair.song.rig.controller.play_launcher(0);
    pair.song.launch(Some(0), Timing::Bar);
    pair.run(5 * BEAT + BEAT / 2);
    // Half way through beat 5 of the song. The slot of two beats has played since the bar
    // line, which was at beat 4.
    pair.listen(Some(1));
    let [song, phones] = pair.run(4 * BEAT);
    let clicks = |sound: &[f32]| beats(&sound[BEAT / 2..]);
    assert_eq!(clicks(&song), [(2, 25)], "the song goes on as it was");
    assert_eq!(clicks(&phones), [(0, 50), (2, 50)]);
    pair.listen(None);
    assert_eq!(peak(&pair.run(4 * BEAT)[1]), 0.0);
}

#[test]
fn with_the_song_stopped_a_slot_is_listened_to_from_its_start_and_then_goes_along_with_the_song() {
    let mut pair = Pair::new();
    pair.listen(Some(2));
    let [song, phones] = pair.run(4 * BEAT);
    assert_eq!((peak(&song), beats(&phones)), (0.0, vec![(0, 75), (3, 75)]));
    pair.run(BEAT / 3);
    pair.song.rig.controller.play_launcher(8 * TICKS_PER_BEAT);
    assert_eq!(beats(&pair.run(4 * BEAT)[1]), [(0, 75), (3, 75)], "it starts again with the song");
}

#[test]
fn the_click_is_heard_on_the_headphones_only_and_in_time() {
    let mut pair = Pair::new();
    pair.phones.rig.controller.set_metronome(Some((4, 4)));
    assert_eq!(peak(&pair.run(BEAT)[1]), 0.0, "nothing plays");
    pair.song.rig.controller.play(0);
    let [song, phones] = pair.run(2 * BEAT);
    assert_eq!(beats(&song), [(0, 75)], "the song has its pattern, and no click");
    let loud = |at: usize| peak(&phones[at..at + 200]) > 0.1;
    assert!(loud(0) && loud(BEAT) && !loud(BEAT / 2));
    pair.song.rig.controller.stop();
    pair.run(500);
    assert_eq!(peak(&pair.run(2 * BEAT)[1]), 0.0);
}
