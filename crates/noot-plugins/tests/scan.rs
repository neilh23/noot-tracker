//! Which files the scanner tries, and what it remembers of them.

use noot_plugins::scan::{self, PluginFile};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

fn folder(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("scan").join(name);
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

/// Looks through a folder where trying a file gives its text, or fails if that is "crash".
/// Gives what was found, and how many files were tried.
fn look(folder: &Path, all: bool) -> (Vec<PluginFile>, usize) {
    let tried = AtomicUsize::new(0);
    let try_out = |path: &Path| {
        tried.fetch_add(1, SeqCst);
        match std::fs::read_to_string(path).unwrap().as_str() {
            "crash" => Err("it crashes when it is loaded".to_string()),
            _ => Ok("a word of the plugin itself\nnoot-plugins: []\n".into()),
        }
    };
    let found = scan::look(&[folder.join("plugins")], &folder.join("cache.json"), all, &try_out);
    (found, tried.into_inner())
}

#[test]
fn a_file_is_tried_once_and_again_when_it_has_changed() {
    let folder = folder("once");
    std::fs::create_dir_all(folder.join("plugins/a maker")).unwrap();
    std::fs::write(folder.join("plugins/one.clap"), "one").unwrap();
    std::fs::write(folder.join("plugins/a maker/two.clap"), "two").unwrap();
    std::fs::write(folder.join("plugins/read me.txt"), "no plugin").unwrap();
    let (found, tried) = look(&folder, false);
    let names: Vec<&str> = found.iter().map(|file| file.path.file_name().unwrap().to_str().unwrap()).collect();
    assert_eq!((names, tried), (vec!["two.clap", "one.clap"], 2), "folders in the folder are looked through too");

    assert_eq!(look(&folder, false), (found.clone(), 0), "it knows them now");
    assert_eq!(scan::known(&folder.join("cache.json")), found);
    std::fs::write(folder.join("plugins/one.clap"), "one, the next version").unwrap();
    assert_eq!(look(&folder, false).1, 1);
    assert_eq!(look(&folder, true).1, 2, "all of them, when asked");
    std::fs::remove_file(folder.join("plugins/one.clap")).unwrap();
    assert_eq!(look(&folder, false).0.len(), 1);
}

#[test]
fn what_a_build_that_read_the_files_another_way_found_is_not_used() {
    let folder = folder("reading");
    std::fs::create_dir_all(folder.join("plugins")).unwrap();
    std::fs::write(folder.join("plugins/one.clap"), "one").unwrap();
    let (found, _) = look(&folder, false);
    let cache = folder.join("cache.json");
    let kept = std::fs::read_to_string(&cache).unwrap();
    assert!(kept.starts_with(r#"{"reading":2,"#), "{kept}");

    std::fs::write(&cache, kept.replacen(r#""reading":2"#, r#""reading":1"#, 1)).unwrap();
    assert_eq!(scan::known(&cache), []);
    assert_eq!(look(&folder, false), (found.clone(), 1), "the file is tried again");
    assert_eq!((scan::known(&cache), look(&folder, false).1), (found.clone(), 0), "and is known from then on");

    // The first builds kept a bare list.
    std::fs::write(&cache, serde_json::to_string(&found).unwrap()).unwrap();
    assert_eq!((scan::known(&cache), look(&folder, false).1), (vec![], 1));
}

#[test]
#[cfg(unix)]
fn a_plugin_with_a_link_that_leads_nowhere_in_its_folder_is_found_all_the_same() {
    let folder = folder("link");
    let plugin = folder.join("plugins/organ.lv2");
    std::fs::create_dir_all(&plugin).unwrap();
    std::fs::write(plugin.join("manifest.ttl"), "what the plugin is").unwrap();
    std::os::unix::fs::symlink(folder.join("gone/presets.ttl"), plugin.join("presets.ttl")).unwrap();
    let try_out = |_: &Path| Ok("noot-plugins: []\n".to_string());
    let found = scan::look(&[folder.join("plugins")], &folder.join("cache.json"), false, &try_out);
    assert_eq!(found.iter().map(|file| &file.path).collect::<Vec<_>>(), [&plugin]);
}

#[test]
fn a_file_that_crashes_is_not_used_and_not_tried_again_until_it_is_asked_for() {
    let folder = folder("crash");
    std::fs::create_dir_all(folder.join("plugins")).unwrap();
    std::fs::write(folder.join("plugins/bad.clap"), "crash").unwrap();
    let (found, tried) = look(&folder, false);
    assert_eq!((found[0].plugins.clone(), tried), (Err("it crashes when it is loaded".into()), 1));
    assert_eq!(look(&folder, false), (found, 0));
    assert_eq!(look(&folder, true).1, 1);
}
