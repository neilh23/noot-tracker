//! MIDI learn, worked with the mouse and the keys.

mod common;

use common::Display;
use egui::{Key, pos2, vec2};
use noot_app::{Action, LiveSettings, NewController, Selected, Tab};
use noot_doc::{Id, MidiLink, MidiTarget, ParamRef};
use noot_modules::sine;

/// A sine called Lead, and a knob for its level on the first view of the controller editor,
/// which is shown with the knob selected. Returns (display, the level, the knob).
fn on_stage() -> (Display, ParamRef, Id) {
    let mut display = Display::new();
    let sine = display.add("noot.sine", [200.0, 200.0]);
    display.run(Action::RenameModule { id: sine, name: "Lead".into() });
    display.run(Action::ShowTab(Tab::Controllers));
    let level = ParamRef { module: sine, param: sine::LEVEL };
    display.run(Action::AddController { new: NewController::Knob(level), pos: Some([100.0, 100.0]) });
    let Selected::Controller(knob) = display.app.view.selected else { panic!("no knob was added") };
    display.play_on(2048);
    (display, level, knob)
}

/// The hardware moves the controller of this number on its first channel, and a moment goes by.
fn turn(display: &mut Display, number: u8, to: u8) {
    display.app.live().control(0, number, to);
    for _ in 0..10 {
        display.play_on(256);
    }
}

#[test]
fn the_panel_of_a_controller_learns_a_control_of_the_hardware_and_forgets_it() {
    let (mut display, _, knob) = on_stage();
    let target = MidiTarget::Controller { id: knob, axis: 0 };
    assert!(display.shows("MIDI") && display.shows("none"), "no control moves it yet");

    display.click_on("Learn");
    assert_eq!(display.app.learning(), Some(target));
    assert!(display.shows("move a control"), "the panel says what it waits for");
    assert!(display.shows("LEARN"), "and so does the controller itself");

    turn(&mut display, 20, 64);
    assert_eq!(display.app.learned(target), Some(&MidiLink { channel: 0, control: 20, target }));
    assert!(display.shows("CC 20 - ch 1"), "the panel names the control");
    assert!(display.shows("CC 20"), "and the controller carries its number");
    assert!(!display.shows("LEARN") && !display.shows("move a control"));

    display.click_on("Forget");
    assert_eq!(display.app.learned(target), None);
    assert!(display.shows("none") && !display.shows("CC 20"));
}

#[test]
fn l_in_the_controller_editor_waits_for_a_control_to_move_the_selected_controller() {
    let (mut display, _, knob) = on_stage();
    display.press(Key::L);
    assert_eq!(display.app.learning(), Some(MidiTarget::Controller { id: knob, axis: 0 }));
    assert!(display.shows("Move a control of the MIDI hardware: it will move Lead level"));
    display.press(Key::L);
    assert_eq!(display.app.learning(), None);
}

#[test]
fn a_knob_that_the_hardware_turns_is_drawn_where_the_hardware_has_it() {
    let (mut display, level, knob) = on_stage();
    // The value jumps to the control, with nothing to catch up with.
    display.run(Action::SetLive(LiveSettings { soft_takeover: false, ..Default::default() }));
    // The first move teaches the control. The audio thread had it before it was learned.
    display.run(Action::LearnMidi(MidiTarget::Controller { id: knob, axis: 0 }));
    turn(&mut display, 20, 64);
    // With nothing selected, no panel shows the ends of the way of the knob.
    display.run(Action::Select(Selected::Nothing));
    turn(&mut display, 20, 127);
    assert!(display.shows("100 %"), "the level, under the knob");
    turn(&mut display, 20, 0);
    assert!(display.shows("0 %") && !display.shows("100 %"));
    assert_eq!(display.app.doc().module(level.module).unwrap().params[level.param], 0.0);
}

#[test]
fn a_setting_of_a_module_learns_a_control_from_its_menu_and_forgets_it_there() {
    let (mut display, level, _) = on_stage();
    display.run(Action::ShowTab(Tab::Modules));
    display.run(Action::Select(Selected::Module(level.module)));
    let knob_in_the_panel = *display.all("LEVEL").last().unwrap() - vec2(0.0, 25.0);
    display.right_click(knob_in_the_panel);
    display.click_on("MIDI learn");
    assert_eq!(display.app.learning(), Some(MidiTarget::Param(level)));

    turn(&mut display, 21, 64);
    assert_eq!(display.app.learned(MidiTarget::Param(level)).map(|link| link.control), Some(21));
    display.right_click(knob_in_the_panel);
    assert!(display.shows("CC 21 - ch 1"), "the menu names the control that moves the setting");
    display.click_on("Forget the MIDI control");
    assert!(display.app.doc().midi.is_empty());
}

#[test]
fn the_controls_learned_in_a_project_are_kept_as_a_setup_on_the_settings_page_and_used_from_there() {
    let (mut display, _, knob) = on_stage();
    let target = MidiTarget::Controller { id: knob, axis: 0 };
    display.run(Action::LearnMidi(target));
    turn(&mut display, 20, 64);
    display.run(Action::ShowTab(Tab::Settings));
    display.turn_to("HARDWARE SETUPS");
    assert!(display.shows("None yet. A setup keeps the MIDI controls learned in a project, for other projects."));

    // The name is typed into the field at the end of the line, and Enter saves the setup.
    let line = display.find("Save the controls learned in this project as");
    display.click(pos2(570.0, line.y));
    display.type_text("Desk");
    display.press(Key::Enter);
    assert_eq!(display.app.setups(), ["Desk"]);
    assert!(display.shows("Saved the setup Desk: 1 control") && display.shows("Desk"));

    display.run(Action::ForgetMidi(target));
    display.click_on("Use in this project");
    assert_eq!(display.app.learned(target).map(|link| link.control), Some(20));
    assert!(display.shows("Desk: 1 of 1 control matched by name in this project"));
}
