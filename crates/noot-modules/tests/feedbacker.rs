//! The Feedbacker: tones of its own ring at overtones of the input, as the feedback of a loud
//! amplifier does, and the input and those tones go through a tube stage.
// Tests are not real-time code.
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

use noot_module_api::host::Instance;
use noot_module_api::*;
use noot_modules::Feedbacker;
use noot_modules::feedbacker::*;
use std::f32::consts::TAU;

const RATE: f32 = 48_000.0;
const CHUNK: usize = 64;

/// A Feedbacker and its settings. Sound goes in, and what comes out is kept.
struct Stage {
    module: Instance,
    params: Vec<f32>,
    /// What its meter read after each chunk: how loud the feedback tone is, in %.
    meter: Vec<f32>,
}

impl Stage {
    /// As a new module is.
    fn new() -> Self {
        let table = table::<Feedbacker>();
        let params = table.descriptor.params.as_slice().iter().map(|p| p.default).collect();
        Self { module: Instance::new(table, RATE as f64, CHUNK).unwrap(), params, meter: Vec::new() }
    }

    /// With the feedback tone alone at the output, a tube stage that changes as little as it
    /// can, and feedback that comes fast: so that a test measures the feedback itself.
    fn feedback_alone() -> Self {
        Self::new().set(RIDE, 1.0).set(DRIVE, 0.0).set(WARMTH, 0.0).set(LEVEL, 0.0).set(ONSET, 100.0)
    }

    /// With the input alone at the output, and a tube stage that changes as little as it
    /// can: so that a test measures what one setting of the tube stage does.
    fn input_alone() -> Self {
        Self::new().set(RIDE, 0.0).set(DRIVE, 0.0).set(WARMTH, 0.0).set(LEVEL, 0.0)
    }

    fn set(mut self, param: usize, value: f32) -> Self {
        self.params[param] = value;
        self
    }

    /// What comes out while `input` goes in on both sides.
    fn play(&mut self, input: &[f32]) -> Vec<f32> {
        let mut out = Vec::new();
        for sound in input.chunks(CHUNK) {
            let both = [sound, sound].concat();
            let mut output = vec![0.0; 2 * sound.len()];
            let mut meter = [0.0];
            let (inputs, outputs) = ([both.as_ptr()], [output.as_mut_ptr()]);
            let chunk = RawProcess {
                frames: sound.len() as u32,
                n_events: 0,
                inputs: inputs.as_ptr(),
                outputs: outputs.as_ptr(),
                events: std::ptr::null(),
                params: self.params.as_ptr(),
                samples: std::ptr::null(),
                loops: std::ptr::null(),
                slices: std::ptr::null(),
                meters: meter.as_mut_ptr(),
                zones: std::ptr::null(),
                sent: std::ptr::null_mut(),
                text: std::ptr::null(),
                sound_in: std::ptr::null(),
                late: 0,
                asked: std::ptr::null_mut(),
                song: std::ptr::null(),
                voice: std::ptr::null(),
                scale: std::ptr::null(),
                pieces: std::ptr::null(),
                behind: 0,
                linked: 0,
            };
            assert!(self.module.process(&chunk));
            assert_eq!(output[..sound.len()], output[sound.len()..], "both sides are treated alike");
            out.extend(&output[..sound.len()]);
            self.meter.push(meter[0]);
        }
        out
    }

    /// How loud the feedback tone is now, in % of all that its tube can give.
    fn rings(&self) -> f32 {
        self.meter[self.meter.len() - 1]
    }

    /// How loud the feedback tone is, in %, once `input` has gone in.
    fn rings_after(mut self, input: &[f32]) -> f32 {
        self.play(input);
        self.rings()
    }
}

fn frames(seconds: f32) -> usize {
    (seconds * RATE) as usize
}

/// A pure tone.
fn tone(hz: f32, level: f32, seconds: f32) -> Vec<f32> {
    (0..frames(seconds)).map(|i| level * (TAU * hz * i as f32 / RATE).sin()).collect()
}

fn silence(seconds: f32) -> Vec<f32> {
    vec![0.0; frames(seconds)]
}

/// How loud the part of a sound is that is a steady tone of `hz`, in dB. A tone at full level is 0.
fn level_at(sound: &[f32], hz: f32) -> f32 {
    let turn = |i: usize| (TAU as f64) * hz as f64 * i as f64 / RATE as f64;
    let (mut sin, mut cos) = (0.0, 0.0);
    for (i, x) in sound.iter().enumerate() {
        sin += *x as f64 * turn(i).sin();
        cos += *x as f64 * turn(i).cos();
    }
    (20.0 * (2.0 * sin.hypot(cos) / sound.len() as f64).max(1e-9).log10()) as f32
}

/// The frequency of a sound that is one tone, from the times it crosses the middle upwards.
fn pitch(sound: &[f32]) -> f32 {
    let ups: Vec<f32> = (1..sound.len())
        .filter(|i| sound[i - 1] < 0.0 && sound[*i] >= 0.0)
        .map(|i| i as f32 - sound[i] / (sound[i] - sound[i - 1]))
        .collect();
    if ups.len() < 2 { 0.0 } else { RATE * (ups.len() - 1) as f32 / (ups[ups.len() - 1] - ups[0]) }
}

/// How far a frequency is from another, in hundredths of a semitone.
fn cents(hz: f32, from: f32) -> f32 {
    1200.0 * (hz / from).log2()
}

/// A note with overtones, as a string or a reed has: each overtone quieter than the one
/// under it. `hz` says how high it is at each time, in seconds.
fn note(hz: impl Fn(f32) -> f32, level: f32, seconds: f32) -> Vec<f32> {
    let mut turn = 0.0f64;
    (0..frames(seconds))
        .map(|i| {
            turn += hz(i as f32 / RATE) as f64 / RATE as f64;
            level * (1..=6).map(|n| ((TAU as f64 * turn * n as f64).sin() / n as f64) as f32).sum::<f32>() / 1.6
        })
        .collect()
}

/// Three notes at once, as pure tones: C, E and G.
const CHORD: [f32; 3] = [262.0, 330.0, 392.0];

fn chord(seconds: f32) -> Vec<f32> {
    let [c, e, g] = CHORD.map(|hz| tone(hz, 1.0, seconds));
    (0..c.len()).map(|i| 0.3 * (c[i] + 0.8 * e[i] + 0.6 * g[i])).collect()
}

/// Hiss: every frequency at once.
fn hiss(level: f32, seconds: f32) -> Vec<f32> {
    let mut seed = 1u32;
    let mut next = || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) as f32 / (1 << 23) as f32 - 1.0
    };
    (0..frames(seconds)).map(|_| level * next()).collect()
}

fn peak(sound: &[f32]) -> f32 {
    sound.iter().fold(0.0, |peak, x| peak.max(x.abs()))
}

/// The last tenth of a second of a sound.
fn end(sound: &[f32]) -> &[f32] {
    &sound[sound.len() - frames(0.1)..]
}

// ---- What rings

#[test]
fn a_note_starts_a_feedback_tone_at_its_overtone_that_is_nearest_to_the_voice() {
    // The voice is at 700 Hz: of the overtones of a note of 220 Hz, 660 Hz is the nearest.
    let out = Stage::feedback_alone().play(&tone(220.0, 0.5, 1.0));
    assert!(level_at(end(&out), 660.0) > -6.0, "{}", level_at(end(&out), 660.0));
    assert!(level_at(end(&out), 440.0) < -40.0 && level_at(end(&out), 880.0) < -40.0);
    // With the voice at 420 Hz it is 440 Hz.
    let out = Stage::feedback_alone().set(VOICE, 420.0).play(&tone(220.0, 0.5, 1.0));
    assert!(level_at(end(&out), 440.0) > -6.0 && level_at(end(&out), 660.0) < -40.0);
    // A note that is over the voice rings on itself.
    let out = Stage::feedback_alone().play(&tone(900.0, 0.5, 1.0));
    assert!(level_at(end(&out), 900.0) > -6.0 && level_at(end(&out), 1800.0) < -40.0);
}

#[test]
fn the_switch_overtone_picks_the_overtone_that_rings() {
    for times in 1..=5 {
        let stage = Stage::feedback_alone().set(OVERTONE, times as f32).set(VOICE, 600.0).set(WIDTH, 4.0);
        let out = { stage }.play(&tone(200.0, 0.5, 1.0));
        let rings = pitch(end(&out));
        assert!(cents(rings, 200.0 * times as f32).abs() < 3.0, "{times} times 200 Hz: it rings at {rings}");
    }
}

#[test]
fn the_voice_and_its_width_say_which_tones_can_ring() {
    // A feedback tone at the note itself, 220 Hz: far under a voice at 700 Hz.
    let on_the_note = || Stage::feedback_alone().set(OVERTONE, 1.0);
    let narrow = on_the_note().set(WIDTH, 1.0).rings_after(&tone(220.0, 0.5, 1.0));
    let wide = on_the_note().set(WIDTH, 4.0).rings_after(&tone(220.0, 0.5, 1.0));
    assert!(narrow < 1.0 && wide > 20.0, "narrow {narrow}, wide {wide}");
    // It rings louder still with the voice moved to it.
    let moved = on_the_note().set(WIDTH, 1.0).set(VOICE, 220.0).rings_after(&tone(220.0, 0.5, 1.0));
    assert!(moved > wide + 20.0, "moved {moved}");
}

#[test]
fn a_chord_gives_as_many_feedback_tones_as_the_setting_tones_allows() {
    let octaves = CHORD.map(|hz| 2.0 * hz);
    let stage = |tones: f32| Stage::feedback_alone().set(OVERTONE, 2.0).set(WIDTH, 4.0).set(TONES, tones);
    let levels = |out: &[f32]| octaves.map(|hz| level_at(end(out), hz));
    // One tone: the feedback is at the octave of one note of the chord.
    let one = levels(&stage(0.0).play(&chord(1.0)));
    let rings = |levels: [f32; 3]| levels.iter().filter(|level| **level > -8.0).count();
    let silent = |levels: [f32; 3]| levels.iter().filter(|level| **level < -30.0).count();
    assert!(rings(one) == 1 && silent(one) == 2, "{one:?}");
    let two = levels(&stage(1.0).play(&chord(1.0)));
    assert!(rings(two) == 2 && silent(two) == 1, "{two:?}");
    let mut three = stage(2.0);
    let all = levels(&three.play(&chord(1.0)));
    assert!(rings(all) == 3, "{all:?}");

    // Turned down to one tone while the chord sounds, two of the three are let go.
    three.params[TONES] = 0.0;
    let left = levels(&three.play(&chord(0.5)));
    assert!(rings(left) == 1 && silent(left) == 2, "{left:?}");

    // A note that is far quieter than the loudest one starts nothing: here the G, 20 dB down.
    let [c, e, g] = CHORD.map(|hz| tone(hz, 0.3, 1.0));
    let uneven: Vec<f32> = (0..c.len()).map(|i| c[i] + e[i] + 0.1 * g[i]).collect();
    let heard = levels(&stage(2.0).play(&uneven));
    assert!(heard[0] > -8.0 && heard[1] > -8.0 && heard[2] < -30.0, "{heard:?}");
}

#[test]
fn tones_that_ring_at_the_same_place_ring_once() {
    // Two notes a fifth apart. The overtone of each that is nearest to the voice is 660 Hz.
    let (a, e) = (tone(220.0, 0.3, 1.0), tone(330.0, 0.3, 1.0));
    let fifth: Vec<f32> = (0..a.len()).map(|i| a[i] + e[i]).collect();
    let one = Stage::feedback_alone().rings_after(&fifth);
    let room_for_two = Stage::feedback_alone().set(TONES, 1.0).rings_after(&fifth);
    assert!(one > 80.0 && (room_for_two - one).abs() < 1.0, "{one} and {room_for_two}");
}

#[test]
fn a_feedback_tone_can_be_high_and_is_then_as_loud_and_as_well_in_tune_as_a_low_one() {
    let stage = || Stage::feedback_alone().set(DAMPING, 0.0).set(OVERTONE, 2.0);
    let mut low = stage().set(VOICE, 660.0);
    low.play(&tone(330.0, 0.5, 1.0));
    let mut high = stage().set(VOICE, 3960.0);
    high.play(&tone(1980.0, 0.5, 1.0));
    assert!(low.rings() > 80.0 && (high.rings() - low.rings()).abs() < 3.0, "{} and {}", low.rings(), high.rings());
    // Left to ring by itself, it stays at the overtone.
    let rings = pitch(end(&high.play(&silence(1.0))));
    assert!(cents(rings, 3960.0).abs() < 2.0, "{rings}");

    // Nothing rings above 5 kHz: here it would be at four times 1500 Hz.
    let too_high = stage().set(OVERTONE, 4.0).set(VOICE, 4000.0).set(WIDTH, 4.0);
    assert!(too_high.rings_after(&tone(1500.0, 0.5, 1.0)) < 1.0);
}

#[test]
fn a_new_note_lets_the_old_feedback_go_and_starts_its_own() {
    let mut stage = Stage::feedback_alone();
    let first = stage.play(&note(|_| 220.0, 0.5, 1.0));
    assert!(level_at(end(&first), 660.0) > -6.0);
    // B: its third overtone is at 741 Hz.
    let second = stage.play(&note(|_| 247.0, 0.5, 1.0));
    assert!(level_at(end(&second), 741.0) > -6.0 && level_at(end(&second), 660.0) < -30.0);
}

#[test]
fn an_input_that_is_quieter_than_wakes_at_starts_no_feedback() {
    // A note at -50 dB.
    let quiet = tone(220.0, 0.003, 1.0);
    assert_eq!(Stage::feedback_alone().rings_after(&quiet), 0.0);
    assert!(Stage::feedback_alone().set(THRESHOLD, -60.0).rings_after(&quiet) > 50.0);
}

#[test]
fn it_falls_asleep_at_half_the_level_that_wakes_it() {
    // It wakes at -40 dB. All of the damping, so that the tone is gone soon after it falls asleep.
    let mut stage = Stage::feedback_alone().set(DAMPING, 1.0);
    stage.play(&tone(220.0, 0.02, 1.0));
    assert!(stage.rings() > 80.0);
    // The note goes on a little under the level that wakes it: it stays awake.
    stage.play(&tone(220.0, 0.007, 1.0));
    assert!(stage.rings() > 80.0, "{}", stage.rings());
    // Under half that level it falls asleep.
    stage.play(&tone(220.0, 0.003, 1.0));
    assert!(stage.rings() < 0.1, "{}", stage.rings());
}

#[test]
fn feedback_that_had_not_come_when_the_note_stopped_does_not_come_later() {
    // A note that is far shorter than the onset, and no damping.
    let mut stage = Stage::feedback_alone().set(ONSET, 2000.0).set(DAMPING, 0.0);
    stage.play(&[tone(220.0, 0.5, 0.3), silence(3.0)].concat());
    assert!(stage.meter.iter().all(|reads| *reads < 1.0), "{}", peak(&stage.meter));
    // The same note held for long enough does bring it.
    assert!(stage.rings_after(&tone(220.0, 0.5, 3.0)) > 80.0);
}

#[test]
fn a_short_noise_starts_no_feedback_and_silence_gives_silence() {
    let mut stage = Stage::feedback_alone();
    stage.play(&[hiss(0.5, 0.03), silence(1.0)].concat());
    assert!(stage.meter.iter().all(|reads| *reads < 0.5), "{:?}", peak(&stage.meter));

    let out = Stage::new().play(&silence(0.5));
    assert!(out.iter().all(|x| *x == 0.0));
}

// ---- How the feedback comes, holds and goes

#[test]
fn the_feedback_tone_is_as_loud_for_a_quiet_note_as_for_a_loud_one() {
    let quiet = Stage::feedback_alone().rings_after(&tone(220.0, 0.02, 1.0));
    let loud = Stage::feedback_alone().rings_after(&tone(220.0, 0.9, 1.0));
    assert!(quiet > 80.0 && (quiet - loud).abs() < 1.0, "quiet {quiet}, loud {loud}");
    // It also comes as fast for the one as for the other.
    let comes = [0.02, 0.9].map(|level| comes_in(&mut Stage::feedback_alone(), &tone(220.0, level, 1.0)));
    assert!((comes[0] - comes[1]).abs() < 0.01, "{comes:?}");
}

#[test]
fn over_50_percent_the_feedback_holds_itself_and_under_it_the_tone_goes_with_the_note() {
    // With no damping, so that only the feedback says how long the tone lasts.
    let stage = |feedback: f32| Stage::feedback_alone().set(DAMPING, 0.0).set(FEEDBACK, feedback);
    let sound = [note(|_| 220.0, 0.5, 1.0), silence(1.0)].concat();
    assert!(stage(0.6).rings_after(&sound) > 80.0);
    assert!(stage(0.4).rings_after(&sound) < 0.01);
    // While the note sounds, feedback under 50 % makes its overtone a little louder.
    let (little, more) =
        (stage(0.25).rings_after(&sound[..frames(1.0)]), stage(0.45).rings_after(&sound[..frames(1.0)]));
    assert!(little > 0.05 && more > 3.0 * little && more < 20.0, "little {little}, more {more}");
}

#[test]
fn more_feedback_makes_the_tone_louder_and_gives_it_more_edge() {
    let stage = |feedback: f32| Stage::feedback_alone().set(FEEDBACK, feedback);
    let levels = [0.55, 0.7, 1.0].map(|feedback| stage(feedback).rings_after(&tone(220.0, 0.5, 2.0)));
    assert!(levels[0] > 30.0 && levels[1] > levels[0] + 20.0 && levels[2] > levels[1] + 2.0, "{levels:?}");
    // Edge: the third overtone of the feedback tone, against the tone.
    let edge = |feedback: f32| {
        let out = stage(feedback).play(&tone(220.0, 0.5, 2.0));
        level_at(end(&out), 1980.0) - level_at(end(&out), 660.0)
    };
    assert!(edge(1.0) > edge(0.55) + 10.0, "{} and {}", edge(0.55), edge(1.0));
}

/// How many seconds the feedback tone takes to get half as loud as it gets.
fn comes_in(stage: &mut Stage, input: &[f32]) -> f32 {
    stage.play(input);
    let half = stage.rings() / 2.0;
    stage.meter.iter().position(|reads| *reads >= half).unwrap() as f32 * CHUNK as f32 / RATE
}

#[test]
fn the_onset_is_how_long_the_feedback_takes_to_come() {
    let fast = comes_in(&mut Stage::feedback_alone().set(ONSET, 200.0), &tone(220.0, 0.5, 4.0));
    let slow = comes_in(&mut Stage::feedback_alone().set(ONSET, 2000.0), &tone(220.0, 0.5, 4.0));
    // A tenth of a second goes by before a tone counts as heard.
    assert!((0.2..0.45).contains(&fast) && (1.4..2.2).contains(&slow), "fast {fast} s, slow {slow} s");
}

/// How many seconds the feedback tone takes to fall by 60 dB once the note has stopped.
fn dies_away_in(damping: f32) -> f32 {
    let mut stage = Stage::feedback_alone().set(DAMPING, damping);
    stage.play(&tone(220.0, 0.5, 1.0));
    let full = stage.rings();
    stage.meter.clear();
    stage.play(&silence(12.0));
    stage.meter.iter().position(|reads| *reads < full / 1000.0).unwrap() as f32 * CHUNK as f32 / RATE
}

#[test]
fn damping_sets_how_fast_the_feedback_dies_away_once_the_input_has_stopped() {
    let times = [0.25, 0.5, 1.0].map(dies_away_in);
    // The input counts as stopped a tenth of a second after its last sound.
    assert!((9.0..10.2).contains(&times[0]), "{times:?}");
    assert!((2.9..3.3).contains(&times[1]), "{times:?}");
    assert!((0.3..0.5).contains(&times[2]), "{times:?}");
}

#[test]
fn the_feedback_dies_away_evenly_and_what_has_died_away_is_gone() {
    let mut stage = Stage::feedback_alone().set(DAMPING, 0.5);
    stage.play(&tone(220.0, 0.5, 1.0));
    let out = stage.play(&silence(7.0));
    // As many dB in each half second as in the one before: 10.
    let levels: Vec<f32> =
        out[frames(0.5)..frames(2.5)].chunks(frames(0.5)).map(|part| level_at(part, 660.0)).collect();
    for pair in levels.windows(2) {
        assert!((pair[0] - pair[1] - 10.0).abs() < 1.0, "{levels:?}");
    }
    assert!(peak(end(&out)) < 1e-6 && stage.rings() < 1e-6, "{}", peak(end(&out)));

    // The same note again brings the feedback again, and it takes its onset again.
    stage.params[ONSET] = 1000.0;
    stage.meter.clear();
    let comes = comes_in(&mut stage, &tone(220.0, 0.5, 2.0));
    assert!(stage.rings() > 80.0 && comes > 0.6, "{} after {comes} s", stage.rings());
}

#[test]
fn with_no_damping_the_feedback_goes_on_for_ever() {
    let mut stage = Stage::feedback_alone().set(DAMPING, 0.0);
    stage.play(&tone(220.0, 0.5, 1.0));
    let full = stage.rings();
    let out = stage.play(&silence(30.0));
    assert!(full > 80.0 && (stage.rings() - full).abs() < 0.5, "{full} and then {}", stage.rings());
    // It goes on at the pitch it had: within two hundredths of a semitone of the overtone.
    assert!(cents(pitch(end(&out)), 660.0).abs() < 2.0, "{}", pitch(end(&out)));
}

#[test]
fn the_button_swell_brings_feedback_at_any_setting_and_holds_it_while_it_is_held() {
    // Little feedback, and all of the damping: no tone holds itself.
    let mut stage = Stage::feedback_alone().set(FEEDBACK, 0.2).set(DAMPING, 1.0);
    stage.play(&tone(220.0, 0.5, 1.0));
    assert!(stage.rings() < 1.0);
    stage.params[SWELL] = 1.0;
    stage.play(&tone(220.0, 0.5, 1.0));
    assert!(stage.rings() > 80.0, "{}", stage.rings());
    // Held, the tone does not die away when the input stops.
    stage.play(&silence(3.0));
    assert!(stage.rings() > 80.0, "{}", stage.rings());
    // Let go, it is as the settings say.
    stage.params[SWELL] = 0.0;
    stage.play(&silence(1.0));
    assert!(stage.rings() < 0.01, "{}", stage.rings());
}

// ---- Staying in tune

#[test]
fn the_feedback_stays_in_step_with_the_overtone_of_a_steady_note() {
    let out = Stage::feedback_alone().play(&note(|_| 220.0, 0.5, 3.0));
    // In step, the two do not beat against each other.
    let rings = pitch(&out[frames(1.0)..]);
    assert!((rings - 660.0).abs() < 0.01, "{rings}");
}

/// How far the feedback tone is from the third overtone of a note that wavers, in hundredths
/// of a semitone: the average (RMS) over a second. `sound` makes the note from its pitch.
fn off_the_note(depth: f32, speed: f32, sound: impl Fn(&dyn Fn(f32) -> f32) -> Vec<f32>) -> f32 {
    let wavers = move |t: f32| 220.0 * 2f32.powf(depth * (TAU * speed * t).sin() / 1200.0);
    let out = Stage::feedback_alone().play(&sound(&wavers));
    // The pitch of each fiftieth of a second. What comes out is 24 frames late.
    let part = frames(0.02);
    let off: Vec<f32> = (frames(1.0)..frames(2.0) - part)
        .step_by(part / 2)
        .map(|start| cents(pitch(&out[start..start + part]), 3.0 * wavers((start + part / 2 - 24) as f32 / RATE)))
        .collect();
    (off.iter().map(|c| c * c).sum::<f32>() / off.len() as f32).sqrt()
}

#[test]
fn the_feedback_follows_a_note_that_wavers_or_bends() {
    let with_overtones = |hz: &dyn Fn(f32) -> f32| note(hz, 0.5, 2.0);
    // Vibrato: 15 hundredths of a semitone each way, 6 times a second.
    let vibrato = off_the_note(15.0, 6.0, with_overtones);
    assert!(vibrato < 3.0, "{vibrato}");
    // A bend of a semitone each way, in a second.
    let bend = off_the_note(100.0, 1.0, with_overtones);
    assert!(bend < 2.0, "{bend}");

    // A pure tone has no overtone to keep in step with. The feedback then goes by what it
    // hears of the tone itself, which is later: it follows a slow bend, less closely.
    let pure = |hz: &dyn Fn(f32) -> f32| {
        let mut turn = 0.0;
        let sound = (0..frames(2.0)).map(|i| {
            turn += hz(i as f32 / RATE) / RATE;
            0.5 * (TAU * turn).sin()
        });
        sound.collect()
    };
    let slow_bend = off_the_note(100.0, 0.25, pure);
    assert!(slow_bend < 12.0, "{slow_bend}");
}

#[test]
fn when_a_note_that_wavers_stops_the_feedback_goes_on_at_the_pitch_that_the_note_had() {
    // Wide vibrato, stopped where the note is at its highest: 40 hundredths over the middle.
    let wavers = |t: f32| 220.0 * 2f32.powf(40.0 * (TAU * 5.0 * t).sin() / 1200.0);
    let mut stage = Stage::feedback_alone().set(DAMPING, 0.0);
    stage.play(&note(wavers, 0.5, 2.05));
    let out = stage.play(&silence(1.0));
    let rings = cents(pitch(end(&out)), 660.0);
    assert!((rings - 40.0).abs() < 10.0, "{rings} hundredths over the middle");
}

// ---- The ride and the tube stage

#[test]
fn the_ride_goes_from_the_input_alone_to_the_feedback_alone() {
    // A feedback tone at the octave of the note, which the tube stage does not add by itself.
    let stage = |ride: f32| Stage::feedback_alone().set(OVERTONE, 2.0).set(VOICE, 440.0).set(RIDE, ride);
    let levels = |out: &[f32]| [220.0, 440.0].map(|hz| level_at(end(out), hz));
    let input = tone(220.0, 0.25, 1.5);
    let [note, feedback] = levels(&stage(0.0).play(&input));
    assert!(note > -13.0 && feedback < -60.0, "the input alone: {note} and {feedback}");
    let [note, feedback] = levels(&stage(1.0).play(&input));
    assert!(note < -60.0 && feedback > -6.0, "the feedback alone: {note} and {feedback}");
    let [note, feedback] = levels(&stage(0.5).play(&input));
    assert!(note > -20.0 && feedback > -10.0, "both: {note} and {feedback}");

    // The feedback goes on ringing while it is not heard: it is there as soon as the ride is moved.
    let mut stage = stage(0.0);
    stage.play(&input);
    stage.params[RIDE] = 1.0;
    assert!(level_at(end(&stage.play(&input[..frames(0.15)])), 440.0) > -6.0);
}

#[test]
fn with_no_drive_a_quiet_sound_comes_through_the_tube_stage_as_it_was_and_the_module_says_how_late() {
    let mut stage = Stage::input_alone();
    let late = stage.module.latency();
    assert_eq!(late, 24);
    let input = tone(441.0, 0.05, 0.2);
    let out = stage.play(&input);
    // How far what comes out is from what went in `late` frames before, at the most.
    let off = |late: usize| (frames(0.1)..frames(0.2)).map(|i| (out[i] - input[i - late]).abs()).fold(0.0, f32::max);
    assert!(off(24) < 0.0025, "it was off by {}", off(24));
    let nearest = (20..29).min_by(|a, b| off(*a).total_cmp(&off(*b))).unwrap();
    assert_eq!(nearest, 24, "a frame sooner or later is further off");
}

#[test]
fn drive_pushes_the_sound_into_the_tube_stage_which_rounds_it_off() {
    // The third overtone of a tone, against the tone: the mark of a wave that is rounded off.
    let third = |drive: f32, level: f32| {
        let out = Stage::input_alone().set(DRIVE, drive).play(&tone(300.0, level, 0.5));
        level_at(end(&out), 900.0) - level_at(end(&out), 300.0)
    };
    assert!(third(0.0, 0.05) < -60.0, "{}", third(0.0, 0.05));
    assert!(third(0.5, 0.05) < -30.0 && third(0.5, 0.05) > -50.0, "{}", third(0.5, 0.05));
    assert!(third(1.0, 0.05) > -20.0, "{}", third(1.0, 0.05));
    // A loud sound is rounded off with no drive at all.
    assert!(third(0.0, 1.0) > -30.0, "{}", third(0.0, 1.0));
}

#[test]
fn warmth_adds_the_octave_takes_the_top_off_and_lifts_the_body() {
    let stage = |warmth: f32| Stage::input_alone().set(WARMTH, warmth);
    // The octave of a tone that is driven, against the tone.
    let octave = |warmth: f32| {
        let out = stage(warmth).set(DRIVE, 0.5).play(&tone(300.0, 0.5, 0.5));
        level_at(end(&out), 600.0) - level_at(end(&out), 300.0)
    };
    assert!(octave(0.0) < -60.0 && octave(1.0) > -30.0, "{} and {}", octave(0.0), octave(1.0));
    // How loud a quiet tone comes out.
    let passes = |warmth: f32, hz: f32| level_at(end(&stage(warmth).play(&tone(hz, 0.05, 0.5))), hz) + 26.0;
    assert!(
        passes(0.0, 8000.0) > -3.5 && passes(1.0, 8000.0) < -15.0,
        "{} and {}",
        passes(0.0, 8000.0),
        passes(1.0, 8000.0)
    );
    assert!(
        passes(0.0, 110.0).abs() < 0.2 && (passes(1.0, 110.0) - 3.0).abs() < 0.3,
        "{} and {}",
        passes(0.0, 110.0),
        passes(1.0, 110.0)
    );
    assert!(passes(1.0, 1000.0).abs() < 1.0, "the middle is left as it is: {}", passes(1.0, 1000.0));
    // A curve that leans moves the middle of the wave. That is taken out again.
    let out = stage(1.0).set(DRIVE, 0.5).play(&tone(300.0, 0.5, 1.0));
    let middle = end(&out).iter().sum::<f32>() / end(&out).len() as f32;
    assert!(middle.abs() < 0.002, "{middle}");
}

#[test]
fn a_warm_tube_stage_gives_way_under_a_loud_sound_and_comes_back() {
    let loud = [tone(300.0, 1.0, 0.5), silence(1.0), tone(300.0, 1.0, 0.1)].concat();
    let peaks = |warmth: f32| {
        let out = Stage::input_alone().set(WARMTH, warmth).set(DRIVE, 0.5).play(&loud);
        // The top of the wave: as the sound starts, once it has gone on for a while, and as
        // it starts again after a rest.
        [0.0, 0.4, 1.5].map(|from| out[frames(from)..frames(from + 0.01)].iter().fold(0f32, |top, x| top.max(*x)))
    };
    let [starts, goes_on, again] = peaks(1.0);
    assert!(goes_on < 0.75 * starts && (again - starts).abs() < 0.03, "{starts}, {goes_on}, {again}");
    let [starts, goes_on, _] = peaks(0.0);
    assert!((goes_on - starts).abs() < 0.05, "with no warmth it does not: {starts}, {goes_on}");
}

#[test]
fn the_level_sets_how_loud_what_comes_out_is_and_the_tube_stage_is_its_limit() {
    let input = tone(997.0, 0.05, 0.2);
    let full = peak(end(&Stage::input_alone().play(&input)));
    let half = peak(end(&Stage::input_alone().set(LEVEL, -6.0).play(&input)));
    assert!((half / full - 0.501).abs() < 0.005, "{half} of {full}");

    // Everything turned up, and a chord and a hiss that are far over full level.
    for warmth in [0.0, 1.0] {
        let stage = Stage::new().set(DRIVE, 1.0).set(FEEDBACK, 1.0).set(TONES, 2.0).set(SWELL, 1.0).set(LEVEL, 0.0);
        let mut stage = stage.set(WARMTH, warmth);
        let (notes, noise) = (peak(&stage.play(&chord(1.0))), peak(&stage.play(&hiss(8.0, 1.0))));
        // The curve of the tube ends at 1. Taking off what is above the hearing range adds
        // a little to that, and more for a hiss.
        assert!(notes > 0.9 && notes < 1.35 && noise < 1.6, "warmth {warmth}: {notes} and {noise}");
    }
}
