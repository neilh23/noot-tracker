//! The settings of a link, in the panel beside the floor, and its marks on the wire.

mod common;

use common::Display;
use egui::{Pos2, vec2};
use noot_app::Action;
use noot_doc::{Dynamics, Gate, Id, Link};

/// A synth called Lead linked to the main output. The new link is left selected, so its
/// settings are in the panel.
fn with_a_link() -> (Display, Id) {
    let mut display = Display::new();
    let synth = display.add("noot.synth", [200.0, 200.0]);
    display.run(Action::RenameModule { id: synth, name: "Lead".into() });
    display.run(Action::AddLink { from: synth, to: display.main_out() });
    let link = display.app.doc().links[0].id;
    (display, link)
}

fn link(display: &Display, id: Id) -> Link {
    Link::clone(display.app.doc().link(id).unwrap())
}

/// The middle of the knob that has this name under it.
fn knob(display: &Display, name: &str) -> Pos2 {
    display.find(name) - vec2(0.0, 25.0)
}

/// The small ring low on the right edge of the box of the module with this name, where its
/// note links start: right of and below its M button.
fn note_port_of(display: &Display, name: &str) -> Pos2 {
    let line = display.all(name)[0].y;
    let m = display.all("M").into_iter().find(|at| (at.y - line).abs() < 10.0).unwrap();
    m + vec2(45.0, 69.0)
}

#[test]
fn a_note_link_is_made_by_dragging_from_the_note_port_of_a_module_onto_another_module() {
    let mut display = Display::new();
    let keys = display.add("noot.sine", [200.0, 100.0]);
    let pad = display.add("noot.sine", [200.0, 400.0]);
    display.run(Action::RenameModule { id: keys, name: "Keys".into() });
    display.run(Action::RenameModule { id: pad, name: "Pad".into() });
    display.run(Action::Select(noot_app::Selected::Nothing));

    display.drag(note_port_of(&display, "Keys"), display.find("Pad"));
    let [link] = &display.app.doc().links[..] else { panic!("one link: {}", display.app.status) };
    assert_eq!((link.kind, link.from, link.to), (noot_doc::LinkKind::Note, keys, pad));

    // The new link is selected: the panel says what it does, and has no volume or pan.
    assert!(display.shows("Note link") && display.shows("Keys to Pad"));
    assert!(display.shows("Every note that plays Keys also plays Pad:"));
    assert!(!display.shows("VOLUME") && !display.shows("PAN"));
    display.click_on("Mute");
    assert!(display.app.doc().links[0].muted && display.shows("MUTED"));
    display.click_on("Delete link");
    assert!(display.app.doc().links.is_empty());
}

#[test]
fn a_link_let_go_of_on_the_key_input_of_a_gate_goes_to_that_input() {
    let mut display = Display::new();
    let kick = display.add("noot.sine", [200.0, 100.0]);
    let gate = display.add("noot.gate", [600.0, 400.0]);
    display.run(Action::RenameModule { id: kick, name: "Kick".into() });
    display.run(Action::RenameModule { id: gate, name: "Chop".into() });
    display.run(Action::Select(noot_app::Selected::Nothing));
    // On each box the M button is near the right end of the head. The output is in the middle
    // of the right edge, and the key input on the left edge, just under the head.
    let m_of = |display: &Display, name: &str| {
        let line = display.all(name)[0].y;
        display.all("M").into_iter().find(|at| (at.y - line).abs() < 10.0).unwrap()
    };
    let output = m_of(&display, "Kick") + vec2(45.0, 38.5);
    let key_input = m_of(&display, "Chop") + vec2(45.0 - 164.0, 20.0);
    // Its name is beside it, outside the box and over where its link comes in.
    let beside =
        |name: &Pos2| (0.0..24.0).contains(&(key_input.x - name.x)) && (0.0..14.0).contains(&(key_input.y - name.y));
    assert!(display.all("KEY").iter().any(beside), "{key_input}: {:?}", display.all("KEY"));

    display.drag(output, key_input);
    let [link] = &display.app.doc().links[..] else { panic!("one link: {}", display.app.status) };
    assert_eq!((link.from, link.to, link.to_port), (kick, gate, 1));
    assert!(display.shows("Kick to the key input of Chop"), "the panel of the link says where it goes");
}

#[test]
fn an_input_with_a_job_of_its_own_has_its_name_on_the_floor_and_a_numbered_input_has_none() {
    let mut display = Display::new();
    // The top bar says "KEY" once, for the key of the song.
    assert_eq!(display.count("KEY"), 1);
    for kind in ["noot.delay", "noot.compressor", "noot.gate"] {
        display.add(kind, [300.0, 300.0]);
        display.run(Action::Select(noot_app::Selected::Nothing));
        assert_eq!(display.count("KEY"), 2, "{kind}");
        display.run(Action::Undo);
    }
    display.add("noot.ring", [300.0, 300.0]);
    display.run(Action::Select(noot_app::Selected::Nothing));
    assert_eq!((display.count("CARRIER"), display.count("KEY")), (1, 1));
    display.run(Action::Undo);
    // The inputs of a mixer do the same job, and are counted from the top.
    display.add("noot.mixer", [300.0, 300.0]);
    display.run(Action::Select(noot_app::Selected::Nothing));
    assert!(!display.shows("IN 2") && display.count("KEY") == 1);
}

#[test]
fn a_link_pulled_from_an_output_of_a_splitter_onto_an_input_of_a_mixer_joins_those_two() {
    let mut display = Display::new();
    let splitter = display.add("noot.splitter", [200.0, 100.0]);
    let mixer = display.add("noot.mixer", [600.0, 400.0]);
    display.run(Action::RenameModule { id: splitter, name: "Fan".into() });
    display.run(Action::RenameModule { id: mixer, name: "Sum".into() });
    display.run(Action::Select(noot_app::Selected::Nothing));
    // The ports of each are in a row down its edge, from just under the head: the outputs of
    // the splitter on the right, the inputs of the mixer on the left.
    let m_of = |display: &Display, name: &str| {
        let line = display.all(name)[0].y;
        display.all("M").into_iter().find(|at| (at.y - line).abs() < 10.0).unwrap()
    };
    let port = |number: f32| 20.0 + 13.0 * (number - 1.0);
    let second_output = m_of(&display, "Fan") + vec2(45.0, port(2.0));
    let third_input = m_of(&display, "Sum") + vec2(45.0 - 164.0, port(3.0));

    display.drag(second_output, third_input);
    let [link] = &display.app.doc().links[..] else { panic!("one link: {}", display.app.status) };
    assert_eq!((link.from, link.from_port, link.to, link.to_port), (splitter, 1, mixer, 2));
    assert!(display.shows("Fan out 2 to the in 3 input of Sum"), "the panel of the link names both ends");
}

#[test]
fn the_panel_of_a_link_has_its_volume_its_pan_and_a_mute_button() {
    let (mut display, id) = with_a_link();
    assert!(display.shows("Lead to Main out") && display.shows("VOLUME") && display.shows("PAN"));
    assert!(display.shows("C"), "the pan starts in the middle");

    let pan = knob(&display, "PAN");
    display.drag(pan, pan - vec2(0.0, 40.0));
    let panned = link(&display, id).pan;
    assert!(panned > 0.1, "dragging up turns it to the right: {panned}");
    assert!(display.shows(&format!("R {:.0}", panned * 100.0)));

    assert!(!display.shows("MUTED"));
    display.click_on("Mute");
    assert!(link(&display, id).muted);
    assert!(display.shows("MUTED"), "the link is marked where it is drawn");
    display.click_on("Mute");
    assert!(!link(&display, id).muted);
}

#[test]
fn a_gate_is_switched_on_in_the_panel_and_the_link_shows_when_it_is_shut() {
    let (mut display, id) = with_a_link();
    assert!(!display.shows("THRESHOLD"), "a gate that is off has no knobs");
    display.click_on("On");
    assert_eq!(link(&display, id).gate, Some(Gate { level: -40.0, release: 100.0 }));
    assert!(display.shows("-40.0 dB") && display.shows("100 ms"));
    assert_eq!(display.count("GATE"), 2, "the heading in the panel, and the mark on the link");

    let threshold = knob(&display, "THRESHOLD");
    display.drag(threshold, threshold - vec2(0.0, 40.0));
    let raised = link(&display, id).gate.unwrap().level;
    assert!(raised > -35.0, "dragging up raises the threshold: {raised}");

    // A compressor on the link has a threshold of its own, lower in the panel.
    display.click_on("Compress");
    let thresholds = display.all("THRESHOLD");
    assert_eq!(thresholds.len(), 2);
    let of_the_compressor = thresholds.iter().copied().max_by(|a, b| a.y.total_cmp(&b.y)).unwrap();
    let knob = of_the_compressor - vec2(0.0, 25.0);
    display.drag(knob, knob - vec2(0.0, 40.0));
    let Some(Dynamics::Compressor { threshold, .. }) = link(&display, id).dynamics else { panic!() };
    assert!(threshold > -18.0 && link(&display, id).gate.unwrap().level == raised, "only that of the compressor");
    display.click_on("None");

    // Nothing is playing, so the gate shuts. The engine only runs here when it is asked to,
    // and it takes up one change of the project at a time: the first run brings it up to date.
    display.play_on(1024);
    display.play_on(48_000);
    assert!(display.shows("SHUT") && display.count("GATE") == 1);

    display.click_on("Off");
    assert_eq!(link(&display, id).gate, None);
    assert!(!display.shows("THRESHOLD") && !display.shows("SHUT"));
}

#[test]
fn a_limiter_or_a_compressor_is_chosen_in_the_panel_and_marked_on_the_link() {
    let (mut display, id) = with_a_link();
    display.click_on("Limit");
    assert_eq!(link(&display, id).dynamics, Some(Dynamics::Limiter { ceiling: -1.0 }));
    assert!(display.shows("CEILING") && display.shows("-1.0 dB") && display.shows("LIMIT"));

    display.click_on("Compress");
    assert_eq!(link(&display, id).dynamics, Some(Dynamics::Compressor { threshold: -18.0, ratio: 4.0, makeup: 0.0 }));
    assert!(display.shows("THRESHOLD") && display.shows("-18.0 dB") && display.shows("4.0 to 1"));
    assert!(display.shows("COMP") && !display.shows("LIMIT") && !display.shows("CEILING"));

    let ratio = knob(&display, "RATIO");
    display.drag(ratio, ratio - vec2(0.0, 40.0));
    let Some(Dynamics::Compressor { threshold, ratio, .. }) = link(&display, id).dynamics else { panic!() };
    assert!(ratio > 5.0 && threshold == -18.0, "only the ratio was turned: {ratio} to 1 over {threshold} dB");

    // What the compressor takes away is made up for with the gain after it.
    let makeup = knob(&display, "MAKEUP GAIN");
    display.drag(makeup, makeup - vec2(0.0, 40.0));
    let Some(Dynamics::Compressor { makeup, .. }) = link(&display, id).dynamics else { panic!() };
    assert!(makeup > 2.0 && makeup <= 24.0, "{makeup} dB");

    display.click_on("None");
    assert_eq!(link(&display, id).dynamics, None);
    assert!(!display.shows("COMP") && !display.shows("RATIO"));
}

#[test]
fn a_right_click_on_a_source_offers_an_arpeggiator_that_plays_it() {
    let mut display = Display::new();
    let sine = display.add("noot.sine", [200.0, 250.0]);
    // With nothing selected, the only "Sine" on the screen is the name on its box.
    display.run(Action::Select(noot_app::Selected::Nothing));
    display.right_click(display.find("Sine"));
    display.click_on("Add an arpeggiator");

    let doc = display.app.doc().clone();
    let [link] = &doc.links[..] else { panic!("one link: {}", display.app.status) };
    let arpeggiator = doc.module(link.from).unwrap();
    assert_eq!((link.kind, arpeggiator.kind.as_str(), link.to), (noot_doc::LinkKind::Note, "noot.arp", sine));
    assert!(display.shows("Arpeggiator"), "the new arpeggiator is on the floor");
    // Its step is held in beats, so its knob says a length in beats.
    assert!(display.shows("1/4 beat"));

    // The panel of the link says what goes along it.
    display.run(Action::Select(noot_app::Selected::Link(link.id)));
    assert!(
        display.shows("Arpeggiator to Sine") && display.shows("Arpeggiator plays Sine with the notes it sends out:")
    );
    display.run(Action::Toggle(arpeggiator.id, noot_app::Flag::Bypass));
    assert!(display.shows("Every note that plays Arpeggiator also plays Sine:"), "bypassed, it changes nothing");
}

#[test]
fn a_module_that_plays_no_notes_has_no_menu_for_an_arpeggiator() {
    let mut display = Display::new();
    display.add("noot.delay", [200.0, 250.0]);
    display.run(Action::Select(noot_app::Selected::Nothing));
    display.right_click(display.find("Delay"));
    assert!(!display.shows("Add an arpeggiator"));
}
