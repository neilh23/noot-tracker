//! The list of modules that can be added: its pages, the keys and the buttons that turn
//! them, and the favourites on its first page.

mod common;

use common::Display;
use egui::{Key, Modifiers, Pos2, pos2};
use noot_app::{ADD_PAGES, module_key};

/// The star of a module in the list: at the left end of its row, in its column.
fn star_of(display: &Display, name: &str) -> Pos2 {
    let (first_column, column) = (154.0, 180.0);
    let at = display.find(name);
    pos2(first_column + ((at.x - first_column) / column).floor() * column + 14.0, at.y)
}

/// The name of the page that the list shows.
fn page(display: &Display) -> &'static str {
    ADD_PAGES[display.app.view.add_page]
}

#[test]
fn tab_opens_the_list_at_the_favourites_and_then_goes_round_its_pages() {
    let mut display = Display::new();
    display.press(Key::Tab);
    assert!(display.app.view.adding);
    assert!(display.shows("No module is a favourite yet."), "the favourites come first, and there are none");
    assert!(!display.shows("SYNTHS"));

    // What each of the other pages shows that no other page does.
    let pages = [
        ("Inputs", "SYNTHS"),
        ("Effects", "DYNAMICS"),
        ("Modulators", "MODULATORS"),
        ("Visualizers", "VISUALIZERS"),
        ("Plugins", "No plugins were found."),
    ];
    for (name, shown) in pages {
        display.press(Key::Tab);
        assert_eq!(page(&display), name);
        let on_the_screen: Vec<&str> =
            pages.iter().map(|(_, shown)| *shown).filter(|shown| display.shows(shown)).collect();
        assert_eq!(on_the_screen, [shown]);
    }
    display.press(Key::Tab);
    assert_eq!(page(&display), "Favourites", "after the last page comes the first");
    assert!(display.shows("No module is a favourite yet."));
}

#[test]
fn shift_and_tab_goes_back_through_the_pages() {
    let mut display = Display::new();
    display.press(Key::Tab);
    display.press_with(Modifiers::SHIFT, Key::Tab);
    assert_eq!(page(&display), "Plugins", "before the first page comes the last");
    display.press_with(Modifiers::SHIFT, Key::Tab);
    assert_eq!(page(&display), "Visualizers");
    assert!(display.shows("VISUALIZERS") && display.shows("Oscilloscope") && display.shows("Sunburst"));
    display.press_with(Modifiers::SHIFT, Key::Tab);
    assert_eq!(page(&display), "Modulators");
    assert!(display.shows("MODULATORS") && display.shows("LFO"));
    display.press(Key::Tab);
    assert_eq!(page(&display), "Visualizers");
}

#[test]
fn each_page_has_a_button_and_the_list_opens_at_the_favourites_every_time() {
    let mut display = Display::new();
    display.click_on("+ Add module");
    assert_eq!(page(&display), "Favourites");
    display.click_on("Effects");
    assert!(display.shows("DELAY AND REVERB") && !display.shows("SYNTHS"));
    display.click_on("Inputs");
    assert!(display.shows("SYNTHS") && !display.shows("DELAY AND REVERB"));
    assert!(display.shows("Tab next page - Shift+Tab page before"), "the keys that do the same are beside the buttons");

    display.press(Key::Escape);
    assert!(!display.app.view.adding && !display.shows("SYNTHS"));
    display.click_on("+ Add module");
    assert_eq!(page(&display), "Favourites", "not the page it was shut on");
    display.click_on("Modulators");
    display.click_on("LFO");
    assert_eq!(display.app.doc().modules.last().unwrap().kind, "noot.lfo");
    display.press(Key::Tab);
    assert_eq!(page(&display), "Favourites");
}

#[test]
fn the_star_of_a_module_makes_it_a_favourite_and_the_first_page_lists_the_favourites_by_their_page() {
    let mut display = Display::new();
    display.click_on("+ Add module");
    display.click_on("Inputs");
    display.click(star_of(&display, "Piano"));
    assert!(display.app.view.adding && display.app.doc().modules.len() == 1, "the star does not add the module");
    assert!(display.app.settings().favourites.contains(&module_key("noot.piano")), "as a star in the browser does");
    display.click_on("Effects");
    display.click(star_of(&display, "Reverb"));
    display.click(star_of(&display, "Delay"));
    display.click(star_of(&display, "Sample recorder"));
    display.click_on("Modulators");
    display.click(star_of(&display, "LFO"));

    // A column for each page that has a favourite, under the name of the page.
    display.click_on("Favourites");
    let across = ["INPUTS", "EFFECTS", "MODULATORS"].map(|heading| display.find(heading));
    assert!(across.is_sorted_by(|a, b| a.x + 100.0 < b.x && a.y == b.y), "{across:?}");
    let effects = ["EFFECTS", "Delay", "Reverb", "Sample recorder"].map(|text| display.find(text));
    assert!(effects.is_sorted_by(|a, b| a.y < b.y && (a.x - b.x).abs() < 60.0), "{effects:?}");
    assert!((display.find("LFO").x - across[2].x).abs() < 60.0);
    assert!(!display.shows("PLUGINS") && !display.shows("Simple synth") && !display.shows("SYNTHS"));

    // The star takes it from the favourites again, and a click on the name adds the module.
    display.click(star_of(&display, "LFO"));
    assert!(!display.shows("LFO") && !display.shows("MODULATORS"));
    display.click_on("Piano");
    assert!(!display.app.view.adding);
    assert_eq!(display.app.doc().modules.last().unwrap().kind, "noot.piano");
}

#[test]
fn what_is_typed_when_the_list_has_just_opened_filters_it() {
    let mut display = Display::new();
    display.click_on("+ Add module");
    display.type_text("pian");
    display.settle();
    assert!(display.shows("Piano") && !display.shows("Reverb"));

    // Also after a button of a page, which starts the filter over.
    display.click_on("Effects");
    display.type_text("rever");
    display.settle();
    assert!(display.shows("Reverb") && !display.shows("Piano"));

    // The keys of the list still work, and a list that opens again has an empty filter.
    display.press(Key::Tab);
    assert_eq!(page(&display), "Modulators");
    display.press(Key::Escape);
    assert!(!display.app.view.adding);
    display.press(Key::Tab);
    display.type_text("lfo");
    display.settle();
    assert!(display.shows("LFO") && !display.shows("Reverb"));
}
