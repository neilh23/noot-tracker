//! The sources that are worked out from a model: the plucked string, and the bar that is
//! struck with a mallet.
// Tests are not real-time code.
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

use noot_dsp::{Bar, Overtone, Pluck, PluckedString, Strike};
use std::f64::consts::{PI, TAU};

const RATE: f32 = 48_000.0;

/// The pitch of a key, where 69 is the A above middle C.
fn pitch(key: i32) -> f32 {
    440.0 * 2f32.powf((key - 69) as f32 / 12.0)
}

/// The steady tone of `hz` in a stretch of a sound that starts `from` frames in: how loud
/// it is, and how far through its turn it would be at the start of the sound.
fn tone(sound: &[f32], from: usize, frames: usize, hz: f64) -> (f64, f64) {
    let (mut re, mut im, mut all) = (0.0, 0.0, 0.0);
    for (i, x) in sound[from..from + frames].iter().enumerate() {
        // The stretch fades in and out, so that its ends do not count as tones of their own.
        let window = 0.5 - 0.5 * (TAU * (i as f64 + 0.5) / frames as f64).cos();
        let angle = TAU * hz * (from + i) as f64 / RATE as f64;
        re += window * *x as f64 * angle.cos();
        im -= window * *x as f64 * angle.sin();
        all += window;
    }
    (2.0 * re.hypot(im) / all, im.atan2(re))
}

/// How loud the tone of `hz` is in a tenth of a second of a sound, `seconds` in.
fn level(sound: &[f32], seconds: f32, hz: f32) -> f64 {
    tone(sound, (seconds * RATE) as usize, (0.1 * RATE) as usize, hz as f64).0
}

fn db(ratio: f64) -> f64 {
    20.0 * ratio.log10()
}

/// How far the tone in a sound that is near `hz` is from `hz`, in cents: hundredths of a
/// semitone. The tone is measured twice, a few turns apart. If it is higher than `hz`, it
/// has turned further by the second time than a tone of `hz` would have.
fn cents_off(sound: &[f32], hz: f32) -> f64 {
    let turn = (RATE / hz) as f64;
    let (frames, apart) = ((16.0 * turn) as usize, (4.0 * turn) as usize);
    let at = |from: usize| tone(sound, from, frames, hz as f64).1;
    let further = (at(2 * apart) - at(apart) + PI).rem_euclid(TAU) - PI;
    let hz_off = further / TAU * RATE as f64 / apart as f64;
    1200.0 * (1.0 + hz_off / hz as f64).log2()
}

/// The loudest tone between two pitches in the first fifth of a second of a sound.
fn loudest(sound: &[f32], from_hz: f32, to_hz: f32) -> f32 {
    let frames = (0.2 * RATE) as usize;
    let steps = ((to_hz - from_hz) / 0.5) as usize;
    let all = (0..steps).map(|step| from_hz + step as f32 * 0.5);
    all.max_by(|a, b| tone(sound, 0, frames, *a as f64).0.total_cmp(&tone(sound, 0, frames, *b as f64).0)).unwrap()
}

// ---- The plucked string

const PLAIN: Pluck = Pluck { at: 0.2, pick: 0.6, damping: 0.5, stiffness: 0.0 };

/// A string plucked at full level, that takes `ring` seconds to die away.
fn plucked(hz: f32, pluck: Pluck, ring: f32, seconds: f32) -> Vec<f32> {
    let mut string = PluckedString::new(RATE, 20.0);
    string.pluck(hz, 1.0, &pluck);
    string.ring(ring);
    (0..(seconds * RATE) as usize).map(|_| string.frame()).collect()
}

#[test]
fn a_string_sounds_at_the_pitch_asked_for_over_the_whole_keyboard() {
    let dull = Pluck { damping: 1.0, ..PLAIN };
    let bright = Pluck { damping: 0.0, ..PLAIN };
    let stiff = Pluck { stiffness: 0.7, ..PLAIN };
    for (name, pluck) in [("plain", PLAIN), ("dull", dull), ("bright", bright), ("stiff", stiff)] {
        // From the lowest C of a piano to its highest.
        for key in (24..=108).step_by(4) {
            let hz = pitch(key);
            let off = cents_off(&plucked(hz, pluck, 4.0, 1.5), hz);
            assert!(off.abs() < 2.0, "a {name} string at key {key} is {off} cents off");
        }
    }
}

#[test]
fn a_string_takes_the_time_it_is_given_to_die_away() {
    for (ring, falls) in [(2.0, 30.0), (4.0, 15.0)] {
        let sound = plucked(220.0, PLAIN, ring, 1.3);
        let fell = db(level(&sound, 0.1, 220.0) / level(&sound, 1.1, 220.0));
        assert!((fell - falls).abs() < 1.5, "it rings for {ring} s, and fell {fell} dB in a second");
    }
}

#[test]
fn the_brightness_of_a_string_dies_away_sooner_the_more_it_is_damped() {
    // How loud the sixth overtone is after half a second, next to the note itself.
    let sixth = |damping: f32| {
        let sound = plucked(220.0, Pluck { at: 0.25, damping, ..PLAIN }, 4.0, 0.7);
        level(&sound, 0.5, 6.0 * 220.0) / level(&sound, 0.5, 220.0)
    };
    assert!(sixth(0.2) > 0.05, "{}", sixth(0.2));
    assert!(sixth(0.8) < sixth(0.2) / 20.0, "{} and {}", sixth(0.8), sixth(0.2));
}

#[test]
fn where_a_string_is_plucked_sets_the_overtones_it_has() {
    // How loud an overtone is at the start, next to the note itself.
    let overtone = |at: f32, number: f32| {
        let sound = plucked(220.0, Pluck { at, damping: 0.1, ..PLAIN }, 8.0, 0.2);
        level(&sound, 0.0, number * 220.0) / level(&sound, 0.0, 220.0)
    };
    assert!(overtone(0.5, 2.0) < 0.01, "plucked in the middle, it has no second: {}", overtone(0.5, 2.0));
    assert!(overtone(0.5, 3.0) > 0.2);
    assert!(overtone(0.2, 5.0) < 0.01, "plucked a fifth of the way along, it has no fifth: {}", overtone(0.2, 5.0));
    assert!(overtone(0.2, 2.0) > 0.3);
}

#[test]
fn a_hard_pick_makes_a_brighter_sound_than_the_pad_of_a_finger() {
    let twelfth = |pick: f32| {
        let sound = plucked(110.0, Pluck { at: 0.13, pick, damping: 0.1, ..PLAIN }, 8.0, 0.2);
        level(&sound, 0.0, 12.0 * 110.0) / level(&sound, 0.0, 110.0)
    };
    assert!(twelfth(1.0) > 10.0 * twelfth(0.0), "{} and {}", twelfth(1.0), twelfth(0.0));
}

#[test]
fn the_overtones_of_a_stiff_string_are_sharp() {
    // Where the overtone is that is near so many times the pitch of the note.
    let overtone = |stiffness: f32, number: f32| {
        let sound = plucked(110.0, Pluck { at: 0.13, damping: 0.1, stiffness, ..PLAIN }, 8.0, 0.2);
        loudest(&sound, (number - 0.5) * 110.0, (number + 0.5) * 110.0) / 110.0
    };
    assert!((overtone(0.0, 2.0) - 2.0).abs() < 0.01 && (overtone(0.0, 8.0) - 8.0).abs() < 0.01);
    // A little stiffness is heard in the high overtones first, as in a piano wire.
    assert!((overtone(0.3, 2.0) - 2.0).abs() < 0.01 && overtone(0.3, 8.0) > 8.1, "{}", overtone(0.3, 8.0));
    assert!(overtone(1.0, 2.0) > 2.05, "{}", overtone(1.0, 2.0));
}

#[test]
fn a_string_is_quiet_until_it_is_plucked_and_again_when_it_has_died_away() {
    let mut string = PluckedString::new(RATE, 20.0);
    assert!(string.quiet());
    string.pluck(220.0, 1.0, &PLAIN);
    string.ring(0.5);
    assert!(!string.quiet());
    let sound: Vec<f32> = (0..RATE as usize).map(|_| string.frame()).collect();
    assert!(sound.iter().all(|x| x.abs() <= 1.0), "it stays in range");
    assert!(level(&sound, 0.0, 220.0) > 0.1);
    assert!(string.quiet());
}

// ---- The bar

/// A bar with three overtones, as a bar of steel has them. The note itself rings for two
/// seconds.
const STEEL: [Overtone; 3] =
    [Overtone::new(1.0, 1.0, 2.0), Overtone::new(2.756, 0.5, 1.0), Overtone::new(5.404, 0.25, 0.5)];
/// Struck near its end with a hard mallet, where every overtone moves.
const STRUCK: Strike = Strike { mallet: 1.0, at: 1.0, tube: 0.0, ring: 1.0, falls: 0.0 };

fn struck(hz: f32, strike: Strike, seconds: f32) -> Vec<f32> {
    let mut bar = Bar::default();
    bar.strike(hz, 1.0, &STEEL, &strike, RATE);
    (0..(seconds * RATE) as usize).map(|_| bar.next(1.0, 1.0)).collect()
}

#[test]
fn a_bar_sounds_at_the_pitch_asked_for_over_the_whole_keyboard_and_so_do_its_overtones() {
    for key in (24..=108).step_by(4) {
        let hz = pitch(key);
        let sound = struck(hz, STRUCK, 1.5);
        for overtone in STEEL.iter().filter(|overtone| hz * overtone.ratio < 0.4 * RATE) {
            let off = cents_off(&sound, hz * overtone.ratio);
            assert!(off.abs() < 0.5, "overtone {} of key {key} is {off} cents off", overtone.ratio);
        }
    }
}

#[test]
fn each_overtone_of_a_bar_rings_for_its_own_time() {
    // How many dB a tone falls in half a second.
    let falls = |strike: Strike, hz: f32, ratio: f32| {
        let sound = struck(hz, strike, 0.8);
        db(level(&sound, 0.1, hz * ratio) / level(&sound, 0.6, hz * ratio))
    };
    let middle_c = noot_dsp::MIDDLE_C;
    assert!((falls(STRUCK, middle_c, 1.0) - 15.0).abs() < 0.5, "two seconds for the note itself");
    assert!((falls(STRUCK, middle_c, 2.756) - 30.0).abs() < 0.5, "one second for its first overtone");
    assert!((falls(Strike { ring: 2.0, ..STRUCK }, middle_c, 1.0) - 7.5).abs() < 0.5, "set to ring twice as long");
    // A bar can ring for less time the higher it is.
    assert!((falls(STRUCK, 2.0 * middle_c, 1.0) - 15.0).abs() < 0.5);
    assert!((falls(Strike { falls: 1.0, ..STRUCK }, 2.0 * middle_c, 1.0) - 30.0).abs() < 0.5);
}

#[test]
fn a_soft_mallet_is_dark_and_a_hard_one_is_bright_and_has_a_click() {
    let hz = 440.0;
    let bright = |mallet: f32| {
        let sound = struck(hz, Strike { mallet, ..STRUCK }, 0.2);
        level(&sound, 0.0, hz * 5.404) / level(&sound, 0.0, hz)
    };
    assert!(bright(1.0) > 0.1 && bright(0.0) < 0.01, "{} and {}", bright(1.0), bright(0.0));
    assert!(bright(0.0) < bright(0.5) && bright(0.5) < bright(1.0));

    // The click is there in the first frames, before the bar has moved far.
    let first =
        |mallet: f32| struck(hz, Strike { mallet, ..STRUCK }, 0.01)[..3].iter().fold(0f32, |most, x| most.max(x.abs()));
    assert!(first(1.0) > 0.05 && first(0.0) < 0.001, "{} and {}", first(1.0), first(0.0));
}

#[test]
fn a_bar_struck_in_its_middle_has_none_of_the_overtones_that_do_not_move_there() {
    let second = |at: f32| {
        let sound = struck(440.0, Strike { at, ..STRUCK }, 0.2);
        level(&sound, 0.0, 440.0 * 2.756) / level(&sound, 0.0, 440.0)
    };
    assert!(second(0.0) < 0.001, "{}", second(0.0));
    assert!(second(1.0) > 0.3, "{}", second(1.0));
}

#[test]
fn the_tube_under_a_bar_makes_the_note_itself_louder_and_shorter() {
    let note = |tube: f32, seconds: f32| level(&struck(440.0, Strike { tube, ..STRUCK }, 1.0), seconds, 440.0);
    assert!(note(1.0, 0.0) > 2.5 * note(0.0, 0.0));
    assert!(note(1.0, 0.0) / note(1.0, 0.8) > 2.0 * note(0.0, 0.0) / note(0.0, 0.8));
}

#[test]
fn a_bar_that_is_struck_forgets_what_it_was_doing_and_one_that_is_struck_again_adds_to_it() {
    // A tenth of a second after the last of two strokes that are 480 frames apart. That is
    // whole turns of a note of 400 Hz, so the second stroke pushes the bar the way it moves.
    let after = |first: fn(&mut Bar), second: fn(&mut Bar)| {
        let mut bar = Bar::default();
        first(&mut bar);
        (0..480).for_each(|_| _ = bar.next(1.0, 1.0));
        second(&mut bar);
        (0..4800).map(|_| bar.next(1.0, 1.0)).collect::<Vec<f32>>()
    };
    let strike: fn(&mut Bar) = |bar| bar.strike(400.0, 1.0, &STEEL, &STRUCK, RATE);
    let again: fn(&mut Bar) = |bar| bar.strike_again(400.0, 1.0, &STEEL, &STRUCK, RATE);
    let nothing: fn(&mut Bar) = |_| {};

    assert_eq!(after(strike, strike), after(nothing, strike), "a new stroke is as if the bar was still");
    let (added, alone) = (level(&after(again, again), 0.0, 400.0), level(&after(nothing, again), 0.0, 400.0));
    assert!((added / alone - 2.0).abs() < 0.1, "{added} and {alone}");
}

#[test]
fn the_motor_takes_the_note_itself_away_and_a_damped_bar_stops() {
    let mut bar = Bar::default();
    assert!(bar.quiet());
    bar.strike(440.0, 1.0, &STEEL, &STRUCK, RATE);
    let closed: Vec<f32> = (0..(0.2 * RATE) as usize).map(|_| bar.next(0.0, 1.0)).collect();
    assert!(level(&closed, 0.0, 440.0) < 0.001 && level(&closed, 0.0, 440.0 * 2.756) > 0.1);
    assert!(!bar.quiet(), "it rings on");

    // Damped, it loses a thousandth of what it has in every frame.
    (0..(0.5 * RATE) as usize).for_each(|_| _ = bar.next(1.0, 0.999));
    assert!(bar.quiet());
}
