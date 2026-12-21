//! Plugins in a process of their own, tried with the plugins of the `test-plugin` crate in a
//! real engine.

mod common;

use common::*;
use noot_core::Sample;
use noot_doc::{Id, LinkKind, SampleRef};
use noot_module_api::ModuleTable;
use noot_plugins::{bridge, scan};
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};

const LEVEL: usize = 0;
const OCTAVE_UP: usize = 2;
const CRASH: usize = 2;

/// Which plugins are apart holds for the whole program, so the tests take turns.
static TURN: Mutex<()> = Mutex::new(());

/// The modules of the test plugins of all three formats.
fn modules(test: &str) -> (MutexGuard<'static, ()>, Vec<&'static ModuleTable>) {
    let turn = TURN.lock().unwrap_or_else(|broken| broken.into_inner());
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("bridge").join(test);
    let _ = std::fs::remove_dir_all(&folder);
    noot_test_plugin::copy_to(&folder);
    noot_test_plugin::lv2::copy_to(&folder);
    noot_test_plugin::vst3::copy_to(&folder);
    let found = scan::look(std::slice::from_ref(&folder), &folder.join("cache.json"), false, &scan::describe);
    let modules: Vec<&'static ModuleTable> = found.iter().flat_map(|file| file.modules()).collect();
    bridge::set_host(Path::new(env!("CARGO_BIN_EXE_host-plugin")));
    apart(&modules);
    (turn, modules)
}

fn apart(modules: &[&ModuleTable]) {
    bridge::run_apart(&modules.iter().map(|module| module.descriptor.id.as_str().to_string()).collect::<Vec<_>>());
}

fn find(modules: &[&'static ModuleTable], id: &str) -> &'static ModuleTable {
    modules.iter().find(|module| module.descriptor.id.as_str() == id).unwrap()
}

/// Puts an effect between the first module and the output.
fn put_between(rig: &mut Rig, source: Id, effect: &'static ModuleTable) -> Id {
    rig.edit(|e| {
        let added = add(e, effect);
        let out = e.doc().modules.iter().find(|m| m.kind == "noot.out").unwrap().id;
        let direct = e.doc().links[0].id;
        e.remove_link(direct).unwrap();
        e.add_link(LinkKind::Audio, (source, 0), (added, 0)).unwrap();
        e.add_link(LinkKind::Audio, (added, 0), (out, 0)).unwrap();
        added
    })
}

#[test]
fn a_plugin_sounds_the_same_in_a_process_of_its_own() {
    let (_turn, modules) = modules("same");
    let sines = ["clap:test.sine", "lv2:urn:noot-test:sine", noot_test_plugin::vst3::SINE_ID];
    let gains = modules.iter().filter(|module| module.descriptor.name.as_str() == "Test gain");
    for (sine, gain) in sines.iter().zip(gains) {
        let sine = find(&modules, sine);
        let sound = |apart_too: &[&ModuleTable]| {
            apart(apart_too);
            let mut rig = Rig::new(&[sine, gain]);
            let source = sine_of(&mut rig, sine, 69, Some(30));
            let effect = put_between(&mut rig, source, gain);
            rig.controller.play(0);
            let mut sound = rig.hear(9600);
            rig.edit(|e| e.change_module(source, |m| m.params[LEVEL] = 0.25)).unwrap();
            rig.edit(|e| e.change_module(effect, |m| m.params[0] = 0.25)).unwrap();
            sound.extend(rig.hear(9600));
            (sound, rig.controller.made_up())
        };
        let (here, there) = (sound(&[]), sound(&[sine, gain]));
        assert!(loudest(&here.0) > 0.4);
        assert!(here == there, "{}", sine.descriptor.id.as_str());
    }
}

#[test]
fn its_words_its_moves_and_what_it_keeps_come_over_from_the_other_process() {
    let (_turn, modules) = modules("words");
    let plugin = find(&modules, noot_test_plugin::vst3::SINE_ID);
    let mut rig = Rig::new(&[plugin]);
    let sine = sine(&mut rig, plugin, 69);
    rig.controller.play(0);
    rig.hear(4096);
    assert_eq!(rig.plugin(sine).failed(), None);
    assert_eq!(rig.plugin(sine).text(LEVEL, 0.25).as_deref(), Some("25 %"));
    assert!(rig.plugin(sine).has_window());
    assert_eq!(rig.plugin(sine).open_window("").unwrap_err(), "it has no window");
    assert!(!rig.plugin(sine).has_window());

    rig.edit(|e| e.change_module(sine, |m| m.params[OCTAVE_UP] = 1.0)).unwrap();
    let moved = (0..500).find_map(|_| {
        std::thread::sleep(std::time::Duration::from_millis(2));
        rig.hear(64);
        Some(rig.plugin(sine).moved()).filter(|moved| !moved.is_empty())
    });
    assert_eq!(moved.as_deref(), Some(&[(OCTAVE_UP, 0.0)][..]), "the button is let go");
    rig.edit(|e| e.change_module(sine, |m| m.params[OCTAVE_UP] = 0.0)).unwrap();
    let kept = unsafe { rig.controller.instance(sine).unwrap().save() }.unwrap();

    let mut next = Rig::new(&[plugin]);
    next.samples
        .insert("state".into(), Arc::new(Sample { channels: 0, rate: 0.0, bits: 8, data: vec![], state: kept }));
    let other = common::sine(&mut next, plugin, 69);
    let state = Some(SampleRef { hash: "state".into(), name: "state".into(), ..Default::default() });
    next.edit(|e| e.change_module(other, |m| m.state = state)).unwrap();
    next.controller.play(0);
    let pitch = pitch(&next.hear(48_000));
    assert!((pitch - 880.0).abs() < 3.0, "an octave up: {pitch}");
}

#[test]
fn the_window_of_a_plugin_in_another_process_opens_there_and_moves_its_settings_here() {
    let (_turn, modules) = modules("window");
    let plugin = find(&modules, "lv2:urn:noot-test:sine");
    let mut rig = Rig::new(&[plugin]);
    let sine = sine(&mut rig, plugin, 69);
    rig.hear(1024);
    rig.plugin(sine).open_window("Test sine").unwrap();
    assert!(rig.plugin(sine).window_is_open());
    rig.hear(1024);
    let moved = (0..500).find_map(|_| {
        std::thread::sleep(std::time::Duration::from_millis(2));
        rig.hear(64);
        Some(rig.plugin(sine).moved()).filter(|moved| !moved.is_empty())
    });
    assert_eq!(moved.as_deref(), Some(&[(LEVEL, 0.25)][..]));
    rig.plugin(sine).close_window();
    assert!(!rig.plugin(sine).window_is_open());
}

#[test]
fn a_process_that_crashes_takes_only_its_plugin_with_it() {
    let (_turn, modules) = modules("crash");
    let (sine_plugin, gain) = (find(&modules, "clap:test.sine"), find(&modules, "clap:test.gain"));
    let mut rig = Rig::new(&[sine_plugin, gain]);
    sine(&mut rig, sine_plugin, 69);
    let crashes = rig.edit(|e| add(e, gain));
    rig.controller.play(0);
    rig.hear(4096);
    assert_eq!(rig.plugin(crashes).failed(), None);
    rig.edit(|e| e.change_module(crashes, |m| m.params[CRASH] = 1.0)).unwrap();
    assert!((loudest(&rig.hear(48_000)) - 0.5).abs() < 0.01, "the sine is heard all along");
    rig.hear(64);
    assert!(rig.plugin(crashes).has_crashed());
    assert_eq!(rig.plugin(crashes).text(0, 1.0), None);

    let next = rig.edit(|e| add(e, gain));
    rig.hear(4096);
    assert_eq!(rig.plugin(next).failed(), None, "another one of the same kind works");
}

#[test]
fn a_process_that_is_ended_by_something_else_counts_as_crashed() {
    let (_turn, modules) = modules("ended");
    let gain = find(&modules, "clap:test.gain");
    let mut rig = Rig::new(&[gain]);
    let ended = rig.edit(|e| add(e, gain));
    rig.hear(4096);
    assert_eq!(rig.plugin(ended).failed(), None);
    let own = std::fs::read_to_string(format!("/proc/self/task/{}/children", unsafe { libc::gettid() })).unwrap();
    let own: Vec<i32> = own.split_whitespace().map(|id| id.parse().unwrap()).collect();
    assert_eq!(own.len(), 1);
    unsafe { libc::kill(own[0], libc::SIGKILL) };
    let told = (0..500).any(|_| {
        std::thread::sleep(std::time::Duration::from_millis(2));
        noot_plugins::idle();
        rig.plugin(ended).has_crashed()
    });
    assert!(told);
    assert_eq!(rig.plugin(ended).failed().as_deref(), Some("it has crashed"));
}
