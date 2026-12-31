//! The VST2 adapter, tried with the plugin of the `test-plugin` crate in a real engine.
//! VST2 plugins are hosted on Linux and on Windows.

#![cfg(any(target_os = "linux", windows))]

mod common;

use common::*;
use noot_core::Sample;
use noot_doc::{LinkKind, SampleRef};
use noot_module_api::{ModuleTable, group};
use noot_plugins::scan;
use noot_test_plugin::vst2::{HELD, MOVED, PER_KEY};
use std::path::{Path, PathBuf};
use std::sync::Arc;

const GAIN: usize = 0;

fn folder(test: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("vst2").join(test);
    let _ = std::fs::remove_dir_all(&folder);
    folder
}

fn module(test: &str) -> &'static ModuleTable {
    let folder = folder(test);
    noot_test_plugin::vst2::copy_to(&folder);
    let found = scan::look(std::slice::from_ref(&folder), &folder.join("cache.json"), false, &scan::describe);
    let module = found[0].modules().next();
    module.unwrap_or_else(|| panic!("{:?}", found[0].plugins))
}

#[test]
fn a_library_that_is_a_plugin_is_a_module_with_its_ports_and_its_settings() {
    let plugin = module("descriptor");
    let d = plugin.descriptor;
    assert_eq!((d.id.as_str(), d.name.as_str()), ("vst2:4E6F6F74", "Test old gain"));
    let names = |ports: &[noot_module_api::Port]| ports.iter().map(|p| p.name.as_str()).collect::<Vec<_>>();
    assert_eq!((names(d.inputs.as_slice()), names(d.outputs.as_slice())), (vec!["Sound in"], vec!["Sound out"]));
    let params: Vec<(&str, f32)> = d.params.as_slice().iter().map(|p| (p.name.as_str(), p.default)).collect();
    assert_eq!(params, [("Gain", 0.5), ("Moved by notes", 0.0), ("Preset", 0.0)]);
    assert_eq!(plugin.listing.group, group::UTILITY);
    assert_eq!(noot_plugins::origin(plugin).unwrap().1, "Noot tests");
}

#[test]
fn a_library_with_no_plugin_in_it_is_passed_over() {
    let folder = folder("other-dll");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join(if cfg!(windows) { "other.dll" } else { "other.so" }), b"not a plugin").unwrap();
    let found = scan::look(std::slice::from_ref(&folder), &folder.join("cache.json"), false, &scan::describe);
    assert!(found.is_empty());
}

#[test]
fn it_plays_notes_takes_its_settings_and_its_chunk_is_kept_as_the_state() {
    plays(module("plays"));
}

fn plays(plugin: &'static ModuleTable) {
    let mut rig = Rig::new(&[plugin]);
    let source = sine(&mut rig, plugin, 69);
    rig.controller.play(0);
    let held = loudest(&rig.hear(4096));
    // The key that the note was handed on as, from the level that stands for it.
    let key = ((held - HELD) / PER_KEY).round();
    assert!((1.0..128.0).contains(&key), "{held}");
    assert_eq!(rig.plugin(source).moved(), [(1, MOVED), (2, MOVED)]);
    assert_eq!(rig.plugin(source).text(GAIN, 0.5).as_deref(), Some("0.50 dB"));

    // Through a second one, which hears no notes: half as loud with the gain it starts with,
    // a quarter once it is turned down.
    let effect = rig.edit(|e| {
        let effect = add(e, plugin);
        let out = e.doc().modules.iter().find(|m| m.kind == "noot.out").unwrap().id;
        let direct = e.doc().links[0].id;
        e.remove_link(direct).unwrap();
        e.add_link(LinkKind::Audio, (source, 0), (effect, 0)).unwrap();
        e.add_link(LinkKind::Audio, (effect, 0), (out, 0)).unwrap();
        effect
    });
    // The link that was there fades out first.
    rig.hear(9600);
    let at_half = loudest(&rig.hear(9600));
    rig.edit(|e| e.change_module(effect, |m| m.params[GAIN] = 0.25)).unwrap();
    rig.hear(9600);
    let at_a_quarter = loudest(&rig.hear(9600));
    assert!((at_half - 2.0 * at_a_quarter).abs() < 0.01 && at_a_quarter > 0.0, "{at_half} {at_a_quarter}");

    // Loaded into another, the chunk brings the key back, with no note played.
    let kept = unsafe { rig.controller.instance(source).unwrap().save() }.unwrap();
    let mut next = Rig::new(&[plugin]);
    next.samples
        .insert("state".into(), Arc::new(Sample { channels: 0, rate: 0.0, bits: 8, data: vec![], state: kept }));
    let other = sine(&mut next, plugin, 69);
    let state = Some(SampleRef { hash: "state".into(), name: "state".into(), ..Default::default() });
    next.edit(|e| e.change_module(other, |m| (m.state, m.pattern) = (state, None))).unwrap();
    let sound = loudest(&next.hear(4096));
    assert!((sound - key * PER_KEY).abs() < 1e-4, "{sound}");
}

/// The 32-bit plugin, which is found in the folder like any other and runs in the bridge.
#[cfg(all(windows, target_env = "msvc"))]
fn small_module(test: &str) -> &'static ModuleTable {
    // The bridge is looked for beside the program, which here is the test.
    static BRIDGE: std::sync::Once = std::sync::Once::new();
    BRIDGE.call_once(|| {
        let beside = std::env::current_exe().unwrap().with_file_name("vst2-bridge32.exe");
        std::fs::copy(env!("NOOT_TEST_BRIDGE"), beside).unwrap();
    });
    let folder = folder(test);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::copy(env!("NOOT_TEST_VST2_32"), folder.join("test32.dll")).unwrap();
    let found = scan::look(std::slice::from_ref(&folder), &folder.join("cache.json"), false, &scan::describe);
    let module = found[0].modules().next();
    module.unwrap_or_else(|| panic!("{:?}", found[0].plugins))
}

#[test]
#[cfg(all(windows, target_env = "msvc"))]
fn a_32_bit_plugin_does_all_that_a_64_bit_one_does() {
    let plugin = small_module("small");
    assert_eq!(plugin.descriptor.name.as_str(), "Test small gain");
    plays(plugin);
}

#[test]
#[cfg(all(windows, target_env = "msvc"))]
fn a_32_bit_plugin_that_dies_is_silent_and_the_song_plays_on() {
    let plugin = small_module("dies");
    let mut rig = Rig::new(&[plugin]);
    let source = sine(&mut rig, plugin, 69);
    rig.controller.play(0);
    assert!(loudest(&rig.hear(4096)) > 0.0);
    rig.edit(|e| e.change_module(source, |m| m.params[GAIN] = 0.125)).unwrap();
    rig.hear(9600);
    assert_eq!(loudest(&rig.hear(9600)), 0.0);
}

#[test]
#[cfg(all(windows, target_env = "msvc"))]
fn a_bridge_ends_when_its_host_goes_while_the_plugin_is_still_loading() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port().to_string();
    let mut bridge = std::process::Command::new(env!("NOOT_TEST_BRIDGE"))
        .args([&port, env!("NOOT_TEST_VST2_32")])
        .env("NOOT_TEST_HANG", "1")
        .spawn()
        .unwrap();
    // Both connections are dropped at once, as when the host dies.
    drop((listener.accept().unwrap(), listener.accept().unwrap()));
    let until = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while bridge.try_wait().unwrap().is_none() && std::time::Instant::now() < until {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let ended = bridge.try_wait().unwrap().is_some();
    let _ = bridge.kill();
    assert!(ended, "the bridge was left running");
}

#[test]
#[cfg(all(windows, target_env = "msvc"))]
fn a_note_key_in_the_window_of_a_32_bit_plugin_is_handed_to_the_program() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, FindWindowW, MSG, PM_REMOVE, PeekMessageW, PostMessageW, WM_KEYDOWN, WM_KEYUP,
    };
    let wide = |text: &str| text.encode_utf16().chain([0]).collect::<Vec<u16>>();
    // A window that stands for that of the program.
    let (class, nothing) = (wide("STATIC"), std::ptr::null());
    let program = unsafe { CreateWindowExW(0, class.as_ptr(), nothing, 0, 0, 0, 10, 10, 0, 0, 0, nothing.cast()) };
    noot_io::set_main_window(program as _);

    let plugin = small_module("keys");
    let mut rig = Rig::new(&[plugin]);
    let source = sine(&mut rig, plugin, 69);
    rig.hear(256);
    rig.plugin(source).open_window("Keys of a small one").unwrap();
    let (kind, title) = (wide("noot-editor"), wide("Keys of a small one"));
    let editor = unsafe { FindWindowW(kind.as_ptr(), title.as_ptr()) };
    assert!(editor != 0, "the bridge made no window");
    let z = 0x2c << 16;
    for message in [WM_KEYDOWN, WM_KEYUP] {
        unsafe { PostMessageW(editor, message, 0, z) };
    }
    let mut got = Vec::new();
    let until = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while got.len() < 2 && std::time::Instant::now() < until {
        let mut message: MSG = unsafe { std::mem::zeroed() };
        if unsafe { PeekMessageW(&mut message, program, WM_KEYDOWN, WM_KEYUP, PM_REMOVE) } != 0 {
            got.push(message.message);
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    rig.plugin(source).close_window();
    noot_io::set_main_window(std::ptr::null_mut());
    assert_eq!(got, [WM_KEYDOWN, WM_KEYUP]);
}
