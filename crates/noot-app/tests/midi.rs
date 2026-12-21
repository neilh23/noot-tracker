//! MIDI in: a keyboard that is listened to plays the module the note keys play.

mod common;

use common::*;
use midir::MidiOutput;
use midir::os::unix::VirtualOutput;
use noot_app::{Action, LiveInput, Midi, MidiPort, MidiPorts, Selected, Tab};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// MIDI inputs for a test: the names the system is said to have, the ones that are being
/// listened to, and one that the system will not open.
#[derive(Clone, Default)]
struct Keyboards {
    present: Arc<Mutex<Vec<String>>>,
    listened_to: Arc<Mutex<Vec<String>>>,
    /// The MIDI outputs that are plugged in, and those of them that are sent to.
    synths: Arc<Mutex<Vec<String>>>,
    sent_to: Arc<Mutex<Vec<String>>>,
}

const BROKEN: &str = "Broken keys";

impl Midi for Keyboards {
    fn inputs(&self) -> Vec<String> {
        self.present.lock().unwrap().clone()
    }

    fn listen(&mut self, names: &[String], _: &Arc<LiveInput>) -> Vec<(String, String)> {
        let (broken, working): (Vec<String>, Vec<String>) = names.iter().cloned().partition(|name| name == BROKEN);
        *self.listened_to.lock().unwrap() = working;
        broken.into_iter().map(|name| (name, "the system would not open it".to_string())).collect()
    }

    fn outputs(&self) -> Vec<String> {
        self.synths.lock().unwrap().clone()
    }

    fn send_to(&mut self, names: &[String], _: &Arc<LiveInput>) -> Vec<(String, String)> {
        *self.sent_to.lock().unwrap() = names.to_vec();
        Vec::new()
    }

    fn send_back(&mut self, _: &[String], _: &[[u8; 3]]) {}
}

/// A studio that has these MIDI inputs plugged in.
fn with_keyboards(names: &[&str]) -> (Studio, Keyboards) {
    let mut studio = Studio::new();
    let keyboards = Keyboards::default();
    *keyboards.present.lock().unwrap() = names.iter().map(|name| name.to_string()).collect();
    studio.app.set_midi(Box::new(keyboards.clone()));
    (studio, keyboards)
}

fn input(name: &str, chosen: bool, trouble: Option<&str>) -> MidiPort {
    MidiPort { name: name.into(), chosen, trouble: trouble.map(str::to_string) }
}

fn listen(studio: &mut Studio, name: &str, on: bool) {
    studio.run(Action::SetMidiInput { name: name.into(), on });
}

#[test]
fn a_midi_key_plays_the_selected_module_as_hard_as_it_is_hit_until_it_goes_up() {
    let mut studio = Studio::new();
    let sine = studio.add_wired("noot.sine");
    studio.run(Action::Select(Selected::Module(sine)));
    studio.settle();

    studio.app.live().midi(69, 127, true, 0);
    let loud = peak(&studio.sound(4800));
    assert!(loud > 0.4, "hit as hard as can be: {loud}");
    studio.app.live().midi(69, 0, false, 0);
    studio.sound(RATE * 2);
    assert_eq!(peak(&studio.sound(4800)), 0.0, "the key went up, and the note has died away");

    studio.app.live().midi(69, 32, true, 0);
    let soft = peak(&studio.sound(4800));
    assert!(soft > 0.0 && soft < loud / 2.0, "hit softly: {soft}");
}

#[test]
fn a_midi_key_that_went_down_on_one_module_goes_up_on_it_after_another_is_selected() {
    let mut studio = Studio::new();
    let (sine, other) = (studio.add_wired("noot.sine"), studio.add("noot.sine"));
    studio.run(Action::Select(Selected::Module(sine)));
    studio.settle();
    studio.app.live().midi(60, 100, true, 0);
    assert!(peak(&studio.sound(4800)) > 0.0);
    studio.run(Action::Select(Selected::Module(other)));
    studio.app.live().midi(60, 0, false, 0);
    studio.sound(RATE * 2);
    assert_eq!(peak(&studio.sound(4800)), 0.0, "no note is left sounding");
}

/// The keyboard here is made of software: a MIDI output of the test's own on the system's
/// MIDI, which the system lists as an input.
#[test]
fn a_key_of_an_input_of_the_system_that_is_listened_to_is_heard() {
    let mut keys = MidiOutput::new("noot app test").unwrap().create_virtual("App test keys").unwrap();
    let mut studio = Studio::new();
    studio.add_wired("noot.sine");
    studio.settle();
    studio.app.set_midi(Box::new(MidiPorts::default()));
    let listed = studio.app.midi_inputs().iter().find(|input| input.name.contains("App test keys"));
    let name = listed.expect("the system lists it").name.clone();
    listen(&mut studio, &name, true);
    assert_eq!(studio.app.midi_inputs().iter().find(|input| input.name == name).unwrap().trouble, None);

    keys.send(&[0x90, 69, 127]).unwrap();
    // The note comes on a thread of the input's own: within a second, a block of sound has it.
    let a_block_has_it = |_| {
        std::thread::sleep(Duration::from_millis(10));
        peak(&studio.sound(480)) > 0.0
    };
    assert!((0..100).any(a_block_has_it));
}

/// As above, with a knob of the software keyboard: it is learned for the level of the sine.
#[test]
fn a_control_of_an_input_of_the_system_that_is_listened_to_is_learned() {
    let mut knobs = MidiOutput::new("noot app test").unwrap().create_virtual("App test knobs").unwrap();
    let mut studio = Studio::new();
    let sine = studio.add_wired("noot.sine");
    studio.app.set_midi(Box::new(MidiPorts::default()));
    let listed = studio.app.midi_inputs().iter().find(|input| input.name.contains("App test knobs"));
    let name = listed.expect("the system lists it").name.clone();
    listen(&mut studio, &name, true);

    let level = noot_doc::MidiTarget::Param(noot_doc::ParamRef { module: sine, param: 0 });
    studio.run(Action::LearnMidi(level));
    knobs.send(&[0xB2, 20, 64]).unwrap();
    // The move comes on a thread of the input's own: within a second, a tick has seen it.
    let a_tick_has_it = |_| {
        std::thread::sleep(Duration::from_millis(10));
        studio.app.tick();
        studio.app.learned(level).is_some()
    };
    assert!((0..100).any(a_tick_has_it));
    assert_eq!(studio.app.learned(level).map(|link| (link.channel, link.control)), Some((2, 20)));
}

#[test]
fn the_midi_inputs_of_the_system_are_listed_and_one_is_listened_to_when_it_is_chosen() {
    let (mut studio, keyboards) = with_keyboards(&["Keys 49", "Pads"]);
    assert_eq!(studio.app.midi_inputs(), [input("Keys 49", false, None), input("Pads", false, None)]);

    listen(&mut studio, "Pads", true);
    assert_eq!(*keyboards.listened_to.lock().unwrap(), ["Pads"]);
    assert_eq!(studio.app.midi_inputs(), [input("Keys 49", false, None), input("Pads", true, None)]);
    assert_eq!(studio.app.status, "Pads plays the module the note keys play");

    listen(&mut studio, "Pads", false);
    assert!(keyboards.listened_to.lock().unwrap().is_empty());
    assert_eq!(studio.app.status, "Pads is not listened to any more");
}

#[test]
fn the_inputs_that_were_chosen_are_remembered_and_listened_to_the_next_time_the_program_starts() {
    let (mut studio, _) = with_keyboards(&["Keys 49"]);
    listen(&mut studio, "Keys 49", true);
    studio.run(Action::SetMidiEven(true));

    let mut again = Studio::in_folder(studio.folder.clone());
    let next = Keyboards::default();
    *next.present.lock().unwrap() = vec!["Keys 49".into()];
    again.app.set_midi(Box::new(next.clone()));
    assert_eq!(*next.listened_to.lock().unwrap(), ["Keys 49"]);
    assert!(again.app.settings().midi.even);
}

#[test]
fn a_chosen_input_that_is_not_plugged_in_is_listed_as_such_and_heard_once_it_is_back() {
    let (mut studio, keyboards) = with_keyboards(&["Keys 49"]);
    listen(&mut studio, "Keys 49", true);
    keyboards.present.lock().unwrap().clear();
    // The inputs are looked for again when the settings page is opened.
    studio.run(Action::ShowTab(Tab::Settings));
    assert_eq!(studio.app.midi_inputs(), [input("Keys 49", true, Some("not plugged in"))]);
    assert!(keyboards.listened_to.lock().unwrap().is_empty());

    keyboards.present.lock().unwrap().push("Keys 49".into());
    studio.run(Action::ShowTab(Tab::Settings));
    assert_eq!(studio.app.midi_inputs(), [input("Keys 49", true, None)]);
    assert_eq!(*keyboards.listened_to.lock().unwrap(), ["Keys 49"]);
}

#[test]
fn an_input_that_the_system_will_not_open_says_why() {
    let (mut studio, _) = with_keyboards(&[BROKEN]);
    listen(&mut studio, BROKEN, true);
    assert_eq!(studio.app.midi_inputs(), [input(BROKEN, true, Some("the system would not open it"))]);
    assert_eq!(studio.app.status, "Broken keys is not heard: the system would not open it");
}

const MS: u64 = 1_000_000;
/// The frames in a block of 10 ms.
const BLOCK: usize = 480;

/// A MIDI key goes down 4 ms into one block of 10 ms: 192 frames in. Returns the left side
/// of the block after it.
fn the_block_after_a_key(studio: &mut Studio) -> Vec<f32> {
    studio.add_wired("noot.sine");
    studio.settle();
    studio.app.live().midi(69, 127, true, 44 * MS + MS / 100);
    studio.block_at(BLOCK, 50 * MS)
}

#[test]
fn at_once_a_midi_note_is_heard_from_the_start_of_the_next_block() {
    let mut studio = Studio::new();
    let sound = the_block_after_a_key(&mut studio);
    assert!(peak(&sound[1..8]) > 0.0);
}

#[test]
fn in_even_mode_a_midi_note_is_heard_as_far_into_the_next_block_as_its_key_was_into_its_own() {
    let mut studio = Studio::new();
    studio.run(Action::SetMidiEven(true));
    let sound = the_block_after_a_key(&mut studio);
    assert_eq!(peak(&sound[..192]), 0.0, "nothing for 4 ms");
    assert!(peak(&sound[193..200]) > 0.0, "and then the note");
}

#[test]
fn even_mode_is_still_on_when_the_sound_card_is_started_again_and_the_next_time_the_program_starts() {
    let mut studio = Studio::new();
    studio.run(Action::SetMidiEven(true));
    let audio = studio.app.settings().audio.clone();
    studio.run(Action::SetAudio(audio));
    let sound = the_block_after_a_key(&mut studio);
    assert_eq!(peak(&sound[..192]), 0.0, "the new engine was told");
    assert!(peak(&sound[193..200]) > 0.0);

    let mut again = Studio::in_folder(studio.folder.clone());
    let sound = the_block_after_a_key(&mut again);
    assert_eq!(peak(&sound[..192]), 0.0, "and so was the engine of the next session");
    assert!(peak(&sound[193..200]) > 0.0);
}

#[test]
fn even_mode_is_a_setting_that_says_what_it_does() {
    let mut studio = Studio::new();
    assert!(!studio.app.settings().midi.even, "notes are heard at once to begin with");
    studio.run(Action::SetMidiEven(true));
    assert!(studio.app.settings().midi.even);
    assert_eq!(studio.app.status, "Every MIDI note is heard exactly one block after it is played");
    studio.run(Action::SetMidiEven(false));
    assert_eq!(studio.app.status, "A MIDI note is heard at the start of the next block");
}
