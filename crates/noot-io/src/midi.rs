//! MIDI in and out: the inputs and outputs the system has, the notes that arrive on an input,
//! and messages sent to an output.

use midir::{Ignore, MidiInput, MidiInputConnection, MidiOutput, MidiOutputConnection};
use std::sync::OnceLock;
use std::time::Instant;

/// What a MIDI device says that the program acts on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Message {
    NoteOn {
        channel: u8,
        key: u8,
        velocity: u8,
    },
    NoteOff {
        channel: u8,
        key: u8,
    },
    /// A knob, a fader, a pedal or a button of the hardware: the controller of this number
    /// (a "CC") is at `value`, from 0 to 127.
    Control {
        channel: u8,
        number: u8,
        value: u8,
    },
    /// The clock of another machine: one of its 24 pulses to the beat.
    Pulse,
    Start,
    Continue,
    Stop,
    /// Where to continue from, in sixteenths from the start of the song.
    Position(u16),
}

/// Reads one message. A note on with no velocity is a note off: many keyboards send that.
/// Anything that is not a note, a controller or a clock is passed over.
pub fn parse(bytes: &[u8]) -> Option<Message> {
    match *bytes {
        [0xF8] => return Some(Message::Pulse),
        [0xFA] => return Some(Message::Start),
        [0xFB] => return Some(Message::Continue),
        [0xFC] => return Some(Message::Stop),
        [0xF2, low, high] => return Some(Message::Position(low as u16 | (high as u16) << 7)),
        _ => {}
    }
    let &[status, key, velocity] = bytes else { return None };
    let channel = status & 0x0F;
    match status & 0xF0 {
        0x90 if velocity > 0 => Some(Message::NoteOn { channel, key, velocity }),
        0x80 | 0x90 => Some(Message::NoteOff { channel, key }),
        0xB0 => Some(Message::Control { channel, number: key, value: velocity }),
        _ => None,
    }
}

/// Nanoseconds on the clock that MIDI messages and blocks of sound are both timed by.
pub fn now() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_nanos() as u64
}

/// The system lists the ports this program has open with the rest, under the program's name.
/// They are left out: the program does not listen to itself.
fn of_others(name: &str) -> bool {
    !name.starts_with("noot:")
}

/// The names of the MIDI inputs the system has now.
pub fn inputs() -> Vec<String> {
    let Ok(midi) = MidiInput::new("noot") else { return Vec::new() };
    midi.ports().iter().filter_map(|port| midi.port_name(port).ok()).filter(|name| of_others(name)).collect()
}

/// A MIDI input that is listened to for as long as this is kept.
pub struct MidiIn {
    _connection: MidiInputConnection<()>,
}

impl MidiIn {
    /// Listens to the input of this name. `on` is called for each note and each move of a
    /// controller, on a thread of the input's own, with the time the message arrived by `now`.
    pub fn open(name: &str, mut on: impl FnMut(u64, Message) + Send + 'static) -> Result<Self, String> {
        let mut midi = MidiInput::new("noot").map_err(|e| e.to_string())?;
        midi.ignore(Ignore::SysexAndActiveSense);
        let named = |port: &midir::MidiInputPort| midi.port_name(port).is_ok_and(|port| port == name);
        let port = midi.ports().into_iter().find(named).ok_or(format!("there is no MIDI input called {name}"))?;
        let heard = move |_: u64, bytes: &[u8], _: &mut ()| {
            let at = now();
            if let Some(message) = parse(bytes) {
                on(at, message);
            }
        };
        let connection = midi.connect(&port, "noot in", heard, ()).map_err(|e| e.to_string())?;
        Ok(Self { _connection: connection })
    }
}

/// The names of the MIDI outputs the system has now.
pub fn outputs() -> Vec<String> {
    let Ok(midi) = MidiOutput::new("noot") else { return Vec::new() };
    midi.ports().iter().filter_map(|port| midi.port_name(port).ok()).filter(|name| of_others(name)).collect()
}

/// A MIDI output that messages can be sent to for as long as this is kept.
pub struct MidiOut {
    pub name: String,
    connection: MidiOutputConnection,
}

impl MidiOut {
    pub fn open(name: &str) -> Result<Self, String> {
        let midi = MidiOutput::new("noot").map_err(|e| e.to_string())?;
        let named = |port: &midir::MidiOutputPort| midi.port_name(port).is_ok_and(|port| port == name);
        let port = midi.ports().into_iter().find(named).ok_or(format!("there is no MIDI output called {name}"))?;
        let connection = midi.connect(&port, "noot out").map_err(|e| e.to_string())?;
        Ok(Self { name: name.into(), connection })
    }

    /// Sends one message. One that the output will not take is lost. A message of a clock is
    /// its first byte alone.
    pub fn send(&mut self, bytes: &[u8]) {
        let length = if bytes[0] >= 0xF8 { 1 } else { bytes.len() };
        let _ = self.connection.send(&bytes[..length]);
    }
}

impl Drop for MidiOut {
    /// Nothing is left sounding on the hardware: "all notes off" on each of its 16 channels.
    fn drop(&mut self) {
        (0..16).for_each(|channel| self.send(&[0xB0 | channel, 123, 0]));
    }
}

#[cfg(test)]
mod tests {
    use super::{Message, parse};

    #[test]
    fn the_clock_of_another_machine_is_heard_with_the_place_it_goes_on_from() {
        let messages: [&[u8]; 5] = [&[0xF8], &[0xFA], &[0xFB], &[0xFC], &[0xF2, 4, 1]];
        let heard = [Message::Pulse, Message::Start, Message::Continue, Message::Stop, Message::Position(132)];
        assert_eq!(messages.map(parse), heard.map(Some));
    }

    #[test]
    fn a_key_going_down_is_a_note_on_with_its_channel_key_and_velocity() {
        assert_eq!(parse(&[0x92, 60, 100]), Some(Message::NoteOn { channel: 2, key: 60, velocity: 100 }));
    }

    #[test]
    fn a_key_going_up_is_a_note_off_however_the_keyboard_says_it() {
        assert_eq!(parse(&[0x80, 60, 64]), Some(Message::NoteOff { channel: 0, key: 60 }));
        assert_eq!(parse(&[0x91, 60, 0]), Some(Message::NoteOff { channel: 1, key: 60 }), "a note on with no velocity");
    }

    #[test]
    fn a_knob_of_the_hardware_is_a_controller_with_its_channel_number_and_value() {
        assert_eq!(parse(&[0xB3, 20, 100]), Some(Message::Control { channel: 3, number: 20, value: 100 }));
    }

    #[test]
    fn what_is_not_a_note_a_controller_or_a_clock_is_passed_over() {
        assert_eq!(parse(&[0xE0, 0, 64]), None, "the pitch wheel");
        assert_eq!(parse(&[0xC0, 5]), None, "a program change");
    }
}
