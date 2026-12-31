//! The visualizers: modules that pass their sound on and draw it. These tests hold what
//! each picture is drawn from.

mod common;

use common::*;
use noot_app::visual::{
    self, LEVELS, LINE_LEVELS, LINES, OSCILLOSCOPE, RIDGE_POINTS, RIDGES, SPECTROGRAM, SPECTRUM, STEREO_SCOPE, SUNBURST,
};
use noot_app::{Action, BOX_SIZES, Selected};
use noot_doc::Id;
use noot_module_api::picture::{oscilloscope, ridges, spectrogram, spectrum, stereo_scope, sunburst};
use std::f32::consts::TAU;

const ALL: [&str; 6] = [OSCILLOSCOPE, SPECTRUM, SPECTROGRAM, STEREO_SCOPE, SUNBURST, RIDGES];
const HZ: f32 = RATE as f32;

/// A tone of this many Hz at this level, from the frame `from` on.
fn tone(hz: f32, level: f32, from: usize, frames: usize) -> Vec<f32> {
    (from..from + frames).map(|n| level * (n as f32 * hz / HZ * TAU).sin()).collect()
}

/// The same tone on both sides.
fn on_both_sides(hz: f32, level: f32, frames: usize) -> Vec<[f32; 2]> {
    tone(hz, level, 0, frames).into_iter().map(|x| [x; 2]).collect()
}

/// The sound card input, linked to a new module of this kind. The module is linked to the
/// output.
fn drawing(kind: &str) -> (Studio, Id) {
    let mut studio = Studio::new();
    let input = studio.add("noot.in");
    let picture = studio.add_wired(kind);
    studio.run(Action::AddLink { from: input, to: picture });
    studio.settle();
    (studio, picture)
}

fn set(studio: &mut Studio, module: Id, param: usize, value: f32) {
    studio.run(Action::SetParam { module, param, value, done: true });
}

/// Which band of a spectrum a frequency is in.
fn band_of(hz: f32, bands: usize) -> usize {
    (visual::place_of(hz) * bands as f32) as usize
}

fn loudest_band(levels: &[f32]) -> usize {
    (0..levels.len()).max_by(|a, b| levels[*a].total_cmp(&levels[*b])).unwrap()
}

/// True when the loudest band of a spectrum is the band of this frequency, or the one beside it.
fn loudest_at(levels: &[f32], hz: f32) -> bool {
    loudest_band(levels).abs_diff(band_of(hz, levels.len())) <= 1
}

// ---- What every visualizer does

#[test]
fn a_visualizer_passes_its_sound_on_as_it_came_in() {
    for kind in ALL {
        let (mut studio, _) = drawing(kind);
        let played = tone(440.0, 0.5, 0, 4096);
        assert_eq!(studio.with(&played), played, "{kind}");
    }
}

#[test]
fn the_program_keeps_the_latest_sound_of_a_visualizer_for_its_picture() {
    for kind in ALL {
        let (mut studio, picture) = drawing(kind);
        let played = tone(440.0, 0.5, 0, 4096);
        studio.with(&played);
        let kept = studio.app.picture(picture).unwrap();
        assert_eq!(kept.rate, HZ, "{kind}");
        let newest: Vec<f32> = kept.sound[kept.sound.len() - 4096..].iter().map(|[left, _]| *left).collect();
        assert_eq!(newest, played, "{kind}: the newest frame is the last");
    }
}

#[test]
fn no_more_than_two_seconds_of_sound_are_kept() {
    let (mut studio, picture) = drawing(OSCILLOSCOPE);
    studio.with(&tone(440.0, 0.5, 0, 3 * RATE));
    assert_eq!(studio.app.picture(picture).unwrap().sound.len(), 2 * RATE);
}

#[test]
fn a_visualizer_that_is_linked_to_nothing_after_it_still_draws_its_sound() {
    let mut studio = Studio::new();
    let (input, picture) = (studio.add("noot.in"), studio.add(SPECTRUM));
    studio.run(Action::AddLink { from: input, to: picture });
    studio.settle();
    studio.with(&tone(1000.0, 1.0, 0, RATE / 2));
    assert!(loudest_at(&studio.app.picture(picture).unwrap().levels, 1000.0));
}

#[test]
fn a_module_with_no_picture_keeps_no_sound_for_one() {
    let mut studio = Studio::new();
    let delay = studio.add_wired("noot.delay");
    studio.settle();
    assert!(!studio.app.has_picture("noot.delay") && studio.app.picture(delay).is_none());
    assert!(ALL.iter().all(|kind| studio.app.has_picture(kind)));
}

#[test]
fn the_picture_of_a_module_goes_when_the_module_is_deleted() {
    let (mut studio, picture) = drawing(OSCILLOSCOPE);
    studio.with(&tone(440.0, 0.5, 0, 4096));
    studio.run(Action::Select(Selected::Module(picture)));
    studio.run(Action::DeleteSelected);
    studio.settle();
    assert!(studio.app.picture(picture).is_none());
}

#[test]
fn the_visualizers_are_a_group_of_their_own_in_the_list_of_modules() {
    let studio = Studio::new();
    let group = |kind: &str| {
        let table = studio.app.kinds_to_add().into_iter().find(|table| table.descriptor.id.as_str() == kind).unwrap();
        noot_app::MODULE_GROUPS[noot_app::group_of(table)].1
    };
    assert!(ALL.iter().all(|kind| group(kind) == "Visualizers"));
    assert_eq!(group("noot.delay"), "Delay and reverb");
    assert!(noot_app::ADD_PAGES.contains(&"Visualizers"));
}

#[test]
fn every_visualizer_is_left_out_of_the_list_of_patterns_and_of_the_launcher_until_it_has_a_pattern() {
    let mut studio = Studio::new();
    let delay = studio.add("noot.delay");
    let listed = |studio: &Studio, id: Id| studio.app.listed_for_patterns(studio.app.doc().module(id).unwrap());
    assert!(listed(&studio, delay), "an effect has a use for patterns: they move its settings");
    for kind in ALL {
        let picture = studio.add(kind);
        assert!(!listed(&studio, picture), "{kind} has no use for patterns");
        assert!(!studio.app.launch_lanes().contains(&picture), "{kind} has no lane in the launcher");
        studio.run(Action::AddPattern(picture));
        assert!(listed(&studio, picture), "{kind} has a pattern now, and it is not hidden");
        assert!(studio.app.launch_lanes().contains(&picture));
    }
}

// ---- The size of the box

#[test]
fn the_box_of_a_visualizer_is_made_larger_and_smaller_within_limits() {
    let (mut studio, picture) = drawing(SPECTRUM);
    let size = |studio: &Studio| studio.app.doc().module(picture).unwrap().size;
    assert_eq!(size(&studio), [0.0, 0.0], "a new box is as large as the screen makes a new box of its kind");

    studio.run(Action::SizeModule { id: picture, size: [600.0, 400.0], done: true });
    assert_eq!(size(&studio), [600.0, 400.0]);
    studio.run(Action::SizeModule { id: picture, size: [10.0, 10.0], done: true });
    assert_eq!(size(&studio), BOX_SIZES[0], "no smaller than the box of another module");
    studio.run(Action::SizeModule { id: picture, size: [9000.0, 9000.0], done: true });
    assert_eq!(size(&studio), BOX_SIZES[1]);

    studio.keys(&["Ctrl+Z", "Ctrl+Z"]);
    assert_eq!(size(&studio), [600.0, 400.0], "each change is one step back");
}

#[test]
fn a_corner_that_is_dragged_is_one_step_to_undo() {
    let (mut studio, picture) = drawing(SPECTRUM);
    for (wide, done) in [(400.0, false), (450.0, false), (500.0, true)] {
        studio.run(Action::SizeModule { id: picture, size: [wide, 300.0], done });
    }
    assert_eq!(studio.app.doc().module(picture).unwrap().size, [500.0, 300.0]);
    studio.keys(&["Ctrl+Z"]);
    assert_eq!(studio.app.doc().module(picture).unwrap().size, [0.0, 0.0]);
}

#[test]
fn the_size_of_a_box_is_saved_with_the_project() {
    let (mut studio, picture) = drawing(SPECTROGRAM);
    studio.run(Action::SizeModule { id: picture, size: [640.0, 360.0], done: true });
    let path = studio.folder.join("pictures.noot");
    studio.run(Action::SaveAs(path.clone()));
    studio.app.wait();

    let mut later = Studio::in_folder(studio.folder.clone());
    later.run(Action::Open(path));
    later.app.wait();
    assert_eq!(later.app.doc().module(picture).unwrap().size, [640.0, 360.0]);
}

// ---- Spectrum

#[test]
fn the_spectrum_of_a_tone_at_full_level_reads_0_db_at_the_tone() {
    for hz in [50.0, 440.0, 1000.0, 5000.0, 15_000.0] {
        let levels = visual::spectrum(&on_both_sides(hz, 1.0, 16_384), HZ, 16_384, LEVELS, 0.0);
        assert_eq!(levels.len(), LEVELS);
        assert!(loudest_at(&levels, hz), "{hz} Hz: band {}", loudest_band(&levels));
        let reads = levels[loudest_band(&levels)];
        assert!(reads.abs() < 1.5, "{hz} Hz reads {reads} dB");
    }
    let levels = visual::spectrum(&on_both_sides(1000.0, 1.0, 16_384), HZ, 16_384, LEVELS, 0.0);
    for far in [250.0, 500.0, 2000.0, 4000.0] {
        assert!(levels[band_of(far, LEVELS)] < -80.0, "{far} Hz: {} dB", levels[band_of(far, LEVELS)]);
    }
}

#[test]
fn a_quieter_tone_reads_lower_and_a_tone_on_one_side_only_reads_3_db_lower() {
    let at_1000 = |sound: &[[f32; 2]]| visual::spectrum(sound, HZ, 8192, LEVELS, 0.0)[band_of(1000.0, LEVELS)];
    let quiet = at_1000(&on_both_sides(1000.0, 0.1, 8192));
    assert!((quiet + 20.0).abs() < 1.5, "a tenth of full level is -20 dB: {quiet}");
    let left_only: Vec<[f32; 2]> = on_both_sides(1000.0, 1.0, 8192).into_iter().map(|[left, _]| [left, 0.0]).collect();
    assert!((at_1000(&left_only) + 3.0).abs() < 1.5, "{}", at_1000(&left_only));
    // The two sides against each other are still a sound: the picture does not add them up.
    let against: Vec<[f32; 2]> = on_both_sides(1000.0, 1.0, 8192).into_iter().map(|[left, _]| [left, -left]).collect();
    assert!(at_1000(&against).abs() < 1.5, "{}", at_1000(&against));
}

#[test]
fn the_tilt_of_a_spectrum_lifts_each_octave_above_1_khz_and_lowers_each_octave_under_it() {
    let read = |hz: f32, tilt: f32| {
        visual::spectrum(&on_both_sides(hz, 1.0, 8192), HZ, 8192, LEVELS, tilt)[band_of(hz, LEVELS)]
    };
    for (hz, octaves) in [(250.0, -2.0), (1000.0, 0.0), (4000.0, 2.0)] {
        let lifted = read(hz, 4.5) - read(hz, 0.0);
        assert!((lifted - 4.5 * octaves).abs() < 0.2, "{hz} Hz is lifted by {lifted} dB");
    }
}

#[test]
fn silence_reads_the_lowest_level_and_a_sound_shorter_than_the_spectrum_needs_is_taken_as_it_is() {
    let silent = visual::spectrum(&vec![[0.0; 2]; 4096], HZ, 4096, LEVELS, 0.0);
    assert!(silent.iter().all(|level| *level == visual::SILENT));
    let short = visual::spectrum(&on_both_sides(1000.0, 1.0, 1000), HZ, 4096, LEVELS, 0.0);
    assert!(loudest_at(&short, 1000.0));
    assert!(visual::spectrum(&[], HZ, 4096, LEVELS, 0.0).iter().all(|level| *level == visual::SILENT));
}

#[test]
fn more_detail_tells_two_low_notes_apart() {
    // 50 Hz and 70 Hz together. The picture has a gap between them only when it is fine enough.
    let both: Vec<f32> = tone(50.0, 0.5, 0, RATE).iter().zip(tone(70.0, 0.5, 0, RATE)).map(|(a, b)| a + b).collect();
    let gap = |detail: f32| {
        let (mut studio, picture) = drawing(SPECTRUM);
        set(&mut studio, picture, spectrum::TILT, 0.0);
        set(&mut studio, picture, spectrum::DETAIL, detail);
        studio.with(&both);
        let levels = &studio.app.picture(picture).unwrap().levels;
        levels[band_of(50.0, LEVELS)].min(levels[band_of(70.0, LEVELS)]) - levels[band_of(60.0, LEVELS)]
    };
    let (low, high) = (gap(0.0), gap(2.0));
    assert!(low < 6.0 && high > 20.0, "the gap is {low} dB with low detail and {high} dB with high detail");
}

#[test]
fn the_picture_of_a_spectrum_falls_back_as_fast_as_fall_says() {
    let falls_in_a_fifth_of_a_second = |fall: f32| {
        let (mut studio, picture) = drawing(SPECTRUM);
        set(&mut studio, picture, spectrum::FALL, fall);
        studio.with(&tone(1000.0, 1.0, 0, RATE / 2));
        let level = |studio: &Studio| studio.app.picture(picture).unwrap().levels[band_of(1000.0, LEVELS)];
        // The tone is over. First it leaves what the spectrum is worked out from.
        studio.with(&vec![0.0; RATE / 2]);
        let before = level(&studio);
        studio.with(&vec![0.0; RATE / 5]);
        before - level(&studio)
    };
    let (slow, fast) = (falls_in_a_fifth_of_a_second(12.0), falls_in_a_fifth_of_a_second(60.0));
    assert!((slow - 2.4).abs() < 0.1, "12 dB a second: {slow} dB");
    assert!((fast - 12.0).abs() < 0.1, "60 dB a second: {fast} dB");
}

#[test]
fn the_peaks_of_a_spectrum_stay_at_the_highest_level_until_they_are_turned_off() {
    let (mut studio, picture) = drawing(SPECTRUM);
    set(&mut studio, picture, spectrum::TILT, 0.0);
    studio.with(&tone(1000.0, 1.0, 0, RATE / 2));
    assert!(studio.app.picture(picture).unwrap().highest.is_empty(), "a new spectrum keeps no peaks");

    set(&mut studio, picture, spectrum::PEAKS, 1.0);
    studio.with(&tone(1000.0, 1.0, 0, RATE / 2));
    studio.with(&tone(3000.0, 0.1, 0, RATE));
    let seen = studio.app.picture(picture).unwrap();
    assert!(seen.highest[band_of(1000.0, LEVELS)].abs() < 1.5, "the tone that is over is still in the peaks");
    assert!((seen.highest[band_of(3000.0, LEVELS)] + 20.0).abs() < 1.5);
    assert!(seen.levels[band_of(1000.0, LEVELS)] < -15.0, "and has fallen in the picture");

    set(&mut studio, picture, spectrum::PEAKS, 0.0);
    studio.with(&tone(3000.0, 0.1, 0, 4096));
    assert!(studio.app.picture(picture).unwrap().highest.is_empty());
}

#[test]
fn freeze_keeps_a_picture_as_it_is() {
    let (mut studio, picture) = drawing(SPECTRUM);
    studio.with(&tone(1000.0, 1.0, 0, RATE / 2));
    let before = studio.app.picture(picture).unwrap().levels.clone();
    set(&mut studio, picture, spectrum::FREEZE, 1.0);
    studio.with(&tone(3000.0, 1.0, 0, RATE / 2));
    assert_eq!(studio.app.picture(picture).unwrap().levels, before);

    set(&mut studio, picture, spectrum::FREEZE, 0.0);
    studio.with(&tone(3000.0, 1.0, 0, RATE / 2));
    assert!(loudest_at(&studio.app.picture(picture).unwrap().levels, 3000.0));
}

#[test]
fn each_of_the_four_tools_has_a_freeze_that_keeps_the_sound_of_its_picture() {
    let tools = [
        (OSCILLOSCOPE, oscilloscope::FREEZE),
        (SPECTRUM, spectrum::FREEZE),
        (SPECTROGRAM, spectrogram::FREEZE),
        (STEREO_SCOPE, stereo_scope::FREEZE),
    ];
    for (kind, freeze) in tools {
        let (mut studio, picture) = drawing(kind);
        studio.with(&tone(1000.0, 1.0, 0, 4096));
        let kept = |studio: &Studio| {
            let picture = studio.app.picture(picture).unwrap();
            (picture.sound.clone(), picture.lines.clone())
        };
        let before = kept(&studio);
        set(&mut studio, picture, freeze, 1.0);
        studio.with(&tone(3000.0, 0.5, 0, RATE));
        assert!(kept(&studio) == before, "{kind}");
    }
}

// ---- Oscilloscope

#[test]
fn with_the_trigger_off_an_oscilloscope_shows_the_newest_sound() {
    let sound = on_both_sides(440.0, 0.5, 4800);
    assert_eq!(visual::trace_start(&sound, 960, oscilloscope::OFF, 0.0, HZ), 3840.0);
}

#[test]
fn a_rising_trigger_starts_the_picture_where_the_wave_goes_up_through_the_level() {
    // The length of the sound is not a whole number of turns, so the newest sound starts anywhere.
    for (frames, level) in [(4800, 0.0), (4811, 0.0), (4833, 0.25), (4877, -0.4)] {
        let sound = on_both_sides(440.0, 0.5, frames);
        let start = visual::trace_start(&sound, 960, oscilloscope::RISING, level, HZ);
        let (before, after) = (sound[start.floor() as usize][0], sound[start.ceil() as usize][0]);
        assert!(before <= level && after >= level && after > before, "{frames}: {before} to {after} through {level}");
        assert!(start + 960.0 <= frames as f32, "the whole picture is of sound that there is");
        assert!(frames as f32 - 960.0 - start < HZ / 440.0 + 1.0, "and no older than one turn of the wave");
    }
}

#[test]
fn a_falling_trigger_starts_the_picture_where_the_wave_goes_down_through_the_level() {
    let sound = on_both_sides(440.0, 0.5, 4811);
    let start = visual::trace_start(&sound, 960, oscilloscope::FALLING, 0.1, HZ);
    let (before, after) = (sound[start.floor() as usize][0], sound[start.ceil() as usize][0]);
    assert!(before >= 0.1 && after <= 0.1 && after < before, "{before} to {after}");
}

#[test]
fn the_trigger_says_where_between_two_frames_the_wave_is_at_the_level() {
    // A tone whose turn is not a whole number of frames stands still all the same: from one
    // picture to the next, the start moves on by whole turns.
    let turn = HZ / 441.0;
    let starts: Vec<f32> = (0..20)
        .map(|shot| {
            let sound: Vec<[f32; 2]> = tone(441.0, 0.5, 0, 4800 + shot * 37).into_iter().map(|x| [x; 2]).collect();
            visual::trace_start(&sound, 960, oscilloscope::RISING, 0.0, HZ)
        })
        .collect();
    for start in starts {
        let turns = start / turn;
        assert!((turns - turns.round()).abs() * turn < 0.02, "{start} is {turns} turns from the start of the tone");
    }
}

#[test]
fn a_trigger_that_finds_nothing_shows_the_newest_sound() {
    let quiet = on_both_sides(440.0, 0.1, 4800);
    assert_eq!(
        visual::trace_start(&quiet, 960, oscilloscope::RISING, 0.5, HZ),
        3840.0,
        "the wave never gets to the level"
    );
    let short = on_both_sides(440.0, 0.5, 100);
    assert_eq!(visual::trace_start(&short, 960, oscilloscope::RISING, 0.0, HZ), 0.0, "less sound than a picture");
}

#[test]
fn the_trigger_goes_by_both_sides_together() {
    // The left side goes up through 0 at frame 100, the right side is steady.
    let sound: Vec<[f32; 2]> = (0..200).map(|n| [(n as f32 - 100.0) / 100.0, 0.5]).collect();
    let start = visual::trace_start(&sound, 50, oscilloscope::RISING, 0.0, HZ);
    assert!((start - 50.0).abs() < 0.01, "together they are at 0 where the left is at -0.5: {start}");
}

#[test]
fn a_wave_with_more_frames_than_columns_is_drawn_as_its_lowest_and_highest_in_each_column() {
    let wave = [0.0, 0.5, -0.25, 1.0, 0.75, 0.5, -1.0, 0.0];
    assert_eq!(visual::folded(&wave, 2), vec![[-0.25, 1.0], [-1.0, 0.75]]);
    assert_eq!(visual::folded(&wave, 4), vec![[0.0, 0.5], [-0.25, 1.0], [0.5, 0.75], [-1.0, 0.0]]);
    assert_eq!(visual::folded(&[], 4), Vec::<[f32; 2]>::new());
    assert_eq!(visual::folded(&[0.5], 3), vec![[0.5, 0.5]; 3], "fewer frames than columns: each column has a frame");
}

// ---- Stereo scope

#[test]
fn two_sides_that_are_the_same_are_alike_and_two_that_work_against_each_other_are_not() {
    let mono = on_both_sides(440.0, 0.5, 4800);
    let against: Vec<[f32; 2]> = mono.iter().map(|[left, _]| [*left, -left]).collect();
    // A quarter of a turn apart: the two have nothing in common.
    let apart: Vec<[f32; 2]> =
        (0..4800).map(|n| [(n as f32 * 440.0 / HZ * TAU).sin(), (n as f32 * 440.0 / HZ * TAU).cos()]).collect();
    assert!((visual::correlation(&mono) - 1.0).abs() < 1e-4);
    assert!((visual::correlation(&against) + 1.0).abs() < 1e-4);
    assert!(visual::correlation(&apart).abs() < 0.01);
    assert_eq!(visual::correlation(&vec![[0.0; 2]; 100]), 0.0, "silence is neither");
    let quiet_right: Vec<[f32; 2]> = mono.iter().map(|[left, right]| [*left, right * 0.1]).collect();
    assert!((visual::correlation(&quiet_right) - 1.0).abs() < 1e-4, "how loud a side is does not matter");
}

#[test]
fn the_balance_says_which_side_is_louder() {
    let mono = on_both_sides(440.0, 0.5, 4800);
    let only = |side: usize| -> Vec<[f32; 2]> {
        mono.iter().map(|frame| if side == 0 { [frame[0], 0.0] } else { [0.0, frame[1]] }).collect()
    };
    assert_eq!(visual::balance(&mono), 0.0);
    assert_eq!((visual::balance(&only(0)), visual::balance(&only(1))), (-1.0, 1.0));
    let right_louder: Vec<[f32; 2]> = mono.iter().map(|[left, right]| [left * 0.5, *right]).collect();
    assert!((visual::balance(&right_louder) - 0.6).abs() < 1e-4, "{}", visual::balance(&right_louder));
    assert_eq!(visual::balance(&[]), 0.0);
}

#[test]
fn a_dot_of_the_stereo_scope_is_where_its_moment_is_between_the_two_sides() {
    // Centre and sides: a sound in the middle goes straight up and down.
    assert_eq!(visual::dot_of([0.5, 0.5], true), [0.0, 0.5]);
    assert_eq!(visual::dot_of([-0.5, -0.5], true), [0.0, -0.5]);
    // A sound on one side only goes up towards that side.
    assert_eq!(visual::dot_of([1.0, 0.0], true), [-0.5, 0.5]);
    assert_eq!(visual::dot_of([0.0, 1.0], true), [0.5, 0.5]);
    // Two sides that work against each other lie flat: added to one, they are silent.
    assert_eq!(visual::dot_of([0.5, -0.5], true), [-0.5, 0.0]);

    // Left and right: the left side goes across and the right side goes up.
    assert_eq!(visual::dot_of([0.25, -0.75], false), [0.25, -0.75]);
}

// ---- Spectrogram

#[test]
fn a_spectrogram_gets_its_lines_at_an_even_pace_and_keeps_as_many_as_it_is_wide() {
    let (mut studio, picture) = drawing(SPECTROGRAM);
    set(&mut studio, picture, spectrogram::TIME, 1000.0);
    let lines = |studio: &Studio| studio.app.picture(picture).unwrap().lines.len();
    // The first chunk takes the new time in.
    studio.with(&[0.0; 1024]);
    let before = lines(&studio);
    studio.with(&tone(1000.0, 1.0, 0, RATE / 2));
    let added = lines(&studio) - before;
    assert!(added.abs_diff(LINES / 2) <= 1, "half the picture in half its time: {added} lines after {before}");
    assert!(studio.app.picture(picture).unwrap().lines.iter().all(|line| line.len() == LINE_LEVELS));

    studio.with(&tone(1000.0, 1.0, 0, RATE));
    assert_eq!(studio.app.picture(picture).unwrap().lines.len(), LINES);
}

#[test]
fn a_longer_time_gives_a_spectrogram_fewer_lines_a_second() {
    let (mut studio, picture) = drawing(SPECTROGRAM);
    set(&mut studio, picture, spectrogram::TIME, 8000.0);
    let lines = |studio: &Studio| studio.app.picture(picture).unwrap().lines.len();
    let before = lines(&studio);
    studio.with(&tone(1000.0, 1.0, 0, RATE));
    assert!((lines(&studio) - before).abs_diff(LINES / 8) <= 1, "an eighth of the picture in a second");
}

#[test]
fn each_line_of_a_spectrogram_is_the_spectrum_of_its_moment() {
    let (mut studio, picture) = drawing(SPECTROGRAM);
    set(&mut studio, picture, spectrogram::TIME, 1000.0);
    // A low tone for half a second, then a high one.
    studio.with(&[tone(200.0, 1.0, 0, RATE / 2), tone(5000.0, 1.0, 0, RATE / 2)].concat());
    let lines = &studio.app.picture(picture).unwrap().lines;
    let (early, newest) = (&lines[LINES / 4], lines.back().unwrap());
    assert!(loudest_at(early, 200.0) && loudest_at(newest, 5000.0));
    assert!(newest[loudest_band(newest)].abs() < 1.5 && newest[band_of(200.0, LINE_LEVELS)] < -60.0);
}

#[test]
fn more_detail_tells_two_low_notes_apart_in_a_spectrogram_too() {
    // 45 Hz and 75 Hz together, and the gap between them in the newest column.
    let both: Vec<f32> = tone(45.0, 0.5, 0, RATE).iter().zip(tone(75.0, 0.5, 0, RATE)).map(|(a, b)| a + b).collect();
    let gap = |detail: f32| {
        let (mut studio, picture) = drawing(SPECTROGRAM);
        set(&mut studio, picture, spectrogram::DETAIL, detail);
        studio.with(&both);
        let newest = studio.app.picture(picture).unwrap().lines.back().unwrap().clone();
        newest[band_of(45.0, LINE_LEVELS)].min(newest[band_of(75.0, LINE_LEVELS)]) - newest[band_of(58.0, LINE_LEVELS)]
    };
    let (low, high) = (gap(0.0), gap(2.0));
    assert!(low < 6.0 && high > 20.0, "the gap is {low} dB with low detail and {high} dB with high detail");
}

// ---- Sunburst

#[test]
fn the_sunburst_has_as_many_rays_as_it_is_set_to_and_the_loudest_is_at_the_tone() {
    let (mut studio, picture) = drawing(SUNBURST);
    for rays in [12, 60, 120] {
        set(&mut studio, picture, sunburst::RAYS, rays as f32);
        studio.with(&tone(1000.0, 1.0, 0, RATE / 4));
        let levels = &studio.app.picture(picture).unwrap().levels;
        assert_eq!(levels.len(), rays);
        assert!(loudest_at(levels, 1000.0), "{rays} rays");
    }
}

#[test]
fn the_ring_of_the_sunburst_beats_with_the_low_end_only() {
    let pulse_of = |hz: f32, level: f32| {
        let (mut studio, picture) = drawing(SUNBURST);
        studio.with(&tone(hz, level, 0, RATE / 4));
        studio.app.picture(picture).unwrap().pulse
    };
    assert!(pulse_of(60.0, 1.0) > 0.95, "a low tone at full level: {}", pulse_of(60.0, 1.0));
    assert!(
        (pulse_of(60.0, 0.126) - 0.5).abs() < 0.06,
        "18 dB under full level is half way: {}",
        pulse_of(60.0, 0.126)
    );
    assert_eq!(pulse_of(2000.0, 1.0), 0.0, "a high tone does not move the ring");
}

#[test]
fn the_pulse_of_the_sunburst_dies_away_in_a_quarter_of_a_second() {
    let (mut studio, picture) = drawing(SUNBURST);
    studio.with(&tone(60.0, 1.0, 0, RATE / 4));
    // The low tone is out of what the rays are worked out from after 4096 frames.
    studio.with(&vec![0.0; 8192]);
    let soon = studio.app.picture(picture).unwrap().pulse;
    studio.with(&vec![0.0; RATE / 4]);
    assert!(soon > 0.3 && soon < 0.95, "{soon}");
    assert_eq!(studio.app.picture(picture).unwrap().pulse, 0.0);
}

#[test]
fn the_rays_of_the_sunburst_get_shorter_as_fast_as_fall_says() {
    let falls_in_a_fifth_of_a_second = |fall: f32| {
        let (mut studio, picture) = drawing(SUNBURST);
        set(&mut studio, picture, sunburst::FALL, fall);
        studio.with(&tone(1000.0, 1.0, 0, RATE / 4));
        let level = |studio: &Studio| studio.app.picture(picture).unwrap().levels[band_of(1000.0, 60)];
        // The tone is over. First it leaves what the rays are worked out from.
        studio.with(&vec![0.0; RATE / 4]);
        let before = level(&studio);
        studio.with(&vec![0.0; RATE / 5]);
        before - level(&studio)
    };
    let (slow, fast) = (falls_in_a_fifth_of_a_second(10.0), falls_in_a_fifth_of_a_second(60.0));
    assert!((slow - 2.0).abs() < 0.1, "10 dB a second: {slow} dB");
    assert!((fast - 12.0).abs() < 0.1, "60 dB a second: {fast} dB");
}

#[test]
fn the_sunburst_turns_as_fast_as_its_rate_says() {
    let (mut studio, picture) = drawing(SUNBURST);
    let turned = |studio: &Studio| studio.app.picture(picture).unwrap().turned;
    set(&mut studio, picture, sunburst::RATE, 0.0);
    studio.with(&vec![0.0; RATE]);
    let still = turned(&studio);
    studio.with(&vec![0.0; RATE]);
    assert_eq!(turned(&studio), still, "at 0 it stands still");

    set(&mut studio, picture, sunburst::RATE, 0.25);
    studio.with(&vec![0.0; RATE]);
    assert!(
        (turned(&studio) - still - 0.25).abs() < 0.01,
        "a quarter of a turn in a second: {}",
        turned(&studio) - still
    );
}

// ---- Ridges

#[test]
fn the_ridges_get_a_line_for_each_part_of_their_time_and_keep_as_many_as_they_are_set_to() {
    let (mut studio, picture) = drawing(RIDGES);
    set(&mut studio, picture, ridges::LINES, 8.0);
    set(&mut studio, picture, ridges::TIME, 2000.0);
    studio.with(&tone(1000.0, 1.0, 0, RATE));
    let lines = &studio.app.picture(picture).unwrap().lines;
    assert_eq!(lines.len(), 4, "half the lines in half the time");
    assert!(lines.iter().all(|line| line.len() == RIDGE_POINTS));
    assert!(loudest_at(lines.back().unwrap(), 1000.0), "a line is a spectrum");

    studio.with(&tone(1000.0, 1.0, 0, 3 * RATE));
    assert_eq!(studio.app.picture(picture).unwrap().lines.len(), 8);
}

#[test]
fn the_ridges_can_show_the_wave_of_each_moment_from_where_it_goes_up() {
    let (mut studio, picture) = drawing(RIDGES);
    set(&mut studio, picture, ridges::LINES, 8.0);
    set(&mut studio, picture, ridges::TIME, 2000.0);
    studio.with(&tone(1000.0, 1.0, 0, RATE));
    set(&mut studio, picture, ridges::SHOW, ridges::WAVE);
    studio.with(&tone(250.0, 0.8, 0, RATE / 2));
    let lines = &studio.app.picture(picture).unwrap().lines;
    assert_eq!(lines.len(), 2, "the lines of the spectrum are gone: the picture starts again");
    for line in lines {
        // Four frames to a point, so a turn of 192 frames is 48 points: two turns to a line.
        assert!(line[0].abs() < 0.15 && line[11] > 0.7 && line[35] < -0.7 && line[59] > 0.7, "{line:?}");
        assert!(line.iter().all(|point| point.abs() <= 0.8));
    }
}
