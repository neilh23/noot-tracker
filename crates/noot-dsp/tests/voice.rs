//! The voice that sings: the buzz of the vocal folds and the resonances of the mouth.
// Tests are not real-time code.
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

use noot_dsp::voice::{Buzz, MAN, Mouth, RESONANCES, Resonance, SPEECH, VOWELS};
use std::f64::consts::TAU;

const RATE: f32 = 48_000.0;

/// How loud the steady tone of `hz` is in the second half of a sound.
fn level(sound: &[f32], hz: f32) -> f64 {
    let (mut re, mut im, mut all) = (0.0, 0.0, 0.0);
    let half = sound.len() / 2;
    for (i, x) in sound[half..].iter().enumerate() {
        // The stretch fades in and out, so that its ends do not count as tones of their own.
        let window = 0.5 - 0.5 * (TAU * (i as f64 + 0.5) / half as f64).cos();
        let angle = TAU * hz as f64 * i as f64 / RATE as f64;
        re += window * *x as f64 * angle.cos();
        im -= window * *x as f64 * angle.sin();
        all += window;
    }
    2.0 * re.hypot(im) / all
}

/// A second of the buzz of a voice.
fn buzz(hz: f32, effort: f32, growl: f32) -> Vec<f32> {
    let mut buzz = Buzz::default();
    (0..RATE as usize).map(|_| buzz.next(hz / RATE, effort, growl)).collect()
}

/// How much louder a quiet tone of `hz` comes out of the mouth than it went in, with the
/// mouth held for a sound whose resonances the table has at `at`.
fn lifts(mouth: &Mouth, at: [f32; 3], hz: f32) -> f64 {
    let mut resonances = [Resonance::default(); RESONANCES];
    for (resonance, (at, wide)) in resonances.iter_mut().zip(mouth.resonances(at)) {
        resonance.set(at, wide, RATE);
    }
    let tone = |i: usize| (TAU * hz as f64 * i as f64 / RATE as f64).sin() as f32;
    let through = |i: usize| resonances.iter_mut().fold(tone(i), |x, resonance| resonance.next(x));
    let out: Vec<f32> = (0..24_000).map(through).collect();
    level(&out, hz)
}

// ---- The buzz

#[test]
fn the_buzz_of_a_voice_is_a_tone_at_its_pitch_with_all_of_its_overtones() {
    let voice = buzz(110.0, 0.5, 0.0);
    let (first, between) = (level(&voice, 110.0), level(&voice, 165.0));
    assert!(first > 0.1, "{first}");
    assert!(between < first / 300.0, "nothing between the overtones: {between}");
    for overtone in 2..=20 {
        let here = level(&voice, 110.0 * overtone as f32);
        assert!(here > first / 300.0, "overtone {overtone} is there: {here}");
    }
    let mean = voice.iter().sum::<f32>() / voice.len() as f32;
    assert!(mean.abs() < 0.01, "it is centred: {mean}");
}

#[test]
fn a_voice_that_is_pushed_harder_is_brighter() {
    let bright = |effort: f32| {
        let voice = buzz(110.0, effort, 0.0);
        level(&voice, 110.0 * 30.0) / level(&voice, 110.0)
    };
    assert!(bright(0.9) > 2.0 * bright(0.5), "{} {}", bright(0.9), bright(0.5));
    assert!(bright(0.5) > 2.0 * bright(0.1), "{} {}", bright(0.5), bright(0.1));
}

#[test]
fn a_growl_is_a_second_voice_an_octave_below() {
    let below = |growl: f32| {
        let voice = buzz(220.0, 0.5, growl);
        level(&voice, 110.0) / level(&voice, 220.0)
    };
    assert!(below(0.0) < 0.001, "{}", below(0.0));
    assert!(below(1.0) > 0.3, "{}", below(1.0));
    assert!(below(0.5) > below(0.0) && below(0.5) < below(1.0));
}

/// The loudest tone under 6,000 Hz in a second of the buzz that is not one of its overtones,
/// against the note itself. Such a tone is an overtone from above the top of the range,
/// which is 24,000 Hz here, that folded back. Under 6,000 Hz is where the mouth lets it by.
fn folded_back(hz: f32, effort: f32) -> f64 {
    let voice = buzz(hz, effort, 0.0);
    let overtones = (1..).map(|overtone| overtone as f32 * hz).skip_while(|at| *at < 24_000.0);
    let lands = |at: f32| (at % RATE).min(RATE - at % RATE);
    let not_an_overtone = |at: &f32| (at / hz - (at / hz).round()).abs() > 0.05;
    let heard = overtones.take_while(|at| *at < 200_000.0).map(lands).filter(|at| *at > 20.0 && *at < 6000.0);
    heard.filter(not_an_overtone).map(|at| level(&voice, at)).fold(0.0, f64::max) / level(&voice, hz)
}

#[test]
fn little_of_the_buzz_of_a_high_voice_folds_back_from_the_top_of_the_range() {
    assert!(folded_back(880.0, 0.5) < 0.002, "54 dB under the note: {}", folded_back(880.0, 0.5));
    // The top note of a high voice, pushed as hard as it goes.
    assert!(folded_back(1046.5, 1.0) < 0.01, "40 dB under the note: {}", folded_back(1046.5, 1.0));
}

// ---- The mouth

#[test]
fn a_resonance_lifts_what_is_at_its_pitch_and_passes_what_is_far_below() {
    let lifts = |hz: f32| {
        let mut resonance = Resonance::default();
        resonance.set(1000.0, 80.0, RATE);
        let out: Vec<f32> =
            (0..24_000).map(|i| resonance.next((TAU * hz as f64 * i as f64 / RATE as f64).sin() as f32)).collect();
        level(&out, hz)
    };
    assert!((lifts(50.0) - 1.0).abs() < 0.05, "{}", lifts(50.0));
    assert!(lifts(1000.0) > 10.0, "{}", lifts(1000.0));
    // The peak is 80 Hz wide: 40 Hz to each side it is at 0.7 of its height.
    assert!((lifts(960.0) / lifts(1000.0) - 0.7).abs() < 0.05 && (lifts(1040.0) / lifts(1000.0) - 0.7).abs() < 0.05);
    assert!(lifts(4000.0) < 0.2, "{}", lifts(4000.0));
}

#[test]
fn the_resonances_of_each_vowel_are_where_the_table_says() {
    let mouth = Mouth::default();
    for vowel in &SPEECH[..VOWELS] {
        // The first two are peaks: what is 110 Hz to either side is lifted less.
        for which in [0, 1] {
            let peak = vowel.at[which];
            let (at, under, over) = (
                lifts(&mouth, vowel.at, peak),
                lifts(&mouth, vowel.at, peak - 110.0),
                lifts(&mouth, vowel.at, peak + 110.0),
            );
            assert!(at > under && at > over, "{}: resonance {} at {peak} Hz", vowel.name, which + 1);
        }
        // The third can be so near the second that the two are one hump, as in "er". Above
        // it the lift falls away.
        let third = vowel.at[2];
        assert!(lifts(&mouth, vowel.at, third) > 2.0 * lifts(&mouth, vowel.at, third + 400.0), "{}", vowel.name);
    }
}

#[test]
fn the_sounds_of_speech_are_fifteen_vowels_and_then_the_consonants() {
    let names: Vec<&str> = SPEECH.iter().map(|sound| sound.name).collect();
    assert_eq!(names[..VOWELS].join(" "), "ee i e a ah aw uu oo uh er ay eye oy ow oh");
    assert_eq!(names[VOWELS..].join(" "), "p b t d k g f v th dh s z sh zh h ch j m n ng l r w y");
    assert!(SPEECH[..VOWELS].iter().all(|vowel| vowel.voiced == 1.0 && vowel.ms == 0.0));
    assert!(SPEECH[VOWELS..].iter().all(|consonant| consonant.ms > 0.0));
}

#[test]
fn a_bigger_singer_has_every_resonance_lower() {
    let at = SPEECH[4].at;
    let sized = |size: f32| Mouth { size, ..Mouth::default() }.resonances(at).map(|(at, _)| at);
    let (child, woman, man, giant) = (sized(0.2), sized(0.5), sized(MAN), sized(1.0));
    assert_eq!(man[..3], at, "the table is for a man");
    for n in 0..RESONANCES {
        assert!(child[n] > woman[n] && woman[n] > man[n] && man[n] > giant[n]);
        assert!((woman[n] / man[n] - woman[0] / man[0]).abs() < 0.001, "all by the same amount");
    }
    assert!((woman[0] / man[0] - 1.17).abs() < 0.02, "a woman's are about a sixth higher: {}", woman[0] / man[0]);
}

#[test]
fn the_jaw_the_tongue_and_the_lips_each_move_resonances_of_their_own() {
    let at = SPEECH[8].at;
    let plain = Mouth::default().resonances(at).map(|(at, _)| at);
    let held = |mouth: Mouth| mouth.resonances(at).map(|(at, _)| at);

    let open = held(Mouth { open: 1.0, ..Mouth::default() });
    assert!(open[0] > 1.4 * plain[0] && open[1..] == plain[1..], "the jaw moves the first");
    let shut = held(Mouth { open: 0.0, ..Mouth::default() });
    assert!(shut[0] < plain[0] / 1.4);

    let front = held(Mouth { front: 1.0, ..Mouth::default() });
    assert!(front[1] > 1.4 * plain[1] && front[0] == plain[0] && front[2..] == plain[2..], "the tongue the second");
    let back = held(Mouth { front: 0.0, ..Mouth::default() });
    assert!(back[1] < plain[1] / 1.4);

    let round = held(Mouth { round: 1.0, ..Mouth::default() });
    assert!(round[1] < plain[1] && round[2] < plain[2] && round[0] == plain[0], "the lips the second and third");
    let spread = held(Mouth { round: 0.0, ..Mouth::default() });
    assert!(spread[1] > plain[1] && spread[2] > plain[2]);
}

// ---- The overtone

/// A second of a voice on the C below middle C through a mouth, as how loud each of its
/// overtones is: the note itself is at 1.
fn overtones(mouth: &Mouth) -> Vec<f64> {
    const DRONE: f32 = 130.81;
    let mut buzz = Buzz::default();
    let mut resonances = [Resonance::default(); RESONANCES];
    for (resonance, (at, wide)) in resonances.iter_mut().zip(mouth.resonances(SPEECH[8].at)) {
        resonance.set(at, wide, RATE);
    }
    let mut sing = || resonances.iter_mut().fold(buzz.next(DRONE / RATE, 0.8, 0.0), |x, resonance| resonance.next(x));
    let voice: Vec<f32> = (0..RATE as usize).map(|_| sing() * mouth.level()).collect();
    assert!(voice.iter().all(|x| x.abs() < 40.0));
    (0..=16).map(|overtone| level(&voice, DRONE * overtone as f32)).collect()
}

#[test]
fn the_overtone_that_is_picked_out_is_louder_than_the_ones_beside_it() {
    const DRONE: f32 = 130.81;
    let plain = overtones(&Mouth::default());
    for picked in [6, 8, 9, 10, 12] {
        let whistled = overtones(&Mouth { overtone: 1.0, whistle: DRONE * picked as f32, ..Mouth::default() });
        let (here, under, over) = (whistled[picked], whistled[picked - 1], whistled[picked + 1]);
        assert!(here > 4.0 * under && here > 4.0 * over, "overtone {picked}: {under} {here} {over}");
        assert!(here > whistled[1], "it is louder than the note itself: {here} {}", whistled[1]);
        let (here, under, over) = (plain[picked], plain[picked - 1], plain[picked + 1]);
        assert!(here < 4.0 * under || here < 4.0 * over, "an ordinary voice picks none out");
    }
}
