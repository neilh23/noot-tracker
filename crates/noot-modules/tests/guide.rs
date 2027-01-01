//! `docs/WRITING_A_MODULE.md` is true to the code: the examples it shows are the files that
//! are built and tested, and the names it uses are names that the code has.
// Tests are not real-time code.
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

use std::path::{Path, PathBuf};

const GUIDE: &str = include_str!("../../../docs/WRITING_A_MODULE.md");

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The words of the guide that are written as code: between two backticks, on one line.
fn written_as_code() -> Vec<&'static str> {
    GUIDE.lines().flat_map(|line| line.split('`').skip(1).step_by(2)).collect()
}

#[test]
fn the_guide_shows_the_two_example_modules_and_their_tests_as_they_are_built() {
    let files = [
        "crates/dropin-tremolo/src/lib.rs",
        "crates/dropin-tremolo/tests/tremolo.rs",
        "crates/dropin-beep/src/lib.rs",
        "crates/dropin-beep/tests/beep.rs",
    ];
    for file in files {
        let text = std::fs::read_to_string(root().join(file)).unwrap();
        assert!(GUIDE.contains(&text), "{file}, whole, in a code block of the guide");
    }
}

#[test]
fn the_guide_names_every_unit_that_a_setting_of_a_module_has() {
    let units = noot_modules::MODULES.iter().flat_map(|table| table.descriptor.params.as_slice());
    for unit in units.map(|param| param.unit.as_str()).filter(|unit| !unit.is_empty()) {
        assert!(GUIDE.contains(&format!("| \"{unit}\" |")), "the unit \"{unit}\" has a row in the table of units");
    }
}

#[test]
fn every_file_that_the_guide_names_is_there() {
    let paths = written_as_code().into_iter().filter(|word| word.starts_with("crates/") || word.starts_with("design/"));
    for path in paths.filter(|path| !path.contains("wobble") && !path.contains('<')) {
        assert!(root().join(path).exists(), "{path}");
    }
}

#[test]
fn every_test_that_the_guide_names_is_a_test() {
    let mut tests = String::new();
    for krate in std::fs::read_dir(root().join("crates")).unwrap() {
        let Ok(files) = std::fs::read_dir(krate.unwrap().path().join("tests")) else { continue };
        for file in files.map(|file| file.unwrap().path()).filter(|file| file.extension().is_some_and(|e| e == "rs")) {
            tests += &std::fs::read_to_string(file).unwrap();
        }
    }
    // A test has a name that says what it holds: a long name with words joined by "_".
    let named = |word: &&str| word.len() > 30 && word.chars().all(|c| c.is_ascii_lowercase() || c == '_');
    let names: Vec<&str> = written_as_code().into_iter().filter(named).collect();
    assert!(names.len() >= 15, "the guide names the tests that hold its rules: {}", names.len());
    for name in names.iter().filter(|name| !name.contains("wobble")) {
        assert!(tests.contains(&format!("fn {name}(")), "{name}");
    }
}

#[test]
fn every_name_in_the_table_of_the_sound_library_is_in_the_sound_library() {
    let library: String = ["lib.rs", "found.rs", "ladder.rs", "strongest.rs", "string.rs", "bars.rs"]
        .iter()
        .map(|file| std::fs::read_to_string(root().join("crates/noot-dsp/src").join(file)).unwrap())
        .collect();
    let part = GUIDE.split("### 6.2 What is in it").nth(1).unwrap();
    let table = part.split("\n\n").find(|block| block.starts_with("| Name")).unwrap();
    let rows: Vec<&str> = table.lines().skip(2).collect();
    assert!(rows.len() >= 20, "{}", rows.len());
    for row in rows {
        // The first word of the first cell: the name of a constant, a function or a type.
        let cell = row.split('`').nth(1).unwrap();
        let name = cell.split(['(', ':', ' ']).next().unwrap().rsplit("::").next().unwrap();
        let found =
            ["fn ", "const ", "struct ", "enum ", "mod "].iter().any(|kind| library.contains(&format!("{kind}{name}")));
        assert!(found, "{name}");
    }
}
