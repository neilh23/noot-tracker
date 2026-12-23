//! The sample editor: selecting, the edits, loop points, and undo through the versions of a sample.

mod common;

use common::*;
use noot_app::{Action, Audition, Pick, Purpose, SampleEdit};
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
    studio.run(Action::SetSampleSnap(false));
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
    let view = studio.app.view.sample.clone().unwrap();
    assert_eq!((view.module, view.slot, view.selection, view.shown), (player, 0, (0, 0), (0, 100)));
    let (slot, sound) = studio.app.sample_in_editor().unwrap();
    assert_eq!((slot.name.as_str(), sound.frames(), sound.rate, sound.bits), ("take.wav", 100, 48_000.0, 32));

    studio.run(Action::CloseSample);
    studio.run(Action::EditSample { module: player, slot: 1 });
    assert_eq!(studio.app.view.sample, None);
    assert_eq!(studio.app.status, "There is no sample in that slot to edit");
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
    let quiet = [[0.5; 4], [0.25, 0.125, 0.25, 0.125], [0.5; 4], [0.0; 4]].concat();
    let mut studio = two_slices_of_four_selected(&quiet);
    edit(&mut studio, SampleEdit::Normalise);
    let loud = [0.966, 0.483, 0.966, 0.483];
    assert_eq!(wave(&studio), [[0.5; 4], loud, [0.5; 4], [0.0; 4]].concat());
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
    let (mut studio, _) = editing(&[0.1, -0.5, 0.25]);
    edit(&mut studio, SampleEdit::Normalise);
    let loudest = wave(&studio);
    assert!((loudest[1] + 0.966).abs() < 1e-6, "0.3 dB below full level: {}", loudest[1]);
    assert!((loudest[0] - 0.1932).abs() < 1e-6 && (loudest[2] - 0.483).abs() < 1e-6, "the rest by as much");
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
    studio.run(Action::SetSampleSnap(true));
    select(&mut studio, 140, 360);
    assert_eq!(selection(&studio), (150, 350));
    select(&mut studio, 5, 990);
    assert_eq!(selection(&studio), (0, 1000), "the two ends of the sample count as crossings");

    studio.run(Action::SetSampleSnap(false));
    select(&mut studio, 140, 360);
    assert_eq!(selection(&studio), (140, 360));
}

#[test]
fn a_frame_stays_where_it_is_when_no_crossing_is_near() {
    let (mut studio, _) = editing(&[0.5; 48_000]);
    studio.run(Action::SetSampleSnap(true));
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
    studio.keys(&["Shift+Space"]);
    let sound = studio.sound(256);
    assert_eq!((sound[0], sound[99], sound[100]), (0.1, 0.199, 0.0), "the selected frames and no more");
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
    studio.run(Action::CloseSample);
    assert_eq!(studio.app.auditioning(), None);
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
