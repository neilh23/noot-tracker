//! The module editor, worked with the mouse.

mod common;

use common::{CTRL, Display};
use egui::{Event, Key, Modifiers, PointerButton, Rect, pos2, vec2};
use noot_app::{Action, Selected};
use noot_doc::{Document, Edit, Id};

/// A new project with a synth called Lead to the left of the main output. The synth is
/// selected, so its settings are in the panel beside the floor.
fn with_a_synth() -> (Display, Id) {
    let mut display = Display::new();
    let synth = display.add("noot.synth", [200.0, 200.0]);
    display.run(Action::RenameModule { id: synth, name: "Lead".into() });
    (display, synth)
}

/// Where the synth's name is on its box. The other copy of the name is in the panel.
fn on_its_box(display: &Display, text: &str) -> egui::Pos2 {
    display.all(text)[0]
}

#[test]
fn a_click_on_a_module_selects_it_and_a_click_on_the_floor_selects_nothing() {
    let (mut display, synth) = with_a_synth();
    display.click_on("Main out");
    assert_eq!(display.app.view.selected, Selected::Module(display.main_out()));
    display.click(on_its_box(&display, "Lead"));
    assert_eq!(display.app.view.selected, Selected::Module(synth));

    display.click(on_its_box(&display, "Lead") - vec2(0.0, 120.0));
    assert_eq!(display.app.view.selected, Selected::Nothing);
}

#[test]
fn the_floor_stays_where_it_is_when_the_panel_beside_it_opens_and_closes() {
    let (mut display, synth) = with_a_synth();
    let with_the_panel = on_its_box(&display, "Lead");
    display.run(Action::Select(Selected::Nothing));
    assert_eq!(display.find("Lead"), with_the_panel);
    display.run(Action::Select(Selected::Module(synth)));
    assert_eq!(on_its_box(&display, "Lead"), with_the_panel);
}

#[test]
fn a_module_is_dragged_to_a_new_place_and_one_undo_puts_it_back() {
    let (mut display, synth) = with_a_synth();
    let (name, before) = (on_its_box(&display, "Lead"), display.place_of(synth));
    display.drag(name, name + vec2(120.0, -60.0));
    assert_eq!(display.place_of(synth), before + vec2(120.0, -60.0));
    assert_eq!(on_its_box(&display, "Lead"), name + vec2(120.0, -60.0), "and it is drawn there");

    display.click_on("Undo");
    assert_eq!(display.place_of(synth), before, "the whole drag is one step");
}

#[test]
fn a_link_is_made_by_dragging_from_a_modules_output_onto_another_module() {
    let (mut display, synth) = with_a_synth();
    // The output is the dot in the middle of the right edge: right of and below the M button.
    let output = display.all("M")[0] + vec2(45.0, 38.5);
    display.drag(output, display.find("Main out"));

    let doc = display.app.doc();
    assert_eq!(doc.links.len(), 1);
    assert_eq!((doc.links[0].from, doc.links[0].to), (synth, display.main_out()));
    assert!(display.shows("2 modules - 1 links"));
}

#[test]
fn a_link_dragged_out_and_let_go_over_the_floor_makes_nothing() {
    let (mut display, _) = with_a_synth();
    let output = display.all("M")[0] + vec2(45.0, 38.5);
    display.drag(output, output + vec2(60.0, -150.0));
    assert!(display.app.doc().links.is_empty());
}

#[test]
fn the_m_s_and_b_buttons_on_a_module_mute_solo_and_bypass_it() {
    let (mut display, synth) = with_a_synth();
    let (m, s, b) = (display.all("M")[0], display.all("S")[0], display.all("B")[0]);
    display.click(m);
    display.click(s);
    display.click(b);
    let module = display.app.doc().module(synth).unwrap().clone();
    assert!(module.mute && module.solo && module.bypass);

    display.click(m);
    assert!(!display.app.doc().module(synth).unwrap().mute, "a second click turns it off again");
}

#[test]
fn the_f_button_in_the_panel_freezes_a_module_and_its_box_says_so() {
    let (mut display, synth) = with_a_synth();
    display.run(Action::AddPattern(synth));
    display.run(Action::EnterNote(0));
    let pattern = display.app.pattern().unwrap().id;
    display.run(Action::AddBlock { pattern, start: 0 });
    display.run(Action::Select(Selected::Module(synth)));
    // Not the F of the note keys.
    let button = display.beside("?", "F");
    display.click(button);
    display.app.wait();
    display.settle();
    assert!(display.app.is_frozen(synth), "{}", display.app.status);
    assert!(display.shows("Frozen") && display.shows("Simple synth, frozen"));

    display.click(button);
    assert!(!display.app.is_frozen(synth) && !display.shows("Frozen"), "a second click plays the module again");
}

#[test]
fn a_knob_on_a_module_is_turned_by_dragging_and_put_back_by_a_double_click() {
    let (mut display, synth) = with_a_synth();
    let params = display.app.descriptor("noot.synth").unwrap().params.as_slice();
    let cutoff = params.iter().position(|p| p.name.as_str() == "cutoff").unwrap();
    let value = |display: &Display| display.app.doc().module(synth).unwrap().params[cutoff];
    let before = value(&display);
    let knob = on_its_box(&display, "CUTOFF") - vec2(0.0, 23.0);

    display.drag(knob, knob + vec2(0.0, 30.0));
    assert!(value(&display) < before, "down is less: {} from {before}", value(&display));
    assert_eq!(display.app.undo_label(), Some("Change Lead cutoff"));
    display.click_on("Undo");
    assert_eq!(value(&display), before, "the whole drag is one step");

    display.drag(knob, knob + vec2(0.0, -30.0));
    assert!(value(&display) > before, "up is more");
    display.double_click(knob);
    assert_eq!(value(&display), before, "a double click puts it back where the module starts it");
}

#[test]
fn a_module_is_added_from_the_list_and_deleted_with_the_delete_key() {
    let mut display = Display::new();
    display.click_on("+ Add module");
    assert!(display.app.view.adding);
    display.click_on("Inputs");
    display.click_on("Simple synth");
    assert_eq!(display.app.doc().modules.len(), 2);
    assert!(!display.app.view.adding, "the list closes");
    assert!(matches!(display.app.view.selected, Selected::Module(_)), "and the new module is selected");

    display.press(Key::Delete);
    assert_eq!(display.app.doc().modules.len(), 1);
}

#[test]
fn in_a_low_window_a_page_of_the_list_of_modules_scrolls_to_the_ones_at_its_end() {
    let mut display = Display::new();
    display.size = vec2(1280.0, 480.0);
    display.click_on("+ Add module");
    display.click_on("Inputs");
    let last = display.find("Woodwind");
    assert!(last.y > display.size.y, "the column of synths is longer than the window is high");

    display.scroll(display.find("Acid synth"), 400.0);
    display.settle();
    let last = display.find("Woodwind");
    assert!(last.y < display.size.y - 8.0, "{last}");
    assert!(display.shows("Favourites") && display.shows("Plugins"), "the buttons of the pages stay where they are");
    display.click(last);
    assert_eq!(display.app.doc().modules.len(), 2, "and it can be clicked there");
}

#[test]
fn modules_added_one_after_another_do_not_land_on_top_of_each_other() {
    let mut display = Display::new();
    for _ in 0..2 {
        // Tab opens the list at the favourites, and once more shows the inputs.
        display.press(Key::Tab);
        display.press(Key::Tab);
        // The list is at the left of the floor. A synth says "Simple synth" on its box too.
        display.click(display.all("Simple synth")[0]);
    }
    let doc = display.app.doc();
    assert_eq!(doc.modules.len(), 3);
    assert_ne!(doc.modules[1].pos, doc.modules[2].pos);
}

#[test]
fn the_panel_beside_the_floor_shows_every_setting_of_the_selected_module() {
    let (mut display, _) = with_a_synth();
    assert!(display.shows("SETTINGS") && display.shows("Delete module"));
    assert!(display.shows("2.00 kHz"), "the cutoff, in words a musician reads");
    // A setting under the name of its group does not say that name again.
    let said = |name: &str| name.strip_prefix("filter ").unwrap_or(name).to_uppercase();
    let settings = display.app.descriptor("noot.synth").unwrap().params.as_slice();
    let names: Vec<String> = settings.iter().map(|param| said(param.name.as_str())).collect();
    // The panel of a synth is taller than the window: the last of its knobs are further down.
    let (shown, further_down): (Vec<&String>, Vec<&String>) = names.iter().partition(|name| display.shows(name));
    assert!(shown.len() > further_down.len(), "{further_down:?}");
    display.scroll(display.find("OSCILLATORS"), 400.0);
    for name in further_down {
        assert!(display.shows(name), "{name} is not in the panel");
    }

    display.click_on("Full view");
    assert!(!display.shows("SETTINGS"), "the button in the tools row puts the panel away");
    display.press(Key::F);
    assert!(display.shows("SETTINGS"), "and so does the F key");
    display.run(Action::Select(Selected::Nothing));
    assert!(!display.shows("SETTINGS"), "with nothing selected there is nothing to show");
}

#[test]
fn a_switch_in_the_panel_is_set_by_clicking_one_of_its_positions() {
    let (mut display, synth) = with_a_synth();
    display.click(display.beside("WAVE 1", "square"));
    assert_eq!(display.app.doc().module(synth).unwrap().params[0], 1.0, "the second position");
}

#[test]
fn the_beat_repeat_has_a_button_that_repeats_for_as_long_as_it_is_held() {
    let mut display = Display::new();
    let repeat = display.add("noot.repeat", [300.0, 200.0]);
    display.settle();
    let repeats = |display: &Display| display.app.doc().module(repeat).unwrap().params[noot_modules::repeat::REPEAT];
    // The button has the name of the setting. There is no switch with "off" and "on".
    assert!(display.shows("HOLD TO REPEAT") && !display.shows("on"));
    let button = display.find("Repeat");
    display.drag_and_hold(button, button, 3);
    assert_eq!(repeats(&display), 1.0, "pressed, it repeats");
    display.let_go(button);
    assert_eq!(repeats(&display), 0.0, "let go, it stops");

    // The right button of the mouse does not hold it: it opens the menu a knob has.
    display.right_click(button);
    assert!(display.shows("Automation track in the song"));
    assert_eq!(repeats(&display), 0.0);
    // One hold is one step of the history.
    assert_eq!(display.app.undo_label(), Some("Change Beat repeat repeat"));
    display.run(Action::Undo);
    assert_eq!(display.app.undo_label(), Some("Add Beat repeat"));
}

#[test]
fn a_module_is_renamed_in_the_panel_and_its_keys_are_not_taken_for_commands_or_notes() {
    let (mut display, synth) = with_a_synth();
    let field = *display.all("Lead").last().unwrap();
    display.click(field);
    assert!(!display.app.live().enabled(), "typing a name plays no notes");
    display.press(Key::Delete);
    assert_eq!(display.app.doc().modules.len(), 2, "Delete rubs out a letter, and not the module");

    display.press_with(CTRL, Key::A);
    display.type_text("Bass");
    display.press(Key::Enter);
    assert_eq!(display.app.doc().module(synth).unwrap().name, "Bass");
    assert!(display.app.live().enabled());
}

#[test]
fn esc_gives_up_a_name_that_is_being_typed_and_is_not_a_command_as_well() {
    let (mut display, synth) = with_a_synth();
    let field = *display.all("Lead").last().unwrap();
    display.click(field);
    // The list of modules to add is open. Esc is the key that shuts it.
    display.app.view.adding = true;
    display.type_text("Bass");
    display.press(Key::Escape);
    assert_eq!(display.app.doc().module(synth).unwrap().name, "Lead", "the name is as it was");
    assert!(display.app.view.adding, "that Esc was for the name");
    display.press(Key::Escape);
    assert!(!display.app.view.adding, "the next one shuts the list");
}

#[test]
fn a_name_that_was_typed_is_kept_when_a_tap_on_the_floor_or_on_a_tab_leaves_its_field() {
    // A tap on a touchpad: the button goes down and up before the next frame is drawn.
    let tap = |display: &mut Display, at: egui::Pos2| {
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        display.frame(vec![egui::Event::PointerMoved(at)], egui::Modifiers::NONE);
        display.frame(vec![button(true), button(false)], egui::Modifiers::NONE);
        display.settle();
    };
    for leaves_by in ["Main out", "Song"] {
        let (mut display, synth) = with_a_synth();
        display.click(*display.all("Lead").last().unwrap());
        display.press_with(CTRL, Key::A);
        display.type_text("Bass");
        // What is tapped is drawn before the panel, and takes the panel away.
        let at = display.all(leaves_by)[0];
        tap(&mut display, at);
        assert_eq!(display.app.doc().module(synth).unwrap().name, "Bass", "left by a tap on {leaves_by}");
    }
}

#[test]
fn a_selected_link_shows_where_it_runs_and_is_deleted_from_the_panel() {
    let (mut display, synth) = with_a_synth();
    display.run(Action::AddLink { from: synth, to: display.main_out() });
    let link = display.app.doc().links[0].id;
    display.run(Action::Select(Selected::Nothing));
    assert!(!display.shows("Link"));

    // A link is selected by the handle in the middle of it.
    let (from, to) = (display.all("M")[0] + vec2(45.0, 38.5), display.all("M")[1] + vec2(45.0 - 164.0, 38.5));
    display.click(from + (to - from) / 2.0);
    assert_eq!(display.app.view.selected, Selected::Link(link));
    assert!(display.shows("Lead to Main out") && display.shows("VOLUME"));

    display.click_on("Delete link");
    assert!(display.app.doc().links.is_empty());
}

/// 300 synths, named "Module 1" and up, 20 to a row.
fn large() -> Document {
    let mut edit = Edit::new(&Document::new("Large"));
    for i in 0..300 {
        let at = [(i % 20) as f32 * 230.0, (i / 20) as f32 * 150.0];
        common::module(&mut edit, "noot.synth", &format!("Module {}", i + 1), at);
    }
    edit.finish("").0
}

#[test]
fn a_large_project_seen_whole_is_drawn_without_its_small_print() {
    let mut display = Display::new();
    display.app.new_from(large());
    display.settle();
    assert!(display.shows("Module 1") && display.shows("Module 300"), "every module is in view");
    assert!(!display.shows("Simple synth"), "too small to read, so not drawn");
}

#[test]
fn modules_out_of_view_are_not_drawn() {
    let mut display = Display::new();
    display.app.new_from(large());
    display.settle();
    display.screen.graph.view = Rect::from_min_size(pos2(-50.0, -50.0), vec2(1920.0, 918.0));
    display.frame(Vec::new(), Modifiers::NONE);
    assert!(display.shows("Module 1"), "the first module is in the corner in view");
    assert!(display.shows("Simple synth"), "and close enough to read");
    assert!(!display.shows("Module 300"), "the last one is far below");
}

#[test]
fn a_time_knob_in_the_panel_is_switched_between_milliseconds_and_beats() {
    let mut display = Display::new();
    let delay = display.add("noot.delay", [200.0, 200.0]);
    let held = |display: &Display| display.app.doc().module(delay).unwrap().beats.get(&0).copied();
    assert!(display.shows("375 ms"));
    assert_eq!(display.count("MS"), 2, "the time of a delay and the release of its ducking are lengths of time");

    display.click_on("MS");
    assert_eq!(held(&display), Some(0.75));
    assert!(display.shows("BEAT") && display.shows("3/4 beat") && !display.shows("375 ms"));

    // The knob now turns through the lengths a beat divides into.
    // The panel is at the right. The transport and the module's box say TIME as well.
    let knob = *display.all("TIME").last().unwrap() - vec2(0.0, 25.0);
    display.drag(knob, knob + vec2(0.0, -20.0));
    assert_eq!(held(&display), Some(1.5), "two lengths on from three quarters of a beat");
    assert!(display.shows("1 1/2 beats"));
    display.double_click(knob);
    assert_eq!(held(&display), Some(1.0), "a double click puts it at one beat");

    display.click_on("BEAT");
    assert_eq!(held(&display), None);
    assert!(display.shows("500 ms"), "a beat at 120 beats a minute");
}

#[test]
fn every_built_in_effect_can_be_added_from_the_list() {
    let mut display = Display::new();
    for name in ["Delay", "Reverb", "Filter", "Distortion", "Equaliser", "Compressor"] {
        display.click_on("+ Add module");
        display.click_on("Effects");
        display.click_on(name);
        assert!(display.shows("Delete module"), "{name} is added and its panel is open");
    }
    assert_eq!(display.app.doc().modules.len(), 7);
}

#[test]
fn a_knob_that_moves_in_steps_follows_a_slow_drag() {
    let mut display = Display::new();
    let delay = display.add("noot.delay", [200.0, 200.0]);
    display.click_on("MS");
    let knob = *display.all("TIME").last().unwrap() - vec2(0.0, 25.0);
    // One pixel at a time: each is far less than a step of the knob. The first 6 pixels go by
    // before it is taken for a drag, and the next 20 turn the knob two steps.
    let button = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    display.frame(vec![Event::PointerMoved(knob)], Modifiers::NONE);
    display.frame(vec![button(knob, true)], Modifiers::NONE);
    for up in 1..=26 {
        display.frame(vec![Event::PointerMoved(knob - vec2(0.0, up as f32))], Modifiers::NONE);
    }
    display.frame(vec![button(knob - vec2(0.0, 26.0), false)], Modifiers::NONE);
    assert_eq!(display.app.doc().module(delay).unwrap().beats[&0], 1.5);
}
