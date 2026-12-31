//! Zip files, read as they are: the list of a zip file, a folder of it, a file of it, and a
//! path that goes through a zip file as through a folder.
// Tests are not real-time code.
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

mod common;

use common::zip_file::zip;
use noot_storage::zip::{folder, list, read, read_file, through};
use std::path::PathBuf;

/// An empty folder for a test.
fn scratch(test: &str) -> PathBuf {
    let path =
        std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("noot-zip-{}-{test}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).unwrap();
    path
}

/// A sample pack as a zip file, in a folder of its own: two kicks in a folder in a folder,
/// a snare beside that folder, and a text. Every second file is packed.
fn a_pack(test: &str) -> PathBuf {
    let files = [
        (b"Pack/Kicks/hard.wav".to_vec(), b"a hard kick".to_vec()),
        (b"Pack/Kicks/soft.wav".to_vec(), b"a soft kick, a soft kick, a soft kick".to_vec()),
        (b"Pack/snare.wav".to_vec(), b"a snare".to_vec()),
        (b"Pack/read me.txt".to_vec(), b"words words words words".to_vec()),
    ];
    let path = scratch(test).join("pack.zip");
    std::fs::write(&path, zip(&files)).unwrap();
    path
}

#[test]
fn the_files_of_a_zip_file_are_listed_and_read_whether_they_are_packed_or_not() {
    let pack = a_pack("list");
    let files = list(&pack).unwrap();
    let names: Vec<&str> = files.iter().map(|file| file.name.as_str()).collect();
    assert_eq!(names, ["Pack/Kicks/hard.wav", "Pack/Kicks/soft.wav", "Pack/snare.wav", "Pack/read me.txt"]);
    assert_eq!(read(&pack, &files[0]).unwrap(), b"a hard kick", "stored as it is");
    assert_eq!(read(&pack, &files[1]).unwrap(), b"a soft kick, a soft kick, a soft kick", "packed");
}

#[test]
fn a_folder_of_a_zip_file_has_its_folders_and_its_files() {
    let pack = a_pack("folder");
    assert_eq!(folder(&pack, "").unwrap(), [("Pack".to_string(), true)]);
    let in_pack = [("Kicks".to_string(), true), ("read me.txt".to_string(), false), ("snare.wav".to_string(), false)];
    assert_eq!(folder(&pack, "Pack").unwrap(), in_pack);
    assert_eq!(
        folder(&pack, "Pack/Kicks").unwrap(),
        [("hard.wav".to_string(), false), ("soft.wav".to_string(), false)]
    );
    assert_eq!(folder(&pack, "Pack/Hats").unwrap_err(), "has no folder Pack/Hats");
}

#[test]
fn a_folder_with_a_line_of_its_own_in_the_zip_file_is_listed_once_and_can_be_empty() {
    // Some programs write a line for each folder, and Windows programs can write `\`.
    let files = [
        (b"Loops/".to_vec(), Vec::new()),
        (b"Loops/Empty/".to_vec(), Vec::new()),
        (b"Loops\\one.wav".to_vec(), b"a loop".to_vec()),
    ];
    let pack = scratch("lines").join("pack.zip");
    std::fs::write(&pack, zip(&files)).unwrap();
    assert_eq!(folder(&pack, "").unwrap(), [("Loops".to_string(), true)]);
    assert_eq!(folder(&pack, "Loops").unwrap(), [("Empty".to_string(), true), ("one.wav".to_string(), false)]);
    assert_eq!(folder(&pack, "Loops/Empty").unwrap(), []);
}

#[test]
fn a_path_goes_through_a_zip_file_as_through_a_folder() {
    let pack = a_pack("through");
    assert_eq!(through(&pack.join("Pack/Kicks/hard.wav")), Some((pack.clone(), "Pack/Kicks/hard.wav".to_string())));
    assert_eq!(through(&pack), Some((pack.clone(), String::new())), "the zip file itself is its top folder");
    // A file beside the zip file is on the disk, and so is a folder whose name ends as a
    // zip file does.
    let beside = pack.with_file_name("snare.wav");
    let named = pack.with_file_name("folder.zip");
    std::fs::create_dir(&named).unwrap();
    std::fs::write(named.join("hat.wav"), b"a hat").unwrap();
    assert_eq!(through(&beside), None);
    assert_eq!(through(&named.join("hat.wav")), None);

    assert_eq!(read_file(&pack.join("Pack/Kicks/soft.wav")).unwrap(), b"a soft kick, a soft kick, a soft kick");
    assert_eq!(read_file(&named.join("hat.wav")).unwrap(), b"a hat", "a file on the disk is read as before");
    assert_eq!(read_file(&pack.join("Pack/tom.wav")).unwrap_err(), "pack.zip has no file Pack/tom.wav");
    assert!(read_file(&beside).is_err(), "no such file on the disk");
}

#[test]
fn a_file_that_is_no_zip_file_says_so() {
    let path = scratch("none").join("notes.zip");
    std::fs::write(&path, b"These are notes, and no zip file.").unwrap();
    assert_eq!(list(&path).unwrap_err(), "is not a zip file");
    assert_eq!(read_file(&path.join("kick.wav")).unwrap_err(), "notes.zip is not a zip file");
}
