//! Plugin files for Windows on Linux, as far as that goes without Wine: which files they are,
//! where they are looked for, and what is said of one while Wine is missing. `tests/wine.rs`
//! tries such plugins with Wine, by hand.

#![cfg(target_os = "linux")]

use noot_plugins::{scan, wine};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Which Wine runs the plugins holds for the whole program, so the tests that say so take turns.
static TURN: Mutex<()> = Mutex::new(());

fn empty_folder(test: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("windows_plugins").join(test);
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

/// The start of a program for Windows, for the processor with this number.
fn program_for(processor: u16) -> Vec<u8> {
    let mut file = vec![0; 0x80];
    file[..2].copy_from_slice(b"MZ");
    file[60..64].copy_from_slice(&0x40u32.to_le_bytes());
    file[0x40..0x44].copy_from_slice(b"PE\0\0");
    file[0x44..0x46].copy_from_slice(&processor.to_le_bytes());
    file
}

const X86_64: u16 = 0x8664;
const X86: u16 = 0x14c;
const ARM64: u16 = 0xaa64;

#[test]
fn the_start_of_a_file_says_whether_it_is_for_windows_and_for_how_many_bits() {
    let folder = empty_folder("bits");
    let file = |name: &str, bytes: &[u8]| {
        std::fs::write(folder.join(name), bytes).unwrap();
        folder.join(name)
    };
    assert_eq!(wine::bits(&file("large.dll", &program_for(X86_64))), Some(64));
    assert_eq!(wine::bits(&file("small.dll", &program_for(X86))), Some(32));
    assert_eq!(wine::bits(&file("arm.dll", &program_for(ARM64))), None, "there is no host for that processor");
    assert_eq!(wine::bits(&file("linux.so", &[b"\x7fELF".as_slice(), &[0; 0x80]].concat())), None);
    assert_eq!(wine::bits(&file("short.dll", b"MZ")), None);
    assert_eq!(wine::bits(&folder.join("not there.dll")), None);
}

#[test]
fn a_vst3_folder_is_for_windows_if_it_has_a_library_for_windows_and_none_for_linux() {
    let folder = empty_folder("vst3");
    let with = |plugin: &str, libraries: &[&str]| {
        for library in libraries {
            let library = folder.join(plugin).join("Contents").join(library);
            std::fs::create_dir_all(library.parent().unwrap()).unwrap();
            std::fs::write(library, program_for(X86_64)).unwrap();
        }
        folder.join(plugin)
    };
    assert_eq!(wine::bits(&with("Large.vst3", &["x86_64-win/Large.vst3"])), Some(64));
    assert_eq!(wine::bits(&with("Small.vst3", &["x86-win/Small.vst3"])), Some(32));
    assert_eq!(wine::bits(&with("Two.vst3", &["x86-win/Two.vst3", "x86_64-win/Two.vst3"])), Some(64));
    let both = with("Both.vst3", &["x86_64-win/Both.vst3", "x86_64-linux/Both.so"]);
    assert_eq!(wine::bits(&both), None, "the library for Linux is the one that is used");
    assert_eq!(wine::bits(&with("Mac.vst3", &["MacOS/Mac"])), None);
}

#[test]
fn the_plugin_folders_of_a_prefix_are_found_however_their_names_are_written() {
    let prefix = empty_folder("prefix");
    let inside = |place: &str| prefix.join("drive_c").join(place);
    let there = [
        "Program Files/Common Files/VST3",
        "users/someone/AppData/Local/Programs/Common/VST3",
        "Program Files (x86)/VSTPlugins",
    ];
    for place in there.iter().chain(&["Program Files/Internet Explorer", "windows/system32"]) {
        std::fs::create_dir_all(inside(place)).unwrap();
    }
    let found = wine::folders_in(&prefix);
    assert_eq!(found, there.map(inside), "the list has `VstPlugins`, and the folder is `VSTPlugins`");
}

#[test]
fn a_plugin_file_for_windows_comes_after_the_others_and_is_tried_again_while_wine_is_missing() {
    let _turn = TURN.lock().unwrap_or_else(|broken| broken.into_inner());
    let folder = empty_folder("waits");
    noot_test_plugin::copy_to(&folder);
    let for_windows = folder.join("a plugin for windows.vst3");
    std::fs::write(&for_windows, program_for(X86_64)).unwrap();
    let look = || scan::look(std::slice::from_ref(&folder), &folder.join("cache.json"), false, &scan::describe);

    wine::choose(Some(folder.join("no wine here")), None);
    let found = look();
    assert_eq!(found.len(), 2);
    assert!(found[0].plugins.is_ok(), "the plugin for Linux");
    assert_eq!(found[1].path, for_windows, "by its name it would be the first");
    let why = "it is a plugin for Windows, which needs Wine: the program wine was not found";
    assert_eq!(found[1].plugins.as_ref().unwrap_err(), why);
    assert_eq!(found[1].modules().count(), 0);

    // A file that was tried and refused is not tried again until it changes. This one was
    // not tried at all, so it is tried now that there is something by the name of Wine.
    let stands_for_wine = folder.join("wine");
    std::fs::write(&stands_for_wine, "").unwrap();
    wine::choose(Some(stands_for_wine), None);
    let again = look();
    wine::choose(None, None);
    assert_ne!(again[1].plugins.as_ref().unwrap_err(), why);
}
