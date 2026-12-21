//! MIDI out: what a MIDI out module is played, as messages for the hardware.

use noot_module_api::{ALL_NOTES_OFF, Event, NOTE_CUT, NOTE_OFF, NOTE_ON};

/// The kind of the module whose notes go out to MIDI hardware.
pub const MIDI_OUT: &str = "noot.midi_out";

/// How many notes one MIDI out module can have sounding at once.
const HELD: usize = 32;

/// How many messages can wait to be sent.
pub(crate) const WAITING: usize = 1024;

/// A message for the MIDI outputs. `at` is when to send it, in nanoseconds on the clock that
/// the blocks of sound are timed by: when the frame it belongs to is heard. 0 where the
/// blocks have no time, as in a render.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MidiMessage {
    pub at: u64,
    pub bytes: [u8; 3],
}

/// The notes that a MIDI out module has sounding on the hardware: the number of each note,
/// with the channel and the key it was sent on.
#[derive(Default)]
pub(crate) struct Sounding([Option<(u32, u8, u8)>; HELD]);

impl Sounding {
    /// Gives `send` the messages for an event that the module is played, on a channel from 0.
    pub(crate) fn play(&mut self, event: &Event, channel: u8, mut send: impl FnMut([u8; 3])) {
        if !matches!(event.kind, NOTE_ON | NOTE_OFF | NOTE_CUT | ALL_NOTES_OFF) {
            return;
        }
        // A new note takes the place of the one before it with the same number: the one
        // before it in its track.
        let ends = |held: &(u32, u8, u8)| held.0 == event.note || event.kind == ALL_NOTES_OFF;
        for held in self.0.iter_mut().filter(|held| held.as_ref().is_some_and(ends)) {
            let (_, channel, key) = held.take().unwrap();
            send([0x80 | channel, key, 0]);
        }
        let key = u8::try_from(event.step).ok().filter(|key| *key < 128);
        if let (NOTE_ON, Some(key), Some(free)) = (event.kind, key, self.0.iter_mut().find(|held| held.is_none())) {
            *free = Some((event.note, channel, key));
            send([0x90 | channel, key, (event.velocity * 127.0).round().clamp(1.0, 127.0) as u8]);
        }
    }
}
