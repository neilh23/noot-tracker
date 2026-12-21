//! The modules folder: modules that were not built with the program.

mod common;

use common::*;
use noot_app::{Action, ModuleFile, kinds_with};
use noot_module_api::ModuleTable;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

fn built_in(kinds: &[&str]) -> Vec<&'static ModuleTable> {
    let wanted = |module: &&&'static ModuleTable| kinds.contains(&module.descriptor.id.as_str());
    noot_modules::MODULES.iter().filter(wanted).copied().collect()
}

fn file(name: &str, kinds: &[&str]) -> ModuleFile {
    ModuleFile { path: PathBuf::from(name), modules: Ok(Vec::leak(built_in(kinds))) }
}

/// A program that has only a sound card output and a sine built in, and a modules folder with
/// nothing in it. What is in the folder can be changed.
fn with_an_empty_folder() -> (Studio, Arc<Mutex<Vec<ModuleFile>>>) {
    let mut studio = Studio::new();
    let folder = Arc::new(Mutex::new(Vec::new()));
    let inside = folder.clone();
    let read = Arc::new(move |_: &std::path::Path| inside.lock().unwrap().clone());
    studio.app.set_module_files(built_in(&["noot.out", "noot.sine"]), Vec::new(), read);
    look_again(&mut studio);
    (studio, folder)
}

fn look_again(studio: &mut Studio) {
    studio.run(Action::RescanModules);
    studio.app.wait();
}

fn kinds(studio: &Studio) -> Vec<&str> {
    studio.app.kinds().iter().map(|kind| kind.descriptor.id.as_str()).collect()
}

#[test]
fn a_file_that_is_put_in_the_folder_is_found_when_it_is_read_again_and_its_module_can_be_played() {
    let (mut studio, folder) = with_an_empty_folder();
    assert!(!kinds(&studio).contains(&"noot.synth"));

    folder.lock().unwrap().push(file("libsynth.so", &["noot.synth"]));
    look_again(&mut studio);
    assert!(kinds(&studio).contains(&"noot.synth"));
    assert_eq!(studio.app.status, "The modules folder was read again");
    studio.add_wired("noot.synth");
    studio.settle();
    studio.live.key(0, true);
    assert!(peak(&studio.sound(4800)) > 0.01);

    look_again(&mut studio);
    assert_eq!(studio.app.status, "There is nothing new in the modules folder");
}

#[test]
fn a_module_whose_file_has_gone_stays_in_the_project_and_is_silent_while_the_rest_plays() {
    let (mut studio, folder) = with_an_empty_folder();
    folder.lock().unwrap().push(file("libsynth.so", &["noot.synth"]));
    look_again(&mut studio);
    let synth = studio.add_wired("noot.synth");
    let sine = studio.add_wired("noot.sine");

    folder.lock().unwrap().clear();
    look_again(&mut studio);
    assert_eq!(studio.app.missing_kinds(), ["noot.synth"]);
    assert!(studio.app.doc().module(synth).is_some());
    studio.settle();
    studio.app.live().midi(60, 100, true, 0);
    assert!(peak(&studio.sound(4800)) > 0.01, "the sine that was added last plays: {sine}");
}

#[test]
fn a_file_that_cannot_be_used_is_listed_with_the_reason() {
    let (mut studio, folder) = with_an_empty_folder();
    let broken = ModuleFile { path: "libbroken.so".into(), modules: Err("it crashes when it is loaded".into()) };
    folder.lock().unwrap().push(broken);
    look_again(&mut studio);
    let listed = studio.app.module_files();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].modules.as_ref().err().unwrap(), "it crashes when it is loaded");
}

#[test]
fn a_module_of_a_file_takes_the_place_of_a_built_in_one_of_the_same_kind() {
    let files = [file("libsine.so", &["noot.sine"])];
    let kinds = kinds_with(&files, &built_in(&["noot.sine", "noot.synth"]));
    let names: Vec<&str> = kinds.iter().map(|kind| kind.descriptor.id.as_str()).collect();
    assert_eq!(names, ["noot.sine", "noot.synth"], "each kind is there once, the one of the file first");
}
