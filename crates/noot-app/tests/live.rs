//! What keeps a set safe on stage: panic, lock mode, the tempo nudge, soft takeover, values
//! sent back to the MIDI hardware, and whether everything is loaded.

mod common;

use common::*;
use noot_app::{Action, LiveInput, LiveSettings, Midi, NewController, Ready, Selected, Tab};
use noot_doc::{Id, MidiTarget, ParamRef};
use noot_modules::sine;
use std::sync::{Arc, Mutex};

const DESK: &str = "Motor desk";
const SYNTH: &str = "Rack synth";

/// What was sent back to the hardware: the outputs it went to, and the message.
type SentBack = Arc<Mutex<Vec<(Vec<String>, [u8; 3])>>>;

/// A desk with motor faders, which is an input and an output, and a synth that is only an output.
struct Hardware(SentBack);

impl Midi for Hardware {
    fn inputs(&self) -> Vec<String> {
        vec![DESK.into()]
    }

    fn listen(&mut self, _: &[String], _: &Arc<LiveInput>) -> Vec<(String, String)> {
        Vec::new()
    }

    fn outputs(&self) -> Vec<String> {
        vec![DESK.into(), SYNTH.into()]
    }

    fn send_to(&mut self, _: &[String], _: &Arc<LiveInput>) -> Vec<(String, String)> {
        Vec::new()
    }

    fn send_back(&mut self, names: &[String], messages: &[[u8; 3]]) {
        self.0.lock().unwrap().extend(messages.iter().map(|message| (names.to_vec(), *message)));
    }
}

/// A sine whose level is half way up, a knob for the level on a view of the controller
/// editor, and control 20 of the hardware learned for the knob.
fn a_set() -> (Studio, ParamRef, Id) {
    let mut studio = Studio::new();
    let sine = studio.add_wired("noot.sine");
    let level = ParamRef { module: sine, param: sine::LEVEL };
    studio.run(Action::ShowTab(Tab::Controllers));
    studio.run(Action::AddController { new: NewController::Knob(level), pos: None });
    let Selected::Controller(knob) = studio.app.view.selected else { panic!("no knob: {}", studio.app.status) };
    studio.run(Action::LearnMidi(MidiTarget::Controller { id: knob, axis: 0 }));
    studio.app.live().control(0, 20, 0);
    studio.run(Action::SetParam { module: sine, param: sine::LEVEL, value: 0.5, done: true });
    a_moment(&mut studio);
    (studio, level, knob)
}

/// Long enough for a control that has stopped to count as resting.
fn a_moment(studio: &mut Studio) {
    for _ in 0..10 {
        studio.sound(256);
    }
}

fn turn(studio: &mut Studio, to: u8) {
    studio.app.live().control(0, 20, to);
    a_moment(studio);
}

fn set(studio: &Studio, target: ParamRef) -> f32 {
    studio.app.doc().module(target.module).unwrap().params[target.param]
}

// ---- Panic

#[test]
fn panic_stops_a_note_that_hangs() {
    let mut studio = Studio::new();
    studio.add_wired("noot.sine");
    studio.settle();
    // The keyboard is unplugged with a key down: the note off never comes.
    studio.app.live().midi(60, 127, true, 0);
    studio.sound(4800);
    assert!(peak(&studio.sound(4800)) > 0.05);
    studio.keys(&["Ctrl+Shift+P"]);
    studio.sound(48_000);
    assert!(peak(&studio.sound(4800)) < 1e-3, "it has died away");
    assert_eq!(studio.app.status, "Every note was stopped");
}

#[test]
fn panic_tells_every_channel_of_the_midi_hardware() {
    let mut studio = Studio::new();
    studio.run(Action::Panic);
    studio.sound(256);
    let sent: Vec<[u8; 3]> = studio.app.live().sent().into_iter().map(|message| message.bytes).collect();
    let all_notes_off: Vec<[u8; 3]> = (0..16).map(|channel| [0xB0 + channel, 123, 0]).collect();
    assert_eq!(sent, all_notes_off);
}

// ---- The lock

#[test]
fn with_the_lock_on_nothing_of_the_project_can_be_changed() {
    let (mut studio, level, _) = a_set();
    studio.keys(&["Ctrl+Shift+L"]);
    assert!(studio.app.locked());
    let before = studio.app.doc().clone();
    let refused = [
        Action::AddModule { kind: "noot.sine".into(), pos: [0.0, 0.0] },
        Action::Select(Selected::Module(level.module)),
        Action::DeleteSelected,
        Action::SetParam { module: level.module, param: level.param, value: 0.9, done: true },
        Action::SetTempo { tempo: 90.0, done: true },
        Action::Undo,
        Action::New,
    ];
    for action in refused {
        studio.run(action);
    }
    assert_eq!(studio.app.doc(), &before);
    assert_eq!(studio.app.status, "Locked: switch the lock off to change the project (Ctrl+Shift+L)");
    assert_eq!(studio.app.view.start, None, "and the start screen is not opened");

    studio.keys(&["Ctrl+Shift+L", "Ctrl+Z"]);
    assert_ne!(studio.app.doc(), &before, "the lock is off");
}

#[test]
fn with_the_lock_on_the_controllers_still_play() {
    let (mut studio, level, knob) = a_set();
    studio.run(Action::ToggleLock);
    studio.run(Action::PlayController { id: knob, at: [0.25, 0.0], done: true });
    assert_eq!(set(&studio, level), 0.25, "from the screen");
    a_moment(&mut studio);
    turn(&mut studio, 32);
    turn(&mut studio, 127);
    assert_eq!(set(&studio, level), 1.0, "and from the hardware");
    assert!(studio.app.locked(), "and the lock is still on");
}

#[test]
fn performance_mode_switches_the_lock_on_and_puts_it_back() {
    let mut studio = Studio::new();
    studio.run(Action::TogglePerformance);
    assert!(studio.app.locked());
    studio.run(Action::TogglePerformance);
    assert!(!studio.app.locked());

    let live = LiveSettings { lock_on_stage: false, ..studio.app.settings().live.clone() };
    studio.run(Action::SetLive(live));
    studio.run(Action::TogglePerformance);
    assert!(!studio.app.locked(), "unless the settings say not to");
}

// ---- The nudge

#[test]
fn the_tempo_is_nudged_by_the_percent_in_the_settings_and_the_project_keeps_its_own() {
    let mut studio = Studio::new();
    studio.run(Action::SetLive(LiveSettings { nudge: 8.0, ..Default::default() }));
    studio.run(Action::SetTempo { tempo: 100.0, done: true });
    let position = |studio: &mut Studio| {
        studio.sound(48_000);
        studio.app.position() as f64 / noot_core::TICKS_PER_BEAT as f64
    };
    studio.run(Action::Play);
    let start = position(&mut studio);
    studio.keys(&["Alt+Right"]);
    assert_eq!(studio.app.status, "The tempo is 8 % faster while the key is held");
    let nudged = position(&mut studio);
    studio.run(Action::NudgeTempo(0));
    let after = position(&mut studio);
    let beats = |from: f64, to: f64| ((to - from) * 100.0).round() / 100.0;
    assert_eq!(beats(0.0, nudged - start), 1.8, "100 and 8 % is 108 beats a minute");
    assert_eq!(beats(nudged, after), 1.67, "and then 100 again");
    assert_eq!(studio.app.doc().tempo, 100.0);
}

// ---- Soft takeover

#[test]
fn a_control_that_is_not_where_its_value_is_says_which_way_to_turn_it() {
    let (mut studio, level, _) = a_set();
    turn(&mut studio, 13);
    assert_eq!(set(&studio, level), 0.5, "the value does not jump");
    let words = "Turn the control up to take hold of Sine level: the control is at 10 %, and the value at 50 %";
    assert_eq!(studio.app.status, words);
    turn(&mut studio, 80);
    assert!((set(&studio, level) - 80.0 / 127.0).abs() < 1e-5, "it went past the value, and has hold of it");
    turn(&mut studio, 10);
    assert!((set(&studio, level) - 10.0 / 127.0).abs() < 1e-5, "and keeps it, after a rest too");
}

#[test]
fn a_value_that_was_moved_on_the_screen_is_out_of_the_hand_of_its_control() {
    let (mut studio, level, _) = a_set();
    turn(&mut studio, 64);
    turn(&mut studio, 127);
    assert_eq!(set(&studio, level), 1.0);
    studio.run(Action::SetParam { module: level.module, param: level.param, value: 0.25, done: true });
    a_moment(&mut studio);
    turn(&mut studio, 120);
    assert_eq!(set(&studio, level), 0.25);
}

#[test]
fn without_soft_takeover_the_value_jumps_to_the_control() {
    let (mut studio, level, _) = a_set();
    studio.run(Action::SetLive(LiveSettings { soft_takeover: false, ..Default::default() }));
    turn(&mut studio, 127);
    assert_eq!(set(&studio, level), 1.0);
}

// ---- Values sent back

/// The set, with the desk and the synth plugged in, and the desk chosen as an input.
fn with_hardware(outputs: &[&str]) -> (Studio, ParamRef, SentBack) {
    let (mut studio, level, _) = a_set();
    let sent = SentBack::default();
    studio.app.set_midi(Box::new(Hardware(sent.clone())));
    studio.run(Action::SetMidiInput { name: DESK.into(), on: true });
    for name in outputs {
        studio.run(Action::SetMidiOutput { name: name.to_string(), on: true });
    }
    a_moment(&mut studio);
    sent.lock().unwrap().clear();
    (studio, level, sent)
}

#[test]
fn a_value_that_is_moved_on_the_screen_is_sent_back_to_its_control() {
    let (mut studio, level, sent) = with_hardware(&[DESK, SYNTH]);
    studio.run(Action::SetParam { module: level.module, param: level.param, value: 1.0, done: true });
    a_moment(&mut studio);
    // Once, and to the desk only: the synth is not listened to, so it is not a control.
    assert_eq!(*sent.lock().unwrap(), [(vec![DESK.to_string()], [0xB0, 20, 127])]);
}

#[test]
fn a_value_that_its_control_moves_is_not_sent_back_to_it() {
    let (mut studio, level, sent) = with_hardware(&[DESK]);
    turn(&mut studio, 64);
    turn(&mut studio, 100);
    assert!((set(&studio, level) - 100.0 / 127.0).abs() < 1e-5);
    assert_eq!(*sent.lock().unwrap(), []);
}

#[test]
fn nothing_is_sent_back_when_the_settings_say_so_or_the_desk_is_not_an_output_that_is_chosen() {
    let move_it = |studio: &mut Studio, level: ParamRef| {
        studio.run(Action::SetParam { module: level.module, param: level.param, value: 1.0, done: true });
        a_moment(studio);
    };
    let (mut studio, level, sent) = with_hardware(&[SYNTH]);
    move_it(&mut studio, level);
    assert_eq!(*sent.lock().unwrap(), []);

    let (mut studio, level, sent) = with_hardware(&[DESK]);
    studio.run(Action::SetLive(LiveSettings { send_back: false, ..Default::default() }));
    move_it(&mut studio, level);
    assert_eq!(*sent.lock().unwrap(), []);
}

// ---- Everything is loaded

#[test]
fn the_project_is_ready_when_every_sample_is_in_memory() {
    let mut studio = Studio::new();
    assert_eq!(studio.app.ready().words(), "Ready: 0 samples in memory, 0 bytes");
    let sampler = studio.add_wired("noot.sampler");
    let wav = studio.wav("thump.wav", 0.5, 1000);
    studio.run(Action::LoadSample { module: sampler, slot: 0, path: wav });
    studio.app.wait();
    let ready = Ready { samples: 1, bytes: 4000, long_files: 0, banks: 0, missing: vec![] };
    assert_eq!(studio.app.ready(), ready);
    assert_eq!(ready.words(), "Ready: 1 sample in memory, 4.0 kB");
}

#[test]
fn a_sample_that_is_gone_is_named() {
    let ready = Ready { samples: 2, bytes: 8000, long_files: 1, banks: 0, missing: vec!["kick.wav".into()] };
    let words = "Not ready: kick.wav missing (2 samples in memory, 8.0 kB, and 1 long file played from the disk)";
    assert_eq!(ready.words(), words);
}
