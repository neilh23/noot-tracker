//! FastTracker 2 files (.xm).

use super::{Bytes, Found, Loop, MIDDLE_C, Packing};

/// The header of the song: the title, its own length, then the counts of orders, channels,
/// patterns and instruments, and the orders. After it come the patterns, and then the
/// instruments, each with its samples.
pub(super) fn read(file: Bytes) -> (String, Vec<Found>) {
    let (patterns, instruments) = (file.u16(70), file.u16(72));
    let mut at = 60 + file.u32(60);
    // A pattern: the length of its header, and in it the length of its rows.
    for _ in 0..patterns {
        at += file.u32(at) + file.u16(at + 7);
    }
    let mut found = Vec::new();
    for _ in 0..instruments {
        let (length, name, samples) = (file.u32(at), file.text(at + 4, 22), file.u16(at + 27));
        if length == 0 || at >= file.0.len() {
            break;
        }
        // The headers of the samples come after the header of the instrument, and the
        // sounds after all the headers.
        let header = if samples > 0 { file.u32(at + 29).max(40) } else { 0 };
        let mut sound = at + length + samples * header;
        for n in 0..samples {
            let sample = at + length + n * header;
            found.push(one(file, found.len() + 1, &name, sample, sound));
            sound += file.u32(sample);
        }
        at = sound;
    }
    (file.text(17, 20), found)
}

/// The header of one sample, at `at`. Its lengths are in bytes.
fn one(file: Bytes, number: usize, instrument: &str, at: usize, sound: usize) -> Found {
    let kind = file.u8(at + 14);
    let (wide, stereo) = (kind & 0x10 != 0, kind & 0x20 != 0);
    let frame = if wide { 2 } else { 1 } * if stereo { 2 } else { 1 };
    let (start, length) = (file.u32(at + 4) / frame, file.u32(at + 8) / frame);
    let round = Loop { start: start as u32, end: (start + length) as u32, back_and_forth: kind & 2 != 0 };
    // How far the sample is from middle C: a fine tune in 128ths of a semitone, and semitones.
    let (fine, semitones) = (file.u8(at + 13) as i8, file.u8(at + 16) as i8);
    let name = file.text(at + 18, 22);
    Found {
        number,
        // Most songs name the instrument, and not its sample.
        name: if name.is_empty() { instrument.into() } else { name },
        frames: file.u32(at) / frame,
        channels: if stereo { 2 } else { 1 },
        bits: if wide { 16 } else { 8 },
        rate: MIDDLE_C * 2f64.powf((semitones as f64 + fine as f64 / 128.0) / 12.0),
        round: (kind & 3 != 0).then_some(round),
        at: sound,
        packing: match file.u8(at + 17) {
            0xAD => Packing::NotRead("is packed as ADPCM, which is not read"),
            _ => Packing::Plain { signed: true, high_first: false, delta: true },
        },
    }
}
