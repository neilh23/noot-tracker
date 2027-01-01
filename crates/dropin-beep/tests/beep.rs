//! What the example source does, told as tests. Each test plays the module by itself with
//! `noot_module_api::host::play` and looks at the sound.

use noot_beep::*;
use noot_module_api::host::play;
use noot_module_api::*;

const RATE: usize = 48_000;
/// The key that every test plays: the A of 440 Hz.
const KEY: i32 = 69;

/// The settings of a new module, with some of them set to other values.
fn settings(changed: &[(usize, f32)]) -> Vec<f32> {
    let mut settings: Vec<f32> = Beep::DESCRIPTOR.params.as_slice().iter().map(|param| param.default).collect();
    changed.iter().for_each(|(setting, value)| settings[*setting] = *value);
    settings
}

/// An event for the note of a key. The note has the number of its key.
fn event(kind: u32, key: i32, velocity: f32) -> Event {
    let pitch = 440.0 * 2f64.powf((key - 69) as f64 / 12.0);
    Event { offset: 0, kind, note: key as u32, step: key, pitch, velocity }
}

/// The two sides of a second of sound: the key goes down at the start, and `then` comes at 0.2 s.
fn note(changed: &[(usize, f32)], then: &[Event]) -> (Vec<f32>, Vec<f32>) {
    let mut events = vec![(0, event(NOTE_ON, KEY, 1.0))];
    events.extend(then.iter().map(|event| (RATE / 5, *event)));
    play(table::<Beep>(), RATE as f64, &settings(changed), &events, &[], RATE)
}

fn peak(sound: &[f32]) -> f32 {
    sound.iter().fold(0.0, |peak, x| peak.max(x.abs()))
}

#[test]
fn it_is_silent_until_a_note_and_one_note_of_a_new_module_peaks_at_a_quarter() {
    let silence = play(table::<Beep>(), RATE as f64, &settings(&[]), &[], &[], RATE / 10);
    assert_eq!(peak(&silence.0), 0.0);
    // Between 0.2 and 0.5: loud enough to hear, and four notes do not clip.
    let (left, right) = note(&[], &[]);
    assert!((0.2..=0.3).contains(&peak(&left)), "{}", peak(&left));
    assert_eq!(left, right, "a new note is in the middle");
}

#[test]
fn a_held_note_falls_to_its_sustain_level() {
    let full = peak(&note(&[(SUSTAIN, 1.0)], &[]).0[RATE / 2..]);
    let half = peak(&note(&[(SUSTAIN, 0.5)], &[]).0[RATE / 2..]);
    assert!((half / full - 0.5).abs() < 0.02, "{half} of {full}");
}

#[test]
fn a_note_that_is_let_go_is_gone_after_its_release_time() {
    let let_go = [event(NOTE_OFF, KEY, 0.0)];
    let (short, long) = (note(&[(RELEASE, 50.0)], &let_go).0, note(&[(RELEASE, 500.0)], &let_go).0);
    // The key comes up at 0.2 s. At 0.3 s the short release is over and the long one is not.
    assert!(peak(&short[3 * RATE / 10..]) < 0.01 * peak(&short), "{}", peak(&short[3 * RATE / 10..]));
    assert!(peak(&long[3 * RATE / 10..]) > 0.1 * peak(&long), "{}", peak(&long[3 * RATE / 10..]));
}

#[test]
fn a_slow_attack_brings_the_note_in_over_its_time() {
    let slow = note(&[(ATTACK, 400.0)], &[]).0;
    let (early, late) = (peak(&slow[..RATE / 20]), peak(&slow[RATE / 2..]));
    assert!(early < 0.5 * late, "{early} at the start, {late} later");
}

#[test]
fn the_saw_has_an_edge_and_the_sine_has_none() {
    // The biggest step from one frame to the next.
    let edge = |wave: f32| {
        let sound = note(&[(WAVE, wave), (SUSTAIN, 1.0)], &[]).0;
        sound.windows(2).map(|pair| (pair[1] - pair[0]).abs()).fold(0.0, f32::max)
    };
    assert!(edge(SAW) > 5.0 * edge(SINE), "{} {}", edge(SAW), edge(SINE));
}

#[test]
fn the_volume_is_in_db() {
    let (at_0, at_minus_20) = (peak(&note(&[(VOLUME, 0.0)], &[]).0), peak(&note(&[(VOLUME, -20.0)], &[]).0));
    assert!((at_minus_20 / at_0 - 0.1).abs() < 0.005, "20 dB down is a tenth: {at_minus_20} of {at_0}");
}

// ---- What every source does with notes

#[test]
fn a_cut_silences_the_note_in_a_few_milliseconds_whatever_its_release() {
    let cut = note(&[(RELEASE, 5000.0)], &[event(NOTE_CUT, KEY, 0.0)]).0;
    // The cut comes at 0.2 s. There is no click: the sound falls, it does not jump.
    assert!(peak(&cut[RATE / 5 + RATE / 100..]) < 0.001, "{}", peak(&cut[RATE / 5 + RATE / 100..]));
}

#[test]
fn a_pan_moves_the_note_between_the_sides() {
    let (left, right) = note(&[], &[event(NOTE_PAN, KEY, 1.0)]);
    let late = RATE / 2..;
    assert!(peak(&left[late.clone()]) < 0.01 * peak(&right[late.clone()]), "all the way to the right");
}

#[test]
fn a_new_volume_for_a_note_makes_it_as_loud_as_a_note_played_that_hard() {
    let (full, quarter) = (note(&[], &[]).0, note(&[], &[event(NOTE_VOLUME, KEY, 0.25)]).0);
    let late = RATE / 2..;
    assert!((peak(&quarter[late.clone()]) / peak(&full[late.clone()]) - 0.25).abs() < 0.01);
}

#[test]
fn a_stop_for_all_notes_stops_a_note_with_any_number() {
    let stopped = note(&[(RELEASE, 10_000.0)], &[event(ALL_NOTES_OFF, 0, 0.0)]).0;
    assert!(peak(&stopped[RATE / 2..]) < 0.001, "{}", peak(&stopped[RATE / 2..]));
}

#[test]
fn an_event_for_another_note_changes_nothing() {
    let other = [event(NOTE_OFF, KEY + 1, 0.0), event(NOTE_CUT, KEY + 1, 0.0), event(NOTE_PAN, KEY + 1, 1.0)];
    assert_eq!(note(&[], &other), note(&[], &[]));
}

#[test]
fn it_plays_eight_notes_at_once_and_a_ninth_takes_the_voice_of_the_oldest() {
    // The first key stays down. More keys go down after it, and all of those come up at 0.2 s.
    // What still sounds at the end is the first note.
    let the_first_note_at_the_end = |more_keys: i32| {
        let later = KEY + 1..=KEY + more_keys;
        let mut events = vec![(0, event(NOTE_ON, KEY, 1.0))];
        events.extend(later.clone().map(|key| ((key - KEY) as usize * 100, event(NOTE_ON, key, 1.0))));
        events.extend(later.map(|key| (RATE / 5, event(NOTE_OFF, key, 0.0))));
        let sound = play(table::<Beep>(), RATE as f64, &settings(&[(RELEASE, 10.0)]), &events, &[], RATE).0;
        peak(&sound[RATE / 2..])
    };
    assert!(the_first_note_at_the_end(7) > 0.1, "eight notes: the first still sounds");
    assert!(the_first_note_at_the_end(8) < 0.001, "nine notes: the ninth took the voice of the first");
}

#[test]
fn every_preset_is_heard_and_does_not_clip() {
    for preset in Beep::PRESETS {
        let changed: Vec<(usize, f32)> =
            preset.sets.as_slice().iter().map(|set| (set.param as usize, set.value)).collect();
        let loudest = peak(&note(&changed, &[]).0);
        assert!((0.05..1.0).contains(&loudest), "{}: {loudest}", preset.name.as_str());
    }
}
