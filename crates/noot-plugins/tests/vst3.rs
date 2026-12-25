//! The VST3 adapter, tried with the plugins of the `test-plugin` crate in a real engine.

mod common;

use common::*;
use noot_core::Sample;
use noot_doc::{LinkKind, SampleRef};
use noot_module_api::{ModuleTable, group};
use noot_plugins::scan;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const LEVEL: usize = 0;
const SHAPE: usize = 1;
const OCTAVE_UP: usize = 2;
const GAIN: usize = 0;
const FOLLOWS: usize = 1;
const LATER: usize = 2;

fn folder(test: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("vst3").join(test);
    let _ = std::fs::remove_dir_all(&folder);
    folder
}

/// The modules of the test plugins: the sine, the one with wheels, and the gain.
fn modules(test: &str) -> [&'static ModuleTable; 3] {
    let folder = folder(test);
    noot_test_plugin::vst3::copy_to(&folder);
    let found = scan::look(std::slice::from_ref(&folder), &folder.join("cache.json"), false, &scan::describe);
    let modules: Vec<_> = found[0].modules().collect();
    modules.try_into().unwrap_or_else(|_| panic!("{:?}", found[0].plugins))
}

#[test]
fn a_plugin_is_a_module_with_its_ports_and_its_settings() {
    let [sine, wheel, gain] = modules("descriptors");
    let d = sine.descriptor;
    assert_eq!((d.id.as_str(), d.name.as_str()), (noot_test_plugin::vst3::SINE_ID, "Test sine"));
    let names = |ports: &[noot_module_api::Port]| ports.iter().map(|p| p.name.as_str()).collect::<Vec<_>>();
    assert_eq!((names(d.inputs.as_slice()), names(d.outputs.as_slice())), (vec![], vec!["Sound"]));
    let params = |module: &ModuleTable| -> Vec<(&str, f32, f32, f32)> {
        module.descriptor.params.as_slice().iter().map(|p| (p.name.as_str(), p.min, p.max, p.default)).collect()
    };
    assert_eq!(params(sine), [("Level", 0.0, 1.0, 0.5), ("Shape", 0.0, 2.0, 0.0), ("Octave up", 0.0, 1.0, 0.0)]);
    assert_eq!(params(wheel), params(sine), "its wheels are hidden");
    let labels: Vec<&str> = d.params.as_slice()[SHAPE].labels.as_slice().iter().map(|label| label.as_str()).collect();
    assert_eq!(labels, ["Sine", "Triangle", "Square"]);
    assert_eq!((sine.listing.group, gain.listing.group), (group::SOURCE, group::DRIVE));
    assert_eq!(noot_plugins::origin(sine).unwrap().1, "Noot tests");
    let d = gain.descriptor;
    assert_eq!((names(d.inputs.as_slice()), names(d.outputs.as_slice())), (vec!["Sound in"], vec!["Sound out"]));
}

/// This test is built for Windows only. On Linux it runs under Wine: see "For Windows" in the
/// README.
#[cfg(windows)]
#[test]
fn on_windows_a_plugin_is_also_found_as_one_file_with_no_folder_around_it() {
    let folder = folder("one-file");
    let bundle = noot_test_plugin::vst3::copy_to(&folder.join("made"));
    let plugins = folder.join("plugins");
    std::fs::create_dir_all(&plugins).unwrap();
    std::fs::copy(noot_test_plugin::vst3::library_in(&bundle), plugins.join("single.vst3")).unwrap();
    let found = scan::look(std::slice::from_ref(&plugins), &folder.join("cache.json"), false, &scan::describe);
    let names: Vec<&str> = found[0].modules().map(|module| module.descriptor.name.as_str()).collect();
    assert_eq!(names, ["Test sine", "Test wheel", "Test gain"], "{:?}", found[0].plugins);
}

#[test]
fn a_new_module_is_set_as_a_new_plugin_is_whatever_the_plugin_gives_as_its_defaults() {
    // The gain says that its default is 0, as some real plugins say of every setting. A new
    // gain is at a half. With the settings at what it says, a new module would be silent.
    let [_, _, gain] = modules("defaults");
    assert_eq!(gain.descriptor.params.as_slice()[GAIN].default, 0.5);
}

#[test]
fn a_bundle_without_a_library_for_this_computer_is_no_plugin_file_and_a_broken_one_says_why() {
    let folder = folder("broken");
    let bundle = noot_test_plugin::vst3::copy_to(&folder);
    let look = || scan::look(std::slice::from_ref(&folder), &folder.join("cache.json"), false, &scan::describe);
    let library = noot_test_plugin::vst3::library_in(&bundle);
    std::fs::write(&library, "no library").unwrap();
    let why = look()[0].plugins.clone().unwrap_err();
    assert!(why.starts_with("not a plugin file"), "{why}");
    std::fs::rename(library.parent().unwrap(), bundle.join("Contents/other-computer")).unwrap();
    assert_eq!(look(), []);
}

#[test]
fn a_plugin_plays_notes_and_its_settings_reach_it() {
    let [plugin, ..] = modules("notes");
    let mut rig = Rig::new(&[plugin]);
    let sine = sine(&mut rig, plugin, 69);
    rig.controller.play(0);
    let sound = rig.hear(48_000);
    assert!((pitch(&sound) - 440.0).abs() < 2.0, "{}", pitch(&sound));
    assert!((loudest(&sound) - 0.5).abs() < 0.01);

    rig.edit(|e| e.change_module(sine, |m| (m.params[LEVEL], m.params[SHAPE]) = (0.25, 2.0))).unwrap();
    rig.hear(4096);
    let sound = rig.hear(4096);
    let at_the_top = sound.iter().filter(|s| (s.abs() - 0.25).abs() < 1e-3).count();
    assert!(at_the_top > 4000, "it is square, at a quarter: {at_the_top}");
    assert_eq!(rig.plugin(sine).text(LEVEL, 0.25).as_deref(), Some("25 %"), "with its unit");
    assert_eq!(rig.plugin(sine).text(SHAPE, 1.0).as_deref(), Some("Triangle"));
    assert!(rig.plugin(sine).moved().is_empty(), "it has moved nothing by itself");

    rig.controller.stop();
    rig.hear(4096);
    assert_eq!(loudest(&rig.hear(4096)), 0.0);
}

#[test]
fn a_note_between_two_keys_is_tuned_by_an_expression_or_else_by_the_wheel_of_its_channel() {
    let [expression, wheel, _] = modules("bend");
    for plugin in [expression, wheel] {
        let mut rig = Rig::new(&[plugin]);
        sine_of(&mut rig, plugin, 69, Some(50));
        rig.controller.play(0);
        let pitch = pitch(&rig.hear(96_000));
        assert!((pitch - 440.0 * 2f64.powf(0.5 / 12.0)).abs() < 1.0, "{}: {pitch}", plugin.descriptor.name.as_str());
    }
}

/// The button has the panel send the sound a message.
#[test]
fn the_parts_talk_to_each_other_and_what_comes_of_it_is_kept_as_the_state() {
    let [plugin, ..] = modules("state");
    let mut rig = Rig::new(&[plugin]);
    let sine = sine(&mut rig, plugin, 69);
    rig.controller.play(0);
    rig.hear(4096);
    assert!(!rig.plugin(sine).has_more_to_keep());
    rig.edit(|e| e.change_module(sine, |m| m.params[OCTAVE_UP] = 1.0)).unwrap();
    let moved = (0..500).find_map(|_| {
        std::thread::sleep(std::time::Duration::from_millis(2));
        rig.hear(64);
        Some(rig.plugin(sine).moved()).filter(|moved| !moved.is_empty())
    });
    assert_eq!(moved.as_deref(), Some(&[(OCTAVE_UP, 0.0)][..]), "the panel has let go of it");
    assert!(rig.plugin(sine).has_more_to_keep());
    // The project follows, as it does in the program.
    rig.edit(|e| e.change_module(sine, |m| m.params[OCTAVE_UP] = 0.0)).unwrap();
    let sound = rig.hear(48_000);
    assert!((pitch(&sound) - 880.0).abs() < 3.0, "{}", pitch(&sound));

    let kept = unsafe { rig.controller.instance(sine).unwrap().save() }.unwrap();
    let mut next = Rig::new(&[plugin]);
    next.samples
        .insert("state".into(), Arc::new(Sample { channels: 0, rate: 0.0, bits: 8, data: vec![], state: kept }));
    let other = common::sine(&mut next, plugin, 69);
    let state = Some(SampleRef { hash: "state".into(), name: "state".into(), ..Default::default() });
    next.edit(|e| e.change_module(other, |m| m.state = state)).unwrap();
    next.controller.play(0);
    let pitch = pitch(&next.hear(48_000));
    assert!((pitch - 880.0).abs() < 3.0, "{pitch}");
}

#[test]
fn a_plugin_without_a_window_says_so_once_it_is_asked_to_open_it() {
    let [plugin, ..] = modules("window");
    let mut rig = Rig::new(&[plugin]);
    let sine = sine(&mut rig, plugin, 69);
    assert!(rig.plugin(sine).has_window());
    assert_eq!(rig.plugin(sine).open_window("Test sine").unwrap_err(), "it has no window");
    assert!(!rig.plugin(sine).has_window() && !rig.plugin(sine).window_is_open());
}

#[test]
fn an_effect_with_one_channel_is_heard_on_both_sides_and_can_move_its_own_setting() {
    let [sine, _, gain] = modules("gain");
    let mut rig = Rig::new(&[gain, sine]);
    let source = common::sine(&mut rig, sine, 69);
    rig.controller.play(0);
    let dry = loudest(&rig.hear(9600));
    let effect = rig.edit(|e| {
        let effect = add(e, gain);
        let out = e.doc().modules.iter().find(|m| m.kind == "noot.out").unwrap().id;
        let direct = e.doc().links[0].id;
        e.remove_link(direct).unwrap();
        e.add_link(LinkKind::Audio, (source, 0), (effect, 0)).unwrap();
        e.add_link(LinkKind::Audio, (effect, 0), (out, 0)).unwrap();
        e.change_module(effect, |m| m.params[GAIN] = 0.25).unwrap();
        effect
    });
    rig.hear(9600);
    let sound = noot_engine::offline::render(&mut rig.engine, 9600, 256);
    let side = |side: usize| loudest(&sound.iter().skip(side).step_by(2).copied().collect::<Vec<_>>());
    assert!((side(0) - dry / 2.0).abs() < 0.01 && (side(1) - side(0)).abs() < 1e-6, "{} {}", side(0), side(1));

    // At 60 beats a minute the gain of the plugin is half of what it is at 120.
    rig.edit(|e| e.set_project("Plugins", 60.0));
    rig.edit(|e| e.change_module(effect, |m| m.params[FOLLOWS] = 1.0)).unwrap();
    rig.hear(9600);
    let halved = loudest(&rig.hear(9600));
    assert!((halved - dry / 4.0).abs() < 0.01, "{halved}");

    assert!(rig.plugin(effect).moved().is_empty());
    rig.edit(|e| e.change_module(effect, |m| m.params[GAIN] = 1.0)).unwrap();
    rig.hear(1024);
    assert_eq!(rig.plugin(effect).moved(), [(GAIN, 0.5)], "it does not go as high as that");
}

#[test]
fn a_plugin_is_handed_what_it_kept_before_it_is_started_and_does_not_ask_to_be_started_again() {
    use noot_module_api::host::Instance;
    let [.., gain] = modules("kept-later");
    // What a gain keeps that has been made later: the length of its own part, that part, and
    // nothing for its panel.
    let kept: Vec<u8> = [8u64.to_le_bytes(), 1f64.to_le_bytes()].concat();
    let asks_to_start_again = |instance: &Instance| {
        noot_plugins::idle();
        let handle = instance.handle();
        unsafe { noot_plugins::live(handle.table, handle.ptr) }.unwrap().wants_to_restart()
    };
    let instance = Instance::with(gain, RATE, 256, Some(&kept)).unwrap();
    assert_eq!(instance.latency(), 2 * noot_test_plugin::LATE, "as late as what it kept makes it");
    assert!(!asks_to_start_again(&instance));

    // Handed the same once it runs, it has to be started again to be that late. A plugin that
    // had just been started again for this would ask again, without end.
    let instance = Instance::new(gain, RATE, 256).unwrap();
    assert!(unsafe { instance.handle().load(&kept) });
    assert!(asks_to_start_again(&instance));
}

#[test]
fn a_plugin_that_is_later_than_before_has_to_be_started_again() {
    let [.., gain] = modules("later");
    let instance = noot_module_api::host::Instance::new(gain, RATE, 256).unwrap();
    assert_eq!(instance.latency(), noot_test_plugin::LATE);
    let mut rig = Rig::new(&[gain]);
    let effect = rig.edit(|e| add(e, gain));
    rig.hear(1024);
    assert!(!rig.plugin(effect).wants_to_restart());
    rig.edit(|e| e.change_module(effect, |m| m.params[LATER] = 1.0)).unwrap();
    rig.hear(1024);
    assert_eq!(rig.plugin(effect).has_become_late(), Some(2 * noot_test_plugin::LATE as u32));
    assert!(rig.plugin(effect).wants_to_restart());
    assert!(!rig.plugin(effect).wants_to_restart(), "it asked once");
}
