//! The CLAP adapter, tried with the plugins of the `test-plugin` crate in a real engine.

mod common;

use common::*;
use noot_core::Sample;
use noot_doc::{Cell, LinkKind, Note, SampleRef};
use noot_module_api::ModuleTable;
use noot_plugins::{About, Format, Main, scan};
use std::path::Path;
use std::sync::Arc;

/// The modules of the test plugins: the sine, and the gain.
fn modules(test: &str) -> [&'static ModuleTable; 2] {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(test);
    let _ = std::fs::remove_dir_all(&folder);
    noot_test_plugin::copy_to(&folder);
    let found = scan::look(std::slice::from_ref(&folder), &folder.join("cache.json"), false, &scan::describe);
    let modules: Vec<_> = found[0].modules().collect();
    modules.try_into().unwrap_or_else(|_| panic!("{:?}", found[0].plugins))
}

#[test]
fn a_plugin_that_has_other_settings_than_when_it_was_found_does_not_run_and_says_why() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("changed");
    let _ = std::fs::remove_dir_all(&folder);
    noot_test_plugin::copy_to(&folder);
    let cache = folder.join("cache.json");
    let look = || scan::look(std::slice::from_ref(&folder), &cache, false, &scan::describe);
    look();
    // As if every plugin of the file had one setting fewer when it was found than it has now.
    fn one_setting_fewer(found: &mut serde_json::Value) {
        match found {
            serde_json::Value::Object(fields) => {
                if let Some(serde_json::Value::Array(settings)) = fields.get_mut("settings") {
                    settings.pop();
                }
                fields.values_mut().for_each(one_setting_fewer);
            }
            serde_json::Value::Array(all) => all.iter_mut().for_each(one_setting_fewer),
            _ => {}
        }
    }
    let mut found = serde_json::from_str(&std::fs::read_to_string(&cache).unwrap()).unwrap();
    one_setting_fewer(&mut found);
    std::fs::write(&cache, found.to_string()).unwrap();
    let sine = look()[0].modules().next().unwrap();
    assert_eq!(sine.descriptor.params.as_slice().len(), 2, "the module is made from what was found");

    let mut rig = Rig::new(&[sine]);
    let sine = rig.edit(|e| add(e, sine));
    rig.hear(64);
    let why = rig.plugin(sine).failed().expect("it does not run");
    assert_eq!(why, "its file is not as it was when it was found: Look again, on the Settings tab, finds it as it is");
}

#[test]
fn a_plugin_is_a_module_with_its_ports_and_its_settings() {
    let [sine, gain] = modules("descriptors");
    let d = sine.descriptor;
    assert_eq!((d.id.as_str(), d.name.as_str()), ("clap:test.sine", "Test sine"));
    assert_eq!((d.inputs.as_slice().len(), d.outputs.as_slice().len()), (0, 1));
    assert_eq!(sine.listing.group, noot_module_api::group::SOURCE);
    let params: Vec<(&str, f32, f32, f32)> =
        d.params.as_slice().iter().map(|p| (p.name.as_str(), p.min, p.max, p.default)).collect();
    assert_eq!(params, [("Level", 0.0, 1.0, 0.5), ("Shape", 0.0, 1.0, 0.0), ("Octave up", 0.0, 1.0, 0.0)]);
    let labels: Vec<&str> = d.params.as_slice()[1].labels.as_slice().iter().map(|label| label.as_str()).collect();
    assert_eq!(labels, ["Sine", "Square"], "a setting with a few steps is a switch");

    let d = gain.descriptor;
    assert_eq!(
        (d.inputs.as_slice()[0].name.as_str(), d.outputs.as_slice()[0].name.as_str()),
        ("Sound in", "Sound out")
    );
    assert_eq!(gain.listing.group, noot_module_api::group::DRIVE);
    assert_eq!(noot_plugins::origin(gain).unwrap().1, "Noot tests");
}

#[test]
fn a_new_module_is_set_as_a_new_plugin_is_whatever_the_plugin_gives_as_its_defaults() {
    // The gain says that its default is 0, as some real plugins say of every setting. A new
    // gain is at 1. With the settings at what it says, a new module would be silent.
    let [_, gain] = modules("defaults");
    let gain = &gain.descriptor.params.as_slice()[0];
    assert_eq!((gain.name.as_str(), gain.default), ("Gain", 1.0));
}

#[test]
fn a_plugin_plays_the_notes_of_its_pattern_at_their_pitch_and_lets_them_go() {
    let [plugin, _] = modules("notes");
    let mut rig = Rig::new(&[plugin]);
    let sine = sine(&mut rig, plugin, 69);
    assert!(loudest(&rig.hear(4096)) == 0.0, "nothing plays yet");
    rig.controller.play(0);
    let sound = rig.hear(48_000);
    assert!((pitch(&sound) - 440.0).abs() < 2.0, "{}", pitch(&sound));
    assert!((loudest(&sound) - 0.5).abs() < 0.01, "its level is at a half: {}", loudest(&sound));
    rig.controller.stop();
    rig.hear(4096);
    assert_eq!(loudest(&rig.hear(4096)), 0.0);
    assert!(!rig.controller.failed(sine));
}

#[test]
fn a_note_between_two_keys_is_bent_from_the_nearest() {
    let [plugin, _] = modules("tuning");
    let mut rig = Rig::new(&[plugin]);
    sine_of(&mut rig, plugin, 69, Some(40));
    rig.controller.play(0);
    let hz = 440.0 * 2f64.powf(0.4 / 12.0);
    let heard = pitch(&rig.hear(48_000));
    assert!((heard - hz).abs() < 2.0, "{hz} Hz: {heard}");
}

#[test]
fn a_setting_is_handed_to_the_plugin_and_shown_in_its_words() {
    let [plugin, _] = modules("settings");
    let mut rig = Rig::new(&[plugin]);
    let sine = sine(&mut rig, plugin, 69);
    rig.controller.play(0);
    rig.hear(4096);
    rig.edit(|e| e.change_module(sine, |m| (m.params[0], m.params[1]) = (0.25, 1.0))).unwrap();
    rig.hear(4096);
    let sound = rig.hear(4096);
    assert!(sound.iter().all(|sample| sample.abs() == 0.25), "a square wave at a quarter of full level");
    assert_eq!(rig.plugin(sine).text(0, 0.25).as_deref(), Some("25 of 100"));
    assert_eq!(rig.plugin(sine).text(1, 1.0).as_deref(), Some("Square"), "its first position is 1 in the plugin");
    assert!(rig.plugin(sine).moved().is_empty(), "what the program set is no news to it");
}

#[test]
fn an_effect_works_on_the_sound_and_says_how_late_it_is() {
    let [sine_plugin, gain_plugin] = modules("effect");
    let mut rig = Rig::new(&[sine_plugin, gain_plugin]);
    let (out, gain) = rig.edit(|e| {
        let sine = add(e, sine_plugin);
        let gain = add(e, gain_plugin);
        let out = e.add_module("noot.out", "Out", vec![0.0], 0, [0.0; 2]);
        e.add_link(LinkKind::Audio, (sine, 0), (gain, 0)).unwrap();
        e.add_link(LinkKind::Audio, (gain, 0), (out, 0)).unwrap();
        e.change_module(gain, |m| m.params[0] = 2.0).unwrap();
        let pattern = e.add_pattern(sine, "Note", 16, 4, 1).unwrap();
        e.set_cells(pattern, 0, vec![(0, Cell { note: Note::On(69), ..Default::default() })]).unwrap();
        e.change_module(sine, |m| m.pattern = Some(pattern)).unwrap();
        (out, gain)
    });
    assert_eq!(rig.controller.made_up(), noot_test_plugin::LATE);
    rig.controller.play(0);
    let sound = rig.hear(48_000);
    assert!((loudest(&sound) - 1.0).abs() < 0.01, "twice as loud as the half of the sine: {}", loudest(&sound));
    assert!(!rig.controller.failed(gain) && !rig.controller.failed(out));
}

#[test]
fn a_plugin_is_handed_what_it_kept_before_it_is_started() {
    use noot_module_api::host::Instance;
    let [_, gain] = modules("kept-later");
    let late = |kept: Option<&[u8]>| Instance::with(gain, RATE, 256, kept).unwrap().latency();
    assert_eq!(late(None), noot_test_plugin::LATE);
    // What a gain keeps: a number that makes it later, and its four settings. It is as late as
    // the number says that it had when it was started.
    let kept: Vec<u8> = [1u64.to_le_bytes(), 1f64.to_le_bytes(), [0; 8], [0; 8], [0; 8]].concat();
    assert_eq!(late(Some(&kept)), 2 * noot_test_plugin::LATE);
}

#[test]
fn a_setting_that_the_plugin_moves_by_itself_is_told_to_the_program() {
    let [_, plugin] = modules("moves");
    let mut rig = Rig::new(&[plugin]);
    let gain = rig.edit(|e| add(e, plugin));
    rig.hear(1024);
    assert!(rig.plugin(gain).moved().is_empty());
    rig.edit(|e| e.change_module(gain, |m| m.params[1] = 1.0)).unwrap();
    rig.hear(1024);
    assert_eq!(rig.plugin(gain).moved(), [(0, 0.25)]);
    assert!(rig.plugin(gain).moved().is_empty(), "it is told once");
}

#[test]
fn what_a_plugin_keeps_of_its_own_comes_back_with_the_project() {
    let [plugin, _] = modules("state");
    let mut rig = Rig::new(&[plugin]);
    let sine_of_first = sine(&mut rig, plugin, 69);
    rig.hear(1024);
    // The button takes everything up an octave, and is let go by the plugin itself.
    rig.edit(|e| e.change_module(sine_of_first, |m| m.params[2] = 1.0)).unwrap();
    rig.hear(1024);
    let live = rig.plugin(sine_of_first);
    assert!(live.has_more_to_keep() && !live.has_more_to_keep(), "it says so once");
    assert_eq!(live.moved(), [(2, 0.0)], "the button is up again");
    let kept = unsafe { rig.controller.instance(sine_of_first).unwrap().save() }.unwrap();

    let mut next = Rig::new(&[plugin]);
    let sample = Sample { channels: 0, rate: 0.0, bits: 8, data: Vec::new(), state: kept };
    next.samples.insert("kept".into(), Arc::new(sample));
    let sine_of_next = sine(&mut next, plugin, 69);
    let state = SampleRef { hash: "kept".into(), ..Default::default() };
    next.edit(|e| e.change_module(sine_of_next, |m| m.state = Some(state))).unwrap();
    next.controller.play(0);
    let heard = pitch(&next.hear(48_000));
    assert!((heard - 880.0).abs() < 2.0, "{heard}");

    // Without its state it starts afresh, as after an undo.
    next.edit(|e| e.change_module(sine_of_next, |m| m.state = None)).unwrap();
    next.hear(4096);
    next.controller.play(0);
    next.hear(4096);
    let heard = pitch(&next.hear(48_000));
    assert!((heard - 440.0).abs() < 2.0, "{heard}");
}

/// What other threads make belongs to this one: the test plugins stop the program if they are
/// called from any other thread where they should not be.
#[test]
fn a_plugin_that_is_made_on_another_thread_still_has_this_one_as_its_main_thread() {
    let [plugin, _] = modules("threads");
    let main = Main::here();
    let job = std::thread::spawn(move || {
        main.follow();
        let mut rig = Rig::new(&[plugin]);
        sine(&mut rig, plugin, 69);
        rig.controller.play(0);
        loudest(&noot_engine::offline::render(&mut rig.engine, 4096, 256))
    });
    while !job.is_finished() {
        noot_plugins::idle();
    }
    noot_plugins::idle();
    assert!(job.join().unwrap() > 0.4);
}

#[test]
fn a_plugin_whose_file_has_gone_is_a_module_that_failed_and_the_rest_plays() {
    let about = About {
        format: Format::Clap,
        id: "test.gone".into(),
        name: "Gone".into(),
        maker: String::new(),
        group: noot_module_api::group::SOURCE,
        inputs: Vec::new(),
        outputs: vec!["Sound".into()],
        settings: Vec::new(),
    };
    let plugin = noot_plugins::module(Path::new("/nowhere/gone.clap"), about);
    let mut rig = Rig::new(&[plugin]);
    let gone = sine(&mut rig, plugin, 69);
    rig.controller.play(0);
    assert_eq!(loudest(&rig.hear(4096)), 0.0);
    assert!(rig.controller.failed(gone));
    assert!(rig.plugin(gone).failed().unwrap().starts_with("not a plugin file"));
}

#[test]
fn a_plugin_that_crashes_is_turned_off_and_the_rest_plays_on() {
    let [sine_plugin, gain] = modules("crash");
    let mut rig = Rig::new(&[sine_plugin, gain]);
    sine(&mut rig, sine_plugin, 69);
    let crashes = rig.edit(|e| add(e, gain));
    rig.controller.play(0);
    rig.hear(4096);
    assert_eq!(rig.plugin(crashes).failed(), None);
    rig.edit(|e| e.change_module(crashes, |m| m.params[2] = 1.0)).unwrap();
    for _ in 0..2 {
        assert!((loudest(&rig.hear(48_000)) - 0.5).abs() < 0.01, "the sine is heard all along");
        assert_eq!(rig.plugin(crashes).failed().as_deref(), Some("it crashed"));
    }
    assert!(rig.controller.failed(crashes));
    let plugin = rig.plugin(crashes);
    assert_eq!((plugin.text(0, 1.0), plugin.has_window()), (None, false), "it is not asked anything any more");
    assert_eq!(plugin.open_window("").unwrap_err(), "it crashed");

    // Another one of the same kind works.
    let next = rig.edit(|e| {
        e.remove_module(crashes).unwrap();
        add(e, gain)
    });
    rig.hear(4096);
    assert_eq!(rig.plugin(next).failed(), None);
    assert_eq!(rig.plugin(next).text(0, 1.0).as_deref(), Some("100 of 100"));
}
