//! Finding the notes in a recording of a voice, and singing it again at other pitches.

use noot_dsp::found::{Cut, Found, find, hz_of, note_of};
use noot_dsp::sing::{Singing, Want};
use noot_dsp::voice::{Buzz, Resonance};

const RATE: f64 = 48_000.0;
/// The resonances of the mouth in "ah".
const AH: [(f32, f32); 3] = [(730.0, 80.0), (1090.0, 100.0), (2440.0, 160.0)];

/// What a test has the voice do at one moment: a note (0 is breath, with no pitch) and how loud.
type Tune = fn(f64) -> (f32, f32);

/// A voice that sings "ah" to a tune. Breath is noise.
fn sung(seconds: f64, tune: Tune) -> Vec<f32> {
    let (mut buzz, mut mouth) = (Buzz::default(), [Resonance::default(); 3]);
    AH.iter().zip(&mut mouth).for_each(|((hz, wide), one)| one.set(*hz, *wide, RATE as f32));
    let mut noise = 1u32;
    let frame = |n: usize| {
        let (note, loud) = tune(n as f64 / RATE);
        noise = noise.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let source = match note > 0.0 {
            true => buzz.next((hz_of(note) / RATE) as f32, 0.7, 0.0),
            false => (noise >> 16) as f32 / 65_536.0 * 0.1 - 0.05,
        };
        mouth.iter_mut().fold(source * loud, |sound, one| one.next(sound)) * 0.3
    };
    (0..(seconds * RATE) as usize).map(frame).collect()
}

/// The recording sung again. `change` says what is different at each frame of it.
fn again(sound: &[f32], found: &Found, speed: f64, smaller: f64, higher: impl Fn(f64) -> f64) -> Vec<f32> {
    let frame = |n: i64| [usize::try_from(n).ok().and_then(|n| sound.get(n)).copied().unwrap_or(0.0); 2];
    let mut voice = Singing::default();
    let one = |n: usize| {
        let at = n as f64 * speed;
        let pitched = found.pitch[((at / found.hop) as usize).min(found.pitch.len() - 1)] > 0.0;
        let want = Want { at, speed, own: 1.0, higher: pitched.then(|| higher(at)), smaller, level: 1.0 };
        voice.next(frame, &found.marks, RATE, &want)[0]
    };
    (0..(sound.len() as f64 / speed) as usize).map(one).collect()
}

/// The pitches that were found in the middle of a sound.
fn held(found: &Found) -> &[f32] {
    let hops = found.pitch.len();
    &found.pitch[hops / 4..hops * 3 / 4]
}

/// How loud a band of the sound is, in dB.
fn band(sound: &[f32], from: f64, to: f64) -> f64 {
    let sound = &sound[sound.len() / 4..][..24_000];
    let mut power = 0.0;
    let mut hz = from;
    while hz < to {
        let (mut re, mut im) = (0.0, 0.0);
        for (n, x) in sound.iter().enumerate() {
            let fade = 0.5 - 0.5 * (std::f64::consts::TAU * n as f64 / sound.len() as f64).cos();
            let turn = std::f64::consts::TAU * hz * n as f64 / RATE;
            (re, im) = (re + *x as f64 * fade * turn.cos(), im + *x as f64 * fade * turn.sin());
        }
        power += re * re + im * im;
        hz += 4.0;
    }
    10.0 * power.log10()
}

#[test]
fn the_pitch_of_a_held_note_is_found_to_a_few_cents_from_a_low_voice_to_a_high_one() {
    let tunes: [(f32, Tune); 5] = [
        (40.0, |_| (40.0, 1.0)),
        (48.3, |_| (48.3, 1.0)),
        (57.0, |_| (57.0, 1.0)),
        (69.0, |_| (69.0, 1.0)),
        (81.0, |_| (81.0, 1.0)),
    ];
    for (note, tune) in tunes {
        let found = find(&sung(0.6, tune), RATE);
        let worst = held(&found).iter().map(|x| (x - note).abs()).fold(0.0, f32::max);
        assert!(worst < 0.05, "{note}: off by {worst} semitones");
    }
    assert_eq!(note_of(440.0), 69.0);
}

#[test]
fn breath_and_silence_have_no_pitch() {
    let found = find(&sung(1.0, |t| if t < 0.3 { (0.0, 1.0) } else { (60.0, if t < 0.6 { 1.0 } else { 0.0 }) }), RATE);
    let pitched = |from: f64, to: f64| {
        found.pitch[(from * 200.0) as usize..(to * 200.0) as usize].iter().filter(|pitch| **pitch > 0.0).count()
    };
    assert_eq!((pitched(0.02, 0.28), pitched(0.32, 0.58), pitched(0.65, 1.0)), (0, 51, 0));
}

#[test]
fn each_turn_of_the_wave_has_one_mark() {
    let found = find(&sung(0.6, |t| (57.0 + 3.0 * t as f32, 1.0)), RATE);
    let turns: f64 = (0..6000).map(|n| hz_of(57.0 + 3.0 * n as f32 * 1e-4) * 1e-4).sum();
    assert!((found.marks.len() as f64 - turns).abs() < 7.0, "{} marks for {turns} turns", found.marks.len());
    for two in found.marks.windows(2) {
        let wanted = RATE / hz_of(57.0 + 3.0 * (two[0] / RATE) as f32);
        assert!((two[1] - two[0] - wanted).abs() < 0.03 * wanted, "{} and not {wanted}", two[1] - two[0]);
    }
}

/// Four notes: two beside each other, the second of them with vibrato, then breath, then one
/// that is sung twice.
fn four_notes(t: f64) -> (f32, f32) {
    let vibrato = 0.5 * (std::f64::consts::TAU * 5.5 * t).sin() as f32;
    match t {
        t if t < 0.5 => (57.2, 1.0),
        t if t < 1.3 => (60.0 + vibrato, 1.0),
        t if t < 1.5 => (0.0, 1.0),
        t => (64.0, if (t - 1.9).abs() < 0.03 { 0.2 } else { 1.0 }),
    }
}

#[test]
fn the_notes_are_found_where_they_were_sung_and_vibrato_is_one_note() {
    let found = find(&sung(2.4, four_notes), RATE);
    let split = found.notes(0.5);
    let seconds = |hop: usize| hop as f64 / 200.0;
    let notes: Vec<_> = split.notes.iter().map(|n| (seconds(n.start), seconds(n.end), n.pitch)).collect();
    let wanted = [(0.0, 0.5, 57.2), (0.5, 1.3, 60.0), (1.5, 1.9, 64.0), (1.9, 2.4, 64.0)];
    assert_eq!(notes.len(), wanted.len(), "{notes:?}");
    for (note, wanted) in notes.iter().zip(wanted) {
        let near = (note.0 - wanted.0).abs() < 0.04 && (note.1 - wanted.1).abs() < 0.04;
        assert!(near && (note.2 - wanted.2).abs() < 0.12, "{note:?} and not {wanted:?}");
    }
    assert!(found.notes(0.0).notes.len() <= 4 && found.notes(1.0).notes.len() >= 4, "the slider says how readily");
}

#[test]
fn notes_are_cut_in_two_and_joined_by_hand() {
    let found = find(&sung(2.0, |t| (if t < 1.0 { 60.0 } else { 62.0 }, 1.0)), RATE);
    let notes = |cuts: &[Cut]| {
        let notes = found.notes_cut(0.5, cuts).notes;
        notes.iter().map(|note| (note.start, note.end, note.pitch.round())).collect::<Vec<_>>()
    };
    let [(start, middle, 60.0), (next, end, 62.0)] = notes(&[])[..] else { panic!("{:?}", notes(&[])) };
    assert!(middle == next && middle.abs_diff(200) < 6);
    assert_eq!(notes(&[Cut::InTwo(100)]), [(start, 100, 60.0), (100, middle, 60.0), (middle, end, 62.0)]);
    assert_eq!(notes(&[Cut::Join(200)]).len(), 1);
    // One after the other, so that what was cut can be joined again.
    assert_eq!(notes(&[Cut::InTwo(100), Cut::Join(100)]), notes(&[]));
    assert_eq!(notes(&[Cut::InTwo(start + 3), Cut::Join(100)]), notes(&[]), "too short, and no two notes meet there");
}

#[test]
fn what_the_pitch_does_inside_a_note_is_drift_slide_or_vibrato() {
    // It slides up from two semitones below, drifts up by 0.3, and has vibrato of a quarter.
    let tune = |t: f64| {
        let slide = if t < 0.1 { -2.0 + 20.0 * t } else { 0.0 };
        let vibrato = if t > 0.3 { 0.25 * (std::f64::consts::TAU * 6.0 * t).sin() } else { 0.0 };
        ((60.0 + slide + 0.3 * (t - 0.5) + vibrato) as f32, 1.0)
    };
    let found = find(&sung(1.0, tune), RATE);
    let split = found.notes(0.5);
    let [note] = split.notes[..] else { panic!("{:?}", split.notes) };
    assert!((note.pitch - 60.0).abs() < 0.1);
    assert!(split.slide[4] < -1.0 && split.drift[4] == 0.0, "the start is a slide: {}", split.slide[4]);
    let middle = 120..160;
    assert!(split.slide[middle.clone()].iter().all(|x| *x == 0.0));
    let drift = split.drift[middle.clone()].iter().fold(0f32, |most, x| most.max((x - 0.05).abs()));
    assert!(drift < 0.12, "the vibrato is not in the drift: {drift}");
    let vibrato = middle.map(|n| found.pitch[n] - note.pitch - split.drift[n]).fold(0.0, f32::max);
    assert!((vibrato - 0.25).abs() < 0.08, "{vibrato}");
}

#[test]
fn sung_again_as_it_was_it_is_the_recording() {
    let sound = sung(2.0, four_notes);
    let found = find(&sound, RATE);
    let same = again(&sound, &found, 1.0, 1.0, |_| 1.0);
    let power = |sound: &mut dyn Iterator<Item = f32>| sound.map(|x| x * x).sum::<f32>();
    let off = power(&mut sound.iter().zip(&same).map(|(a, b)| a - b)) / power(&mut sound.iter().copied());
    assert!(off < 0.003, "{} dB below it", -10.0 * off.log10());
}

#[test]
fn a_voice_that_is_moved_up_or_down_has_the_new_pitch_and_the_same_mouth() {
    let sound = sung(1.2, |_| (50.0, 1.0));
    let found = find(&sound, RATE);
    // The first resonance of "ah", and the gap above the second.
    let shape = |sound: &[f32]| band(sound, 500.0, 950.0) - band(sound, 1500.0, 2100.0);
    for by in [-7.0, -2.5, 4.0, 12.0] {
        let moved = again(&sound, &found, 1.0, 1.0, |_| 2f64.powf(by / 12.0));
        let heard = find(&moved, RATE);
        let worst = held(&heard).iter().map(|x| (x - 50.0 - by as f32).abs()).fold(0.0, f32::max);
        assert!(worst < 0.1, "moved by {by}: off by {worst}");
        assert!((shape(&moved) - shape(&sound)).abs() < 5.0, "moved by {by}: {} {}", shape(&moved), shape(&sound));
        let louder = band(&moved, 100.0, 3000.0) - band(&sound, 100.0, 3000.0);
        assert!(louder.abs() < 3.0, "moved by {by} it is {louder} dB louder");
    }
}

#[test]
fn a_voice_is_as_loud_at_another_pitch_and_so_is_one_that_hums() {
    // Nearly all of a hum ("mmm") is its lowest tone, which is not there an octave higher.
    let hum = |n: usize| {
        let turn = std::f64::consts::TAU * hz_of(57.0) * n as f64 / RATE;
        (0.3 * turn.sin() + 0.06 * (2.0 * turn).sin()) as f32
    };
    let sounds = [sung(1.0, |_| (57.0, 1.0)), (0..RATE as usize).map(hum).collect()];
    for (sound, name) in sounds.iter().zip(["ah", "mmm"]) {
        let found = find(sound, RATE);
        let power = |sound: &[f32]| sound[12_000..36_000].iter().map(|x| x * x).sum::<f32>();
        for step in [-7.0, -3.0, 4.0, 7.0, 12.0] {
            let moved = again(sound, &found, 1.0, 1.0, |_| 2f64.powf(step / 12.0));
            let louder = 10.0 * (power(&moved) / power(sound)).log10();
            assert!(louder.abs() < 1.0, "{name} moved by {step}: {louder} dB");
        }
    }
}

#[test]
fn a_smaller_throat_has_higher_resonances_at_the_same_pitch() {
    let sound = sung(1.2, |_| (45.0, 1.0));
    let found = find(&sound, RATE);
    let small = again(&sound, &found, 1.0, 1.3, |_| 1.0);
    let worst = held(&find(&small, RATE)).iter().map(|x| (x - 45.0).abs()).fold(0.0, f32::max);
    assert!(worst < 0.1, "off by {worst}");
    // The third resonance is at 2440 Hz, and then at 3170.
    let up = |sound: &[f32]| band(sound, 2950.0, 3400.0) - band(sound, 2250.0, 2650.0);
    assert!(up(&small) - up(&sound) > 15.0, "{} {}", up(&sound), up(&small));
}

#[test]
fn sung_more_slowly_it_lasts_longer_at_the_same_pitch() {
    let sound = sung(1.2, |_| (55.0, 1.0));
    let found = find(&sound, RATE);
    for speed in [0.5, 0.8, 1.6] {
        let other = again(&sound, &found, speed, 1.0, |_| 1.0);
        assert_eq!(other.len(), (sound.len() as f64 / speed) as usize);
        let worst = held(&find(&other, RATE)).iter().map(|x| (x - 55.0).abs()).fold(0.0, f32::max);
        assert!(worst < 0.1, "at {speed}: off by {worst}");
    }
}
