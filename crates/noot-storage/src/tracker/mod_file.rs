//! ProTracker files and their kin (.mod): 31 samples, and a mark that says how many channels.

use super::{Bytes, Found, Loop, MIDDLE_C, Packing};

const SAMPLES: usize = 31;
/// Where the orders are, how many there are, and where the mark is.
const ORDERS: usize = 952;
const MOST_ORDERS: usize = 128;
const MARK: usize = 1080;
/// The bytes of a pattern for each channel: 64 rows of 4 bytes.
const PATTERN: usize = 256;

/// How many channels the mark says, and whether a pattern is written as two of 4 channels.
fn channels(mark: &[u8]) -> Option<(usize, bool)> {
    let digit = |byte: u8| byte.is_ascii_digit().then(|| (byte - b'0') as usize);
    match mark {
        b"M.K." | b"M!K!" | b"M&K!" | b"FLT4" | b"4CHN" => Some((4, false)),
        b"FLT8" => Some((8, true)),
        b"OCTA" | b"CD81" => Some((8, false)),
        [count, b'C', b'H', b'N'] | [b'T', b'D', b'Z', count] => Some((digit(*count)?, false)),
        [tens, ones, b'C', b'H' | b'N'] => Some((10 * digit(*tens)? + digit(*ones)?, false)),
        _ => None,
    }
}

/// The header of the song: the title, the 31 samples, the orders and the mark. After it come
/// the patterns, and then the sounds of the samples, one after another. `None` for a file
/// with no mark that is known.
pub(super) fn read(file: Bytes) -> Option<(String, Vec<Found>)> {
    let (channels, in_halves) = channels(file.0.get(MARK..MARK + 4)?)?;
    let sample = |n: usize| 20 + 30 * n;
    // Lengths are in words of two bytes, the high byte first.
    let words = |at: usize| 2 * (file.u8(at) << 8 | file.u8(at + 1));
    let sounds: usize = (0..SAMPLES).map(|n| words(sample(n) + 22)).sum();
    // The patterns are numbered from 0, and the highest number among the orders says how
    // many there are. Orders past the length of the song can hold anything: they count only
    // when the file is as long as they say.
    let highest = |orders: usize| (0..orders).map(|n| file.u8(ORDERS + n)).max().unwrap_or(0);
    let patterns = |highest: usize| if in_halves { highest / 2 + 1 } else { highest + 1 };
    let start = |highest: usize| MARK + 4 + patterns(highest) * channels * PATTERN;
    let (all, used) = (highest(MOST_ORDERS), highest(file.u8(950).min(MOST_ORDERS)));
    let mut at = if start(all) + sounds <= file.0.len() { start(all) } else { start(used) };

    let mut found = Vec::new();
    for n in 0..SAMPLES {
        let header = sample(n);
        let (frames, start, length) = (words(header + 22), words(header + 26), words(header + 28));
        // A fine tune from -8 to 7, in eighths of a semitone.
        let fine = ((file.u8(header + 24) as i32 & 15) ^ 8) - 8;
        found.push(Found {
            number: n + 1,
            name: file.text(header, 22),
            frames,
            channels: 1,
            bits: 8,
            rate: MIDDLE_C * 2f64.powf(fine as f64 / 96.0),
            // A loop of one word is no loop.
            round: (length > 2).then_some(Loop {
                start: start as u32,
                end: (start + length) as u32,
                back_and_forth: false,
            }),
            at,
            packing: Packing::Plain { signed: true, high_first: false, delta: false },
        });
        at += frames;
    }
    Some((file.text(0, 20), found))
}
