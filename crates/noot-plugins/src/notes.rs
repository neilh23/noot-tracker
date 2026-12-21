//! The notes of the engine as plugins take them: a key of 128, and how far from it the pitch
//! is. So a plugin is in tune in any tuning, if it can bend the pitch of a note.

use noot_module_api::{ALL_NOTES_OFF, Event, NOTE_CUT, NOTE_OFF, NOTE_ON, RawProcess};

/// A note that sounds.
#[derive(Clone, Copy)]
pub struct Voice {
    /// As the engine numbers it. It uses a number again once the note is over.
    note: u32,
    /// No other note has had this number, so one that still dies away is not taken for another.
    pub serial: i32,
    pub key: i16,
    /// How far its pitch is above that of the key, in semitones.
    pub above: f64,
    pub velocity: f32,
    /// For a plugin that takes MIDI. A bend is for a whole channel, so a note that is not at
    /// the pitch of its key has one of 15 channels, in turn. All others are on the first,
    /// as many plugins listen to no other.
    pub channel: u8,
}

impl Voice {
    /// Stands for every note there is, where a format has a way to say so.
    pub const NONE: Self = Self { note: 0, serial: -1, key: -1, above: 0.0, velocity: 0.0, channel: 0 };
}

pub struct Notes {
    sounding: Vec<Voice>,
    last: i32,
}

/// How many notes can sound at once.
const MOST: usize = 128;
const CHANNELS: i32 = 15;

impl Notes {
    pub fn new() -> Self {
        Self { sounding: Vec::with_capacity(MOST), last: 0 }
    }

    /// Takes up a note that starts. None if there are too many.
    pub fn on(&mut self, event: &Event) -> Option<Voice> {
        if self.sounding.len() == MOST {
            return None;
        }
        let pitch = 69.0 + 12.0 * (event.pitch / 440.0).log2();
        let key = pitch.round().clamp(0.0, 127.0);
        // What is left over by the rounding of the numbers is no tuning.
        let above = if (pitch - key).abs() < 1e-6 { 0.0 } else { pitch - key };
        self.last = (self.last + 1) & i32::MAX;
        let voice = Voice {
            note: event.note,
            serial: self.last,
            key: key as i16,
            above,
            velocity: event.velocity,
            channel: if above == 0.0 { 0 } else { (1 + self.last % CHANNELS) as u8 },
        };
        self.sounding.push(voice);
        Some(voice)
    }

    /// Takes out a note that is let go.
    pub fn off(&mut self, note: u32) -> Option<Voice> {
        let at = self.sounding.iter().position(|voice| voice.note == note)?;
        Some(self.sounding.swap_remove(at))
    }

    pub fn get(&self, note: u32) -> Option<Voice> {
        self.sounding.iter().find(|voice| voice.note == note).copied()
    }

    /// Takes out any one of those that sound.
    pub fn take_one(&mut self) -> Option<Voice> {
        self.sounding.pop()
    }

    pub fn forget_all(&mut self) {
        self.sounding.clear();
    }

    /// Hands a note event of the engine on as MIDI.
    pub fn as_midi(&mut self, event: &Event, send: &mut dyn FnMut([u8; 3])) {
        match event.kind {
            NOTE_ON => {
                let Some(voice) = self.on(event) else { return };
                if voice.channel != 0 {
                    // A wheel goes two semitones either way, if nobody has told it otherwise.
                    let bend = (8192.0 * (1.0 + voice.above / 2.0)).clamp(0.0, 16383.0) as u16;
                    send([0xe0 | voice.channel, bend as u8 & 0x7f, (bend >> 7) as u8]);
                }
                let velocity = (event.velocity * 127.0).round().clamp(1.0, 127.0);
                send([0x90 | voice.channel, voice.key as u8, velocity as u8]);
            }
            NOTE_OFF | NOTE_CUT => {
                let Some(voice) = self.off(event.note) else { return };
                send([0x80 | voice.channel, voice.key as u8, 0]);
            }
            ALL_NOTES_OFF => {
                self.forget_all();
                (0..16).for_each(|channel| send([0xb0 | channel, 123, 0]));
            }
            _ => {}
        }
    }
}

/// Sends a note that a plugin plays on to the modules that it is linked to.
pub fn send(raw: &RawProcess, offset: u32, kind: u32, channel: u8, key: u8, velocity: f32) -> bool {
    let Some(sent) = (unsafe { raw.sent.as_mut() }).filter(|sent| sent.count < sent.room) else { return false };
    let a = unsafe { raw.scale.as_ref() }.map_or(440.0, |scale| scale.a);
    let event = Event {
        offset: offset.min(raw.frames - 1),
        kind,
        note: (channel as u32) << 8 | key as u32,
        step: key as i32,
        pitch: a * 2f64.powf((key as f64 - 69.0) / 12.0),
        velocity,
    };
    unsafe { sent.events.add(sent.count as usize).write(event) };
    sent.count += 1;
    true
}

/// As `send`, for a plugin that sends MIDI.
pub fn send_midi(raw: &RawProcess, offset: u32, [status, key, velocity]: [u8; 3]) -> bool {
    let (kind, channel) = (status & 0xf0, status & 0x0f);
    let velocity = velocity as f32 / 127.0;
    match kind {
        0x90 if velocity > 0.0 => send(raw, offset, NOTE_ON, channel, key, velocity),
        0x80 | 0x90 => send(raw, offset, NOTE_OFF, channel, key, velocity),
        _ => true,
    }
}
