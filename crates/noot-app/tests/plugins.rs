//! Plugins in a project: they are found and added, what they do by themselves becomes a part of
//! the project, and what they keep of their own is saved with it.
//! The tests use plugins of all three kinds, which only Linux hosts.

#![cfg(target_os = "linux")]

mod common;

use common::*;
use noot_app::{Action, Flag, Item, ItemKind, Range, RenderOptions, Tab, Target};
use noot_plugins::scan;
use std::sync::Arc;
use std::time::Duration;

const LEVEL: usize = 0;
const OCTAVE_UP: usize = 2;

/// A program that finds the test plugins in the folder "plugins" beside its settings.
fn with_plugins(studio: &mut Studio) {
    let folder = studio.folder.join("plugins");
    if !folder.exists() {
        noot_test_plugin::copy_to(&folder);
        noot_test_plugin::lv2::copy_to(&folder);
        noot_test_plugin::vst3::copy_to(&folder);
    }
    let cache = studio.folder.join("plugins.json");
    let look = move |_: &[_], all| scan::look(std::slice::from_ref(&folder), &cache, all, &scan::describe);
    studio.app.set_plugins(Vec::new(), Arc::new(look));
    studio.app.wait();
}

fn studio() -> Studio {
    let mut studio = Studio::new();
    with_plugins(&mut studio);
    studio.start_empty();
    studio
}

/// A sine plugin that holds the A of 440 Hz for as long as the patterns play.
fn plays(studio: &mut Studio) -> noot_doc::Id {
    let sine = studio.add_wired("clap:test.sine");
    studio.run(Action::AddPattern(sine));
    studio.run(Action::ShowTab(Tab::Pattern));
    studio.run(Action::EnterNote(9));
    assert_eq!(studio.cell(0, 0).note, noot_doc::Note::On(69));
    sine
}

fn set(studio: &mut Studio, module: noot_doc::Id, param: usize, value: f32) {
    studio.run(Action::SetParam { module, param, value, done: true });
}

fn param(studio: &Studio, module: noot_doc::Id, param: usize) -> f32 {
    studio.app.doc().module(module).unwrap().params[param]
}

/// How many times a second the sound goes up through nothing, from the start of the pattern.
fn pitch(studio: &mut Studio) -> f64 {
    studio.run(Action::Stop);
    studio.settle();
    studio.run(Action::Play);
    studio.settle();
    let sound = studio.sound(48_000);
    sound.windows(2).filter(|two| two[0] <= 0.0 && two[1] > 0.0).count() as f64
}

/// Lets what the plugin does by itself reach the project.
fn a_moment(studio: &mut Studio) {
    (0..4).for_each(|_| drop(studio.sound(1024)));
}

/// Waits until the plugin has been quiet for long enough to be asked for what it keeps.
fn until_it_is_quiet(studio: &mut Studio) {
    std::thread::sleep(Duration::from_millis(600));
    studio.app.tick();
}

#[test]
fn plugins_are_found_and_listed_and_one_is_added_and_played_like_any_module() {
    let mut studio = studio();
    let names = |file: &noot_app::PluginFile| -> Vec<String> {
        file.plugins.iter().flatten().map(|plugin| plugin.name.clone()).collect()
    };
    let found: Vec<Vec<String>> = studio.app.plugin_files().map(names).collect();
    assert_eq!(
        found,
        [vec!["Test sine", "Test gain"], vec!["Test gain", "Test sine"], vec!["Test sine", "Test wheel", "Test gain"]],
        "those for CLAP, for LV2 and for VST3"
    );
    let sine = plays(&mut studio);
    assert!((pitch(&mut studio) - 440.0).abs() < 3.0);
    assert_eq!(studio.app.in_words(sine, LEVEL, 0.5), "50 of 100", "the plugin has its own words for a value");
    assert_eq!(studio.app.plugin_window(sine), None, "it has no window");
}

#[test]
fn a_blocked_file_is_not_used_until_it_is_allowed_again() {
    let mut studio = studio();
    plays(&mut studio);
    studio.settle();
    studio.run(Action::Play);
    studio.settle();
    assert!(peak(&studio.sound(4096)) > 0.4);
    let file = studio.folder.join("plugins/test.clap");
    studio.run(Action::BlockPlugins { file: file.clone(), on: true });
    studio.settle();
    assert_eq!(peak(&studio.sound(4096)), 0.0);
    assert_eq!(studio.app.missing_kinds(), ["clap:test.sine"]);
    assert!(studio.app.plugins_blocked(&file));

    studio.run(Action::BlockPlugins { file, on: false });
    assert!(studio.app.missing_kinds().is_empty());
    assert!((pitch(&mut studio) - 440.0).abs() < 3.0);
}

#[test]
fn the_folders_of_the_user_are_remembered() {
    let mut studio = studio();
    let folder = studio.folder.join("more plugins");
    studio.run(Action::AddPluginFolder(folder.clone()));
    assert!(studio.app.status.ends_with("more plugins is not a folder"), "{}", studio.app.status);
    std::fs::create_dir(&folder).unwrap();
    studio.run(Action::AddPluginFolder(folder.clone()));
    let next = Studio::in_folder(studio.folder.clone());
    assert!(next.app.plugin_folders().contains(&folder));
    studio.app.wait();
    studio.run(Action::RemovePluginFolder(folder.clone()));
    assert!(!studio.app.plugin_folders().contains(&folder));
}

/// Wine runs the plugins for Windows. They are in the prefix that Wine works in.
#[test]
fn the_wine_of_the_user_is_remembered_and_the_plugin_folders_of_its_prefix_are_looked_through() {
    let mut studio = studio();
    let prefix = studio.folder.join("prefix");
    let wine = Some(studio.folder.join("wine"));
    let for_windows = prefix.join("drive_c/Program Files/Common Files/VST3");
    studio.run(Action::SetWine { program: wine.clone(), prefix: Some(prefix.clone()) });
    assert!(studio.app.status.ends_with("prefix is not a folder"), "{}", studio.app.status);
    assert_ne!(studio.app.wine_prefix(), Some(prefix.clone()), "it stays the one that Wine takes itself");

    std::fs::create_dir_all(&for_windows).unwrap();
    studio.run(Action::SetWine { program: wine.clone(), prefix: Some(prefix.clone()) });
    let next = Studio::in_folder(studio.folder.clone());
    assert_eq!((&next.app.settings().wine, next.app.wine_prefix()), (&wine, Some(prefix)));
    assert!(next.app.plugin_folders().contains(&for_windows));

    studio.app.wait();
    studio.run(Action::SetWine { program: None, prefix: None });
    assert!(!studio.app.plugin_folders().contains(&for_windows));
    studio.app.wait();
}

/// The gain moves its first setting by itself when its second is switched on.
#[test]
fn a_setting_that_a_plugin_moves_by_itself_is_moved_in_the_project_in_the_same_step() {
    let mut studio = studio();
    let gain = studio.add("clap:test.gain");
    a_moment(&mut studio);
    set(&mut studio, gain, 1, 1.0);
    a_moment(&mut studio);
    assert_eq!((param(&studio, gain, 0), param(&studio, gain, 1)), (0.25, 1.0));
    studio.run(Action::Undo);
    assert_eq!((param(&studio, gain, 0), param(&studio, gain, 1)), (1.0, 0.0), "one step takes both back");
    studio.run(Action::Redo);
    a_moment(&mut studio);
    assert_eq!((param(&studio, gain, 0), param(&studio, gain, 1)), (0.25, 1.0));
}

#[test]
fn what_a_plugin_keeps_of_its_own_is_saved_with_the_project_and_is_there_when_it_is_opened() {
    let mut studio = studio();
    let sine = plays(&mut studio);
    a_moment(&mut studio);
    set(&mut studio, sine, OCTAVE_UP, 1.0);
    a_moment(&mut studio);
    assert_eq!(param(&studio, sine, OCTAVE_UP), 0.0, "the plugin lets go of the button itself");
    let file = studio.folder.join("Up.noot");
    studio.run(Action::SaveAs(file.clone()));
    studio.app.wait();

    let mut next = Studio::in_folder(studio.folder.clone());
    with_plugins(&mut next);
    next.run(Action::Open(file));
    next.app.wait();
    next.settle();
    assert!((pitch(&mut next) - 880.0).abs() < 3.0);
}

#[test]
fn going_back_takes_back_what_a_plugin_keeps_and_the_way_forward_stays_open() {
    let mut studio = studio();
    let sine = plays(&mut studio);
    a_moment(&mut studio);
    set(&mut studio, sine, OCTAVE_UP, 1.0);
    a_moment(&mut studio);
    until_it_is_quiet(&mut studio);
    assert!((pitch(&mut studio) - 880.0).abs() < 3.0);
    studio.run(Action::Undo);
    a_moment(&mut studio);
    assert!((pitch(&mut studio) - 440.0).abs() < 3.0);
    until_it_is_quiet(&mut studio);
    studio.run(Action::Redo);
    a_moment(&mut studio);
    assert!((pitch(&mut studio) - 880.0).abs() < 3.0, "{}", studio.app.status);
}

#[test]
fn a_preset_of_a_plugin_has_what_it_keeps_of_its_own() {
    let mut studio = studio();
    let sine = plays(&mut studio);
    a_moment(&mut studio);
    set(&mut studio, sine, LEVEL, 0.25);
    set(&mut studio, sine, OCTAVE_UP, 1.0);
    a_moment(&mut studio);
    let path = studio.app.presets().join("High.nootpreset");
    std::fs::create_dir_all(studio.app.presets()).unwrap();
    studio.run(Action::SavePreset { module: sine, path });
    studio.app.wait();
    studio.run(Action::DeleteSelected);

    let other = plays(&mut studio);
    let preset: Item = studio.app.presets_for("clap:test.sine").into_iter().next().unwrap();
    assert_eq!(preset.kind, ItemKind::Preset);
    studio.run(Action::UseItem { item: Box::new(preset), on: Target::Module(other) });
    a_moment(&mut studio);
    assert_eq!(param(&studio, other, LEVEL), 0.25);
    assert!((pitch(&mut studio) - 880.0).abs() < 3.0, "{}", studio.app.status);
}

/// The render has its own copy of each plugin, made on another thread.
#[test]
fn a_render_sounds_as_the_plugin_does_now() {
    let mut studio = studio();
    let sine = plays(&mut studio);
    a_moment(&mut studio);
    set(&mut studio, sine, OCTAVE_UP, 1.0);
    a_moment(&mut studio);
    studio.run(Action::AddBlockOn { module: sine, start: 0 });
    studio.run(Action::SaveAs(studio.folder.join("Song.noot")));
    studio.app.wait();
    let options = RenderOptions { range: Range::Song, ..Default::default() };
    studio.run(Action::SetRender(Box::new(options)));
    studio.run(Action::Render);
    studio.app.wait();
    let mut wav = hound::WavReader::open(studio.folder.join("renders/Song.wav")).expect(&studio.app.status);
    let left: Vec<i32> = wav.samples::<i32>().step_by(2).map(Result::unwrap).skip(4800).take(48_000).collect();
    let ups = left.windows(2).filter(|two| two[0] <= 0 && two[1] > 0).count() as f64;
    assert!((ups - 880.0).abs() < 3.0, "{ups}");
}

#[test]
fn a_plugin_that_asks_to_be_started_again_is_and_keeps_what_it_had() {
    let mut studio = studio();
    let gain = studio.add("clap:test.gain");
    a_moment(&mut studio);
    set(&mut studio, gain, 0, 1.5);
    set(&mut studio, gain, 3, 1.0);
    a_moment(&mut studio);
    assert!(studio.app.doc().module(gain).unwrap().state.is_some(), "what it had was fetched first");
    assert_eq!((param(&studio, gain, 0), param(&studio, gain, 3)), (1.5, 1.0));
    assert!(!studio.app.failed(gain) && studio.app.plugin_problem(gain).is_none());
}

#[test]
fn a_plugin_that_becomes_late_each_time_it_runs_is_started_again_once_and_then_left_to_run() {
    const LATER_ONCE_IT_RUNS: usize = 3;
    let mut studio = studio();
    let sine = studio.add("clap:test.sine");
    let gain = studio.add_wired(noot_test_plugin::vst3::GAIN_ID);
    studio.run(Action::AddLink { from: sine, to: gain });
    studio.run(Action::AddPattern(sine));
    studio.run(Action::ShowTab(Tab::Pattern));
    studio.run(Action::EnterNote(9));
    studio.run(Action::Stop);
    studio.settle();
    studio.run(Action::Play);
    studio.settle();
    assert!(peak(&studio.sound(1024)) > 0.1, "the sine is heard through the gain");

    set(&mut studio, gain, LATER_ONCE_IT_RUNS, 1.0);
    a_moment(&mut studio);
    // A gain that has just been started gives nothing for its first frames. One that is started
    // again each time it asks would do so without end, with such a gap each time.
    let sound: Vec<f32> = (0..8).flat_map(|_| studio.sound(1024)).collect();
    let gaps = sound.chunks(16).filter(|part| part.iter().all(|x| *x == 0.0)).count();
    assert_eq!(gaps, 0, "the sound goes on through it");
    assert!(!studio.app.failed(gain) && studio.app.plugin_problem(gain).is_none());
}

#[test]
fn a_plugin_whose_file_has_gone_is_missed_when_it_is_looked_for_again() {
    let mut studio = studio();
    let sine = plays(&mut studio);
    std::fs::remove_file(studio.folder.join("plugins/test.clap")).unwrap();
    studio.run(Action::RescanPlugins);
    studio.app.wait();
    assert_eq!(studio.app.status, "Found 5 plugins");
    assert_eq!(studio.app.missing_kinds(), ["clap:test.sine"]);
    assert!(studio.app.doc().module(sine).is_some(), "the module stays in the project");
    assert_eq!(studio.app.plugin_files().count(), 2);
}

/// An LV2 plugin need not say that what it keeps has changed.
#[test]
fn an_lv2_plugin_is_asked_for_what_it_keeps_at_each_save() {
    let mut studio = studio();
    let sine = studio.add_wired("lv2:urn:noot-test:sine");
    a_moment(&mut studio);
    let state = |studio: &Studio| studio.app.doc().module(sine).unwrap().state.clone();
    assert_eq!(state(&studio), None);
    let file = studio.folder.join("Two formats.noot");
    studio.run(Action::SaveAs(file.clone()));
    studio.app.wait();
    let kept = state(&studio).expect("it was asked");
    assert!(!studio.app.dirty(), "and what it keeps is in the file");

    let mut next = Studio::in_folder(studio.folder.clone());
    with_plugins(&mut next);
    next.run(Action::Open(file));
    next.app.wait();
    assert_eq!(state(&next).unwrap().hash, kept.hash);
    assert!(next.app.missing_kinds().is_empty());
}

#[test]
fn a_project_with_plugins_of_all_three_formats_plays_and_opens_again_as_it_was() {
    const KINDS: [&str; 3] = ["clap:test.sine", "lv2:urn:noot-test:sine", noot_test_plugin::vst3::SINE_ID];
    const OCTAVE_UP: usize = 2;
    // A pattern for each, with the A of 440 Hz. Their buttons put them an octave up.
    let mut studio = studio();
    let mut plugins = Vec::new();
    for kind in KINDS {
        let plugin = studio.add_wired(kind);
        studio.run(Action::AddPattern(plugin));
        studio.run(Action::ShowTab(Tab::Pattern));
        studio.run(Action::EnterNote(9));
        a_moment(&mut studio);
        set(&mut studio, plugin, OCTAVE_UP, 1.0);
        plugins.push(plugin);
    }
    a_moment(&mut studio);
    std::thread::sleep(Duration::from_millis(50));
    a_moment(&mut studio);
    let file = studio.folder.join("Three formats.noot");
    studio.run(Action::SaveAs(file.clone()));
    studio.app.wait();

    let mut next = Studio::in_folder(studio.folder.clone());
    with_plugins(&mut next);
    next.run(Action::Open(file));
    next.app.wait();
    assert!(next.app.missing_kinds().is_empty());
    for plugin in plugins {
        next.run(Action::Toggle(plugin, Flag::Solo));
        a_moment(&mut next);
        assert_eq!((next.app.plugin_problem(plugin), pitch(&mut next).round()), (None, 880.0), "{plugin:?}");
        next.run(Action::Toggle(plugin, Flag::Solo));
    }
}
