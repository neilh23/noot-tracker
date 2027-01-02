//! The sample editor: selecting, the edits, loop points, and undo through the versions of a sample.

mod common;

use common::*;
use noot_app::{
    Action, Audition, LaneSwitch, Pick, Place, Purpose, SEND_KINDS, SampleEdit, SendTo, Sending, Sent, SnapTo, StemWay,
    Tab,
};
use noot_doc::Id;
use std::f32::consts::TAU;

/// Writes a 48 kHz wav file into the session's folder. `channels` holds the wave of each side.
fn wav_file(studio: &Studio, name: &str, bits: u16, channels: &[&[f32]]) -> std::path::PathBuf {
    let path = studio.folder.join(name);
    let sample_format = if bits == 32 { hound::SampleFormat::Float } else { hound::SampleFormat::Int };
    let spec =
        hound::WavSpec { channels: channels.len() as u16, sample_rate: 48_000, bits_per_sample: bits, sample_format };
    let mut wav = hound::WavWriter::create(&path, spec).unwrap();
    for frame in 0..channels[0].len() {
        for side in channels {
            match bits {
                32 => wav.write_sample(side[frame]).unwrap(),
                _ => wav.write_sample((side[frame] * 32768.0) as i16).unwrap(),
            }
        }
    }
    wav.finalize().unwrap();
    path
}

/// A sample player with a sample of these channels in its first slot, open in the sample
/// editor. Snapping to zero crossings is off, so that a test can say exactly which frames
/// it means.
fn editing_channels(channels: &[&[f32]]) -> (Studio, Id) {
    let mut studio = Studio::new();
    let player = studio.add_wired("noot.sampler");
    let path = wav_file(&studio, "take.wav", 32, channels);
    studio.run(Action::LoadSample { module: player, slot: 0, path });
    studio.app.wait();
    studio.run(Action::EditSample { module: player, slot: 0 });
    studio.run(Action::SetSampleSnap(SnapTo::Off));
    (studio, player)
}

/// The same, with one channel.
fn editing(wave: &[f32]) -> (Studio, Id) {
    editing_channels(&[wave])
}

/// 0.000, 0.001, 0.002 and so on: each frame says which frame it was.
fn ramp(frames: usize) -> Vec<f32> {
    (0..frames).map(|i| i as f32 / 1000.0).collect()
}

fn sine(hz: f32, frames: usize) -> Vec<f32> {
    (0..frames).map(|i| 0.5 * (TAU * hz * i as f32 / 48_000.0).sin()).collect()
}

/// The sound of the sample in the editor.
fn wave(studio: &Studio) -> Vec<f32> {
    studio.app.sample_in_editor().unwrap().1.data.clone()
}

fn select(studio: &mut Studio, from: usize, to: usize) {
    studio.run(Action::SelectInSample { from, to });
}

#[test]
fn a_selection_is_kept_inside_a_shorter_sound_that_is_loaded_into_the_slot_meanwhile() {
    let (mut studio, player) = editing(&ramp(1000));
    select(&mut studio, 600, 900);
    // The file is read by another thread: the sound is in the slot some time after the action.
    let path = wav_file(&studio, "short.wav", 32, &[&ramp(200)]);
    studio.run(Action::LoadSample { module: player, slot: 0, path });
    studio.app.wait();
    assert_eq!(selection(&studio), (200, 200), "nothing of the new sound is selected");
    edit(&mut studio, SampleEdit::FadeIn);
    assert_eq!(wave(&studio).len(), 200);
}

fn selection(studio: &Studio) -> (usize, usize) {
    studio.app.view.sample.as_ref().unwrap().selection
}

fn edit(studio: &mut Studio, edit: SampleEdit) {
    studio.run(Action::Sample(edit));
}

fn loop_points(studio: &Studio) -> Option<(u32, u32)> {
    studio.app.sample_in_editor().unwrap().0.loop_points
}

#[test]
fn the_sample_editor_opens_on_the_sample_of_a_slot_with_all_of_it_in_view() {
    let (mut studio, player) = editing(&ramp(100));
    assert_eq!(studio.app.view.tab, Tab::Sample, "the editor is the tab \"Sample\"");
    let view = studio.app.view.sample.clone().unwrap();
    assert_eq!((view.place, view.selection, view.shown), (Place::Slot { module: player, slot: 0 }, (0, 0), (0, 100)));
    let (slot, sound) = studio.app.sample_in_editor().unwrap();
    assert_eq!((slot.name.as_str(), sound.frames(), sound.rate, sound.bits), ("take.wav", 100, 48_000.0, 32));

    studio.run(Action::EditSample { module: player, slot: 1 });
    assert_eq!(studio.app.status, "There is no sample in that slot to edit");
    assert_eq!(studio.app.view.sample, Some(view), "the editor goes on with the sample that it shows");
}

#[test]
fn trim_keeps_the_selection_and_undo_brings_the_rest_back() {
    let (mut studio, _) = editing(&ramp(100));
    select(&mut studio, 10, 20);
    edit(&mut studio, SampleEdit::Trim);
    assert_eq!(wave(&studio), ramp(100)[10..20]);
    assert_eq!(selection(&studio), (0, 10), "what is left is what was selected");
    assert_eq!(studio.app.view.sample.as_ref().unwrap().shown, (0, 10), "and all of it is in view");
    assert_eq!(studio.app.undo_label(), Some("Trim sample"));

    studio.keys(&["Ctrl+Z"]);
    assert_eq!(wave(&studio), ramp(100), "the version before is still there");
    studio.keys(&["Ctrl+Shift+Z"]);
    assert_eq!(wave(&studio), ramp(100)[10..20]);
}

#[test]
fn cut_takes_the_selection_out_and_paste_puts_it_back_somewhere_else() {
    let (mut studio, _) = editing(&ramp(30));
    select(&mut studio, 10, 20);
    studio.keys(&["Ctrl+X"]);
    assert_eq!(wave(&studio), [&ramp(30)[..10], &ramp(30)[20..]].concat());
    assert_eq!(selection(&studio), (10, 10), "nothing is selected, and a paste would go where the cut was");

    select(&mut studio, 0, 0);
    studio.keys(&["Ctrl+V"]);
    assert_eq!(wave(&studio), [&ramp(30)[10..20], &ramp(30)[..10], &ramp(30)[20..]].concat());
    assert_eq!(selection(&studio), (0, 10), "what was pasted is selected");
}

#[test]
fn a_paste_takes_the_place_of_what_is_selected() {
    let (mut studio, _) = editing(&ramp(30));
    select(&mut studio, 0, 5);
    studio.keys(&["Ctrl+C"]);
    assert_eq!(wave(&studio), ramp(30), "a copy changes nothing");
    select(&mut studio, 10, 30);
    studio.keys(&["Ctrl+V"]);
    assert_eq!(wave(&studio), [&ramp(30)[..10], &ramp(30)[..5]].concat());
}

#[test]
fn a_paste_over_all_of_the_sample_leaves_what_was_pasted() {
    let (mut studio, _) = editing(&ramp(30));
    select(&mut studio, 0, 5);
    studio.keys(&["Ctrl+C"]);
    select(&mut studio, 0, 30);
    studio.keys(&["Ctrl+V"]);
    assert_eq!(wave(&studio), ramp(30)[..5]);
    assert_eq!(selection(&studio), (0, 5), "what was pasted is selected");
}

#[test]
fn delete_takes_the_selection_out_without_keeping_it() {
    let (mut studio, _) = editing(&ramp(30));
    select(&mut studio, 10, 30);
    studio.keys(&["Delete", "Ctrl+V"]);
    assert_eq!(wave(&studio), ramp(30)[..10]);
    assert_eq!(studio.app.status, "There is nothing to paste: nothing was copied from a sample");
}

#[test]
fn trim_cut_copy_and_delete_ask_for_a_selection_and_all_of_a_sample_cannot_be_taken_away() {
    let (mut studio, _) = editing(&ramp(30));
    for needs_one in [SampleEdit::Trim, SampleEdit::Cut, SampleEdit::Copy, SampleEdit::Delete] {
        studio.app.status.clear();
        edit(&mut studio, needs_one);
        assert_eq!(studio.app.status, "Select a part of the sample first", "{needs_one:?}");
    }
    studio.keys(&["Ctrl+A"]);
    assert_eq!(selection(&studio), (0, 30));
    studio.keys(&["Delete"]);
    assert_eq!(studio.app.status, "That leaves nothing of the sample");
    assert_eq!(wave(&studio), ramp(30));
}

#[test]
fn a_fade_runs_over_the_selection_or_over_all_of_the_sample_when_nothing_is_selected() {
    let (mut studio, _) = editing(&[1.0; 8]);
    select(&mut studio, 0, 4);
    edit(&mut studio, SampleEdit::FadeIn);
    assert_eq!(wave(&studio), [0.0, 0.25, 0.5, 0.75, 1.0, 1.0, 1.0, 1.0]);
    assert_eq!(studio.app.undo_label(), Some("Fade sample in"));

    studio.keys(&["Ctrl+Z"]);
    select(&mut studio, 0, 0);
    edit(&mut studio, SampleEdit::FadeOut);
    assert_eq!(wave(&studio), [0.875, 0.75, 0.625, 0.5, 0.375, 0.25, 0.125, 0.0], "down to nothing on the last frame");
}

#[test]
fn a_fade_with_a_length_takes_only_that_much_of_the_start_or_of_the_end() {
    // A tenth of a second at full level. A fade of 1 ms is 48 frames long.
    let (mut studio, _) = editing(&[1.0; 4800]);
    assert_eq!(studio.app.view.sample.as_ref().unwrap().fade, 0.0, "to start with, all of what is faded");
    studio.run(Action::SetSampleFade(1.0));
    edit(&mut studio, SampleEdit::FadeIn);
    edit(&mut studio, SampleEdit::FadeOut);
    let faded = wave(&studio);
    assert_eq!((faded[0], faded[24], faded[48]), (0.0, 0.5, 1.0), "up over the first 48 frames");
    assert!(faded[48..4752].iter().all(|value| *value == 1.0), "the middle is as it was");
    assert_eq!((faded[4752 + 23], faded[4799]), (0.5, 0.0), "and down over the last 48");

    // A fade is never longer than what it fades.
    studio.keys(&["Ctrl+Z", "Ctrl+Z"]);
    select(&mut studio, 100, 104);
    edit(&mut studio, SampleEdit::FadeIn);
    assert_eq!(wave(&studio)[100..105], [0.0, 0.25, 0.5, 0.75, 1.0]);
}

// ---- Slices worked on one by one

/// A sample of 16 frames at full level in four slices of four frames. The second and the
/// fourth slice are selected.
fn two_slices_of_four_selected(wave: &[f32]) -> Studio {
    let (mut studio, _) = editing(wave);
    studio.run(Action::SliceEvenly(4));
    studio.run(Action::SelectSlice { slice: 1, how: Pick::Only });
    studio.run(Action::SelectSlice { slice: 3, how: Pick::Toggle });
    studio
}

#[test]
fn each_selected_slice_gets_a_fade_of_its_own() {
    let mut studio = two_slices_of_four_selected(&[1.0; 16]);
    edit(&mut studio, SampleEdit::FadeIn);
    let up = [0.0, 0.25, 0.5, 0.75];
    assert_eq!(wave(&studio), [[1.0; 4], up, [1.0; 4], up].concat());

    studio.keys(&["Ctrl+Z"]);
    edit(&mut studio, SampleEdit::FadeOut);
    let down = [0.75, 0.5, 0.25, 0.0];
    assert_eq!(wave(&studio), [[1.0; 4], down, [1.0; 4], down].concat());
    assert_eq!(studio.app.sample_in_editor().unwrap().0.slices, [4, 8, 12], "the markers stay where they are");
    assert_eq!(studio.app.view.sample.as_ref().unwrap().slices, [1, 3], "and the slices stay selected");
}

#[test]
fn each_selected_slice_is_turned_round_in_its_own_place() {
    let mut studio = two_slices_of_four_selected(&ramp(16));
    edit(&mut studio, SampleEdit::Reverse);
    let frames = [0, 1, 2, 3, 7, 6, 5, 4, 8, 9, 10, 11, 15, 14, 13, 12];
    assert_eq!(wave(&studio), frames.map(|frame| frame as f32 / 1000.0));
}

#[test]
fn each_selected_slice_is_normalised_by_itself_and_a_silent_one_is_left_alone() {
    let swing = [0.5, -0.5, 0.5, -0.5];
    let quiet = [swing, [0.25, -0.125, -0.25, 0.125], swing, [0.0; 4]].concat();
    let mut studio = two_slices_of_four_selected(&quiet);
    edit(&mut studio, SampleEdit::Normalise);
    let loud = [0.966, -0.483, -0.966, 0.483];
    assert_eq!(wave(&studio), [swing, loud, swing, [0.0; 4]].concat());
}

#[test]
fn each_selected_slice_is_made_silent_and_the_others_stay() {
    let mut studio = two_slices_of_four_selected(&ramp(16));
    edit(&mut studio, SampleEdit::Silence);
    let frames = [0, 1, 2, 3, 0, 0, 0, 0, 8, 9, 10, 11, 0, 0, 0, 0];
    assert_eq!(wave(&studio), frames.map(|frame| frame as f32 / 1000.0));
}

#[test]
fn gain_changes_the_selected_slices_and_no_others() {
    let mut studio = two_slices_of_four_selected(&[0.5; 16]);
    edit(&mut studio, SampleEdit::Gain(-20.0));
    let changed = wave(&studio);
    assert!(changed[4..8].iter().chain(&changed[12..]).all(|value| (value - 0.05).abs() < 1e-6));
    assert!(changed[..4].iter().chain(&changed[8..12]).all(|value| *value == 0.5));
}

#[test]
fn a_stretch_of_the_wave_that_is_selected_is_edited_whatever_slices_there_are() {
    let (mut studio, _) = editing(&[1.0; 16]);
    studio.run(Action::SliceEvenly(4));
    select(&mut studio, 2, 6);
    edit(&mut studio, SampleEdit::FadeIn);
    assert_eq!(wave(&studio)[..8], [1.0, 1.0, 0.0, 0.25, 0.5, 0.75, 1.0, 1.0]);
}

// ---- Reset

#[test]
fn the_sound_as_it_was_loaded_stays_when_the_history_is_dropped_and_goes_into_a_copy() {
    let (mut studio, player) = editing(&ramp(100));
    edit(&mut studio, SampleEdit::Reverse);
    studio.run(Action::TakeSnapshot("Reversed".into()));
    let snapshot = studio.app.snapshots()[0].id;
    studio.run(Action::DropHistory { before: snapshot, sure: true });
    studio.app.wait();
    let copy = studio.folder.join("Copy.noot");
    studio.run(Action::SaveCopy(copy.clone()));
    studio.app.wait();

    let mut other = Studio::in_folder(studio.folder.clone());
    other.run(Action::Open(copy));
    other.app.wait();
    other.run(Action::EditSample { module: player, slot: 0 });
    for studio in [&mut studio, &mut other] {
        assert_ne!(wave(studio), ramp(100));
        studio.run(Action::ResetSample);
        assert_eq!(wave(studio), ramp(100));
    }
}

#[test]
fn reset_puts_the_sound_back_as_it_was_loaded_and_keeps_the_markers_and_the_loop() {
    let (mut studio, player) = editing(&ramp(100));
    let loaded = studio.app.doc().module(player).unwrap().samples[0].clone().unwrap();
    studio.run(Action::SliceEvenly(4));
    select(&mut studio, 10, 60);
    studio.run(Action::SetSampleLoop(true));
    edit(&mut studio, SampleEdit::Reverse);
    edit(&mut studio, SampleEdit::Gain(-6.0));
    assert_ne!(wave(&studio), ramp(100));

    studio.run(Action::ResetSample);
    let now = studio.app.sample_in_editor().unwrap().0.clone();
    assert_eq!((wave(&studio), now.hash.as_str()), (ramp(100), loaded.hash.as_str()));
    assert_eq!((now.slices, now.loop_points), (vec![25, 50, 75], Some((10, 60))));
    assert_eq!(studio.app.undo_label(), Some("Reset sample"));

    studio.run(Action::ResetSample);
    assert_eq!(studio.app.status, "The sample is as it was loaded");
    // One undo brings the edited sound back.
    studio.keys(&["Ctrl+Z"]);
    assert_eq!(wave(&studio)[10], ramp(100)[59] * 10f32.powf(-6.0 / 20.0));
}

#[test]
fn a_sample_that_was_never_edited_or_was_edited_back_has_nothing_to_reset() {
    let (mut studio, _) = editing(&ramp(100));
    studio.run(Action::ResetSample);
    assert_eq!(studio.app.status, "The sample is as it was loaded");
    assert_eq!(studio.app.undo_label(), Some("Load take.wav into Sample player"), "nothing was done");

    edit(&mut studio, SampleEdit::Reverse);
    edit(&mut studio, SampleEdit::Reverse);
    studio.app.status.clear();
    studio.run(Action::ResetSample);
    assert_eq!(studio.app.status, "The sample is as it was loaded");
}

#[test]
fn after_a_reset_of_a_sample_that_was_made_shorter_the_markers_are_at_the_frames_they_were_at() {
    let (mut studio, _) = editing(&ramp(100));
    select(&mut studio, 0, 40);
    edit(&mut studio, SampleEdit::Trim);
    studio.run(Action::SliceEvenly(4));
    studio.run(Action::ResetSample);
    assert_eq!(wave(&studio), ramp(100));
    assert_eq!(studio.app.sample_in_editor().unwrap().0.slices, [10, 20, 30]);
    assert_eq!(studio.app.view.sample.as_ref().unwrap().shown, (0, 100), "all of it is in view");
}

#[test]
fn a_sample_can_still_be_reset_after_the_project_is_saved_and_opened_again() {
    let (mut studio, _) = editing(&ramp(100));
    edit(&mut studio, SampleEdit::Gain(-6.0));
    let path = studio.folder.join("edited.noot");
    studio.run(Action::SaveAs(path.clone()));
    studio.app.wait();

    let mut studio = Studio::in_folder(studio.folder.clone());
    studio.run(Action::Open(path));
    studio.app.wait();
    let player = studio.app.doc().modules.iter().find(|m| m.kind == "noot.sampler").unwrap().id;
    studio.run(Action::EditSample { module: player, slot: 0 });
    studio.run(Action::ResetSample);
    assert_eq!(wave(&studio), ramp(100));
}

#[test]
fn reverse_turns_the_selection_round() {
    let (mut studio, _) = editing(&ramp(6));
    select(&mut studio, 1, 4);
    edit(&mut studio, SampleEdit::Reverse);
    assert_eq!(wave(&studio), [0.0, 0.003, 0.002, 0.001, 0.004, 0.005]);
}

#[test]
fn normalise_makes_the_loudest_frame_just_under_full_level() {
    let (mut studio, _) = editing(&[0.1, -0.5, 0.25, 0.15]);
    edit(&mut studio, SampleEdit::Normalise);
    let loudest = wave(&studio);
    assert!((loudest[1] + 0.966).abs() < 1e-6, "0.3 dB below full level: {}", loudest[1]);
    assert!((loudest[0] - 0.1932).abs() < 1e-6 && (loudest[2] - 0.483).abs() < 1e-6, "the rest by as much");
}

#[test]
fn normalise_takes_a_steady_offset_away() {
    // A wave that swings 0.2 each way round 0.1, and not round zero.
    let lifted: Vec<f32> = sine(1000.0, 4800).iter().map(|v| 0.1 + 0.4 * v).collect();
    let (mut studio, _) = editing(&lifted);
    edit(&mut studio, SampleEdit::Normalise);
    let centred = wave(&studio);
    let mean = centred.iter().sum::<f32>() / 4800.0;
    assert!(mean.abs() < 1e-4, "it swings round zero now: {mean}");
    let (top, bottom) =
        (centred.iter().fold(0.0, |a: f32, v| a.max(*v)), centred.iter().fold(0.0, |a: f32, v| a.min(*v)));
    assert!((top - 0.966).abs() < 1e-3 && (bottom + 0.966).abs() < 1e-3, "as far up as down: {top} {bottom}");
}

#[test]
fn silence_makes_the_selection_silent_and_keeps_its_length() {
    let (mut studio, _) = editing(&ramp(6));
    edit(&mut studio, SampleEdit::Silence);
    assert_eq!(studio.app.status, "Select the part that is to be silent first");
    select(&mut studio, 1, 4);
    edit(&mut studio, SampleEdit::Silence);
    assert_eq!(wave(&studio), [0.0, 0.0, 0.0, 0.0, 0.004, 0.005]);
    assert_eq!(studio.app.undo_label(), Some("Silence part of sample"));
    assert_eq!(selection(&studio), (1, 4), "the selection stays");
}

#[test]
fn silence_is_not_normalised() {
    let (mut studio, _) = editing(&[0.0; 10]);
    edit(&mut studio, SampleEdit::Normalise);
    assert_eq!(studio.app.status, "There is only silence there to normalise");
    assert_eq!(studio.app.undo_label(), Some("Load take.wav into Sample player"), "nothing was done");
}

#[test]
fn gain_makes_the_selection_louder_or_quieter_by_so_many_decibels() {
    let (mut studio, _) = editing(&[0.5; 4]);
    select(&mut studio, 2, 4);
    edit(&mut studio, SampleEdit::Gain(-6.0));
    let quieter = wave(&studio);
    assert_eq!(quieter[..2], [0.5, 0.5]);
    assert!((quieter[2] - 0.2506).abs() < 1e-4, "6 dB down is about half: {}", quieter[2]);
    assert_eq!(studio.app.undo_label(), Some("Change sample gain by -6.0 dB"));
}

/// How many times the wave rises through zero.
fn cycles(wave: &[f32]) -> usize {
    wave.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count()
}

#[test]
fn a_change_of_rate_keeps_the_sound_and_its_length_in_time() {
    let (mut studio, _) = editing(&sine(1000.0, 4800));
    select(&mut studio, 1000, 2000);
    edit(&mut studio, SampleEdit::Rate(24_000));
    let (_, sound) = studio.app.sample_in_editor().unwrap();
    assert_eq!((sound.rate, sound.frames()), (24_000.0, 2400), "still a tenth of a second");
    assert!(cycles(&sound.data).abs_diff(100) <= 1, "still 1000 Hz");
    assert!((peak(&sound.data[200..2200]) - 0.5).abs() < 0.01, "as loud as it was");
    assert_eq!(selection(&studio), (500, 1000), "the same stretch of time is selected");
    assert_eq!(studio.app.undo_label(), Some("Change sample rate to 24 kHz"));
}

#[test]
fn a_change_of_rate_keeps_a_tone_whether_or_not_the_two_rates_have_a_small_common_step() {
    // From 48 kHz, each new frame of 44.1 kHz is at one of 147 places between the old frames,
    // and the weights of each place are worked out once. 44.101 kHz has no such row of places.
    for rate in [44_100, 44_101] {
        let (mut studio, _) = editing(&sine(1000.0, 4800));
        edit(&mut studio, SampleEdit::Rate(rate));
        let (_, sound) = studio.app.sample_in_editor().unwrap();
        assert_eq!((sound.rate, sound.frames()), (rate as f64, 4410), "still a tenth of a second");
        assert!(cycles(&sound.data).abs_diff(100) <= 1, "still 1000 Hz at {rate}");
        assert!((peak(&sound.data[200..4200]) - 0.5).abs() < 0.01, "as loud as it was at {rate}");
    }
}

#[test]
fn a_lower_rate_takes_away_what_it_cannot_hold() {
    // 10 kHz is above half of 16 kHz. Left in, it would come out as a tone that was never there.
    let (mut studio, _) = editing(&sine(10_000.0, 4800));
    edit(&mut studio, SampleEdit::Rate(16_000));
    let (_, sound) = studio.app.sample_in_editor().unwrap();
    assert!(peak(&sound.data[100..1500]) < 0.01, "{}", peak(&sound.data[100..1500]));
}

#[test]
fn a_change_of_bits_rounds_every_frame_to_the_steps_those_bits_have() {
    let (mut studio, _) = editing(&[0.3, -0.7, 0.123]);
    edit(&mut studio, SampleEdit::Bits(8));
    let (_, sound) = studio.app.sample_in_editor().unwrap();
    assert_eq!(sound.bits, 8);
    assert_eq!(sound.data, [38.0 / 128.0, -90.0 / 128.0, 16.0 / 128.0]);
    assert_eq!(studio.app.undo_label(), Some("Change sample to 8 bit"));
}

#[test]
fn an_edit_of_a_16_bit_sample_leaves_a_16_bit_sample() {
    let mut studio = Studio::new();
    let player = studio.add_wired("noot.sampler");
    let path = wav_file(&studio, "old.wav", 16, &[&[0.5, 0.25, -0.5]]);
    studio.run(Action::LoadSample { module: player, slot: 0, path });
    studio.app.wait();
    studio.run(Action::EditSample { module: player, slot: 0 });
    edit(&mut studio, SampleEdit::Gain(-3.0));
    let (_, sound) = studio.app.sample_in_editor().unwrap();
    assert_eq!(sound.bits, 16);
    assert!(sound.data.iter().all(|v| (v * 32768.0).fract() == 0.0), "each frame is a whole 16 bit number");
}

#[test]
fn both_sides_of_a_stereo_sample_are_edited_together() {
    let (left, right) = (ramp(10), vec![-0.5; 10]);
    let (mut studio, _) = editing_channels(&[&left, &right]);
    select(&mut studio, 2, 5);
    edit(&mut studio, SampleEdit::Trim);
    let (_, sound) = studio.app.sample_in_editor().unwrap();
    assert_eq!((sound.channels, sound.frames()), (2, 3));
    assert_eq!(sound.data, [0.002, 0.003, 0.004, -0.5, -0.5, -0.5], "the left, then the right");
}

#[test]
fn a_piece_of_a_mono_sample_pasted_into_a_stereo_one_goes_to_both_sides() {
    let (left, right) = (vec![0.25; 4], vec![-0.25; 4]);
    let (mut studio, player) = editing_channels(&[&left, &right]);
    let mono = wav_file(&studio, "mono.wav", 32, &[&[0.5, 0.75]]);
    studio.run(Action::LoadSample { module: player, slot: 1, path: mono });
    studio.app.wait();
    studio.run(Action::EditSample { module: player, slot: 1 });
    studio.keys(&["Ctrl+A", "Ctrl+C"]);

    studio.run(Action::EditSample { module: player, slot: 0 });
    studio.keys(&["Ctrl+V"]);
    let (_, sound) = studio.app.sample_in_editor().unwrap();
    assert_eq!(sound.data, [0.5, 0.75, 0.25, 0.25, 0.25, 0.25, 0.5, 0.75, -0.25, -0.25, -0.25, -0.25]);
}

// ---- Zero crossings

#[test]
fn with_snap_on_a_selection_starts_and_ends_where_the_wave_crosses_zero() {
    // A square wave that goes from one side of zero to the other every 50 frames.
    let square: Vec<f32> = (0..1000).map(|i| if i % 100 < 50 { 0.5 } else { -0.5 }).collect();
    let (mut studio, _) = editing(&square);
    studio.run(Action::SetSampleSnap(SnapTo::Zero));
    select(&mut studio, 140, 360);
    assert_eq!(selection(&studio), (150, 350));
    select(&mut studio, 5, 990);
    assert_eq!(selection(&studio), (0, 1000), "the two ends of the sample count as crossings");

    studio.run(Action::SetSampleSnap(SnapTo::Off));
    select(&mut studio, 140, 360);
    assert_eq!(selection(&studio), (140, 360));
}

#[test]
fn a_frame_stays_where_it_is_when_no_crossing_is_near() {
    let (mut studio, _) = editing(&[0.5; 48_000]);
    studio.run(Action::SetSampleSnap(SnapTo::Zero));
    select(&mut studio, 10_000, 20_000);
    assert_eq!(selection(&studio), (10_000, 20_000), "a twentieth of a second is as far as it looks");
}

// ---- The loop

#[test]
fn the_selection_becomes_the_loop_of_the_sample_and_the_loop_can_be_taken_away() {
    let (mut studio, _) = editing(&ramp(300));
    assert_eq!(loop_points(&studio), None);
    studio.run(Action::SetSampleLoop(true));
    assert_eq!(studio.app.status, "Select the part of the sample that is to go round first");

    select(&mut studio, 100, 200);
    studio.run(Action::SetSampleLoop(true));
    assert_eq!(loop_points(&studio), Some((100, 200)));
    assert_eq!(studio.app.undo_label(), Some("Set loop"));
    assert_eq!(wave(&studio), ramp(300), "the sound is not touched");

    studio.run(Action::SetSampleLoop(false));
    assert_eq!(loop_points(&studio), None);
    studio.keys(&["Ctrl+Z"]);
    assert_eq!(loop_points(&studio), Some((100, 200)));
}

#[test]
fn a_loop_can_be_set_to_go_back_and_forth_and_stays_so_through_an_edit() {
    let (mut studio, _) = editing(&ramp(300));
    let back_and_forth = |studio: &Studio| studio.app.sample_in_editor().unwrap().0.back_and_forth;
    studio.run(Action::SetLoopBackAndForth(true));
    assert_eq!(studio.app.status, "Set a loop first: select the part that is to go round, and click \"Set loop\"");
    assert!(!back_and_forth(&studio));

    select(&mut studio, 100, 200);
    studio.run(Action::SetSampleLoop(true));
    studio.run(Action::SetLoopBackAndForth(true));
    assert!(back_and_forth(&studio));
    assert_eq!(studio.app.undo_label(), Some("Loop back and forth"));
    // An edit that moves the loop, and a loop that is set again, leave it as it is.
    select(&mut studio, 0, 40);
    edit(&mut studio, SampleEdit::Delete);
    assert_eq!((loop_points(&studio), back_and_forth(&studio)), (Some((60, 160)), true));
    select(&mut studio, 10, 90);
    studio.run(Action::SetSampleLoop(true));
    assert_eq!((loop_points(&studio), back_and_forth(&studio)), (Some((10, 90)), true));

    studio.run(Action::SetLoopBackAndForth(false));
    assert_eq!(studio.app.undo_label(), Some("Loop from the start again"));
    studio.run(Action::SetLoopBackAndForth(true));
    // A sample with no loop has none that goes back and forth.
    studio.run(Action::SetSampleLoop(false));
    assert_eq!((loop_points(&studio), back_and_forth(&studio)), (None, false));
}

#[test]
fn the_loop_moves_with_the_sound_when_an_edit_changes_the_length() {
    let (mut studio, _) = editing(&ramp(300));
    select(&mut studio, 100, 200);
    studio.run(Action::SetSampleLoop(true));

    select(&mut studio, 0, 40);
    edit(&mut studio, SampleEdit::Delete);
    assert_eq!(loop_points(&studio), Some((60, 160)), "40 frames went from before it");
    select(&mut studio, 50, 260);
    edit(&mut studio, SampleEdit::Trim);
    assert_eq!(loop_points(&studio), Some((10, 110)));
    edit(&mut studio, SampleEdit::Rate(24_000));
    assert_eq!(loop_points(&studio), Some((5, 55)), "the same stretch of time at half the rate");
}

#[test]
fn a_loop_that_loses_an_end_is_no_loop_any_more() {
    let (mut studio, _) = editing(&ramp(300));
    select(&mut studio, 100, 200);
    studio.run(Action::SetSampleLoop(true));
    select(&mut studio, 150, 250);
    edit(&mut studio, SampleEdit::Delete);
    assert_eq!(loop_points(&studio), None);
    studio.keys(&["Ctrl+Z"]);
    assert_eq!(loop_points(&studio), Some((100, 200)), "undo brings it back with the sound");
}

#[test]
fn a_crossfade_blends_the_end_of_the_loop_into_what_comes_before_its_start() {
    let (mut studio, _) = editing(&ramp(300));
    select(&mut studio, 100, 200);
    studio.run(Action::SetSampleLoop(true));
    // One millisecond is 48 frames.
    studio.run(Action::SetSampleCrossfade(1.0));
    edit(&mut studio, SampleEdit::Crossfade);
    let blended = wave(&studio);
    assert_eq!(blended[..152], ramp(300)[..152], "nothing before the last 48 frames of the loop is touched");
    assert!((blended[199] - 0.099).abs() < 1e-6, "the last frame of the loop is now the frame before its first");
    assert!((blended[175] - (0.175 + 0.075) / 2.0).abs() < 1e-4, "half way, half of each: {}", blended[175]);
    assert_eq!(blended[200..], ramp(300)[200..]);
    assert_eq!(studio.app.undo_label(), Some("Crossfade loop"));
}

#[test]
fn a_crossfade_needs_a_loop_with_something_before_it() {
    let (mut studio, _) = editing(&ramp(300));
    edit(&mut studio, SampleEdit::Crossfade);
    assert_eq!(studio.app.status, "Set a loop first: select the part that is to go round, then Loop");

    select(&mut studio, 0, 200);
    studio.run(Action::SetSampleLoop(true));
    edit(&mut studio, SampleEdit::Crossfade);
    assert_eq!(studio.app.status, "There is nothing before the loop to blend its end into");
    assert_eq!(wave(&studio), ramp(300));
}

// ---- Versions

#[test]
fn every_edit_is_undone_in_turn_back_to_the_sample_as_it_was_loaded() {
    let (mut studio, player) = editing(&ramp(100));
    let loaded = studio.app.doc().module(player).unwrap().samples[0].clone().unwrap().hash;
    select(&mut studio, 10, 60);
    edit(&mut studio, SampleEdit::Trim);
    edit(&mut studio, SampleEdit::Reverse);
    edit(&mut studio, SampleEdit::Gain(-6.0));
    let edited = studio.app.sample_in_editor().unwrap().0.hash.clone();
    assert_ne!(edited, loaded, "each version is kept under its own name");

    studio.keys(&["Ctrl+Z", "Ctrl+Z", "Ctrl+Z"]);
    assert_eq!(wave(&studio), ramp(100));
    assert_eq!(studio.app.sample_in_editor().unwrap().0.hash, loaded);
}

#[test]
fn an_edit_can_still_be_undone_after_the_project_is_saved_and_opened_again() {
    let (mut studio, _) = editing(&ramp(100));
    select(&mut studio, 10, 60);
    edit(&mut studio, SampleEdit::Trim);
    let path = studio.folder.join("edited.noot");
    studio.run(Action::SaveAs(path.clone()));
    studio.app.wait();

    let mut later = Studio::in_folder(studio.folder.clone());
    later.run(Action::Open(path));
    later.app.wait();
    let player = later.app.doc().modules.iter().find(|m| m.kind == "noot.sampler").unwrap().id;
    assert_eq!(later.app.sample(player, 0).unwrap().data, ramp(100)[10..60], "the edited version is in the file");
    later.keys(&["Ctrl+Z"]);
    assert_eq!(later.app.sample(player, 0).unwrap().data, ramp(100), "and so is the version before it");
}

#[test]
fn the_edited_sample_is_what_the_module_plays() {
    let (mut studio, player) = editing(&[0.5; 4800]);
    studio.run(Action::SetModuleVolume { id: player, volume: 0.0, done: true });
    edit(&mut studio, SampleEdit::Gain(-20.0));
    studio.run(Action::AddPattern(player));
    studio.run(Action::EnterNote(0));
    studio.settle();
    studio.run(Action::Play);
    let sound = studio.sound(BEAT);
    // The sample player's own volume is 6 dB down.
    assert!((peak(&sound[500..4000]) - 0.5 * 0.1 * 0.501).abs() < 0.002, "{}", peak(&sound[500..4000]));
}

#[test]
fn the_editor_never_shows_more_than_the_sample_has_and_closes_when_the_slot_is_emptied() {
    let (mut studio, player) = editing(&ramp(100));
    select(&mut studio, 10, 60);
    edit(&mut studio, SampleEdit::Trim);
    studio.run(Action::ShowInSample { from: 10, to: 30 });
    assert_eq!(studio.app.view.sample.as_ref().unwrap().shown, (10, 30));
    studio.run(Action::ShowInSample { from: 20, to: 22 });
    assert_eq!(studio.app.view.sample.as_ref().unwrap().shown, (6, 22), "never closer than 16 frames across");
    studio.run(Action::ShowInSample { from: 0, to: 9999 });
    assert_eq!(studio.app.view.sample.as_ref().unwrap().shown, (0, 50));

    studio.run(Action::ClearSample { module: player, slot: 0 });
    assert_eq!(studio.app.view.sample, None);
}

#[test]
fn the_zoom_keys_show_half_as_much_or_twice_as_much_and_a_key_shows_all() {
    let (mut studio, _) = editing(&ramp(1000));
    let shown = |studio: &Studio| studio.app.view.sample.as_ref().unwrap().shown;
    assert_eq!(shown(&studio), (0, 1000));

    // With nothing selected: around the middle of what is shown.
    studio.keys(&["="]);
    assert_eq!(shown(&studio), (250, 750));
    // With a selection in view: around the middle of the selection, frame 320.
    select(&mut studio, 300, 340);
    studio.keys(&["="]);
    assert_eq!(shown(&studio), (195, 445));
    studio.keys(&["-"]);
    assert_eq!(shown(&studio), (70, 570));
    // Never more than the sample has.
    studio.keys(&["-", "-"]);
    assert_eq!(shown(&studio), (0, 1000));

    // Never closer than 16 frames across.
    (0..12).for_each(|_| studio.keys(&["="]));
    assert_eq!(shown(&studio), (312, 328));
    studio.keys(&["F"]);
    assert_eq!(shown(&studio), (0, 1000), "F shows all of the sample");
}

#[test]
fn a_copy_of_the_edited_sample_is_saved_as_a_wav_file_and_the_file_it_came_from_is_left_alone() {
    let (mut studio, _) = editing(&ramp(100));
    let loaded_from = studio.folder.join("take.wav");
    let before = std::fs::read(&loaded_from).unwrap();
    select(&mut studio, 10, 60);
    edit(&mut studio, SampleEdit::Trim);

    studio.run(Action::Browse(Purpose::SampleCopy));
    studio.run(Action::PickerChoose(studio.folder.join("shorter")));
    let copy = studio.folder.join("shorter.wav");
    assert_eq!(studio.app.status, format!("Saved a copy of the sample as {}", copy.display()));
    let written: Vec<f32> = hound::WavReader::open(&copy).unwrap().samples::<f32>().map(Result::unwrap).collect();
    assert_eq!(written, ramp(100)[10..60]);
    assert_eq!(std::fs::read(&loaded_from).unwrap(), before, "no edit touches the file a sample was loaded from");
}

#[test]
fn a_dot_in_the_name_that_is_typed_for_a_copy_is_part_of_the_name() {
    let (mut studio, _) = editing(&ramp(100));
    studio.run(Action::Browse(Purpose::SampleCopy));
    studio.run(Action::PickerChoose(studio.folder.join("kick 1.5")));
    assert!(studio.folder.join("kick 1.5.wav").exists());
}

#[test]
fn saving_a_copy_over_a_file_that_is_there_asks_first() {
    let (mut studio, _) = editing(&ramp(100));
    let loaded_from = studio.folder.join("take.wav");
    edit(&mut studio, SampleEdit::Reverse);
    studio.run(Action::Browse(Purpose::SampleCopy));
    studio.run(Action::PickerChoose(loaded_from.clone()));
    let asked = studio.app.dialog.clone().expect("a question");
    assert_eq!(asked.title, "take.wav is already there");
    let first_frame = |path| hound::WavReader::open(path).unwrap().samples::<f32>().next().unwrap().unwrap();
    assert_eq!(first_frame(&loaded_from), 0.0, "not yet");

    let (_, replace) = asked.choices[0].clone();
    studio.run(replace);
    assert_eq!(studio.app.dialog, None);
    assert_eq!(first_frame(&loaded_from), 0.099, "the user chose to save over it");
}

// ---- Hearing the sample

#[test]
fn the_selection_is_played_as_it_is_past_the_module_and_its_links() {
    let (mut studio, _) = editing(&ramp(1000));
    select(&mut studio, 100, 200);
    studio.keys(&["Space"]);
    let sound = studio.sound(256);
    assert_eq!((sound[0], sound[99], sound[100]), (0.1, 0.199, 0.0), "the selected frames and no more");
}

#[test]
fn space_plays_and_stops_the_sample_in_the_editor_and_shift_space_the_song() {
    let (mut studio, _) = editing(&ramp(1000));
    select(&mut studio, 100, 900);
    studio.keys(&["Space"]);
    studio.sound(256);
    assert!(matches!(studio.app.auditioning(), Some((Audition::Editor(_), _))), "the selection plays");
    assert!(!studio.app.playing(), "and the song does not");

    studio.keys(&["Space"]);
    assert_eq!(studio.app.auditioning(), None, "Space again stops it");

    studio.keys(&["Shift+Space"]);
    assert!(studio.app.playing(), "Shift+Space plays the song from here");
    studio.keys(&["Shift+Space"]);
    assert!(!studio.app.playing(), "and stops it");
}

#[test]
fn with_nothing_selected_the_sample_plays_from_the_place_for_a_paste_to_its_end() {
    let (mut studio, _) = editing(&ramp(1000));
    select(&mut studio, 900, 900);
    studio.run(Action::PlaySample);
    let sound = studio.sound(256);
    assert_eq!((sound[0], sound[99], sound[100]), (0.9, 0.999, 0.0));
}

#[test]
fn the_editor_knows_how_far_the_sample_has_played_until_it_is_stopped_or_edited() {
    let (mut studio, _) = editing(&ramp(1000));
    let hash = studio.app.sample_in_editor().unwrap().0.hash.clone();
    studio.run(Action::PlaySample);
    studio.sound(256);
    assert_eq!(studio.app.auditioning(), Some((&Audition::Editor(hash), 256)));

    studio.run(Action::StopPreview);
    assert_eq!(studio.app.auditioning(), None);

    studio.run(Action::PlaySample);
    edit(&mut studio, SampleEdit::Reverse);
    assert_eq!(studio.app.auditioning(), None, "what was playing is not the sample any more");
    studio.run(Action::PlaySample);
    studio.run(Action::ShowTab(Tab::Modules));
    assert_eq!(studio.app.auditioning(), None, "it stops when the editor is left");
}

// ---- The bench

/// A project with a sample of this wave on the bench, open in the sample editor. Snapping to
/// zero crossings is off.
fn on_the_bench(wave: &[f32]) -> Studio {
    let mut studio = Studio::new();
    let path = wav_file(&studio, "song.wav", 32, &[wave]);
    studio.run(Action::LoadToBench(path));
    studio.app.wait();
    studio.run(Action::SetSampleSnap(SnapTo::Off));
    studio
}

/// The names of the samples on the bench.
fn bench(studio: &Studio) -> Vec<&str> {
    studio.app.doc().bench.iter().map(|one| one.sample.name.as_str()).collect()
}

#[test]
fn a_file_is_loaded_to_the_bench_and_the_editor_shows_it() {
    let mut studio = on_the_bench(&ramp(100));
    assert_eq!(bench(&studio), ["song.wav"]);
    assert_eq!(studio.app.view.tab, Tab::Sample);
    let id = studio.app.doc().bench[0].id;
    let view = studio.app.view.sample.clone().unwrap();
    assert_eq!((view.place, view.shown), (Place::Bench(id), (0, 100)), "all of it is in view");
    assert_eq!(wave(&studio), ramp(100));
    assert_eq!(studio.app.undo_label(), Some("Load song.wav to the bench"));
    assert_eq!(peak(&studio.sound(4800)), 0.0, "a sample on the bench makes no sound in the song");

    studio.run(Action::Undo);
    assert!(bench(&studio).is_empty());
    assert_eq!(studio.app.view.sample, None, "the editor shows nothing when its sample is gone");
}

#[test]
fn the_file_list_loads_a_sample_to_the_bench() {
    let mut studio = Studio::new();
    let path = wav_file(&studio, "song.wav", 32, &[&ramp(100)]);
    studio.run(Action::Browse(Purpose::Bench));
    studio.run(Action::PickerChoose(path));
    studio.app.wait();
    assert_eq!(bench(&studio), ["song.wav"]);
}

#[test]
fn an_mp3_file_is_loaded_as_a_sample_and_kept_as_a_wav_file_of_the_same_sound() {
    let mut studio = Studio::new();
    // Half a second of two tones at 44.1 kHz, as the tests of the storage have it.
    let path = studio.folder.join("tone.mp3");
    std::fs::write(&path, include_bytes!("../../noot-storage/tests/data/tone.mp3")).unwrap();
    studio.run(Action::Browse(Purpose::Bench));
    studio.run(Action::PickerGo(studio.folder.clone()));
    let listed =
        |studio: &Studio| studio.app.picker.as_ref().unwrap().entries.iter().any(|entry| entry.name == "tone.mp3");
    assert!(listed(&studio), "the file list shows it");
    studio.run(Action::PickerChoose(path));
    studio.app.wait();

    assert_eq!(bench(&studio), ["tone.mp3"]);
    let (_, sound) = studio.app.sample_in_editor().unwrap();
    assert_eq!((sound.channels, sound.rate, sound.bits, sound.frames()), (2, 44_100.0, 16, 22_050));
    studio.run(Action::Browse(Purpose::SampleCopy));
    studio.run(Action::PickerGo(studio.folder.clone()));
    assert!(!listed(&studio), "a copy is saved as a wav file, so only those are shown then");
}

#[test]
fn a_sample_on_the_bench_is_edited_as_one_in_a_slot() {
    let mut studio = on_the_bench(&ramp(100));
    select(&mut studio, 20, 60);
    edit(&mut studio, SampleEdit::Trim);
    assert_eq!(wave(&studio), ramp(100)[20..60]);
    edit(&mut studio, SampleEdit::Reverse);
    assert_eq!(wave(&studio)[0], 0.059, "all of it is turned round when nothing is selected");

    select(&mut studio, 10, 30);
    studio.run(Action::SetSampleLoop(true));
    assert_eq!(loop_points(&studio), Some((10, 30)));
    studio.run(Action::SliceEvenly(4));
    assert_eq!(studio.app.sample_in_editor().unwrap().0.slices, [10, 20, 30]);

    (0..4).for_each(|_| studio.run(Action::Undo));
    assert_eq!(wave(&studio), ramp(100), "every edit is a step that can be undone");
    assert_eq!(studio.app.sample_in_editor().unwrap().0.slices, [0u32; 0]);
    studio.run(Action::ResetSample);
    assert_eq!(studio.app.status, "The sample is as it was loaded");
}

#[test]
fn a_sample_is_taken_off_the_bench() {
    let mut studio = on_the_bench(&ramp(100));
    let path = wav_file(&studio, "second.wav", 32, &[&ramp(50)]);
    studio.run(Action::LoadToBench(path));
    studio.app.wait();
    assert_eq!(bench(&studio), ["song.wav", "second.wav"]);
    let (first, second) = (studio.app.doc().bench[0].id, studio.app.doc().bench[1].id);
    assert_eq!(studio.app.view.sample.as_ref().unwrap().place, Place::Bench(second), "the newest is shown");

    studio.run(Action::TakeOffBench(second));
    assert_eq!(bench(&studio), ["song.wav"]);
    assert_eq!(studio.app.undo_label(), Some("Take second.wav off the bench"));
    assert_eq!((studio.app.view.tab, &studio.app.view.sample), (Tab::Sample, &None));

    studio.run(Action::ShowSample(Place::Bench(first)));
    assert_eq!(wave(&studio), ramp(100));
    studio.run(Action::Undo);
    assert_eq!(bench(&studio), ["song.wav", "second.wav"]);
}

#[test]
fn a_sample_of_the_bench_is_kept_in_the_project_when_the_user_says_so() {
    let mut studio = on_the_bench(&ramp(100));
    let id = studio.app.doc().bench[0].id;
    assert!(!studio.app.doc().bench[0].keep, "it is not kept at first");
    studio.run(Action::KeepOnBench { id, keep: true });
    assert!(studio.app.doc().bench[0].keep);
    assert_eq!(studio.app.undo_label(), Some("Keep song.wav in the project"));
    studio.run(Action::KeepOnBench { id, keep: false });
    assert_eq!(studio.app.undo_label(), Some("Do not keep song.wav in the project"));
    assert!(!studio.app.doc().bench[0].keep);
}

/// The sounds that a project file holds, by their hash.
fn sounds_in(file: &std::path::Path) -> Vec<String> {
    noot_storage::samples(file).unwrap().0.into_iter().map(|sample| sample.hash).collect()
}

/// The temporary file of the sound of the first sample on the bench.
fn bench_file(studio: &Studio) -> std::path::PathBuf {
    studio.folder.join("bench").join(format!("{}.wav", studio.app.doc().bench[0].sample.hash))
}

#[test]
fn a_save_asks_about_a_bench_sample_that_is_not_kept_and_saves_without_it() {
    let mut studio = on_the_bench(&ramp(100));
    let (file, sound) = (studio.folder.join("Song.noot"), bench_file(&studio));
    assert!(sound.exists(), "the sound is in a temporary file");

    studio.run(Action::SaveAs(file.clone()));
    let dialog = studio.app.dialog.clone().expect("the save asks first");
    assert_eq!(dialog.title, "song.wav is on the bench, and is not kept in the project");
    let answers: Vec<&str> = dialog.choices.iter().map(|(says, _)| says.as_str()).collect();
    assert_eq!(answers, ["Keep it in the project", "Save without it", "Go back"]);
    let says = "A bench sample that is not kept is gone when the program closes. A sample that is kept is saved in \
                the project file: 400 bytes more.";
    assert_eq!(dialog.text, says);
    assert!(!file.exists(), "nothing is saved before the answer");

    studio.run(dialog.choices[1].1.clone());
    studio.app.wait();
    assert_eq!(studio.app.status, "Saved Song");
    assert_eq!(sounds_in(&file), Vec::<String>::new(), "the project file does not hold the sound");
    assert_eq!(bench(&studio), ["song.wav"], "it is on the bench until the program closes");

    // The answer holds for that sample: the next save does not ask again.
    studio.run(Action::SetTempo { tempo: 140.0, done: true });
    studio.keys(&["Ctrl+S"]);
    assert!(studio.app.dialog.is_none());
    studio.app.wait();

    // The program closes. The next session finds the project with nothing on its bench.
    studio.run(Action::Quit);
    assert!(!sound.exists(), "the temporary file is deleted");
    let mut next = Studio::in_folder(studio.folder.clone());
    next.run(Action::Open(file));
    next.app.wait();
    assert!(bench(&next).is_empty() && next.app.doc().tempo == 140.0);
}

#[test]
fn a_save_names_each_bench_sample_that_is_not_kept_and_one_answer_is_for_all() {
    let mut studio = on_the_bench(&ramp(100));
    let second = wav_file(&studio, "second.wav", 32, &[&ramp(200)]);
    studio.run(Action::LoadToBench(second));
    studio.app.wait();
    let first = studio.app.doc().bench[0].id;
    studio.run(Action::KeepOnBench { id: first, keep: true });
    let third = wav_file(&studio, "third.wav", 32, &[&ramp(300)]);
    studio.run(Action::LoadToBench(third));
    studio.app.wait();

    let file = studio.folder.join("Song.noot");
    studio.run(Action::SaveAs(file.clone()));
    let dialog = studio.app.dialog.clone().unwrap();
    assert_eq!(dialog.title, "2 samples are on the bench, and are not kept in the project");
    assert!(dialog.text.starts_with("second.wav, third.wav\n\n") && dialog.text.ends_with("2.0 kB more."));
    assert_eq!(dialog.choices[0].0, "Keep them in the project");
    studio.run(dialog.choices[0].1.clone());
    studio.app.wait();
    assert!(studio.app.doc().bench.iter().all(|one| one.keep));
    assert_eq!(sounds_in(&file).len(), 3);
    // One undo takes the answer back.
    assert_eq!(studio.app.undo_label(), Some("Keep the bench samples in the project"));
}

#[test]
fn a_save_keeps_a_bench_sample_in_the_project_when_the_user_answers_so() {
    let mut studio = on_the_bench(&ramp(100));
    let file = studio.folder.join("Song.noot");
    let hash = studio.app.doc().bench[0].sample.hash.clone();
    studio.run(Action::SaveAs(file.clone()));
    let keep = studio.app.dialog.clone().unwrap().choices[0].1.clone();
    studio.run(keep);
    studio.app.wait();
    assert!(studio.app.doc().bench[0].keep && !studio.app.dirty());
    assert_eq!(sounds_in(&file), [hash], "the project file holds the sound");

    studio.run(Action::Quit);
    let mut next = Studio::in_folder(studio.folder.clone());
    next.run(Action::Open(file));
    next.app.wait();
    assert_eq!(bench(&next), ["song.wav"]);
    let id = next.app.doc().bench[0].id;
    next.run(Action::ShowSample(Place::Bench(id)));
    assert_eq!(next.app.sample_in_editor().unwrap().1.frames(), 100, "with its sound");
}

#[test]
fn a_bench_sample_with_the_switch_keep_is_saved_with_no_question() {
    let mut studio = on_the_bench(&ramp(100));
    let (file, id) = (studio.folder.join("Song.noot"), studio.app.doc().bench[0].id);
    studio.run(Action::KeepOnBench { id, keep: true });
    // An edit of a sample that is kept goes into the project too, with the sound as it was loaded.
    studio.run(Action::SelectInSample { from: 0, to: 50 });
    studio.run(Action::Sample(SampleEdit::Trim));
    studio.run(Action::SaveAs(file.clone()));
    assert!(studio.app.dialog.is_none());
    studio.app.wait();
    let now = studio.app.doc().bench[0].sample.clone();
    let mut held = sounds_in(&file);
    held.sort();
    let mut wanted = vec![now.hash, now.original];
    wanted.sort();
    assert_eq!(held, wanted, "the sound as it is, and as it was loaded for Reset");
}

#[test]
fn the_edits_of_a_bench_sample_that_is_not_kept_stay_out_of_the_project_file() {
    let mut studio = on_the_bench(&ramp(100));
    let file = studio.folder.join("Song.noot");
    studio.run(Action::SelectInSample { from: 0, to: 50 });
    studio.run(Action::Sample(SampleEdit::Trim));
    assert!(bench_file(&studio).exists(), "the edited sound has a temporary file of its own");
    studio.run(Action::SaveAs(file.clone()));
    let without = studio.app.dialog.clone().unwrap().choices[1].1.clone();
    studio.run(without);
    studio.app.wait();
    assert_eq!(sounds_in(&file), Vec::<String>::new());

    // A piece that is sent to a slot is a sample of the project, and is saved.
    let player = studio.add("noot.sampler");
    studio.run(Action::DropSelection { module: player, slot: None });
    studio.keys(&["Ctrl+S"]);
    studio.app.wait();
    let sent = studio.app.doc().module(player).unwrap().samples[0].clone().unwrap();
    assert_eq!(sounds_in(&file), [sent.hash]);
}

#[test]
fn a_bench_sample_that_is_not_kept_is_found_again_after_a_crash() {
    let mut studio = on_the_bench(&ramp(100));
    let file = studio.folder.join("Song.noot");
    studio.run(Action::SaveAs(file.clone()));
    let without = studio.app.dialog.clone().unwrap().choices[1].1.clone();
    studio.run(without);
    studio.app.wait();
    let second = wav_file(&studio, "second.wav", 32, &[&ramp(200)]);
    studio.run(Action::LoadToBench(second));
    studio.app.wait();
    studio.app.autosave_every = std::time::Duration::ZERO;
    studio.app.tick();
    studio.app.wait();
    // The program does not close: it is gone, and its temporary files stay.
    drop(studio.app);

    let mut next = Studio::in_folder(studio.folder.clone());
    next.run(Action::Open(file.clone()));
    next.app.wait();
    assert_eq!(bench(&next), ["song.wav"], "the project as it was saved, with the sound from its temporary file");
    next.run(Action::Recover(studio.folder.join("Song.noot.autosave")));
    next.app.wait();
    assert_eq!(bench(&next), ["song.wav", "second.wav"]);
    let id = next.app.doc().bench[1].id;
    next.run(Action::ShowSample(Place::Bench(id)));
    assert_eq!(next.app.sample_in_editor().unwrap().1.frames(), 200);
}

#[test]
fn the_editor_goes_from_a_sample_of_a_slot_to_one_of_the_bench_and_back() {
    let (mut studio, player) = editing(&ramp(100));
    let path = wav_file(&studio, "song.wav", 32, &[&ramp(50)]);
    studio.run(Action::LoadToBench(path));
    studio.app.wait();
    assert_eq!(wave(&studio).len(), 50);

    studio.run(Action::ShowSample(Place::Slot { module: player, slot: 0 }));
    assert_eq!(wave(&studio).len(), 100);
    studio.run(Action::ShowSample(Place::Slot { module: player, slot: 1 }));
    assert_eq!(studio.app.status, "That sample is no longer there");
    assert_eq!(wave(&studio).len(), 100, "the editor goes on with the sample that it shows");
}

// ---- Send to slots

/// Opens the dialog "Send to slots" and changes what it says.
fn sending(studio: &mut Studio, change: impl FnOnce(&mut Sending)) {
    studio.run(Action::ShowSend(true));
    let mut sending = studio.app.view.send.clone().unwrap();
    change(&mut sending);
    studio.run(Action::SetSend(sending));
}

/// The names of the samples in the slots of a module, up to the last slot that has one.
fn slot_names(studio: &Studio, module: Id) -> Vec<&str> {
    let slots = &studio.app.doc().module(module).unwrap().samples;
    let used = slots.iter().rposition(Option::is_some).map_or(0, |last| last + 1);
    slots[..used].iter().map(|slot| slot.as_ref().map_or("", |sample| sample.name.as_str())).collect()
}

#[test]
fn the_dialog_opens_on_what_is_selected_for_the_module_of_the_sample() {
    let (mut studio, player) = editing(&ramp(100));
    studio.run(Action::ShowSend(true));
    let all =
        Sending { what: Sent::All, to: SendTo::Module(player), first: 1, only_free: true, one_slot: false, fade: true };
    assert_eq!(studio.app.view.send, Some(all.clone()), "with nothing selected or picked: every slice");

    studio.run(Action::SliceEvenly(4));
    studio.run(Action::SelectSlice { slice: 2, how: Pick::Only });
    studio.run(Action::ShowSend(true));
    assert_eq!(studio.app.view.send, Some(Sending { what: Sent::Picked, ..all.clone() }));

    select(&mut studio, 20, 60);
    studio.run(Action::ShowSend(true));
    assert_eq!(studio.app.view.send, Some(Sending { what: Sent::Selection, ..all }));
    studio.run(Action::ShowSend(false));
    assert_eq!(studio.app.view.send, None);
}

#[test]
fn the_selection_is_sent_to_a_slot_of_another_module_and_the_sample_stays_as_it_is() {
    let (mut studio, _) = editing(&ramp(100));
    let kit = studio.add("noot.sampler");
    select(&mut studio, 20, 60);
    sending(&mut studio, |sending| (sending.to, sending.fade) = (SendTo::Module(kit), false));
    assert_eq!(studio.app.view.send.as_ref().unwrap().first, 0, "another module starts at its first free slot");
    studio.run(Action::SendNow);

    assert_eq!(studio.app.status, "The selection is in slot 1 of Sample player 2");
    assert_eq!(studio.app.undo_label(), Some("Send the selection to Sample player 2"));
    assert_eq!(slot_names(&studio, kit), ["take - selection"]);
    assert_eq!(studio.app.sample(kit, 0).unwrap().data, ramp(100)[20..60]);
    assert_eq!((wave(&studio), selection(&studio)), (ramp(100), (20, 60)), "the editor goes on with the sample");
}

#[test]
fn a_send_fades_the_ends_of_each_piece_over_two_milliseconds() {
    let (mut studio, player) = editing(&[0.5; 1000]);
    studio.run(Action::ShowSend(true));
    studio.run(Action::SendNow);
    let sent = studio.app.sample(player, 1).unwrap().data.clone();
    // Two milliseconds are 96 frames.
    assert_eq!((sent[0], sent[96], sent[903], sent[999]), (0.0, 0.5, 0.5, 0.0));
    assert!(sent[48] > 0.24 && sent[48] < 0.26 && sent[951] > 0.24 && sent[951] < 0.26, "half way up at half way");
}

#[test]
fn slices_of_a_sample_on_the_bench_go_to_a_new_module_in_one_step() {
    let mut studio = on_the_bench(&ramp(100));
    studio.run(Action::SliceEvenly(4));
    let modules = studio.app.doc().modules.len();
    // No module of the project loads a sample, so a new sample player is offered.
    studio.run(Action::ShowSend(true));
    assert_eq!(studio.app.view.send.as_ref().unwrap().to, SendTo::New("noot.sampler".into()));
    sending(&mut studio, |sending| sending.fade = false);
    studio.run(Action::SendNow);

    assert_eq!(studio.app.status, "The 4 slices are in slots 1 to 4 of Sample player");
    assert_eq!(studio.app.undo_label(), Some("Send 4 slices to a new module, Sample player"));
    let player = studio.app.doc().modules.last().unwrap().id;
    assert_eq!(slot_names(&studio, player), ["song - 1", "song - 2", "song - 3", "song - 4"]);
    assert_eq!(studio.app.sample(player, 2).unwrap().data, ramp(100)[50..75]);
    assert_eq!((studio.app.view.tab, bench(&studio)), (Tab::Sample, vec!["song.wav"]), "the bench stays as it is");

    studio.run(Action::Undo);
    assert_eq!(studio.app.doc().modules.len(), modules, "one undo takes the module and its samples back");
}

#[test]
fn a_send_passes_over_the_slots_that_have_a_sample_unless_it_is_told_to_replace() {
    let (mut studio, player) = editing(&ramp(100));
    let path = wav_file(&studio, "third.wav", 32, &[&ramp(10)]);
    studio.run(Action::LoadSample { module: player, slot: 2, path });
    studio.app.wait();
    studio.run(Action::SliceEvenly(4));
    studio.run(Action::SelectSlice { slice: 0, how: Pick::Only });
    studio.run(Action::SelectSlice { slice: 2, how: Pick::Through });

    sending(&mut studio, |sending| sending.first = 0);
    let takes = |studio: &Studio| -> Vec<Option<usize>> {
        studio.app.send_plan().unwrap().slots.iter().take(5).map(|(_, takes)| *takes).collect()
    };
    assert_eq!(takes(&studio), [None, Some(0), None, Some(1), Some(2)], "the slots 1 and 3 have a sample");
    sending(&mut studio, |sending| (sending.first, sending.only_free) = (0, false));
    assert_eq!(takes(&studio), [Some(0), Some(1), Some(2), None, None]);
    let plan = studio.app.send_plan().unwrap();
    assert_eq!(plan.slots[2], (Some("third.wav".into()), Some(2)), "the dialog can say what is replaced");

    studio.run(Action::SendNow);
    assert_eq!(slot_names(&studio, player), ["take - 1", "take - 2", "take - 3"]);
    assert_eq!(wave(&studio).len(), 25, "the editor shows what is in the slot now: the first slice");
    studio.run(Action::Undo);
    assert_eq!(slot_names(&studio, player), ["take.wav", "", "third.wav"]);
}

#[test]
fn a_beat_slicer_can_take_the_pieces_in_one_slot_with_a_slice_marker_between_them() {
    let (mut studio, _) = editing(&ramp(100));
    studio.run(Action::SliceEvenly(4));
    studio.run(Action::SelectSlice { slice: 1, how: Pick::Only });
    studio.run(Action::SelectSlice { slice: 3, how: Pick::Toggle });
    sending(&mut studio, |sending| sending.one_slot = true);
    assert!(!studio.app.view.send.as_ref().unwrap().one_slot, "only a beat slicer plays slices of a slot");

    sending(&mut studio, |sending| {
        (sending.to, sending.one_slot, sending.fade) = (SendTo::New("noot.slicer".into()), true, false)
    });
    assert_eq!(studio.app.send_plan().unwrap().samples, 1, "both pieces are one sample");
    studio.run(Action::SendNow);
    assert_eq!(studio.app.status, "The 2 slices are in slot 1 of Beat slicer");
    let slicer = studio.app.doc().modules.last().unwrap();
    let sample = slicer.samples[0].clone().unwrap();
    assert_eq!((sample.name.as_str(), &sample.slices), ("take - slices", &vec![25]));
    let both = [&ramp(100)[25..50], &ramp(100)[75..]].concat();
    assert_eq!(studio.app.sample(slicer.id, 0).unwrap().data, both);
}

#[test]
fn a_module_with_one_slot_takes_one_piece() {
    let (mut studio, _) = editing(&ramp(100));
    studio.run(Action::SliceEvenly(4));
    let modules = studio.app.doc().modules.len();
    sending(&mut studio, |sending| sending.to = SendTo::New("noot.granular".into()));
    assert_eq!(studio.app.send_plan().unwrap().left_over, 3);
    studio.run(Action::SendNow);
    assert_eq!(studio.app.status, "No slot is left for 3 slices");
    assert_eq!(studio.app.doc().modules.len(), modules, "no module is made for a send that does not fit");

    studio.run(Action::SelectSlice { slice: 1, how: Pick::Only });
    sending(&mut studio, |sending| sending.to = SendTo::New("noot.granular".into()));
    studio.run(Action::SendNow);
    assert_eq!(studio.app.status, "The slice is in slot 1 of Granular synth");
}

#[test]
fn a_send_says_what_is_missing_when_there_is_nothing_to_send() {
    let (mut studio, _) = editing(&ramp(100));
    sending(&mut studio, |sending| sending.what = Sent::Selection);
    studio.run(Action::SendNow);
    assert_eq!(studio.app.status, "Select a part of the sample first");
    sending(&mut studio, |sending| sending.what = Sent::Picked);
    studio.run(Action::SendNow);
    assert_eq!(studio.app.status, "Click the slices that are to be sent first");
    assert_eq!(studio.app.undo_label(), Some("Load take.wav into Sample player"), "nothing was done");
}

#[test]
fn the_selection_is_dropped_on_a_module_or_on_one_of_its_slots_without_the_dialog() {
    let (mut studio, player) = editing(&ramp(1000));
    let frames = |studio: &Studio, module: Id, slot: usize| {
        studio.app.sound_at(Place::Slot { module, slot }).map(|sound| sound.frames())
    };
    studio.run(Action::SelectInSample { from: 100, to: 400 });
    // On a module: the first free slot.
    studio.run(Action::DropSelection { module: player, slot: None });
    assert_eq!(studio.app.status, "The selection is in slot 2 of Sample player");
    assert_eq!(frames(&studio, player, 1), Some(300));
    assert_eq!(studio.app.undo_label(), Some("Send the selection to Sample player"));

    // On a slot: the sample of the slot is replaced.
    studio.run(Action::SelectInSample { from: 0, to: 50 });
    studio.run(Action::DropSelection { module: player, slot: Some(1) });
    assert_eq!(frames(&studio, player, 1), Some(50));
    assert!(studio.app.view.send.is_none(), "the dialog was not opened");

    // A granular synth has one slot. When it is full, the module itself takes nothing more.
    let grains = studio.add("noot.granular");
    studio.run(Action::DropSelection { module: grains, slot: None });
    assert_eq!(frames(&studio, grains, 0), Some(50));
    studio.run(Action::DropSelection { module: grains, slot: None });
    assert_eq!(studio.app.status, "No slot of Granular synth is free");
}

#[test]
fn the_modules_that_a_send_can_go_to_are_those_that_load_a_sample() {
    let (mut studio, player) = editing(&ramp(100));
    let (slicer, _synth, _file) = (studio.add("noot.slicer"), studio.add("noot.synth"), studio.add("noot.file"));
    assert_eq!(studio.app.sample_modules(), [player, slicer], "not a synth, and not a player of long files");
    assert_eq!(SEND_KINDS, ["noot.sampler", "noot.slicer", "noot.clip", "noot.granular"]);
}

// ---- Tempo, beats and bars

/// Two seconds of sound at 48 kHz in the editor, with no snap: a beat at 120 beats a minute is
/// 24,000 frames.
fn two_seconds() -> Studio {
    editing(&ramp(96_000)).0
}

fn grid(studio: &Studio) -> noot_doc::Grid {
    studio.app.sample_grid().expect("the sample has a tempo").clone()
}

/// The frame of each beat of the sample in the editor, with the number of the beat.
fn beats(studio: &Studio) -> Vec<(i64, usize)> {
    let (_, sound) = studio.app.sample_in_editor().unwrap();
    grid(studio).lines(sound.rate, sound.frames())
}

fn tempo(studio: &mut Studio, tempo: f64) {
    studio.run(Action::SetSampleTempo { tempo, done: true });
}

#[test]
fn a_sample_is_given_a_tempo_and_has_a_beat_line_at_each_beat_from_its_start() {
    let mut studio = two_seconds();
    assert!(studio.app.sample_grid().is_none(), "a sample has no tempo at first");
    tempo(&mut studio, 120.0);
    assert_eq!(beats(&studio), [(0, 0), (1, 24_000), (2, 48_000), (3, 72_000), (4, 96_000)]);
    assert_eq!(grid(&studio).beats, 4, "a bar has as many beats as a bar of the song");
    assert_eq!(studio.app.undo_label(), Some("Set tempo of sample"));

    // The fifth beat is the first beat of bar 2.
    assert_eq!(grid(&studio).bar_and_beat(4), (2, 1));
    assert_eq!(grid(&studio).bar_and_beat(3), (1, 4));

    tempo(&mut studio, 0.0);
    assert!(studio.app.sample_grid().is_none());
    assert_eq!(studio.app.undo_label(), Some("Take the tempo off the sample"));
}

#[test]
fn the_tempo_of_a_sample_is_doubled_and_halved() {
    let mut studio = two_seconds();
    studio.run(Action::ScaleSampleTempo { double: true });
    assert_eq!(studio.app.status, "Give the sample a tempo first");
    tempo(&mut studio, 120.0);
    studio.run(Action::ScaleSampleTempo { double: true });
    assert_eq!(grid(&studio).tempo, 240.0);
    studio.run(Action::ScaleSampleTempo { double: false });
    studio.run(Action::ScaleSampleTempo { double: false });
    assert_eq!(grid(&studio).tempo, 60.0);
    assert_eq!(studio.app.undo_label(), Some("Halve the tempo of the sample"));

    tempo(&mut studio, 30.0);
    studio.run(Action::ScaleSampleTempo { double: false });
    assert_eq!((grid(&studio).tempo, studio.app.status.as_str()), (30.0, "A tempo is from 20 to 400 beats a minute"));
}

#[test]
fn the_tempo_of_a_sample_is_tapped() {
    let mut studio = two_seconds();
    let start = std::time::Instant::now();
    let tap = |studio: &mut Studio, ms: u64| studio.app.tap_sample_tempo(start + std::time::Duration::from_millis(ms));
    tap(&mut studio, 0);
    assert_eq!(studio.app.status, "Tap again, on the beat, to set the tempo of the sample");
    tap(&mut studio, 500);
    tap(&mut studio, 1000);
    assert_eq!(grid(&studio).tempo, 120.0);
    assert_eq!(studio.app.doc().tempo, 120.0, "the tempo of the song is not touched");
    // The taps of a run are one step.
    studio.keys(&["Ctrl+Z"]);
    assert!(studio.app.sample_grid().is_none());
}

#[test]
fn the_tempo_is_set_from_a_selection_that_is_a_number_of_bars() {
    let mut studio = two_seconds();
    studio.run(Action::SampleTempoFromBars(1));
    assert_eq!(studio.app.status, "Select a whole number of bars of the sample first");

    // A second of sound as two bars is half a second a bar, an eighth of a second a beat: too fast.
    studio.run(Action::SelectInSample { from: 12_000, to: 60_000 });
    studio.run(Action::SampleTempoFromBars(2));
    assert_eq!(studio.app.status, "That is 480 beats a minute. A tempo is from 20 to 400");
    assert!(studio.app.sample_grid().is_none());

    // All two seconds as two bars: a second a bar, a quarter of a second a beat.
    studio.run(Action::SelectInSample { from: 0, to: 96_000 });
    studio.run(Action::SampleTempoFromBars(2));
    assert_eq!((grid(&studio).tempo, grid(&studio).first), (240.0, 0));
}

#[test]
fn a_selection_of_one_bar_sets_the_tempo_and_puts_a_bar_line_at_its_start() {
    let mut studio = two_seconds();
    // One second, from a quarter of a second in: a bar of four beats at 240 beats a minute.
    studio.run(Action::SelectInSample { from: 12_000, to: 60_000 });
    studio.run(Action::SampleTempoFromBars(1));
    assert_eq!((grid(&studio).tempo, grid(&studio).first), (240.0, 12_000));
    assert_eq!(studio.app.status, "The sample is at 240.00 beats a minute");
    assert_eq!(studio.app.undo_label(), Some("Set tempo of sample from 1 bar"));
    assert_eq!(beats(&studio)[..3], [(-1, 0), (0, 12_000), (1, 24_000)], "a beat before bar 1 has a number under 0");

    // The same again from the next bar on, a little slower: bar 1 stays the bar before the selection.
    studio.run(Action::SelectInSample { from: 60_000, to: 90_000 });
    studio.run(Action::SampleTempoFromBars(1));
    assert_eq!((grid(&studio).tempo, grid(&studio).first), (384.0, 30_000));
}

#[test]
fn bar_one_is_put_at_the_cursor_and_a_bar_is_given_its_number_of_beats() {
    let mut studio = two_seconds();
    studio.run(Action::SetSampleBarOne);
    assert_eq!(studio.app.status, "Give the sample a tempo first");
    tempo(&mut studio, 120.0);
    studio.run(Action::SelectInSample { from: 30_000, to: 30_000 });
    studio.run(Action::SetSampleBarOne);
    assert_eq!(beats(&studio)[..3], [(-1, 6000), (0, 30_000), (1, 54_000)], "the grid moves to have a beat there");
    assert_eq!(studio.app.undo_label(), Some("Set bar 1 of sample"));
    // The beat before bar 1 is the last beat of bar 0.
    assert_eq!(grid(&studio).bar_and_beat(-1), (0, 4));

    studio.run(Action::SetSampleBeats(3));
    assert_eq!((grid(&studio).beats, grid(&studio).bar_and_beat(3)), (3, (2, 1)));
    assert_eq!(studio.app.undo_label(), Some("Set beats in a bar of sample"));
}

#[test]
fn the_song_takes_the_tempo_of_the_sample() {
    let mut studio = two_seconds();
    tempo(&mut studio, 93.5);
    studio.run(Action::SongToSampleTempo);
    assert_eq!(studio.app.doc().tempo, 93.5);
    assert_eq!(studio.app.status, "The song is at 93.50 beats a minute");
    assert_eq!(studio.app.undo_label(), Some("Set tempo of song to that of take.wav"));
}

#[test]
fn a_selection_snaps_to_beats_to_bars_or_to_slice_markers() {
    let mut studio = two_seconds();
    let select = |studio: &mut Studio, snap: SnapTo, from: usize, to: usize| {
        studio.run(Action::SetSampleSnap(snap));
        studio.run(Action::SelectInSample { from, to });
        studio.app.view.sample.as_ref().unwrap().selection
    };
    assert_eq!(
        select(&mut studio, SnapTo::Beats, 23_000, 50_000),
        (23_000, 50_000),
        "a sample with no tempo has no beats"
    );

    // Two beats in a bar: a bar line at 0, at 48,000 and at 96,000.
    tempo(&mut studio, 120.0);
    studio.run(Action::SetSampleBeats(2));
    assert_eq!(select(&mut studio, SnapTo::Beats, 23_000, 50_000), (24_000, 48_000));
    assert_eq!(select(&mut studio, SnapTo::Bars, 23_000, 80_000), (0, 96_000));
    assert_eq!(
        select(&mut studio, SnapTo::Bars, 30_000, 50_000),
        (48_000, 48_000),
        "both ends go to the same bar line"
    );

    select(&mut studio, SnapTo::Off, 31_000, 31_000);
    studio.run(Action::AddSlice);
    assert_eq!(select(&mut studio, SnapTo::Markers, 29_000, 90_000), (31_000, 96_000), "or to an end of the sample");

    // With the key held that turns the snap off, a place is where the pointer is.
    studio.run(Action::HoldSampleSnap(true));
    assert_eq!(select(&mut studio, SnapTo::Bars, 23_000, 80_000), (23_000, 80_000));
}

#[test]
fn a_slice_marker_that_is_dragged_snaps_too() {
    let mut studio = two_seconds();
    tempo(&mut studio, 120.0);
    studio.run(Action::SelectInSample { from: 31_000, to: 31_000 });
    studio.run(Action::AddSlice);
    studio.run(Action::SetSampleSnap(SnapTo::Beats));
    studio.run(Action::MoveSlice { slice: 0, to: 50_000, done: true });
    assert_eq!(studio.app.sample_in_editor().unwrap().0.slices, [48_000]);
}

#[test]
fn the_grid_stays_on_its_beats_when_sound_is_cut_out_or_the_rate_is_changed() {
    let mut studio = two_seconds();
    tempo(&mut studio, 120.0);
    // A beat is cut out of the middle: the beats after it come a beat sooner.
    studio.run(Action::SelectInSample { from: 36_000, to: 60_000 });
    studio.run(Action::Sample(SampleEdit::Delete));
    assert_eq!(beats(&studio), [(0, 0), (1, 24_000), (2, 48_000), (3, 72_000)]);

    // Half the rate: half as many frames to a beat, and the same tempo.
    studio.run(Action::Sample(SampleEdit::Rate(24_000)));
    assert_eq!(beats(&studio), [(0, 0), (1, 12_000), (2, 24_000), (3, 36_000)]);
    assert_eq!(grid(&studio).tempo, 120.0);
}

#[test]
fn a_trim_keeps_the_beats_where_they_are_in_the_sound() {
    let mut studio = two_seconds();
    tempo(&mut studio, 240.0);
    // Beats every 12,000 frames, bars every 48,000. What is kept starts 2000 frames before a beat.
    studio.run(Action::SelectInSample { from: 10_000, to: 90_000 });
    studio.run(Action::Sample(SampleEdit::Trim));
    let lines = beats(&studio);
    assert_eq!(lines[0].1, 2000, "the first beat that is left");
    // The first beat of bar 2 was at 48,000. It is the first beat of bar 1 now.
    assert_eq!(grid(&studio).first, 38_000);
    assert!(lines.contains(&(0, 38_000)) && lines.contains(&(-3, 2000)));
}

#[test]
fn a_grid_that_follows_its_beats_gets_a_beat_between_every_two_or_loses_every_second_one() {
    let mut studio = two_seconds();
    tempo(&mut studio, 120.0);
    studio.run(Action::SetSampleGridSteady(false));
    studio.run(Action::MoveSampleBeat { beat: 1, to: 20_000, done: true });
    studio.run(Action::ScaleSampleTempo { double: true });
    assert_eq!(grid(&studio).found, [0, 10_000, 20_000, 34_000, 48_000, 60_000, 72_000, 84_000, 96_000]);
    assert_eq!(grid(&studio).tempo, 240.0);
    studio.run(Action::ScaleSampleTempo { double: false });
    studio.run(Action::ScaleSampleTempo { double: false });
    assert_eq!((grid(&studio).found, grid(&studio).tempo), (vec![0, 48_000, 96_000], 60.0));

    // A typed tempo makes the grid steady.
    tempo(&mut studio, 90.0);
    assert!(grid(&studio).found.is_empty());
}

#[test]
fn the_tempo_and_the_grid_of_a_sample_are_saved_with_the_project() {
    let mut studio = two_seconds();
    tempo(&mut studio, 120.0);
    studio.run(Action::SetSampleBeats(3));
    studio.run(Action::SetSampleGridSteady(false));
    studio.run(Action::MoveSampleBeat { beat: 1, to: 25_000, done: true });
    let saved = grid(&studio);
    let path = studio.folder.join("grid.noot");
    studio.run(Action::SaveAs(path.clone()));
    studio.app.wait();

    let mut studio = Studio::in_folder(studio.folder.clone());
    studio.run(Action::Open(path));
    studio.app.wait();
    let player = studio.app.doc().modules.iter().find(|m| m.kind == "noot.sampler").unwrap().id;
    studio.run(Action::EditSample { module: player, slot: 0 });
    assert_eq!(grid(&studio), saved);
    assert_eq!(saved.found, [0, 25_000, 48_000, 72_000, 96_000]);
}

#[test]
fn reset_keeps_the_tempo_of_a_sample() {
    let mut studio = two_seconds();
    tempo(&mut studio, 120.0);
    studio.run(Action::Sample(SampleEdit::Gain(-6.0)));
    studio.run(Action::ResetSample);
    assert_eq!(grid(&studio).tempo, 120.0);
}

fn markers(studio: &Studio) -> Vec<u32> {
    studio.app.sample_in_editor().unwrap().0.slices.clone()
}

#[test]
fn a_sample_is_sliced_at_its_beats_or_at_its_bars() {
    let mut studio = two_seconds();
    studio.run(Action::SliceByGrid { every: 1, bars: false });
    assert_eq!(studio.app.status, "Give the sample a tempo first");

    // A beat is 12,000 frames. Two beats in a bar: a bar line at 24,000, 48,000 and 72,000.
    tempo(&mut studio, 240.0);
    studio.run(Action::SetSampleBeats(2));
    studio.run(Action::SliceByGrid { every: 1, bars: false });
    assert_eq!(markers(&studio), [12_000, 24_000, 36_000, 48_000, 60_000, 72_000, 84_000]);
    assert_eq!(studio.app.undo_label(), Some("Slice at each beat"));
    studio.run(Action::SliceByGrid { every: 1, bars: true });
    assert_eq!(markers(&studio), [24_000, 48_000, 72_000]);
    assert_eq!(studio.app.undo_label(), Some("Slice at each bar"));
    studio.run(Action::SliceByGrid { every: 2, bars: true });
    assert_eq!((markers(&studio), studio.app.undo_label()), (vec![48_000], Some("Slice every 2 bars")));
    studio.run(Action::SliceByGrid { every: 4, bars: false });
    assert_eq!((markers(&studio), studio.app.undo_label()), (vec![48_000], Some("Slice every 4 beats")));
}

#[test]
fn a_selection_is_sliced_by_the_grid_from_its_start_and_the_markers_outside_it_stay() {
    let mut studio = two_seconds();
    tempo(&mut studio, 240.0);
    studio.run(Action::SetSampleBeats(2));
    for at in [6000, 30_000, 90_000] {
        studio.run(Action::SelectInSample { from: at, to: at });
        studio.run(Action::AddSlice);
    }
    // From the second beat of bar 1 to the second beat of bar 4. A bar is counted from there.
    studio.run(Action::SelectInSample { from: 12_000, to: 84_000 });
    studio.run(Action::SliceByGrid { every: 1, bars: true });
    assert_eq!(
        markers(&studio),
        [6000, 12_000, 36_000, 60_000, 84_000, 90_000],
        "the marker at 30,000 was in the selection, and the two ends of the selection have a marker"
    );
}

#[test]
fn a_piece_that_starts_on_a_beat_is_named_by_its_bar_when_it_is_sent() {
    let mut studio = two_seconds();
    tempo(&mut studio, 240.0);
    studio.run(Action::SetSampleBeats(2));
    studio.run(Action::SliceByGrid { every: 1, bars: true });
    studio.run(Action::SelectInSample { from: 60_000, to: 60_000 });
    studio.run(Action::AddSlice);
    studio.run(Action::SelectInSample { from: 70_000, to: 70_000 });
    studio.run(Action::AddSlice);
    studio.run(Action::ShowSend(true));
    let names: Vec<String> = studio.app.send_plan().unwrap().pieces.into_iter().map(|(name, _)| name).collect();
    // The piece that starts at 70,000 is on no beat: it has its number.
    assert_eq!(
        names,
        ["take - bar 1", "take - bar 2", "take - bar 3", "take - bar 3 beat 2", "take - 5", "take - bar 4"]
    );

    studio.run(Action::ShowSend(false));
    studio.run(Action::SelectInSample { from: 36_000, to: 50_000 });
    studio.run(Action::ShowSend(true));
    assert_eq!(studio.app.send_plan().unwrap().pieces[0].0, "take - bar 2 beat 2");
}

// ---- The tempo goes with what is sent

/// The sample in a slot of a module.
fn in_slot(studio: &Studio, module: Id, slot: usize) -> noot_doc::SampleRef {
    studio.app.doc().module(module).unwrap().samples[slot].clone().expect("a sample in the slot")
}

/// Two seconds at 240 beats a minute with two beats in a bar: a beat every 12,000 frames
/// and a bar every 24,000.
fn four_bars() -> Studio {
    let mut studio = two_seconds();
    tempo(&mut studio, 240.0);
    studio.run(Action::SetSampleBeats(2));
    studio
}

#[test]
fn a_piece_that_is_sent_takes_the_tempo_of_the_sample_with_it() {
    let mut studio = four_bars();
    let kit = studio.add("noot.sampler");
    // From half a beat before bar 2 to the end of bar 3.
    select(&mut studio, 18_000, 72_000);
    sending(&mut studio, |sending| (sending.to, sending.fade) = (SendTo::Module(kit), false));
    studio.run(Action::SendNow);
    // Its bar 1 is the first bar line in it: 6000 frames after its start.
    let steady = noot_doc::Grid { tempo: 240.0, first: 6000, beats: 2, found: Vec::new() };
    assert_eq!(in_slot(&studio, kit, 0).grid, Some(steady));

    // A piece with no bar line in it starts its bar 1 at its first beat.
    select(&mut studio, 30_000, 47_000);
    sending(&mut studio, |sending| (sending.to, sending.fade) = (SendTo::Module(kit), false));
    studio.run(Action::SendNow);
    assert_eq!(in_slot(&studio, kit, 1).grid.map(|grid| grid.first), None, "one beat is in it, at 36,000: no tempo");
    select(&mut studio, 30_000, 49_000);
    sending(&mut studio, |sending| (sending.to, sending.fade) = (SendTo::Module(kit), false));
    studio.run(Action::SendNow);
    assert_eq!(in_slot(&studio, kit, 2).grid.map(|grid| grid.first), Some(18_000), "the bar line at 48,000");
}

#[test]
fn a_piece_with_fewer_than_two_beats_has_no_tempo_of_its_own() {
    let mut studio = four_bars();
    let kit = studio.add("noot.sampler");
    // One hit, somewhere in the first beat.
    select(&mut studio, 1000, 5000);
    sending(&mut studio, |sending| (sending.to, sending.fade) = (SendTo::Module(kit), false));
    studio.run(Action::SendNow);
    assert_eq!(in_slot(&studio, kit, 0).grid, None);
}

#[test]
fn a_piece_of_a_grid_that_follows_its_beats_keeps_the_beats_that_are_in_it() {
    let found = vec![1000, 13_000, 26_000, 38_000, 51_000, 63_000];
    let grid = noot_doc::Grid { tempo: 236.0, first: 26_000, beats: 2, found };
    let part = grid.part(48_000.0, 10_000, 55_000).unwrap();
    assert_eq!(part.found, [3000, 16_000, 28_000, 41_000], "counted from the start of the piece");
    assert_eq!((part.first, part.tempo, part.beats), (16_000, 236.0, 2), "the bar line that was at 26,000");

    // From the middle of one beat to the middle of the next but one.
    assert_eq!(grid.beats_between(48_000.0, 7000, 32_000), 2.0);
    assert_eq!(grid.beats_between(48_000.0, 13_000, 51_000), 3.0);
    // A steady grid counts by its tempo.
    let steady = noot_doc::Grid { tempo: 240.0, first: 0, beats: 2, found: Vec::new() };
    assert_eq!(steady.beats_between(48_000.0, 6000, 54_000), 4.0);
}

#[test]
fn a_grid_that_follows_its_beats_goes_on_at_its_tempo_before_its_first_beat_and_after_its_last() {
    // Three beats were found, from 1.0 s to 2.0 s of a sample of four seconds. At 120 beats a
    // minute, a beat is 24,000 frames.
    let grid = noot_doc::Grid { tempo: 120.0, first: 48_000, beats: 4, found: vec![48_000, 71_000, 96_000] };
    let lines = grid.lines(48_000.0, 192_000);
    let found = [(0, 48_000), (1, 71_000), (2, 96_000)];
    assert_eq!(lines[..2], [(-2, 0), (-1, 24_000)], "two beats before the first that was found");
    assert_eq!(lines[2..5], found);
    assert_eq!(lines[5..], [(3, 120_000), (4, 144_000), (5, 168_000), (6, 192_000)], "and four after the last");
    // A piece that starts before the beats that were found counts its beats in the same way.
    assert_eq!(grid.beats_between(48_000.0, 24_000, 120_000), 4.0);
    assert_eq!(grid.part(48_000.0, 24_000, 100_000).unwrap().found, [0, 24_000, 47_000, 72_000]);
}

#[test]
fn a_clip_player_is_told_how_many_beats_each_clip_lasts_that_is_sent_to_it() {
    let mut studio = four_bars();
    // A clip of three beats, and then each of the four bars.
    select(&mut studio, 12_000, 48_000);
    sending(&mut studio, |sending| (sending.to, sending.fade) = (SendTo::New("noot.clip".into()), false));
    studio.run(Action::SendNow);
    let clips = studio.app.doc().modules.iter().find(|m| m.kind == "noot.clip").unwrap().id;
    select(&mut studio, 0, 0);
    studio.run(Action::SliceByGrid { every: 1, bars: true });
    sending(&mut studio, |sending| {
        (sending.what, sending.to, sending.fade) = (Sent::All, SendTo::Module(clips), false)
    });
    studio.run(Action::SendNow);

    let beats = noot_module_api::clip::BEATS;
    let set = &studio.app.doc().module(clips).unwrap().params;
    assert_eq!(
        set[beats..beats + 6],
        [3.0, 2.0, 2.0, 2.0, 2.0, 0.0],
        "the last slot is free: its beats are worked out"
    );
    assert_eq!(in_slot(&studio, clips, 1).grid.map(|grid| (grid.tempo, grid.first)), Some((240.0, 0)));
    studio.keys(&["Ctrl+Z"]);
    let set = &studio.app.doc().module(clips).unwrap().params;
    assert_eq!(set[beats..beats + 2], [3.0, 0.0], "one step back takes the clips and their beats away");
}

#[test]
fn a_beat_slicer_is_told_how_many_beats_a_loop_lasts_that_is_sent_to_it() {
    let mut studio = four_bars();
    let slicer = studio.add_wired("noot.slicer");
    let beats = |studio: &Studio| studio.app.doc().module(slicer).unwrap().params[8];
    let descriptor = studio.app.descriptor("noot.slicer").unwrap();
    assert_eq!(descriptor.params.as_slice()[8].name.as_str(), "beats");
    assert_eq!(beats(&studio), 0.0, "a new beat slicer works the beats out from the length");

    // Bars 2 and 3 as one loop with a slice for each beat.
    studio.run(Action::SliceByGrid { every: 1, bars: false });
    select(&mut studio, 24_000, 72_000);
    sending(&mut studio, |sending| {
        (sending.to, sending.one_slot, sending.fade) = (SendTo::Module(slicer), true, false)
    });
    studio.run(Action::SendNow);
    assert_eq!(studio.app.status, "The selection is in slot 1 of Beat slicer. Its \"beats\" is now 4");
    assert_eq!(beats(&studio), 4.0, "the length alone would have said 2: 1 second is 2 beats at 120");
    let loop_ = in_slot(&studio, slicer, 0);
    assert_eq!(loop_.grid.map(|grid| (grid.tempo, grid.first, grid.beats)), Some((240.0, 0, 2)));

    // Two pieces that do not last the same number of beats leave the setting as it is.
    select(&mut studio, 0, 0);
    studio.run(Action::ClearSlices);
    select(&mut studio, 60_000, 60_000);
    studio.run(Action::AddSlice);
    sending(&mut studio, |sending| {
        (sending.what, sending.to, sending.fade) = (Sent::All, SendTo::Module(slicer), false)
    });
    studio.run(Action::SendNow);
    assert_eq!(studio.app.status, "The 2 slices are in slots 2 to 3 of Beat slicer");
    assert_eq!(beats(&studio), 4.0);
}

// ---- Detect: the hits, the tempo and the beats of a sound

/// A sound at 48 kHz with a drum hit at each of these times, in seconds: a short burst of
/// noise that dies away. `loud` is the level of each hit.
fn drum_hits(seconds: f64, hits: &[(f64, f32)]) -> Vec<f32> {
    let mut wave = vec![0f32; (seconds * 48_000.0) as usize];
    let mut noise = 12345u32;
    for (at, loud) in hits {
        let start = (at * 48_000.0).round() as usize;
        for n in 0..2400.min(wave.len() - start) {
            noise = noise.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let level = loud * (-(n as f32) / 400.0).exp();
            wave[start + n] += level * ((noise >> 8) as f32 / 8_388_608.0 - 1.0);
        }
    }
    wave
}

/// A hit on each beat from the start of the sound, at this tempo.
fn on_the_beat(tempo: f64, seconds: f64) -> Vec<(f64, f32)> {
    (0..).map(|beat| (beat as f64 * 60.0 / tempo, 0.8)).take_while(|(at, _)| *at < seconds - 0.1).collect()
}

fn detect(studio: &mut Studio) {
    studio.run(Action::DetectBeats);
    studio.app.wait();
}

#[test]
fn detect_finds_the_tempo_and_the_beats_of_a_loop_that_keeps_its_tempo() {
    let mut studio = editing(&drum_hits(8.0, &on_the_beat(120.0, 8.0))).0;
    studio.run(Action::DetectBeats);
    assert_eq!(studio.app.status, "Looking for the beats of take.wav");
    assert!(studio.app.detecting(), "the sound is looked at on another thread");
    studio.app.wait();

    assert!(!studio.app.detecting());
    assert_eq!(studio.app.status, "Found 120.00 beats a minute and 16 beats: steady");
    let found = grid(&studio);
    assert_eq!((found.tempo, found.first, found.beats), (120.0, 0, 4));
    assert!(found.found.is_empty(), "a steady grid keeps no list of beats");
    assert_eq!(studio.app.undo_label(), Some("Detect tempo of sample"));

    // Each hit is found where its sound starts, to the millisecond.
    let hits: Vec<u32> = studio.app.sample_hits().unwrap().iter().map(|(at, _)| *at).collect();
    assert_eq!(hits.len(), 16);
    for (n, at) in hits.iter().enumerate() {
        assert!((n as i64 * 24_000 - *at as i64).abs() <= 48, "hit {n} is at {at}");
    }
}

#[test]
fn detect_finds_each_tempo_from_60_to_165_beats_a_minute_and_half_of_a_faster_one() {
    let found = |tempo: f64| {
        let mut studio = editing(&drum_hits(10.0, &on_the_beat(tempo, 10.0))).0;
        detect(&mut studio);
        grid(&studio).tempo
    };
    for tempo in [60.0, 75.0, 90.0, 100.0, 110.0, 120.0, 125.0, 133.0, 140.0, 150.0, 160.0, 165.0] {
        assert_eq!(found(tempo), tempo);
    }
    // A beat as fast as that is more often half a beat: "x2" is for when it is not.
    assert_eq!(found(180.0), 90.0);
}

#[test]
fn detect_finds_a_tempo_that_is_no_whole_number_and_a_first_beat_after_the_start() {
    // 93.5 beats a minute, and the first beat is a third of a second in.
    let beats: Vec<(f64, f32)> = (0..20).map(|n| (1.0 / 3.0 + n as f64 * 60.0 / 93.5, 0.8)).collect();
    let mut studio = editing(&drum_hits(14.0, &beats)).0;
    detect(&mut studio);
    let found = grid(&studio);
    assert!((found.tempo - 93.5).abs() < 0.05, "{}", found.tempo);
    assert!(found.first.abs_diff(16_000) <= 96, "bar 1 starts at the first beat: {}", found.first);
    assert!(found.found.is_empty());
}

#[test]
fn detect_takes_the_beat_and_not_the_notes_between_the_beats() {
    // A loud hit on each beat at 100 beats a minute, and a soft one half way to the next.
    let hits: Vec<(f64, f32)> = (0..32).map(|n| (n as f64 * 0.3, if n % 2 == 0 { 0.8 } else { 0.2 })).collect();
    let mut studio = editing(&drum_hits(10.0, &hits)).0;
    detect(&mut studio);
    assert_eq!(grid(&studio).tempo, 100.0);
    assert_eq!(studio.app.sample_hits().unwrap().len(), 32, "the soft hits are hits too");
    let strengths: Vec<f32> = studio.app.sample_hits().unwrap().iter().map(|(_, strength)| *strength).collect();
    assert!(strengths[2] > 2.0 * strengths[3], "and each hit has its strength: {strengths:?}");
}

#[test]
fn detect_finds_the_bass_drum_and_the_hats_of_a_drum_loop_and_takes_the_bass_drum_for_the_beat() {
    // Four bars at 100 beats a minute: a bass drum on each beat, which is a low tone and no
    // noise, and a soft hat half way to the next beat.
    let beat = 28_800;
    let mut wave = drum_hits(9.6, &(0..16).map(|n| (0.3 + 0.6 * n as f64, 0.2)).collect::<Vec<_>>());
    for (i, frame) in wave.iter_mut().enumerate() {
        let since = (i % beat) as f32 / 48_000.0;
        *frame += 0.7 * (TAU * (50.0 + 70.0 * (-30.0 * since).exp()) * since).sin() * (-9.0 * since).exp();
    }
    let mut studio = editing(&wave).0;
    detect(&mut studio);
    assert_eq!(studio.app.status, "Found 100.00 beats a minute and 16 beats: steady");
    assert!(grid(&studio).first <= 48, "bar 1 starts on the first bass drum: {}", grid(&studio).first);

    let hits: Vec<u32> = studio.app.sample_hits().unwrap().iter().map(|(at, _)| *at).collect();
    assert_eq!(hits.len(), 32, "{hits:?}");
    for (n, at) in hits.iter().enumerate() {
        assert!((n as i64 * 14_400 - *at as i64).abs() <= 96, "hit {n} is at {at}");
    }
}

#[test]
fn detect_finds_a_steady_tempo_in_a_mix_with_more_in_it() {
    // Half a minute at 128 beats a minute: a bass drum on each beat, a snare on each second
    // beat, hats between the beats, and a bass line that changes its note at each bar.
    let (seconds, beat) = (30.0, 60.0 / 128.0);
    let drum = |n: usize| {
        if n % 2 == 1 {
            0.15
        } else if n % 4 == 2 {
            0.6
        } else {
            0.05
        }
    };
    let hits: Vec<(f64, f32)> = (0..127).map(|n| (n as f64 * beat / 2.0, drum(n))).collect();
    let mut wave = drum_hits(seconds, &hits);
    for (i, frame) in wave.iter_mut().enumerate() {
        let since = (i as f64 % (beat * 48_000.0)) as f32 / 48_000.0;
        *frame += 0.6 * (TAU * (50.0 + 70.0 * (-30.0 * since).exp()) * since).sin() * (-9.0 * since).exp();
        let hz = [110.0, 87.3, 130.8, 98.0][(i as f64 / (4.0 * beat * 48_000.0)) as usize % 4];
        *frame += 0.2 * (TAU * hz * i as f32 / 48_000.0).sin() + 0.1 * (TAU * hz * 3.0 * i as f32 / 48_000.0).sin();
    }
    let mut studio = editing(&wave).0;
    detect(&mut studio);
    // Not every beat that is found is on a hit to the millisecond. Four in five are enough.
    let found = grid(&studio);
    assert_eq!((found.tempo, found.found.len()), (128.0, 0), "{}", studio.app.status);
    assert!(found.first <= 96, "{}", found.first);
}

#[test]
fn the_grid_follows_the_beats_of_a_sound_whose_tempo_moves() {
    // A band that gets faster: from 100 beats a minute to about 125 in 12 seconds.
    let mut times = vec![0.0];
    while *times.last().unwrap() < 11.5 {
        let at = *times.last().unwrap();
        times.push(at + 60.0 / (100.0 + 25.0 * at / 12.0));
    }
    let hits: Vec<(f64, f32)> = times.iter().map(|at| (*at, 0.8)).collect();
    let mut studio = editing(&drum_hits(12.0, &hits)).0;
    detect(&mut studio);

    let found = grid(&studio);
    assert!(
        studio.app.status.ends_with("the grid follows the beats, because the tempo moves"),
        "{}",
        studio.app.status
    );
    assert_eq!(found.found.len(), times.len(), "a beat for each hit");
    for (beat, at) in found.found.iter().zip(&times) {
        assert!((*beat as f64 - at * 48_000.0).abs() <= 48.0, "the beat at {at} s is at frame {beat}");
    }
    // The lines of the grid are those beats.
    assert_eq!(beats(&studio).len(), times.len());
    assert_eq!(beats(&studio)[1], (1, found.found[1] as usize));
}

#[test]
fn detect_says_so_when_a_sound_has_no_beat() {
    let mut studio = editing(&sine(220.0, 96_000)).0;
    detect(&mut studio);
    assert!(studio.app.sample_grid().is_none());
    assert_eq!(
        studio.app.status,
        "No beat was found in the sample. Select a number of bars, and set the tempo from them"
    );
    assert_eq!(studio.app.undo_label(), Some("Load take.wav into Sample player"), "nothing was changed");
}

#[test]
fn detect_is_stopped_and_then_changes_nothing() {
    let mut studio = editing(&drum_hits(8.0, &on_the_beat(120.0, 8.0))).0;
    studio.run(Action::DetectBeats);
    studio.run(Action::StopDetect);
    assert_eq!(studio.app.status, "Stopped looking for the beats");
    assert!(!studio.app.detecting());
    studio.app.wait();
    assert!(studio.app.sample_grid().is_none(), "what the thread found is not used");
}

#[test]
fn detect_keeps_the_number_of_beats_in_a_bar_that_the_sample_has() {
    let mut studio = editing(&drum_hits(8.0, &on_the_beat(120.0, 8.0))).0;
    tempo(&mut studio, 77.0);
    studio.run(Action::SetSampleBeats(3));
    detect(&mut studio);
    assert_eq!((grid(&studio).tempo, grid(&studio).beats), (120.0, 3));
}

#[test]
fn a_selection_snaps_to_the_hits_of_the_sound() {
    let mut studio = editing(&drum_hits(4.0, &[(0.5, 0.8), (1.3, 0.8), (2.9, 0.8)])).0;
    // The hits are looked for when the snap needs them.
    studio.run(Action::SetSampleSnap(SnapTo::Hits));
    assert!(!studio.app.detecting(), "this is no search for the tempo");
    studio.app.wait();
    assert!(studio.app.sample_grid().is_none(), "and it gives the sample no tempo");
    let hits: Vec<u32> = studio.app.sample_hits().unwrap().iter().map(|(at, _)| *at).collect();
    assert_eq!(hits.len(), 3);

    studio.run(Action::SelectInSample { from: 30_000, to: 130_000 });
    let selection = studio.app.view.sample.as_ref().unwrap().selection;
    assert_eq!(selection, (hits[0] as usize, hits[2] as usize));
    assert!(selection.0.abs_diff(24_000) <= 48 && selection.1.abs_diff(139_200) <= 48);

    // An edit makes a new sound: its hits are looked for again. What is before the second
    // hit is cut off: the selection snaps to that hit.
    studio.run(Action::SelectInSample { from: 48_000, to: 192_000 });
    studio.run(Action::Sample(SampleEdit::Trim));
    assert!(studio.app.sample_hits().is_none());
    studio.app.wait();
    let hits: Vec<u32> = studio.app.sample_hits().unwrap().iter().map(|(at, _)| *at).collect();
    assert!(hits.len() == 2 && hits[0] == 0 && hits[1].abs_diff(76_800) <= 48, "{hits:?}");
}

#[test]
fn a_grid_is_made_steady_or_follows_its_beats_and_a_beat_is_moved() {
    let mut studio = two_seconds();
    tempo(&mut studio, 120.0);
    studio.run(Action::MoveSampleBeat { beat: 1, to: 30_000, done: true });
    assert_eq!(beats(&studio)[1], (1, 24_000), "a beat of a steady grid is not moved");

    studio.run(Action::SetSampleGridSteady(false));
    assert_eq!(grid(&studio).found, [0, 24_000, 48_000, 72_000, 96_000]);
    assert_eq!(studio.app.undo_label(), Some("Let grid of sample follow its beats"));

    studio.run(Action::MoveSampleBeat { beat: 1, to: 30_000, done: true });
    assert_eq!(grid(&studio).found, [0, 30_000, 48_000, 72_000, 96_000]);
    assert_eq!(studio.app.undo_label(), Some("Move beat of sample"));
    // A beat stays between the beats beside it.
    studio.run(Action::MoveSampleBeat { beat: 1, to: 60_000, done: true });
    assert_eq!(grid(&studio).found[1], 47_999);
    // The first beat of bar 1 moves with its beat.
    studio.run(Action::MoveSampleBeat { beat: 0, to: 500, done: true });
    assert_eq!((grid(&studio).first, beats(&studio)[0]), (500, (0, 500)));

    // Steady again: the steady row that is nearest to those beats.
    studio.run(Action::MoveSampleBeat { beat: 1, to: 24_500, done: true });
    studio.run(Action::SetSampleGridSteady(true));
    let steady = grid(&studio);
    assert!(steady.found.is_empty());
    assert!((steady.tempo - 120.0).abs() < 1.0 && steady.first < 600, "{steady:?}");
    assert_eq!(studio.app.undo_label(), Some("Make grid of sample steady"));
}

// ---- Stems

/// A stereo sample on the bench, in the editor, with no snap.
fn stereo_on_the_bench(left: &[f32], right: &[f32]) -> Studio {
    let mut studio = Studio::new();
    let path = wav_file(&studio, "song.wav", 32, &[left, right]);
    studio.run(Action::LoadToBench(path));
    studio.app.wait();
    studio.run(Action::SetSampleSnap(SnapTo::Off));
    studio
}

/// The names of the stems of the sample in the editor, and the sound of each: the left
/// channel, then the right.
fn stems(studio: &Studio) -> Vec<(String, Vec<f32>)> {
    studio.app.stem_sounds().into_iter().map(|(name, sound)| (name.to_string(), sound.data.clone())).collect()
}

fn make_stems(studio: &mut Studio, way: StemWay, whole: bool) {
    studio.run(Action::ShowStems(true));
    studio.run(Action::SetStemWay(way));
    studio.run(Action::SetStemsWhole(whole));
    studio.run(Action::MakeStems);
    studio.app.wait();
}

#[test]
fn a_stereo_sample_gets_a_stem_for_its_centre_and_a_stem_for_its_sides() {
    let mut studio = stereo_on_the_bench(&[0.5, 0.25, 0.0, -0.5], &[0.5, -0.25, 0.5, 0.0]);
    assert!(studio.app.stems_in_editor().is_empty());
    make_stems(&mut studio, StemWay::CentreAndSides, true);

    // The centre is what the two sides have in common. The sides are what is left of each.
    let made = stems(&studio);
    assert_eq!(made[0], ("centre".to_string(), vec![0.5, 0.0, 0.25, -0.25, 0.5, 0.0, 0.25, -0.25]));
    assert_eq!(made[1], ("sides".to_string(), vec![0.0, 0.25, -0.25, -0.25, 0.0, -0.25, 0.25, 0.25]));
    assert_eq!(made.len(), 2);
    // The two stems add up to the sample.
    let sum: Vec<f32> = made[0].1.iter().zip(&made[1].1).map(|(centre, sides)| centre + sides).collect();
    assert_eq!(sum, wave(&studio));

    assert_eq!(studio.app.status, "song.wav has 2 stems now, each a lane under it");
    assert_eq!(studio.app.undo_label(), Some("Make stems: centre and sides"));
    assert!(studio.app.view.stems.is_none(), "the dialog closes");
    // The editor has a lane for the sample, which is ticked, and one for each stem.
    let ticks: Vec<bool> = studio.app.view.sample.as_ref().unwrap().lanes.iter().map(|lane| lane.tick).collect();
    assert_eq!(ticks, [true, false, false]);

    studio.run(Action::TakeStemsOff(None));
    assert!(studio.app.stems_in_editor().is_empty());
    assert_eq!(studio.app.undo_label(), Some("Take stems off sample"));
    studio.run(Action::Undo);
    assert_eq!(stems(&studio).len(), 2);
}

#[test]
fn stems_of_the_selection_are_silent_outside_it() {
    let mut studio = stereo_on_the_bench(&[0.5, 0.5, 0.5, 0.5], &[0.5, 0.5, 0.5, 0.5]);
    studio.run(Action::SelectInSample { from: 1, to: 3 });
    make_stems(&mut studio, StemWay::CentreAndSides, false);
    assert_eq!(stems(&studio)[0].1, [0.0, 0.5, 0.5, 0.0, 0.0, 0.5, 0.5, 0.0]);
}

#[test]
fn stems_are_for_a_stereo_sample_on_the_bench() {
    let mut studio = on_the_bench(&ramp(100));
    make_stems(&mut studio, StemWay::CentreAndSides, true);
    assert_eq!(studio.app.status, "A sample with one channel has no centre and no sides");
    assert!(studio.app.stems_in_editor().is_empty() && studio.app.view.stems.is_some(), "the dialog stays");

    let mut studio = editing(&ramp(100)).0;
    studio.run(Action::ShowStems(true));
    assert_eq!(studio.app.status, "Stems are for a sample on the bench: load the file to the bench first");
    assert!(studio.app.view.stems.is_none());
}

#[test]
fn the_stems_of_a_bench_sample_are_in_temporary_files_and_are_saved_when_the_sample_is_kept() {
    let mut studio = stereo_on_the_bench(&ramp(100), &sine(440.0, 100));
    make_stems(&mut studio, StemWay::CentreAndSides, true);
    let made = stems(&studio);
    let file = |studio: &Studio, stem: usize| {
        studio.folder.join("bench").join(format!("{}.wav", studio.app.stems_in_editor()[stem].hash))
    };
    assert!(file(&studio, 0).exists() && file(&studio, 1).exists());

    // The question at the save counts the stems: three sounds of 100 frames, 2 channels, 4 bytes.
    let path = studio.folder.join("Song.noot");
    studio.run(Action::SaveAs(path.clone()));
    assert!(studio.app.dialog.clone().unwrap().text.ends_with("2.4 kB more."), "{:?}", studio.app.dialog);
    studio.run(Action::SaveBench { path: path.clone(), keep: true });
    studio.app.wait();

    // Another run of the program, with no temporary files: the stems are in the project file.
    let mut next = Studio::new();
    next.run(Action::Open(path));
    next.app.wait();
    next.run(Action::ShowSample(Place::Bench(next.app.doc().bench[0].id)));
    assert_eq!(stems(&next), made);
}

#[test]
fn hits_and_tones_puts_the_drum_hits_in_one_stem_and_a_held_note_in_the_other() {
    // A held note of 220 Hz, and a short burst of noise four times a second.
    let note: Vec<f32> = sine(220.0, 48_000).iter().map(|v| v * 0.6).collect();
    let mut seed = 1u32;
    let mut noise = || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) as f32 / (1 << 23) as f32 - 1.0
    };
    let bursts: Vec<f32> = (0..48_000).map(|i| if i % 12_000 < 240 { 0.6 * noise() } else { 0.0 }).collect();
    let mix: Vec<f32> = note.iter().zip(&bursts).map(|(note, burst)| note + burst).collect();
    let mut studio = on_the_bench(&mix);
    make_stems(&mut studio, StemWay::HitsAndTones, true);

    let made = stems(&studio);
    assert_eq!((made[0].0.as_str(), made[1].0.as_str(), made.len()), ("hits", "tones", 2));
    let (hits, tones) = (&made[0].1, &made[1].1);
    // The two stems add up to the sample.
    for frame in 0..48_000 {
        assert!((hits[frame] + tones[frame] - mix[frame]).abs() < 1e-4, "frame {frame}");
    }
    // How much of one sound is not in another, as a share of its energy.
    let energy = |wave: &[f32]| wave.iter().map(|v| (*v as f64).powi(2)).sum::<f64>();
    let missing = |has: &[f32], wanted: &[f32]| {
        let left: Vec<f32> = has.iter().zip(wanted).map(|(has, wanted)| wanted - has).collect();
        energy(&left) / energy(wanted)
    };
    assert!(missing(tones, &note) < 0.02, "the note is in the tones: {}", missing(tones, &note));
    assert!(missing(hits, &bursts) < 0.1, "the bursts are in the hits: {}", missing(hits, &bursts));
    assert_eq!(studio.app.status, "song.wav has 2 stems now, each a lane under it");
    assert_eq!(studio.app.undo_label(), Some("Make stems: hits and tones"));
    assert!(studio.app.stems_at_work().is_none());
}

#[test]
fn the_making_of_stems_says_how_far_it_is_and_can_be_stopped() {
    let mut studio = on_the_bench(&sine(220.0, 480_000));
    studio.run(Action::ShowStems(true));
    studio.run(Action::SetStemWay(StemWay::HitsAndTones));
    studio.run(Action::MakeStems);
    let (doing, done, _) = studio.app.stems_at_work().unwrap();
    assert_eq!(doing, "Making the hits and the tones of song.wav");
    assert!((0.0..1.0).contains(&done));
    // One at a time.
    studio.run(Action::MakeStems);
    assert_eq!(studio.app.status, "Wait, or stop this first: Making the hits and the tones of song.wav");

    studio.run(Action::StopStems);
    assert_eq!(studio.app.status, "Stopped: Making the hits and the tones of song.wav");
    studio.app.wait();
    assert!(studio.app.stems_in_editor().is_empty() && studio.app.stems_at_work().is_none());
    assert_eq!(studio.app.status, "Stopped: Making the hits and the tones of song.wav");
}

#[test]
fn a_sample_that_is_changed_while_its_stems_are_made_does_not_get_them() {
    let mut studio = stereo_on_the_bench(&ramp(100), &sine(440.0, 100));
    studio.run(Action::ShowStems(true));
    studio.run(Action::SetStemWay(StemWay::CentreAndSides));
    studio.run(Action::MakeStems);
    edit(&mut studio, SampleEdit::Reverse);
    studio.app.wait();
    assert!(studio.app.stems_in_editor().is_empty());
    assert_eq!(studio.app.status, "song.wav was changed in the meantime, so it did not get the stems");
}

/// Reads a file as a stem of the sample in the editor.
fn add_stem(studio: &mut Studio, name: &str, channels: &[&[f32]]) {
    let path = wav_file(studio, name, 32, channels);
    studio.run(Action::LoadStemFile(path));
    studio.app.wait();
}

/// A sample of 1000 frames on the bench, 0.000, 0.001 and so on, with two stems from files:
/// "drums" is the sample upside down, and "bass" is 0.5 at every frame.
fn with_two_stems() -> Studio {
    let mut studio = on_the_bench(&ramp(1000));
    let down: Vec<f32> = ramp(1000).iter().map(|v| -v).collect();
    add_stem(&mut studio, "drums.wav", &[&down]);
    add_stem(&mut studio, "bass.wav", &[&[0.5; 1000]]);
    studio
}

/// The sound of a lane of the sample in the editor: lane 0 is the sample itself, and lane 1
/// its first stem.
fn lane(studio: &Studio, lane: usize) -> Vec<f32> {
    if lane == 0 { wave(studio) } else { stems(studio)[lane - 1].1.clone() }
}

fn switch(studio: &mut Studio, lane: usize, switch: LaneSwitch) {
    studio.run(Action::SwitchLane { lane, switch });
}

fn ticks(studio: &Studio) -> Vec<bool> {
    studio.app.view.sample.as_ref().unwrap().lanes.iter().map(|lane| lane.tick).collect()
}

#[test]
fn each_stem_file_is_a_lane_and_a_file_of_the_same_name_takes_the_place_of_its_lane() {
    let mut studio = with_two_stems();
    let names: Vec<String> = stems(&studio).into_iter().map(|(name, _)| name).collect();
    assert_eq!(names, ["drums", "bass"], "a stem has the name of its file");
    assert_eq!(studio.app.status, "bass is a stem of song.wav now: a lane under it");
    assert_eq!(studio.app.undo_label(), Some("Add stem bass"));
    assert_eq!(ticks(&studio), [true, false, false], "the sample itself is ticked at first");

    add_stem(&mut studio, "drums.wav", &[&[0.125; 1000]]);
    assert_eq!(stems(&studio).len(), 2);
    assert_eq!(lane(&studio, 1)[..3], [0.125; 3]);

    // From the dialog, the file is chosen in the file list. The dialog stays for the next file.
    let path = wav_file(&studio, "voice.wav", 32, &[&[0.75; 1000]]);
    studio.run(Action::ShowStems(true));
    studio.run(Action::SetStemWay(StemWay::Files));
    studio.run(Action::MakeStems);
    assert_eq!(studio.app.picker.as_ref().map(|picker| &picker.purpose), Some(&Purpose::Stem));
    studio.run(Action::PickerChoose(path));
    studio.app.wait();
    assert_eq!((stems(&studio)[2].0.as_str(), studio.app.view.stems.is_some()), ("voice", true));
    studio.run(Action::Undo);

    // One stem is taken off. The lanes after it keep their switches.
    switch(&mut studio, 2, LaneSwitch::Tick);
    studio.run(Action::TakeStemsOff(Some(0)));
    assert_eq!(studio.app.undo_label(), Some("Take stem drums off sample"));
    assert_eq!((stems(&studio)[0].0.as_str(), ticks(&studio)), ("bass", vec![true, true]));
}

#[test]
fn a_stem_file_gets_the_channels_and_the_length_of_the_sample_and_must_be_about_as_long() {
    let mut studio = stereo_on_the_bench(&ramp(48_000), &ramp(48_000));
    // One channel becomes two. A file that is a little short gets silence at its end.
    add_stem(&mut studio, "voice.wav", &[&[0.25; 47_000]]);
    let voice = lane(&studio, 1);
    assert_eq!(voice.len(), 2 * 48_000);
    assert_eq!((voice[0], voice[46_999], voice[47_000], voice[48_000]), (0.25, 0.25, 0.0, 0.25));

    // A file that is a little long is cut off.
    add_stem(&mut studio, "bass.wav", &[&[0.5; 50_000], &[0.5; 50_000]]);
    assert_eq!(lane(&studio, 2).len(), 2 * 48_000);

    add_stem(&mut studio, "drums.wav", &[&[0.5; 24_000]]);
    assert_eq!(stems(&studio).len(), 2);
    let why = "No stem was made: drums.wav: it is 0.5 s long, and the sample is 1.0 s long. A stem file must be as \
               long as the sample";
    assert_eq!(studio.app.status, why);
}

#[test]
fn a_cut_and_a_paste_work_on_every_lane_so_that_the_lanes_stay_in_step() {
    let mut studio = with_two_stems();
    select(&mut studio, 100, 300);
    edit(&mut studio, SampleEdit::Cut);
    assert_eq!((lane(&studio, 0).len(), lane(&studio, 1).len(), lane(&studio, 2).len()), (800, 800, 800));
    assert_eq!((lane(&studio, 0)[100], lane(&studio, 1)[100]), (0.3, -0.3));
    assert_eq!(studio.app.undo_label(), Some("Cut from sample"));

    // What was cut from each lane goes back into that lane.
    select(&mut studio, 50, 50);
    edit(&mut studio, SampleEdit::Paste);
    assert_eq!((lane(&studio, 0).len(), lane(&studio, 1).len(), lane(&studio, 2).len()), (1000, 1000, 1000));
    assert_eq!((lane(&studio, 0)[50], lane(&studio, 1)[50], lane(&studio, 2)[50]), (0.1, -0.1, 0.5));

    // One undo takes the paste out of all lanes.
    studio.run(Action::Undo);
    assert_eq!((lane(&studio, 0).len(), lane(&studio, 1).len()), (800, 800));

    select(&mut studio, 0, 400);
    edit(&mut studio, SampleEdit::Trim);
    assert_eq!((lane(&studio, 0).len(), lane(&studio, 1).len(), lane(&studio, 2).len()), (400, 400, 400));
    edit(&mut studio, SampleEdit::Rate(24_000));
    assert_eq!((lane(&studio, 0).len(), lane(&studio, 1).len(), lane(&studio, 2).len()), (200, 200, 200));
    let rates: Vec<f64> = studio.app.stem_sounds().iter().map(|(_, sound)| sound.rate).collect();
    assert_eq!(rates, [24_000.0, 24_000.0]);
}

#[test]
fn what_is_pasted_from_a_sample_with_no_stems_is_silence_in_the_stems() {
    let (mut other, _) = editing(&[0.75; 100]);
    select(&mut other, 0, 100);
    edit(&mut other, SampleEdit::Copy);
    // The same program, with a sample on the bench that has a stem.
    let path = wav_file(&other, "song.wav", 32, &[&ramp(1000)]);
    other.run(Action::LoadToBench(path));
    other.app.wait();
    other.run(Action::SetSampleSnap(SnapTo::Off));
    add_stem(&mut other, "drums.wav", &[&[0.25; 1000]]);
    select(&mut other, 500, 500);
    edit(&mut other, SampleEdit::Paste);
    assert_eq!((lane(&other, 0).len(), lane(&other, 1).len()), (1100, 1100));
    assert_eq!(
        (lane(&other, 0)[500], lane(&other, 1)[499], lane(&other, 1)[500], lane(&other, 1)[600]),
        (0.75, 0.25, 0.0, 0.25)
    );
}

#[test]
fn an_edit_that_keeps_the_length_works_on_the_lanes_that_are_ticked() {
    let mut studio = with_two_stems();
    // At first the sample itself is ticked, and no stem.
    select(&mut studio, 0, 100);
    edit(&mut studio, SampleEdit::Silence);
    assert_eq!((lane(&studio, 0)[50], lane(&studio, 1)[50], lane(&studio, 2)[50]), (0.0, -0.05, 0.5));

    // Only the bass.
    switch(&mut studio, 0, LaneSwitch::Tick);
    switch(&mut studio, 2, LaneSwitch::Tick);
    let before = studio.app.sample_in_editor().unwrap().0.clone();
    select(&mut studio, 200, 300);
    edit(&mut studio, SampleEdit::Silence);
    assert_eq!((lane(&studio, 0)[250], lane(&studio, 1)[250], lane(&studio, 2)[250]), (0.25, -0.25, 0.0));
    assert_eq!(studio.app.sample_in_editor().unwrap().0, &before, "the sample itself is as it was");
    assert_eq!(studio.app.undo_label(), Some("Silence part of sample"));
    studio.run(Action::Undo);
    assert_eq!(lane(&studio, 2)[250], 0.5);

    // No lane.
    switch(&mut studio, 2, LaneSwitch::Tick);
    edit(&mut studio, SampleEdit::Reverse);
    assert_eq!(studio.app.status, "Tick a lane first: this edit works on the lanes that are ticked");
    assert_eq!(lane(&studio, 1)[250], -0.25);
}

#[test]
fn reset_takes_the_stems_off_when_they_no_longer_fit_the_sample() {
    let mut studio = with_two_stems();
    edit(&mut studio, SampleEdit::Reverse);
    studio.run(Action::ResetSample);
    assert_eq!(stems(&studio).len(), 2, "the sample is as long as it was");

    select(&mut studio, 0, 500);
    edit(&mut studio, SampleEdit::Trim);
    assert_eq!(lane(&studio, 1).len(), 500);
    studio.run(Action::ResetSample);
    assert_eq!((wave(&studio).len(), stems(&studio).len()), (1000, 0));
    assert_eq!(studio.app.status, "The stems were taken off: they do not fit the sample as it was loaded");
    studio.run(Action::Undo);
    assert_eq!((wave(&studio).len(), stems(&studio).len()), (500, 2), "one undo brings the stems back");
}

#[test]
fn the_switches_s_and_m_choose_the_lanes_that_are_heard() {
    let mut studio = with_two_stems();
    select(&mut studio, 100, 600);
    let heard = |studio: &mut Studio| {
        studio.run(Action::PlaySample);
        let first = studio.sound(16)[0];
        studio.run(Action::StopPreview);
        studio.sound(4800);
        first
    };
    let lit = |studio: &Studio| [0, 1, 2].map(|lane| studio.app.lane_heard(lane));
    assert_eq!((heard(&mut studio), lit(&studio)), (0.1, [true, true, true]), "the sample itself");

    switch(&mut studio, 2, LaneSwitch::Solo);
    assert_eq!((heard(&mut studio), lit(&studio)), (0.5, [false, false, true]), "the bass alone");
    switch(&mut studio, 1, LaneSwitch::Solo);
    assert_eq!((heard(&mut studio), lit(&studio)), (0.4, [false, true, true]), "the drums and the bass");
    switch(&mut studio, 1, LaneSwitch::Solo);
    switch(&mut studio, 2, LaneSwitch::Solo);

    // With a stem that is not to be heard, the other stems are heard: the sample has all of them in it.
    switch(&mut studio, 1, LaneSwitch::Mute);
    assert_eq!((heard(&mut studio), lit(&studio)), (0.5, [false, false, true]));
    switch(&mut studio, 2, LaneSwitch::Mute);
    assert_eq!((heard(&mut studio), lit(&studio)), (0.0, [false, false, false]), "silence");
}

#[test]
fn a_switch_changes_what_is_heard_from_where_the_playing_is() {
    let mut studio = with_two_stems();
    let hash = studio.app.sample_in_editor().unwrap().0.hash.clone();
    select(&mut studio, 100, 600);
    switch(&mut studio, 2, LaneSwitch::Solo);
    studio.run(Action::PlaySample);
    studio.sound(256);
    assert_eq!(studio.app.auditioning(), Some((&Audition::Editor(hash.clone()), 356)), "the place in the sample");

    switch(&mut studio, 2, LaneSwitch::Solo);
    assert_eq!(studio.app.auditioning(), Some((&Audition::Editor(hash.clone()), 356)), "it goes on from there");
    // It plays to the end of the selection, as before.
    studio.sound(200);
    assert_eq!(studio.app.auditioning(), Some((&Audition::Editor(hash), 556)));
    studio.sound(100);
    studio.app.tick();
    assert_eq!(studio.app.auditioning(), None);
}

#[test]
fn a_send_takes_each_piece_from_each_ticked_lane_and_names_it_by_its_lane() {
    let mut studio = with_two_stems();
    let player = studio.add_wired("noot.sampler");
    select(&mut studio, 500, 500);
    studio.run(Action::AddSlice);
    // The drums and the bass, and not the sample itself.
    switch(&mut studio, 0, LaneSwitch::Tick);
    switch(&mut studio, 1, LaneSwitch::Tick);
    switch(&mut studio, 2, LaneSwitch::Tick);
    studio.run(Action::ShowSend(true));
    let sending = studio.app.view.send.clone().unwrap();
    studio.run(Action::SetSend(Sending { to: SendTo::Module(player), fade: false, ..sending }));
    let plan = studio.app.send_plan().unwrap();
    let names: Vec<&str> = plan.pieces.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["song - drums - 1", "song - drums - 2", "song - bass - 1", "song - bass - 2"]);
    assert_eq!((plan.samples, plan.lanes.len()), (4, 2));

    studio.run(Action::SendNow);
    assert_eq!(studio.app.status, "The 2 slices of 2 lanes are in slots 1 to 4 of Sample player");
    assert_eq!(studio.app.undo_label(), Some("Send 2 slices of 2 lanes to Sample player"));
    let sound = |slot: usize| studio.app.sample(player, slot).unwrap().data.clone();
    assert_eq!((sound(0).len(), sound(1)[0], sound(2)[0], sound(3)[499]), (500, -0.5, 0.5, 0.5));

    // With no lane ticked there is nothing to send.
    switch(&mut studio, 1, LaneSwitch::Tick);
    switch(&mut studio, 2, LaneSwitch::Tick);
    studio.run(Action::ShowSend(true));
    studio.run(Action::SendNow);
    assert_eq!(studio.app.status, "Tick a lane first: a send takes its pieces from the lanes that are ticked");
}

#[test]
fn a_send_to_one_slot_of_a_beat_slicer_makes_one_sample_of_each_ticked_lane() {
    let mut studio = with_two_stems();
    let slicer = studio.add_wired("noot.slicer");
    select(&mut studio, 250, 250);
    studio.run(Action::AddSlice);
    switch(&mut studio, 1, LaneSwitch::Tick);
    studio.run(Action::ShowSend(true));
    let sending = studio.app.view.send.clone().unwrap();
    studio.run(Action::SetSend(Sending { to: SendTo::Module(slicer), one_slot: true, fade: false, ..sending }));
    assert_eq!(studio.app.send_plan().unwrap().samples, 2, "the sample itself and the drums");
    studio.run(Action::SendNow);

    let slots = &studio.app.doc().module(slicer).unwrap().samples;
    let slot = |slot: usize| slots[slot].clone().unwrap();
    assert_eq!((slot(0).name.as_str(), slot(1).name.as_str()), ("song - slices", "song - drums - slices"));
    assert_eq!((&slot(0).slices, &slot(1).slices), (&vec![250], &vec![250]));
    assert_eq!(studio.app.sample(slicer, 1).unwrap().data[999], -0.999);
}

#[test]
fn detect_looks_for_the_beats_in_the_selection_when_there_is_one() {
    // Six seconds at 120 beats a minute, and then six seconds at 150.
    let hits: Vec<(f64, f32)> = on_the_beat(120.0, 6.0)
        .into_iter()
        .chain(on_the_beat(150.0, 6.0).into_iter().map(|(at, loud)| (at + 6.0, loud)))
        .collect();
    let mut studio = editing(&drum_hits(12.0, &hits)).0;
    select(&mut studio, 288_000, 576_000);
    detect(&mut studio);
    let status = studio.app.status.clone();
    assert!(status.starts_with("Found 150.00 beats a minute and "), "{status}");
    assert!(status.ends_with(" beats, from the selection: steady"), "{status}");
    // The first beat of the selection is the first beat of bar 1.
    let found = grid(&studio);
    assert!(found.tempo == 150.0 && found.first.abs_diff(288_000) <= 48, "{found:?}");
    // The hits are those of the whole sample, for the snap.
    let hits = studio.app.sample_hits().unwrap();
    assert!(hits.iter().filter(|(at, _)| *at < 288_000).count() >= 11, "{} hits", hits.len());
}

#[test]
fn detect_looks_for_the_beats_in_the_stem_that_is_ticked_alone() {
    // The sample has a hit on each beat at 120, and its stem "drums" at 100.
    let mut studio = on_the_bench(&drum_hits(8.0, &on_the_beat(120.0, 8.0)));
    add_stem(&mut studio, "drums.wav", &[&drum_hits(8.0, &on_the_beat(100.0, 8.0))]);
    detect(&mut studio);
    assert_eq!(studio.app.status, "Found 120.00 beats a minute and 16 beats: steady", "only the sample is ticked");

    // With the sample and the stem ticked, it is still the sample.
    switch(&mut studio, 1, LaneSwitch::Tick);
    detect(&mut studio);
    assert_eq!(grid(&studio).tempo, 120.0);

    switch(&mut studio, 0, LaneSwitch::Tick);
    assert_eq!(ticks(&studio), [false, true]);
    detect(&mut studio);
    let status = studio.app.status.clone();
    assert!(status.starts_with("Found 100.00 beats a minute and "), "{status}");
    assert!(status.ends_with(" beats, from the lane drums: steady"), "{status}");
    assert_eq!(grid(&studio).tempo, 100.0);
}

// ---- Peak tables

#[test]
fn a_peak_table_gives_the_lowest_and_highest_value_of_any_stretch_of_a_sample() {
    // A wave with no pattern to it, so that every stretch has its own extremes.
    let mut seed = 7u32;
    let noise: Vec<f32> = (0..10_000)
        .map(|_| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) as f32 / (1 << 23) as f32 - 1.0
        })
        .collect();
    let (mut studio, _) = editing(&noise);
    let (hash, sound) = studio.app.sample_in_editor().map(|(slot, sound)| (slot.hash.clone(), sound.clone())).unwrap();
    let peaks = studio.app.peaks(&hash).unwrap();
    for stretch in [0..10_000, 100..5000, 300..400, 255..1025, 9000..10_000] {
        let lowest = noise[stretch.clone()].iter().copied().fold(f32::MAX, f32::min);
        let highest = noise[stretch.clone()].iter().copied().fold(f32::MIN, f32::max);
        assert_eq!(peaks.range(&sound, 0, stretch.clone()), (lowest, highest), "{stretch:?}");
    }
    assert_eq!(peaks.range(&sound, 0, 50..50), (0.0, 0.0), "nothing in no frames");
}
