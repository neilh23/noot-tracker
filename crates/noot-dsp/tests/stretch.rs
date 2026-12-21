//! A sound that is played faster or slower at its own pitch, or at another pitch.
// Tests are not real-time code.
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

use noot_dsp::stretch::Stretch;
use std::f64::consts::TAU;

const RATE: f64 = 48_000.0;

/// Plays this many frames of a sound `speed` times as fast, `step` times as high.
fn play(sound: &[f32], speed: f64, step: f64, frames: usize) -> Vec<f32> {
    play_from(sound, speed, step, frames, 0.0)
}

fn play_from(sound: &[f32], speed: f64, step: f64, frames: usize, left_out: f64) -> Vec<f32> {
    let mut stretch = Stretch::new(RATE, left_out);
    let frame = |n: i64| [usize::try_from(n).ok().and_then(|n| sound.get(n)).copied().unwrap_or(0.0); 2];
    (0..frames).map(|n| stretch.next(frame, step, n as f64 * speed, speed)[0]).collect()
}

fn tone(hz: f64, frames: usize) -> Vec<f32> {
    (0..frames).map(|n| (0.5 * (TAU * hz * n as f64 / RATE).sin()) as f32).collect()
}

/// The pitch of a tone, from how often it goes up through nothing.
fn pitch(sound: &[f32]) -> f64 {
    let up: Vec<usize> = (1..sound.len()).filter(|n| sound[n - 1] < 0.0 && sound[*n] >= 0.0).collect();
    (up.len() - 1) as f64 * RATE / (up[up.len() - 1] - up[0]) as f64
}

/// The quietest and the loudest 10 ms, as the most in each.
fn swing(sound: &[f32]) -> (f32, f32) {
    let peaks = sound.as_chunks::<480>().0.iter().map(|part| part.iter().fold(0.0f32, |most, x| most.max(x.abs())));
    peaks.fold((f32::MAX, 0.0), |(low, high), peak| (low.min(peak), high.max(peak)))
}

#[test]
fn at_its_own_speed_and_pitch_a_sound_comes_out_as_it_is() {
    let sound: Vec<f32> = (0..48_000u64).map(|n| ((n * n) % 1999) as f32 / 1999.0 - 0.5).collect();
    for left_out in [0.0, 0.5, 0.99] {
        let out = play_from(&sound, 1.0, 1.0, 40_000, left_out);
        assert!(out.iter().zip(&sound).all(|(a, b)| (a - b).abs() < 1e-6));
    }
}

#[test]
fn a_tone_that_is_stretched_keeps_its_pitch_and_its_level() {
    let sound = tone(220.0, 192_000);
    for speed in [0.5, 0.8, 1.07, 1.5, 2.0] {
        let out = play(&sound, speed, 1.0, 72_000);
        assert!((pitch(&out) - 220.0).abs() < 1.0, "at {speed}: {} Hz", pitch(&out));
        let (low, high) = swing(&out);
        assert!(low > 0.45 && high < 0.51, "at {speed}: from {low} to {high}");
    }
}

#[test]
fn a_tone_that_is_moved_in_pitch_lasts_as_long() {
    let sound = tone(220.0, 96_000);
    for semitones in [-12.0, -5.0, 7.0, 12.0] {
        let step = 2f64.powf(semitones / 12.0);
        let out = play(&sound, 1.0, step, 72_000);
        assert!((pitch(&out) - 220.0 * step).abs() < 1.5, "{semitones} semitones: {} Hz", pitch(&out));
        let (low, high) = swing(&out);
        assert!(low > 0.42 && high < 0.52, "{semitones} semitones: from {low} to {high}");
    }
}

#[test]
fn hits_stay_on_the_beat_and_are_neither_lost_nor_doubled() {
    // A hit each half second: a tone that starts at once and dies away.
    let hit = |n: usize| (TAU * 180.0 * n as f64 / RATE).cos() as f32 * (-(n as f32) / 1200.0).exp();
    let sound: Vec<f32> = (0..144_000).map(|n| hit(n % 24_000)).collect();
    for speed in [0.75, 0.9, 1.2, 1.5] {
        let frames = (112_000.0 / speed) as usize;
        let out = play(&sound, speed, 1.0, frames);
        // Where it gets loud after it was quiet.
        let loud: Vec<usize> = (0..out.len()).filter(|n| out[*n].abs() > 0.3).collect();
        let starts: Vec<usize> =
            (0..loud.len()).filter(|n| *n == 0 || loud[*n] - loud[*n - 1] > 4800).map(|n| loud[n]).collect();
        let wanted: Vec<f64> = (0..5).map(|n| n as f64 * 24_000.0 / speed).collect();
        assert_eq!(starts.len(), wanted.len(), "at {speed}: {starts:?}");
        for (start, wanted) in starts.iter().zip(&wanted) {
            // Within 15 ms: a grain may be moved by 10.
            assert!((*start as f64 - wanted).abs() < 720.0, "at {speed}: {starts:?}, not {wanted:?}");
        }
    }
}
