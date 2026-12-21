use noot_doc::{Cell, Document, Edit, LinkKind, Note};
use noot_engine::{OUT, offline};
use noot_module_api::ModuleTable;
use noot_module_api::host::{self, LoadError};
use std::env::consts::{DLL_PREFIX, DLL_SUFFIX};
use std::path::PathBuf;

/// Cargo builds the module file before the tests run. Each thing it builds for this crate has
/// a folder of its own beside this test program's: the newest module file among them is ours.
fn module_file() -> PathBuf {
    let test_program = std::env::current_exe().unwrap();
    let builds = test_program.ancestors().nth(3).unwrap();
    let name = format!("{DLL_PREFIX}noot_sine{DLL_SUFFIX}");
    let built = std::fs::read_dir(builds).unwrap().map(|build| build.unwrap().path().join("out").join(&name));
    built.filter(|file| file.exists()).max_by_key(|file| file.metadata().unwrap().modified().unwrap()).unwrap()
}

fn built_in(kind: &str) -> &'static ModuleTable {
    noot_modules::MODULES.iter().find(|m| m.descriptor.id.as_str() == kind).unwrap()
}

/// A second of a project in which this sine module plays one note for half a beat.
fn one_note(sine: &'static ModuleTable) -> Vec<f32> {
    let mut edit = Edit::new(&Document::new("One note"));
    let out = edit.add_module(OUT, "Main out", vec![0.0], 0, [0.0, 0.0]);
    let settings = sine.descriptor.params.as_slice().iter().map(|p| p.default).collect();
    let voice = edit.add_module("noot.sine", "Sine", settings, 0, [0.0, 0.0]);
    edit.add_link(LinkKind::Audio, (voice, 0), (out, 0)).unwrap();
    let pattern = edit.add_pattern(voice, "One note", 4, 4, 1).unwrap();
    let cells =
        vec![(0, Cell { note: Note::On(69), ..Cell::default() }), (2, Cell { note: Note::Off, ..Cell::default() })];
    edit.set_cells(pattern, 0, cells).unwrap();
    edit.change_module(voice, |m| m.pattern = Some(pattern)).unwrap();

    let (mut controller, mut engine, ..) = noot_engine::start(48_000.0, vec![sine, built_in(OUT)]);
    controller.update(&edit.finish("").0, &|_| None).unwrap();
    controller.play(0);
    offline::render(&mut engine, 48_000, 256)
}

#[test]
fn the_file_holds_the_sine_module() {
    let modules = host::load(&module_file()).unwrap();
    let ids: Vec<_> = modules.iter().map(|m| m.descriptor.id.as_str()).collect();
    assert_eq!(ids, ["noot.sine"]);
}

#[test]
fn loaded_from_a_file_it_sounds_the_same_as_built_in() {
    let loaded = host::load(&module_file()).unwrap()[0];
    let built_in = built_in("noot.sine");
    assert!(!std::ptr::eq(loaded, built_in), "two separate copies of the code");
    let sound = one_note(loaded);
    assert!(sound.iter().any(|s| s.abs() > 0.2), "the note is heard");
    assert!(sound == one_note(built_in));
}

#[test]
fn a_file_that_is_not_a_module_is_refused() {
    let not_a_module = std::env::current_exe().unwrap();
    let error = host::load(&not_a_module).err().unwrap();
    assert!(matches!(error, LoadError::Open(_)));
    assert!(error.to_string().starts_with("not a module file: "));
}
