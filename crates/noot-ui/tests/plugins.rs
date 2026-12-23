//! Plugins on the screen: where they are listed, what their panel has, and the settings page.

mod common;

use common::Display;
use egui::{Key, pos2};
use noot_app::{Action, Tab};
use noot_plugins::{About, Format, Setting, scan::PluginFile};
use std::sync::Arc;

/// A plugin as the scanner writes it down, with these settings. Its file is not there, so it
/// does not run.
fn about(name: &str, settings: &[&str]) -> About {
    let setting = |name: &&str| Setting { name: name.to_string(), min: 0.0, max: 1.0, default: 0.5, positions: vec![] };
    About {
        format: Format::Clap,
        id: format!("example.{name}"),
        name: name.into(),
        maker: "Example Audio".into(),
        group: noot_module_api::group::SOURCE,
        inputs: Vec::new(),
        outputs: vec!["Main".into()],
        settings: settings.iter().map(setting).collect(),
    }
}

/// The program, with these plugin files found.
fn with(files: &[(&str, Result<Vec<About>, &str>)]) -> Display {
    let mut display = Display::new();
    let file = |(name, plugins): &(&str, Result<Vec<About>, &str>)| PluginFile {
        path: format!("/nowhere/{name}").into(),
        size: 0,
        changed: 0,
        plugins: plugins.clone().map_err(String::from),
    };
    let files: Vec<PluginFile> = files.iter().map(file).collect();
    display.app.set_plugins(files.clone(), Arc::new(move |_, _| files.clone()));
    display.app.wait();
    display.settle();
    display
}

#[test]
fn plugins_have_a_page_of_their_own_in_the_list_of_modules() {
    let mut display = with(&[("a.clap", Ok(vec![about("Warm tape", &["Amount"]), about("big synth", &["Level"])]))]);
    display.click_on("+ Add module");
    display.click_on("Inputs");
    assert!(!display.shows("Warm tape"), "a plugin is not with the built-in modules");
    display.click_on("Plugins");
    let (first, second) = (display.find("big synth"), display.find("Warm tape"));
    assert!(first.y < second.y, "in the order of their names");
    assert!(!display.shows("Simple synth"), "and no built-in module is with the plugins");
    display.click_on("Warm tape");
    assert_eq!(display.app.doc().modules.last().unwrap().kind, "clap:example.Warm tape");
    assert!(display.shows("Warm tape by Example Audio"));

    let mut without = Display::new();
    without.click_on("+ Add module");
    without.click_on("Plugins");
    assert!(without.shows("No plugins were found."));
    assert!(without.shows("The Settings tab says where they are looked for."));
}

#[test]
fn a_plugin_that_is_a_favourite_is_on_the_first_page_under_plugins() {
    let mut display = with(&[("a.clap", Ok(vec![about("Warm tape", &["Amount"]), about("big synth", &["Level"])]))]);
    display.click_on("+ Add module");
    display.click_on("Plugins");
    // The star is at the left end of the row.
    display.click(pos2(168.0, display.find("Warm tape").y));
    assert_eq!(display.app.doc().modules.len(), 1, "the star does not add the plugin");
    display.click_on("Favourites");
    let (heading, plugin) = (display.find("PLUGINS"), display.find("Warm tape"));
    assert!(heading.y < plugin.y && !display.shows("big synth"));
}

#[test]
fn many_plugins_go_down_one_column_of_the_page_and_then_down_the_next() {
    let twenty: Vec<About> = (1..=20).map(|n| about(&format!("Plugin {n:02}"), &["Amount"])).collect();
    let mut display = with(&[("a.clap", Ok(twenty))]);
    display.click_on("+ Add module");
    display.click_on("Plugins");
    let at = |n: usize| display.find(&format!("Plugin {n:02}"));
    let in_one_column = |a: usize, b: usize| (at(a).x - at(b).x).abs() < 10.0;
    assert!((2..=16).all(|n| in_one_column(n, 1) && at(n).y > at(n - 1).y), "the first sixteen in one column");
    assert!(at(17).x > at(16).x + 100.0 && at(17).y == at(1).y, "the next starts a new column at the top");
    assert!(at(20).y > at(17).y && in_one_column(20, 17));
}

#[test]
fn the_panel_of_a_plugin_that_does_not_run_says_why() {
    let mut display = with(&[("a.clap", Ok(vec![about("Warm tape", &["Amount"])]))]);
    display.play_on(1024);
    display.add("clap:example.Warm tape", [300.0, 300.0]);
    display.play_on(1024);
    assert!(display.app.status.starts_with("Warm tape does not run: "), "{}", display.app.status);
    let why = display.app.status.replace("Warm tape does not run", "It does not run");
    assert!(display.shows(&why));
    assert!(!display.shows("Open its window"));
    display.app.status.clear();
    display.click_on("Start it again");
    display.play_on(1024);
    assert!(display.app.status.starts_with("Warm tape does not run: "), "it was tried once more");
}

#[test]
fn a_plugin_is_put_into_a_process_of_its_own_and_taken_back() {
    noot_plugins::bridge::set_host("/bin/false".as_ref());
    let mut display = with(&[("a.clap", Ok(vec![about("Own process", &["Amount"])]))]);
    display.add("clap:example.Own process", [300.0, 300.0]);
    for apart in [true, false] {
        display.click_on("In its own process");
        assert_eq!(display.app.plugin_is_apart("clap:example.Own process"), apart);
    }
    display.add("noot.synth", [300.0, 600.0]);
    assert!(!display.shows("In its own process"), "only a plugin has the choice");
}

#[test]
fn a_setting_of_a_plugin_with_many_is_found_by_a_part_of_its_name() {
    let names: Vec<String> =
        (1..=10).flat_map(|n| ["Attack", "Cutoff", "Level"].map(|s| format!("Osc {n} {s}"))).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let mut display = with(&[("a.clap", Ok(vec![about("Big synth", &names), about("Small", &names[..4])]))]);
    display.add("clap:example.Big synth", [300.0, 300.0]);
    assert!(display.shows("OSC 2 ATTACK") && display.shows("OSC 2 CUTOFF"));
    display.click_on("Find a setting");
    display.type_text("cutoff");
    display.press(Key::Enter);
    assert!(!display.shows("OSC 2 ATTACK") && display.shows("OSC 2 CUTOFF") && display.shows("OSC 10 CUTOFF"));

    display.add("clap:example.Small", [300.0, 600.0]);
    assert!(!display.shows("Find a setting") && display.shows("OSC 2 ATTACK"), "one with a few shows them all");
}

#[test]
fn the_settings_page_lists_the_plugin_files_and_one_can_be_blocked() {
    let files = [("good.clap", Ok(vec![about("Warm tape", &[])])), ("bad.clap", Err("it crashes when it is loaded"))];
    let mut display = with(&files);
    display.run(Action::ShowTab(Tab::Settings));
    display.turn_to("PLUGINS");
    assert!(display.shows("good.clap - Warm tape"));
    assert!(display.shows("bad.clap - not used: it crashes when it is loaded"));
    assert_eq!(display.count("Block"), 1, "a file that is not used anyway has no button");
    display.click_on("Block");
    assert!(display.shows("good.clap - blocked: it is not used"));
    assert!(!display.app.kinds().iter().any(|kind| kind.descriptor.name.as_str() == "Warm tape"));
    display.click_on("Allow");
    assert!(display.app.kinds().iter().any(|kind| kind.descriptor.name.as_str() == "Warm tape"));

    // A folder of the user's own is added and taken away again.
    let folder = display.folder.join("mine");
    std::fs::create_dir(&folder).unwrap();
    let field = display.find("Also look in the folder");
    display.click(pos2(field.x + 400.0, field.y));
    display.type_text(folder.to_str().unwrap());
    display.press(Key::Enter);
    let listed = folder.display().to_string();
    assert!(display.shows(&listed));
    display.click_on("Remove");
    assert!(!display.shows(&listed));
}
