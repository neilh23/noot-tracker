//! The browser panel, worked with the mouse and the keys.

mod common;

use common::Display;
use egui::{Key, Pos2, pos2, vec2};
use noot_app::{Action, Audition, Purpose, Selected};
use noot_doc::Id;

/// Writes a short wav file of a steady level.
fn wav(path: &std::path::Path, level: f32) {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 48_000,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let mut wav = hound::WavWriter::create(path, spec).unwrap();
    (0..4800).for_each(|_| wav.write_sample(level).unwrap());
    wav.finalize().unwrap();
}

/// A sample player called Kit with `Kick.wav` in its first slot, loaded through the file list
/// from a folder that also holds `Snare.wav` and `Tom.wav`, and the browser open.
fn browsing() -> (Display, Id) {
    let mut display = Display::new();
    let samples = display.folder.join("samples");
    std::fs::create_dir_all(&samples).unwrap();
    for (name, level) in [("Kick.wav", 0.5), ("Snare.wav", 0.25), ("Tom.wav", 0.125)] {
        wav(&samples.join(name), level);
    }
    let kit = display.add("noot.sampler", [200.0, 200.0]);
    display.run(Action::RenameModule { id: kit, name: "Kit".into() });
    display.run(Action::Browse(Purpose::Sample { module: kit, slot: 0 }));
    display.run(Action::PickerChoose(samples.join("Kick.wav")));
    wait(&mut display);
    display.click_on("Browser");
    wait(&mut display);
    (display, kit)
}

/// Lets what is being read from the disk arrive, and draws it.
fn wait(display: &mut Display) {
    display.app.wait();
    display.settle();
}

/// The names of the samples in the slots of a module.
fn slots(display: &Display, module: Id) -> Vec<Option<String>> {
    let named = |slot: &Option<noot_doc::SampleRef>| slot.as_ref().map(|sample| sample.name.clone());
    display.app.doc().module(module).unwrap().samples.iter().map(named).collect()
}

/// Turns the wheel over the list as far as it goes, to bring the foot of it into view.
fn scroll_down(display: &mut Display) {
    display.scroll(display.find("MODULES") + vec2(0.0, 100.0), 4000.0);
}

/// The star at the left of the row of an item.
fn star_of(display: &Display, name: &str) -> Pos2 {
    pos2(26.0, display.find(name).y)
}

#[test]
fn the_browser_is_opened_from_the_top_bar_and_lists_what_was_found_under_headings() {
    let (mut display, _) = browsing();
    for text in ["Search everything", "MODULES", "Simple synth", "Click an item to see it here."] {
        assert!(display.shows(text), "{text}");
    }
    assert!(display.shows("Module editor"), "the editor is still there, beside it");
    scroll_down(&mut display);
    // No preset has been saved: the presets are those that come with the modules. There are
    // more of them than fit above the samples, so the first of them are out of view.
    for text in ["Whistled throat singing", "Timpani, wooden sticks", "SAMPLES", "Snare.wav", "Tom.wav"] {
        assert!(display.shows(text), "{text}");
    }
    assert!(!display.shows("GROUPS"), "there are none, so there is no heading for them");

    display.click_on("Hide");
    assert!(!display.shows("Search everything") && !display.app.browser.shown);
}

#[test]
fn the_list_narrows_while_the_search_is_being_typed() {
    let (mut display, _) = browsing();
    display.click_on("Search everything");
    display.type_text("sna");
    display.settle();
    assert!(display.shows("Snare.wav") && !display.shows("Tom.wav") && !display.shows("Simple synth"));
    assert_eq!(display.app.browser.query, "sna");

    display.type_text("zz");
    display.settle();
    assert!(display.shows("Nothing found"));
}

#[test]
fn a_button_keeps_the_list_to_one_kind_of_thing() {
    let (mut display, _) = browsing();
    display.click_on("Samples");
    assert!(display.shows("Snare.wav") && !display.shows("Simple synth"));
    assert_eq!(
        display.count("SAMPLES"),
        1,
        "one kind needs no heading: the one that is left is in the panel of the kit"
    );
    display.click_on("All");
    assert!(display.shows("Simple synth"));
}

#[test]
fn a_click_on_a_sample_plays_it_and_shows_it_below_the_list() {
    let (mut display, _) = browsing();
    display.click_on("Samples");
    display.click_on("Snare.wav");
    wait(&mut display);
    assert!(display.shows("Sample in samples") && display.shows("0.10 s") && display.shows("Load sample"));
    let snare = display.folder.join("samples/Snare.wav");
    assert_eq!(display.app.auditioning().map(|(of, _)| of.clone()), Some(Audition::File(snare)));
    assert!(display.shows("playing"));

    display.click_on("Stop");
    assert_eq!(display.app.auditioning(), None);
    assert!(display.shows("Play") && !display.shows("playing"));
}

#[test]
fn the_switch_under_the_wave_makes_a_sample_wait_for_the_beat() {
    let (mut display, _) = browsing();
    display.click_on("Samples");
    display.click_on("Snare.wav");
    wait(&mut display);
    display.click_on("In time with the song");
    assert!(display.app.settings().preview_in_time);
    display.click_on("In time with the song");
    assert!(!display.app.settings().preview_in_time);
}

#[test]
fn the_star_of_an_item_makes_it_a_favourite_and_the_favourites_can_be_listed_alone() {
    let (mut display, _) = browsing();
    display.click(star_of(&display, "Organ"));
    scroll_down(&mut display);
    display.click(star_of(&display, "Tom.wav"));
    assert_eq!(display.app.browser.chosen, None, "the star does not choose the item");
    display.click_on("Favourites");
    assert!(display.shows("Tom.wav") && display.shows("Organ"));
    assert!(!display.shows("Snare.wav") && !display.shows("Simple synth"));

    display.click(star_of(&display, "Tom.wav"));
    assert!(!display.shows("Tom.wav"), "no longer a favourite");
}

#[test]
fn tags_typed_for_the_chosen_item_become_buttons_that_narrow_the_list() {
    let (mut display, _) = browsing();
    display.click_on("Clip player");
    assert!(display.shows("Module") && display.shows("Add to the project"));
    display.click(display.find("Tags") + vec2(80.0, 0.0));
    display.type_text("loud, Space");
    display.press(Key::Enter);
    assert!(display.shows("TAGS") && display.shows("loud") && display.shows("space"));

    display.click_on("space");
    assert_eq!(display.app.browser.tag.as_deref(), Some("space"));
    assert!(display.shows("Clip player") && !display.shows("Simple synth"));
    display.click_on("space");
    assert!(display.shows("Simple synth"), "clicked again, the tag lets everything through");
}

#[test]
fn a_double_click_on_a_module_adds_it_to_the_floor_where_it_can_be_seen() {
    let (mut display, _) = browsing();
    display.double_click(display.find("Clip player"));
    let Selected::Module(added) = display.app.view.selected else { panic!("the new module is selected") };
    assert_eq!(display.app.doc().module(added).unwrap().kind, "noot.clip");
    // In the module editor it has a box of its own, to the right of the browser.
    let boxes = display.all("Clip player");
    assert!(boxes.iter().any(|at| at.x > 300.0), "{boxes:?}");
}

#[test]
fn a_double_click_on_a_sample_loads_it_into_the_selected_sample_player_and_is_not_heard() {
    let (mut display, kit) = browsing();
    // At the foot of the whole list: the list keeps its size when the first click chooses
    // the sample, so the second click is on the sample too.
    scroll_down(&mut display);
    display.double_click(display.find("Snare.wav"));
    wait(&mut display);
    assert_eq!(slots(&display, kit)[..3], [Some("Kick.wav".into()), Some("Snare.wav".into()), None]);
    assert_eq!(display.app.auditioning(), None);
}

#[test]
fn a_sample_dragged_onto_the_floor_gets_a_sample_player_where_it_is_dropped() {
    let (mut display, kit) = browsing();
    let onto = pos2(1100.0, 700.0);
    display.click_on("Samples");
    display.drag(display.find("Tom.wav"), onto);
    wait(&mut display);
    let Selected::Module(new) = display.app.view.selected else { panic!("the new module is selected") };
    assert_ne!(new, kit);
    assert_eq!(slots(&display, new)[0], Some("Tom.wav".into()));
    assert_eq!(slots(&display, kit)[1], None);
    // The name is at the top left of its box, and the middle of the box is under the pointer.
    let names = display.all("Sample player");
    let near = |name: &Pos2| (0.0..90.0).contains(&(onto.x - name.x)) && (0.0..60.0).contains(&(onto.y - name.y));
    assert!(names.iter().any(near), "{names:?}");
}

#[test]
fn a_sample_dragged_onto_a_module_goes_into_its_first_empty_slot() {
    let (mut display, kit) = browsing();
    display.run(Action::Select(Selected::Nothing));
    display.click_on("Samples");
    display.drag(display.find("Tom.wav"), display.find("Kit") + vec2(20.0, 40.0));
    wait(&mut display);
    assert_eq!(slots(&display, kit)[..3], [Some("Kick.wav".into()), Some("Tom.wav".into()), None]);
    assert_eq!(display.app.doc().modules.len(), 2, "no module was added");
}

#[test]
fn a_sample_dragged_onto_a_slot_in_the_panel_of_a_module_goes_into_that_slot() {
    let (mut display, kit) = browsing();
    assert!(display.shows("SAMPLES") && display.shows("04"), "the panel of the kit is open");
    display.click_on("Samples");
    display.drag(display.find("Tom.wav"), display.find("04") + vec2(60.0, 0.0));
    wait(&mut display);
    assert_eq!(slots(&display, kit)[..4], [Some("Kick.wav".into()), None, None, Some("Tom.wav".into())]);
}

#[test]
fn the_settings_of_a_module_are_saved_as_a_preset_from_its_panel_and_loaded_from_the_browser() {
    let (mut display, kit) = browsing();
    let root = noot_modules::sampler::ROOT;
    display.run(Action::SetParam { module: kit, param: root, value: 48.0, done: true });
    display.click_on("Save preset");
    (0..30).for_each(|_| display.settle());
    assert!(display.shows("Save the settings of the module as a preset"));
    display.click(display.find("Name") + vec2(80.0, 0.0));
    display.type_text("Low kit");
    display.click(display.beside("Name", "Save"));
    wait(&mut display);
    display.click_on("Presets");
    display.click_on("Search everything");
    display.type_text("low k");
    display.settle();
    assert!(display.shows("Low kit"), "the browser lists it with the presets");

    display.run(Action::SetParam { module: kit, param: root, value: 60.0, done: true });
    display.double_click(display.find("Low kit"));
    assert_eq!(display.app.doc().module(kit).unwrap().params[root], 48.0);
    assert_eq!(display.app.undo_label(), Some("Load preset Low kit into Kit"));
}
