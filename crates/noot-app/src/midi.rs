//! The MIDI inputs and outputs, as the rest of the program sees them.

use crate::{Action, App, LiveInput};
use noot_engine::{Clock, Follows, MidiMessage};
use noot_io::midi::{Message, MidiIn, MidiOut};
use serde::{Deserialize, Serialize};
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MidiSettings {
    /// The names of the inputs that are listened to.
    pub inputs: Vec<String>,
    /// A note is heard exactly one block after it was played, and not at the start of the
    /// next block.
    pub even: bool,
    /// The names of the outputs that the MIDI out modules send to.
    pub outputs: Vec<String>,
    /// The clock of the inputs that are listened to starts and stops the program, and sets
    /// its tempo.
    pub follow_clock: bool,
    /// The outputs that are sent to are sent a clock.
    pub send_clock: bool,
}

pub trait Midi {
    /// The names of the inputs the system has now.
    fn inputs(&self) -> Vec<String>;
    /// Listens to these inputs and to no others. Their notes play through `live`. Returns
    /// each that could not be listened to, with the reason.
    fn listen(&mut self, names: &[String], live: &Arc<LiveInput>) -> Vec<(String, String)>;
    /// The names of the outputs the system has now.
    fn outputs(&self) -> Vec<String>;
    /// Sends what the MIDI out modules are played (`LiveInput::sent`) to these outputs and
    /// to no others, each message at its time. Returns each output that could not be sent
    /// to, with the reason.
    fn send_to(&mut self, names: &[String], live: &Arc<LiveInput>) -> Vec<(String, String)>;
    /// Sends messages at once to those of the outputs that have these names.
    fn send_back(&mut self, names: &[String], messages: &[[u8; 3]]);
}

/// The MIDI inputs and outputs of the system.
#[derive(Default)]
pub struct MidiPorts {
    open: Vec<MidiIn>,
    /// The outputs that are sent to. The thread that sends runs for as long as this is kept.
    sent_to: Arc<Mutex<Vec<MidiOut>>>,
    sending: bool,
}

/// Takes out the messages whose time has come, in the order of their times.
pub fn midi_due(waiting: &mut Vec<MidiMessage>, now: u64) -> Vec<[u8; 3]> {
    waiting.sort_by_key(|message| message.at);
    let due = waiting.partition_point(|message| message.at <= now);
    waiting.drain(..due).map(|message| message.bytes).collect()
}

/// Sends each message when its time has come, to within a millisecond, until the outputs
/// are let go of. This is the MIDI out thread.
fn send_on_time(live: Arc<LiveInput>, outputs: Weak<Mutex<Vec<MidiOut>>>) {
    // A pulse of the clock or a note is late while a busy program has its turn.
    if !noot_io::rt::promote() {
        noot_io::rt::promote_through_realtimekit(noot_io::rt::thread_id());
    }
    let mut waiting = Vec::new();
    while let Some(outputs) = outputs.upgrade() {
        waiting.extend(live.sent());
        for bytes in midi_due(&mut waiting, noot_io::midi::now()) {
            outputs.lock().unwrap().iter_mut().for_each(|output| output.send(&bytes));
        }
        drop(outputs);
        std::thread::sleep(Duration::from_millis(1));
    }
}

impl Midi for MidiPorts {
    fn inputs(&self) -> Vec<String> {
        noot_io::midi::inputs()
    }

    fn listen(&mut self, names: &[String], live: &Arc<LiveInput>) -> Vec<(String, String)> {
        // Each is opened afresh: one that was unplugged and is back is heard again.
        self.open.clear();
        let mut failed = Vec::new();
        for name in names {
            let live = live.clone();
            let heard = move |at: u64, message: Message| match message {
                Message::Pulse => live.clock(Clock::Pulse, at),
                Message::Start => live.clock(Clock::Start, at),
                Message::Continue => live.clock(Clock::Continue, at),
                Message::Stop => live.clock(Clock::Stop, at),
                Message::Position(sixteenth) => live.clock(Clock::Position(sixteenth), at),
                Message::NoteOn { key, velocity, .. } => live.midi(key, velocity, true, at),
                Message::NoteOff { key, .. } => live.midi(key, 0, false, at),
                Message::Control { channel, number, value } => live.control(channel, number, value),
            };
            match MidiIn::open(name, heard) {
                Ok(input) => self.open.push(input),
                Err(why) => failed.push((name.clone(), why)),
            }
        }
        failed
    }

    fn outputs(&self) -> Vec<String> {
        noot_io::midi::outputs()
    }

    fn send_to(&mut self, names: &[String], live: &Arc<LiveInput>) -> Vec<(String, String)> {
        let mut open = self.sent_to.lock().unwrap();
        // One that is open stays open: closing it would cut the notes it has sounding.
        open.retain(|output| names.contains(&output.name));
        let mut failed = Vec::new();
        for name in names {
            if open.iter().any(|output| output.name == *name) {
                continue;
            }
            match MidiOut::open(name) {
                Ok(output) => open.push(output),
                Err(why) => failed.push((name.clone(), why)),
            }
        }
        if !std::mem::replace(&mut self.sending, true) {
            let (live, outputs) = (live.clone(), Arc::downgrade(&self.sent_to));
            std::thread::Builder::new().name("midi out".into()).spawn(move || send_on_time(live, outputs)).unwrap();
        }
        failed
    }

    fn send_back(&mut self, names: &[String], messages: &[[u8; 3]]) {
        for output in self.sent_to.lock().unwrap().iter_mut().filter(|output| names.contains(&output.name)) {
            messages.iter().for_each(|message| output.send(message));
        }
    }
}

/// No MIDI: for tests, and for a run of the program with no window.
pub struct NoMidi;

impl Midi for NoMidi {
    fn inputs(&self) -> Vec<String> {
        Vec::new()
    }

    fn listen(&mut self, _: &[String], _: &Arc<LiveInput>) -> Vec<(String, String)> {
        Vec::new()
    }

    fn outputs(&self) -> Vec<String> {
        Vec::new()
    }

    fn send_to(&mut self, _: &[String], _: &Arc<LiveInput>) -> Vec<(String, String)> {
        Vec::new()
    }

    fn send_back(&mut self, _: &[String], _: &[[u8; 3]]) {}
}

/// A MIDI input or output in the lists of the settings page.
#[derive(Clone, Debug, PartialEq)]
pub struct MidiPort {
    pub name: String,
    /// It has been chosen to be listened to, or sent to.
    pub chosen: bool,
    /// Why a chosen one is not used: it is not plugged in, or what the system said.
    pub trouble: Option<String>,
}

/// The ports there are, and then the chosen ones that are not there now.
fn ports(present: &[String], chosen: &[String], failed: &[(String, String)]) -> Vec<MidiPort> {
    let trouble = |name: &String| match failed.iter().find(|(failed, _)| failed == name) {
        Some((_, why)) => Some(why.clone()),
        None if !present.contains(name) => Some("not plugged in".into()),
        None => None,
    };
    let absent = chosen.iter().filter(|name| !present.contains(name));
    let port = |name: &String| {
        let chosen = chosen.contains(name);
        MidiPort { name: name.clone(), chosen, trouble: trouble(name).filter(|_| chosen) }
    };
    present.iter().chain(absent).map(port).collect()
}

impl App {
    /// Gives the program its MIDI inputs and outputs, and uses the ones chosen in the settings.
    pub fn set_midi(&mut self, midi: Box<dyn Midi>) {
        self.midi = midi;
        self.listen_to_midi();
        self.send_to_midi();
    }

    /// Looks for the outputs there are now, and sends to those of them that are chosen.
    pub(crate) fn send_to_midi(&mut self) {
        let present = self.midi.outputs();
        let chosen = &self.settings.midi.outputs;
        let wanted: Vec<String> = chosen.iter().filter(|name| present.contains(name)).cloned().collect();
        let failed = self.midi.send_to(&wanted, &self.live);
        self.midi_outputs = ports(&present, chosen, &failed);
    }

    /// The MIDI outputs: those the system had when the settings page was last opened, and
    /// those that are chosen.
    pub fn midi_outputs(&self) -> &[MidiPort] {
        &self.midi_outputs
    }

    /// Looks for the inputs there are now, and listens to those of them that are chosen.
    pub(crate) fn listen_to_midi(&mut self) {
        let present = self.midi.inputs();
        let chosen = &self.settings.midi.inputs;
        let wanted: Vec<String> = chosen.iter().filter(|name| present.contains(name)).cloned().collect();
        let failed = self.midi.listen(&wanted, &self.live);
        self.midi_inputs = ports(&present, chosen, &failed);
    }

    /// The MIDI inputs: those the system had when the settings page was last opened, and
    /// those that are chosen.
    pub fn midi_inputs(&self) -> &[MidiPort] {
        &self.midi_inputs
    }

    /// The tempo of the outside clock that is followed, once it is known.
    pub fn clock_tempo(&self) -> Option<f32> {
        Some(f32::from_bits(self.telemetry.clock_tempo.load(Relaxed))).filter(|tempo| *tempo > 0.0)
    }

    /// Tells the engine what an outside clock starts, and goes along with what one has
    /// started and stopped.
    pub(crate) fn follow_clock(&mut self) {
        let (song, launcher) = (self.view.song_mode, self.view.song_mode && self.view.launcher);
        let follows = self.settings.midi.follow_clock.then_some(Follows { song, launcher });
        if follows != self.follows {
            self.engine.follow_clock(follows);
            self.follows = follows;
        }
        let turns = self.telemetry.clock_turns.load(Relaxed);
        if turns != self.clock_turns {
            self.clock_turns = turns;
            match self.telemetry.playing.load(Relaxed) {
                true => self.started(),
                false if self.playing => self.stopped(),
                false => {}
            }
        }
    }

    pub(crate) fn midi_action(&mut self, action: Action) -> Result<(), Action> {
        match action {
            Action::SetMidiInput { name, on } => {
                self.settings.midi.inputs.retain(|chosen| *chosen != name);
                if on {
                    self.settings.midi.inputs.push(name.clone());
                }
                self.save_settings();
                self.listen_to_midi();
                let trouble = self.midi_inputs.iter().find(|input| input.name == name).and_then(|i| i.trouble.clone());
                self.status = match (on, trouble) {
                    (true, Some(why)) => format!("{name} is not heard: {why}"),
                    (true, None) => format!("{name} plays the module the note keys play"),
                    (false, _) => format!("{name} is not listened to any more"),
                };
            }
            Action::SetMidiOutput { name, on } => {
                self.settings.midi.outputs.retain(|chosen| *chosen != name);
                if on {
                    self.settings.midi.outputs.push(name.clone());
                }
                self.save_settings();
                self.send_to_midi();
                let trouble =
                    self.midi_outputs.iter().find(|output| output.name == name).and_then(|o| o.trouble.clone());
                self.status = match (on, trouble) {
                    (true, Some(why)) => format!("{name} is not sent to: {why}"),
                    (true, None) => format!("{name} is sent what the MIDI out modules are played"),
                    (false, _) => format!("{name} is not sent to any more"),
                };
            }
            Action::SetMidiEven(even) => {
                self.settings.midi.even = even;
                self.save_settings();
                self.engine.set_even(even);
                self.status = match even {
                    true => "Every MIDI note is heard exactly one block after it is played".into(),
                    false => "A MIDI note is heard at the start of the next block".into(),
                };
            }
            Action::FollowClock(on) => {
                self.settings.midi.follow_clock = on;
                self.save_settings();
                self.status = match on {
                    true => "The clock that comes in by MIDI starts and stops this, and sets the tempo".into(),
                    false => "The tempo is that of the project".into(),
                };
            }
            Action::SendClock(on) => {
                self.settings.midi.send_clock = on;
                self.save_settings();
                self.engine.send_clock(on);
                self.status = match on {
                    true => "The MIDI outputs are sent a clock".into(),
                    false => "No clock is sent".into(),
                };
            }
            other => return Err(other),
        }
        Ok(())
    }
}
