//! MIDI clock: the program is started by another machine and keeps its tempo, or the other way
//! round.

mod common;

use common::*;
use midir::os::unix::{VirtualInput, VirtualOutput};
use midir::{MidiInput, MidiOutput};
use noot_app::{Action, Clock, MidiPorts};
use noot_core::TICKS_PER_BEAT;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Frames in a block, and how long it lasts, in nanoseconds.
const BLOCK: usize = 480;
const LASTS: u64 = 10_000_000;

/// Another machine, that sends its clock by hand.
struct Machine {
    now: u64,
    pulse: u64,
}

impl Machine {
    fn new() -> Self {
        Self { now: 1_000_000_000, pulse: 1_000_000_000 }
    }

    /// Its pulses for this many seconds, at 125 beats a minute: one every 20 ms.
    fn runs(&mut self, studio: &mut Studio, seconds: f64) {
        for _ in 0..(seconds * 100.0) as usize {
            while self.pulse < self.now {
                studio.live.clock(Clock::Pulse, self.pulse);
                self.pulse += 20_000_000;
            }
            studio.block_at(BLOCK, self.now);
            studio.app.tick();
            self.now += LASTS;
        }
    }
}

fn following() -> (Studio, Machine) {
    let mut studio = Studio::new();
    studio.run(Action::FollowClock(true));
    studio.settle();
    (studio, Machine::new())
}

fn beats(studio: &Studio) -> f64 {
    studio.app.position() as f64 / TICKS_PER_BEAT as f64
}

#[test]
fn the_start_and_the_stop_of_another_machine_start_and_stop_the_program_at_its_tempo() {
    let (mut studio, mut machine) = following();
    machine.runs(&mut studio, 0.5);
    assert!(!studio.app.playing(), "pulses alone start nothing");
    assert_eq!(studio.app.clock_tempo().map(|tempo| tempo.round()), Some(125.0));

    studio.live.clock(Clock::Start, machine.now);
    machine.runs(&mut studio, 2.0);
    assert!(studio.app.playing());
    assert!((beats(&studio) - 2.0 * 125.0 / 60.0).abs() < 0.05, "{} beats in 2 seconds", beats(&studio));

    studio.live.clock(Clock::Stop, machine.now);
    machine.runs(&mut studio, 0.1);
    assert!(!studio.app.playing());
}

#[test]
fn what_is_started_is_the_song_in_song_mode_and_the_patterns_in_pattern_mode() {
    let (mut studio, mut machine) = following();
    let song = |studio: &mut Studio, machine: &mut Machine| {
        studio.live.clock(Clock::Start, machine.now);
        machine.runs(studio, 0.1);
        studio.app.song_position().is_some()
    };
    assert!(!song(&mut studio, &mut machine));
    let sine = studio.add_wired("noot.sine");
    studio.run(Action::AddPattern(sine));
    let pattern = studio.app.pattern().unwrap().id;
    studio.run(Action::AddBlock { pattern, start: 0 });
    studio.run(Action::SetSongMode(true));
    studio.settle();
    assert!(song(&mut studio, &mut machine));
}

#[test]
fn a_clock_is_not_followed_until_that_is_chosen() {
    let mut studio = Studio::new();
    let mut machine = Machine::new();
    studio.live.clock(Clock::Start, machine.now);
    machine.runs(&mut studio, 0.5);
    assert!(!studio.app.playing());
    assert_eq!(studio.app.clock_tempo(), None);
}

#[test]
fn the_choices_hold_when_the_sound_card_is_started_again_and_the_next_time_the_program_starts() {
    let (mut studio, mut machine) = following();
    studio.run(Action::SendClock(true));
    let audio = studio.app.settings().audio.clone();
    studio.run(Action::SetAudio(audio));
    studio.settle();
    studio.live.clock(Clock::Start, machine.now);
    machine.runs(&mut studio, 0.5);
    assert!(studio.app.playing());
    assert!(studio.live.sent().iter().any(|message| message.bytes[0] == 0xF8));

    let again = Studio::in_folder(studio.folder.clone());
    assert!(again.app.settings().midi.follow_clock && again.app.settings().midi.send_clock);
}

/// The other machine here is made of software: a MIDI input and a MIDI output of the test's
/// own on the system's MIDI.
#[test]
fn the_clock_goes_out_to_an_output_of_the_system_and_comes_in_from_an_input() {
    let arrived = Arc::new(Mutex::new(Vec::new()));
    let keep = arrived.clone();
    let hear = move |_: u64, bytes: &[u8], _: &mut ()| keep.lock().unwrap().push(bytes.to_vec());
    let _slave = MidiInput::new("noot app test").unwrap().create_virtual("App test slave", hear, ()).unwrap();
    let mut master = MidiOutput::new("noot app test").unwrap().create_virtual("App test master").unwrap();

    let mut studio = Studio::new();
    studio.app.set_midi(Box::new(MidiPorts::default()));
    let output = studio.app.midi_outputs().iter().find(|output| output.name.contains("App test slave"));
    let output = output.expect("the system lists it").name.clone();
    let input = studio.app.midi_inputs().iter().find(|input| input.name.contains("App test master"));
    let input = input.expect("the system lists it").name.clone();
    studio.run(Action::SetMidiOutput { name: output, on: true });
    studio.run(Action::SetMidiInput { name: input, on: true });
    studio.run(Action::SendClock(true));
    studio.run(Action::FollowClock(true));
    studio.settle();

    master.send(&[0xFA]).unwrap();
    master.send(&[0xF8]).unwrap();
    let within_a_second = |done: &mut dyn FnMut() -> bool| {
        (0..100).any(|_| {
            std::thread::sleep(Duration::from_millis(10));
            done()
        })
    };
    let plays = within_a_second(&mut || {
        studio.sound(256);
        studio.app.tick();
        studio.app.playing()
    });
    assert!(plays, "the start came in");
    assert!(within_a_second(&mut || arrived.lock().unwrap().len() >= 2), "and went out again");
    assert_eq!(arrived.lock().unwrap()[..2], [vec![0xFA], vec![0xF8]], "each message is one byte");
}
