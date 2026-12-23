//! The LV2 adapter, tried with the plugins of the `test-plugin` crate in a real engine.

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

fn folder(test: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("lv2").join(test);
    let _ = std::fs::remove_dir_all(&folder);
    folder
}

/// The modules of the test plugins: the gain, and the sine.
fn modules(test: &str) -> [&'static ModuleTable; 2] {
    let folder = folder(test);
    noot_test_plugin::lv2::copy_to(&folder);
    let found = scan::look(std::slice::from_ref(&folder), &folder.join("cache.json"), false, &scan::describe);
    let modules: Vec<_> = found[0].modules().collect();
    modules.try_into().unwrap_or_else(|_| panic!("{:?}", found[0].plugins))
}

#[test]
fn what_a_plugin_is_like_is_read_from_its_text_files() {
    let [gain, sine] = modules("descriptors");
    let d = sine.descriptor;
    assert_eq!((d.id.as_str(), d.name.as_str()), ("lv2:urn:noot-test:sine", "Test sine"));
    let ports = |ports: &[noot_module_api::Port]| ports.iter().map(|p| p.name.as_str().to_string()).collect::<Vec<_>>();
    assert_eq!(ports(d.outputs.as_slice()), ["Sound"], "the two channels are one stereo port");
    let params: Vec<(&str, f32, f32, f32)> =
        d.params.as_slice().iter().map(|p| (p.name.as_str(), p.min, p.max, p.default)).collect();
    assert_eq!(params, [("Level", 0.0, 1.0, 0.5), ("Shape", 0.0, 1.0, 0.0), ("Octave up", 0.0, 1.0, 0.0)]);
    let labels: Vec<&str> = d.params.as_slice()[SHAPE].labels.as_slice().iter().map(|label| label.as_str()).collect();
    assert_eq!(labels, ["Sine", "Square"], "in the order of their values");
    assert_eq!((sine.listing.group, gain.listing.group), (group::SOURCE, group::DRIVE));
    assert_eq!(noot_plugins::origin(sine).unwrap().1, "Noot tests");

    let d = gain.descriptor;
    assert_eq!(
        (ports(d.inputs.as_slice()), ports(d.outputs.as_slice())),
        (vec!["Sound in".into()], vec!["Sound out".into()])
    );
    let params: Vec<&str> = d.params.as_slice().iter().map(|p| p.name.as_str()).collect();
    assert_eq!(params, ["Gain", "Follows"], "without those that the program sets, or that are not to be shown");
}

#[test]
fn a_plugin_that_needs_what_the_program_does_not_have_is_not_used_and_says_what_it_is() {
    let folder = folder("needs");
    let bundle = noot_test_plugin::lv2::copy_to(&folder);
    let about = std::fs::read_to_string(bundle.join("test.ttl")).unwrap();
    std::fs::write(bundle.join("test.ttl"), about.replace("urid:map ;", "urid:map , <urn:from-the-future> ;")).unwrap();
    let names =
        |found: Vec<scan::PluginFile>| found[0].modules().map(|m| m.descriptor.name.as_str()).collect::<Vec<_>>();
    let look = || scan::look(std::slice::from_ref(&folder), &folder.join("cache.json"), true, &scan::describe);
    assert_eq!(names(look()), ["Test sine"], "the other plugin of the bundle is used");

    let about = about.replace("urid:map", "<urn:from-the-future>");
    std::fs::write(bundle.join("test.ttl"), about).unwrap();
    let why = look()[0].plugins.clone().unwrap_err();
    assert!(why.ends_with("it needs urn:from-the-future, which this program does not have"), "{why}");
}

#[test]
fn a_plugin_plays_notes_and_its_settings_reach_it() {
    let [_, plugin] = modules("notes");
    let mut rig = Rig::new(&[plugin]);
    let sine = sine(&mut rig, plugin, 69);
    rig.controller.play(0);
    let sound = rig.hear(48_000);
    assert!((pitch(&sound) - 440.0).abs() < 2.0, "{}", pitch(&sound));
    assert!((loudest(&sound) - 0.5).abs() < 0.01);

    rig.edit(|e| e.change_module(sine, |m| (m.params[LEVEL], m.params[SHAPE]) = (0.25, 1.0))).unwrap();
    rig.hear(4096);
    let sound = rig.hear(4096);
    let at_the_top = sound.iter().filter(|s| (s.abs() - 0.25).abs() < 1e-3).count();
    assert!(at_the_top > 4000, "it is square, at a quarter: {at_the_top}");
    assert_eq!(rig.plugin(sine).text(LEVEL, 0.25).as_deref(), Some("0.25 %"), "with its unit");

    rig.controller.stop();
    rig.hear(4096);
    assert_eq!(loudest(&rig.hear(4096)), 0.0);
}

/// The button has the worker thread of the plugin work out the next octave.
#[test]
fn a_button_is_let_go_again_and_what_it_has_done_is_kept_as_the_state() {
    let [_, plugin] = modules("state");
    let mut rig = Rig::new(&[plugin]);
    let sine = sine(&mut rig, plugin, 69);
    rig.controller.play(0);
    rig.hear(4096);
    assert!(!rig.plugin(sine).has_more_to_keep());
    rig.edit(|e| e.change_module(sine, |m| m.params[OCTAVE_UP] = 1.0)).unwrap();
    // The worker is a thread of its own. Each turn gives it a moment to be run.
    let up = |rig: &mut Rig| {
        std::thread::sleep(std::time::Duration::from_millis(1));
        (pitch(&rig.hear(4800)) - 880.0).abs() < 12.0
    };
    assert!((0..200).any(|_| up(&mut rig)), "the worker had two hundred turns");
    assert_eq!(rig.plugin(sine).moved(), [(OCTAVE_UP, 0.0)]);
    assert!(rig.plugin(sine).has_more_to_keep(), "it says so itself");

    let kept = unsafe { rig.controller.instance(sine).unwrap().save() }.unwrap();
    assert_eq!(kept, unsafe { rig.controller.instance(sine).unwrap().save() }.unwrap(), "the same each time");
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
fn an_effect_with_one_channel_is_heard_on_both_sides_and_says_how_late_it_is() {
    let [gain, sine] = modules("gain");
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
        e.change_module(effect, |m| m.params[GAIN] = 0.5).unwrap();
        effect
    });
    rig.hear(9600);
    let sound = noot_engine::offline::render(&mut rig.engine, 9600, 256);
    let side = |side: usize| loudest(&sound.iter().skip(side).step_by(2).copied().collect::<Vec<_>>());
    assert!((side(0) - dry / 2.0).abs() < 0.01 && (side(1) - side(0)).abs() < 1e-6, "{} {}", side(0), side(1));
    let instance = noot_module_api::host::Instance::new(gain, RATE, 256).unwrap();
    assert_eq!(instance.latency(), noot_test_plugin::LATE);

    // At 60 beats a minute the gain of the plugin is half of what it is at 120, however the
    // plugin is told the tempo.
    rig.edit(|e| e.set_project("Plugins", 60.0));
    for told in [1.0, 2.0] {
        rig.edit(|e| e.change_module(effect, |m| m.params[FOLLOWS] = told)).unwrap();
        rig.hear(9600);
        let halved = loudest(&rig.hear(9600));
        assert!((halved - dry / 4.0).abs() < 0.01, "{told}: {halved}");
    }
}

#[test]
fn a_note_between_two_keys_is_played_there_with_a_bend_of_its_channel() {
    let [_, plugin] = modules("bend");
    let mut rig = Rig::new(&[plugin]);
    sine_of(&mut rig, plugin, 69, Some(50));
    rig.controller.play(0);
    let pitch = pitch(&rig.hear(96_000));
    assert!((pitch - 440.0 * 2f64.powf(0.5 / 12.0)).abs() < 1.0, "{pitch}");
}

#[test]
fn the_window_of_a_plugin_moves_its_settings_and_is_told_where_they_are() {
    let [gain, plugin] = modules("window");
    let mut rig = Rig::new(&[gain, plugin]);
    let sine = sine(&mut rig, plugin, 69);
    rig.hear(1024);
    assert!(rig.plugin(sine).has_window() && !rig.plugin(sine).window_is_open());
    rig.plugin(sine).open_window("Test sine").unwrap();
    let sound = rig.hear(48_000);
    assert!((loudest(&sound) - 0.25).abs() < 0.01, "the window has turned it down: {}", loudest(&sound));
    assert!((pitch(&sound) - 329.6).abs() < 2.0, "and plays a note: {}", pitch(&sound));
    assert_eq!(rig.plugin(sine).moved(), [(LEVEL, 0.25)]);

    rig.edit(|e| e.change_module(sine, |m| m.params[LEVEL] = 0.25)).unwrap();
    rig.hear(24_000);
    assert!(rig.plugin(sine).window_is_open());
    rig.edit(|e| e.change_module(sine, |m| m.params[LEVEL] = 0.75)).unwrap();
    rig.hear(1024);
    rig.hear(1024);
    assert!(!rig.plugin(sine).window_is_open(), "it closes at 0.75, so it was told");

    let effect = rig.edit(|e| add(e, gain));
    rig.hear(1024);
    assert!(!rig.plugin(effect).has_window());
}
