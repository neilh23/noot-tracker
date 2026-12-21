//! Reading a voice bank made for the UTAU program: a folder, or a zip file of one, which is
//! read as it is and not unpacked.
//!
//! A bank is short recordings of one singer. Each of its folders has a list, `oto.ini`, that
//! names the pieces of the recordings: where a piece starts and ends, where its consonant
//! ends and its vowel is held, and which point of it lands on the note. A bank can have the
//! same pieces sung at several pitches, each pitch in a folder of its own, with a mark at the
//! end of each name. `prefix.map` says which of these marks belong to the usual voice. A
//! folder with a mark of its own that the map does not name is another voice, a soft one for
//! example.
//!
//! Names and text can be in UTF-8, in UTF-16 or in Shift-JIS, and are read as they are. The
//! sound of a recording stays in the bank until it is asked for.

use std::collections::BTreeMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

/// A piece of a recording, as a line of `oto.ini` has it. The times are in milliseconds.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    /// Its name as the list has it, with the mark of its folder.
    pub alias: String,
    /// The recording it is in: the path in the bank, in small letters, with `/` between
    /// the folders.
    pub file: String,
    /// Where it starts in the recording.
    pub offset: f64,
    /// How much of it, from its start, is played as it was recorded. The rest is the part
    /// that is held.
    pub fixed: f64,
    /// Where it ends: so long before the end of the recording, or, below 0, so long after
    /// its own start.
    pub cutoff: f64,
    /// The point of it that lands on the note, from its start.
    pub anchor: f64,
    /// How much of its start is faded into what comes before it.
    pub overlap: f64,
}

/// Where the parts of a piece are in its recording, in frames.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frames {
    pub start: usize,
    pub end: usize,
    pub held_from: usize,
    pub on_the_note: usize,
    pub fade: usize,
}

impl Piece {
    /// Where its parts are in a recording of this rate and length.
    pub fn frames(&self, rate: f64, length: usize) -> Frames {
        let at = |ms: f64| (ms.max(0.0) * 0.001 * rate).round() as usize;
        let start = at(self.offset).min(length);
        let end = match self.cutoff < 0.0 {
            true => start + at(-self.cutoff),
            false => length.saturating_sub(at(self.cutoff)),
        };
        let end = end.clamp(start, length);
        Frames {
            start,
            end,
            held_from: (start + at(self.fixed)).min(end),
            on_the_note: (start + at(self.anchor)).min(end),
            fade: at(self.overlap).min(end - start),
        }
    }
}

/// One thing a voice of the bank can sing: the pieces of one name, which differ in the pitch
/// they were sung at.
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    /// The name without the mark of its folder.
    pub name: String,
    pub voice: usize,
    /// Places in `Bank::pieces`.
    pub pieces: Vec<usize>,
}

/// A recording in a zip file.
#[derive(Clone, Copy, Debug)]
struct Packed {
    /// Where its header is in the file, how it is packed, and how many bytes it is.
    header: u64,
    method: u16,
    packed: u64,
    size: u64,
}

/// Where a file of a bank is: on the disk, or in the zip file.
#[derive(Clone, Debug)]
enum Kept {
    Disk(PathBuf),
    Zip(Packed),
}

/// The files of a bank by their paths in small letters, each with its path as it is written.
struct Files {
    zip: Option<PathBuf>,
    all: BTreeMap<String, (String, Kept)>,
}

pub struct Bank {
    pub name: String,
    /// The voices of the bank by name. The first is its usual one.
    pub voices: Vec<String>,
    pub pieces: Vec<Piece>,
    pub groups: Vec<Group>,
    /// For each piece, the lowest and the highest note that the map of the bank says it is
    /// sung for, where 60 is C4. `None` where the map does not say.
    pub sung_for: Vec<Option<(u8, u8)>>,
    /// The recorded breath in, if the bank has one: a place in `pieces`.
    pub breath: Option<usize>,
    /// How many lines of the lists name a recording that is not in the bank.
    pub missing: usize,
    files: Files,
}

/// What a piece that is a breath in is called.
const BREATHS: [&str; 4] = ["inhale", "breath", "息", "吸"];

/// The number of a note that a map writes as "C4" or "F#3".
fn note(written: &str) -> Option<u8> {
    let (name, octave) = written.split_at(written.find(|letter: char| letter.is_ascii_digit())?);
    let key = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"].iter().position(|key| *key == name)?;
    Some((12 * (octave.parse::<usize>().ok()? + 1) + key).min(127) as u8)
}

/// Text as it is in a bank: UTF-8, UTF-16 with its mark, or else Shift-JIS.
pub fn text(bytes: &[u8]) -> String {
    match bytes {
        [0xEF, 0xBB, 0xBF, rest @ ..] => String::from_utf8_lossy(rest).into_owned(),
        [0xFF, 0xFE, rest @ ..] => encoding_rs::UTF_16LE.decode(rest).0.into_owned(),
        [0xFE, 0xFF, rest @ ..] => encoding_rs::UTF_16BE.decode(rest).0.into_owned(),
        _ => match std::str::from_utf8(bytes) {
            Ok(text) => text.to_owned(),
            Err(_) => encoding_rs::SHIFT_JIS.decode(bytes).0.into_owned(),
        },
    }
}

fn number(bytes: &[u8], at: usize, length: usize) -> u64 {
    bytes[at..at + length].iter().rev().fold(0, |sum, byte| sum << 8 | *byte as u64)
}

/// The files of a zip file by name, from the list at its end.
fn packed(path: &Path) -> Result<BTreeMap<String, (String, Kept)>, String> {
    let failed = |e: std::io::Error| format!("could not be read ({e})");
    let mut file = std::fs::File::open(path).map_err(failed)?;
    let length = file.metadata().map_err(failed)?.len();
    // The end of the list is in the last bytes of the file, before a note of any length.
    let tail_from = length.saturating_sub(65_557);
    let mut tail = vec![0; (length - tail_from) as usize];
    file.seek(SeekFrom::Start(tail_from)).map_err(failed)?;
    file.read_exact(&mut tail).map_err(failed)?;
    let end = (0..tail.len().saturating_sub(21)).rev().find(|at| tail[*at..*at + 4] == [0x50, 0x4B, 5, 6]);
    let end = end.ok_or("is not a zip file")?;
    let (count, size, from) = (number(&tail, end + 10, 2), number(&tail, end + 12, 4), number(&tail, end + 16, 4));
    if count == 0xFFFF || from == 0xFFFF_FFFF || from + size > length {
        return Err("is a zip file of a kind that is not read (too large, or not whole)".into());
    }
    let mut list = vec![0; size as usize];
    file.seek(SeekFrom::Start(from)).map_err(failed)?;
    file.read_exact(&mut list).map_err(failed)?;
    let (mut files, mut at) = (BTreeMap::new(), 0);
    while at + 46 <= list.len() && list[at..at + 4] == [0x50, 0x4B, 1, 2] {
        let lengths = [28, 30, 32].map(|part| number(&list, at + part, 2) as usize);
        let Some(name) = list.get(at + 46..at + 46 + lengths[0]) else { break };
        // A name is in UTF-8 where the file says so. Banks are mostly packed on Japanese
        // computers, which write Shift-JIS and do not say so.
        let name = match number(&list, at + 8, 2) & 0x800 != 0 {
            true => String::from_utf8_lossy(name).into_owned(),
            false => text(name),
        };
        let entry = Packed {
            header: number(&list, at + 42, 4),
            method: number(&list, at + 10, 2) as u16,
            packed: number(&list, at + 20, 4),
            size: number(&list, at + 24, 4),
        };
        let name = name.replace('\\', "/");
        files.insert(name.to_lowercase(), (name, Kept::Zip(entry)));
        at += 46 + lengths.iter().sum::<usize>();
    }
    Ok(files)
}

/// The files of a folder and of the folders in it, by their paths from it in small letters.
fn in_folder(root: &Path, from: &Path, found: &mut BTreeMap<String, (String, Kept)>, deep: usize) {
    let Ok(entries) = std::fs::read_dir(from) else { return };
    for path in entries.flatten().map(|entry| entry.path()) {
        if path.is_dir() {
            if deep < 4 {
                in_folder(root, &path, found, deep + 1);
            }
        } else if let Ok(inside) = path.strip_prefix(root) {
            let name = inside.iter().map(|part| part.to_string_lossy()).collect::<Vec<_>>().join("/");
            found.insert(name.to_lowercase(), (name, Kept::Disk(path)));
        }
    }
}

/// The folder a path is in, with its `/`, and its name in that folder.
fn split(path: &str) -> (&str, &str) {
    path.rfind('/').map_or(("", path), |at| path.split_at(at + 1))
}

/// What all of these end with.
fn common_end(names: &[&str]) -> String {
    let Some(first) = names.first() else { return String::new() };
    let mut end: Vec<char> = first.chars().rev().collect();
    for name in &names[1..] {
        let same = end.iter().zip(name.chars().rev()).take_while(|(a, b)| **a == *b).count();
        end.truncate(same);
    }
    end.into_iter().rev().collect()
}

impl Files {
    fn read(&self, name: &str) -> Result<Vec<u8>, String> {
        let failed = |e: std::io::Error| format!("{name} could not be read ({e})");
        match (self.all.get(name).map(|(_, kept)| kept), &self.zip) {
            (None, _) | (Some(Kept::Zip(_)), None) => Err(format!("{name} is not there")),
            (Some(Kept::Disk(path)), _) => std::fs::read(path).map_err(failed),
            (Some(Kept::Zip(entry)), Some(path)) => {
                let mut file = std::fs::File::open(path).map_err(failed)?;
                let mut header = [0; 30];
                file.seek(SeekFrom::Start(entry.header)).map_err(failed)?;
                file.read_exact(&mut header).map_err(failed)?;
                let skip = number(&header, 26, 2) + number(&header, 28, 2);
                file.seek(SeekFrom::Current(skip as i64)).map_err(failed)?;
                let mut bytes = Vec::with_capacity(entry.size as usize);
                let packed = file.take(entry.packed);
                match entry.method {
                    0 => packed.take(entry.size).read_to_end(&mut bytes),
                    8 => flate2::read::DeflateDecoder::new(packed).take(entry.size).read_to_end(&mut bytes),
                    _ => return Err(format!("{name} is packed in a way that is not read")),
                }
                .map_err(failed)?;
                Ok(bytes)
            }
        }
    }
}

/// The lines of a list of pieces. `folder` is where the list is, with its `/`.
fn listed(list: &str, folder: &str) -> Vec<Piece> {
    let line = |line: &str| {
        let (file, rest) = line.split_once('=')?;
        let mut parts = rest.split(',');
        let alias = parts.next()?.trim();
        let mut next = || parts.next().and_then(|number| number.trim().parse::<f64>().ok()).unwrap_or(0.0);
        let file = file.trim();
        // A piece with no name has the name of its recording.
        let alias = if alias.is_empty() { file.rsplit_once('.').map_or(file, |(stem, _)| stem) } else { alias };
        Some(Piece {
            alias: alias.to_owned(),
            file: format!("{folder}{}", file.replace('\\', "/").to_lowercase()),
            offset: next(),
            fixed: next(),
            cutoff: next(),
            anchor: next(),
            overlap: next(),
        })
    };
    list.lines().filter_map(line).collect()
}

impl Bank {
    /// Reads the lists of a bank: a folder, or a zip file.
    pub fn open(path: &Path) -> Result<Bank, String> {
        let files = if path.is_dir() {
            let mut all = BTreeMap::new();
            in_folder(path, path, &mut all, 0);
            Files { zip: None, all }
        } else if path.is_file() {
            Files { zip: Some(path.to_owned()), all: packed(path)? }
        } else {
            return Err("is not there".into());
        };
        let named = |name: &str| -> Vec<&String> {
            let mut found: Vec<&String> = files.all.keys().filter(|file| split(file).1 == name).collect();
            found.sort_by_key(|file| file.matches('/').count());
            found
        };
        let lists = named("oto.ini");
        // The bank is the folder that says who sings, or else the one that all lists are in.
        let root = match named("character.txt").first() {
            Some(character) => split(character).0.to_owned(),
            None => {
                let folders: Vec<&str> = lists.iter().map(|list| split(list).0).collect();
                let shared = folders.first().map_or("", |first| {
                    let same = |at: &usize| folders.iter().all(|folder| folder.starts_with(&first[..*at]));
                    let mut ends = first.char_indices().filter(|(_, letter)| *letter == '/').map(|(at, _)| at + 1);
                    &first[..ends.rfind(same).unwrap_or(0)]
                });
                shared.to_owned()
            }
        };
        let read = |name: &str| files.read(&format!("{root}{name}")).map(|bytes| text(&bytes)).unwrap_or_default();

        // The pieces of each folder that has a list, with the name of the folder.
        let (mut pieces, mut folders, mut missing) = (Vec::new(), Vec::new(), 0);
        for list in lists.iter().filter(|list| list.starts_with(&root)) {
            let folder = split(list).0;
            let all = listed(&files.read(list).map(|bytes| text(&bytes))?, folder);
            let there: Vec<Piece> = all.iter().filter(|piece| files.all.contains_key(&piece.file)).cloned().collect();
            missing += all.len() - there.len();
            if !there.is_empty() {
                // The name of the folder as it is written, for a voice that is named after it.
                let written: Vec<&str> = files.all[*list].0.split('/').collect();
                let shown = written[root.matches('/').count()..written.len() - 1].join("/");
                folders.push((shown, pieces.len()..pieces.len() + there.len()));
                pieces.extend(there);
            }
        }
        if pieces.is_empty() {
            return Err("has no list of pieces (oto.ini) that names a recording in it".into());
        }

        let character = read("character.txt");
        let own = character
            .lines()
            .find_map(|line| line.strip_prefix("name="))
            .map(str::trim)
            .filter(|name| !name.is_empty());
        let file_name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let name = own.map_or(file_name, str::to_owned);

        // The marks that the map of the bank gives to notes: those are of its usual voice.
        let map = read("prefix.map");
        let mapped: Vec<&str> =
            map.lines().filter_map(|line| line.split('\t').nth(2)).filter(|mark| !mark.is_empty()).collect();
        // The mark of a folder is what all of its names end with, if the map has it, or if
        // most of the names are in another folder without it.
        let aliases = |folder: &std::ops::Range<usize>| -> Vec<&str> {
            pieces[folder.clone()].iter().map(|piece| piece.alias.as_str()).collect()
        };
        let end = |(_, folder): &(String, std::ops::Range<usize>)| {
            let end = common_end(&aliases(folder));
            // The names of a small folder can share more than the mark: all can end with "a".
            let named = mapped.iter().filter(|mark| end.ends_with(**mark)).max_by_key(|mark| mark.len());
            named.map_or(end.clone(), |mark| mark.to_string())
        };
        let ends: Vec<String> = folders.iter().map(end).collect();
        let bare = |n: usize, end: &str| -> Vec<&str> {
            aliases(&folders[n].1).into_iter().map(|alias| &alias[..alias.len() - end.len()]).collect()
        };
        let is_a_mark = |n: usize| {
            let end = ends[n].as_str();
            let shared = |other: usize| {
                let theirs = bare(other, &ends[other]);
                2 * bare(n, end).iter().filter(|name| theirs.contains(name)).count() >= folders[n].1.len()
            };
            !end.is_empty()
                && (mapped.contains(&end)
                    || (0..folders.len()).any(|other| other != n && ends[other] != end && shared(other)))
        };
        let marks: Vec<&str> = (0..folders.len()).map(|n| if is_a_mark(n) { ends[n].as_str() } else { "" }).collect();
        // A folder with a mark that the map does not name is a voice of its own.
        let mut voices = vec![name.clone()];
        let voice_of: Vec<usize> = (0..folders.len())
            .map(|n| {
                if marks[n].is_empty() || mapped.is_empty() || mapped.contains(&marks[n]) {
                    return 0;
                }
                voices.push(folders[n].0.clone());
                voices.len() - 1
            })
            .collect();

        let mut groups: Vec<Group> = Vec::new();
        let mut places: BTreeMap<(usize, &str), usize> = BTreeMap::new();
        for (n, (_, folder)) in folders.iter().enumerate() {
            for (piece, name) in folder.clone().zip(bare(n, marks[n])) {
                let place = *places.entry((voice_of[n], name)).or_insert_with(|| {
                    groups.push(Group { name: name.to_owned(), voice: voice_of[n], pieces: Vec::new() });
                    groups.len() - 1
                });
                groups[place].pieces.push(piece);
            }
        }
        let breath = BREATHS.iter().find_map(|name| places.get(&(0, *name))).map(|group| groups[*group].pieces[0]);
        // The notes that the map gives to each mark, and so to the pieces of its folder.
        let notes_of = |mark: &str| {
            let with = |line: &&str| line.split('\t').nth(2) == Some(mark);
            let notes: Vec<u8> = map.lines().filter(with).filter_map(|line| note(line.split('\t').next()?)).collect();
            notes.iter().min().copied().zip(notes.iter().max().copied())
        };
        let mut sung_for = vec![None; pieces.len()];
        for (n, (_, folder)) in folders.iter().enumerate() {
            sung_for[folder.clone()].fill(notes_of(marks[n]));
        }
        drop(places);
        Ok(Bank { name, voices, pieces, groups, sung_for, breath, missing, files })
    }

    /// The sound of a recording of the bank, as one channel, and how many frames it has to
    /// the second.
    pub fn sound(&self, file: &str) -> Result<(Vec<f32>, f64), String> {
        let bytes = self.files.read(file)?;
        let mut wav = hound::WavReader::new(std::io::Cursor::new(bytes))
            .map_err(|e| format!("{file} is not a wav file that can be read ({e})"))?;
        let spec = wav.spec();
        let full = (1i64 << (spec.bits_per_sample - 1)) as f32;
        let values: Vec<f32> = match spec.sample_format {
            hound::SampleFormat::Float => wav.samples::<f32>().map(|x| x.unwrap_or(0.0)).collect(),
            hound::SampleFormat::Int => wav.samples::<i32>().map(|x| x.unwrap_or(0) as f32 / full).collect(),
        };
        let channels = spec.channels.max(1) as usize;
        let mono = values.chunks(channels).map(|frame| frame.iter().sum::<f32>() / channels as f32).collect();
        Ok((mono, spec.sample_rate as f64))
    }
}
