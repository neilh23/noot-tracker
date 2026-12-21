//! The looper in a project: its buttons, the takes it keeps as samples, and the tempo that the
//! first loop sets.

mod common;

use common::{BEAT, Studio, peak};
use noot_app::{Action, CLIP_PLAYER, LoopNow, TEMPLATES};
use noot_doc::Id;
use noot_module_api::looper::{CLEAR, EMPTY, OVERDUB, PLAY, PLAYING, RECORD, RECORDING, STOPPED, UNDO};

const BAR: usize = 4 * BEAT;

/// What is played at frame `n`: a number that says which frame it is.
fn played(n: usize) -> f32 {
    0.1 + n as f32 / 1e7
}

/// A looper that hears the sound card and is linked to the output by its first slot, and what
/// has been played into it so far.
struct Stage {
    studio: Studio,
    looper: Id,
    frame: usize,
}

impl Stage {
    fn new() -> Self {
        let mut studio = Studio::new();
        // The sound card of these tests is not late.
        let input = studio.add("noot.in");
        let audio = studio.app.settings().audio.clone();
        studio.run(Action::SetAudio(noot_app::AudioSettings { round_trip: Some(0.0), ..audio }));
        let looper = studio.add_wired("noot.looper");
        studio.run(Action::AddLink { from: input, to: looper });
        studio.settle();
        Self { studio, looper, frame: 0 }
    }

    /// Plays on for this many frames, and gives what is heard.
    fn play(&mut self, frames: usize) -> Vec<f32> {
        let sound: Vec<f32> = (self.frame..self.frame + frames).map(played).collect();
        self.frame += frames;
        self.studio.with(&sound)
    }

    /// Plays on until what was recorded is in the project.
    fn keep(&mut self) {
        self.play(8192);
        self.studio.app.wait();
        self.studio.app.tick();
    }

    fn press(&mut self, slot: usize, button: i32) {
        self.studio.run(Action::PressLoop { module: self.looper, slot, button });
    }

    fn now(&self) -> LoopNow {
        self.studio.app.loop_now(self.looper, 0).unwrap()
    }

    /// The takes of the first slot, the newest first, and which of them is in the slot.
    fn takes(&self) -> (Vec<u32>, Option<String>) {
        let sample = self.studio.app.doc().module(self.looper).unwrap().samples[0].clone();
        let takes = self.studio.app.takes(self.looper, 0);
        (takes.iter().map(|take| take.number).collect(), sample.map(|sample| sample.name))
    }

    fn undo_label(&self) -> String {
        self.studio.app.undo_label().unwrap_or_default().into()
    }
}

/// The song plays from its start, and a loop of its first bar is in the first slot.
fn with_a_loop() -> Stage {
    let mut stage = Stage::new();
    stage.studio.run(Action::Play);
    stage.press(0, RECORD);
    stage.play(BAR - 1000);
    assert_eq!(stage.now().does, RECORDING);
    stage.press(0, PLAY);
    stage.play(2000);
    stage.keep();
    stage
}

#[test]
fn a_loop_is_kept_in_the_project_as_a_sample() {
    let stage = with_a_loop();
    assert_eq!((stage.now().does, stage.now().beats), (PLAYING, 4.0));
    assert_eq!(stage.takes(), (vec![1], Some("Looper 1 take 1".into())));
    assert_eq!(stage.undo_label(), "Record Looper 1 take 1");
    let sound = stage.studio.app.sample(stage.looper, 0).unwrap();
    assert_eq!((sound.frames(), sound.channels), (BAR, 1), "both sides are the same, so it is kept once");
    assert_eq!(stage.studio.app.doc().tempo, 120.0);
}

#[test]
fn a_loop_goes_on_to_play_while_it_is_put_in_its_slot() {
    let mut stage = with_a_loop();
    let from = stage.frame;
    let heard = stage.play(BAR);
    for (i, heard) in heard.iter().enumerate().take(80_000).skip(100) {
        // The first bar again.
        let was = played((from + i) % BAR);
        assert!((heard - was).abs() < 1e-5, "frame {i}: {heard} and not {was}");
    }
}

#[test]
fn each_layer_is_another_take_and_undo_goes_back_to_the_one_before() {
    let mut stage = with_a_loop();
    stage.press(0, OVERDUB);
    stage.play(BAR);
    stage.press(0, OVERDUB);
    stage.play(BAR);
    stage.keep();
    assert_eq!(stage.takes(), (vec![2, 1], Some("Looper 1 take 2".into())));
    // The button takes the layer away. That loop is there already.
    stage.press(0, UNDO);
    stage.play(5000);
    stage.keep();
    assert_eq!(stage.takes(), (vec![2, 1], Some("Looper 1 take 1".into())));
    assert_eq!(stage.undo_label(), "Go back to Looper 1 take 1");

    // And any of them can be put back.
    stage.studio.run(Action::UseTake { module: stage.looper, slot: 0, number: 2 });
    stage.play(5000);
    assert_eq!(stage.takes().1, Some("Looper 1 take 2".into()));
    assert_eq!(stage.now().does, PLAYING, "it plays on with the other take");
}

#[test]
fn a_loop_that_is_cleared_while_the_program_takes_it_in_leaves_no_take_behind() {
    let mut stage = Stage::new();
    stage.studio.run(Action::Play);
    stage.press(0, RECORD);
    stage.play(BAR - 1000);
    stage.press(0, PLAY);
    // The loop closes at the bar. The program asks for it and has the first parts of it:
    // a loop of a bar is handed over in 24 parts, one in each 64 frames.
    stage.play(1000 + 64);
    stage.play(64);
    stage.play(64);
    stage.press(0, CLEAR);
    stage.play(1000);
    stage.keep();
    assert_eq!(stage.now().does, EMPTY);
    assert_eq!(stage.takes(), (vec![], None), "half a loop and silence is not kept as a take");

    // The looper is asked again from then on: the next loop is kept.
    stage.press(0, RECORD);
    stage.play(BAR);
    stage.press(0, PLAY);
    stage.play(BAR);
    stage.keep();
    assert_eq!(stage.takes().0, [1]);
}

#[test]
fn a_slot_that_is_cleared_has_no_sample_and_its_takes_are_kept() {
    let mut stage = with_a_loop();
    stage.press(0, CLEAR);
    stage.play(1000);
    stage.keep();
    assert_eq!(stage.now().does, EMPTY);
    assert_eq!(stage.takes(), (vec![1], None));
    // Undo in the project puts the sample back, and the looper takes it up.
    stage.studio.run(Action::Undo);
    stage.play(1000);
    assert_eq!((stage.now().does, stage.now().beats), (STOPPED, 4.0));
}

#[test]
fn the_first_loop_sets_the_tempo_of_the_project() {
    let mut stage = Stage::new();
    stage.press(0, RECORD);
    // 2.2 seconds.
    let long = 105_600;
    stage.play(long);
    stage.press(0, PLAY);
    stage.play(5000);
    stage.keep();
    let tempo = stage.studio.app.doc().tempo;
    assert!((tempo - 240.0 / 2.2).abs() < 0.2, "{tempo}");
    assert!(stage.studio.app.status.starts_with("The first loop sets the tempo"), "{}", stage.studio.app.status);
    // The loop and the tempo are one step.
    assert_eq!(stage.undo_label(), "Record Looper 1 take 1");

    // The next one keeps to it.
    stage.press(1, RECORD);
    stage.play(2 * long);
    stage.press(1, PLAY);
    stage.play(long);
    stage.keep();
    assert_eq!(stage.studio.app.doc().tempo, tempo);
    assert!(stage.studio.app.doc().module(stage.looper).unwrap().samples[1].is_some());
}

#[test]
fn a_project_that_is_opened_again_plays_its_loops() {
    let mut stage = with_a_loop();
    let path = stage.studio.folder.join("loops.noot");
    stage.studio.run(Action::SaveAs(path.clone()));
    stage.studio.app.wait();
    let mut later = Studio::in_folder(stage.studio.folder.clone());
    later.run(Action::Open(path));
    later.app.wait();
    later.settle();
    later.run(Action::PressLoop { module: stage.looper, slot: 0, button: PLAY });
    let heard = later.sound(BAR);
    assert!((100..BAR - 5000).all(|i| (heard[i] - played(i)).abs() < 1e-5), "{:?}", &heard[100..104]);
    assert_eq!(later.app.takes(stage.looper, 0).len(), 1);
}

#[test]
fn loops_are_recorded_with_the_lock_on() {
    let mut stage = Stage::new();
    stage.studio.run(Action::ToggleLock);
    stage.studio.run(Action::Play);
    stage.press(0, RECORD);
    stage.play(BAR - 1000);
    stage.press(0, PLAY);
    stage.play(2000);
    stage.keep();
    assert_eq!(stage.takes().0, [1]);
}

#[test]
fn a_loop_can_be_put_in_a_sample_player_of_its_own() {
    let mut stage = with_a_loop();
    stage.studio.run(Action::TakeToPlayer { module: stage.looper, slot: 0, clips: false });
    let doc = stage.studio.app.doc();
    let player = doc.modules.iter().find(|m| m.kind == "noot.sampler").unwrap();
    assert_eq!(
        (player.name.as_str(), &player.samples[0]),
        ("Looper 1 take 1", &doc.module(stage.looper).unwrap().samples[0])
    );
    assert!(doc.links.iter().any(|link| link.from == player.id), "it is linked to the output");

    // In a clip player it knows how many beats it lasts.
    let loop_lasts = stage.studio.app.loop_now(stage.looper, 0).unwrap().beats as f64;
    stage.studio.run(Action::TakeToPlayer { module: stage.looper, slot: 0, clips: true });
    let player = stage.studio.app.doc().modules.iter().find(|m| m.kind == CLIP_PLAYER).unwrap();
    let clip = stage.studio.app.clip(player.id, 0).unwrap();
    assert_eq!((clip.beats, clip.set), (loop_lasts, true));
    stage.studio.run(Action::TakeToPlayer { module: stage.looper, slot: 3, clips: false });
    assert_eq!(stage.studio.app.status, "There is no loop in this slot yet");
}

#[test]
fn another_project_starts_with_an_empty_looper() {
    // The modules of two projects from one template have the same numbers.
    let mut studio = Studio::new();
    let template = TEMPLATES.iter().position(|template| template.name == "Loop station").unwrap();
    let station = Action::CreateProject { template, name: String::new(), beside: false };
    studio.run(station.clone());
    studio.settle();
    let looper = |studio: &Studio| studio.app.doc().modules.iter().find(|m| m.kind == "noot.looper").unwrap().id;
    let module = looper(&studio);
    studio.run(Action::PressLoop { module, slot: 0, button: RECORD });
    studio.with(&vec![0.5; 48_000]);
    studio.run(Action::PressLoop { module, slot: 0, button: PLAY });
    assert!(peak(&studio.with(&vec![0.0; 24_000])) > 0.3, "the loop is heard");
    studio.run(Action::PressLoop { module, slot: 1, button: RECORD });
    studio.with(&vec![0.5; 5 * BAR / 4]);
    assert_eq!(studio.app.loop_now(module, 1).unwrap().does, RECORDING);

    studio.run(Action::Discard(Box::new(station)));
    assert_eq!(looper(&studio), module);
    // The project before fades out in the first block.
    assert_eq!(peak(&studio.with(&vec![0.0; 48_000])[1024..]), 0.0, "the loop of the project before is not heard");
    for slot in 0..2 {
        assert_eq!(studio.app.loop_now(module, slot).unwrap().does, EMPTY, "slot {slot}");
    }
    studio.app.wait();
    studio.app.tick();
    assert!(studio.app.takes(module, 0).is_empty(), "and it is not put in this one");
}
