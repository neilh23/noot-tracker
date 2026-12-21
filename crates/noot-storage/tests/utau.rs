//! Reading a voice bank made for the UTAU program. The banks are made here: a few short
//! recordings, their lists, and the files that name the singer and the pitches.
// Tests are not real-time code.
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

use noot_storage::utau::{Bank, Frames, Piece, text};
use std::io::Write;
use std::path::{Path, PathBuf};

/// A wav file of one second at 44100 frames to the second, in which every frame is `value`.
fn wav(value: f32) -> Vec<u8> {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 44_100,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut bytes = std::io::Cursor::new(Vec::new());
    let mut writer = hound::WavWriter::new(&mut bytes, spec).unwrap();
    for _ in 0..44_100 {
        writer.write_sample((value * 32_768.0) as i16).unwrap();
    }
    writer.finalize().unwrap();
    bytes.into_inner()
}

fn shift_jis(text: &str) -> Vec<u8> {
    encoding_rs::SHIFT_JIS.encode(text).0.into_owned()
}

/// An empty folder for a test.
fn folder(test: &str) -> PathBuf {
    let path =
        std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("noot-utau-{}-{test}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).unwrap();
    path
}

/// Writes files into a folder, each by its path in it.
fn write(folder: &Path, files: &[(&str, Vec<u8>)]) {
    for (name, bytes) in files {
        let path = folder.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }
}

/// A zip file of some files. Every second file is packed and the others are stored as they
/// are. The names are the bytes that are given, and the file does not say how they are written.
fn zip(files: &[(Vec<u8>, Vec<u8>)]) -> Vec<u8> {
    let (mut out, mut list) = (Vec::new(), Vec::new());
    for (n, (name, bytes)) in files.iter().enumerate() {
        let (method, packed) = match n % 2 {
            0 => (0u16, bytes.clone()),
            _ => {
                let mut packer = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
                packer.write_all(bytes).unwrap();
                (8, packer.finish().unwrap())
            }
        };
        let header = out.len() as u32;
        // What the header of a file and its line in the list at the end share.
        let about = |to: &mut Vec<u8>| {
            to.extend(20u16.to_le_bytes());
            to.extend(0u16.to_le_bytes());
            to.extend(method.to_le_bytes());
            to.extend([0; 8]);
            to.extend((packed.len() as u32).to_le_bytes());
            to.extend((bytes.len() as u32).to_le_bytes());
            to.extend((name.len() as u16).to_le_bytes());
            to.extend(0u16.to_le_bytes());
        };
        out.extend([0x50, 0x4B, 3, 4]);
        about(&mut out);
        out.extend(name);
        out.extend(&packed);
        list.extend([0x50, 0x4B, 1, 2]);
        list.extend(20u16.to_le_bytes());
        about(&mut list);
        list.extend([0; 10]);
        list.extend(header.to_le_bytes());
        list.extend(name);
    }
    let (count, from) = (files.len() as u16, out.len() as u32);
    out.extend(&list);
    out.extend([0x50, 0x4B, 5, 6, 0, 0, 0, 0]);
    out.extend(count.to_le_bytes());
    out.extend(count.to_le_bytes());
    out.extend((list.len() as u32).to_le_bytes());
    out.extend(from.to_le_bytes());
    out.extend(0u16.to_le_bytes());
    out
}

/// The names of the things a voice of a bank can sing.
fn names(bank: &Bank, voice: usize) -> Vec<&str> {
    bank.groups.iter().filter(|group| group.voice == voice).map(|group| group.name.as_str()).collect()
}

#[test]
fn a_folder_is_read_with_the_name_of_its_singer_and_the_pieces_of_its_list() {
    let bank = folder("folder");
    let list = "ka.wav=ka,100,80,-400,60,20\na.wav=- a,5,50,300,10,0\ngone.wav=sa,0,0,0,0,0\n";
    write(
        &bank,
        &[
            ("character.txt", b"name=Test Singer\nauthor=nobody\n".to_vec()),
            ("oto.ini", list.as_bytes().to_vec()),
            ("ka.wav", wav(0.25)),
            ("a.wav", wav(0.5)),
        ],
    );
    let read = Bank::open(&bank).unwrap();
    assert_eq!(read.name, "Test Singer");
    assert_eq!(read.voices, ["Test Singer"]);
    assert_eq!(names(&read, 0), ["ka", "- a"]);
    let ka = Piece {
        alias: "ka".into(),
        file: "ka.wav".into(),
        offset: 100.0,
        fixed: 80.0,
        cutoff: -400.0,
        anchor: 60.0,
        overlap: 20.0,
    };
    assert_eq!(read.pieces[0], ka);
    assert_eq!(read.missing, 1, "a line that names a recording that is not there is left out and counted");
    assert_eq!(read.breath, None);
    let (sound, rate) = read.sound("a.wav").unwrap();
    assert_eq!((sound.len(), rate), (44_100, 44_100.0));
    assert!(sound.iter().all(|frame| (frame - 0.5).abs() < 0.001));
    std::fs::remove_dir_all(bank).unwrap();
}

#[test]
fn the_times_of_a_piece_are_places_in_its_recording() {
    let piece = |cutoff: f64| Piece {
        alias: "ka".into(),
        file: "ka.wav".into(),
        offset: 100.0,
        fixed: 80.0,
        cutoff,
        anchor: 60.0,
        overlap: 20.0,
    };
    // Below 0, the end is so long after the start. If not, it is so long before the end.
    let after_the_start = piece(-400.0).frames(44_100.0, 44_100);
    assert_eq!(after_the_start, Frames { start: 4410, end: 22_050, held_from: 7938, on_the_note: 7056, fade: 882 });
    assert_eq!(piece(300.0).frames(44_100.0, 44_100).end, 30_870);
    // A piece that would go on after the end of its recording ends with it.
    assert_eq!(piece(-5000.0).frames(44_100.0, 44_100).end, 44_100);
}

#[test]
fn a_zip_file_is_read_as_it_is_and_its_japanese_names_are_read() {
    // Packed on a Japanese computer: the names and the list are in Shift-JIS, and nothing
    // says so. The bank is in a folder of the zip file, and its list is in a folder in that.
    let files = [
        (shift_jis("歌手/character.txt"), shift_jis("name=歌う人\n")),
        (shift_jis("歌手/声/oto.ini"), shift_jis("か.wav=か,10,20,30,5,2\nあ.wav=- あ,0,0,0,0,0\n")),
        (shift_jis("歌手/声/か.wav"), wav(0.25)),
        (shift_jis("歌手/声/あ.wav"), wav(-0.5)),
    ];
    let folder = folder("zip");
    let path = folder.join("bank.zip");
    std::fs::write(&path, zip(&files)).unwrap();
    let bank = Bank::open(&path).unwrap();
    assert_eq!(bank.name, "歌う人");
    assert_eq!(names(&bank, 0), ["か", "- あ"]);
    assert_eq!(bank.missing, 0);
    // One of the recordings was packed and the other was stored.
    for (piece, value) in [(0, 0.25), (1, -0.5)] {
        let (sound, rate) = bank.sound(&bank.pieces[piece].file).unwrap();
        assert_eq!((sound.len(), rate), (44_100, 44_100.0));
        assert!(sound.iter().all(|frame| (frame - value).abs() < 0.001), "piece {piece}");
    }
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_bank_with_no_file_that_names_its_singer_has_the_name_of_its_folder_or_file() {
    let folder = folder("unnamed");
    let path = folder.join("Some Singer.zip");
    let files = [(b"oto.ini".to_vec(), b"a.wav=a,0,0,0,0,0\n".to_vec()), (b"a.wav".to_vec(), wav(0.1))];
    std::fs::write(&path, zip(&files)).unwrap();
    assert_eq!(Bank::open(&path).unwrap().name, "Some Singer");
    std::fs::remove_dir_all(folder).unwrap();
}

/// A bank that was sung at two pitches, each in a folder of its own with a mark at the end of
/// its names, and once more softly. Its map gives the notes up to E4 to the low recordings.
/// The soft voice has one more thing to sing.
fn at_two_pitches(test: &str) -> PathBuf {
    let bank = folder(test);
    let map = "C4\t\tLow\nE4\t\tLow\nF4\t\tHigh\nC6\t\tHigh\n";
    write(&bank, &[("character.txt", b"name=Two\n".to_vec()), ("prefix.map", map.as_bytes().to_vec())]);
    for (folder, names) in [("Low", vec!["ka", "sa"]), ("High", vec!["ka", "sa"]), ("Soft", vec!["ka", "sa", "shi"])] {
        let line = |name: &&str| format!("{name}.wav={name}{folder},0,0,0,0,0\n");
        write(&bank.join(folder), &[("oto.ini", names.iter().map(line).collect::<String>().into_bytes())]);
        for name in names {
            write(&bank.join(folder), &[(&format!("{name}.wav"), wav(0.1))]);
        }
    }
    bank
}

#[test]
fn recordings_at_several_pitches_are_one_thing_to_sing_and_the_map_says_which_is_for_which_notes() {
    let folder = at_two_pitches("pitches");
    let bank = Bank::open(&folder).unwrap();
    // All names of the folder "Low" end with "aLow". Its mark is what the map names: "Low".
    assert_eq!(names(&bank, 0), ["ka", "sa"], "the mark of a folder is no part of a name");
    let ka = &bank.groups.iter().find(|group| group.name == "ka" && group.voice == 0).unwrap().pieces;
    let of = |piece: usize| (bank.pieces[piece].file.as_str(), bank.sung_for[piece]);
    let mut recordings: Vec<_> = ka.iter().map(|piece| of(*piece)).collect();
    recordings.sort();
    // C4 is note 60, E4 is 64, F4 is 65 and C6 is 84.
    assert_eq!(recordings, [("high/ka.wav", Some((65, 84))), ("low/ka.wav", Some((60, 64)))]);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_folder_with_a_mark_that_the_map_does_not_name_is_a_voice_of_its_own() {
    let folder = at_two_pitches("voices");
    let bank = Bank::open(&folder).unwrap();
    assert_eq!(bank.voices, ["Two", "Soft"]);
    assert_eq!(names(&bank, 1), ["ka", "sa", "shi"]);
    let soft = &bank.groups.iter().find(|group| group.voice == 1).unwrap().pieces;
    assert_eq!(soft.len(), 1);
    assert_eq!((bank.pieces[soft[0]].file.as_str(), bank.sung_for[soft[0]]), ("soft/ka.wav", None));
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_recorded_breath_in_is_found_by_its_name() {
    let bank = folder("breath");
    let list = "a.wav=a,0,0,0,0,0\nbr.wav=br,0,0,0,0,0\nin.wav=inhale,0,0,0,0,0\n";
    let files =
        [("oto.ini", list.as_bytes().to_vec()), ("a.wav", wav(0.1)), ("br.wav", wav(0.1)), ("in.wav", wav(0.1))];
    write(&bank, &files);
    let read = Bank::open(&bank).unwrap();
    // "br" is the start of an English word in some banks, so it is not taken for a breath.
    assert_eq!(read.breath.map(|piece| read.pieces[piece].alias.as_str()), Some("inhale"));
    std::fs::remove_dir_all(bank).unwrap();
}

#[test]
fn what_is_no_bank_says_why() {
    let folder = folder("not");
    let error = |path: &Path| Bank::open(path).err().unwrap();
    assert_eq!(error(&folder.join("nothing")), "is not there");
    assert_eq!(error(&folder), "has no list of pieces (oto.ini) that names a recording in it");
    std::fs::write(folder.join("words.zip"), vec![b'x'; 100]).unwrap();
    assert_eq!(error(&folder.join("words.zip")), "is not a zip file");
    std::fs::write(folder.join("empty.zip"), zip(&[(b"readme.txt".to_vec(), b"hello".to_vec())])).unwrap();
    assert_eq!(error(&folder.join("empty.zip")), "has no list of pieces (oto.ini) that names a recording in it");
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn text_is_read_in_the_ways_banks_write_it() {
    assert_eq!(text("か=ka".as_bytes()), "か=ka");
    assert_eq!(text(&[&[0xEF, 0xBB, 0xBF], "か".as_bytes()].concat()), "か", "UTF-8 with its mark");
    let utf_16: Vec<u8> = "か".encode_utf16().flat_map(u16::to_le_bytes).collect();
    assert_eq!(text(&[&[0xFF, 0xFE], utf_16.as_slice()].concat()), "か", "UTF-16 with its mark");
    assert_eq!(text(&shift_jis("か=ka")), "か=ka", "and anything else is Shift-JIS");
}
