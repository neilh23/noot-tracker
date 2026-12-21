//! MIDI out: what a MIDI out module is played is sent to the MIDI outputs that are chosen.

mod common;

use common::*;
use midir::MidiInput;
use midir::os::unix::VirtualInput;
use noot_app::{Action, LiveInput, Midi, MidiMessage, MidiPort, MidiPorts, Tab, midi_due};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// MIDI outputs for a test: the names the system is said to have, and the ones that are sent to.
#[derive(Clone, Default)]
struct Synths {
    present: Arc<Mutex<Vec<String>>>,
    sent_to: Arc<Mutex<Vec<String>>>,
}

impl Midi for Synths {
    fn inputs(&self) -> Vec<String> {
        Vec::new()
    }

    fn listen(&mut self, _: &[String], _: &Arc<LiveInput>) -> Vec<(String, String)> {
        Vec::new()
    }

    fn outputs(&self) -> Vec<String> {
        self.present.lock().unwrap().clone()
    }

    fn send_to(&mut self, names: &[String], _: &Arc<LiveInput>) -> Vec<(String, String)> {
        *self.sent_to.lock().unwrap() = names.to_vec();
        Vec::new()
    }

    fn send_back(&mut self, _: &[String], _: &[[u8; 3]]) {}
}

/// A studio that has these MIDI outputs plugged in.
fn with_synths(names: &[&str]) -> (Studio, Synths) {
    let mut studio = Studio::new();
    let synths = Synths::default();
    *synths.present.lock().unwrap() = names.iter().map(|name| name.to_string()).collect();
    studio.app.set_midi(Box::new(synths.clone()));
    (studio, synths)
}

fn output(name: &str, chosen: bool, trouble: Option<&str>) -> MidiPort {
    MidiPort { name: name.into(), chosen, trouble: trouble.map(str::to_string) }
}

fn send_to(studio: &mut Studio, name: &str, on: bool) {
    studio.run(Action::SetMidiOutput { name: name.into(), on });
}

/// What the MIDI out modules were played since this was last asked, as the bytes to send.
fn sent(studio: &Studio) -> Vec<[u8; 3]> {
    studio.live.sent().into_iter().map(|message| message.bytes).collect()
}

#[test]
fn a_midi_out_module_is_played_like_any_other_and_its_notes_wait_to_be_sent() {
    let mut studio = Studio::new();
    studio.add("noot.midi_out");
    studio.settle();
    studio.live.key(0, true);
    studio.sound(1024);
    assert_eq!(sent(&studio), [[0x90, 60, 127]], "the Z key is middle C, on channel 1");
    studio.live.key(0, false);
    studio.sound(1024);
    assert_eq!(sent(&studio), [[0x80, 60, 0]]);
}

#[test]
fn the_channel_of_a_midi_out_module_is_a_setting_of_the_module() {
    let mut studio = Studio::new();
    let midi_out = studio.add("noot.midi_out");
    studio.run(Action::SetParam { module: midi_out, param: 0, value: 9.0, done: true });
    studio.settle();
    studio.live.key(0, true);
    studio.sound(1024);
    assert_eq!(sent(&studio), [[0x99, 60, 127]], "channel 10");
}

#[test]
fn the_notes_go_on_being_made_when_the_sound_card_is_started_again() {
    let mut studio = Studio::new();
    studio.add("noot.midi_out");
    let audio = studio.app.settings().audio.clone();
    studio.run(Action::SetAudio(audio));
    studio.settle();
    studio.live.key(0, true);
    studio.sound(1024);
    assert_eq!(sent(&studio), [[0x90, 60, 127]]);
}

#[test]
fn a_message_is_sent_when_its_time_has_come_and_the_earliest_first() {
    let message = |at, key| MidiMessage { at, bytes: [0x90, key, 127] };
    // As the engine hands them over: one module's messages, then the next module's.
    let mut waiting = vec![message(300, 60), message(900, 62), message(200, 48), message(300, 50)];
    assert_eq!(midi_due(&mut waiting, 100), [] as [[u8; 3]; 0]);
    assert_eq!(midi_due(&mut waiting, 300), [[0x90, 48, 127], [0x90, 60, 127], [0x90, 50, 127]]);
    assert_eq!(waiting, [message(900, 62)], "the last waits for its time");
}

#[test]
fn the_midi_outputs_of_the_system_are_listed_and_one_is_sent_to_when_it_is_chosen() {
    let (mut studio, synths) = with_synths(&["Rack synth", "Drum machine"]);
    assert_eq!(studio.app.midi_outputs(), [output("Rack synth", false, None), output("Drum machine", false, None)]);

    send_to(&mut studio, "Drum machine", true);
    assert_eq!(*synths.sent_to.lock().unwrap(), ["Drum machine"]);
    assert_eq!(studio.app.midi_outputs(), [output("Rack synth", false, None), output("Drum machine", true, None)]);
    assert_eq!(studio.app.status, "Drum machine is sent what the MIDI out modules are played");

    send_to(&mut studio, "Drum machine", false);
    assert!(synths.sent_to.lock().unwrap().is_empty());
    assert_eq!(studio.app.status, "Drum machine is not sent to any more");
}

#[test]
fn the_outputs_that_were_chosen_are_sent_to_the_next_time_the_program_starts() {
    let (mut studio, _) = with_synths(&["Rack synth"]);
    send_to(&mut studio, "Rack synth", true);

    let mut again = Studio::in_folder(studio.folder.clone());
    let next = Synths::default();
    *next.present.lock().unwrap() = vec!["Rack synth".into()];
    again.app.set_midi(Box::new(next.clone()));
    assert_eq!(*next.sent_to.lock().unwrap(), ["Rack synth"]);
}

#[test]
fn a_chosen_output_that_is_not_plugged_in_is_listed_as_such_and_sent_to_once_it_is_back() {
    let (mut studio, synths) = with_synths(&["Rack synth"]);
    send_to(&mut studio, "Rack synth", true);
    synths.present.lock().unwrap().clear();
    // The outputs are looked for again when the settings page is opened.
    studio.run(Action::ShowTab(Tab::Settings));
    assert_eq!(studio.app.midi_outputs(), [output("Rack synth", true, Some("not plugged in"))]);
    assert!(synths.sent_to.lock().unwrap().is_empty());

    *synths.present.lock().unwrap() = vec!["Rack synth".into()];
    studio.run(Action::ShowTab(Tab::Modules));
    studio.run(Action::ShowTab(Tab::Settings));
    assert_eq!(studio.app.midi_outputs(), [output("Rack synth", true, None)]);
    assert_eq!(*synths.sent_to.lock().unwrap(), ["Rack synth"]);
}

/// The synth here is made of software: a MIDI input of the test's own, which the system
/// lists as an output to send to. The MIDI out thread of the program sends to it.
#[test]
fn a_note_of_a_midi_out_module_arrives_at_an_output_of_the_system_that_is_sent_to() {
    let arrived = Arc::new(Mutex::new(Vec::new()));
    let keep = arrived.clone();
    let hear = move |_: u64, bytes: &[u8], _: &mut ()| keep.lock().unwrap().push(bytes.to_vec());
    let _synth = MidiInput::new("noot app test").unwrap().create_virtual("App test synth", hear, ()).unwrap();
    let mut studio = Studio::new();
    studio.add("noot.midi_out");
    studio.app.set_midi(Box::new(MidiPorts::default()));
    let listed = studio.app.midi_outputs().iter().find(|output| output.name.contains("App test synth"));
    let name = listed.expect("the system lists it").name.clone();
    send_to(&mut studio, &name, true);
    assert_eq!(studio.app.status, format!("{name} is sent what the MIDI out modules are played"));

    studio.settle();
    studio.live.key(0, true);
    studio.sound(1024);
    let it_is_there = |_| {
        std::thread::sleep(Duration::from_millis(10));
        !arrived.lock().unwrap().is_empty()
    };
    assert!((0..100).any(it_is_there), "within a second");
    assert_eq!(arrived.lock().unwrap()[0], [0x90, 60, 127]);
}
