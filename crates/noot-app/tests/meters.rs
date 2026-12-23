//! The meters of what the sound card is sent: loudness, true peak, spectrum, the stereo
//! picture, levels and clipping.

use noot_app::{Analysis, BARS};
use std::f32::consts::TAU;

const RATE: usize = 48_000;

/// A tone on both sides, left and right samples in turn. `level` is in dB below full level.
fn tone(hz: f32, level: f32, seconds: f32) -> Vec<f32> {
    sides(hz, 10f32.powf(level / 20.0), 1.0, seconds)
}

/// A tone at `level` on the left, and the same tone times `right` on the right.
fn sides(hz: f32, level: f32, right: f32, seconds: f32) -> Vec<f32> {
    let wave = (0..(seconds * RATE as f32) as usize).map(|i| level * (TAU * hz * i as f32 / RATE as f32).sin());
    wave.flat_map(|x| [x, x * right]).collect()
}

fn heard(sound: &[f32]) -> Analysis {
    let mut analysis = Analysis::new(RATE as u32);
    analysis.take(sound);
    analysis
}

fn near(value: f32, expected: f32, by: f32) -> bool {
    (value - expected).abs() <= by
}

// ---- Loudness, measured as EBU R 128 says

#[test]
fn a_tone_at_minus_23_db_on_both_sides_is_as_loud_as_minus_23_lufs() {
    // The first of the checks a loudness meter has to pass (EBU Tech 3341).
    let meter = heard(&tone(1000.0, -23.0, 5.0));
    assert!(near(meter.momentary(), -23.0, 0.1), "over 0.4 seconds: {}", meter.momentary());
    assert!(near(meter.short_term(), -23.0, 0.1), "over 3 seconds: {}", meter.short_term());
    assert!(near(meter.integrated(), -23.0, 0.1), "over all of it: {}", meter.integrated());
}

#[test]
fn a_sample_that_is_not_a_number_does_not_stay_in_the_loudness() {
    let mut meter = heard(&[f32::NAN, f32::INFINITY]);
    meter.take(&tone(1000.0, -23.0, 5.0));
    assert!(near(meter.momentary(), -23.0, 0.1), "over 0.4 seconds: {}", meter.momentary());
    assert!(near(meter.integrated(), -23.0, 0.1), "over all of it: {}", meter.integrated());
}

#[test]
fn a_tone_is_as_loud_at_another_sample_rate() {
    let wave = (0..5 * 44_100).map(|i| 10f32.powf(-23.0 / 20.0) * (TAU * 1000.0 * i as f32 / 44_100.0).sin());
    let mut meter = Analysis::new(44_100);
    meter.take(&wave.flat_map(|x| [x, x]).collect::<Vec<f32>>());
    assert!(near(meter.integrated(), -23.0, 0.1), "{}", meter.integrated());
}

#[test]
fn silence_after_the_music_does_not_bring_the_loudness_of_the_whole_down() {
    let mut meter = heard(&tone(1000.0, -23.0, 20.0));
    meter.take(&vec![0.0; 2 * 10 * RATE]);
    assert_eq!(meter.momentary(), f32::NEG_INFINITY, "it is silent now");
    assert!(near(meter.integrated(), -23.0, 0.1), "{}", meter.integrated());
}

#[test]
fn a_quiet_lead_in_does_not_bring_the_loudness_of_the_whole_down() {
    // What is more than 10 LU quieter than the rest is left out.
    let mut meter = heard(&tone(1000.0, -40.0, 5.0));
    meter.take(&tone(1000.0, -23.0, 20.0));
    assert!(near(meter.integrated(), -23.0, 0.1), "{}", meter.integrated());
}

#[test]
fn the_loudness_range_is_how_far_the_quiet_part_is_from_the_loud_part() {
    // 20 seconds at -20 and then 20 seconds at -30 has a range of 10 LU (EBU Tech 3342).
    let mut meter = heard(&tone(1000.0, -20.0, 20.0));
    meter.take(&tone(1000.0, -30.0, 20.0));
    assert!(near(meter.range(), 10.0, 1.0), "{}", meter.range());
}

#[test]
fn starting_again_forgets_what_was_added_up_but_not_the_sound_of_the_moment() {
    let mut meter = heard(&sides(1000.0, 1.0, 1.0, 5.0));
    assert!(meter.clips() > 0 && meter.integrated() > -10.0);
    meter.reset();
    assert_eq!((meter.clips(), meter.integrated(), meter.true_peak()), (0, f32::NEG_INFINITY, 0.0));
    assert!(meter.rms() > 0.7, "the level of the last moment is still shown");
}

// ---- Peaks and clipping

#[test]
fn the_true_peak_is_the_top_of_the_wave_even_where_it_falls_between_two_samples() {
    // Four samples to a wave, taken an eighth of a wave off its tops: every sample is
    // 0.707 of the height of the wave, 3 dB under it.
    let wave = (0..RATE).map(|i| (TAU * ((i % 4) as f32 / 4.0 + 0.125)).sin());
    let meter = heard(&wave.flat_map(|x| [x, x]).collect::<Vec<f32>>());
    assert!(near(meter.peaks()[0], 0.707, 0.001), "the samples: {}", meter.peaks()[0]);
    assert!(near(meter.true_peak(), 1.0, 0.03), "the wave: {}", meter.true_peak());
    assert_eq!(meter.clips(), 0, "no sample is at full level");
}

#[test]
fn each_side_has_its_peak_which_is_held_for_two_seconds() {
    let mut meter = heard(&sides(1000.0, 0.5, 0.5, 0.5));
    assert!(near(meter.peaks()[0], 0.5, 0.001) && near(meter.peaks()[1], 0.25, 0.001), "{:?}", meter.peaks());

    meter.take(&vec![0.0; 2 * RATE]);
    assert!(near(meter.peaks()[0], 0.5, 0.001), "a second of silence later it still stands");
    meter.take(&vec![0.0; 2 * 2 * RATE]);
    assert_eq!(meter.peaks(), [0.0, 0.0], "and then it is let go");
}

#[test]
fn the_level_of_the_whole_is_shown_beside_the_peaks() {
    let meter = heard(&sides(1000.0, 1.0, 1.0, 1.0));
    assert!(near(meter.rms(), 0.707, 0.001), "a sine wave at full level: {}", meter.rms());
}

#[test]
fn every_sample_at_full_level_or_over_is_counted_as_a_clip() {
    let mut sound = vec![0.5; 2 * 100];
    (sound[10], sound[11], sound[40]) = (1.0, -1.2, 0.999);
    assert_eq!(heard(&sound).clips(), 2);
}

// ---- Spectrum and scope

#[test]
fn the_spectrum_stands_tallest_at_the_pitch_of_a_tone_and_reads_its_level() {
    let meter = heard(&sides(1000.0, 0.5, 1.0, 0.5));
    let bars = meter.spectrum();
    assert_eq!(bars.len(), BARS);
    // The bars are spread evenly by pitch from 20 Hz to 20 kHz, so 1 kHz is a little past the middle.
    let tallest = (0..BARS).max_by(|a, b| bars[*a].total_cmp(&bars[*b])).unwrap();
    let edge = |bar: usize| 20.0 * 1000f32.powf(bar as f32 / BARS as f32);
    assert!(edge(tallest) <= 1000.0 && 1000.0 < edge(tallest + 1), "bar {tallest} starts at {} Hz", edge(tallest));
    assert!(near(bars[tallest], -6.0, 1.5), "half of full level is -6 dB: {}", bars[tallest]);
    assert!(bars[4] < -60.0 && bars[BARS - 4] < -60.0, "far from the tone there is nothing");
}

#[test]
fn the_scope_shows_the_last_20_ms_and_a_steady_tone_stands_still_in_it() {
    let mut meter = heard(&sides(440.0, 0.5, 1.0, 0.25));
    let first = meter.scope();
    assert_eq!(first.len(), RATE / 50);
    assert!(
        first[0] >= 0.0 && first[0] < 0.05 && first[1] > first[0],
        "it starts where the wave goes up through the middle"
    );

    // A little more of the tone, of no particular length.
    let more: Vec<f32> = sides(440.0, 0.5, 1.0, 0.25 + 0.0137).split_off(2 * RATE / 4);
    meter.take(&more);
    let second = meter.scope();
    let moved = first.iter().zip(&second).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
    assert!(moved < 0.05, "the picture moved by {moved}");
}

// ---- The stereo picture

#[test]
fn the_same_sound_on_both_sides_is_narrow_and_survives_being_played_in_mono() {
    let meter = heard(&sides(440.0, 0.5, 1.0, 0.5));
    assert!(near(meter.correlation(), 1.0, 0.001) && near(meter.width(), 0.0, 0.001));
}

#[test]
fn a_sound_on_one_side_only_is_half_way_wide() {
    let meter = heard(&sides(440.0, 0.5, 0.0, 0.5));
    assert!(near(meter.correlation(), 0.0, 0.001) && near(meter.width(), 0.5, 0.001));
}

#[test]
fn sides_that_are_each_other_upside_down_are_as_wide_as_can_be_and_would_be_lost_in_mono() {
    let meter = heard(&sides(440.0, 0.5, -1.0, 0.5));
    assert!(near(meter.correlation(), -1.0, 0.001) && near(meter.width(), 1.0, 0.001));
    let picture = meter.stereo();
    assert!(picture.len() > 100 && picture.iter().all(|[left, right]| left == &-right));
}

#[test]
fn with_nothing_heard_yet_every_meter_is_at_rest() {
    let meter = Analysis::new(RATE as u32);
    assert_eq!((meter.momentary(), meter.integrated(), meter.range()), (f32::NEG_INFINITY, f32::NEG_INFINITY, 0.0));
    assert_eq!((meter.peaks(), meter.rms(), meter.true_peak(), meter.clips()), ([0.0; 2], 0.0, 0.0, 0));
    assert_eq!((meter.correlation(), meter.width()), (0.0, 0.0));
    assert!(meter.scope().is_empty() && meter.stereo().is_empty());
}
