//! The mixer view of the module editor: the modules as the channels of a mixing desk, and
//! the meters of what the sound card is sent.

mod common;

use common::Display;
use egui::{Key, Pos2, vec2};
use noot_app::{Action, Selected};
use noot_doc::{Dynamics, Gate, Id};

/// A sine called Lead that holds one note, linked to the main output, shown in the mixer.
/// Returns (display, sine, link).
fn desk() -> (Display, Id, Id) {
    let mut display = Display::new();
    let sine = display.add("noot.sine", [200.0, 200.0]);
    display.run(Action::RenameModule { id: sine, name: "Lead".into() });
    display.run(Action::AddLink { from: sine, to: display.main_out() });
    display.run(Action::AddPattern(sine));
    display.run(Action::EnterNote(0));
    display.run(Action::ShowTab(noot_app::Tab::Modules));
    display.run(Action::Select(Selected::Module(sine)));
    display.click_on("Mixer");
    // The engine only runs here when it is asked to, and it takes up one change of the
    // project at a time: this brings it up to date with all of the above.
    display.play_on(1024);
    display.play_on(1024);
    let link = display.app.doc().links[0].id;
    (display, sine, link)
}

/// The handle of the fader of the strip so many from the left, while it stands at 0 dB: it is
/// level with the "0" of its scale.
fn fader(display: &Display, strip: usize) -> Pos2 {
    display.all("0")[strip] + vec2(31.0, 0.0)
}

/// How far down the screen it is from one mark of a fader's scale to another.
fn from_mark_to_mark(display: &Display, from: &str, to: &str) -> f32 {
    display.all(to)[0].y - display.all(from)[0].y
}

fn volume(display: &Display, module: Id) -> f32 {
    display.app.doc().module(module).unwrap().volume
}

#[test]
fn the_module_editor_shows_the_same_modules_as_a_graph_or_as_a_mixing_desk() {
    let (mut display, _, _) = desk();
    assert!(display.app.view.mixer);
    assert!(display.shows("2 strips - the same modules as the graph, drawn as a mixing desk"));
    assert!(display.shows("Lead") && display.shows("Sine"), "a strip has the name and the kind of its module");
    assert!(display.shows("LINKS TO") && display.shows("PAN") && display.shows("CPU"));
    assert!(!display.shows("+ Add module"), "modules are added in the graph");

    display.click_on("Graph");
    assert!(!display.app.view.mixer && display.shows("+ Add module") && !display.shows("LINKS TO"));
    display.press(Key::F2);
    assert!(display.app.view.mixer, "the key of the module editor, pressed again, changes the view too");
}

#[test]
fn dragging_a_fader_down_turns_the_module_down_in_one_step() {
    let (mut display, sine, _) = desk();
    let handle = fader(&display, 0);
    display.drag(handle, handle + vec2(0.0, from_mark_to_mark(&display, "0", "-6")));
    let level = volume(&display, sine);
    assert!((-7.0..-5.0).contains(&level), "from the 0 of the scale to its -6: {level}");
    assert!(display.shows(&format!("{level:.1}")), "the figure under the fader");

    display.press_with(egui::Modifiers::CTRL, Key::Z);
    assert_eq!(volume(&display, sine), 0.0, "one undo takes the whole drag back");
}

#[test]
fn a_fader_dragged_to_the_bottom_reads_minus_infinity_and_a_double_click_puts_it_back() {
    let (mut display, sine, _) = desk();
    let handle = fader(&display, 0);
    display.drag(handle, handle + vec2(0.0, 2000.0));
    assert_eq!(volume(&display, sine), noot_doc::SILENT);
    assert!(display.count("-inf") >= 3, "the bottom of each scale, and now the figure under this fader");

    display.double_click(handle);
    assert_eq!(volume(&display, sine), 0.0);
}

#[test]
fn a_fader_with_no_room_to_travel_in_a_low_window_stays_where_it_is_when_it_is_taken_hold_of() {
    let (mut display, sine, _) = desk();
    // Around the height that leaves the faders no room at all.
    for high in (500..=540).rev() {
        display.size = vec2(1280.0, high as f32);
        display.frame(Vec::new(), Default::default());
        if display.all("0").is_empty() {
            continue;
        }
        // Sideways only: the fader is not asked to go up or down.
        let handle = fader(&display, 0);
        display.drag(handle, handle + vec2(3.0, 0.0));
        assert_eq!(volume(&display, sine), 0.0, "at {high} points");
    }
}

#[test]
fn the_fader_of_an_output_is_its_own_volume_so_there_is_only_one_on_the_way_out() {
    let (mut display, _, _) = desk();
    let handle = fader(&display, 1);
    display.drag(handle, handle + vec2(0.0, from_mark_to_mark(&display, "0", "-6")));
    let out = display.app.doc().module(display.main_out()).unwrap().clone();
    assert!((-7.0..-5.0).contains(&out.params[0]), "{}", out.params[0]);
    assert_eq!(out.volume, 0.0);
    assert!(!display.shows("VOLUME"), "its strip has the fader, and no volume knob beside it");
}

#[test]
fn the_pan_knob_of_a_strip_moves_the_module_to_one_side() {
    let (mut display, sine, _) = desk();
    assert_eq!(display.count("C"), 2, "both strips start in the middle");
    let knob = display.all("PAN")[0] - vec2(0.0, 23.0);
    display.drag(knob, knob - vec2(0.0, 40.0));
    let pan = display.app.doc().module(sine).unwrap().pan;
    assert!(pan > 0.2, "dragging up turns it to the right: {pan}");
    assert!(display.shows(&format!("R {:.0}", pan * 100.0)));
}

#[test]
fn a_strip_lists_its_links_with_their_volume_and_their_marks() {
    let (mut display, sine, link) = desk();
    // The name of the output is on its own strip, and on the link of the strip that feeds it.
    assert_eq!(display.count("Main out"), 2);
    assert!(display.shows("Sound card"), "an output goes to the sound card");

    let gate = Some(Gate { level: -40.0, release: 100.0 });
    display.run(Action::SetLinkGate { id: link, gate, done: true });
    display.run(Action::SetLinkDynamics { id: link, dynamics: Some(Dynamics::Limiter { ceiling: -1.0 }), done: true });
    display.run(Action::MuteLink { id: link, muted: true });
    assert!(display.shows("MGL"), "muted, gate and limiter: the same marks as on the link in the graph");

    // Dragging the link turns the link down, and leaves the fader alone.
    let row = display.all("Main out")[0];
    display.drag(row, row + vec2(0.0, 100.0));
    let turned = display.app.doc().link(link).unwrap().volume;
    assert!(turned < -5.0, "{turned}");
    assert!(display.shows(&format!("{turned:.1}")));
    assert_eq!(volume(&display, sine), 0.0);

    display.click(display.all("Main out")[0]);
    assert_eq!(display.app.view.selected, Selected::Link(link));
}

#[test]
fn a_strip_has_the_mute_solo_and_bypass_of_its_module() {
    let (mut display, sine, _) = desk();
    display.click(display.all("M")[0]);
    assert!(display.app.doc().module(sine).unwrap().mute);
    display.click(display.all("S")[0]);
    assert!(display.app.doc().module(sine).unwrap().solo);
    display.click(display.all("M")[1]);
    assert!(display.app.doc().module(display.main_out()).unwrap().mute, "each strip has its own");
}

#[test]
fn a_click_on_a_strip_selects_its_module_and_the_arrow_keys_work_on_it() {
    let (mut display, sine, _) = desk();
    display.click_on("Sound card out");
    assert_eq!(display.app.view.selected, Selected::Module(display.main_out()));
    display.press(Key::ArrowLeft);
    assert_eq!(display.app.view.selected, Selected::Module(sine));
    display.press(Key::ArrowDown);
    assert_eq!(volume(&display, sine), -1.0);
    assert!(display.shows("-1.0"));
}

#[test]
fn the_meters_beside_the_outputs_show_what_is_being_played() {
    let (mut display, sine, _) = desk();
    for name in ["LOUDNESS", "SPECTRUM", "STEREO / PHASE", "SCOPE", "LEVEL"] {
        assert!(display.shows(name), "{name}");
    }
    assert!(display.shows("-inf dBTP") && display.shows("correlation +0.00"), "nothing has been played yet");
    assert!(display.shows("No clipping") && display.shows("0 clips since play started"));

    display.press(Key::Space);
    display.play_on(48_000);
    assert!(!display.shows("-inf dBTP"), "the true peak of the note");
    assert!(display.shows("correlation +1.00") && display.shows("Mono compatible"), "a sine in the middle");
    assert!(display.shows(&format!("{:.1}", display.app.heard().integrated())), "the loudness of all of it so far");

    // The sine at its full level with its fader pushed up is more than the sound card can take.
    display.run(Action::SetParam { module: sine, param: 0, value: 1.0, done: true });
    display.run(Action::SetModuleVolume { id: sine, volume: 6.0, done: true });
    display.play_on(1024);
    display.play_on(4800);
    assert!(display.shows("Clipping") && !display.shows("No clipping"));

    display.run(Action::SetModuleVolume { id: sine, volume: 0.0, done: true });
    display.run(Action::SetParam { module: sine, param: 0, value: 0.5, done: true });
    display.play_on(1024);
    display.play_on(4800);
    assert!(display.shows("Clipping"), "the lamp stays lit until it is put out");
    display.click_on("Reset");
    assert!(display.shows("No clipping") && display.shows("0 clips since play started"));
}
