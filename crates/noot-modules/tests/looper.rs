//! The looper, played the way a player does: what is played goes in, buttons are pressed while
//! the song goes by, and what each slot puts out is looked at frame by frame.
// Tests are not real-time code.
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

use noot_module_api::host::Instance;
use noot_module_api::looper::{
    BUTTON, CLEAR, EMPTY, OVERDUB, OVERDUBBING, PLAY, PLAYING, READINGS, RECORD, RECORDING, STOP, STOPPED, UNDO, WAITS,
};
use noot_module_api::*;
use noot_modules::{Looper, looper};

const RATE: usize = 8000;
/// At 120 beats a minute.
const BEAT: usize = 4000;
const BAR: usize = 4 * BEAT;

/// The sound that is played at a frame: a different one for each, so that what is heard later
/// says when it was played.
fn played(frame: usize) -> f32 {
    frame as f32 / 1e6
}

struct Stage {
    module: Instance,
    params: Vec<f32>,
    tempo: f64,
    playing: bool,
    /// Where the song started.
    started: usize,
    frame: usize,
    /// How late what is played comes in.
    late: usize,
    plays: fn(usize) -> f32,
    samples: Vec<RawSample>,
    /// Frames a second.
    rate: usize,
    /// What came out of the first two slots, from the first frame on.
    out: [Vec<f32>; 2],
    readings: Vec<f32>,
    presses: Vec<Event>,
}

impl Stage {
    fn new() -> Self {
        Self::at(RATE)
    }

    fn at(rate: usize) -> Self {
        let table = table::<Looper>();
        Self {
            rate,
            module: Instance::new(table, rate as f64, 64).unwrap(),
            params: table.descriptor.params.as_slice().iter().map(|param| param.default).collect(),
            tempo: 120.0,
            playing: true,
            started: 0,
            frame: 0,
            late: 0,
            plays: played,
            samples: vec![RawSample::EMPTY; looper::SLOTS],
            out: Default::default(),
            readings: vec![0.0; looper::SLOTS * READINGS],
            presses: Vec::new(),
        }
    }

    fn set(mut self, param: usize, value: f32) -> Self {
        self.params[param] = value;
        self
    }

    fn stopped() -> Self {
        Self { playing: false, ..Self::new() }
    }

    fn per_beat(&self) -> f64 {
        60.0 * self.rate as f64 / self.tempo
    }

    fn chunk(&mut self, frames: usize, asked: *mut RawAsked) {
        let (mut left, mut right) = (Vec::new(), Vec::new());
        for frame in self.frame..self.frame + frames {
            let heard = frame.checked_sub(self.late).map_or(0.0, self.plays);
            left.push(heard);
            right.push(-heard);
        }
        left.extend(right);
        let beat = if self.playing { (self.frame - self.started) as f64 / self.per_beat() } else { 0.0 };
        let bar = (beat / 4.0).floor() * 4.0;
        let song = Song { tempo: self.tempo, beat, bar, bar_length: 4.0, playing: self.playing as u32 };
        let mut outputs = vec![vec![0.0f32; 2 * frames]; looper::SLOTS];
        let ports: Vec<*mut f32> = outputs.iter_mut().map(|port| port.as_mut_ptr()).collect();
        let events = std::mem::take(&mut self.presses);
        let inputs = [left.as_ptr()];
        let chunk = RawProcess {
            frames: frames as u32,
            n_events: events.len() as u32,
            inputs: inputs.as_ptr(),
            outputs: ports.as_ptr(),
            events: events.as_ptr(),
            params: self.params.as_ptr(),
            samples: self.samples.as_ptr(),
            loops: std::ptr::null(),
            slices: std::ptr::null(),
            meters: self.readings.as_mut_ptr(),
            zones: std::ptr::null(),
            sent: std::ptr::null_mut(),
            text: std::ptr::null(),
            sound_in: std::ptr::null(),
            late: self.late as u32,
            asked,
            song: &song,
            voice: std::ptr::null(),
            scale: std::ptr::null(),
            pieces: std::ptr::null(),
            behind: 0,
        };
        assert!(self.module.process(&chunk));
        for (out, port) in self.out.iter_mut().zip(&outputs) {
            out.extend(&port[..frames]);
            assert!(port[..frames].iter().zip(&port[frames..]).all(|(l, r)| *l == -r), "the sides stay apart");
        }
        self.frame += frames;
    }

    /// Plays on up to a frame.
    fn until(&mut self, frame: usize) {
        while self.frame < frame {
            self.chunk(64.min(frame - self.frame), std::ptr::null_mut());
        }
    }

    /// Presses a button of the first slot at a frame, and lets it go.
    fn press(&mut self, frame: usize, what: i32) {
        self.press_in(0, frame, what);
    }

    fn press_in(&mut self, slot: i32, frame: usize, what: i32) {
        self.hold(slot, frame, what);
        self.presses.push(Event { kind: NOTE_OFF, ..self.presses[self.presses.len() - 1] });
    }

    fn hold(&mut self, slot: i32, frame: usize, what: i32) {
        self.until(frame);
        let note = frame as u32;
        self.presses.push(Event { offset: 0, kind: NOTE_ON, note, step: what + slot, pitch: 0.0, velocity: 1.0 });
    }

    /// What a slot does, and whether it waits to do something else.
    fn does(&self, slot: usize) -> (u32, bool) {
        let does = self.readings[slot * READINGS] as u32;
        (does % WAITS, does >= WAITS)
    }

    fn beats(&self, slot: usize) -> f32 {
        self.readings[slot * READINGS + 1]
    }

    fn changes(&self, slot: usize) -> f32 {
        self.readings[slot * READINGS + 2]
    }

    /// The left side of the sound the module holds in a slot.
    fn kept(&mut self, slot: usize) -> Vec<f32> {
        const ROOM: usize = 4096;
        let (mut kept, mut left, mut right) = (Vec::new(), [0.0; ROOM], [0.0; ROOM]);
        loop {
            let mut asked = RawAsked {
                slot: slot as u32,
                from: kept.len() as u32,
                room: ROOM as u32,
                left: left.as_mut_ptr(),
                right: right.as_mut_ptr(),
                count: 0,
                length: 0,
            };
            self.chunk(64, &mut asked);
            kept.extend(&left[..asked.count as usize]);
            if asked.count == 0 || kept.len() == asked.length as usize {
                return kept;
            }
        }
    }

    /// Asserts that what the first slot puts out from a frame on is what was played from
    /// another frame on. The moments where a loop fades in and meets its end are left out.
    fn is_heard(&self, at: usize, was_played_at: usize, frames: usize) {
        for i in 20..frames - 50 {
            let (heard, was) = (self.out[0][at + i], (self.plays)(was_played_at + i));
            assert!((heard - was).abs() < 4e-7, "frame {i}: {heard} and not {was}");
        }
    }
}

fn is_silent(sound: &[f32]) -> bool {
    sound.iter().all(|x| *x == 0.0)
}

#[test]
fn a_recording_starts_and_ends_on_the_bar_and_is_heard_from_there() {
    let mut stage = Stage::new();
    stage.press(BAR - 6000, RECORD);
    stage.until(BAR - 5000);
    assert_eq!(stage.does(0), (EMPTY, true), "it waits for the bar");
    stage.until(BAR + 1000);
    assert_eq!(stage.does(0), (RECORDING, false));
    stage.press(3 * BAR - 6000, PLAY);
    stage.until(3 * BAR + 1000);
    assert_eq!((stage.does(0), stage.beats(0)), ((PLAYING, false), 8.0), "two bars");
    stage.until(7 * BAR);
    assert!(is_silent(&stage.out[0][..3 * BAR]), "nothing is heard while it is recorded");
    stage.is_heard(3 * BAR, BAR, 2 * BAR);
    stage.is_heard(5 * BAR, BAR, 2 * BAR);
    assert!(is_silent(&stage.out[1]), "the other slots are silent");
}

#[test]
fn what_comes_in_late_is_put_where_it_was_played() {
    let mut stage = Stage { late: 333, ..Stage::new() };
    stage.press(BAR - 6000, RECORD);
    stage.press(2 * BAR - 6000, PLAY);
    stage.until(4 * BAR);
    stage.is_heard(2 * BAR, BAR, BAR);
    stage.is_heard(3 * BAR, BAR, BAR);
}

#[test]
fn a_press_that_is_a_little_late_counts_for_the_bar_before() {
    for late in [0, 333] {
        let mut stage = Stage { late, ..Stage::new() };
        stage.press(BAR + 1000, RECORD);
        stage.press(2 * BAR + 900, PLAY);
        stage.until(4 * BAR);
        assert_eq!(stage.beats(0), 4.0);
        // It comes in where the loop would be by now.
        stage.is_heard(2 * BAR + 900, BAR + 900, BAR - 900);
        stage.is_heard(3 * BAR, BAR, BAR);
    }
}

#[test]
fn a_recording_can_start_and_end_on_the_beat_or_at_once() {
    let mut beats = Stage::new().set(looper::STARTS, 1.0);
    beats.press(BEAT + 2000, RECORD);
    beats.press(4 * BEAT + 2000, PLAY);
    beats.until(9 * BEAT);
    beats.is_heard(5 * BEAT, 2 * BEAT, 3 * BEAT);

    let mut once = Stage::new().set(looper::STARTS, 2.0);
    once.press(5000, RECORD);
    once.press(12_345, PLAY);
    once.until(30_000);
    once.is_heard(12_345, 5000, 7345);
    once.is_heard(12_345 + 7345, 5000, 7345);
}

#[test]
fn a_recording_with_a_length_ends_by_itself() {
    let mut stage = Stage::new().set(looper::LENGTH, 2.0);
    stage.press(BAR - 6000, RECORD);
    stage.until(5 * BAR);
    assert_eq!((stage.does(0), stage.beats(0)), ((PLAYING, false), 8.0));
    stage.is_heard(3 * BAR, BAR, 2 * BAR);
}

/// A stage with a loop of one bar in the first slot: what was played in the second bar. It is
/// heard from the third bar on.
fn with_a_loop(late: usize) -> Stage {
    let mut stage = Stage { late, ..Stage::new() };
    stage.press(BAR - 6000, RECORD);
    stage.press(2 * BAR - 6000, PLAY);
    stage.until(2 * BAR + 1000);
    stage
}

#[test]
fn a_layer_is_added_to_the_loop_and_undo_takes_it_away_and_brings_it_back() {
    for late in [0, 333] {
        let mut stage = with_a_loop(late);
        assert_eq!(stage.changes(0), 1.0, "there is a loop to keep");
        stage.press(3 * BAR - 6000, OVERDUB);
        stage.press(4 * BAR - 6000, PLAY);
        stage.until(3 * BAR + 1000);
        assert_eq!(stage.does(0).0, OVERDUBBING);
        stage.until(5 * BAR - 100);
        assert_eq!((stage.does(0).0, stage.changes(0)), (PLAYING, 2.0));
        stage.is_heard(3 * BAR, BAR, BAR);
        for i in 50..BAR - 200 {
            let (heard, both) = (stage.out[0][4 * BAR + i], played(BAR + i) + played(3 * BAR + i));
            assert!((heard - both).abs() < 4e-7, "frame {i}: {heard} and not {both}");
        }
        stage.press(5 * BAR + 100, UNDO);
        stage.press(6 * BAR + 100, UNDO);
        stage.until(7 * BAR);
        stage.is_heard(5 * BAR + 200, BAR + 200, BAR - 200);
        let both = played(BAR + 5000) + played(3 * BAR + 5000);
        assert!((stage.out[0][6 * BAR + 5000] - both).abs() < 4e-7);
        assert_eq!(stage.changes(0), 4.0, "each is another sound to keep");
    }
}

#[test]
fn an_undo_that_waits_for_the_copy_to_be_made_is_done_in_a_later_chunk_of_any_length() {
    let mut stage = with_a_loop(0);
    stage.press(3 * BAR - 6000, OVERDUB);
    // The layer has just started, and the loop as it was is still being put aside.
    stage.until(3 * BAR + 64);
    let undo = Event { offset: 40, kind: NOTE_ON, note: 1, step: UNDO, pitch: 0.0, velocity: 1.0 };
    stage.presses.extend([undo, Event { kind: NOTE_OFF, ..undo }]);
    stage.chunk(64, std::ptr::null_mut());
    // The chunks that follow are shorter than the place in its chunk where undo was pressed.
    for _ in 0..500 {
        stage.chunk(32, std::ptr::null_mut());
    }
    stage.until(5 * BAR);
    stage.is_heard(4 * BAR, BAR, BAR);
}

#[test]
fn undo_takes_away_all_of_a_layer_whose_press_was_a_little_late() {
    // At 48000 frames a second a press can be later, in frames, than a chunk puts aside of
    // the loop as it was.
    let bar = 96_000;
    let mut stage = Stage::at(48_000);
    stage.press(bar - 6000, RECORD);
    stage.press(2 * bar - 6000, PLAY);
    // The layer counts from the bar, 7000 frames before its press.
    stage.press(3 * bar + 7000, OVERDUB);
    stage.press(4 * bar - 6000, PLAY);
    stage.press(5 * bar + 100, UNDO);
    stage.until(7 * bar);
    // All but the last 5 ms, where the end of a loop fades into its start.
    stage.is_heard(6 * bar, bar, bar - 300);
}

#[test]
fn a_double_press_takes_back_its_layer_while_a_long_loop_is_still_being_put_aside() {
    // Eight bars take longer to put aside for undo than a quick double press takes.
    let mut stage = Stage::new();
    stage.press(BAR - 6000, RECORD);
    stage.press(9 * BAR - 6000, PLAY);
    stage.until(10 * BAR);
    // The first press is a little late for the bar, and adds a layer from the bar on.
    stage.press(10 * BAR + 100, BUTTON);
    stage.press(10 * BAR + 900, BUTTON);
    stage.until(11 * BAR + 100);
    assert_eq!(stage.does(0), (STOPPED, false));
    let kept = stage.kept(0);
    assert_eq!(kept.len(), 8 * BAR);
    assert!((0..8 * BAR - 50).all(|i| kept[i] == played(BAR + i)), "nothing of the layer is left in the loop");
}

#[test]
fn stop_and_play_work_on_the_bar_and_the_loop_starts_at_its_beginning() {
    let mut stage = with_a_loop(0);
    stage.press(3 * BAR + 5000, STOP);
    stage.press(5 * BAR + 5000, PLAY);
    stage.until(4 * BAR + 100);
    assert_eq!(stage.does(0), (STOPPED, false));
    stage.until(7 * BAR);
    stage.is_heard(3 * BAR, BAR, BAR);
    assert!(is_silent(&stage.out[0][4 * BAR + 50..6 * BAR]));
    stage.is_heard(6 * BAR, BAR, BAR);
}

#[test]
fn a_slot_is_cleared_at_once_and_undo_brings_it_back() {
    let mut stage = with_a_loop(0);
    stage.press(2 * BAR + 5000, CLEAR);
    stage.until(2 * BAR + 5064);
    assert_eq!((stage.does(0), stage.beats(0)), ((EMPTY, false), 0.0));
    stage.until(2 * BAR + 8000);
    assert!(is_silent(&stage.out[0][2 * BAR + 5100..]), "it fades in a moment");
    stage.press(3 * BAR - 6000, UNDO);
    stage.press(3 * BAR - 5500, PLAY);
    stage.until(4 * BAR);
    stage.is_heard(3 * BAR, BAR, BAR);
}

#[test]
fn one_button_records_plays_and_adds_layers() {
    for (order, then) in [(0.0, [PLAYING, OVERDUBBING, PLAYING]), (1.0, [OVERDUBBING, PLAYING, OVERDUBBING])] {
        let mut stage = Stage::new().set(looper::PRESSES, order);
        stage.press(BAR - 6000, BUTTON);
        stage.until(BAR + 100);
        assert_eq!(stage.does(0).0, RECORDING);
        for (i, then) in then.into_iter().enumerate() {
            stage.press((i + 2) * BAR - 6000, BUTTON);
            stage.until((i + 2) * BAR + 100);
            assert_eq!(stage.does(0).0, then, "press {} in order {order}", i + 2);
        }
    }
}

#[test]
fn two_quick_presses_of_the_button_stop_the_loop_and_a_long_one_clears_it() {
    let mut stage = with_a_loop(0);
    stage.press(3 * BAR + 5000, BUTTON);
    stage.press(3 * BAR + 7000, BUTTON);
    stage.until(4 * BAR + 100);
    assert_eq!((stage.does(0), stage.changes(0)), ((STOPPED, false), 1.0));
    // The first of the two was done at once here. The layer it started is not kept.
    stage.press(5 * BAR, PLAY);
    stage.press(6 * BAR + 100, BUTTON);
    stage.press(6 * BAR + 2000, BUTTON);
    stage.until(7 * BAR + 100);
    assert_eq!((stage.does(0), stage.changes(0)), ((STOPPED, false), 1.0));
    stage.press(8 * BAR, PLAY);
    stage.until(9 * BAR);
    stage.is_heard(8 * BAR, BAR, BAR);

    stage.hold(0, 9 * BAR, BUTTON);
    stage.until(9 * BAR + RATE - 100);
    assert_ne!(stage.does(0).0, EMPTY);
    stage.until(9 * BAR + RATE + 100);
    assert_eq!(stage.does(0).0, EMPTY);
}

#[test]
fn a_button_is_not_held_on_after_all_notes_are_let_go() {
    let mut stage = with_a_loop(0);
    stage.hold(0, 2 * BAR + 100, BUTTON);
    stage.until(2 * BAR + 1000);
    // The song is stopped, or the keyboard is unplugged: the key never comes up by itself.
    stage.presses.push(Event { offset: 0, kind: ALL_NOTES_OFF, note: 0, step: 0, pitch: 0.0, velocity: 0.0 });
    stage.until(2 * BAR + 2 * RATE);
    assert_ne!(stage.does(0).0, EMPTY, "the loop is not cleared");
}

#[test]
fn a_loop_plays_at_half_and_double_its_speed_and_backwards_and_stays_on_the_bar() {
    let mut stage = with_a_loop(0);
    let is = |heard: f32, frame: f64| (heard as f64 - frame / 1e6).abs() < 1e-6;
    stage.until(2 * BAR + 3000);
    stage.params[looper::SPEED] = 0.0;
    stage.until(4 * BAR + 3000);
    // At half speed it takes two bars, as if it had started so.
    for i in [4000, 9001, BAR - 100, BAR + 100, BAR + 2999] {
        assert!(is(stage.out[0][2 * BAR + i], BAR as f64 + i as f64 / 2.0), "frame {i}");
    }
    stage.params[looper::SPEED] = 2.0;
    stage.until(5 * BAR + 3000);
    for i in [4000, 7000, 9000, BAR - 200] {
        assert!(is(stage.out[0][4 * BAR + i], (BAR + 2 * i % BAR) as f64), "frame {i}");
    }
    (stage.params[looper::SPEED], stage.params[looper::BACKWARDS]) = (1.0, 1.0);
    stage.until(7 * BAR);
    for i in [4000, 7000, 9000, BAR + 3000] {
        assert!(is(stage.out[0][5 * BAR + i], (2 * BAR - 1 - i % BAR) as f64), "frame {i}");
    }
}

#[test]
fn a_layer_lands_where_it_is_heard_at_any_speed() {
    for (speed, backwards) in [(0.0, 0.0), (2.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
        let mut stage = Stage { plays: |frame| if frame < 2 * BAR { 0.0 } else { 0.1 }, late: 100, ..with_a_loop(0) };
        // A silent loop.
        stage.press(3 * BAR - 6000, RECORD);
        stage.plays = |_| 0.0;
        stage.press(4 * BAR - 6000, PLAY);
        stage.until(4 * BAR + 200);
        (stage.params[looper::SPEED], stage.params[looper::BACKWARDS]) = (speed, backwards);
        stage.until(5 * BAR);
        // One short sound in the bar, a tenth of a second long.
        stage.plays = |frame| if (5 * BAR + 6000..5 * BAR + 6800).contains(&frame) { 0.5 } else { 0.0 };
        stage.press(5 * BAR + 10, OVERDUB);
        stage.press(6 * BAR + 10, PLAY);
        // It is heard again when the loop comes there again: after two bars at half speed, and
        // after half a bar at double speed.
        let again = [2 * BAR, 0, BAR / 2][if speed == 1.0 { 1 } else { speed as usize }];
        let again = if again == 0 { BAR } else { again };
        stage.until(5 * BAR + 2 * again + 8000);
        let heard = &stage.out[0][5 * BAR + again..];
        assert!((heard[6400] - 0.5).abs() < 0.01, "speed {speed}, backwards {backwards}: {}", heard[6400]);
        assert!(heard[5900].abs() < 0.01 && heard[6900].abs() < 0.01, "speed {speed}, backwards {backwards}");
    }
}

#[test]
fn the_first_loop_sets_the_tempo_while_the_song_is_stopped_and_the_others_keep_to_it() {
    let mut stage = Stage::stopped();
    stage.press(1000, RECORD);
    // 2.2 seconds is four beats at 109.09 beats a minute.
    let long = 17_600;
    stage.press(1000 + long, PLAY);
    stage.until(1100 + long);
    assert_eq!((stage.does(0), stage.beats(0)), ((PLAYING, false), 4.0));
    // The second is recorded for one time round the first, from the next time it starts.
    stage.press_in(1, 1000 + long + 9000, RECORD);
    stage.press_in(1, 1000 + 2 * long + 9000, PLAY);
    stage.until(1000 + 5 * long);
    stage.is_heard(1000 + long, 1000, long);
    for i in 20..long - 50 {
        assert!((stage.out[1][1000 + 3 * long + i] - played(1000 + 2 * long + i)).abs() < 4e-7, "frame {i}");
    }
    assert_eq!(stage.beats(1), 4.0);

    // With the switch off, a loop keeps to the tempo of the song.
    let mut keeps = Stage::stopped().set(looper::TEMPO, 0.0);
    keeps.press(1000, RECORD);
    keeps.press(1000 + BAR + 800, PLAY);
    keeps.until(1000 + 2 * BAR);
    assert_eq!(keeps.beats(0), 4.0);
    keeps.until(1000 + 3 * BAR);
    keeps.is_heard(1000 + 2 * BAR, 1000, BAR);
}

#[test]
fn loops_stop_with_the_song_and_start_with_it_again() {
    let mut stage = with_a_loop(0);
    stage.until(3 * BAR + 5000);
    stage.playing = false;
    stage.until(4 * BAR);
    assert_eq!(stage.does(0).0, STOPPED);
    assert!(is_silent(&stage.out[0][3 * BAR + 5100..]));
    (stage.playing, stage.started) = (true, 4 * BAR);
    stage.until(5 * BAR);
    stage.is_heard(4 * BAR, BAR, BAR);
}

#[test]
fn a_loop_is_on_the_beat_after_a_hundred_times_round() {
    // A bar is not a whole number of frames at this tempo.
    let mut stage = Stage { tempo: 97.3, ..Stage::new() };
    let bar = 4.0 * stage.per_beat();
    stage.press(bar as usize - 6000, RECORD);
    stage.press(2 * bar as usize - 6000, PLAY);
    stage.until((102.0 * bar) as usize);
    let start = (101.0 * bar).round() as usize;
    for i in 100..1000 {
        let was = stage.out[0][start + i] * 1e6 - i as f32;
        assert!((was - bar as f32).abs() <= 1.5, "frame {i} is {was}, and the loop started at {bar}");
    }
}

#[test]
fn a_loop_follows_the_tempo_of_the_song() {
    let mut stage = with_a_loop(0);
    stage.until(3 * BAR);
    // Twice as fast: the loop takes half as long, so it stays on the beat.
    (stage.tempo, stage.started) = (240.0, 3 * BAR - 3 * BAR / 2);
    stage.until(5 * BAR);
    for i in [1000, 7000, BAR / 2 + 1000, BAR + 7000] {
        let frame = BAR + 2 * i % BAR;
        assert!((stage.out[0][3 * BAR + i] - played(frame)).abs() < 2e-6, "frame {i}");
    }
}

#[test]
fn a_sample_in_a_slot_is_a_loop_that_can_be_played() {
    let sound: Vec<f32> = (0..BAR).map(|i| played(7 * i)).collect();
    let sides: Vec<f32> = sound.iter().copied().chain(sound.iter().map(|x| -x)).collect();
    let mut stage = Stage::new();
    stage.samples[0] = RawSample { data: sides.as_ptr(), frames: BAR as u32, channels: 2, rate: RATE as f64 };
    stage.until(64);
    assert_eq!((stage.does(0), stage.beats(0)), ((STOPPED, false), 4.0));
    // It is heard from its first frame on, though it is still being copied.
    let mut at_once = Stage { samples: stage.samples.clone(), ..Stage::new() };
    at_once.press(0, PLAY);
    at_once.until(BAR);
    assert!((20..BAR - 100).all(|i| (at_once.out[0][i] - sound[i]).abs() < 1e-7));

    // The number of beats can be said: here twice as many, so that it plays at half the speed.
    stage.params[looper::BEATS] = 8.0;
    stage.press(BAR, PLAY);
    stage.until(3 * BAR);
    assert!((stage.out[0][BAR + 8000] - sound[4000]).abs() < 1e-6);
    // Without the sample the slot is empty.
    stage.samples[0] = RawSample::EMPTY;
    stage.until(3 * BAR + 100);
    assert_eq!(stage.does(0).0, EMPTY);
}

#[test]
fn the_program_takes_a_loop_to_keep_and_puts_it_in_the_slot_while_it_plays_on() {
    let mut stage = with_a_loop(0);
    let kept = stage.kept(0);
    assert_eq!(kept.len(), BAR);
    assert!((0..BAR - 50).all(|i| kept[i] == played(BAR + i)));
    // The end fades into what was played just before the start, so that it goes round smoothly.
    assert!((kept[BAR - 1] - played(BAR - 1)).abs() < 1e-6);
    let sides: Vec<f32> = kept.iter().copied().chain(kept.iter().map(|x| -x)).collect();
    stage.samples[0] = RawSample { data: sides.as_ptr(), frames: BAR as u32, channels: 2, rate: RATE as f64 };
    stage.until(4 * BAR);
    stage.is_heard(2 * BAR, BAR, BAR);
    stage.is_heard(3 * BAR, BAR, BAR);
    assert!(stage.kept(5).is_empty(), "an empty slot has nothing to keep");
}

#[test]
fn nothing_clicks_where_a_loop_is_cut_off_or_goes_round() {
    // A low tone that does not fit the bar.
    let tone = |frame: usize| (frame as f32 * 0.0513).sin() * 0.5;
    let mut stage = Stage { plays: tone, ..Stage::new() };
    stage.press(BAR - 6000, RECORD);
    stage.press(2 * BAR - 6000, PLAY);
    stage.press(3 * BAR - 6000, OVERDUB);
    stage.press(4 * BAR - 6000, PLAY);
    stage.press(5 * BAR + 777, UNDO);
    stage.until(5 * BAR + 3333);
    stage.params[looper::BACKWARDS] = 1.0;
    stage.until(5 * BAR + 5555);
    stage.params[looper::SPEED] = 2.0;
    stage.press(6 * BAR + 3210, CLEAR);
    stage.until(7 * BAR);
    // From a moment after it starts: the first note of a loop comes in fast.
    let steps = stage.out[0][2 * BAR + 10..].windows(2).map(|two| (two[1] - two[0]).abs());
    let most = steps.fold(0.0, f32::max);
    // The tone itself moves by 0.026 in a frame, twice that where there are two layers, and
    // at double speed.
    assert!(most < 0.11, "{most}");
}

#[test]
fn a_recording_that_gets_too_long_ends_on_the_last_bar_there_is_room_for() {
    let mut stage = Stage::new();
    stage.press(0, RECORD);
    stage.until(61 * RATE);
    // 60 seconds is 30 bars at 120 beats a minute.
    assert_eq!(stage.does(0).0, PLAYING);
    assert!((116.0..=120.0).contains(&stage.beats(0)), "{}", stage.beats(0));
}
