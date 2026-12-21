//! The headphones: what the player listens to before the audience hears it.

mod common;

use common::*;
use noot_app::{Action, AudioSettings, Cue, Flag, Headphones, Selected};
use noot_doc::{Id, Timing};

/// Two sines, each with a pattern of a bar that holds one note, in a scene of the launcher:
/// the first an octave below the second.
struct Stage {
    studio: Studio,
    sines: [Id; 2],
    scene: Id,
}

fn stage(headphones: Headphones) -> Stage {
    let mut studio = Studio::new();
    let audio = studio.app.settings().audio.clone();
    studio.run(Action::SetAudio(AudioSettings { headphones, ..audio }));
    let sines = [0, 12].map(|key| {
        let sine = studio.add_wired("noot.sine");
        studio.run(Action::AddPattern(sine));
        studio.run(Action::SetRows(16));
        studio.run(Action::EnterNote(key));
        sine
    });
    studio.run(Action::AddScene);
    studio.run(Action::SetLaunchTiming(Timing::Beat));
    let scene = studio.app.doc().launcher.scenes[0].id;
    let mut stage = Stage { studio, sines, scene };
    stage.hear(4800);
    stage
}

impl Stage {
    /// Plays this many frames, and gives what each channel of the sound card had.
    fn hear(&mut self, frames: usize) -> Vec<Vec<f32>> {
        let channels = if self.studio.app.settings().audio.headphones == Headphones::Outputs { 4 } else { 2 };
        let mut heard = vec![Vec::new(); channels];
        for _ in 0..frames / 800 {
            let block = self.studio.with_headphones(800);
            heard.iter_mut().enumerate().for_each(|(n, all)| all.extend(block.iter().skip(n).step_by(channels)));
            self.studio.app.tick();
        }
        heard
    }

    fn slot(&self, n: usize) -> Cue {
        Cue::Slot { scene: self.scene, part: self.sines[n] }
    }
}

/// The pitch of a sound, or 0 for silence: from how often it goes up through nothing.
fn pitch(sound: &[f32]) -> f64 {
    let up: Vec<usize> = (1..sound.len()).filter(|n| sound[n - 1] < 0.0 && sound[*n] >= 0.0).collect();
    match sound.iter().any(|x| x.abs() > 0.01) && up.len() > 2 {
        true => ((up.len() - 1) as f64 * RATE as f64 / (up[up.len() - 1] - up[0]) as f64).round(),
        false => 0.0,
    }
}

/// C-4 and C-5.
const LOW: f64 = 262.0;
const HIGH: f64 = 523.0;

#[test]
fn a_slot_is_heard_on_outputs_3_and_4_and_the_audience_hears_the_song_go_on() {
    let mut stage = stage(Headphones::Outputs);
    stage.studio.run(Action::Launch { scene: stage.scene, part: stage.sines[0] });
    stage.hear(BEAT);
    let pitches = |heard: Vec<Vec<f32>>| heard.iter().map(|channel| pitch(channel)).collect::<Vec<_>>();
    assert_eq!(pitches(stage.hear(BEAT)), [LOW; 4], "until something is listened to, the headphones have the song");
    stage.studio.run(Action::Listen(Some(stage.slot(1))));
    // The note of the slot is on the first beat of the bar.
    stage.hear(3 * BEAT);
    assert_eq!(pitches(stage.hear(BEAT)), [LOW, LOW, HIGH, HIGH]);
    assert_eq!(stage.studio.app.status, "Sine 2 is on the headphones");
    stage.studio.run(Action::Listen(None));
    stage.hear(BEAT);
    assert_eq!(pitches(stage.hear(BEAT)), [LOW; 4]);
}

#[test]
fn on_a_split_cable_the_song_is_on_the_left_and_the_headphones_are_on_the_right() {
    let mut stage = stage(Headphones::Split);
    stage.studio.run(Action::Listen(Some(stage.slot(1))));
    stage.hear(4800);
    let heard = stage.hear(BEAT);
    assert_eq!([pitch(&heard[0]), pitch(&heard[1])], [0.0, HIGH], "the song does not play at all");
}

#[test]
fn what_is_listened_to_goes_through_its_effects_and_sounds_though_it_is_muted() {
    let mut stage = stage(Headphones::Split);
    let sine = stage.sines[1];
    // An octave up, on its way to the output.
    let pitch_shifter = stage.studio.add("noot.pitch");
    let out = stage.studio.main_out();
    let old = stage.studio.app.doc().links.iter().find(|link| link.from == sine).unwrap().id;
    stage.studio.run(Action::Select(Selected::Link(old)));
    stage.studio.run(Action::DeleteSelected);
    for (from, to) in [(sine, pitch_shifter), (pitch_shifter, out)] {
        stage.studio.run(Action::AddLink { from, to });
    }
    stage.studio.run(Action::SetParam { module: pitch_shifter, param: 0, value: 12.0, done: true });
    stage.studio.run(Action::Toggle(sine, Flag::Mute));
    stage.studio.run(Action::Listen(Some(stage.slot(1))));
    stage.hear(BEAT);
    let heard = stage.hear(BEAT);
    assert!((pitch(&heard[1]) - 2.0 * HIGH).abs() < 10.0, "{}", pitch(&heard[1]));
}

#[test]
fn a_scene_or_a_pattern_is_listened_to_and_it_stops_when_it_is_deleted() {
    let mut stage = stage(Headphones::Split);
    stage.studio.run(Action::Listen(Some(Cue::Scene(stage.scene))));
    assert_eq!(stage.studio.app.status, "2 parts are on the headphones");
    let pattern = stage.studio.app.view.pattern.unwrap();
    stage.studio.run(Action::ListenToPattern);
    assert_eq!(stage.studio.app.listening(), Some(Cue::Pattern(pattern)));
    stage.hear(4800);
    assert_eq!(pitch(&stage.hear(BEAT)[1]), HIGH);
    stage.studio.run(Action::DeletePatternAnyway(pattern));
    stage.hear(BEAT);
    assert_eq!(stage.studio.app.listening(), None);
    assert_eq!(pitch(&stage.hear(BEAT)[1]), 0.0);
}

#[test]
fn the_click_is_on_the_headphones_and_the_audience_does_not_hear_it() {
    let mut stage = stage(Headphones::Outputs);
    stage.studio.run(Action::ToggleMetronome);
    for sine in stage.sines {
        stage.studio.run(Action::Toggle(sine, Flag::Mute));
    }
    stage.hear(4800);
    stage.studio.run(Action::Play);
    let heard = stage.hear(2 * BEAT);
    assert!(peak(&heard[0]) < 1e-3 && peak(&heard[2]) > 0.1, "{} {}", peak(&heard[0]), peak(&heard[2]));
}

#[test]
fn the_count_in_of_a_recording_is_on_the_headphones_too_and_the_slot_goes_on_under_it() {
    let mut stage = stage(Headphones::Outputs);
    for sine in stage.sines {
        stage.studio.run(Action::Toggle(sine, Flag::Mute));
    }
    stage.hear(4800);
    stage.studio.run(Action::SetSongMode(false));
    stage.studio.run(Action::Record);
    let heard = stage.hear(BEAT);
    assert!(peak(&heard[0]) < 1e-3 && peak(&heard[2]) > 0.1, "{} {}", peak(&heard[0]), peak(&heard[2]));
    stage.studio.run(Action::Listen(Some(stage.slot(1))));
    stage.hear(BEAT);
    assert!(peak(&stage.hear(6 * BEAT)[2]) > 0.1, "the slot is heard while the patterns are counted in and after");
}

#[test]
fn it_works_with_the_lock_on_and_stops_with_panic_or_another_project() {
    let mut stage = stage(Headphones::Split);
    stage.studio.run(Action::ToggleLock);
    let slot = Some(stage.slot(1));
    stage.studio.run(Action::Listen(slot));
    assert_eq!(stage.studio.app.listening(), slot);
    stage.studio.run(Action::Panic);
    assert_eq!(stage.studio.app.listening(), None);
    stage.hear(BEAT);
    assert_eq!(peak(&stage.hear(BEAT)[1]), 0.0);

    stage.studio.run(Action::Listen(slot));
    stage.studio.run(Action::ToggleLock);
    let empty = Action::CreateProject { template: noot_app::EMPTY, name: String::new(), beside: false };
    stage.studio.run(Action::Discard(Box::new(empty)));
    assert_eq!(stage.studio.app.listening(), None, "the slot is not of this project");
}
