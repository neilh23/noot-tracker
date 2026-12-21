//! The LADSPA adapter, tried with the plugins of the `test-plugin` crate in a real engine.

mod common;

use common::*;
use noot_doc::{Id, LinkKind};
use noot_module_api::{ModuleTable, group};
use noot_plugins::scan;
use std::path::{Path, PathBuf};

/// The settings of `gain`, and those of `says`.
const GAIN: usize = 0;
const MUTE: usize = 1;
const CUTOFF: usize = 0;
const STEPS: usize = 1;

/// What `says` puts out as it comes: on the left its cutoff, as a share of the frames a
/// second, and on the right an eighth of its steps.
const LEFT: f32 = 0.02;
const RIGHT: f32 = 0.375;

fn folder(test: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("ladspa").join(test);
    let _ = std::fs::remove_dir_all(&folder);
    folder
}

/// The modules of the test plugins, in the order of their file.
fn modules(test: &str) -> [&'static ModuleTable; 6] {
    let folder = folder(test);
    noot_test_plugin::ladspa::copy_to(&folder);
    let found = scan::look(std::slice::from_ref(&folder), &folder.join("cache.json"), false, &scan::describe);
    let modules: Vec<_> = found[0].modules().collect();
    modules.try_into().unwrap_or_else(|_| panic!("{:?}", found[0].plugins))
}

/// A project in which `says` plays into the first input of an effect, and that into the
/// output.
fn through(rig: &mut Rig, says: &ModuleTable, effect: &ModuleTable) -> (Id, Id) {
    rig.edit(|e| {
        let (says, effect) = (add(e, says), add(e, effect));
        let out = e.add_module("noot.out", "Out", vec![0.0], 0, [0.0; 2]);
        e.add_link(LinkKind::Audio, (says, 0), (effect, 0)).unwrap();
        e.add_link(LinkKind::Audio, (effect, 0), (out, 0)).unwrap();
        (says, effect)
    })
}

/// What is heard on the left and on the right once the sound has settled.
fn sides(rig: &mut Rig) -> [f32; 2] {
    rig.hear(9600);
    let sound = noot_engine::offline::render(&mut rig.engine, 256, 256);
    [sound[510], sound[511]]
}

fn close(heard: [f32; 2], wanted: [f32; 2]) -> bool {
    heard.iter().zip(wanted).all(|(heard, wanted)| (heard - wanted).abs() < 1e-4)
}

#[test]
fn what_a_plugin_is_like_is_read_from_the_file_itself() {
    let all = modules("descriptors");
    let about = |module: &ModuleTable| {
        let d = module.descriptor;
        let ports = |ports: &[noot_module_api::Port]| ports.iter().map(|p| p.name.as_str()).collect::<Vec<_>>();
        (d.id.as_str(), d.name.as_str(), ports(d.inputs.as_slice()), ports(d.outputs.as_slice()))
    };
    // Two ports that are a left and a right are one port of the module. The plugin that gives
    // no sound is not there.
    assert_eq!(
        all.map(about),
        [
            ("ladspa:noot_test:gain", "Test gain", vec!["Input"], vec!["Output"]),
            ("ladspa:noot_test:swap", "Test swap", vec!["In"], vec!["Out"]),
            ("ladspa:noot_test:says", "Test says", vec![], vec!["Out"]),
            ("ladspa:noot_test:sum", "Test sum", vec!["A", "B"], vec!["Sum"]),
            ("ladspa:noot_test:split", "Test split", vec!["Input"], vec!["Out"]),
            ("ladspa:noot_test:both", "Test both", vec!["In"], vec!["Both"]),
        ]
    );
    let [gain, _, says, ..] = all;
    assert_eq!((says.listing.group, gain.listing.group), (group::SOURCE, group::UNSAID));
    assert_eq!(noot_plugins::origin(gain).unwrap().1, "Noot tests");

    // A setting for each number that the plugin takes, and none for one that it gives.
    let settings = |module: &ModuleTable| {
        let labels = |p: &noot_module_api::Param| p.labels.as_slice().iter().map(|label| label.as_str()).collect();
        let setting = |p: &noot_module_api::Param| (p.name.as_str(), p.min, p.max, p.default, labels(p));
        module.descriptor.params.as_slice().iter().map(setting).collect::<Vec<(_, _, _, _, Vec<&str>)>>()
    };
    assert_eq!(settings(gain), [("Gain", 0.0, 2.0, 1.0, vec![]), ("Mute", 0.0, 1.0, 0.0, vec!["Off", "On"])]);
    // A frequency is a share of the frames a second, half way along a curve of pitch. A whole
    // number of a few values is a switch, here a quarter of the way up from 1 to 8.
    let [(cutoff, low, high, usual, _), steps] = &settings(says)[..] else { panic!() };
    assert_eq!((*cutoff, *low, *high), ("Cutoff", 0.001, 0.4));
    assert!((usual - LEFT).abs() < 1e-6, "{usual}");
    assert_eq!(*steps, ("Steps", 0.0, 7.0, 2.0, vec!["1", "2", "3", "4", "5", "6", "7", "8"]));
}

#[test]
fn only_a_library_that_has_ladspa_plugins_is_taken_for_one() {
    let folder = folder("files");
    let plugin = noot_test_plugin::ladspa::copy_to(&folder);
    std::fs::write(folder.join("ladspa").join("other.so"), "a library of another kind").unwrap();
    let found = scan::look(std::slice::from_ref(&folder), &folder.join("cache.json"), false, &scan::describe);
    assert_eq!(found.iter().map(|file| &file.path).collect::<Vec<_>>(), [&plugin]);
}

#[test]
fn a_plugin_with_one_channel_runs_once_for_each_side_and_its_settings_reach_it() {
    let [gain, _, says, ..] = modules("gain");
    let mut rig = Rig::new(&[gain, says]);
    let (source, effect) = through(&mut rig, says, gain);
    rig.controller.play(0);
    assert!(close(sides(&mut rig), [LEFT, RIGHT]), "{:?}", sides(&mut rig));

    rig.edit(|e| e.change_module(effect, |m| m.params[GAIN] = 0.5)).unwrap();
    assert!(close(sides(&mut rig), [LEFT / 2.0, RIGHT / 2.0]), "{:?}", sides(&mut rig));

    // A frequency goes to the plugin in Hz, and a switch as the value of its position.
    rig.edit(|e| {
        e.change_module(source, |m| (m.params[CUTOFF], m.params[STEPS]) = (0.1, 7.0)).unwrap();
        e.change_module(effect, |m| m.params[GAIN] = 1.0).unwrap();
    });
    assert!(close(sides(&mut rig), [0.1, 1.0]), "{:?}", sides(&mut rig));
    assert_eq!(rig.plugin(source).text(CUTOFF, 0.1).as_deref(), Some("4800 Hz"));

    rig.edit(|e| e.change_module(effect, |m| m.params[MUTE] = 1.0)).unwrap();
    assert!(close(sides(&mut rig), [0.0, 0.0]), "{:?}", sides(&mut rig));
}

#[test]
fn the_left_and_the_right_port_of_a_plugin_are_the_two_sides() {
    let [_, swap, says, ..] = modules("swap");
    let mut rig = Rig::new(&[swap, says]);
    through(&mut rig, says, swap);
    rig.controller.play(0);
    assert!(close(sides(&mut rig), [RIGHT, LEFT]), "{:?}", sides(&mut rig));
}

#[test]
fn two_inputs_that_are_not_a_left_and_a_right_are_two_ports_and_each_side_stays_where_it_is() {
    let [_, _, says, sum, ..] = modules("sum");
    let mut rig = Rig::new(&[says, sum]);
    let (source, effect) = through(&mut rig, says, sum);
    rig.controller.play(0);
    assert!(close(sides(&mut rig), [LEFT, RIGHT]), "{:?}", sides(&mut rig));
    rig.edit(|e| e.add_link(LinkKind::Audio, (source, 0), (effect, 1)).map(|_| ())).unwrap();
    assert!(close(sides(&mut rig), [LEFT * 2.0, RIGHT * 2.0]), "{:?}", sides(&mut rig));
}

#[test]
fn one_channel_in_takes_both_sides_together_and_one_channel_out_is_heard_on_both() {
    let [_, _, says, _, split, both] = modules("split");
    let mut rig = Rig::new(&[says, split, both]);
    through(&mut rig, says, split);
    rig.controller.play(0);
    let middle = (LEFT + RIGHT) / 2.0;
    assert!(close(sides(&mut rig), [middle, -middle]), "{:?}", sides(&mut rig));
    let instance = noot_module_api::host::Instance::new(split, RATE, 256).unwrap();
    assert_eq!(instance.latency(), noot_test_plugin::ladspa::LATE, "as the plugin says in its port");

    let mut rig = Rig::new(&[says, split, both]);
    through(&mut rig, says, both);
    rig.controller.play(0);
    assert!(close(sides(&mut rig), [LEFT + RIGHT, LEFT + RIGHT]), "{:?}", sides(&mut rig));
}
