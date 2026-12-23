//! The granular synth: a note is a cloud of small pieces of a sample.
// Tests are not real-time code.
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

use noot_module_api::host::Instance;
use noot_module_api::*;
use noot_modules::{Granular, granular};
use std::f64::consts::TAU;

const RATE: usize = 48_000;

/// A granular synth with a sample in its slot. It begins with nothing left to chance: every
/// piece comes from the same place, in tune, in the middle and forwards.
struct Stage {
    module: Instance,
    params: Vec<f32>,
    sample: Vec<f32>,
    part: RawLoop,
    events: Vec<Event>,
}

impl Stage {
    fn new(sample: Vec<f32>) -> Self {
        let table = table::<Granular>();
        let params = table.descriptor.params.as_slice().iter().map(|param| param.default).collect();
        let module = Instance::new(table, RATE as f64, 64).unwrap();
        let stage = Self { module, params, sample, part: RawLoop::default(), events: Vec::new() };
        let still = [granular::SCATTER, granular::DETUNE, granular::SPREAD, granular::POSITION, granular::VOLUME];
        still.into_iter().fold(stage, |stage, param| stage.set(param, 0.0)).set(granular::ATTACK, 0.5)
    }

    fn set(mut self, param: usize, value: f32) -> Self {
        self.params[param] = value;
        self
    }

    /// A key, counted from C-4, where the sample plays at the pitch it was recorded at.
    fn key(&mut self, kind: u32, key: i32, velocity: f32) {
        let pitch = 440.0 * 2f64.powf((key as f64 - 9.0) / 12.0);
        self.events.push(Event { offset: 0, kind, note: key as u32, step: 60 + key, pitch, velocity });
    }

    /// Holds a key, and gives both sides of what is heard once it is at its level.
    fn hold(mut self, key: i32, frames: usize) -> [Vec<f32>; 2] {
        self.key(NOTE_ON, key, 1.0);
        self.run(9600);
        self.run(frames)
    }

    fn run(&mut self, frames: usize) -> [Vec<f32>; 2] {
        let mut heard = [Vec::new(), Vec::new()];
        while heard[0].len() < frames {
            let n = 64.min(frames - heard[0].len());
            let sample = RawSample {
                data: self.sample.as_ptr(),
                frames: self.sample.len() as u32,
                channels: !self.sample.is_empty() as u32,
                rate: RATE as f64,
            };
            let mut out = vec![0.0f32; 2 * n];
            let (port, events) = ([out.as_mut_ptr()], std::mem::take(&mut self.events));
            let chunk = RawProcess {
                frames: n as u32,
                n_events: events.len() as u32,
                inputs: std::ptr::null(),
                outputs: port.as_ptr(),
                events: events.as_ptr(),
                params: self.params.as_ptr(),
                samples: &sample,
                loops: &self.part,
                slices: std::ptr::null(),
                meters: std::ptr::null_mut(),
                zones: std::ptr::null(),
                sent: std::ptr::null_mut(),
                text: std::ptr::null(),
                sound_in: std::ptr::null(),
                late: 0,
                asked: std::ptr::null_mut(),
                song: &Song::STOPPED,
                voice: std::ptr::null(),
                scale: std::ptr::null(),
                pieces: std::ptr::null(),
                behind: 0,
            };
            assert!(self.module.process(&chunk));
            heard[0].extend(&out[..n]);
            heard[1].extend(&out[n..]);
        }
        heard
    }
}

fn tone(hz: f64, frames: usize) -> Vec<f32> {
    (0..frames).map(|n| (TAU * hz * n as f64 / RATE as f64).sin() as f32).collect()
}

/// Two seconds: a tone that climbs a step in each half second.
fn four_tones() -> Vec<f32> {
    [200.0, 400.0, 800.0, 1600.0].into_iter().flat_map(|hz| tone(hz, RATE / 2)).collect()
}

/// How much of a sound is at a pitch, from 0 to 1 for a tone at full level.
fn at(sound: &[f32], hz: f64) -> f64 {
    let part = |turn: f64| -> f64 {
        let wave = |n: usize| (TAU * (hz * n as f64 / RATE as f64 + turn)).sin();
        sound.iter().enumerate().map(|(n, x)| *x as f64 * wave(n)).sum::<f64>() * 2.0 / sound.len() as f64
    };
    part(0.0).hypot(part(0.25))
}

/// Which of the tones of the sample is heard the loudest.
fn loudest(sound: &[f32]) -> f64 {
    [200.0, 400.0, 800.0, 1600.0].into_iter().max_by(|a, b| at(sound, *a).total_cmp(&at(sound, *b))).unwrap()
}

fn level(sound: &[f32]) -> f32 {
    (sound.iter().map(|x| x * x).sum::<f32>() / sound.len() as f32).sqrt()
}

#[test]
fn the_first_note_of_a_new_granular_synth_is_not_faded_in() {
    // The first hundredth of a second of a note that is the first thing a new module plays,
    // and of the same note in a module that was silent for a second before it.
    let mut new = Stage::new(tone(400.0, RATE));
    new.key(NOTE_ON, 0, 1.0);
    let new = level(&new.run(480)[0]);
    let mut later = Stage::new(tone(400.0, RATE));
    later.run(RATE);
    later.key(NOTE_ON, 0, 1.0);
    let later = level(&later.run(480)[0]);
    assert!(later > 0.001 && (new / later - 1.0).abs() < 0.02, "{new} against {later}");
}

#[test]
fn the_volume_of_the_granular_synth_glides_to_where_it_is_turned() {
    let mut stage = Stage::new(tone(400.0, RATE));
    stage.key(NOTE_ON, 0, 1.0);
    let before = level(&stage.run(RATE / 5)[0][RATE / 5 - 960..]);
    stage.params[granular::VOLUME] = -60.0;
    let after = stage.run(5760)[0].clone();
    assert!(level(&after[..96]) > 0.5 * before, "no step down at once, which would click");
    assert!(level(&after[4800..]) < 0.01 * before, "down after a tenth of a second");
}

#[test]
fn a_held_key_holds_the_moment_of_the_sample_that_the_position_is_at() {
    for (position, hz) in [(0.1, 200.0), (0.35, 400.0), (0.6, 800.0), (0.85, 1600.0)] {
        let stage = Stage::new(four_tones()).set(granular::POSITION, position).set(granular::SCATTER, 20.0);
        // Far longer than the sample.
        let [sound, _] = stage.hold(0, 3 * RATE);
        for second in sound.chunks(RATE) {
            assert_eq!(loudest(second), hz, "at {position}");
        }
    }
}

#[test]
fn the_place_travels_through_the_sample_and_the_pitch_stays() {
    // At half speed a tone lasts a second, and the first 0.2 seconds were not kept.
    let [sound, _] = Stage::new(four_tones()).set(granular::TRAVEL, 0.5).hold(0, 4 * RATE);
    let tones: Vec<f64> = (0..4).map(|n| loudest(&sound[n * RATE..n * RATE + RATE / 2])).collect();
    assert_eq!(tones, [200.0, 400.0, 800.0, 1600.0]);
    // It goes round to the start, and it goes back.
    let back =
        Stage::new(four_tones()).set(granular::TRAVEL, -1.0).set(granular::POSITION, 0.5).hold(0, 2 * RATE)[0].clone();
    let tones: Vec<f64> = (0..4).map(|n| loudest(&back[n * RATE / 2..n * RATE / 2 + RATE / 5])).collect();
    assert_eq!(tones, [400.0, 200.0, 1600.0, 800.0]);
}

#[test]
fn at_the_speed_and_the_pitch_it_was_recorded_at_the_sample_comes_out_as_it_was() {
    let sample = tone(330.0, 2 * RATE);
    let mut stage = Stage::new(sample.clone()).set(granular::TRAVEL, 1.0).set(granular::DENSITY, 4.0);
    stage.key(NOTE_ON, 0, 1.0);
    let [sound, _] = stage.run(RATE);
    // Four pieces that are all alike add up to more than four that are not.
    let louder = 2.0 / 1.5f32.sqrt();
    for n in (9600..RATE).step_by(7) {
        assert!((sound[n] - sample[n] * louder).abs() < 0.01, "at {n}: {} and {}", sound[n], sample[n] * louder);
    }
}

#[test]
fn a_key_sets_the_pitch_and_the_pitch_setting_moves_it() {
    let middle = || Stage::new(tone(400.0, 2 * RATE)).set(granular::SCATTER, 50.0).set(granular::POSITION, 0.5);
    assert!(at(&middle().hold(12, RATE)[0], 800.0) > 5.0 * at(&middle().hold(12, RATE)[0], 400.0));
    let down = middle().set(granular::PITCH, -12.0).hold(0, RATE)[0].clone();
    assert!(at(&down, 200.0) > 5.0 * at(&down, 400.0));
    let root = middle().set(granular::ROOT, 72.0).hold(12, RATE)[0].clone();
    assert!(at(&root, 400.0) > 5.0 * at(&root, 800.0), "C-5 is the root now");
}

#[test]
fn a_piece_can_be_played_backwards() {
    // A tone that dies away fast, over and over: backwards it swells.
    let hits: Vec<f32> = (0..RATE).map(|n| (-((n % 4800) as f32) / 600.0).exp()).collect();
    let one = |backwards| {
        let stage = Stage::new(hits.clone()).set(granular::SIZE, 100.0).set(granular::DENSITY, 1.0);
        stage.set(granular::BACKWARDS, backwards).hold(0, 4800)[0].clone()
    };
    let falls = |sound: &[f32]| sound.windows(2).map(|two| (two[0] - two[1]).max(0.0).powi(2)).sum::<f32>();
    let rises = |sound: &[f32]| sound.windows(2).map(|two| (two[1] - two[0]).max(0.0).powi(2)).sum::<f32>();
    let (forwards, backwards) = (one(0.0), one(1.0));
    assert!((falls(&forwards) - rises(&backwards)).abs() < 0.2 * falls(&forwards));
    assert!(level(&forwards) > 0.01 && forwards != backwards);
}

#[test]
fn chance_spreads_the_pieces_and_a_note_makes_the_same_choices_each_time() {
    let wide = || {
        let stage = Stage::new(four_tones()).set(granular::POSITION, 0.5).set(granular::SCATTER, 500.0);
        stage.set(granular::SPREAD, 1.0).set(granular::BACKWARDS, 0.5).hold(0, RATE)
    };
    let [left, right] = wide();
    assert!(at(&left, 400.0) > 0.02 && at(&left, 800.0) > 0.02, "from both sides of the place");
    assert!(left != right);
    assert_eq!([left, right], wide(), "a render comes out the same each time");
    let [left, right] = Stage::new(four_tones()).hold(0, 4800);
    assert_eq!(left, right, "with no spread it is in the middle");
}

#[test]
fn more_pieces_are_not_much_louder_and_short_ones_are_not_too_many() {
    let noise: Vec<f32> =
        tone(1.0, 2 * RATE).iter().enumerate().map(|(n, _)| ((n * n * 7919) % 2003) as f32 / 1001.5 - 1.0).collect();
    let loud = |density| {
        let stage = Stage::new(noise.clone()).set(granular::POSITION, 0.5).set(granular::SCATTER, 400.0);
        level(&stage.set(granular::DENSITY, density).hold(0, RATE)[0])
    };
    let (few, many) = (loud(3.0), loud(16.0));
    assert!((many / few - 1.0).abs() < 0.2, "{few} and {many}");
}

#[test]
fn a_note_starts_at_once_dies_away_when_it_is_let_go_and_is_cut_without_a_click() {
    let mut stage = Stage::new(tone(150.0, RATE)).set(granular::SIZE, 400.0).set(granular::RELEASE, 100.0);
    stage.key(NOTE_ON, 0, 1.0);
    assert!(level(&stage.run(960)[0]) > 0.3, "the cloud is there from the start, however long the pieces are");
    stage.key(NOTE_OFF, 0, 0.0);
    stage.run(RATE / 2);
    assert_eq!(level(&stage.run(960)[0]), 0.0);
    stage.key(NOTE_ON, 0, 1.0);
    stage.run(9600);
    stage.key(NOTE_CUT, 0, 0.0);
    let cut = stage.run(960)[0].clone();
    let step = cut.windows(2).map(|two| (two[1] - two[0]).abs()).fold(0.0, f32::max);
    assert!(step < 0.1 && level(&cut[480..]) == 0.0, "{step}");
}

#[test]
fn only_the_part_between_the_loop_points_is_used_and_a_short_sample_or_none_is_no_trouble() {
    let mut stage = Stage::new(four_tones()).set(granular::POSITION, 0.5);
    stage.part = RawLoop { start: RATE as u32, end: 3 * RATE as u32 / 2 };
    assert_eq!(loudest(&stage.hold(0, RATE)[0]), 800.0);
    let short = Stage::new(tone(500.0, 300)).set(granular::POSITION, 1.0).set(granular::SCATTER, 1000.0);
    assert!(short.set(granular::TRAVEL, -2.0).hold(24, RATE)[0].iter().all(|x| x.is_finite() && x.abs() < 4.0));
    assert_eq!(level(&Stage::new(Vec::new()).hold(0, 4800)[0]), 0.0);
}
