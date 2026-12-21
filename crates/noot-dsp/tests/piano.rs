//! The piano that is worked out from a model: its keys, its hammer and strings, and its board.
// Tests are not real-time code.
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

use noot_dsp::piano::{Blow, Board, Key, LID_HZ, PianoNote, Stiffness};
use std::f64::consts::{PI, TAU};

const RATE: f32 = 48_000.0;
const MIDDLE_C: i32 = 60;

/// The pitch of a key in equal temperament, where 69 is the A above middle C.
fn pitch(key: i32) -> f32 {
    440.0 * 2f32.powf((key - 69) as f32 / 12.0)
}

/// A blow as on the piano that was measured. A soft note is at 0.5 m/s and a loud one at 5.
fn blow(speed: f32) -> Blow {
    Blow { speed, hardness: 1.0, apart: 1.0, ring: 1.0, sing: 0.5, lid_hz: LID_HZ }
}

/// What is heard of the strings of a key that is struck once and held, tuned to equal
/// temperament, for so many seconds.
fn struck(key: i32, blow: Blow, seconds: f32) -> Vec<f32> {
    let mut note = PianoNote::new(RATE);
    note.strike(&Key::of(key as f32), pitch(key), 0.0, &blow, &Stiffness::new(RATE));
    (0..(seconds * RATE) as usize).map(|_| note.frame().0).collect()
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
/// semitone. The tone is measured twice in the first half second, 5 ms apart. If it is
/// higher than `hz`, it has turned further by the second time than a tone of `hz` would have.
fn cents_off(sound: &[f32], hz: f32) -> f64 {
    let (frames, apart) = ((0.3 * RATE) as usize, (0.005 * RATE) as usize);
    let at = |from: usize| tone(sound, from, frames, hz as f64).1;
    let further = (at(2400 + apart) - at(2400) + PI).rem_euclid(TAU) - PI;
    let hz_off = further / TAU * RATE as f64 / apart as f64;
    1200.0 * (1.0 + hz_off / hz as f64).log2()
}

// ---- The keys

#[test]
fn the_keys_are_as_on_a_grand_piano() {
    let (low, middle, high) = (Key::of(24.0), Key::of(60.0), Key::of(96.0));
    assert_eq!([low.strings, Key::of(36.0).strings, middle.strings, high.strings], [1, 2, 3, 3]);
    assert!(low.hammer_kg > middle.hammer_kg && middle.hammer_kg > high.hammer_kg, "a low hammer is heavier");
    assert!(low.felt < middle.felt && middle.felt < high.felt, "and its felt is softer");
    assert!(low.stretch < -10.0 && middle.stretch == 0.0 && high.stretch > 10.0, "the tuning is stretched");
    assert!(middle.damped_s.is_some() && high.damped_s.is_none(), "the top keys have no damper");
    // A key between two that were measured is between them.
    let between = Key::of(66.0);
    assert!(between.sharp > middle.sharp && between.sharp < Key::of(72.0).sharp);
}

// ---- The strings and the hammer

#[test]
fn a_key_sounds_at_its_pitch_over_the_whole_keyboard() {
    // However long its overtones are set to ring: the bridge holds the strings back by
    // another amount with each setting, and they are tuned for it.
    for sing in [0.0, 0.5, 1.0] {
        for key in [24, 36, 48, 60, 72, 84, 96] {
            let sound = struck(key, Blow { sing, ..blow(2.0) }, 0.6);
            let off = cents_off(&sound, pitch(key));
            assert!(off.abs() < 2.0, "key {key} is {off} cents off with sing at {sing}");
        }
    }
}

#[test]
fn the_tuning_is_stretched_by_as_much_as_is_asked_for() {
    let stiffness = Stiffness::new(RATE);
    let stretched = |key: i32, stretch: f32| {
        let mut note = PianoNote::new(RATE);
        note.strike(&Key::of(key as f32), pitch(key), stretch, &blow(2.0), &stiffness);
        let sound: Vec<f32> = (0..(0.6 * RATE) as usize).map(|_| note.frame().0).collect();
        cents_off(&sound, pitch(key))
    };
    // The C three octaves above middle C is tuned 13 cents high, and the lowest C 16 low.
    let (high, low) = (stretched(96, 1.0) - stretched(96, 0.0), stretched(24, 1.0) - stretched(24, 0.0));
    assert!((high - 13.0).abs() < 1.5, "{high}");
    assert!((low + 16.0).abs() < 1.5, "{low}");
    let half = stretched(96, 0.5) - stretched(96, 0.0);
    assert!((half - 6.5).abs() < 1.0, "{half}");
}

#[test]
fn the_overtones_of_a_piano_string_are_sharp() {
    // Middle C. The fourth overtone of a string with no stiffness is two octaves above the
    // note, and the eighth three octaves. Those of the piano that was measured are 4 and 17
    // cents above that.
    let sound = struck(MIDDLE_C, blow(3.0), 0.6);
    let first = cents_off(&sound, pitch(MIDDLE_C));
    let fourth = cents_off(&sound, 4.0 * pitch(MIDDLE_C)) - first;
    let eighth = cents_off(&sound, 8.0 * pitch(MIDDLE_C)) - first;
    assert!((2.0..9.0).contains(&fourth), "{fourth}");
    assert!((12.0..26.0).contains(&eighth), "{eighth}");
}

#[test]
fn a_harder_blow_is_brighter_and_not_only_louder() {
    let (soft, hard) = (struck(MIDDLE_C, blow(0.5), 0.5), struck(MIDDLE_C, blow(5.0), 0.5));
    let hz = pitch(MIDDLE_C);
    let louder = db(level(&hard, 0.05, hz) / level(&soft, 0.05, hz));
    let brighter = brightness(&hard) / brightness(&soft);
    assert!(louder > 15.0, "{louder}");
    assert!(brighter > 1.3, "{brighter}");
}

#[test]
fn a_harder_felt_is_brighter() {
    let with = |hardness: f32| brightness(&struck(MIDDLE_C, Blow { hardness, ..blow(2.0) }, 0.5));
    let (soft, as_measured, hard) = (with(0.25), with(1.0), with(4.0));
    assert!(as_measured > 1.05 * soft && hard > 1.05 * as_measured, "{soft} {as_measured} {hard}");
}

#[test]
fn the_hammer_stays_longer_on_a_low_string_and_longer_when_it_is_thrown_softly() {
    // The knock is the force of the hammer: it is there for as long as the hammer is on the string.
    let on_the_string = |key: i32, speed: f32| {
        let mut note = PianoNote::new(RATE);
        note.strike(&Key::of(key as f32), pitch(key), 0.0, &blow(speed), &Stiffness::new(RATE));
        (0..4800).filter(|_| note.frame().1 > 0.0).count() as f32 * 1000.0 / RATE
    };
    let (low, middle, high, soft) =
        (on_the_string(36, 3.0), on_the_string(60, 3.0), on_the_string(84, 3.0), on_the_string(60, 0.5));
    assert!((2.5..4.5).contains(&low), "{low} ms");
    assert!((1.5..2.5).contains(&middle), "{middle} ms");
    assert!((0.7..1.5).contains(&high), "{high} ms");
    assert!(soft > middle + 0.3, "{soft} ms");
}

#[test]
fn a_note_dies_away_fast_at_first_and_then_slowly() {
    let sound = struck(MIDDLE_C, blow(3.0), 4.0);
    let (at_first, later) = (db(loud(&sound, 0.05) / loud(&sound, 0.55)), db(loud(&sound, 2.5) / loud(&sound, 3.0)));
    let left = db(loud(&sound, 3.0) / loud(&sound, 0.05));
    assert!(at_first > 12.0, "{at_first} dB in the first half second");
    assert!(later < 5.0, "{later} dB in half a second, three seconds in");
    assert!(left > -50.0, "it is still heard: {left} dB");
    // The long end is what the bridge hardly feels: the strings moving from side to side.
    // Two seconds in, the first tone has not fallen by more than 42 dB.
    let first = pitch(MIDDLE_C);
    let left = db(level(&sound, 2.0, first) / level(&sound, 0.05, first));
    assert!(left > -42.0, "the first tone: {left} dB");
}

/// The pitch of an overtone of a key. Its strings are stiff, so it is sharp.
fn overtone(key: i32, number: f32) -> f32 {
    let sharp = Key::of(key as f32).sharp;
    number * pitch(key) * ((1.0 + sharp * number * number) / (1.0 + sharp)).sqrt()
}

/// How far a tone of a sound falls in its first half second, in dB.
fn fell(sound: &[f32], hz: f32) -> f64 {
    db(level(sound, 0.0, hz) / level(sound, 0.5, hz))
}

/// A blow on strings that are tuned alike, so that no tone of them beats while it is measured.
fn blow_on_strings_alike() -> Blow {
    Blow { apart: 0.0, ..blow(3.0) }
}

#[test]
fn the_overtones_of_a_note_ring_on_after_the_blow_and_only_the_highest_die_away_fast() {
    // Middle C. On the piano that was measured the first tone fell by about 16 dB in half a
    // second, the fourth by about 7 and the tones near 4 kHz by 20 and more. A string whose
    // overtones all die away faster than its first tone sounds as if it was plucked.
    let sound = struck(MIDDLE_C, blow_on_strings_alike(), 0.8);
    let [first, fourth, sixteenth] = [1.0, 4.0, 16.0].map(|number| fell(&sound, overtone(MIDDLE_C, number)));
    assert!((10.0..22.0).contains(&first), "the first tone: {first} dB");
    assert!(fourth < first, "the fourth: {fourth} dB");
    assert!(sixteenth > fourth + 10.0, "the sixteenth: {sixteenth} dB");
}

#[test]
fn the_overtones_ring_for_as_long_as_they_are_set_to_sing_and_the_first_tone_as_long_as_ever() {
    let with = |sing: f32| {
        let sound = struck(MIDDLE_C, Blow { sing, ..blow_on_strings_alike() }, 0.8);
        let start = level(&sound, 0.0, pitch(MIDDLE_C));
        (fell(&sound, pitch(MIDDLE_C)), fell(&sound, overtone(MIDDLE_C, 4.0)), start)
    };
    let (short, as_measured, long) = (with(0.0), with(0.5), with(1.0));
    // With the least of it the bridge takes every tone as fast, as it did before S6.29.
    assert!(short.1 > short.0, "{short:?}");
    assert!(short.1 > as_measured.1 + 6.0 && as_measured.1 > long.1 + 1.0, "{short:?} {as_measured:?} {long:?}");
    for other in [short, long] {
        assert!((other.0 - as_measured.0).abs() < 1.5, "the first tone falls {other:?} {as_measured:?}");
        assert!(db(other.2 / as_measured.2).abs() < 1.0, "the first tone starts {other:?} {as_measured:?}");
    }
}

#[test]
fn a_lid_that_is_less_open_lets_less_of_the_high_tones_out_and_the_first_tone_as_loud() {
    let with = |lid_hz: f32| struck(MIDDLE_C, Blow { lid_hz, ..blow(3.0) }, 0.3);
    let (shut, as_measured, open) = (with(LID_HZ / 4.0), with(LID_HZ), with(LID_HZ * 4.0));
    // The twelfth tone of middle C is near 3 kHz.
    let (first, twelfth) = (pitch(MIDDLE_C), overtone(MIDDLE_C, 12.0));
    let louder = |sound: &[f32], than: &[f32], hz: f32| db(level(sound, 0.0, hz) / level(than, 0.0, hz));
    let (less, more) = (louder(&shut, &as_measured, twelfth), louder(&open, &as_measured, twelfth));
    assert!(less < -6.0 && more > 4.0, "the twelfth tone: {less} dB and {more} dB");
    let (less, more) = (louder(&shut, &as_measured, first), louder(&open, &as_measured, first));
    assert!(less.abs() < 0.5 && more.abs() < 0.5, "the first tone: {less} dB and {more} dB");
}

#[test]
fn the_bridge_takes_the_low_tones_of_a_low_key_more_slowly_than_its_higher_ones() {
    // The C two octaves below middle C, at 65 Hz. The bridge hardly gives way to so slow a
    // movement, so the first tone stays in the string. The sixth, near 400 Hz, goes into
    // the bridge several times as fast.
    let sound = struck(36, blow(3.0), 1.4);
    let hz = pitch(36);
    let fell = |times: f32| db(level(&sound, 0.1, times * hz) / level(&sound, 1.1, times * hz));
    assert!(fell(1.0) < 3.0, "{} dB in a second", fell(1.0));
    assert!(fell(6.0) > fell(1.0) + 3.0, "{} dB in a second", fell(6.0));
}

#[test]
fn strings_that_are_tuned_alike_die_away_sooner() {
    // Strings that are a little apart do not pull at the bridge together for long: what they
    // do against each other stays in them, and is heard as the long end of a note.
    let after = |apart: f32| {
        let sound = struck(MIDDLE_C, Blow { apart, ..blow(3.0) }, 3.2);
        db(loud(&sound, 3.0) / loud(&sound, 0.05))
    };
    let (alike, apart) = (after(0.0), after(1.0));
    assert!(apart > alike + 10.0, "{apart} {alike}");
}

#[test]
fn the_ring_makes_a_note_longer_and_no_louder() {
    let with = |ring: f32| struck(MIDDLE_C, Blow { ring, ..blow(3.0) }, 1.2);
    let (short, long) = (with(0.5), with(2.0));
    let start = db(loud(&long, 0.0) / loud(&short, 0.0));
    let (fall_short, fall_long) = (db(loud(&short, 0.0) / loud(&short, 1.0)), db(loud(&long, 0.0) / loud(&long, 1.0)));
    assert!(start.abs() < 3.0, "{start}");
    assert!(fall_short > fall_long + 8.0, "{fall_short} {fall_long}");
}

#[test]
fn a_damper_stops_the_strings_of_a_key_and_the_top_keys_have_none() {
    let let_go = |key: i32| {
        let mut note = PianoNote::new(RATE);
        note.strike(&Key::of(key as f32), pitch(key), 0.0, &blow(3.0), &Stiffness::new(RATE));
        let mut sound: Vec<f32> = (0..(0.5 * RATE) as usize).map(|_| note.frame().0).collect();
        note.damp(true);
        sound.extend((0..(0.6 * RATE) as usize).map(|_| note.frame().0));
        (db(loud(&sound, 1.0) / loud(&sound, 0.4)), note.quiet())
    };
    let (fell, quiet) = let_go(MIDDLE_C);
    assert!(fell < -50.0 && quiet, "{fell} dB");
    let (fell, quiet) = let_go(96);
    assert!(fell > -30.0 && !quiet, "the top key rings on: {fell} dB");
}

#[test]
fn a_key_that_is_struck_again_goes_on_from_where_its_strings_are() {
    let stiffness = Stiffness::new(RATE);
    let key = Key::of(MIDDLE_C as f32);
    let mut note = PianoNote::new(RATE);
    note.strike(&key, pitch(MIDDLE_C), 0.0, &blow(4.0), &stiffness);
    let mut sound: Vec<f32> = (0..(0.3 * RATE) as usize).map(|_| note.frame().0).collect();
    // A very soft second blow: the loud note is still there after it.
    note.strike(&key, pitch(MIDDLE_C), 0.0, &blow(0.3), &stiffness);
    sound.extend((0..(0.2 * RATE) as usize).map(|_| note.frame().0));
    let soft_alone = struck(MIDDLE_C, blow(0.3), 0.2);
    let over = db(loud(&sound, 0.35) / loud(&soft_alone, 0.05));
    let step = db(loud(&sound, 0.35) / loud(&sound, 0.2));
    assert!(over > 8.0, "{over}");
    assert!(step.abs() < 10.0, "{step}");
}

#[test]
fn the_strings_are_quiet_until_they_are_struck_and_again_when_they_have_died_away() {
    let mut note = PianoNote::new(RATE);
    assert!(note.quiet());
    assert_eq!(note.frame(), (0.0, 0.0));
    let high = 84;
    note.strike(&Key::of(high as f32), pitch(high), 0.0, &blow(3.0), &Stiffness::new(RATE));
    assert!(!note.quiet());
    let frames = (0..(10.0 * RATE) as usize).take_while(|_| {
        note.frame();
        !note.quiet()
    });
    let seconds = frames.count() as f32 / RATE;
    assert!((1.0..6.0).contains(&seconds), "{seconds} s");
}

#[test]
fn every_key_stays_within_bounds_however_it_is_played() {
    let stiffness = Stiffness::new(RATE);
    for key in (9..=120).step_by(3) {
        for speed in [0.0, 0.3, 8.0] {
            let mut note = PianoNote::new(RATE);
            let blow = Blow { speed, hardness: 8.0, apart: 3.0, ring: 4.0, sing: 1.0, lid_hz: 9000.0 };
            note.strike(&Key::of(key as f32), pitch(key), 2.0, &blow, &stiffness);
            let mut most = 0.0f32;
            for frame in 0..(0.5 * RATE) as usize {
                // Struck again and again while it rings.
                if frame % 4000 == 3999 {
                    note.strike(&Key::of(key as f32), pitch(key), 2.0, &blow, &stiffness);
                }
                let (sound, knock) = note.frame();
                assert!(sound.is_finite() && knock.is_finite() && knock >= 0.0, "key {key} at {speed} m/s");
                most = most.max(sound.abs());
            }
            assert!(most < 8.0, "key {key} at {speed} m/s: {most}");
        }
    }
}

// ---- The board

/// What a board gives for one click, for so many seconds.
fn clicked(board: &mut Board, seconds: f32) -> Vec<[f32; 2]> {
    (0..(seconds * RATE) as usize).map(|frame| board.frame(if frame == 0 { 1.0 } else { 0.0 })).collect()
}

#[test]
fn a_board_rings_for_the_time_it_is_given_and_is_not_the_same_on_both_sides() {
    const MS: [f32; 8] = [2.9, 4.1, 5.3, 6.7, 8.3, 10.1, 12.7, 15.1];
    let mut board = Board::new(RATE, MS, 0.4, 0.2);
    let rung = clicked(&mut board, 0.5);
    let left: Vec<f32> = rung.iter().map(|sides| sides[0]).collect();
    // It falls by 60 dB in 0.4 seconds: by 30 dB from 0.05 to 0.25 seconds.
    let fell = db(loud(&left, 0.25) / loud(&left, 0.05));
    assert!((-38.0..-26.0).contains(&fell), "{fell} dB");
    assert!(rung.iter().any(|sides| (sides[0] - sides[1]).abs() > 0.05));

    // Told to ring for longer, it does.
    let mut board = Board::new(RATE, MS, 0.4, 0.2);
    board.ring(RATE, 4.0);
    let left: Vec<f32> = clicked(&mut board, 0.5).iter().map(|sides| sides[0]).collect();
    let fell = db(loud(&left, 0.25) / loud(&left, 0.05));
    assert!((-8.0..-1.5).contains(&fell), "{fell} dB");
}
