//! Sound that comes in from the sound card, and recording it.

mod common;

use common::{BEAT, Studio};
use noot_app::{Action, AudioSettings, Input, Selected};
use noot_core::TICKS_PER_BEAT;
use noot_doc::Id;

/// How late the sound card of these tests is, in frames: 10 ms.
const LATE: usize = 480;

/// What is played at frame `n` of the song: a number that says which frame it is.
fn played(n: usize) -> f32 {
    0.1 + n as f32 / 1e6
}

/// What comes in while the song plays from its start: all of it late.
fn coming_in(frames: std::ops::Range<usize>) -> Vec<f32> {
    frames.map(|n| if n < LATE { 0.0 } else { played(n - LATE) }).collect()
}

/// True if the sound is what was played from this frame on.
fn is_what_was_played(sound: &[f32], first: usize) -> bool {
    sound.iter().enumerate().all(|(n, heard)| (heard - played(first + n)).abs() < 1e-5)
}

/// Measures the delay, over a cable that is `LATE` frames long.
fn measure(studio: &mut Studio) {
    studio.run(Action::MeasureDelay);
    let mut cable = vec![0.0; LATE];
    for _ in 0..200 {
        let came_back: Vec<f32> = cable.drain(..256).collect();
        cable.extend(studio.with(&came_back));
    }
}

/// A song of four beats that makes no sound of its own, and the module for the sound card
/// input, linked to the output.
fn with_an_input() -> (Studio, Id) {
    let mut studio = Studio::new();
    let silent = studio.add("noot.synth");
    studio.run(Action::OpenPattern(silent));
    studio.run(Action::AddBlockOn { module: silent, start: 0 });
    let input = studio.add_wired("noot.in");
    measure(&mut studio);
    studio.run(Action::SetSongMode(true));
    studio.settle();
    (studio, input)
}

/// Where each block of the recorded modules is, in beats, and whether its module is muted.
fn takes(studio: &Studio) -> Vec<(String, f64, f64, bool)> {
    let doc = studio.app.doc();
    let players = doc.modules.iter().filter(|m| m.kind == "noot.file");
    let beats = |ticks: i64| (ticks as f64 / TICKS_PER_BEAT as f64 * 100.0).round() / 100.0;
    players
        .map(|m| {
            let lane = doc.lanes.iter().find(|lane| lane.module == m.id).unwrap();
            let block = lane.blocks[0];
            (m.name.clone(), beats(block.start), beats(block.length), m.mute)
        })
        .collect()
}

#[test]
fn adding_the_module_for_it_turns_the_sound_card_input_on_and_chooses_it_to_be_recorded() {
    let mut studio = Studio::new();
    assert_eq!(studio.app.settings().audio.input, Input::Off);
    let input = studio.add("noot.in");
    assert_eq!(studio.app.settings().audio.input, Input::System);
    assert_eq!(studio.app.records(), Some(input));
}

#[test]
fn the_delay_of_the_sound_card_is_measured_with_a_click_and_remembered() {
    let (studio, _) = with_an_input();
    assert_eq!(studio.app.settings().audio.round_trip, Some(10.0));
    assert!(
        studio.app.status.starts_with("A sound comes back in 10.0 ms after it was played"),
        "{}",
        studio.app.status
    );

    // It is of these settings and no others. Until it is measured again it is worked out.
    let mut later = Studio::in_folder(studio.folder.clone());
    let settings = later.app.settings().audio.clone();
    assert_eq!(settings.round_trip, Some(10.0));
    later.run(Action::SetAudio(AudioSettings { frames: 512, ..settings }));
    assert_eq!(later.app.settings().audio.round_trip, None);
    assert_eq!(later.app.settings().audio.round_trip_ms(), 128.0 / 3.0, "four blocks");
}

#[test]
fn with_no_click_to_be_heard_the_delay_is_not_changed_and_the_user_is_told_what_to_do() {
    let (mut studio, _) = with_an_input();
    studio.run(Action::MeasureDelay);
    studio.with(&vec![0.001; 50_000]);
    assert!(studio.app.status.starts_with("The click was not heard"));
    assert_eq!(studio.app.settings().audio.round_trip, Some(10.0));
}

#[test]
fn what_is_recorded_with_the_song_plays_back_at_the_moment_it_was_played() {
    let (mut studio, input) = with_an_input();
    studio.run(Action::SetModuleVolume { id: input, volume: -6.0, done: true });
    studio.settle();
    studio.run(Action::Record);
    studio.run(Action::Play);
    assert!(studio.app.recording_sound());
    studio.with(&coming_in(0..2 * BEAT));
    studio.run(Action::Stop);
    // What was played just before the stop is still on its way in.
    studio.with(&coming_in(2 * BEAT..2 * BEAT + 2048));
    studio.run(Action::Record);
    studio.app.wait();

    assert_eq!(studio.app.status, "Sound card in was recorded into the song");
    assert_eq!(takes(&studio), [("Sound card in recorded".into(), 0.0, 2.0, false)]);
    studio.settle();
    studio.run(Action::Play);
    // It is recorded as loud as it was heard: 6 dB down, as the input was.
    let sound: Vec<f32> = studio.sound(2 * BEAT).iter().map(|x| x * 10f32.powf(6.0 / 20.0)).collect();
    assert!(is_what_was_played(&sound[1000..2 * BEAT - 1000], 1000), "{:?}", &sound[1000..1004]);

    studio.run(Action::Undo);
    assert!(takes(&studio).is_empty(), "all of it is one step");
}

#[test]
fn each_time_round_the_loop_is_a_take_and_the_last_whole_one_is_heard() {
    let (mut studio, _) = with_an_input();
    studio.run(Action::SetLoop { region: Some((TICKS_PER_BEAT, 2 * TICKS_PER_BEAT)), done: true });
    studio.settle();
    studio.run(Action::Record);
    studio.run(Action::Play);
    // Two beats to the end of the loop, then twice round it and half of it once more.
    let frames = 4 * BEAT + BEAT / 2;
    studio.with(&coming_in(0..frames));
    studio.run(Action::Stop);
    studio.with(&coming_in(frames..frames + 2048));
    studio.app.wait();

    let take =
        |n: usize, start: f64, length: f64, muted: bool| (format!("Sound card in take {n}"), start, length, muted);
    let all = takes(&studio);
    assert_eq!(
        all,
        [take(1, 0.0, 2.0, true), take(2, 1.0, 1.0, true), take(3, 1.0, 1.0, false), take(4, 1.0, 0.5, true)]
    );
}

#[test]
fn with_punch_on_only_what_is_played_inside_the_loop_is_kept() {
    let (mut studio, _) = with_an_input();
    studio.run(Action::SetLoop { region: Some((TICKS_PER_BEAT, 2 * TICKS_PER_BEAT)), done: true });
    studio.run(Action::SetPunch(true));
    studio.settle();
    studio.run(Action::Record);
    studio.run(Action::Play);
    // The beat before the loop is there to get ready in.
    let frames = 2 * BEAT - 100;
    studio.with(&coming_in(0..frames));
    studio.run(Action::Stop);
    studio.with(&coming_in(frames..frames + 2048));
    studio.app.wait();
    assert_eq!(takes(&studio), [("Sound card in recorded".into(), 1.0, 1.0, false)]);

    studio.run(Action::Record);
    studio.run(Action::SetSongCursor(TICKS_PER_BEAT));
    studio.settle();
    studio.run(Action::PlayFromCursor);
    let sound = studio.sound(BEAT - 1000);
    assert!(is_what_was_played(&sound[1000..], BEAT + 1000), "in its place: {:?}", &sound[1000..1004]);
}

#[test]
fn the_sound_of_any_module_can_be_recorded_and_one_from_inside_the_program_is_not_late() {
    let (mut studio, input) = with_an_input();
    studio.run(Action::RecordsSoundOf(None));
    assert_eq!(studio.app.records(), None);
    let effect = studio.add_wired("noot.width");
    studio.run(Action::RecordsSoundOf(Some(effect)));
    studio.run(Action::AddLink { from: input, to: effect });
    studio.settle();
    studio.run(Action::Record);
    studio.run(Action::Play);
    studio.with(&coming_in(0..BEAT));
    studio.run(Action::Stop);
    studio.with(&coming_in(BEAT..BEAT + 2048));
    studio.app.wait();
    assert_eq!(takes(&studio), [("Stereo width recorded".into(), 0.0, 1.0, false)]);
}

#[test]
fn what_is_heard_is_recorded_to_a_file_beside_the_project() {
    let mut studio = Studio::new();
    studio.run(Action::SaveAs(studio.folder.join("Evening.noot")));
    studio.app.wait();
    studio.add_wired("noot.in");
    studio.settle();
    studio.run(Action::RecordToFile);
    assert!(studio.app.recording_to_file());
    let heard = studio.with(&vec![0.25; 5000]);
    studio.run(Action::RecordToFile);
    studio.with(&vec![0.0; 2048]);
    studio.app.wait();

    let file = studio.folder.join("Evening.recordings/Untitled 1.wav");
    assert!(studio.app.status.ends_with(&file.display().to_string()), "{}", studio.app.status);
    let sound: Vec<f32> = hound::WavReader::open(file).unwrap().samples::<f32>().map(Result::unwrap).collect();
    let left: Vec<f32> = sound.chunks(2).map(|frame| frame[0]).collect();
    assert!(left.len() >= 5000 && left[..5000] == heard[..5000], "every frame that went to the sound card");
}

#[cfg(unix)]
#[test]
fn a_recording_whose_file_cannot_be_written_ends_and_says_so() {
    let mut studio = Studio::new();
    studio.run(Action::SaveAs(studio.folder.join("Evening.noot")));
    studio.app.wait();
    studio.add_wired("noot.in");
    studio.settle();
    // The name that the recording will get leads to a folder that is not there.
    let folder = studio.folder.join("Evening.recordings");
    std::fs::create_dir_all(&folder).unwrap();
    std::os::unix::fs::symlink(studio.folder.join("gone/away.wav"), folder.join("Untitled 1.wav")).unwrap();

    studio.run(Action::RecordToFile);
    // The thread that writes the file finds this out, and the program hears of it at its
    // next tick. How soon that is depends on the computer, so sound goes in until then.
    let started = std::time::Instant::now();
    while studio.app.recording_sound() && started.elapsed().as_secs() < 5 {
        studio.with(&vec![0.25; 1024]);
    }
    assert!(studio.app.status.starts_with("The recording was not written: "), "{}", studio.app.status);
    assert!(!studio.app.recording_sound(), "and the next recording can start");
}

#[test]
fn a_sound_is_recorded_straight_into_the_slot_of_a_sampler_without_the_silence_before_it() {
    let (mut studio, _) = with_an_input();
    let sampler = studio.add("noot.sampler");
    studio.run(Action::RecordToSlot { module: sampler, slot: 0 });
    assert!(studio.app.recording_to_slot(sampler, 0));
    studio.with(&[vec![0.0; 20_000], vec![0.5; 4800]].concat());
    studio.run(Action::RecordToSlot { module: sampler, slot: 0 });
    studio.with(&vec![0.0; 2048]);
    studio.app.wait();

    let slot = studio.app.doc().module(sampler).unwrap().samples[0].clone().unwrap();
    assert_eq!(slot.name, "Sound card in 1.wav");
    let sound = studio.app.sample(sampler, 0).unwrap();
    let left = &sound.data[..sound.frames()];
    let first = left.iter().position(|x| *x > 0.1).unwrap();
    assert_eq!(first, 240, "5 ms of what was before it is kept");
    assert_eq!(left.iter().filter(|x| **x > 0.1).count(), 4800);
}

#[test]
fn a_recording_into_a_slot_in_which_no_sound_came_in_leaves_the_slot_as_it_was() {
    let (mut studio, _) = with_an_input();
    let sampler = studio.add("noot.sampler");
    studio.run(Action::RecordToSlot { module: sampler, slot: 0 });
    studio.with(&vec![0.0; 20_000]);
    studio.run(Action::RecordToSlot { module: sampler, slot: 0 });
    studio.with(&vec![0.0; 2048]);
    studio.app.wait();
    assert_eq!(studio.app.status, "Nothing was recorded: no sound came in");
    assert_eq!(studio.app.doc().module(sampler).unwrap().samples[0], None);
}

#[test]
fn a_recording_into_the_slot_of_a_module_that_is_then_taken_out_ends_and_keeps_its_file() {
    let (mut studio, _) = with_an_input();
    let sampler = studio.add("noot.sampler");
    studio.run(Action::RecordToSlot { module: sampler, slot: 0 });
    studio.with(&vec![0.5; 20_000]);
    assert!(studio.app.recording_sound());
    // The button that would end it goes with the module.
    studio.run(Action::Select(Selected::Module(sampler)));
    studio.run(Action::DeleteSelected);
    studio.with(&vec![0.5; 2048]);
    studio.app.wait();
    assert!(!studio.app.recording_sound(), "nothing could end it any more: it has ended");
    assert!(studio.app.status.starts_with("Recorded 0."), "{}", studio.app.status);

    // Another recording can be made.
    studio.run(Action::RecordToFile);
    assert!(studio.app.recording_sound(), "{}", studio.app.status);
}

#[test]
fn with_nothing_to_record_the_user_is_told_what_to_add() {
    let mut studio = Studio::new();
    let sampler = studio.add("noot.sampler");
    studio.run(Action::RecordToSlot { module: sampler, slot: 0 });
    assert!(studio.app.status.starts_with("There is nothing to record: add a Sound card in module"));
    assert!(!studio.app.recording_sound());
}
