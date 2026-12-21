use midir::os::unix::{VirtualInput, VirtualOutput};
use midir::{MidiInput, MidiOutput};
use noot_io::midi::{self, Message, MidiIn, MidiOut};
use std::sync::mpsc::channel;
use std::time::Duration;

const A_SECOND: Duration = Duration::from_secs(1);

/// The keyboard here is made of software: a MIDI output of the test's own, which the system
/// lists as an input to listen to.
#[test]
fn the_notes_of_an_input_the_system_lists_arrive_with_the_time_they_came_at() {
    let mut keys = MidiOutput::new("noot test").unwrap().create_virtual("Test keys").unwrap();
    let name = midi::inputs().into_iter().find(|name| name.contains("Test keys")).expect("the system lists it");

    let (heard, notes) = channel();
    let hear = move |at, message| {
        let _ = heard.send((at, message));
    };
    let _listening = MidiIn::open(&name, hear).unwrap();
    let before = midi::now();
    keys.send(&[0x90, 60, 100]).unwrap();
    keys.send(&[0x80, 60, 0]).unwrap();

    let (down_at, down) = notes.recv_timeout(A_SECOND).unwrap();
    let (up_at, up) = notes.recv_timeout(A_SECOND).unwrap();
    assert_eq!(down, Message::NoteOn { channel: 0, key: 60, velocity: 100 });
    assert_eq!(up, Message::NoteOff { channel: 0, key: 60 });
    assert!(before <= down_at && down_at <= up_at && up_at <= midi::now(), "on the clock of `now`");
}

#[test]
fn a_message_sent_to_an_output_of_the_system_arrives_and_closing_the_output_ends_every_note() {
    let (heard, arrived) = channel();
    let hear = move |_: u64, bytes: &[u8], _: &mut ()| heard.send(bytes.to_vec()).unwrap();
    let _synth = MidiInput::new("noot io test").unwrap().create_virtual("Test synth", hear, ()).unwrap();
    let name = midi::outputs().into_iter().find(|name| name.contains("Test synth")).expect("the system lists it");

    let mut output = MidiOut::open(&name).unwrap();
    output.send(&[0x93, 60, 100]);
    assert_eq!(arrived.recv_timeout(A_SECOND).unwrap(), [0x93, 60, 100]);

    drop(output);
    let all_notes_off: Vec<Vec<u8>> = (0..16).map(|_| arrived.recv_timeout(A_SECOND).unwrap()).collect();
    assert_eq!(all_notes_off[0], [0xB0, 123, 0]);
    assert_eq!(all_notes_off[15], [0xBF, 123, 0], "on each of the 16 channels");
}

#[test]
fn the_ports_this_program_has_open_are_not_in_its_own_lists() {
    let keys = MidiOutput::new("noot io test").unwrap().create_virtual("Own ports keys").unwrap();
    let name = midi::inputs().into_iter().find(|name| name.contains("Own ports keys")).unwrap();
    let _listening = MidiIn::open(&name, |_, _| {}).unwrap();
    // The system would let the program send to the port it listens with.
    assert!(!midi::outputs().iter().any(|output| output.starts_with("noot:")), "{:?}", midi::outputs());
    drop(keys);
}

#[test]
fn an_output_that_does_not_exist_is_refused() {
    let refused = MidiOut::open("No such synth").err();
    assert_eq!(refused.as_deref(), Some("there is no MIDI output called No such synth"));
}

#[test]
fn an_input_that_does_not_exist_is_refused() {
    let refused = MidiIn::open("No such keyboard", |_, _| {}).err();
    assert_eq!(refused.as_deref(), Some("there is no MIDI input called No such keyboard"));
}
