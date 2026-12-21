//! MIDI clock: another machine is kept in time with the song, or the song with another machine.
// Tests are not real-time code.
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

mod common;

use common::*;
use noot_core::TICKS_PER_BEAT;
use noot_engine::{Clock, Follows, LiveClock};
use noot_module_api::table;
use std::sync::atomic::Ordering::Relaxed;

// In a debug build, any allocation inside `assert_no_alloc` aborts the test run.
#[cfg(debug_assertions)]
#[global_allocator]
static ALLOC: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

/// A millisecond, in nanoseconds.
const MS: u64 = 1_000_000;

const PULSE: u8 = 0xF8;
const START: u8 = 0xFA;
const CONTINUE: u8 = 0xFB;
const STOP: u8 = 0xFC;

// ---- The clock that is sent

/// An engine that sends its clock, at 120 beats a minute, with a song of 8 beats.
fn sending() -> Rig {
    let mut rig = Rig::new();
    let clicks = rig.add(table::<Clicks>());
    let pattern = rig.rows(clicks, 1, &[60; 8]);
    rig.block(pattern, 0, 8);
    rig.controller.send_clock(true);
    rig.sync().unwrap();
    rig.run(1024);
    rig
}

/// The kind of each message that was sent since this was last asked.
fn sent(rig: &mut Rig) -> Vec<u8> {
    std::iter::from_fn(|| rig.midi.pop().ok()).map(|message| message.bytes[0]).collect()
}

#[test]
fn a_start_and_24_pulses_to_the_beat_are_sent_while_the_patterns_play_and_a_stop_after_them() {
    let mut rig = sending();
    assert_eq!(sent(&mut rig), [0u8; 0], "nothing while nothing plays");
    rig.controller.play(0);
    rig.run(2 * BEAT);
    let messages = sent(&mut rig);
    assert_eq!(messages[0], START);
    assert_eq!(messages[1..], [PULSE; 48]);
    rig.controller.stop();
    rig.run(256);
    assert_eq!(sent(&mut rig), [STOP]);
    rig.run(BEAT);
    assert_eq!(sent(&mut rig), [0u8; 0]);
}

#[test]
fn each_pulse_goes_out_when_its_place_in_the_song_is_heard() {
    let mut rig = sending();
    rig.controller.play(0);
    let mut now = 1_000_000_000;
    for _ in 0..20 {
        rig.block_at(480, now);
        now += 10 * MS;
    }
    let times: Vec<u64> = std::iter::from_fn(|| rig.midi.pop().ok()).skip(1).map(|message| message.at).collect();
    assert_eq!(times[0], 1_000_000_000 + 10 * MS, "the first block is heard a block after it is made");
    for (n, at) in times.iter().enumerate() {
        let due = times[0] as f64 + n as f64 * 500e6 / 24.0;
        assert!((*at as f64 - due).abs() < 22_000.0, "pulse {n} is {} ns out: more than a frame", *at as f64 - due);
    }
}

#[test]
fn a_song_that_starts_further_on_says_where_at_the_next_sixteenth() {
    let mut rig = sending();
    rig.controller.play_song(4 * TICKS_PER_BEAT + TICKS_PER_BEAT / 8);
    rig.run(BEAT / 2);
    let messages: Vec<[u8; 3]> = std::iter::from_fn(|| rig.midi.pop().ok()).map(|message| message.bytes).collect();
    assert_eq!(messages[..3], [[0xF2, 17, 0], [CONTINUE, 0, 0], [PULSE, 0, 0]], "the 17th sixteenth after the first");
}

#[test]
fn a_loop_takes_the_other_machine_back_to_its_start() {
    let mut rig = sending();
    rig.edit(|e| e.set_loop(Some((0, TICKS_PER_BEAT))).unwrap());
    rig.settle();
    rig.controller.play_song(0);
    rig.run(BEAT + BEAT / 24);
    let messages = sent(&mut rig);
    assert_eq!(messages[..2], [START, PULSE]);
    assert_eq!(messages[25..], [STOP, START, PULSE]);
}

#[test]
fn a_song_that_ends_by_itself_stops_the_other_machine() {
    let mut rig = sending();
    rig.controller.play_song(7 * TICKS_PER_BEAT);
    rig.run(2 * BEAT);
    assert_eq!(sent(&mut rig).last(), Some(&STOP));
}

#[test]
fn no_clock_is_sent_unless_it_is_asked_for() {
    let mut rig = sending();
    rig.controller.send_clock(false);
    rig.controller.play(0);
    rig.run(BEAT);
    assert_eq!(sent(&mut rig), [0u8; 0]);
}

// ---- The clock that is followed

/// Frames in a block, and how long it lasts, in nanoseconds.
const BLOCK: usize = 240;
const LASTS: u64 = 5 * MS;

/// A machine that sends a clock to an engine that follows it.
struct Machine {
    rig: Rig,
    now: u64,
    /// When the next pulse is due, and the time from each to the next.
    pulse: f64,
    gap: f64,
    /// How far each pulse may come too early or too late, in nanoseconds.
    uneven: f64,
    /// It is too busy to send its pulses before this.
    busy_until: f64,
    pulses: u64,
}

impl Machine {
    /// The patterns play a note on each beat.
    fn new(tempo: f64) -> Self {
        let mut rig = sending();
        rig.controller.send_clock(false);
        rig.controller.follow_clock(Some(Follows::default()));
        Self { rig, now: 1_000 * MS, pulse: 1_003e6, gap: 60e9 / 24.0 / tempo, uneven: 0.0, busy_until: 0.0, pulses: 0 }
    }

    fn says(&mut self, clock: Clock) {
        self.rig.clocks.push(LiveClock { at: self.now, clock }).unwrap();
    }

    fn set_tempo(&mut self, tempo: f64) {
        self.gap = 60e9 / 24.0 / tempo;
    }

    /// Goes on for this many seconds, with its pulses. Returns the sound.
    fn run(&mut self, seconds: f64) -> Vec<f32> {
        let mut sound = Vec::new();
        for _ in 0..(seconds * 1000.0 / 5.0) as usize {
            while self.pulse < self.now as f64 {
                // As even as a throw of the dice, and the same each time the test is run.
                let dice = (self.pulses * 7919 % 101) as f64 / 50.0 - 1.0;
                let at = (self.pulse + dice * self.uneven).max(self.busy_until) as u64;
                self.rig.clocks.push(LiveClock { at, clock: Clock::Pulse }).unwrap();
                (self.pulse, self.pulses) = (self.pulse + self.gap, self.pulses + 1);
            }
            sound.extend(self.rig.block_at(BLOCK, self.now));
            self.now += LASTS;
        }
        sound
    }

    fn silent_for(&mut self, seconds: f64) {
        for _ in 0..(seconds * 1000.0 / 5.0) as usize {
            self.rig.block_at(BLOCK, self.now);
            self.now += LASTS;
        }
        self.pulse = self.now as f64;
    }

    fn playing(&self) -> bool {
        self.rig.controller.telemetry().playing.load(Relaxed)
    }

    fn tempo(&self) -> f32 {
        f32::from_bits(self.rig.controller.telemetry().clock_tempo.load(Relaxed))
    }

    /// Where in the song the next block starts, in beats.
    fn here(&self) -> f64 {
        self.rig.controller.telemetry().position.load(Relaxed) as f64 / TICKS_PER_BEAT as f64
    }
}

#[test]
fn a_start_of_the_other_machine_plays_the_patterns_from_the_next_pulse_on() {
    let mut machine = Machine::new(120.0);
    assert_eq!(clicks(&machine.run(0.2)), [] as [usize; 0]);
    machine.says(Clock::Start);
    assert!(!machine.playing());
    let sound = machine.run(1.2);
    assert!(machine.playing());
    let beats = clicks(&sound);
    assert_eq!(beats.len(), 3, "a note on each beat, and the first is not lost: {beats:?}");
    machine.says(Clock::Stop);
    machine.run(0.1);
    assert!(!machine.playing());
    assert_eq!(machine.rig.controller.telemetry().clock_turns.load(Relaxed), 2);
}

#[test]
fn the_tempo_is_that_of_the_pulses_and_not_of_the_project() {
    let mut machine = Machine::new(140.0);
    machine.says(Clock::Start);
    machine.run(4.0);
    assert!((machine.tempo() - 140.0).abs() < 0.01, "{}", machine.tempo());
    let before = machine.here();
    machine.run(3.0);
    assert!((machine.here() - before - 7.0).abs() < 0.005, "7 beats in 3 seconds: {}", machine.here() - before);
}

#[test]
fn a_beat_is_heard_at_the_time_of_its_pulse_though_the_pulses_are_uneven() {
    let mut machine = Machine::new(100.0);
    machine.uneven = 1e6;
    machine.says(Clock::Start);
    machine.run(6.0);
    assert!((machine.tempo() - 100.0).abs() < 0.5, "{}", machine.tempo());
    let began = machine.now;
    let sound = machine.run(6.0);
    let beats = clicks(&sound);
    assert_eq!(beats.len(), 10);
    for frame in beats {
        // What is made at a time is heard a block later. The first pulse was the first beat.
        let heard = (began + LASTS) as f64 + frame as f64 / RATE * 1e9 - 1_003e6;
        let off = (heard / 600e6 - (heard / 600e6).round()) * 600.0;
        assert!(off.abs() < 1.0, "a beat is {off} ms out");
    }
}

#[test]
fn pulses_that_are_very_uneven_do_not_throw_it_off() {
    let mut machine = Machine::new(125.0);
    machine.uneven = 3e6;
    machine.says(Clock::Start);
    for _ in 0..20 {
        machine.run(1.0);
        assert!((machine.tempo() - 125.0).abs() < 4.0, "{}", machine.tempo());
    }
    let due = (machine.now + LASTS) as f64 - 1_003e6;
    let off = machine.here() * 60e3 / 125.0 - due / 1e6;
    assert!(off.abs() < 3.0, "{off} ms out");
}

#[test]
fn a_machine_that_is_too_busy_now_and_then_to_send_its_pulses_on_time_does_not_throw_it_off() {
    let mut machine = Machine::new(120.0);
    machine.says(Clock::Start);
    machine.run(4.0);
    for _ in 0..10 {
        // Two or three pulses come late, and all at once.
        machine.busy_until = machine.now as f64 + 50e6;
        for _ in 0..10 {
            machine.run(0.05);
            let off = machine.here() * 500.0 - ((machine.now + LASTS) as f64 - 1_003e6) / 1e6;
            assert!(off.abs() < 3.0, "{off} ms out");
        }
    }
}

#[test]
fn a_new_tempo_of_the_other_machine_is_followed_in_half_a_beat_and_no_beat_is_lost() {
    let mut machine = Machine::new(120.0);
    machine.says(Clock::Start);
    machine.run(2.0);
    machine.set_tempo(90.0);
    machine.run(0.33);
    assert!((machine.tempo() - 90.0).abs() < 1.0, "{}", machine.tempo());
    machine.run(3.0);
    let pulses = machine.pulses as f64 - 1.0 + (machine.now as f64 - machine.pulse + machine.gap) / machine.gap;
    let heard = pulses + LASTS as f64 / machine.gap;
    assert!((machine.here() - heard / 24.0).abs() < 0.01, "{} and {}", machine.here(), heard / 24.0);
}

#[test]
fn a_stop_and_a_continue_go_on_from_the_same_place_and_a_position_from_another() {
    let mut machine = Machine::new(120.0);
    machine.says(Clock::Start);
    machine.run(1.6);
    machine.says(Clock::Stop);
    machine.run(0.5);
    let stopped = machine.here();
    machine.says(Clock::Continue);
    machine.run(0.1);
    assert!((machine.here() - stopped - 0.2).abs() < 0.07, "{stopped} and {}", machine.here());
    machine.says(Clock::Stop);
    machine.says(Clock::Position(16));
    machine.says(Clock::Continue);
    machine.run(0.1);
    assert!((machine.here() - 4.2).abs() < 0.07, "{}", machine.here());
}

#[test]
fn pulses_that_stay_away_leave_the_song_playing_at_the_tempo_it_had() {
    let mut machine = Machine::new(140.0);
    machine.says(Clock::Start);
    machine.run(3.0);
    let before = machine.here();
    machine.silent_for(3.0);
    assert!(machine.playing());
    assert!((machine.here() - before - 7.0).abs() < 0.02, "{}", machine.here() - before);
    // It goes on from where it is when they are back.
    machine.run(1.0);
    assert!((machine.here() - before - 7.0 - 7.0 / 3.0).abs() < 0.05, "{}", machine.here() - before);
}

#[test]
fn a_song_started_here_plays_from_its_own_place_at_the_tempo_of_the_clock() {
    let mut machine = Machine::new(150.0);
    machine.run(2.0);
    machine.rig.controller.play(2 * TICKS_PER_BEAT);
    machine.run(2.0);
    assert!((machine.here() - 7.0).abs() < 0.05, "5 beats in 2 seconds: {}", machine.here());
}

#[test]
fn a_loop_goes_round_while_the_clock_is_followed() {
    let mut machine = Machine::new(120.0);
    machine.rig.edit(|e| e.set_loop(Some((0, 2 * TICKS_PER_BEAT))).unwrap());
    machine.rig.settle();
    machine.rig.controller.follow_clock(Some(Follows { song: true, launcher: false }));
    machine.says(Clock::Start);
    machine.run(3.25);
    assert!((machine.here() - 0.5).abs() < 0.06, "6.5 beats on, in a loop of 2: {}", machine.here());
}

#[test]
fn a_clock_that_is_not_followed_does_nothing() {
    let mut machine = Machine::new(120.0);
    machine.rig.controller.follow_clock(None);
    machine.says(Clock::Start);
    machine.run(1.0);
    assert!(!machine.playing());
    assert_eq!(machine.tempo(), 0.0);
}
