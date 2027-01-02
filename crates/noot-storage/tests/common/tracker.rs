//! Tracker files for tests: each is written here, number by number, as its kind is built.
// Some tests use one kind only.
#![allow(dead_code)]

/// A sample to put into a tracker file.
#[derive(Clone, Default)]
pub struct Given {
    pub name: &'static str,
    /// The numbers of each channel, as 16 bits. A file of 8 bits keeps the high byte.
    pub channels: Vec<Vec<i16>>,
    pub wide: bool,
    /// The start and the end of its loop, in frames.
    pub round: Option<(u32, u32)>,
    pub back_and_forth: bool,
    /// Frames a second for middle C, where the kind of file keeps that.
    pub rate: u32,
}

impl Given {
    pub fn new(name: &'static str, sound: &[i16]) -> Self {
        Self { name, channels: vec![sound.to_vec()], rate: 8363, ..Self::default() }
    }

    fn frames(&self) -> usize {
        self.channels[0].len()
    }

    /// The numbers as bytes: every channel whole, one after another, the low byte first.
    /// `sign` is 0 for numbers with a sign, and 0x8000 for numbers without. With `delta`,
    /// each number is the change from the one before in its channel.
    fn bytes(&self, sign: u16, delta: bool) -> Vec<u8> {
        let mut bytes = Vec::new();
        for channel in &self.channels {
            let mut before = 0u16;
            for number in channel {
                let number = *number as u16 ^ sign;
                let written = if delta { number.wrapping_sub(before) } else { number };
                before = number;
                match self.wide {
                    true => bytes.extend(written.to_le_bytes()),
                    false => bytes.push((written >> 8) as u8),
                }
            }
        }
        bytes
    }
}

fn text(name: &str, length: usize) -> Vec<u8> {
    let mut bytes = name.as_bytes().to_vec();
    bytes.resize(length, 0);
    bytes
}

fn put(bytes: &mut [u8], at: usize, number: u32, length: usize) {
    bytes[at..at + length].copy_from_slice(&number.to_le_bytes()[..length]);
}

/// A .mod file with 4 channels and one pattern. `fine` is the fine tune of the first sample.
pub fn mod_file(title: &str, samples: &[Given], fine: u8) -> Vec<u8> {
    let mut file = text(title, 20);
    for n in 0..31 {
        let mut header = text(samples.get(n).map_or("", |s| s.name), 30);
        if let Some(sample) = samples.get(n) {
            let (start, end) = sample.round.unwrap_or((0, 2));
            let words = |frames: u32| ((frames / 2) as u16).to_be_bytes();
            header[22..24].copy_from_slice(&words(sample.frames() as u32));
            header[24] = if n == 0 { fine } else { 0 };
            header[25] = 64;
            header[26..28].copy_from_slice(&words(start));
            header[28..30].copy_from_slice(&words(end - start));
        }
        file.extend(header);
    }
    // One order, which plays pattern 0. The orders after it are empty.
    file.extend([1, 127]);
    file.extend([0; 128]);
    file.extend(b"M.K.");
    file.extend([0; 4 * 256]);
    samples.iter().for_each(|sample| file.extend(sample.bytes(0, false)));
    file
}

/// An .s3m file with no pattern. Its numbers have no sign, as Scream Tracker writes them.
pub fn s3m_file(title: &str, samples: &[Given]) -> Vec<u8> {
    let mut file = text(title, 28);
    file.extend([0x1A, 16, 0, 0]);
    // One order, the instruments, no pattern. Then flags, the version, and 2: no sign.
    for number in [1, samples.len() as u16, 0, 0, 0x1320, 2] {
        file.extend(number.to_le_bytes());
    }
    file.extend(b"SCRM");
    file.resize(96, 0);
    file.push(255);
    // Where each instrument is, in steps of 16 bytes. The headers come first, 80 bytes each.
    let headers = (file.len() + 2 * samples.len()).next_multiple_of(16);
    (0..samples.len()).for_each(|n| file.extend((((headers + 80 * n) / 16) as u16).to_le_bytes()));
    file.resize(headers + 80 * samples.len(), 0);
    for (n, sample) in samples.iter().enumerate() {
        let (at, sound) = (headers + 80 * n, file.len().next_multiple_of(16));
        file.resize(sound, 0);
        file.extend(sample.bytes(0x8000, false));
        file[at] = 1;
        file[at + 13] = ((sound / 16) >> 16) as u8;
        put(&mut file, at + 14, (sound / 16) as u32 & 0xFFFF, 2);
        put(&mut file, at + 16, sample.frames() as u32, 4);
        let (start, end) = sample.round.unwrap_or((0, 0));
        put(&mut file, at + 20, start, 4);
        put(&mut file, at + 24, end, 4);
        file[at + 28] = 64;
        let flags = sample.round.is_some() as u8 | ((sample.channels.len() == 2) as u8 * 2) | (sample.wide as u8 * 4);
        file[at + 31] = flags;
        put(&mut file, at + 32, sample.rate, 4);
        file[at + 48..at + 76].copy_from_slice(&text(sample.name, 28));
        file[at + 76..at + 80].copy_from_slice(b"SCRS");
    }
    file
}

/// An .xm file with one empty pattern. Each instrument has the samples that are given for
/// it. `tuning` is the fine tune and the semitones of every sample.
pub fn xm_file(title: &str, instruments: &[(&str, &[Given])], tuning: (i8, i8)) -> Vec<u8> {
    let mut file = b"Extended Module: ".to_vec();
    file.extend(text(title, 20));
    file.push(0x1A);
    file.extend(text("a test", 20));
    file.extend([4, 1]);
    // The header is 276 bytes from here: the counts, and 256 orders.
    file.extend(276u32.to_le_bytes());
    for number in [1, 0, 4, 1, instruments.len() as u16, 1, 6, 125] {
        file.extend(number.to_le_bytes());
    }
    file.resize(60 + 276, 0);
    // One pattern of one row, which is not packed: a header of 9 bytes and 4 empty notes.
    file.extend(9u32.to_le_bytes());
    file.extend([0, 1, 0, 4, 0]);
    file.extend([0x80; 4]);
    for (name, samples) in instruments {
        // An instrument with no sample has a short header.
        let length: u32 = if samples.is_empty() { 29 } else { 263 };
        let mut header = length.to_le_bytes().to_vec();
        header.extend(text(name, 22));
        header.push(0);
        header.extend((samples.len() as u16).to_le_bytes());
        if !samples.is_empty() {
            header.extend(40u32.to_le_bytes());
        }
        header.resize(length as usize, 0);
        file.extend(header);
        for sample in *samples {
            let size = if sample.wide { 2 } else { 1 } * sample.channels.len() as u32;
            let (start, end) = sample.round.unwrap_or((0, 0));
            let mut header = Vec::new();
            for number in [sample.frames() as u32 * size, start * size, (end - start) * size] {
                header.extend(number.to_le_bytes());
            }
            let kind = match (sample.round.is_some(), sample.back_and_forth) {
                (false, _) => 0,
                (true, false) => 1,
                (true, true) => 2,
            };
            let kind = kind | (sample.wide as u8 * 0x10) | ((sample.channels.len() == 2) as u8 * 0x20);
            header.extend([64, tuning.0 as u8, kind, 128, tuning.1 as u8, 0]);
            header.extend(text(sample.name, 22));
            file.extend(header);
        }
        samples.iter().for_each(|sample| file.extend(sample.bytes(0, true)));
    }
    file
}

/// What an .it file says of a sample that the others do not.
#[derive(Clone, Default)]
pub struct ItSample {
    pub sample: Given,
    /// The loop for while the key is down, and whether it goes back and forth.
    pub sustain: Option<(u32, u32, bool)>,
    /// The sound as it is packed, in place of the numbers as they are.
    pub packed: Option<Vec<u8>>,
    /// Packed as Impulse Tracker 2.15 packs.
    pub double: bool,
}

/// An .it file with no pattern. With `mptm`, it starts as a file of OpenMPT does.
pub fn it_file(title: &str, samples: &[ItSample], mptm: bool) -> Vec<u8> {
    let mut file = if mptm { b"tpm.".to_vec() } else { b"IMPM".to_vec() };
    file.extend(text(title, 26));
    file.extend([0; 2]);
    // One order, no instrument, the samples, no pattern.
    for number in [1, 0, samples.len() as u16, 0, 0x0214, 0x0200] {
        file.extend(number.to_le_bytes());
    }
    file.resize(192, 0);
    file.push(255);
    let headers = file.len() + 4 * samples.len();
    (0..samples.len()).for_each(|n| file.extend(((headers + 80 * n) as u32).to_le_bytes()));
    file.resize(headers + 80 * samples.len(), 0);
    for (n, given) in samples.iter().enumerate() {
        let (at, sound, sample) = (headers + 80 * n, file.len(), &given.sample);
        file.extend(given.packed.clone().unwrap_or_else(|| sample.bytes(0, false)));
        file[at..at + 4].copy_from_slice(b"IMPS");
        let back = (sample.back_and_forth as u8 * 0x40) | (given.sustain.is_some_and(|sustain| sustain.2) as u8 * 0x80);
        let loops = (sample.round.is_some() as u8 * 0x10) | (given.sustain.is_some() as u8 * 0x20) | back;
        let stereo = (sample.channels.len() == 2) as u8 * 4;
        let kind = (sample.wide as u8 * 2) | stereo | (given.packed.is_some() as u8 * 8);
        (file[at + 17], file[at + 18], file[at + 19]) = (64, 1 | kind | loops, 64);
        file[at + 20..at + 46].copy_from_slice(&text(sample.name, 26));
        // The numbers have a sign. 4 more says that packed numbers are changes of changes.
        file[at + 46] = 1 | (given.double as u8 * 4);
        put(&mut file, at + 48, sample.frames() as u32, 4);
        let (start, end) = sample.round.unwrap_or((0, 0));
        put(&mut file, at + 52, start, 4);
        put(&mut file, at + 56, end, 4);
        put(&mut file, at + 60, sample.rate, 4);
        let (start, end, _) = given.sustain.unwrap_or((0, 0, false));
        put(&mut file, at + 64, start, 4);
        put(&mut file, at + 68, end, 4);
        put(&mut file, at + 72, sound as u32, 4);
    }
    file
}

/// Bits for a packed sample, the low bit of each byte first.
#[derive(Default)]
pub struct Bits {
    bytes: Vec<u8>,
    count: usize,
}

impl Bits {
    /// Adds the low `width` bits of a number.
    pub fn put(&mut self, number: i32, width: u32) {
        for bit in 0..width {
            if self.count.is_multiple_of(8) {
                self.bytes.push(0);
            }
            *self.bytes.last_mut().unwrap() |= (((number >> bit) & 1) as u8) << (self.count % 8);
            self.count += 1;
        }
    }

    /// The bits as a block of a packed sample: its length, and then the bytes.
    pub fn block(self) -> Vec<u8> {
        [&(self.bytes.len() as u16).to_le_bytes()[..], &self.bytes].concat()
    }
}
