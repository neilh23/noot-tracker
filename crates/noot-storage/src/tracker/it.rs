//! Impulse Tracker files (.it), and the files of OpenMPT that are built like them (.mptm).

use super::{Bytes, Found, Loop, Packing};

/// What the flags of a sample say.
const HAS_SOUND: usize = 0x01;
const WIDE: usize = 0x02;
const STEREO: usize = 0x04;
const PACKED: usize = 0x08;
const LOOP: usize = 0x10;
const SUSTAIN_LOOP: usize = 0x20;
const LOOP_BACK_AND_FORTH: usize = 0x40;
const SUSTAIN_BACK_AND_FORTH: usize = 0x80;

/// The header of the song: the title, then the counts of orders, instruments, samples and
/// patterns. After it come the orders, and then where each instrument, sample and pattern is.
pub(super) fn read(file: Bytes) -> (String, Vec<Found>) {
    let (orders, instruments, samples) = (file.u16(32), file.u16(34), file.u16(36));
    let places = 192 + orders + 4 * instruments;
    let headers = (0..samples).map(|n| (n + 1, file.u32(places + 4 * n)));
    (file.text(4, 26), headers.filter_map(|(number, at)| sample(file, number, at)).collect())
}

/// The header of one sample, at `at`.
fn sample(file: Bytes, number: usize, at: usize) -> Option<Found> {
    let (flags, convert) = (file.u8(at + 18), file.u8(at + 46));
    // OpenMPT writes 0x40 for an instrument of a sound chip, which has no recording.
    if !file.has(at, b"IMPS") || flags & HAS_SOUND == 0 || (convert != 0xFF && convert & 0x40 != 0) {
        return None;
    }
    let part = |on: usize, back: usize, from: usize| {
        (flags & on != 0).then(|| Loop {
            start: file.u32(at + from) as u32,
            end: file.u32(at + from + 4) as u32,
            back_and_forth: flags & back != 0,
        })
    };
    // The loop for while the key is down comes before the loop for after.
    let sustain = part(SUSTAIN_LOOP, SUSTAIN_BACK_AND_FORTH, 64).filter(|round| round.start < round.end);
    let packing = match convert {
        0xFF => Packing::NotRead("is packed as ADPCM, which is not read"),
        _ if convert & 0x80 != 0 => Packing::NotRead("is kept in a file of its own, and not in the tracker file"),
        _ if flags & PACKED != 0 => Packing::It { double: convert & 4 != 0 },
        _ => Packing::Plain { signed: convert & 1 != 0, high_first: convert & 2 != 0, delta: convert & 4 != 0 },
    };
    Some(Found {
        number,
        name: file.text(at + 20, 26),
        frames: file.u32(at + 48),
        channels: if flags & STEREO != 0 { 2 } else { 1 },
        bits: if flags & WIDE != 0 { 16 } else { 8 },
        rate: file.u32(at + 60) as f64,
        round: sustain.or(part(LOOP, LOOP_BACK_AND_FORTH, 52)),
        at: file.u32(at + 72),
        packing,
    })
}

/// Bits of a block, the low bit of each byte first. Past the end, every bit is 0.
struct Bits<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Bits<'_> {
    fn take(&mut self, count: u32) -> u32 {
        let mut value = 0;
        for bit in 0..count {
            let byte = self.bytes.get(self.at / 8).copied().unwrap_or(0) as u32;
            value |= (byte >> (self.at % 8) & 1) << bit;
            self.at += 1;
        }
        value
    }
}

/// The numbers of a packed sample: `frames` for each channel, one channel after another.
///
/// A channel is packed in blocks of 0x8000 bytes of sound. A block starts with its length in
/// the file. In it, each number is the change from the number before, written in `width`
/// bits. Some values of those bits do not stand for a change: they say that the width
/// changes. With `double` (Impulse Tracker 2.15), a number is the change of the change.
pub(super) fn unpacked(from: &[u8], frames: usize, channels: usize, wide: bool, double: bool) -> Vec<f32> {
    // The widest width, the bits that a new width is written in, and the size of a number.
    let (top, count, size) = if wide { (17, 4, 16) } else { (9, 3, 8) };
    let in_block = if wide { 0x4000 } else { 0x8000 };
    let mut data = Vec::with_capacity(frames * channels);
    let mut at = 0;
    for _ in 0..channels {
        let mut left = frames;
        while left > 0 {
            let length = from.get(at..at + 2).map_or(0, |bytes| u16::from_le_bytes([bytes[0], bytes[1]]) as usize);
            let block = from.get(at + 2..(at + 2 + length).min(from.len())).unwrap_or(&[]);
            at += 2 + length;
            let mut bits = Bits { bytes: block, at: 0 };
            let (mut width, mut first, mut second) = (top, 0i32, 0i32);
            let mut wanted = left.min(in_block);
            left -= wanted;
            // A block that ends early, or that is not as it must be, is silent from there.
            while wanted > 0 && bits.at < 8 * block.len() && (1..=top).contains(&width) {
                let value = bits.take(width);
                let new = if width < 7 {
                    (value == 1 << (width - 1)).then(|| bits.take(count) + 1)
                } else if width < top {
                    let border = (((1u32 << size) - 1) >> (top - width)) - size / 2;
                    (value > border && value <= border + size).then(|| value - border)
                } else {
                    (value & (1 << size) != 0).then_some((value + 1) & 0xFF)
                };
                if let Some(new) = new {
                    // The width that is in use is never named: the numbers from it up stand
                    // for the width above.
                    width = if new < width || width == top { new } else { new + 1 };
                    continue;
                }
                // The bits of the value are a number with a sign, in `width` bits.
                let shift = 32 - width.min(size);
                let change = (value << shift) as i32 >> shift;
                // The sums go round in the size of a number.
                let keep = 32 - size;
                first = ((first + change) << keep) >> keep;
                second = ((second + first) << keep) >> keep;
                let number = if double { second } else { first };
                data.push(number as f32 / (1i32 << (size - 1)) as f32);
                wanted -= 1;
            }
            data.resize(data.len() + wanted, 0.0);
        }
    }
    data
}
