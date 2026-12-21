//! The bowed strings that are worked out from a model: a string under a bow or a finger, and
//! the bodies of the violin, the viola, the cello and the double bass.
// Tests are not real-time code.
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

use noot_dsp::bowed::{BASS, Body, BowedString, CELLO, INSTRUMENTS, Rings, Stop, VIOLA, VIOLIN};
use std::f64::consts::{PI, TAU};

const RATE: f32 = 48_000.0;
/// Where the bow is and how hard it presses with the knobs of the module in the middle: its
/// place as a share of the open string, and its force as a share of the most a string takes.
const AT: f32 = 0.0675;
const PRESS: f32 = 0.22;
/// A bow at a middling speed, in m/s.
const BOW: f32 = 0.2;

/// What the bridge gets from a string that is bowed evenly for so many seconds.
fn bowed_with(stop: &Stop, bow: f32, press: f32, noise: f32, seconds: f32) -> Vec<f32> {
    let mut string = BowedString::new(RATE);
    string.stop(stop);
    string.start(bow);
    (0..(seconds * RATE) as usize)
        .map(|_| {
            let force = string.force_for(bow, press);
            string.frame(bow, force, noise, 0.0)
        })
        .collect()
}

fn bowed(stop: &Stop, seconds: f32) -> Vec<f32> {
    bowed_with(stop, BOW, PRESS, 0.0, seconds)
}

/// What the bridge gets from a string that a finger pulls aside and lets slip away.
fn plucked(stop: &Stop, seconds: f32) -> Vec<f32> {
    let mut string = BowedString::new(RATE);
    string.stop(stop);
    string.pull(1.0);
    let slips = 0.0015 * RATE;
    (0..(seconds * RATE) as usize).map(|i| string.frame(0.0, 0.0, 0.0, (1.0 - i as f32 / slips).max(0.0))).collect()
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

/// How loud the tone of `hz` is in a fifth of a second of a sound, `seconds` in.
fn level(sound: &[f32], seconds: f32, hz: f32) -> f64 {
    tone(sound, (seconds * RATE) as usize, (0.2 * RATE) as usize, hz as f64).0
}

/// How bright a sound is: how far it moves from one frame to the next, next to how large it
/// is. A sound with more high tones in it moves more.
fn brightness(sound: &[f32]) -> f64 {
    let moved: f64 = sound.windows(2).map(|pair| (pair[1] as f64 - pair[0] as f64).powi(2)).sum();
    let size: f64 = sound.iter().map(|x| (*x as f64).powi(2)).sum();
    (moved / size).sqrt()
}

/// How loud a tenth of a second of a sound is, `seconds` in.
fn loud(sound: &[f32], seconds: f32) -> f64 {
    let from = (seconds * RATE) as usize;
    let part = &sound[from..from + (0.1 * RATE) as usize];
    (part.iter().map(|x| (*x as f64).powi(2)).sum::<f64>() / part.len() as f64).sqrt()
}

fn db(ratio: f64) -> f64 {
    20.0 * ratio.log10()
}

/// How far the tone in a sound that is near `hz` is from `hz`, in cents: hundredths of a
/// semitone. The tone is measured twice, 5 ms apart, `seconds` in. If it is higher than
/// `hz`, it has turned further by the second time than a tone of `hz` would have.
fn cents_off(sound: &[f32], hz: f32, seconds: f32) -> f64 {
    let (frames, apart) = ((0.3 * RATE) as usize, (0.005 * RATE) as usize);
    let from = (seconds * RATE) as usize;
    let at = |from: usize| tone(sound, from, frames, hz as f64).1;
    let further = (at(from + apart) - at(from) + PI).rem_euclid(TAU) - PI;
    let hz_off = further / TAU * RATE as f64 / apart as f64;
    1200.0 * (1.0 + hz_off / hz as f64).log2()
}

fn semitones_up(hz: f32, semitones: i32) -> f32 {
    hz * 2f32.powf(semitones as f32 / 12.0)
}

// ---- The four instruments

#[test]
fn the_strings_of_the_four_instruments_are_tuned_as_on_real_ones() {
    // G D A E, C G D A an octave and more below, and the double bass in fourths: E A D G.
    assert_eq!(VIOLIN.open, [196.0, 293.66, 440.0, 659.26]);
    assert_eq!(VIOLA.open, [130.81, 196.0, 293.66, 440.0]);
    assert_eq!(CELLO.open, [65.41, 98.0, 146.83, 220.0]);
    assert_eq!(BASS.open, [41.2, 55.0, 73.42, 98.0]);
    assert_eq!(INSTRUMENTS.len(), 4);
}

#[test]
fn a_note_is_taken_on_the_highest_string_that_is_below_it() {
    // The lowest note of the violin is its open G string: no finger is on it.
    let lowest = VIOLIN.stop(196.0, AT, false);
    assert_eq!(lowest.open_hz, 196.0);
    assert!(!lowest.fingered());
    // The A above middle C is the open A string on a real violin. Here it is taken on the D
    // string with a finger, so that it can have vibrato like the notes around it.
    let a = VIOLIN.stop(440.0, AT, false);
    assert_eq!(a.open_hz, 293.66);
    assert!(a.fingered());
    // A semitone further up it is on the A string, and high notes are on the E string.
    assert_eq!(VIOLIN.stop(466.16, AT, false).open_hz, 440.0);
    assert_eq!(VIOLIN.stop(1760.0, AT, false).open_hz, 659.26);
    // A note below the lowest string is played as if that string were tuned down to it.
    let below = BASS.stop(32.7, AT, false);
    assert_eq!(below.open_hz, 32.7);
    assert!(!below.fingered());
}

// ---- A string under a bow

#[test]
fn a_bowed_string_sounds_at_its_pitch_over_the_range_of_each_instrument() {
    for of in INSTRUMENTS {
        // From the lowest string up over three octaves and a half, in minor thirds.
        for up in (0..=42).step_by(3) {
            let hz = semitones_up(of.open[0], up);
            let sound = bowed(&of.stop(hz, AT, false), 1.0);
            let off = cents_off(&sound, hz, 0.5);
            assert!(off.abs() < 4.0, "{hz} Hz is {off} cents off");
        }
    }
}

#[test]
fn the_bow_holds_the_string_for_most_of_a_turn_and_lets_it_fly_back_once() {
    // Then the bridge is pushed along evenly and jumps back once a turn: a ramp. In a ramp the
    // second tone is half as strong as the first, the third a third, and so on.
    let hz = 440.0;
    let sound = bowed(&VIOLIN.stop(hz, AT, false), 1.0);
    let first = level(&sound, 0.5, hz);
    for number in 2..=6 {
        let part = level(&sound, 0.5, number as f32 * hz) / first;
        let off = db(part * number as f64);
        assert!(off.abs() < 1.5, "tone {number} is {off} dB from a ramp");
    }
}

#[test]
fn a_string_that_starts_is_in_that_movement_from_its_first_turn() {
    // It does not find it over a second, and it does not start in the octave.
    for (of, hz) in [(&CELLO, 65.41), (&BASS, 41.2), (&VIOLIN, 1318.5)] {
        let sound = bowed(&of.stop(hz, AT, false), 1.5);
        let early = db(level(&sound, 0.0, 2.0 * hz) / level(&sound, 0.0, hz));
        let late = db(level(&sound, 1.2, 2.0 * hz) / level(&sound, 1.2, hz));
        assert!((early + 6.0).abs() < 1.5 && (late + 6.0).abs() < 1.5, "{hz} Hz: {early} dB, then {late} dB");
        assert!(db(loud(&sound, 0.0) / loud(&sound, 1.2)).abs() < 1.5);
    }
}

#[test]
fn a_faster_bow_is_louder_by_as_much_as_it_is_faster() {
    let stop = VIOLIN.stop(440.0, AT, false);
    let slow = bowed_with(&stop, 0.1, PRESS, 0.0, 1.0);
    let fast = bowed_with(&stop, 0.4, PRESS, 0.0, 1.0);
    let louder = db(loud(&fast, 0.5) / loud(&slow, 0.5));
    assert!((louder - 12.0).abs() < 1.0, "four times as fast is {louder} dB louder");
}

#[test]
fn a_bow_that_presses_harder_makes_a_brighter_sound_and_a_light_one_a_rounder_sound() {
    let stop = VIOLIN.stop(440.0, AT, false);
    let bright = |press: f32| brightness(&bowed_with(&stop, BOW, press, 0.0, 1.0)[24_000..]);
    let (light, middle, heavy) = (bright(0.05), bright(PRESS), bright(0.45));
    assert!(middle > 1.3 * light, "{light} {middle}");
    assert!(heavy > 1.08 * middle, "{middle} {heavy}");
}

#[test]
fn a_bow_nearer_the_bridge_is_louder() {
    let near = bowed(&VIOLIN.stop(440.0, 0.035, false), 1.0);
    let far = bowed(&VIOLIN.stop(440.0, 0.13, false), 1.0);
    let louder = db(loud(&near, 0.5) / loud(&far, 0.5));
    assert!(louder > 6.0, "{louder} dB");
}

#[test]
fn the_uneven_hair_of_the_bow_adds_a_hiss_between_the_tones_of_a_note() {
    let (hz, stop) = (440.0, VIOLIN.stop(440.0, AT, false));
    let smooth = bowed_with(&stop, BOW, PRESS, 0.0, 1.0);
    let rough = bowed_with(&stop, BOW, PRESS, 0.3, 1.0);
    // Half way between two tones of the note there is next to nothing without it.
    let between = |sound: &[f32]| db(level(sound, 0.5, 3.5 * hz) / level(sound, 0.5, hz));
    assert!(between(&smooth) < -100.0, "{}", between(&smooth));
    assert!((-80.0..-45.0).contains(&between(&rough)), "{}", between(&rough));
    // The note itself is as loud as it was.
    assert!(db(level(&rough, 0.5, hz) / level(&smooth, 0.5, hz)).abs() < 0.5);
}

#[test]
fn a_high_note_has_no_false_tones_under_it() {
    // The 30th and the 31st tone of this note are above what the rate of the sound card can
    // hold. Worked out at that rate, they came back down as tones of 960 Hz and of 608 Hz,
    // 15 dB under the note. The string is worked out at four times the rate, and they are gone.
    let hz = 1568.0;
    let sound = bowed_with(&VIOLIN.stop(hz, AT, false), 0.1, PRESS, 0.0, 1.0);
    let note = level(&sound, 0.5, hz);
    for folded in [RATE - 30.0 * hz, 31.0 * hz - RATE] {
        let under = db(level(&sound, 0.5, folded) / note);
        assert!(under < -70.0, "{folded} Hz is at {under} dB");
    }
    // The string breaks away from the bow between two frames, not on a frame. When it could
    // only break away on a frame, the moment moved from turn to turn in a pattern two or
    // three turns long. Under a fast bow these two notes then had a tone an octave and a
    // twelfth under them, 30 dB down.
    for (hz, turns) in [(1318.53, 2.0), (1396.93, 3.0)] {
        let sound = bowed_with(&VIOLIN.stop(hz, AT, false), 0.45, PRESS, 0.0, 1.5);
        let under = db(level(&sound, 1.2, hz / turns) / level(&sound, 1.2, hz));
        assert!(under < -45.0, "the tone at 1/{turns} of {hz} Hz is at {under} dB");
    }
}

#[test]
fn a_finger_that_moves_takes_the_pitch_with_it_while_the_bow_stays_on() {
    let hz = 220.0;
    let mut string = BowedString::new(RATE);
    string.stop(&CELLO.stop(hz, AT, false));
    string.start(BOW);
    let play = |string: &mut BowedString, seconds: f32| -> Vec<f32> {
        (0..(seconds * RATE) as usize)
            .map(|_| {
                let force = string.force_for(BOW, PRESS);
                string.frame(BOW, force, 0.0, 0.0)
            })
            .collect()
    };
    let mut sound = play(&mut string, 0.5);
    let higher = semitones_up(hz, 1);
    string.bend(higher);
    sound.extend(play(&mut string, 1.0));
    assert!(cents_off(&sound, hz, 0.1).abs() < 4.0);
    assert!(cents_off(&sound, higher, 0.9).abs() < 4.0, "{}", cents_off(&sound, higher, 0.9));
    assert!(db(loud(&sound, 1.2) / loud(&sound, 0.3)).abs() < 2.0);
}

#[test]
fn a_finger_that_slides_far_down_from_a_high_note_still_gives_the_pitch_it_stops_at() {
    // A string set for 220 Hz is worked out four times as fast as one for a low note, and a
    // slide keeps it so: the low note it slides to takes four times the room.
    let (high, low) = (220.0, 65.4);
    let mut string = BowedString::new(RATE);
    string.stop(&CELLO.stop(high, AT, false));
    string.start(BOW);
    let play = |string: &mut BowedString, seconds: f32| -> Vec<f32> {
        (0..(seconds * RATE) as usize)
            .map(|_| {
                let force = string.force_for(BOW, PRESS);
                string.frame(BOW, force, 0.0, 0.0)
            })
            .collect()
    };
    let mut sound = play(&mut string, 0.5);
    string.bend(low);
    sound.extend(play(&mut string, 1.5));
    assert!(cents_off(&sound, low, 1.5).abs() < 10.0, "{}", cents_off(&sound, low, 1.5));
}

#[test]
fn a_string_that_the_bow_has_left_dies_away_in_the_time_it_is_given() {
    let mut string = BowedString::new(RATE);
    string.stop(&CELLO.stop(220.0, AT, false));
    string.start(BOW);
    let mut sound: Vec<f32> = (0..24_000)
        .map(|_| {
            let force = string.force_for(BOW, PRESS);
            string.frame(BOW, force, 0.0, 0.0)
        })
        .collect();
    assert!(!string.quiet());
    // It is to fall to a thousandth (60 dB) in 0.3 s: by 20 dB in a tenth of a second.
    string.let_go(0.3);
    sound.extend((0..48_000).map(|_| string.frame(0.0, 0.0, 0.0, 0.0)));
    let fell = db(loud(&sound, 0.6) / loud(&sound, 0.5));
    assert!((-26.0..-18.0).contains(&fell), "{fell} dB in a tenth of a second");
    assert!(string.quiet());
}

// ---- A string that is plucked

#[test]
fn a_plucked_string_sounds_at_its_pitch_and_dies_away() {
    for (of, hz) in [(&VIOLIN, 440.0), (&CELLO, 65.41), (&CELLO, 220.0), (&BASS, 41.2)] {
        let sound = plucked(&of.stop(hz, AT, true), 3.0);
        let off = cents_off(&sound, hz, 0.05);
        assert!(off.abs() < 1.0, "{hz} Hz is {off} cents off");
        assert!(loud(&sound, 1.0) < 0.5 * loud(&sound, 0.0) && loud(&sound, 2.0) < 0.5 * loud(&sound, 1.0));
    }
}

#[test]
fn a_plucked_string_loses_its_high_tones_first() {
    let sound = plucked(&CELLO.stop(98.0, AT, true), 1.0);
    assert!(brightness(&sound[24_000..28_800]) < 0.5 * brightness(&sound[..4_800]));
}

#[test]
fn a_short_string_dies_away_sooner_than_a_long_one_and_a_finger_takes_some_more() {
    // How long the first tone of a note takes to fall by 20 dB. The times are those of
    // plucked notes of a real cello, within a third.
    let fall = |hz: f32| {
        let sound = plucked(&CELLO.stop(hz, AT, true), 3.0);
        (1..).map(|step| step as f32 * 0.02).find(|at| level(&sound, *at, hz) < 0.1 * level(&sound, 0.0, hz)).unwrap()
    };
    let (low, high) = (fall(98.0), fall(392.0));
    assert!((0.3..0.65).contains(&low), "{low} s");
    assert!((0.1..0.26).contains(&high), "{high} s");
    let open = Stop { finger_db: 0.0, ..CELLO.stop(98.0, AT, true) };
    let fingered = Stop { finger_db: CELLO.finger_db, ..open };
    assert!(loud(&plucked(&fingered, 1.0), 0.5) < 0.8 * loud(&plucked(&open, 1.0), 0.5));
}

// ---- Limits

#[test]
fn a_string_is_quiet_until_it_is_played_and_again_when_it_is_cleared() {
    let mut string = BowedString::new(RATE);
    string.stop(&VIOLIN.stop(440.0, AT, false));
    assert!(string.quiet());
    assert!((0..1000).all(|_| string.frame(0.0, 0.0, 0.0, 0.0) == 0.0));
    string.start(BOW);
    let force = string.force_for(BOW, PRESS);
    assert!((0..1000).any(|_| string.frame(BOW, force, 0.0, 0.0) != 0.0));
    assert!(!string.quiet());
    string.clear();
    assert!(string.quiet());
    assert!((0..1000).all(|_| string.frame(0.0, 0.0, 0.0, 0.0) == 0.0));
}

#[test]
fn every_note_stays_within_bounds_however_it_is_bowed() {
    for of in INSTRUMENTS {
        for hz in [20.0, 41.2, 196.0, 880.0, 4000.0, 12_000.0] {
            for (bow, press, at) in [(0.04, 0.05, 0.03), (0.04, 0.9, 0.14), (0.6, 0.05, 0.14), (0.6, 0.9, 0.03)] {
                let sound = bowed_with(&of.stop(hz, at, false), bow, press, 0.6, 0.3);
                // A bow at a thirtieth of the string moves the bridge thirty times as fast as it moves.
                assert!(sound.iter().all(|x| x.abs() < 60.0 * bow), "{hz} Hz, bow {bow}, press {press}, at {at}");
            }
        }
        assert!(plucked(&of.stop(3000.0, AT, true), 0.3).iter().all(|x| x.abs() < 4.0));
    }
}

// ---- The bodies

/// How much louder a body makes a steady tone of `hz`, in dB.
fn lifts(body: &mut Body, hz: f32) -> f64 {
    let sound: Vec<f32> =
        (0..48_000).map(|i| body.frame((TAU * hz as f64 * i as f64 / RATE as f64).sin() as f32)).collect();
    db(level(&sound, 0.7, hz))
}

#[test]
fn a_body_gives_more_of_the_tones_near_its_peaks_and_little_of_what_is_under_its_lowest_note() {
    let ring = [Rings { hz: 300.0, db: 12.0, octaves: 0.3 }];
    let mut body = Body::new(RATE, &ring, 100.0);
    assert!((lifts(&mut body, 300.0) - 12.0).abs() < 0.5);
    assert!(lifts(&mut body, 1200.0).abs() < 0.5);
    assert!(lifts(&mut body, 30.0) < -12.0);
}

#[test]
fn a_larger_instrument_has_a_body_that_gives_lower_tones() {
    let body = |at: usize| Body::new(RATE, INSTRUMENTS[at].body, INSTRUMENTS[at].open[0]);
    let (mut violin, mut cello, mut bass) = (body(0), body(2), body(3));
    // Near the lowest note of the cello its body gives far more than that of a violin, and
    // near the lowest note of the double bass its body gives more than that of a cello.
    assert!(lifts(&mut cello, 100.0) > lifts(&mut violin, 100.0) + 12.0);
    assert!(lifts(&mut bass, 55.0) > lifts(&mut cello, 55.0) + 6.0);
}
