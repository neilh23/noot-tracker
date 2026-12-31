//! Plugins for Windows on Linux, tried under Wine with the plugins of the `test-plugin` crate.
//!
//! `./check.sh` does not run these tests: they need Wine, and what is built for Windows. They
//! are run by hand. The README says how, under "Windows plugins on Linux". In short:
//!
//!     NOOT_WINE_HOSTS=<folder> NOOT_WINDOWS_TEST_PLUGINS=<folder> \
//!         cargo test --workspace --test wine -- --ignored
//!
//! `NOOT_WINE_HOSTS` names a folder with the two hosts, `noot-plugin-host-64.exe` and
//! `noot-plugin-host-32.exe`. `NOOT_WINDOWS_TEST_PLUGINS` names a folder with `test-64.dll` and
//! `test-32.dll`: the library of the `test-plugin` crate, built for 64-bit and for 32-bit
//! Windows. Wine works in the prefix that `WINEPREFIX` names.

#![cfg(target_os = "linux")]

mod common;

use common::*;
use noot_core::Sample;
use noot_doc::{LinkKind, SampleRef};
use noot_module_api::ModuleTable;
use noot_plugins::scan;
use noot_test_plugin::vst3::{GAIN_ID, SINE_ID};
use std::path::{Path, PathBuf};
use std::sync::Arc;

const LEVEL: usize = 0;
const OCTAVE_UP: usize = 2;

/// A plugin for 64 bits and one for 32 bits each need a host of their size.
const BITS: [u32; 2] = [64, 32];

/// A folder with the test plugins for Windows of this size, as files for VST2 and for VST3.
fn windows_folder(test: &str, bits: u32) -> PathBuf {
    let built = std::env::var_os("NOOT_WINDOWS_TEST_PLUGINS").expect("NOOT_WINDOWS_TEST_PLUGINS names a folder");
    let built = Path::new(&built).join(format!("test-{bits}.dll"));
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("wine").join(format!("{test}-{bits}"));
    let _ = std::fs::remove_dir_all(&folder);
    // The 64-bit VST3 plugin is a folder, as an installer makes it. The 32-bit one is one file.
    let vst3 = match bits {
        64 => folder.join("test.vst3/Contents/x86_64-win/test.vst3"),
        _ => folder.join("test.vst3"),
    };
    std::fs::create_dir_all(vst3.parent().unwrap()).unwrap();
    std::fs::copy(&built, vst3).unwrap();
    std::fs::copy(&built, folder.join("old.dll")).unwrap();
    folder
}

fn modules_in(folder: &Path) -> Vec<&'static ModuleTable> {
    let found =
        scan::look(std::slice::from_ref(&folder.to_path_buf()), &folder.join("cache.json"), false, &scan::describe);
    for file in &found {
        assert!(file.plugins.is_ok(), "{}: {:?}", file.path.display(), file.plugins);
    }
    found.iter().flat_map(|file| file.modules()).collect()
}

/// The modules of the test plugins for Windows of this size.
fn for_windows(test: &str, bits: u32) -> Vec<&'static ModuleTable> {
    modules_in(&windows_folder(test, bits))
}

/// The modules of the same test plugins, built for Linux.
fn for_linux(test: &str) -> Vec<&'static ModuleTable> {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("wine").join(format!("{test}-linux"));
    let _ = std::fs::remove_dir_all(&folder);
    noot_test_plugin::vst3::copy_to(&folder);
    noot_test_plugin::vst2::copy_to(&folder);
    modules_in(&folder)
}

fn find(modules: &[&'static ModuleTable], id: &str) -> &'static ModuleTable {
    modules.iter().find(|module| module.descriptor.id.as_str() == id).unwrap_or_else(|| panic!("no {id}"))
}

/// A sine, an effect after it and the output, with a move of a setting of each on the way.
fn sound_of(sine: &'static ModuleTable, effect: &'static ModuleTable) -> Vec<f32> {
    let mut rig = Rig::new(&[sine, effect]);
    let source = sine_of(&mut rig, sine, 69, Some(30));
    let effect = rig.edit(|e| {
        let added = add(e, effect);
        let out = e.doc().modules.iter().find(|m| m.kind == "noot.out").unwrap().id;
        let direct = e.doc().links[0].id;
        e.remove_link(direct).unwrap();
        e.add_link(LinkKind::Audio, (source, 0), (added, 0)).unwrap();
        e.add_link(LinkKind::Audio, (added, 0), (out, 0)).unwrap();
        added
    });
    rig.controller.play(0);
    let mut sound = rig.hear(9600);
    assert_eq!((rig.plugin(source).failed(), rig.plugin(effect).failed()), (None, None));
    rig.edit(|e| e.change_module(source, |m| m.params[LEVEL] = 0.25)).unwrap();
    rig.edit(|e| e.change_module(effect, |m| m.params[0] = 0.25)).unwrap();
    sound.extend(rig.hear(9600));
    sound
}

#[test]
#[ignore = "needs Wine: see the top of this file"]
fn the_plugins_of_a_file_for_windows_are_modules_on_linux() {
    for bits in BITS {
        let modules = for_windows("found", bits);
        let mut names: Vec<&str> = modules.iter().map(|module| module.descriptor.name.as_str()).collect();
        names.sort();
        assert_eq!(names, ["Test gain", "Test old gain", "Test sine", "Test wheel"], "{bits} bits");
        let linux = for_linux("found");
        for module in modules {
            // A project that was made with the plugin for Linux opens with the one for Windows.
            let same = find(&linux, module.descriptor.id.as_str()).descriptor;
            let settings = |d: &noot_module_api::Descriptor| {
                d.params.as_slice().iter().map(|p| (p.name.as_str().to_string(), p.default)).collect::<Vec<_>>()
            };
            assert_eq!(settings(module.descriptor), settings(same), "{bits} bits");
        }
    }
}

#[test]
#[ignore = "needs Wine: see the top of this file"]
fn a_plugin_for_windows_sounds_as_the_same_plugin_for_linux_does() {
    let linux = for_linux("same");
    let here = sound_of(find(&linux, SINE_ID), find(&linux, GAIN_ID));
    let here_old = sound_of(find(&linux, SINE_ID), find(&linux, "vst2:4E6F6F74"));
    assert!(loudest(&here) > 0.2 && loudest(&here_old) > 0.2);
    for bits in BITS {
        let windows = for_windows("same", bits);
        let there = sound_of(find(&windows, SINE_ID), find(&windows, GAIN_ID));
        // The sine of Windows and that of Linux are worked out by different libraries.
        let apart = here.iter().zip(&there).map(|(here, there)| (here - there).abs()).fold(0.0, f32::max);
        assert!(here.len() == there.len() && apart < 1e-4, "VST3, {bits} bits: {apart} apart");
        // The old gain only makes the sound of the Linux sine softer: nothing differs.
        let there_old = sound_of(find(&linux, SINE_ID), find(&windows, "vst2:4E6F6F74"));
        assert!(here_old == there_old, "VST2, {bits} bits");
    }
}

#[test]
#[ignore = "needs Wine: see the top of this file"]
fn its_words_its_moves_and_what_it_keeps_come_over_from_wine() {
    for bits in BITS {
        let plugin = find(&for_windows("words", bits), SINE_ID);
        let mut rig = Rig::new(&[plugin]);
        let sine = sine(&mut rig, plugin, 69);
        rig.controller.play(0);
        rig.hear(4096);
        assert_eq!(rig.plugin(sine).failed(), None);
        assert_eq!(rig.plugin(sine).text(LEVEL, 0.25).as_deref(), Some("25 %"));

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
        assert!((pitch - 880.0).abs() < 3.0, "{bits} bits, an octave up: {pitch}");
    }
}

#[test]
#[ignore = "needs Wine: see the top of this file"]
fn a_host_that_ends_takes_only_its_plugin_with_it() {
    let linux = for_linux("ended");
    for bits in BITS {
        let gain = find(&for_windows("ended", bits), GAIN_ID);
        let mut rig = Rig::new(&[find(&linux, SINE_ID), gain]);
        sine(&mut rig, find(&linux, SINE_ID), 69);
        let ended = rig.edit(|e| add(e, gain));
        rig.controller.play(0);
        rig.hear(4096);
        assert_eq!(rig.plugin(ended).failed(), None);
        let own = std::fs::read_to_string(format!("/proc/self/task/{}/children", unsafe { libc::gettid() })).unwrap();
        let own: Vec<i32> = own.split_whitespace().map(|id| id.parse().unwrap()).collect();
        assert_eq!(own.len(), 1, "the host is the only program that this thread started");
        unsafe { libc::kill(own[0], libc::SIGKILL) };
        assert!((loudest(&rig.hear(48_000)) - 0.5).abs() < 0.01, "the sine is heard all along");
        assert!(rig.plugin(ended).has_crashed());
        assert_eq!(rig.plugin(ended).failed().as_deref(), Some("it crashed"));
    }
}

/// The threads that play the sound in the hosts that were told of a file with these words in
/// its path, by the numbers of Linux.
fn sound_threads_of_hosts(words: &str) -> Vec<i32> {
    let within = |line: &[u8], words: &str| line.windows(words.len()).any(|part| part == words.as_bytes());
    let hosts = std::fs::read_dir("/proc").unwrap().flatten().filter(|process| {
        let line = std::fs::read(process.path().join("cmdline")).unwrap_or_default();
        within(&line, "--host-plugin-over") && within(&line, words)
    });
    let threads = hosts.flat_map(|host| std::fs::read_dir(host.path().join("task")).into_iter().flatten().flatten());
    let plays = |thread: &std::fs::DirEntry| {
        std::fs::read_to_string(thread.path().join("comm")).is_ok_and(|name| name.trim_end() == "noot-sound")
    };
    threads.filter(plays).map(|thread| thread.file_name().to_str().unwrap().parse().unwrap()).collect()
}

/// A program for Windows cannot ask Linux for real-time scheduling, so the program asks for
/// the host. Whether a user gets it differs from one computer to the next.
#[test]
#[ignore = "needs Wine: see the top of this file"]
fn the_thread_that_plays_the_sound_in_the_host_is_scheduled_as_one_of_the_program_is() {
    use noot_io::rt;
    let own = std::thread::spawn(|| rt::promote() || rt::promote_through_realtimekit(rt::thread_id())).join().unwrap();
    for bits in BITS {
        let plugin = find(&for_windows("priority", bits), SINE_ID);
        let mut rig = Rig::new(&[plugin]);
        sine(&mut rig, plugin, 69);
        rig.controller.play(0);
        rig.hear(4096);
        let threads = sound_threads_of_hosts(&format!("priority-{bits}"));
        assert_eq!(threads.len(), 1, "{bits} bits");
        let in_real_time =
            unsafe { libc::sched_getscheduler(threads[0]) } & !libc::SCHED_RESET_ON_FORK != libc::SCHED_OTHER;
        assert_eq!(in_real_time, own, "{bits} bits");
    }
}

#[test]
#[ignore = "needs Wine: see the top of this file"]
fn a_file_for_windows_that_is_no_plugin_says_why_it_is_not_used() {
    let hosts = std::env::var_os("NOOT_WINE_HOSTS").expect("NOOT_WINE_HOSTS names a folder");
    for bits in BITS {
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("wine").join(format!("no-plugin-{bits}"));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        // A program for Windows that is no plugin: the host itself.
        std::fs::copy(Path::new(&hosts).join(format!("noot-plugin-host-{bits}.exe")), folder.join("none.vst3"))
            .unwrap();
        let found = scan::look(std::slice::from_ref(&folder), &folder.join("cache.json"), false, &scan::describe);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].plugins.as_ref().unwrap_err(), "there is no VST3 plugin in it", "{bits} bits");
    }
}
