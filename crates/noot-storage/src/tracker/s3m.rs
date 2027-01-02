//! Scream Tracker 3 files (.s3m).

use super::{Bytes, Found, Loop, Packing};

/// The header of the song: the title, then the counts of orders, instruments and patterns.
/// After it come the orders, and then where each instrument and each pattern is, in steps
/// of 16 bytes.
pub(super) fn read(file: Bytes) -> (String, Vec<Found>) {
    let (orders, instruments) = (file.u16(32), file.u16(34));
    // 1 says that the numbers of the samples have a sign.
    let signed = file.u16(42) == 1;
    let headers = (0..instruments).map(|n| (n + 1, 16 * file.u16(96 + orders + 2 * n)));
    (file.text(0, 28), headers.filter_map(|(number, at)| sample(file, number, at, signed)).collect())
}

/// The header of one instrument, at `at`. Kind 1 is a sample. The others are empty, or are
/// sounds of a sound chip, which have no recording.
fn sample(file: Bytes, number: usize, at: usize, signed: bool) -> Option<Found> {
    if file.u8(at) != 1 {
        return None;
    }
    let flags = file.u8(at + 31);
    let round = Loop { start: file.u32(at + 20) as u32, end: file.u32(at + 24) as u32, back_and_forth: false };
    Some(Found {
        number,
        name: file.text(at + 48, 28),
        frames: file.u32(at + 16),
        channels: if flags & 2 != 0 { 2 } else { 1 },
        bits: if flags & 4 != 0 { 16 } else { 8 },
        rate: file.u32(at + 32) as f64,
        round: (flags & 1 != 0).then_some(round),
        // Where the sound is: three bytes, the highest first, in steps of 16 bytes.
        at: 16 * (file.u8(at + 13) << 16 | file.u16(at + 14)),
        packing: match file.u8(at + 30) {
            0 => Packing::Plain { signed, high_first: false, delta: false },
            _ => Packing::NotRead("is packed as ADPCM, which is not read"),
        },
    })
}
