//! Zip files, read only: the list of the files in one, and the bytes of a file of it. Nothing
//! is unpacked to the disk.
//!
//! A path can go through a zip file as through a folder: `packs/drums.zip/kicks/1.wav` is
//! the file `kicks/1.wav` of the zip file `packs/drums.zip`.

use std::collections::BTreeMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

/// A file in a zip file.
#[derive(Clone, Debug, PartialEq)]
pub struct Packed {
    /// Its path in the zip file, with `/` between the parts.
    pub name: String,
    /// Where its header is in the zip file, how it is packed, and how many bytes it is.
    header: u64,
    method: u16,
    packed: u64,
    size: u64,
}

fn number(bytes: &[u8], at: usize, length: usize) -> u64 {
    bytes[at..at + length].iter().rev().fold(0, |sum, byte| sum << 8 | *byte as u64)
}

/// The files of a zip file, from the list at its end. An error says what is wrong with the
/// zip file, to go after its name: "is not a zip file".
pub fn list(path: &Path) -> Result<Vec<Packed>, String> {
    let failed = |e: std::io::Error| format!("cannot be read ({e})");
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
    let (mut files, mut at) = (Vec::new(), 0);
    while at + 46 <= list.len() && list[at..at + 4] == [0x50, 0x4B, 1, 2] {
        let lengths = [28, 30, 32].map(|part| number(&list, at + part, 2) as usize);
        let Some(name) = list.get(at + 46..at + 46 + lengths[0]) else { break };
        // A name is in UTF-8 where the file says so. Voice banks are mostly packed on
        // Japanese computers, which write Shift-JIS and do not say so.
        let name = match number(&list, at + 8, 2) & 0x800 != 0 {
            true => String::from_utf8_lossy(name).into_owned(),
            false => crate::utau::text(name),
        };
        files.push(Packed {
            name: name.replace('\\', "/"),
            header: number(&list, at + 42, 4),
            method: number(&list, at + 10, 2) as u16,
            packed: number(&list, at + 20, 4),
            size: number(&list, at + 24, 4),
        });
        at += 46 + lengths.iter().sum::<usize>();
    }
    Ok(files)
}

/// The bytes of a file of a zip file. An error says what is wrong, to go after the name of
/// the file: "is packed in a way that is not read".
pub fn read(path: &Path, entry: &Packed) -> Result<Vec<u8>, String> {
    let failed = |e: std::io::Error| format!("cannot be read ({e})");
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
        _ => return Err("is packed in a way that is not read".into()),
    }
    .map_err(failed)?;
    Ok(bytes)
}

/// Where a path goes through a zip file: the zip file, and the rest of the path with `/`
/// between its parts. The rest is empty for the zip file itself. `None` for a path that is
/// all on the disk.
pub fn through(path: &Path) -> Option<(PathBuf, String)> {
    let is_zip = |above: &&Path| above.extension().is_some_and(|x| x.eq_ignore_ascii_case("zip")) && above.is_file();
    let zip = path.ancestors().find(is_zip)?;
    let inside: Vec<_> = path.strip_prefix(zip).ok()?.iter().map(|part| part.to_string_lossy()).collect();
    Some((zip.into(), inside.join("/")))
}

/// What is in a folder of a zip file: each name, and true for a folder. `inside` is the path
/// of the folder in the zip file, and is empty for the top of it.
pub fn folder(zip: &Path, inside: &str) -> Result<Vec<(String, bool)>, String> {
    let from = if inside.is_empty() { String::new() } else { format!("{inside}/") };
    let files = list(zip)?;
    let (mut found, mut there) = (BTreeMap::new(), inside.is_empty());
    for rest in files.iter().filter_map(|file| file.name.strip_prefix(&from)) {
        there = true;
        match rest.split_once('/') {
            Some((folder, _)) => found.insert(folder.to_string(), true),
            None if rest.is_empty() => None,
            // A folder can have a line of its own, and its files come after it.
            None => Some(*found.entry(rest.to_string()).or_insert(false)),
        };
    }
    there.then(|| found.into_iter().collect()).ok_or_else(|| format!("has no folder {inside}"))
}

/// The bytes of a file: one on the disk, or one in a zip file that its path goes through.
pub fn read_file(path: &Path) -> Result<Vec<u8>, String> {
    let on_disk = match std::fs::read(path) {
        Ok(bytes) => return Ok(bytes),
        Err(e) => e.to_string(),
    };
    let Some((zip, inside)) = through(path) else { return Err(on_disk) };
    let name = zip.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let files = list(&zip).map_err(|why| format!("{name} {why}"))?;
    let entry = files.iter().find(|file| file.name == inside).ok_or(format!("{name} has no file {inside}"))?;
    read(&zip, entry).map_err(|why| format!("{inside} in {name} {why}"))
}
