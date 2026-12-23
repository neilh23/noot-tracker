//! The clip player: loops that keep to the tempo of the song and keep their pitch.
// Tests are not real-time code.
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

use noot_module_api::host::Instance;
use noot_module_api::*;
use noot_modules::{Clip, clip};
use std::f64::consts::TAU;

const RATE: usize = 48_000;
/// At 120 beats a minute.
const BEAT: usize = 24_000;

/// A clip player at full volume, with clips in its first slots.
struct Stage {
    module: Instance,
    params: Vec<f32>,
    /// The clips, with the stretch of each that is between its loop points.
    clips: Vec<(Vec<f32>, RawLoop)>,
    tempo: f64,
    /// How far the song has got, in beats.
    beat: f64,
    playing: bool,
    events: Vec<Event>,
}

impl Stage {
    fn new(clips: &[Vec<f32>]) -> Self {
        let table = table::<Clip>();
        let mut params: Vec<f32> = table.descriptor.params.as_slice().iter().map(|param| param.default).collect();
        params[clip::VOLUME] = 0.0;
        Self {
            module: Instance::new(table, RATE as f64, 64).unwrap(),
            params,
            clips: clips.iter().map(|clip| (clip.clone(), RawLoop::default())).collect(),
            tempo: 120.0,
            beat: 0.0,
            playing: true,
            events: Vec::new(),
        }
    }

    fn set(mut self, param: usize, value: f32) -> Self {
        self.params[param] = value;
        self
    }

    fn at_tempo(mut self, tempo: f64) -> Self {
        self.tempo = tempo;
        self
    }

    fn event(&mut self, kind: u32, note: i32, velocity: f32) {
        self.events.push(Event { offset: 0, kind, note: note as u32, step: note, pitch: 0.0, velocity });
    }

    /// Starts the clip of a slot: the first is on C-4, the note 60.
    fn start(&mut self, slot: i32) {
        self.event(NOTE_ON, 60 + slot, 1.0);
    }

    /// The left side of what is played for this many frames.
    fn run(&mut self, frames: usize) -> Vec<f32> {
        let mut heard = Vec::new();
        while heard.len() < frames {
            let n = 64.min(frames - heard.len());
            let song = Song { tempo: self.tempo, beat: self.beat, playing: self.playing as u32, ..Song::STOPPED };
            let mut samples = [RawSample::EMPTY; clip::SLOTS];
            let mut loops = [RawLoop::default(); clip::SLOTS];
            for (slot, (sound, points)) in self.clips.iter().enumerate() {
                let (frames, channels, rate) = (sound.len() as u32, 1, RATE as f64);
                samples[slot] = RawSample { data: sound.as_ptr(), frames, channels, rate };
                loops[slot] = *points;
            }
            let mut out = vec![0.0f32; 2 * n];
            let (port, events) = ([out.as_mut_ptr()], std::mem::take(&mut self.events));
            let chunk = RawProcess {
                frames: n as u32,
                n_events: events.len() as u32,
                inputs: std::ptr::null(),
                outputs: port.as_ptr(),
                events: events.as_ptr(),
                params: self.params.as_ptr(),
                samples: samples.as_ptr(),
                loops: loops.as_ptr(),
                slices: std::ptr::null(),
                meters: std::ptr::null_mut(),
                zones: std::ptr::null(),
                sent: std::ptr::null_mut(),
                text: std::ptr::null(),
                sound_in: std::ptr::null(),
                late: 0,
                asked: std::ptr::null_mut(),
                song: &song,
                voice: std::ptr::null(),
                scale: std::ptr::null(),
                pieces: std::ptr::null(),
                behind: 0,
            };
            assert!(self.module.process(&chunk));
            heard.extend(&out[..n]);
            if self.playing {
                self.beat += n as f64 * self.tempo / 60.0 / RATE as f64;
            }
        }
        heard
    }
}

/// A clip of two seconds, four beats at 120: in each beat a tone that is one louder.
fn four_beats() -> Vec<f32> {
    let level = |n: usize| 0.2 * (1 + n / BEAT) as f64;
    (0..4 * BEAT).map(|n| (level(n) * (TAU * 220.0 * n as f64 / RATE as f64).sin()) as f32).collect()
}

/// Which beat of that clip is heard at a frame, from how loud it is there.
fn beat_at(sound: &[f32], frame: usize) -> i32 {
    let most = sound[frame - 240..frame + 240].iter().fold(0.0f32, |most, x| most.max(x.abs()));
    (most / 0.2).round() as i32
}

/// The pitch of a tone, from how often it goes up through nothing.
fn pitch(sound: &[f32]) -> f64 {
    let up: Vec<usize> = (1..sound.len()).filter(|n| sound[n - 1] < 0.0 && sound[*n] >= 0.0).collect();
    (up.len() - 1) as f64 * RATE as f64 / (up[up.len() - 1] - up[0]) as f64
}

#[test]
fn the_beats_of_a_clip_are_worked_out_from_its_length() {
    for (seconds, beats) in [(2.0, 4.0), (1.0, 2.0), (2.3, 4.0), (1.7, 4.0), (8.0, 16.0), (3.2, 8.0), (0.5, 1.0)] {
        assert_eq!(clip::beats_of(seconds), beats, "{seconds} s");
    }
}

#[test]
fn at_its_own_tempo_a_clip_comes_out_as_it_was_recorded_and_goes_round() {
    let sound = four_beats();
    let mut stage = Stage::new(std::slice::from_ref(&sound));
    stage.start(0);
    let out = stage.run(10 * BEAT);
    assert!(out.iter().zip(sound.iter().cycle()).all(|(a, b)| (a - b).abs() < 1e-5));
}

#[test]
fn a_clip_is_stretched_to_the_tempo_of_the_song_and_keeps_its_pitch() {
    for tempo in [80.0, 100.0, 140.0, 174.0] {
        let mut stage = Stage::new(&[four_beats()]).at_tempo(tempo);
        let beat = (60.0 * RATE as f64 / tempo) as usize;
        stage.start(0);
        let out = stage.run(9 * beat);
        let beats: Vec<i32> = (0..9).map(|n| beat_at(&out, n * beat + beat / 2)).collect();
        assert_eq!(beats, [1, 2, 3, 4, 1, 2, 3, 4, 1], "at {tempo}");
        assert!((pitch(&out[..4 * beat]) - 220.0).abs() < 2.0, "at {tempo}: {}", pitch(&out[..4 * beat]));
    }
}

#[test]
fn a_clip_follows_the_tempo_while_it_plays() {
    let mut stage = Stage::new(&[four_beats()]);
    stage.start(0);
    let first = stage.run(2 * BEAT);
    stage.tempo = 60.0;
    let second = stage.run(4 * BEAT);
    assert_eq!([beat_at(&first, BEAT / 2), beat_at(&first, 3 * BEAT / 2)], [1, 2]);
    assert_eq!([beat_at(&second, BEAT), beat_at(&second, 3 * BEAT)], [3, 4], "each beat lasts twice as long");
}

#[test]
fn like_a_tape_a_clip_goes_up_with_the_tempo_and_not_fitted_it_goes_its_own_way() {
    let played = |fit: f32| {
        let mut stage = Stage::new(&[four_beats()]).set(clip::FIT, fit).at_tempo(180.0);
        stage.start(0);
        stage.run(4 * BEAT)
    };
    let (tape, off) = (played(clip::LIKE_A_TAPE), played(clip::NOT_FITTED));
    assert!((pitch(&tape[..BEAT]) - 330.0).abs() < 2.0);
    // Four beats at 180 last 64 000 frames.
    assert_eq!([beat_at(&tape, 56_000), beat_at(&tape, 72_000)], [4, 1]);
    assert!(off.iter().zip(four_beats()).all(|(a, b)| (a - b).abs() < 1e-5));
}

#[test]
fn the_pitch_of_a_clip_is_moved_and_it_lasts_as_long() {
    let mut stage = Stage::new(&[four_beats()]).set(clip::PITCH, 12.0);
    stage.start(0);
    let out = stage.run(4 * BEAT);
    assert!((pitch(&out) - 440.0).abs() < 3.0, "{}", pitch(&out));
    assert_eq!(beat_at(&out, 3 * BEAT + BEAT / 2), 4);
}

#[test]
fn a_number_of_beats_that_is_set_goes_before_the_one_that_is_worked_out() {
    // Two beats in two seconds: half as fast as was thought, so twice as fast to fit.
    let mut stage = Stage::new(&[four_beats()]).set(clip::BEATS, 2.0);
    stage.start(0);
    let out = stage.run(2 * BEAT);
    assert_eq!([1, 3, 5, 7].map(|part| beat_at(&out, part * BEAT / 4)), [1, 2, 3, 4]);
}

#[test]
fn a_clip_ends_with_its_note_or_plays_once_to_its_end() {
    let until = |play: f32| {
        let mut stage = Stage::new(&[four_beats()]).set(clip::PLAY, play);
        stage.start(0);
        stage.run(BEAT);
        stage.event(NOTE_OFF, 60, 0.0);
        let rest = stage.run(8 * BEAT);
        (BEAT + rest.iter().rposition(|x| x.abs() > 0.01).unwrap()) as f64 / BEAT as f64
    };
    assert!((until(clip::ROUND) - 1.0).abs() < 0.02);
    assert!((until(clip::ONCE) - 4.0).abs() < 0.02);
}

#[test]
fn a_clip_that_goes_with_the_song_comes_in_where_it_would_be() {
    let mut stage = Stage::new(&[four_beats()]).set(clip::START, clip::WITH_THE_SONG);
    stage.beat = 6.5;
    stage.start(0);
    let out = stage.run(2 * BEAT);
    assert_eq!([beat_at(&out, BEAT / 4), beat_at(&out, BEAT)], [3, 4]);
    assert!(out[0].abs() < 0.01, "it fades in");
}

#[test]
fn the_offset_command_starts_a_clip_part_of_the_way_in() {
    let mut stage = Stage::new(&[four_beats()]);
    let (offset, note) = (clip::OFFSET as i32, 60);
    stage.events.push(Event { offset: 0, kind: NOTE_EFFECT, note, step: offset, pitch: 0.0, velocity: 128.0 });
    stage.start(0);
    assert_eq!(beat_at(&stage.run(BEAT), BEAT / 2), 3);
}

#[test]
fn a_new_clip_ends_the_one_before_unless_they_may_sound_together() {
    let heard = |cut: f32| {
        let mut stage = Stage::new(&[vec![0.25; 96_000], vec![0.5; 96_000]]).set(clip::CUT, cut);
        stage.start(0);
        stage.run(BEAT);
        stage.start(1);
        stage.run(BEAT)[BEAT / 2]
    };
    assert!((heard(1.0) - 0.5).abs() < 1e-3);
    assert!((heard(0.0) - 0.75).abs() < 1e-3);
}

#[test]
fn the_part_between_the_loop_points_is_the_clip() {
    let mut stage = Stage::new(&[four_beats()]);
    stage.clips[0].1 = RawLoop { start: BEAT as u32, end: 3 * BEAT as u32 };
    stage.start(0);
    let out = stage.run(4 * BEAT);
    let beats = [1, 3, 5, 7].map(|half| beat_at(&out, half * BEAT / 2));
    assert_eq!(beats, [2, 3, 2, 3]);
}

#[test]
fn a_clip_played_by_hand_with_the_song_stopped_goes_at_the_tempo_of_the_song() {
    let mut stage = Stage::new(&[four_beats()]).at_tempo(60.0);
    stage.playing = false;
    stage.start(0);
    let out = stage.run(8 * BEAT);
    assert_eq!([1, 3, 5, 7].map(|beat| beat_at(&out, beat * BEAT)), [1, 2, 3, 4]);
}
