//! The song files of other trackers (.mod, .s3m, .xm, .it, .mptm), read for their samples.
//!
//! A reader walks the headers of the whole song: the title, the counts, and where the
//! instruments, the samples and the patterns are. Today it keeps the title and the samples.
//! A loader of songs will read the orders, the patterns and the instruments from the places
//! that a reader already finds on its way.
//!
//! A path can go through a tracker file as through a folder: `songs/tune.xm/03 bass` is
//! sample 3 of the tracker file `songs/tune.xm`.

use noot_core::Sample;
use std::path::{Path, PathBuf};

mod it;
mod mod_file;
mod s3m;
mod xm;

/// The endings of the tracker files that are read.
pub const ENDINGS: [&str; 5] = ["mod", "s3m", "xm", "it", "mptm"];

/// How fast a sample plays for middle C, in frames a second, where its file does not say.
const MIDDLE_C: f64 = 8363.0;

/// The part of a sample that goes round: from the frame `start` up to, not including, the
/// frame `end`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Loop {
    pub start: u32,
    pub end: u32,
    /// At its end the sound turns round and plays backwards to its start.
    pub back_and_forth: bool,
}

/// How the numbers of a sample are written in the file.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Packing {
    /// One number after another: with a sign or without, the high byte first or last, and
    /// each as it is or as the change from the one before.
    Plain { signed: bool, high_first: bool, delta: bool },
    /// Packed as Impulse Tracker 2.14 packs, or as 2.15 does (`double`).
    It { double: bool },
    /// Packed in a way that is not read: what is said of it.
    NotRead(&'static str),
}

/// A sample of a tracker file, as its header describes it. The sound stays in the file
/// until `sound` is asked for.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    /// Its number in the tracker, from 1.
    pub number: usize,
    pub name: String,
    pub frames: usize,
    pub channels: u32,
    pub bits: u32,
    /// Frames a second at which it sounds as middle C.
    pub rate: f64,
    pub round: Option<Loop>,
    /// Where its numbers start in the file.
    at: usize,
    packing: Packing,
}

/// What a reader found in a header, before it is checked against the file.
struct Found {
    number: usize,
    name: String,
    frames: usize,
    channels: u32,
    bits: u32,
    rate: f64,
    round: Option<Loop>,
    at: usize,
    packing: Packing,
}

/// A tracker file: its title and the samples in it that have a sound.
#[derive(Clone, Debug, PartialEq)]
pub struct Tracker {
    pub title: String,
    pub samples: Vec<Entry>,
}

/// The bytes of a file. A number that is asked for past the end is 0: a file that was cut
/// short has fewer samples, and is still read.
#[derive(Clone, Copy)]
struct Bytes<'a>(&'a [u8]);

impl Bytes<'_> {
    fn u8(&self, at: usize) -> usize {
        self.0.get(at).copied().unwrap_or(0) as usize
    }

    /// A number of two bytes, the low byte first.
    fn u16(&self, at: usize) -> usize {
        self.u8(at) | self.u8(at + 1) << 8
    }

    /// A number of four bytes, the low byte first.
    fn u32(&self, at: usize) -> usize {
        self.u16(at) | self.u16(at + 2) << 16
    }

    fn has(&self, at: usize, mark: &[u8]) -> bool {
        self.0.get(at..at + mark.len()) == Some(mark)
    }

    /// Text of a fixed length, up to its first 0. What is not a plain letter, number or sign
    /// becomes a space: a name is part of a path.
    fn text(&self, at: usize, length: usize) -> String {
        let bytes = self.0.get(at..(at + length).min(self.0.len())).unwrap_or(&[]);
        let plain =
            |byte: &u8| if (b' '..=b'~').contains(byte) && !b"/\\".contains(byte) { *byte as char } else { ' ' };
        bytes.iter().take_while(|byte| **byte != 0).map(plain).collect::<String>().trim().to_string()
    }
}

impl Tracker {
    /// Reads the headers of a tracker file. An error says what is wrong with the file, to go
    /// after its name: "is not a tracker file that is read".
    pub fn read(bytes: &[u8]) -> Result<Self, String> {
        let file = Bytes(bytes);
        let (title, found) = if file.has(0, b"Extended Module: ") {
            xm::read(file)
        } else if file.has(0, b"IMPM") || file.has(0, b"tpm.") {
            it::read(file)
        } else if file.has(44, b"SCRM") {
            s3m::read(file)
        } else {
            mod_file::read(file).ok_or("is not a tracker file that is read")?
        };
        Ok(Self { title, samples: found.into_iter().filter_map(|found| entry(found, bytes.len())).collect() })
    }

    /// The sample that a name of `Entry::file_name` stands for.
    pub fn named(&self, name: &str) -> Option<&Entry> {
        let number: usize = name.split(' ').next()?.parse().ok()?;
        self.samples.iter().find(|entry| entry.number == number)
    }
}

/// A sample as it is listed, if it has a sound in the file. A sample that the file holds only
/// a part of is as long as that part. A loop that does not fit the sample is no loop.
fn entry(found: Found, length: usize) -> Option<Entry> {
    let Found { number, name, frames, channels, bits, rate, round, at, packing } = found;
    let left = length.saturating_sub(at);
    let most = match packing {
        Packing::Plain { .. } => left / (bits as usize / 8 * channels as usize),
        // A packed number takes a bit at least.
        Packing::It { .. } => left * 8 / channels as usize,
        Packing::NotRead(_) => frames,
    };
    let frames = frames.min(most);
    let round = round.filter(|round| round.start < round.end && round.end as usize <= frames);
    let rate = if rate >= 1.0 { rate } else { MIDDLE_C };
    (frames > 0).then_some(Entry { number, name, frames, channels, bits, rate, round, at, packing })
}

impl Entry {
    /// What the sample is called as a file of its tracker file: "03 bass".
    pub fn file_name(&self) -> String {
        let name = if self.name.is_empty() { "(no name)" } else { &self.name };
        format!("{:02} {name}", self.number)
    }

    /// The sound of the sample, out of the bytes of its tracker file.
    pub fn sound(&self, bytes: &[u8]) -> Result<Sample, String> {
        let from = bytes.get(self.at..).unwrap_or(&[]);
        let (frames, channels, wide) = (self.frames, self.channels as usize, self.bits == 16);
        let data = match self.packing {
            Packing::NotRead(why) => return Err(why.into()),
            Packing::Plain { signed, high_first, delta } => {
                let size = if wide { 2 } else { 1 };
                let number = |at: usize| match (wide, high_first) {
                    (false, _) => (from[at] as u16) << 8,
                    (true, false) => u16::from_le_bytes([from[at], from[at + 1]]),
                    (true, true) => u16::from_be_bytes([from[at], from[at + 1]]),
                };
                // Each channel is written whole, one after another, and counts its changes
                // from 0.
                let channel = |channel: usize| {
                    let mut sum = 0u16;
                    (0..frames).map(move |frame| {
                        let read = number((channel * frames + frame) * size);
                        let value = if signed { read } else { read ^ 0x8000 };
                        // The changes of numbers of 8 bits are summed in 8 bits.
                        sum = if delta { sum.wrapping_add(value) } else { value };
                        sum as i16 as f32 / 32768.0
                    })
                };
                (0..channels).flat_map(channel).collect()
            }
            Packing::It { double } => it::unpacked(from, frames, channels, wide, double),
        };
        Ok(Sample { channels: self.channels, rate: self.rate, bits: self.bits, data, state: Vec::new() })
    }
}

/// True for the name of a tracker file, by its ending.
pub fn is_tracker_file(path: &Path) -> bool {
    let ending = path.extension().map(|ending| ending.to_string_lossy().to_lowercase()).unwrap_or_default();
    ENDINGS.contains(&ending.as_str())
}

/// True for a tracker file that is there: on the disk, or in a zip file.
pub fn is_there(path: &Path) -> bool {
    is_tracker_file(path) && (path.is_file() || crate::zip::through(path).is_some_and(|(_, inside)| !inside.is_empty()))
}

/// Where a path goes through a tracker file: the tracker file, and the name of the sample in
/// it. `None` for a path that is no sample of a tracker file.
pub fn through(path: &Path) -> Option<(PathBuf, String)> {
    let file = path.parent().filter(|above| is_there(above))?;
    Some((file.into(), path.file_name()?.to_string_lossy().into_owned()))
}

/// The samples of a tracker file, by the names they have as files of it. The tracker file
/// can be in a zip file.
pub fn folder(file: &Path) -> Result<Vec<String>, String> {
    let name = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let tracker = Tracker::read(&crate::zip::read_file(file)?).map_err(|why| format!("{name} {why}"))?;
    Ok(tracker.samples.iter().map(Entry::file_name).collect())
}

/// A sample of a tracker file, by its path through the file: its sound and its loop.
pub fn read_sample(file: &Path, sample: &str) -> Result<(Sample, Option<Loop>), String> {
    let name = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let bytes = crate::zip::read_file(file)?;
    let tracker = Tracker::read(&bytes).map_err(|why| format!("{name} {why}"))?;
    let entry = tracker.named(sample).ok_or(format!("{name} has no sample {sample}"))?;
    Ok((entry.sound(&bytes)?, entry.round))
}
