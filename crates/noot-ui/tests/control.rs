//! Control links in the module editor: a modulator is wired to a knob, and the link's
//! settings are in the panel beside the floor.

mod common;

use common::Display;
use egui::{Event, Modifiers, PointerButton, Pos2, vec2};
use noot_app::{Action, Selected, show_value};
use noot_doc::{Control, Curve, Id, Link, LinkKind};
use noot_modules::{filter, sine};

/// A sine and, below it, an LFO called Wobble. Returns (display, LFO, sine).
fn an_lfo_and_a_sine() -> (Display, Id, Id) {
    let mut display = Display::new();
    let sine = display.add("noot.sine", [200.0, 100.0]);
    let lfo = display.add("noot.lfo", [200.0, 400.0]);
    display.run(Action::RenameModule { id: lfo, name: "Wobble".into() });
    display.run(Action::Select(Selected::Nothing));
    (display, lfo, sine)
}

fn control_links(display: &Display) -> Vec<Link> {
    let links = display.app.doc().links.iter();
    links.filter(|link| link.kind == LinkKind::Control).map(|link| Link::clone(link)).collect()
}

/// The output of the module with this name: the dot in the middle of the right edge of its
/// box, which is right of and below its M button.
fn output_of(display: &Display, name: &str) -> Pos2 {
    let line = display.find(name).y;
    let m = display.all("M").into_iter().find(|at| (at.y - line).abs() < 10.0).unwrap();
    m + vec2(45.0, 38.5)
}

/// The middle of the knob on a module's box that has this name under it.
fn knob_on_the_box(display: &Display, name: &str) -> Pos2 {
    display.all(name)[0] - vec2(0.0, 23.0)
}

/// The middle of the knob in the panel that has this name under it.
fn knob_in_the_panel(display: &Display, name: &str) -> Pos2 {
    *display.all(name).last().unwrap() - vec2(0.0, 25.0)
}

#[test]
fn a_modulator_is_linked_to_a_setting_by_dragging_from_its_output_onto_the_knob() {
    let (mut display, lfo, sine) = an_lfo_and_a_sine();
    display.drag(output_of(&display, "Wobble"), knob_on_the_box(&display, "ATTACK"));

    let [link] = &control_links(&display)[..] else { panic!("one control link: {}", display.app.status) };
    assert_eq!((link.from, link.to, link.to_port), (lfo, sine, sine::ATTACK));
    assert!(display.shows("Control link") && display.shows("Wobble moves Sine attack"), "its settings are shown");
    assert!(display.shows("LFO - moves 1"), "and the modulator says how many settings it moves");
}

#[test]
fn a_modulator_let_go_of_beside_the_knobs_makes_no_link_and_says_what_to_do() {
    let (mut display, ..) = an_lfo_and_a_sine();
    display.add("noot.filter", [500.0, 250.0]);
    display.run(Action::Select(Selected::Nothing));
    display.drag(output_of(&display, "Wobble"), display.find("Filter"));
    assert!(control_links(&display).is_empty());
    assert!(display.shows("Drop Wobble on a knob of Filter to move that setting with it"));
}

/// A filter whose cutoff the LFO moves, with the link selected. Returns (display, link, filter).
fn a_moving_cutoff() -> (Display, Id, Id) {
    let (mut display, lfo, _) = an_lfo_and_a_sine();
    let filter = display.add("noot.filter", [500.0, 250.0]);
    display.run(Action::AddControl { from: lfo, to: filter, param: filter::CUTOFF });
    let link = control_links(&display)[0].id;
    (display, link, filter)
}

/// What the filter says about its cutoff: its unit and its range.
fn cutoff(display: &Display) -> &'static noot_module_api::Param {
    &display.app.descriptor("noot.filter").unwrap().params.as_slice()[filter::CUTOFF]
}

fn control(display: &Display, link: Id) -> Control {
    display.app.doc().link(link).unwrap().control.unwrap()
}

#[test]
fn the_panel_of_a_control_link_sets_its_range_its_multiplier_and_its_curve() {
    let (mut display, link, _) = a_moving_cutoff();
    assert!(display.shows("Wobble moves Filter cutoff"));
    assert!(display.shows("20 Hz") && display.shows("20.00 kHz"), "a new link goes over the whole range");
    assert!(display.shows("x 1.00"));

    let to = knob_in_the_panel(&display, "TO");
    display.drag(to, to + vec2(0.0, 50.0));
    let max = control(&display, link).max;
    assert!((1000.0..20_000.0).contains(&max), "dragging down brings the top of the range down: {max}");
    assert!(display.shows(&show_value(cutoff(&display), max)));

    let multiplier = knob_in_the_panel(&display, "MULTIPLIER");
    display.drag(multiplier, multiplier + vec2(0.0, 30.0));
    let times = control(&display, link).multiplier;
    assert!((0.0..1.0).contains(&times), "{times}");
    assert!(display.shows(&format!("x {times:.2}")));

    display.click_on("Exp");
    assert_eq!(control(&display, link).curve, Curve::Exp);
}

#[test]
fn the_base_value_in_the_panel_of_a_control_link_is_the_knob_of_the_setting_itself() {
    let (mut display, _, filter) = a_moving_cutoff();
    let cutoff = |display: &Display| display.app.doc().module(filter).unwrap().params[filter::CUTOFF];
    assert_eq!(cutoff(&display), 1000.0);
    let base = knob_in_the_panel(&display, "BASE");
    display.drag(base, base - vec2(0.0, 30.0));
    assert!(cutoff(&display) > 1000.0, "dragging up turns the cutoff up");
}

#[test]
fn the_panel_of_a_control_link_says_where_the_setting_is_now() {
    let (mut display, _, filter) = a_moving_cutoff();
    // A quarter of a second on, the wave of the LFO is at its top and so is the cutoff.
    display.play_on(1024);
    display.play_on(12_000);
    let now = display.app.moved(filter, filter::CUTOFF).unwrap();
    assert!(now > 15_000.0, "{now}");
    assert!(display.shows(&format!("now {}", show_value(cutoff(&display), now))));
}

#[test]
fn a_control_link_is_muted_and_deleted_in_its_panel() {
    let (mut display, link, _) = a_moving_cutoff();
    display.click_on("Mute");
    assert!(display.app.doc().link(link).unwrap().muted);
    assert!(display.shows("MUTED"), "the link is marked where it is drawn");

    display.click_on("Delete link");
    assert!(control_links(&display).is_empty());
}

#[test]
fn a_setting_is_linked_to_a_modulator_from_the_menu_of_its_knob_in_the_full_view() {
    let (mut display, lfo, sine) = an_lfo_and_a_sine();
    display.run(Action::Select(Selected::Module(sine)));
    display.right_click(knob_in_the_panel(&display, "RELEASE"));
    assert!(display.shows("MOVE RELEASE WITH"));

    // The name of the LFO is on its box, and in the menu to the right of that.
    let in_the_menu = *display.all("Wobble").last().unwrap();
    display.click(in_the_menu);
    let [link] = &control_links(&display)[..] else { panic!("one control link: {}", display.app.status) };
    assert_eq!((link.from, link.to, link.to_port), (lfo, sine, sine::RELEASE));
    assert!(display.shows("Wobble moves Sine release"));
}

#[test]
fn the_menu_of_a_knob_adds_an_lfo_that_moves_it() {
    let mut display = Display::new();
    let sine = display.add("noot.sine", [200.0, 100.0]);
    display.right_click(knob_in_the_panel(&display, "RELEASE"));
    display.click_on("Add an LFO here");
    let [link] = &control_links(&display)[..] else { panic!("one control link: {}", display.app.status) };
    assert_eq!((link.to, link.to_port), (sine, sine::RELEASE));
    assert!(display.shows("LFO moves Sine release"), "the new link is shown, to set how far it goes");
    assert!(display.shows("LFO - moves 1"), "and the new LFO is on the floor");
}

#[test]
fn a_modulator_that_moves_nothing_says_so_on_its_box_and_what_to_do() {
    let (mut display, lfo, sine) = an_lfo_and_a_sine();
    assert!(display.shows("Moves nothing yet") && display.shows("Drag from the port onto a knob"));

    display.run(Action::AddControl { from: lfo, to: sine, param: sine::LEVEL });
    assert!(display.shows("LFO - moves 1"));
    assert!(!display.shows("Moves nothing yet") && !display.shows("Drag from the port onto a knob"));
}

#[test]
fn the_panel_of_a_modulator_lists_what_it_moves_and_a_line_shows_that_link() {
    let (mut display, lfo, sine) = an_lfo_and_a_sine();
    display.run(Action::AddControl { from: lfo, to: sine, param: sine::LEVEL });
    display.run(Action::Select(Selected::Module(lfo)));
    let level = &display.app.descriptor("noot.sine").unwrap().params.as_slice()[sine::LEVEL];
    let range = format!("{} to {}", show_value(level, level.min), show_value(level, level.max));
    assert!(display.shows("MOVES") && display.shows("Sine level") && display.shows(&range));

    display.click_on("Sine level");
    let [link] = &control_links(&display)[..] else { panic!("one control link") };
    assert_eq!(display.app.view.selected, Selected::Link(link.id));
    assert!(display.shows("Control link") && display.shows("Wobble moves Sine level"));
}

#[test]
fn the_panel_of_a_modulator_has_it_move_another_setting() {
    let (mut display, lfo, sine) = an_lfo_and_a_sine();
    display.run(Action::Select(Selected::Module(lfo)));
    assert!(display.shows("Nothing yet. Drag from its port onto a knob, or:"));

    display.click_on("Move another setting");
    assert!(display.shows("SINE"), "the settings of every other module, under its name");
    display.click_on("release");
    let [link] = &control_links(&display)[..] else { panic!("one control link: {}", display.app.status) };
    assert_eq!((link.from, link.to, link.to_port), (lfo, sine, sine::RELEASE));
    assert!(display.shows("Wobble moves Sine release"));
}

#[test]
fn pointing_at_a_setting_that_is_moved_says_what_moves_it() {
    let (mut display, lfo, sine) = an_lfo_and_a_sine();
    display.run(Action::AddControl { from: lfo, to: sine, param: sine::ATTACK });
    display.run(Action::Select(Selected::Nothing));
    display.rest_on(knob_on_the_box(&display, "ATTACK"));
    assert!(display.shows("Moved by Wobble"), "on the box of the module");

    display.run(Action::Select(Selected::Module(sine)));
    display.rest_on(knob_in_the_panel(&display, "ATTACK"));
    assert!(display.shows("Moved by Wobble"), "and in its panel");
    display.rest_on(knob_in_the_panel(&display, "RELEASE"));
    assert!(!display.shows("Moved by Wobble"), "a setting that nothing moves says nothing");
}

#[test]
fn while_a_modulator_is_being_linked_the_pointer_says_where_to_let_go() {
    let (mut display, ..) = an_lfo_and_a_sine();
    let (from, to) = (output_of(&display, "Wobble"), knob_on_the_box(&display, "ATTACK"));
    let button = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    display.frame(vec![Event::PointerMoved(from)], Modifiers::NONE);
    display.frame(vec![button(from, true)], Modifiers::NONE);
    display.frame(vec![Event::PointerMoved(from + (to - from) / 2.0)], Modifiers::NONE);
    display.frame(vec![Event::PointerMoved(to)], Modifiers::NONE);
    assert!(display.shows("Let go on a knob to move it"), "and the knobs it can go on are lit");

    display.frame(vec![button(to, false)], Modifiers::NONE);
    display.settle();
    assert!(!display.shows("Let go on a knob to move it"));
    assert_eq!(control_links(&display).len(), 1);
}

#[test]
fn a_modulator_let_go_of_beside_the_knobs_lists_every_setting_of_the_module_to_pick_from() {
    let (mut display, lfo, _) = an_lfo_and_a_sine();
    let filter = display.add("noot.filter", [500.0, 250.0]);
    display.run(Action::Select(Selected::Nothing));
    display.drag(output_of(&display, "Wobble"), display.find("Filter"));
    assert!(display.shows("MOVE A SETTING OF FILTER"));

    display.click_on("resonance");
    let [link] = &control_links(&display)[..] else { panic!("one control link: {}", display.app.status) };
    assert_eq!((link.from, link.to, link.to_port), (lfo, filter, filter::RESONANCE));
    assert!(!display.shows("MOVE A SETTING OF FILTER"), "the list has gone");
}

#[test]
fn the_list_of_settings_goes_with_a_click_beside_it() {
    let (mut display, ..) = an_lfo_and_a_sine();
    display.add("noot.filter", [500.0, 250.0]);
    display.run(Action::Select(Selected::Nothing));
    display.drag(output_of(&display, "Wobble"), display.find("Filter"));
    assert!(display.shows("MOVE A SETTING OF FILTER"));

    display.click(display.find("Sine"));
    assert!(!display.shows("MOVE A SETTING OF FILTER"));
    assert!(control_links(&display).is_empty());
}

#[test]
fn a_knob_on_a_box_has_the_menu_of_the_knob_in_the_panel() {
    let (mut display, lfo, sine) = an_lfo_and_a_sine();
    display.right_click(knob_on_the_box(&display, "ATTACK"));
    assert!(display.shows("MOVE ATTACK WITH") && display.shows("Add an LFO here"));
    assert!(display.shows("Tag for the controller editor") && display.shows("MIDI learn"));

    // The name of the LFO is on its box, and in the menu to the right of that.
    let in_the_menu = *display.all("Wobble").last().unwrap();
    display.click(in_the_menu);
    let [link] = &control_links(&display)[..] else { panic!("one control link: {}", display.app.status) };
    assert_eq!((link.from, link.to, link.to_port), (lfo, sine, sine::ATTACK));
    assert!(display.shows("Wobble moves Sine attack"));
}

#[test]
fn the_menu_of_a_knob_gives_its_setting_an_automation_track_in_the_song() {
    let mut display = Display::new();
    let sine = display.add("noot.sine", [200.0, 100.0]);
    display.right_click(knob_in_the_panel(&display, "LEVEL"));
    display.click_on("Automation track in the song");
    // The level of a new sine is half way up its knob, and the track is level there.
    let track = display.app.doc().automation_of(sine, sine::LEVEL).expect("a track for the level").clone();
    assert_eq!(track.line.points, [(0, 0.5)]);
    assert!(display.shows("Sine level has an automation track: draw its line in the song editor"));

    // The menu says that the setting has one, and a setting has no second track.
    display.right_click(knob_in_the_panel(&display, "LEVEL"));
    assert!(display.shows("has one"));
    display.click_on("Automation track in the song");
    assert_eq!(display.app.doc().automation.len(), 1);
    assert!(display.shows("Sine level has an automation track already: it is in the song editor"));

    display.rest_on(knob_in_the_panel(&display, "LEVEL"));
    assert!(display.shows("Moved by its automation track in the song"));
}
