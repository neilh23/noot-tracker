//! The versions of a module. A module that changed in a way that changes old songs is kept
//! as it was, and the changed one is a new version beside it.

mod common;

use common::*;
use noot_app::{Action, Selected, Tab};
use noot_doc::{Id, ParamRef};
use noot_module_api::{Descriptor, Module, ModuleTable, Param, Port, Preset, Process, Str, table};
use std::sync::Arc;

/// A module that is silent, for a kind of which only the settings matter here.
macro_rules! silent {
    ($name:ident, $descriptor:expr) => {
        struct $name;

        impl Module for $name {
            const DESCRIPTOR: Descriptor = $descriptor;
            const PRESETS: &'static [Preset] = &[Preset::new(concat!("Preset of ", stringify!($name)), &[])];

            fn new() -> Self {
                Self
            }

            fn activate(&mut self, _sample_rate: f64, _max_frames: usize) {}

            fn process(&mut self, _p: &mut Process) {}
        }
    };
}

// Version 1 of the tone has three settings.
silent!(
    First,
    Descriptor::new("test.tone.v1", "Tone").outputs(&[Port::stereo("out")]).params(&[
        Param::new("level", "", 0.0, 1.0, 0.5),
        Param::new("colour", "", 0.0, 1.0, 0.1),
        Param::switch("shape", &[Str::new("round"), Str::new("square")], 0),
    ])
);

// In version 2, "bite" is new and comes first, "level" is as it was, "colour" now goes to 10,
// and the second position of "shape" is another shape.
const SECOND: &[Param] = &[
    Param::new("bite", "", 0.0, 1.0, 0.3),
    Param::new("level", "", 0.0, 1.0, 0.5),
    Param::new("colour", "", 0.0, 10.0, 4.0),
    Param::switch("shape", &[Str::new("round"), Str::new("saw")], 0),
];
silent!(Second, Descriptor::new("test.tone", "Tone").outputs(&[Port::stereo("out")]).params(SECOND));

// Version 3 has the settings of version 2.
silent!(Third, Descriptor::new("test.tone.v3", "Tone").outputs(&[Port::stereo("out")]).params(SECOND));

// A module of another name that has one version, with a kind that ends in a number.
silent!(Other, Descriptor::new("test.other.v1", "Other"));

/// A program that has the modules that come with it, and three versions of a module "Tone".
/// The kind of its second version, `test.tone`, ends in no number: it is the kind that the
/// module had before it had versions.
fn with_three_tones() -> Studio {
    let mut studio = Studio::new();
    let tones: [&'static ModuleTable; 4] = [table::<Third>(), table::<First>(), table::<Second>(), table::<Other>()];
    let kinds = noot_modules::MODULES.iter().copied().chain(tones).collect();
    studio.app.set_module_files(kinds, Vec::new(), Arc::new(|_: &std::path::Path| Vec::new()));
    studio.run(Action::RescanModules);
    studio.app.wait();
    studio
}

fn kind(studio: &Studio, id: Id) -> String {
    studio.app.doc().module(id).unwrap().kind.clone()
}

fn settings(studio: &Studio, id: Id) -> Vec<f32> {
    studio.app.doc().module(id).unwrap().params.clone()
}

/// Makes the module of a kind that is added from the list its first version.
fn first_version(studio: &mut Studio, id: Id) {
    let first = studio.app.versions(&kind(studio, id))[0].to_string();
    studio.run(Action::UseVersion { id, kind: first });
}

#[test]
fn the_versions_of_a_module_are_its_kinds_in_the_order_of_the_numbers_they_end_in() {
    let studio = with_three_tones();
    let tones = ["test.tone.v1", "test.tone", "test.tone.v3"];
    for (at, tone) in tones.iter().enumerate() {
        assert_eq!(studio.app.versions(tone), tones);
        assert_eq!(studio.app.version(tone), Some((at + 1, 3)));
        assert_eq!(studio.app.is_newest(tone), at == 2);
    }
    assert_eq!(studio.app.versions("noot.piano"), ["noot.piano.v1", "noot.piano"]);

    // A module that has one version has no list of versions, whatever its kind ends in.
    for alone in ["noot.sine", "test.other.v1", "not.a.module"] {
        assert!(studio.app.versions(alone).is_empty(), "{alone}");
        assert_eq!(studio.app.version(alone), None);
        assert!(studio.app.is_newest(alone));
    }
}

#[test]
fn only_the_newest_version_of_a_module_is_offered() {
    let mut studio = with_three_tones();
    studio.app.wait();
    let offered = |studio: &Studio, name: &str| -> Vec<String> {
        let named = |kind: &&&'static ModuleTable| kind.descriptor.name.as_str() == name;
        studio.app.kinds_to_add().filter(named).map(|kind| kind.descriptor.id.as_str().to_string()).collect()
    };
    assert_eq!(offered(&studio, "Tone"), ["test.tone.v3"]);
    assert_eq!(offered(&studio, "Piano"), ["noot.piano"]);
    // The older versions are still there for a project that uses them.
    assert!(studio.app.descriptor("noot.piano.v1").is_some() && studio.app.descriptor("test.tone.v1").is_some());

    let found: Vec<String> = studio.app.search("piano").into_iter().map(|found| found.name).collect();
    assert_eq!(found.iter().filter(|name| *name == "Add module: Piano").count(), 1, "{found:?}");
    assert_eq!(found.iter().filter(|name| *name == "Help page: Piano").count(), 1, "{found:?}");

    studio.run(Action::ShowBrowser(true));
    studio.app.wait();
    let listed = |kind: &str| studio.app.browser.items.iter().filter(|item| item.module == kind).count();
    // Each of the test modules comes with one preset. The newest version is listed, and its
    // preset. The older versions are not listed, and nor are their presets.
    assert!(listed("noot.piano") > 0);
    assert_eq!((listed("test.tone.v3"), listed("test.tone"), listed("test.tone.v1")), (2, 0, 0));
    assert_eq!(listed("noot.piano.v1"), 0);
    let named = |name: &str| studio.app.browser.items.iter().any(|item| item.name == name);
    assert!(named("Preset of Third") && !named("Preset of Second") && !named("Preset of First"));
}

#[test]
fn a_module_that_becomes_another_version_keeps_the_settings_that_both_versions_have() {
    let mut studio = with_three_tones();
    studio.start_empty();
    let tone = studio.add("test.tone.v3");
    first_version(&mut studio, tone);
    assert_eq!((kind(&studio, tone).as_str(), settings(&studio, tone)), ("test.tone.v1", vec![0.5, 0.1, 0.0]));

    for (param, value) in [(0, 0.8), (1, 0.6), (2, 1.0)] {
        studio.run(Action::SetParam { module: tone, param, value, done: true });
    }
    studio.run(Action::UseVersion { id: tone, kind: "test.tone".into() });
    // "level" is the same setting in both, and keeps its 0.8 in its new place. "colour" has
    // another range and "shape" other positions: they are other settings, and start as in a
    // new module. So does "bite", which version 1 does not have.
    assert_eq!((kind(&studio, tone).as_str(), settings(&studio, tone)), ("test.tone", vec![0.3, 0.8, 4.0, 0.0]));
    assert_eq!(studio.app.status, "Tone is now version 2. 1 of its settings kept its value");

    // Version 3 has every setting of version 2.
    for (param, value) in [(0, 0.9), (2, 7.0), (3, 1.0)] {
        studio.run(Action::SetParam { module: tone, param, value, done: true });
    }
    studio.run(Action::UseVersion { id: tone, kind: "test.tone.v3".into() });
    assert_eq!((kind(&studio, tone).as_str(), settings(&studio, tone)), ("test.tone.v3", vec![0.9, 0.8, 7.0, 1.0]));
    assert_eq!(studio.app.status, "Tone is now version 3. 4 of its settings kept their values");
}

#[test]
fn what_points_at_a_setting_goes_with_it_and_the_change_is_one_step() {
    let mut studio = with_three_tones();
    studio.start_empty();
    let tone = studio.add_wired("test.tone.v3");
    first_version(&mut studio, tone);
    let (level, colour) = (ParamRef { module: tone, param: 0 }, ParamRef { module: tone, param: 1 });
    for param in [0, 1] {
        studio.run(Action::TagParam { module: tone, param, on: true });
    }
    let before = studio.app.doc().clone();
    assert_eq!(before.tagged, [level, colour]);

    studio.run(Action::UseVersion { id: tone, kind: "test.tone".into() });
    let doc = studio.app.doc();
    assert_eq!(doc.tagged, [ParamRef { module: tone, param: 1 }], "level is the second setting now");
    assert_eq!(doc.links.len(), before.links.len(), "its wire to the output stays");
    assert_eq!(doc.module(tone).unwrap().name, "Tone", "and so does its name");

    studio.run(Action::Undo);
    assert_eq!(*studio.app.doc(), before);
    studio.run(Action::Redo);
    assert_eq!(kind(&studio, tone), "test.tone");
}

#[test]
fn a_module_can_become_only_a_version_of_itself() {
    let mut studio = with_three_tones();
    studio.start_empty();
    let (tone, sine) = (studio.add("test.tone.v3"), studio.add("noot.sine"));
    let before = studio.app.doc().clone();
    for (id, other) in [(tone, "noot.piano"), (tone, "noot.sine"), (sine, "test.tone"), (tone, "test.tone.v9")] {
        studio.run(Action::UseVersion { id, kind: other.into() });
        assert_eq!(*studio.app.doc(), before, "{other}");
    }
}

#[test]
fn the_first_piano_can_be_had_only_from_the_versions_of_a_piano_and_it_makes_its_own_sound() {
    let mut studio = Studio::new();
    studio.start_empty();
    let piano = studio.add_wired("noot.piano");
    assert_eq!(studio.app.version("noot.piano"), Some((2, 2)), "the piano of every project so far is version 2");
    let play = |studio: &mut Studio| {
        studio.run(Action::Select(Selected::Module(piano)));
        studio.live.key(9, true);
        let sound = studio.sound(RATE / 5);
        studio.live.key(9, false);
        studio.sound(RATE);
        sound
    };
    let real = play(&mut studio);

    first_version(&mut studio, piano);
    assert_eq!(kind(&studio, piano), "noot.piano.v1");
    assert_eq!(studio.app.status, "Piano is now version 1, with the settings of a new module");
    let first = play(&mut studio);
    assert!(peak(&first) > 0.05, "the first piano plays: {}", peak(&first));
    let apart = first.iter().zip(&real).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
    assert!(apart > 0.05, "and it is not the piano: {apart}");

    // The switches of the eight knobs that do nothing are on its box.
    let module = studio.app.doc().module(piano).unwrap();
    assert_eq!((module.params.len(), module.small.is_empty()), (8, false));
}

#[test]
fn a_saved_project_keeps_the_version_of_each_module() {
    let mut studio = Studio::new();
    studio.start_empty();
    let (old, new) = (studio.add("noot.piano"), studio.add("noot.piano"));
    first_version(&mut studio, old);
    let file = studio.folder.join("Two pianos.noot");
    studio.run(Action::SaveAs(file.clone()));
    studio.app.wait();

    let mut later = Studio::new();
    later.run(Action::Open(file.clone()));
    later.app.wait();
    assert_eq!((kind(&later, old).as_str(), kind(&later, new).as_str()), ("noot.piano.v1", "noot.piano"));
    assert!(later.app.missing_kinds().is_empty());

    // A program from before the first piano was kept does not have it. It says so, and the
    // module stays in the project.
    let mut older = Studio::new();
    let without = |table: &&&'static ModuleTable| table.descriptor.id.as_str() != "noot.piano.v1";
    let kinds = noot_modules::MODULES.iter().filter(without).copied().collect();
    older.app.set_module_files(kinds, Vec::new(), Arc::new(|_: &std::path::Path| Vec::new()));
    older.run(Action::RescanModules);
    older.app.wait();
    older.run(Action::Open(file));
    older.app.wait();
    assert_eq!(older.app.missing_kinds(), ["noot.piano.v1"]);
    assert_eq!(kind(&older, old), "noot.piano.v1");
    assert!(older.app.versions("noot.piano").is_empty(), "there the piano has one version");
}

#[test]
fn a_frozen_module_stays_the_version_that_was_recorded() {
    let mut studio = Studio::new();
    let piano = studio.add_wired("noot.piano");
    studio.run(Action::AddPattern(piano));
    studio.run(Action::ShowTab(Tab::Pattern));
    studio.run(Action::EnterNote(0));
    let pattern = studio.app.pattern().unwrap().id;
    studio.run(Action::AddBlock { pattern, start: 0 });
    studio.run(Action::ShowTab(Tab::Modules));
    studio.run(Action::Freeze(piano));
    studio.app.wait();
    assert!(studio.app.is_frozen(piano), "{}", studio.app.status);

    studio.run(Action::UseVersion { id: piano, kind: "noot.piano.v1".into() });
    assert_eq!(kind(&studio, piano), "noot.piano");
    assert_eq!(studio.app.status, "Piano is frozen, and that changes its sound. Unfreeze it first");
}
