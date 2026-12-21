//! MIDI out: what a MIDI out module is played goes out as messages for the hardware.
// Tests are not real-time code.
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

mod common;

use common::*;
use noot_doc::{Cell, Id, LinkKind, Note};
use noot_engine::{LiveNote, MidiMessage};
use noot_module_api::table;
use noot_modules::{MidiOut, Sine, midi_out};

// In a debug build, any allocation inside `assert_no_alloc` aborts the test run.
#[cfg(debug_assertions)]
#[global_allocator]
static ALLOC: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

/// The frames in a row of the patterns here: 4 rows to the beat.
const ROW: usize = BEAT / 4;

fn with_a_midi_out() -> (Rig, Id) {
    let mut rig = Rig::new();
    let midi_out = rig.add_alone(table::<MidiOut>());
    (rig, midi_out)
}

/// The messages made since this was last asked.
fn sent(rig: &mut Rig) -> Vec<[u8; 3]> {
    timed(rig).into_iter().map(|message| message.bytes).collect()
}

fn timed(rig: &mut Rig) -> Vec<MidiMessage> {
    std::iter::from_fn(|| rig.midi.pop().ok()).collect()
}

fn off() -> Cell {
    Cell { note: Note::Off, ..Cell::default() }
}

#[test]
fn a_note_of_its_pattern_is_sent_as_a_note_on_and_its_end_as_a_note_off() {
    let (mut rig, midi_out) = with_a_midi_out();
    rig.pattern(midi_out, 16, 4, &[(0, 0, note(60)), (0, 2, off())]);
    rig.play();
    rig.run(ROW);
    assert_eq!(sent(&mut rig), [[0x90, 60, 127]], "middle C, as hard as can be, on channel 1");
    rig.run(2 * ROW);
    assert_eq!(sent(&mut rig), [[0x80, 60, 0]]);
}

#[test]
fn the_channel_setting_of_the_module_says_which_channel_its_notes_go_out_on() {
    let (mut rig, midi_out) = with_a_midi_out();
    rig.set(midi_out, midi_out::CHANNEL, 9.0);
    rig.pattern(midi_out, 16, 4, &[(0, 0, note(36))]);
    rig.play();
    rig.run(ROW);
    assert_eq!(sent(&mut rig), [[0x99, 36, 127]], "the tenth channel: the setting counts from 0");
}

#[test]
fn a_new_note_in_a_track_ends_the_note_before_it() {
    let (mut rig, midi_out) = with_a_midi_out();
    rig.pattern(midi_out, 16, 4, &[(0, 0, note(60)), (0, 1, note(64))]);
    rig.play();
    rig.run(2 * ROW);
    assert_eq!(sent(&mut rig), [[0x90, 60, 127], [0x80, 60, 0], [0x90, 64, 127]]);
}

#[test]
fn the_velocity_of_a_note_is_sent_with_it() {
    let (mut rig, midi_out) = with_a_midi_out();
    rig.sync().unwrap();
    rig.run(1024);
    let soft =
        LiveNote { module: midi_out, on: true, key: 0, step: 62, velocity: 0.5, at: None, slot: 0, effect: None };
    rig.notes.push(soft).ok().unwrap();
    rig.run(1024);
    assert_eq!(sent(&mut rig), [[0x90, 62, 64]]);
}

#[test]
fn stopping_ends_every_note_that_is_sounding_on_the_hardware() {
    let (mut rig, midi_out) = with_a_midi_out();
    rig.pattern(midi_out, 16, 4, &[(0, 0, note(60)), (1, 0, note(67))]);
    rig.play();
    rig.run(ROW);
    assert_eq!(sent(&mut rig), [[0x90, 60, 127], [0x90, 67, 127]]);
    rig.controller.stop();
    rig.run(1024);
    assert_eq!(sent(&mut rig), [[0x80, 60, 0], [0x80, 67, 0]]);
}

#[test]
fn a_midi_out_module_that_is_deleted_leaves_no_note_sounding_on_the_hardware() {
    let (mut rig, midi_out) = with_a_midi_out();
    rig.sync().unwrap();
    rig.run(1024);
    let key_down =
        LiveNote { module: midi_out, on: true, key: 0, step: 62, velocity: 1.0, at: None, slot: 0, effect: None };
    rig.notes.push(key_down).ok().unwrap();
    rig.run(1024);
    assert_eq!(sent(&mut rig), [[0x90, 62, 127]]);

    rig.edit(|e| e.remove_module(midi_out).unwrap());
    rig.sync().unwrap();
    rig.run(1024);
    assert_eq!(sent(&mut rig), [[0x80, 62, 0]]);
}

#[test]
fn a_note_link_into_a_midi_out_module_sends_the_notes_of_a_synth_to_the_hardware_as_well() {
    let (mut rig, midi_out) = with_a_midi_out();
    let sine = rig.add(table::<Sine>());
    rig.edit(|e| e.add_link(LinkKind::Note, (sine, 0), (midi_out, 0)).unwrap());
    rig.pattern(sine, 16, 4, &[(0, 0, note(57)), (0, 2, off())]);
    rig.play();
    assert!(peak(&rig.run(3 * ROW)) > 0.4, "the sine plays its note");
    assert_eq!(sent(&mut rig), [[0x90, 57, 127], [0x80, 57, 0]], "and so does the hardware");
}

#[test]
fn a_note_effect_plays_the_hardware_the_notes_it_sends_out() {
    let (mut rig, midi_out) = with_a_midi_out();
    let effect = rig.add_alone(table::<OctaveUp>());
    rig.edit(|e| e.add_link(LinkKind::Note, (effect, 0), (midi_out, 0)).unwrap());
    rig.pattern(effect, 16, 4, &[(0, 0, note(57)), (0, 2, off())]);
    rig.play();
    rig.run(3 * ROW);
    assert_eq!(sent(&mut rig), [[0x90, 69, 127], [0x80, 69, 0]], "an octave up from the note of the pattern");
}

#[test]
fn each_message_has_the_time_its_frame_is_heard_one_block_after_the_block_is_asked_for() {
    let (mut rig, midi_out) = with_a_midi_out();
    // A note on the second row: 6000 frames in, which is frame 112 of the block of 256 that
    // starts at frame 5888.
    rig.pattern(midi_out, 16, 4, &[(0, 1, note(60))]);
    rig.sync().unwrap();
    rig.controller.play(0);
    let nanos = |frames: usize| (frames as f64 / RATE * 1e9) as u64;
    let second = 1_000_000_000;
    for block in 0..24 {
        rig.block_at(256, second + nanos(block * 256));
    }
    let [message] = timed(&mut rig)[..] else { panic!("one note") };
    assert_eq!(message.bytes, [0x90, 60, 127]);
    assert_eq!(message.at, second + nanos(5888) + nanos(256) + nanos(112));
}

#[test]
fn where_blocks_have_no_time_a_message_is_to_be_sent_at_once() {
    let (mut rig, midi_out) = with_a_midi_out();
    rig.pattern(midi_out, 16, 4, &[(0, 0, note(60))]);
    rig.play();
    rig.run(ROW);
    assert_eq!(timed(&mut rig), [MidiMessage { at: 0, bytes: [0x90, 60, 127] }]);
}
