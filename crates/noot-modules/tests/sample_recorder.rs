//! The sample recorder: what comes into it while its switch is on is a recording, which the
//! program takes away when the switch goes off.
// Tests are not real-time code.
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

use noot_module_api::host::Instance;
use noot_module_api::*;
use noot_modules::SampleRecorder;
use noot_modules::sample_recorder::{LONGEST, OFF, ON, RECORD};

const RATE: usize = 100;
const CHUNK: usize = 10;

/// The sound that comes in at a frame: a different one for each, so that a recording says
/// when it was made.
fn played(frame: usize) -> f32 {
    frame as f32 / 1e5
}

struct Stage {
    module: Instance,
    switch: f32,
    frame: usize,
    /// How long the recording is that is being made, in seconds, and how many are over.
    readings: [f32; 2],
}

impl Stage {
    fn new() -> Self {
        let module = Instance::new(table::<SampleRecorder>(), RATE as f64, CHUNK).unwrap();
        Self { module, switch: OFF, frame: 0, readings: [0.0; 2] }
    }

    fn chunk(&mut self, asked: *mut RawAsked) {
        let left: Vec<f32> = (self.frame..self.frame + CHUNK).map(played).collect();
        let both: Vec<f32> = left.iter().copied().chain(left.iter().map(|x| -x)).collect();
        let mut params = [0.0];
        params[RECORD] = self.switch;
        let song = Song { tempo: 120.0, beat: 0.0, bar: 0.0, bar_length: 4.0, playing: 0 };
        let inputs = [both.as_ptr()];
        let chunk = RawProcess {
            frames: CHUNK as u32,
            n_events: 0,
            inputs: inputs.as_ptr(),
            outputs: std::ptr::null(),
            events: std::ptr::null(),
            params: params.as_ptr(),
            samples: std::ptr::null(),
            loops: std::ptr::null(),
            slices: std::ptr::null(),
            meters: self.readings.as_mut_ptr(),
            zones: std::ptr::null(),
            sent: std::ptr::null_mut(),
            text: std::ptr::null(),
            sound_in: std::ptr::null(),
            late: 0,
            asked,
            song: &song,
            voice: std::ptr::null(),
            scale: std::ptr::null(),
            pieces: std::ptr::null(),
            behind: 0,
        };
        assert!(self.module.process(&chunk));
        self.frame += CHUNK;
    }

    /// Flicks the switch at a frame.
    fn flick(&mut self, frame: usize, to: f32) {
        while self.frame < frame {
            self.chunk(std::ptr::null_mut());
        }
        self.switch = to;
    }

    /// The program takes the recording that waits: its left side, and whether the right is
    /// the other way up, as it came in. Empty if none waits.
    fn taken(&mut self) -> Vec<f32> {
        const ROOM: usize = 64;
        let (mut taken, mut left, mut right) = (Vec::new(), [0.0; ROOM], [0.0; ROOM]);
        loop {
            let mut asked = RawAsked {
                slot: 0,
                from: taken.len() as u32,
                room: ROOM as u32,
                left: left.as_mut_ptr(),
                right: right.as_mut_ptr(),
                count: 0,
                length: 0,
            };
            self.chunk(&mut asked);
            let count = asked.count as usize;
            assert!(left[..count].iter().zip(&right[..count]).all(|(l, r)| *l == -r), "the sides stay apart");
            taken.extend(&left[..count]);
            if count == 0 || taken.len() == asked.length as usize {
                return taken;
            }
        }
    }

    fn seconds(&self) -> f32 {
        self.readings[0]
    }

    fn over(&self) -> f32 {
        self.readings[1]
    }
}

fn played_from(frame: usize, frames: usize) -> Vec<f32> {
    (frame..frame + frames).map(played).collect()
}

#[test]
fn what_comes_in_while_the_switch_is_on_is_the_recording() {
    let mut stage = Stage::new();
    stage.flick(50, ON);
    stage.flick(350, OFF);
    stage.flick(400, OFF);
    assert_eq!(stage.taken(), played_from(50, 300));
    assert!(stage.taken().is_empty(), "it is handed over once");
}

#[test]
fn it_says_how_long_the_recording_is_and_how_many_are_over() {
    let mut stage = Stage::new();
    stage.flick(100, ON);
    assert_eq!((stage.seconds(), stage.over()), (0.0, 0.0));
    stage.flick(350, OFF);
    assert_eq!((stage.seconds(), stage.over()), (2.5, 0.0));
    stage.flick(360, OFF);
    assert_eq!((stage.seconds(), stage.over()), (0.0, 1.0));
}

#[test]
fn another_recording_can_be_made_before_the_last_one_is_taken() {
    let mut stage = Stage::new();
    stage.flick(0, ON);
    stage.flick(200, OFF);
    stage.flick(210, ON);
    stage.flick(500, OFF);
    stage.flick(510, OFF);
    assert_eq!(stage.over(), 1.0, "the second waits for the first to be taken");
    assert_eq!(stage.taken(), played_from(0, 200));
    assert_eq!(stage.taken(), played_from(210, 290));
    assert_eq!(stage.over(), 2.0);
}

#[test]
fn a_recording_ends_by_itself_when_it_is_as_long_as_it_can_be() {
    let mut stage = Stage::new();
    let longest = LONGEST * RATE;
    stage.flick(100, ON);
    stage.flick(100 + longest + 500, ON);
    assert_eq!((stage.seconds(), stage.over()), (0.0, 1.0));
    assert_eq!(stage.taken(), played_from(100, longest));

    // The switch has to go off before it records again.
    stage.flick(stage.frame + 100, ON);
    assert_eq!(stage.seconds(), 0.0);
    stage.flick(stage.frame, OFF);
    let again = stage.frame + 10;
    stage.flick(again, ON);
    stage.flick(again + 40, OFF);
    stage.flick(again + 50, OFF);
    assert_eq!(stage.taken(), played_from(again, 40));
}
