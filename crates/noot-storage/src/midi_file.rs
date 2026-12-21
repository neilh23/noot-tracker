//! Standard MIDI files (.mid): reading the notes, tempos and time signatures of one, and
//! writing them. Everything else in a file, such as pitch bends and pedals, is passed over.

/// What is kept of a MIDI file. Places and lengths are in the ticks of the file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MidiFile {
    /// How many ticks a beat has.
    pub beat: u16,
    /// Beats a minute, from a place on.
    pub tempos: Vec<(u64, f64)>,
    /// (beats in a bar, the note that gets one beat), from a place on.
    pub signatures: Vec<(u64, (u32, u32))>,
    pub tracks: Vec<MidiTrack>,
}

/// The notes of one track on one channel.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MidiTrack {
    pub name: String,
    /// From 0: the drums of General MIDI are on 9.
    pub channel: u8,
    /// In the order they start.
    pub notes: Vec<MidiNote>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct MidiNote {
    pub start: u64,
    pub key: u8,
    pub length: u64,
    pub velocity: u8,
}

const TRACK_NAME: u8 = 0x03;
const END_OF_TRACK: u8 = 0x2F;
const TEMPO: u8 = 0x51;
const SIGNATURE: u8 = 0x58;
const MICROSECONDS_A_MINUTE: f64 = 60_000_000.0;

/// The bytes of a file, read one after another.
struct Bytes<'a>(&'a [u8]);

impl<'a> Bytes<'a> {
    fn take(&mut self, count: usize) -> Result<&'a [u8], String> {
        let (taken, rest) = self.0.split_at_checked(count).ok_or("the file ends too early")?;
        self.0 = rest;
        Ok(taken)
    }

    fn byte(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }

    /// A number of so many bytes, the highest first.
    fn number(&mut self, bytes: usize) -> Result<u32, String> {
        Ok(self.take(bytes)?.iter().fold(0, |number, byte| number << 8 | *byte as u32))
    }

    /// A number in which seven bits of each byte count, and the last byte is below 128.
    fn length(&mut self) -> Result<u32, String> {
        let mut number = 0;
        for _ in 0..4 {
            let byte = self.byte()?;
            number = number << 7 | (byte & 0x7F) as u32;
            if byte < 0x80 {
                return Ok(number);
            }
        }
        Err("a length in it is too long".into())
    }
}

impl MidiFile {
    pub fn read(bytes: &[u8]) -> Result<Self, String> {
        let mut bytes = Bytes(bytes);
        if bytes.take(4).ok() != Some(b"MThd") {
            return Err("not a MIDI file".into());
        }
        let length = bytes.number(4)? as usize;
        let mut head = Bytes(bytes.take(length)?);
        let (_, _, beat) = (head.number(2)?, head.number(2)?, head.number(2)? as u16);
        if beat == 0 || beat & 0x8000 != 0 {
            return Err("its notes are timed by film frames and not by beats".into());
        }
        let mut file = Self { beat, ..Default::default() };
        while !bytes.0.is_empty() {
            let (kind, length) = (bytes.take(4)?, bytes.number(4)? as usize);
            // Some programs write a last track that says it is longer than it is.
            let chunk = bytes.take(length.min(bytes.0.len()))?;
            if kind == b"MTrk" {
                file.read_track(Bytes(chunk))?;
            }
        }
        file.tempos.sort_by_key(|(at, _)| *at);
        file.signatures.sort_by_key(|(at, _)| *at);
        Ok(file)
    }

    fn read_track(&mut self, mut bytes: Bytes) -> Result<(), String> {
        let (mut at, mut status, mut name) = (0u64, 0u8, String::new());
        let mut notes: [Vec<MidiNote>; 16] = Default::default();
        // The notes that are down: (channel, where each is among the notes of its channel).
        let mut down: Vec<(usize, usize)> = Vec::new();
        while !bytes.0.is_empty() {
            at += bytes.length()? as u64;
            if bytes.0.first().is_some_and(|byte| *byte >= 0x80) {
                status = bytes.byte()?;
            }
            let channel = (status & 0x0F) as usize;
            match status {
                0x80..=0x9F => {
                    let (key, velocity) = (bytes.byte()? & 0x7F, bytes.byte()? & 0x7F);
                    // A note is let go by a note off, or by a note on that is not struck.
                    let on = status >= 0x90 && velocity > 0;
                    let same = |(c, n): &(usize, usize)| *c == channel && notes[channel][*n].key == key;
                    if let Some(ended) = down.iter().position(same) {
                        let (_, n) = down.remove(ended);
                        notes[channel][n].length = at - notes[channel][n].start;
                    }
                    if on {
                        down.push((channel, notes[channel].len()));
                        notes[channel].push(MidiNote { start: at, key, length: 0, velocity });
                    }
                }
                0xA0..=0xBF | 0xE0..=0xEF => _ = bytes.take(2)?,
                0xC0..=0xDF => _ = bytes.take(1)?,
                0xF0 | 0xF7 => {
                    let length = bytes.length()? as usize;
                    bytes.take(length)?;
                }
                0xFF => {
                    let (kind, length) = (bytes.byte()?, bytes.length()? as usize);
                    let data = bytes.take(length)?;
                    match (kind, data) {
                        (TRACK_NAME, _) => name = String::from_utf8_lossy(data).trim().to_string(),
                        (TEMPO, [a, b, c]) if [*a, *b, *c] != [0; 3] => {
                            let beat = u32::from_be_bytes([0, *a, *b, *c]) as f64;
                            self.tempos.push((at, MICROSECONDS_A_MINUTE / beat));
                        }
                        (SIGNATURE, [beats, unit, ..]) if *beats > 0 && *unit < 6 => {
                            self.signatures.push((at, (*beats as u32, 1 << unit)));
                        }
                        (END_OF_TRACK, _) => break,
                        _ => {}
                    }
                }
                _ => return Err("there is something in it that is not MIDI".into()),
            }
        }
        // What was never let go lasts until the end of the track.
        for (channel, n) in down {
            notes[channel][n].length = at - notes[channel][n].start;
        }
        for (channel, notes) in notes.into_iter().enumerate().filter(|(_, notes)| !notes.is_empty()) {
            self.tracks.push(MidiTrack { name: name.clone(), channel: channel as u8, notes });
        }
        Ok(())
    }

    /// The file: a first track with the tempos and time signatures, and then a track for
    /// each of those that have notes.
    pub fn write(&self) -> Vec<u8> {
        let mut first: Vec<(u64, Vec<u8>)> = Vec::new();
        for (at, (beats, unit)) in &self.signatures {
            // A click on each beat, and eight 32nd notes to a quarter note, as is usual.
            first.push((*at, vec![0xFF, SIGNATURE, 4, *beats as u8, unit.ilog2() as u8, 24, 8]));
        }
        for (at, tempo) in &self.tempos {
            let [_, a, b, c] = ((MICROSECONDS_A_MINUTE / tempo).round() as u32).min(0xFF_FFFF).to_be_bytes();
            first.push((*at, vec![0xFF, TEMPO, 3, a, b, c]));
        }
        let mut out = b"MThd\0\0\0\x06\0\x01".to_vec();
        out.extend((self.tracks.len() as u16 + 1).to_be_bytes());
        out.extend(self.beat.to_be_bytes());
        write_track(&mut out, "", first);
        for track in &self.tracks {
            let mut events = Vec::new();
            for note in &track.notes {
                let velocity = note.velocity.clamp(1, 127);
                events.push((note.start, vec![0x90 | track.channel, note.key, velocity]));
                events.push((note.start + note.length, vec![0x80 | track.channel, note.key, 0]));
            }
            write_track(&mut out, &track.name, events);
        }
        out
    }
}

fn write_track(out: &mut Vec<u8>, name: &str, mut events: Vec<(u64, Vec<u8>)>) {
    // A note that ends where another starts is let go first.
    events.sort_by_key(|(at, bytes)| (*at, bytes[0] & 0xF0 == 0x90));
    let mut track = Vec::new();
    if !name.is_empty() {
        track.extend([0, 0xFF, TRACK_NAME]);
        write_length(&mut track, name.len() as u32);
        track.extend(name.as_bytes());
    }
    let mut last = 0;
    for (at, bytes) in events {
        write_length(&mut track, (at - last) as u32);
        track.extend(bytes);
        last = at;
    }
    track.extend([0, 0xFF, END_OF_TRACK, 0]);
    out.extend(b"MTrk");
    out.extend((track.len() as u32).to_be_bytes());
    out.extend(track);
}

fn write_length(out: &mut Vec<u8>, number: u32) {
    for shift in [21, 14, 7] {
        if number >> shift > 0 {
            out.push((number >> shift) as u8 | 0x80);
        }
    }
    out.push((number & 0x7F) as u8);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(start: u64, length: u64, key: u8, velocity: u8) -> MidiNote {
        MidiNote { start, key, length, velocity }
    }

    #[test]
    fn what_is_written_is_read_back() {
        let file = MidiFile {
            beat: 960,
            tempos: vec![(0, 120.0), (3840, 90.0)],
            signatures: vec![(0, (4, 4)), (7680, (7, 8))],
            tracks: vec![
                // The second note starts where the first ends, on the same key.
                MidiTrack {
                    name: "Bass".into(),
                    channel: 0,
                    notes: vec![note(0, 960, 36, 100), note(960, 1, 36, 1), note(300_000, 20_000, 48, 127)],
                },
                MidiTrack { name: "Drums".into(), channel: 9, notes: vec![note(480, 10, 38, 64)] },
            ],
        };
        let read = MidiFile::read(&file.write()).unwrap();
        // A tempo is kept as a whole number of microseconds.
        let apart = |(a, b): (&(u64, f64), &(u64, f64))| a.0 == b.0 && (a.1 - b.1).abs() < 0.001;
        assert!(read.tempos.iter().zip(&file.tempos).all(apart) && read.tempos.len() == 2);
        assert_eq!(MidiFile { tempos: file.tempos.clone(), ..read }, file);
    }

    /// A file of one track, with these bytes as its events.
    fn one_track(events: &[u8]) -> Vec<u8> {
        let mut file = b"MThd\0\0\0\x06\0\0\0\x01\0\x60MTrk".to_vec();
        file.extend((events.len() as u32).to_be_bytes());
        file.extend(events);
        file
    }

    #[test]
    fn what_other_programs_write_is_read() {
        let file = one_track(&[
            0, 0xF0, 2, 1, 0xF7, // a message of one maker
            0, 0xC0, 5, // a choice of instrument
            0, 0x90, 60, 100, 96, 60, 0, // a note on with no strength, and no byte that says so again
            0, 64, 90, 0, 0x91, 40, 80, // a second channel in the same track
            0x81, 0x00, 0xE0, 0, 64, // a pitch bend, 128 ticks later
            0, 0xFF, 0x2F, 0,
        ]);
        let read = MidiFile::read(&file).unwrap();
        assert_eq!(read.beat, 96);
        let tracks: Vec<(u8, &[MidiNote])> = read.tracks.iter().map(|t| (t.channel, &t.notes[..])).collect();
        let first = [note(0, 96, 60, 100), note(96, 128, 64, 90)];
        assert_eq!(
            tracks,
            [(0, &first[..]), (1, &[note(96, 128, 40, 80)][..])],
            "what is never let go lasts to the end"
        );
    }

    #[test]
    fn what_is_not_a_midi_file_is_refused() {
        assert_eq!(MidiFile::read(b"RIFF").unwrap_err(), "not a MIDI file");
        let mut cut_off = one_track(&[0, 0x90, 60]);
        assert_eq!(MidiFile::read(&cut_off).unwrap_err(), "the file ends too early");
        cut_off[12] = 0xE8;
        assert_eq!(MidiFile::read(&cut_off).unwrap_err(), "its notes are timed by film frames and not by beats");
    }
}
