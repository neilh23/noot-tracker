//! Text fits its place: no text is drawn over other text. A name that the program gives is
//! whole, and a name that the user gives is cut off before what is beside it.

mod common;

use common::Display;
use egui::vec2;
use noot_app::{Action, Cursor, HelpSize, NewController, Selected, Tab};
use noot_doc::{ControllerKind, Corners, Curve, ParamRef, Position, Way};

const LONG: &str = "with a much longer name than most";

/// Gives every module and every group a long name, and the pattern in the editor too.
fn long_names(display: &mut Display) {
    let doc = display.app.doc().clone();
    for module in &doc.modules {
        display.run(Action::RenameModule { id: module.id, name: format!("{} {LONG}", module.name) });
    }
    for group in &doc.groups {
        display.run(Action::RenameGroup { id: group.id, name: format!("{} {LONG}", group.name) });
    }
    if let Some(pattern) = display.app.pattern().cloned() {
        display.run(Action::RenamePattern(format!("{} {LONG}", pattern.name)));
    }
}

/// The text with a long name in it that the edge of its place cuts off. The field that a name
/// is typed in is such a place, and the only one there should be: everywhere else the program
/// ends the name itself, before what is beside it.
fn cut_by_an_edge(display: &mut Display) -> Vec<String> {
    let long = |line: &String| line.starts_with("cut off") && line.to_lowercase().contains(LONG);
    display.misfits().into_iter().filter(long).collect()
}

#[test]
fn the_box_and_the_panel_of_every_kind_of_module_have_no_text_over_other_text() {
    for table in noot_modules::MODULES {
        let mut display = Display::new();
        let kind = table.descriptor.id.as_str();
        // As "+ Add module" adds it: with the knobs on its box that a new module has.
        display.run(Action::AddModule { kind: kind.into(), pos: [400.0, 300.0] });
        display.settle();
        assert_eq!(display.over_each_other(), Vec::<String>::new(), "{kind}");
    }
}

#[test]
fn no_text_in_the_panel_of_any_kind_of_module_lies_partly_under_a_control() {
    // A switch with long positions is a value with a button to each side: laid side by side,
    // its positions lie over the end of its name.
    for table in noot_modules::MODULES {
        let mut display = Display::new();
        let kind = table.descriptor.id.as_str();
        display.run(Action::AddModule { kind: kind.into(), pos: [400.0, 300.0] });
        display.settle();
        let covered: Vec<String> =
            display.misfits().into_iter().filter(|line| line.starts_with("partly covered")).collect();
        assert_eq!(covered, Vec::<String>::new(), "{kind}");
    }
}

#[test]
fn the_name_of_a_kind_of_module_is_whole_on_its_box() {
    for table in noot_modules::MODULES {
        let mut display = Display::new();
        display.run(Action::AddModule { kind: table.descriptor.id.as_str().into(), pos: [400.0, 300.0] });
        display.run(Action::Select(Selected::Nothing));
        display.settle();
        let name = table.descriptor.name.as_str();
        let cut: Vec<String> =
            display.misfits().into_iter().filter(|line| line.contains(&format!("\"{name}\""))).collect();
        assert_eq!(cut, Vec::<String>::new(), "the head and the foot of the box of {name}");
    }
}

#[test]
fn long_names_are_cut_off_before_what_is_beside_them_in_the_module_editor() {
    let mut display = Display::new();
    let synth = display.add("noot.synth", [300.0, 200.0]);
    let player = display.add("noot.sampler", [300.0, 420.0]);
    let lfo = display.add("noot.lfo", [600.0, 420.0]);
    let out = display.main_out();
    display.run(Action::AddLink { from: synth, to: out });
    display.run(Action::AddControl { from: lfo, to: synth, param: 5 });
    let links: Vec<u64> = display.app.doc().links.iter().map(|link| link.id).collect();
    display.run(Action::Select(Selected::Module(synth)));
    display.run(Action::SelectAlso(player));
    display.run(Action::GroupSelected);
    long_names(&mut display);
    display.settle();
    assert_eq!(display.over_each_other(), Vec::<String>::new(), "the floor, and the panel of the group");
    assert_eq!(cut_by_an_edge(&mut display).len(), 1, "only the field for the name of the group");

    for selected in [synth, lfo] {
        display.run(Action::Select(Selected::Module(selected)));
        display.settle();
        assert_eq!(display.over_each_other(), Vec::<String>::new(), "the panel of a module");
        assert_eq!(cut_by_an_edge(&mut display).len(), 1, "only the field for the name of the module");
    }
    for link in links {
        display.run(Action::Select(Selected::Link(link)));
        display.settle();
        assert_eq!(display.over_each_other(), Vec::<String>::new(), "the panel of a link");
        assert_eq!(cut_by_an_edge(&mut display), Vec::<String>::new(), "what the link joins ends in its panel");
    }
    display.run(Action::ShowMixer(true));
    display.settle();
    assert_eq!(display.over_each_other(), Vec::<String>::new(), "the mixer");
    assert_eq!(cut_by_an_edge(&mut display), Vec::<String>::new(), "the mixer");
}

#[test]
fn a_very_long_name_stays_inside_the_box_of_its_module() {
    let mut display = Display::new();
    display.add("noot.synth", [480.0, 200.0]);
    // The later of two modules is drawn over the earlier one.
    let named = display.add("noot.synth", [300.0, 200.0]);
    let name = format!("A synth {LONG}, and longer still than any that was tried before it");
    display.run(Action::RenameModule { id: named, name });
    display.run(Action::Select(Selected::Nothing));
    display.settle();
    assert_eq!(display.over_each_other(), Vec::<String>::new(), "it does not reach the box beside it");
    assert_eq!(cut_by_an_edge(&mut display), Vec::<String>::new());
    assert!(display.shows(", octave 4"), "the transport still says which octave the keys play");
}

#[test]
fn long_names_are_cut_off_before_what_is_beside_them_in_the_pattern_and_song_editors() {
    let mut display = Display::new();
    let synth = display.add("noot.synth", [300.0, 200.0]);
    let lfo = display.add("noot.lfo", [600.0, 200.0]);
    display.run(Action::AddPattern(synth));
    display.run(Action::AddParamColumn { module: synth, param: 5 });
    long_names(&mut display);
    // A variation says in its panel which pattern it follows.
    display.run(Action::AddVariationHere);
    display.run(Action::ShowTab(Tab::Pattern));
    display.settle();
    assert!(display.shows("VARIATION"), "the panel of a variation");
    assert_eq!(display.over_each_other(), Vec::<String>::new(), "the pattern editor");
    assert_eq!(cut_by_an_edge(&mut display).len(), 1, "only the field for the name of the pattern");
    assert!(display.shows("Fill"), "the tools still have all their buttons");

    // A pattern of lines lists them in its panel, each with the name of its module.
    display.run(Action::AddPattern(lfo));
    display.run(Action::AddLine(noot_modules::lfo::DEPTH));
    display.settle();
    assert!(display.shows("LINES"), "the panel of a pattern of lines");
    assert_eq!(display.over_each_other(), Vec::<String>::new(), "the lines of a pattern");
    assert_eq!(cut_by_an_edge(&mut display), Vec::<String>::new(), "the lines of a pattern");

    display.run(Action::ShowTab(Tab::Song));
    display.settle();
    assert_eq!(display.over_each_other(), Vec::<String>::new(), "the song editor");
    assert_eq!(cut_by_an_edge(&mut display), Vec::<String>::new(), "the song editor");

    display.run(Action::ShowHistory(true));
    display.settle();
    assert_eq!(display.over_each_other(), Vec::<String>::new(), "the history");
    assert_eq!(cut_by_an_edge(&mut display), Vec::<String>::new(), "the history");
}

#[test]
fn long_names_are_cut_off_before_what_is_beside_them_on_the_controllers() {
    let mut display = Display::new();
    let synth = display.add("noot.synth", [300.0, 200.0]);
    let (cutoff, volume) = (ParamRef { module: synth, param: 5 }, ParamRef { module: synth, param: 17 });
    for tag in [cutoff, volume] {
        display.run(Action::TagParam { module: tag.module, param: tag.param, on: true });
    }
    display.run(Action::ShowTab(Tab::Controllers));
    // A pad says in each corner what it sets there, and a fader between two settings says
    // at each end which.
    display.run(Action::AddController { new: NewController::Viewport, pos: Some([20.0, 20.0]) });
    let pad = display.app.desk().unwrap().controllers[0].id;
    let sets = vec![
        Corners { target: cutoff, values: [200.0, 2000.0, 200.0, 2000.0] },
        Corners { target: volume, values: [1.0, 1.0, 0.0, 0.0] },
    ];
    let kind = ControllerKind::Viewport { sets, curves: [Curve::Linear; 2], at: [0.5; 2] };
    display.run(Action::SetController { id: pad, kind, done: true });
    display.run(Action::AddController { new: NewController::CrossFader, pos: Some([420.0, 20.0]) });
    let fader = display.app.desk().unwrap().controllers[1].id;
    let ends = [cutoff, volume].map(|target| Some(Way { target, from: 0.0, to: 1.0, curve: Curve::Linear }));
    display.run(Action::SetController { id: fader, kind: ControllerKind::CrossFader { ends, at: 0.5 }, done: true });
    // A switch lists in its panel what each position sets.
    display.run(Action::AddController { new: NewController::Switch, pos: Some([20.0, 320.0]) });
    let switch = display.app.desk().unwrap().controllers[2].id;
    let positions = ["Verse", "Chorus"].map(|name| Position { name: name.into(), sets: vec![(cutoff, 800.0)] });
    let kind = ControllerKind::Switch { positions: positions.to_vec(), at: 0 };
    display.run(Action::SetController { id: switch, kind, done: true });
    long_names(&mut display);
    display.settle();
    assert_eq!(display.over_each_other(), Vec::<String>::new(), "the desk and the list of tagged settings");
    assert_eq!(cut_by_an_edge(&mut display), Vec::<String>::new(), "the desk and the list of tagged settings");

    for (controller, panel) in [(pad, "the panel of the pad"), (switch, "the panel of the switch")] {
        display.run(Action::Select(Selected::Controller(controller)));
        display.settle();
        assert_eq!(display.over_each_other(), Vec::<String>::new(), "{panel}");
        assert_eq!(cut_by_an_edge(&mut display), Vec::<String>::new(), "{panel}");
    }
}

#[test]
fn in_a_narrow_window_the_tools_of_the_pattern_editor_keep_every_button() {
    let mut display = Display::new();
    let synth = display.add("noot.synth", [300.0, 200.0]);
    display.run(Action::AddPattern(synth));
    display.run(Action::ShowTab(Tab::Pattern));
    display.settle();
    assert!(display.shows("Edit step") && display.shows("Columns"), "in a wide window the tools say all");

    display.size = vec2(1280.0, 720.0);
    display.settle();
    assert_eq!(display.over_each_other(), Vec::<String>::new());
    for button in ["Follow", "As heard", "Chord helper", "Pan", "Delay", "Tune", "Chance", "Cond", "Fill"] {
        assert!(display.find(button).x < display.size.x - 20.0, "{button} is in the window");
    }
    assert!(display.shows("Step") && !display.shows("Edit step"), "the names are short, to make room");
}

#[test]
fn the_bigger_help_lists_every_key_at_any_width_of_the_window() {
    let mut display = Display::new();
    let synth = display.add("noot.synth", [300.0, 200.0]);
    display.run(Action::AddPattern(synth));
    display.run(Action::ShowTab(Tab::Pattern));
    display.run(Action::SetHelp(HelpSize::Panel));
    for wide in [1920.0, 1366.0] {
        display.size = vec2(wide, 1080.0);
        display.settle();
        // The last of the keys that are listed in the pattern editor.
        for last in ["Record what is heard", "Octave up", "Play patterns"] {
            assert!(display.shows(last), "{last} at {wide}");
            assert!(display.find(last).x < wide - 20.0, "{last} is in the window at {wide}");
        }
        let cut: Vec<String> = display.misfits().into_iter().filter(|line| line.contains("cut off")).collect();
        let cut: Vec<&String> = cut.iter().filter(|line| line.contains("Record what is heard")).collect();
        assert!(cut.is_empty(), "{cut:?}");
    }
}

#[test]
fn in_a_narrow_window_the_chord_progression_editor_keeps_its_buttons_apart() {
    let mut display = Display::new();
    display.run(Action::ShowTab(Tab::Song));
    display.run(Action::ToggleChordEditor);
    display.size = vec2(1366.0, 768.0);
    display.settle();
    assert_eq!(display.over_each_other(), Vec::<String>::new());
    assert!(display.shows("Play progression") && !display.shows("Chord progression editor"));

    display.size = vec2(1920.0, 1080.0);
    display.settle();
    assert!(display.shows("Chord progression editor"), "where there is room, it has its title");
}

#[test]
fn in_a_narrow_window_the_hint_of_the_sample_editor_is_whole() {
    let mut display = Display::new();
    let kit = display.add("noot.sampler", [300.0, 200.0]);
    let path = display.quiet_then_loud("hit.wav");
    display.run(Action::LoadSample { module: kit, slot: 0, path });
    display.app.wait();
    display.run(Action::EditSample { module: kit, slot: 0 });
    display.size = vec2(1366.0, 768.0);
    display.settle();
    assert!(display.count("Clear slices") == 1, "the sample editor is shown");
    let hint: Vec<String> = display.misfits().into_iter().filter(|line| line.contains("A click on a slice")).collect();
    assert_eq!(hint, Vec::<String>::new());
}

#[test]
fn in_a_narrow_window_a_meter_of_the_transport_gives_way_to_its_buttons() {
    let mut display = Display::new();
    assert!(display.shows("CPU") && display.shows("MAIN OUT"), "in a wide window both meters are there");

    display.size = vec2(1200.0, 720.0);
    display.settle();
    assert!(display.shows("Capture") && display.shows("MAIN OUT"));
    assert!(!display.shows("CPU"), "it would lie over the buttons \"Click\" and \"Capture\"");
}

#[test]
fn the_list_of_effects_has_what_every_effect_does_inside_its_box() {
    // A beat slicer has effects of its own, so the list has both of its headings.
    let mut display = Display::new();
    let slicer = display.add("noot.slicer", [200.0, 200.0]);
    display.run(Action::AddPattern(slicer));
    display.run(Action::ShowTab(Tab::Pattern));
    display.run(Action::SetCursor { cursor: Cursor { row: 0, track: 0, part: 3 }, select: false });
    display.settle();
    let before = display.misfits();

    display.run(Action::ShowEffects(true));
    display.settle();
    assert!(display.shows("S   Retrigger") && display.shows("R   Reverse"), "the list is shown");
    let of_the_list: Vec<String> = display.misfits().into_iter().filter(|line| !before.contains(line)).collect();
    assert_eq!(of_the_list, Vec::<String>::new(), "what is long goes under the name, over as many lines as it takes");
}
