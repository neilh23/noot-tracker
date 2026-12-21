//! Keeping time: the metronome, and tapping the tempo.

mod common;

use common::*;
use noot_app::{Action, Tab};
use std::time::{Duration, Instant};

/// The frames at which a tone of the metronome starts: sound after a stretch of silence.
fn tones(sound: &[f32]) -> Vec<usize> {
    let loud: Vec<usize> = (0..sound.len()).filter(|i| sound[*i] != 0.0).collect();
    let starts = |n: &usize| *n == 0 || loud[*n] - loud[*n - 1] > 1000;
    (0..loud.len()).filter(starts).map(|n| loud[n]).collect()
}

/// True if the tone that starts at a frame is the high one, of the first beat of a bar: it
/// goes through 20 cycles in 10 ms, and the tone of the other beats through 10.
fn high(sound: &[f32], at: usize) -> bool {
    sound[at..at + 492].windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count() == 20
}

#[test]
fn the_metronome_is_heard_on_every_beat_while_something_plays() {
    let mut studio = Studio::new();
    studio.keys(&["Space"]);
    assert_eq!(peak(&studio.sound(BEAT)), 0.0, "it is off until it is switched on");
    studio.keys(&["Space"]);

    studio.keys(&["F8"]);
    assert!(studio.app.metronome());
    assert_eq!(studio.app.status, "The metronome is on");
    assert_eq!(peak(&studio.sound(BEAT)), 0.0, "nothing is playing, so there is nothing to count");
    studio.keys(&["Space"]);
    let sound = studio.sound(5 * BEAT);
    assert_eq!(tones(&sound), [0, BEAT, 2 * BEAT, 3 * BEAT, 4 * BEAT]);
    assert_eq!([0, 1, 4].map(|beat| high(&sound, beat * BEAT)), [true, false, true], "four beats to the bar");

    studio.keys(&["F8"]);
    assert_eq!(studio.app.status, "The metronome is off");
    studio.sound(BEAT);
    assert_eq!(peak(&studio.sound(2 * BEAT)), 0.0);
}

#[test]
fn while_the_patterns_play_the_metronome_counts_the_bars_of_the_pattern_in_the_editor() {
    let mut studio = Studio::new();
    let sine = studio.add("noot.sine");
    studio.run(Action::AddPattern(sine));
    studio.run(Action::ShowTab(Tab::Pattern));
    studio.run(Action::SetTimeSignature(3, 4));
    studio.run(Action::ToggleMetronome);
    studio.keys(&["Space"]);
    let sound = studio.sound(4 * BEAT);
    assert_eq!([0, 1, 2, 3].map(|beat| high(&sound, beat * BEAT)), [true, false, false, true]);

    // A change of the time signature is taken up while it plays.
    studio.run(Action::SetTimeSignature(2, 4));
    let sound = studio.sound(4 * BEAT);
    assert_eq!([0, 1, 2, 3].map(|beat| high(&sound, beat * BEAT)), [true, false, true, false]);
}

#[test]
fn the_metronome_carries_on_when_the_sound_card_is_started_again() {
    let mut studio = Studio::new();
    studio.run(Action::ToggleMetronome);
    studio.run(Action::SetAudio(studio.app.settings().audio.clone()));
    studio.keys(&["Space"]);
    assert_eq!(tones(&studio.sound(2 * BEAT)), [0, BEAT]);
}

#[test]
fn the_tempo_is_set_by_tapping_on_the_beat() {
    let mut studio = Studio::new();
    let start = Instant::now();
    let tap = |studio: &mut Studio, ms: u64| studio.app.tap(start + Duration::from_millis(ms));
    tap(&mut studio, 0);
    assert_eq!(studio.app.doc().tempo, 120.0, "one tap is not a tempo yet");
    assert_eq!(studio.app.status, "Tap again, on the beat, to set the tempo");

    tap(&mut studio, 400);
    assert_eq!(studio.app.doc().tempo, 150.0, "a beat every 400 ms");
    tap(&mut studio, 830);
    assert_eq!(studio.app.doc().tempo, 145.0, "the taps so far are 415 ms apart: 144.6, to the nearest beat");
    tap(&mut studio, 1200);
    assert_eq!((studio.app.doc().tempo, studio.app.status.as_str()), (150.0, "Tapped 150 beats a minute"));

    assert_eq!(studio.app.undo_label(), Some("Tap tempo"));
    studio.keys(&["Ctrl+Z"]);
    assert_eq!(studio.app.doc().tempo, 120.0, "the whole run of taps is one step to undo");
}

#[test]
fn a_tap_long_after_the_last_one_starts_a_new_run() {
    let mut studio = Studio::new();
    let start = Instant::now();
    let tap = |studio: &mut Studio, ms: u64| studio.app.tap(start + Duration::from_millis(ms));
    tap(&mut studio, 0);
    tap(&mut studio, 400);
    assert_eq!(studio.app.doc().tempo, 150.0);

    tap(&mut studio, 5000);
    assert_eq!(studio.app.doc().tempo, 150.0, "4.6 seconds is not a beat");
    tap(&mut studio, 5600);
    assert_eq!(studio.app.doc().tempo, 100.0, "only the new run counts: a beat every 600 ms");

    studio.keys(&["Ctrl+Z"]);
    assert_eq!(studio.app.doc().tempo, 150.0, "each run is a step of its own to undo");
    studio.keys(&["Ctrl+Z"]);
    assert_eq!(studio.app.doc().tempo, 120.0);
}

#[test]
fn only_the_last_eight_taps_count_so_the_tempo_follows_a_player_who_speeds_up() {
    let mut studio = Studio::new();
    let start = Instant::now();
    let mut at = 0;
    for gap in [600; 8].into_iter().chain([500; 7]) {
        at += gap;
        studio.app.tap(start + Duration::from_millis(at));
    }
    assert_eq!(studio.app.doc().tempo, 120.0, "the slow taps have been forgotten");
}

#[test]
fn the_tap_key_taps_and_the_tempo_stays_within_its_limits() {
    let mut studio = Studio::new();
    studio.keys(&["Ctrl+T", "Ctrl+T"]);
    assert_eq!(studio.app.doc().tempo, 400.0, "two taps at once are as fast as the tempo goes");
}
