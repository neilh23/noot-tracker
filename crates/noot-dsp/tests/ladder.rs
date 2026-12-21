//! The ladder filter: four stages of low-pass with feedback.
// Tests are not real-time code.
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

use noot_dsp::Ladder;

const RATE: f32 = 48_000.0;

/// How loud a quiet tone of `hz` comes out of a filter, next to how loud it went in. The
/// tone is quiet so that the filter does not bend it.
fn passes(cutoff: f32, resonance: f32, hz: f32) -> f32 {
    let mut filter = Ladder::default();
    filter.set(cutoff, resonance, RATE);
    let tone = |i: usize| 0.01 * (std::f64::consts::TAU * hz as f64 * i as f64 / RATE as f64).sin() as f32;
    let out: Vec<f32> = (0..24_000).map(|i| filter.next(tone(i))).collect();
    out[12_000..].iter().fold(0f32, |most, x| most.max(x.abs())) / 0.01
}

fn db(ratio: f32) -> f32 {
    20.0 * ratio.log10()
}

#[test]
fn a_ladder_filter_passes_what_is_below_its_cutoff_and_takes_24_db_off_each_octave_above() {
    assert!(db(passes(1000.0, 0.0, 100.0)).abs() < 0.5, "{}", db(passes(1000.0, 0.0, 100.0)));
    assert!((db(passes(1000.0, 0.0, 1000.0)) + 12.0).abs() < 1.0, "four stages take 3 dB each at the cutoff");
    let octave = db(passes(500.0, 0.0, 4000.0)) - db(passes(500.0, 0.0, 8000.0));
    assert!((octave - 24.0).abs() < 4.0, "{octave}");
}

#[test]
fn resonance_lifts_what_is_at_the_cutoff_and_the_bass_stays() {
    assert!(passes(1000.0, 0.8, 1000.0) > 4.0 * passes(1000.0, 0.0, 1000.0));
    assert!(passes(1000.0, 0.8, 1000.0) > 2.0 * passes(1000.0, 0.8, 100.0), "it is a peak");
    let bass = db(passes(1000.0, 0.9, 100.0));
    assert!(bass.abs() < 3.0, "the bass is within 3 dB of what it was: {bass}");
}

#[test]
fn at_full_resonance_a_ladder_filter_rings_by_itself_at_its_cutoff_and_stays_in_range() {
    let mut filter = Ladder::default();
    filter.set(1000.0, 1.0, RATE);
    // One click, and then nothing.
    let out: Vec<f32> = (0..96_000).map(|i| filter.next(if i == 0 { 1.0 } else { 0.0 })).collect();
    let last = &out[48_000..];
    assert!(last.iter().fold(0f32, |most, x| most.max(x.abs())) > 0.05, "it is still ringing a second later");
    let turns = last.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count();
    assert!(turns.abs_diff(1000) <= 20, "{turns} turns in a second");
    assert!(out.iter().all(|x| x.abs() < 2.0));
}

#[test]
fn a_ladder_filter_stays_in_range_with_a_loud_sound_at_any_setting() {
    for cutoff in [20.0, 200.0, 2000.0, 20_000.0] {
        for resonance in [0.0, 0.5, 1.0] {
            let mut filter = Ladder::default();
            filter.set(cutoff, resonance, RATE);
            let square = |i: usize| if (i / 100).is_multiple_of(2) { 4.0 } else { -4.0 };
            let out: Vec<f32> = (0..48_000).map(|i| filter.next(square(i))).collect();
            assert!(out.iter().all(|x| x.is_finite() && x.abs() < 4.0), "cutoff {cutoff}, resonance {resonance}");
        }
    }
}
