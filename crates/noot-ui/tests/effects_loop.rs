//! The effects loop on the screen: its pad, its button, and the links that go round.

mod common;

use common::{Display, SCREEN};

/// How wide the panel beside the floor is.
const PANEL: f32 = 380.0;
use egui::{Modifiers, Pos2, pos2, vec2};
use noot_app::Action;
use noot_doc::Id;
use noot_modules::effects_loop::{A_B, CUT, DRY_WET, RETURN, SEND};

/// The settings of an effects loop: across its pad, up its pad, and its button.
fn settings(display: &Display, id: Id) -> [f32; 3] {
    let params = &display.app.doc().module(id).unwrap().params;
    [params[A_B], params[DRY_WET], params[CUT]]
}

/// Where these words are in the panel of the module, from the top down: the pad is above
/// the knobs.
fn in_the_panel(display: &Display, words: &str) -> Vec<Pos2> {
    let mut found: Vec<Pos2> = display.all(words).into_iter().filter(|at| at.x > SCREEN.x - PANEL).collect();
    found.sort_by(|a, b| a.y.total_cmp(&b.y));
    found
}

#[test]
fn the_panel_of_an_effects_loop_has_a_pad_for_its_two_fades_with_a_knob_for_each() {
    let mut display = Display::new();
    let around = display.add("noot.effects_loop", [300.0, 200.0]);
    display.settle();
    assert!(display.shows("INPUTS AND EFFECTS"));
    assert_eq!(in_the_panel(&display, "A/B").len(), 2, "in the corner of the pad, and under its knob");
    assert_eq!(in_the_panel(&display, "DRY/WET").len(), 2);
    assert_eq!(settings(&display, around), [0.0, 0.0, 0.0], "a new one passes input A through dry");

    // Its names are in two corners of the pad: up at the top left, across at the bottom right.
    let (up, across) = (in_the_panel(&display, "DRY/WET")[0], in_the_panel(&display, "A/B")[0]);
    display.click(pos2(across.x, up.y));
    assert_eq!(settings(&display, around), [1.0, 1.0, 0.0], "the top right corner: input B, and only what comes back");
    assert_eq!(display.app.undo_label(), Some("Change Effects loop a/b and dry/wet"));

    display.drag(pos2(across.x, up.y), pos2(up.x - 40.0, across.y));
    assert_eq!(settings(&display, around), [0.0, 0.0, 0.0], "dragged to the bottom left corner");

    // A knob has the menu that every knob has.
    display.right_click(in_the_panel(&display, "DRY/WET")[1] - vec2(0.0, 25.0));
    assert!(display.shows("Automation track in the song"));
}

#[test]
fn the_button_of_an_effects_loop_cuts_for_as_long_as_it_is_held_and_leaves_the_pad_alone() {
    let mut display = Display::new();
    let around = display.add("noot.effects_loop", [300.0, 200.0]);
    display.run(Action::SetParam { module: around, param: DRY_WET, value: 0.25, done: true });
    display.settle();
    assert!(display.shows("HOLD TO CUT"));
    let button = display.find("Cut/fx");
    display.drag_and_hold(button, button, 3);
    assert_eq!(settings(&display, around), [0.0, 0.25, 1.0]);
    display.let_go(button);
    assert_eq!(settings(&display, around), [0.0, 0.25, 0.0]);
}

#[test]
fn the_button_of_an_effects_loop_stays_down_for_as_long_as_the_mouse_holds_it() {
    let mut display = Display::new();
    let around = display.add("noot.effects_loop", [300.0, 200.0]);
    display.settle();
    let button = display.find("Cut/fx");
    // Three seconds, and the pointer wanders off the button meanwhile.
    let away = button + vec2(60.0, 40.0);
    display.drag_and_hold(button, away, 180);
    assert_eq!(settings(&display, around)[2], 1.0, "still down after three seconds");
    display.let_go(away);
    assert_eq!(settings(&display, around)[2], 0.0, "up when the mouse lets go, wherever that is");
}

#[test]
fn a_click_with_shift_keeps_the_button_of_an_effects_loop_down_until_the_next_click() {
    let mut display = Display::new();
    let around = display.add("noot.effects_loop", [300.0, 200.0]);
    display.settle();
    let button = display.find("Cut/fx");
    display.click_with(Modifiers::SHIFT, button);
    assert_eq!(settings(&display, around)[2], 1.0, "it stays down when the mouse lets go");
    assert_eq!(display.app.undo_label(), Some("Change Effects loop cut/fx"));

    display.click_with(Modifiers::SHIFT, button);
    assert_eq!(settings(&display, around)[2], 1.0, "another click with Shift keeps it down");

    display.drag_and_hold(button, button, 3);
    assert_eq!(settings(&display, around)[2], 1.0, "a press without Shift holds it");
    display.let_go(button);
    assert_eq!(settings(&display, around)[2], 0.0, "and lets it go");

    // Keeping it down is one step of the history, and letting it go is the next.
    display.run(Action::Undo);
    assert_eq!(settings(&display, around)[2], 1.0);
    display.run(Action::Undo);
    assert_eq!(settings(&display, around)[2], 0.0);
    assert_eq!(display.app.undo_label(), Some("Add Effects loop"));
}

/// The M button on the box of the module with this name: it is near the right end of the head.
fn m_of(display: &Display, name: &str) -> Pos2 {
    let line = display.all(name)[0].y;
    display.all("M").into_iter().find(|at| (at.y - line).abs() < 10.0).unwrap()
}

/// The output of a module that has one, in the middle of its right edge, and its input.
fn output_of(display: &Display, name: &str) -> Pos2 {
    m_of(display, name) + vec2(45.0, 38.5)
}

fn input_of(display: &Display, name: &str) -> Pos2 {
    m_of(display, name) + vec2(45.0 - 164.0, 38.5)
}

/// The middle of the box of the module with this name.
fn box_of(display: &Display, name: &str) -> Pos2 {
    m_of(display, name) + vec2(45.0 - 82.0, 38.5)
}

/// Input A or input B of the effects loop on the floor: the ring beside that letter, on the
/// left edge of its box.
fn input_beside(display: &Display, letter: &str) -> Pos2 {
    let edge = input_of(display, "Loop").x;
    let letter = display.all(letter).into_iter().find(|at| (at.x - edge - 12.0).abs() < 6.0).unwrap();
    pos2(edge, letter.y)
}

/// The pair of the effects loop on the floor: the way out to the effects is the ring to the
/// left of "FX" on the bottom edge of its box, and the way back is the ring to the right.
fn send_and_return(display: &Display) -> [Pos2; 2] {
    let fx = display.find("FX");
    [fx + vec2(-22.0, -10.0), fx + vec2(22.0, -10.0)]
}

/// An effects loop called Loop and a delay called Echo on the floor, with nothing selected.
fn a_loop_and_an_echo() -> (Display, Id, Id) {
    let mut display = Display::new();
    let around = display.add("noot.effects_loop", [200.0, 100.0]);
    let echo = display.add("noot.delay", [600.0, 400.0]);
    display.run(Action::RenameModule { id: around, name: "Loop".into() });
    display.run(Action::RenameModule { id: echo, name: "Echo".into() });
    display.run(Action::Select(noot_app::Selected::Nothing));
    (display, around, echo)
}

/// The only link on the floor that goes into this module: where it comes from, and its input.
fn into(display: &Display, module: Id) -> (Id, usize) {
    let links = &display.app.doc().links;
    let [link] = links.iter().filter(|link| link.to == module).collect::<Vec<_>>()[..] else {
        panic!("one link into it: {}", display.app.status)
    };
    (link.from, link.to_port)
}

#[test]
fn the_box_of_an_effects_loop_says_which_of_its_ports_is_which() {
    let (mut display, ..) = a_loop_and_an_echo();
    display.settle();
    // A letter is beside each of the two inputs, A above B.
    assert!(input_beside(&display, "A").y < input_beside(&display, "B").y);

    // "FX" is just under the middle of the bottom edge of the box, which is 103 high. The way
    // out to the effects and the way back are on that edge, one to each side of it.
    let (middle, fx, [out, back]) = (box_of(&display, "Loop"), display.find("FX"), send_and_return(&display));
    let under = fx.y - (middle.y + 51.5);
    assert!((fx.x - middle.x).abs() < 2.0 && (10.0..14.0).contains(&under), "{fx} is under {middle} by {under}");

    // An arrow is beside each: its head is a triangle, and its tip is the corner that is alone.
    let points = |beside: Pos2| {
        let heads: Vec<_> = display.filled.iter().filter(|s| s.len() == 3 && s[0].distance(beside) < 20.0).collect();
        let [head] = heads[..] else { panic!("one arrow beside each: {heads:?}") };
        (head[0].y - head[1].y).signum()
    };
    assert_eq!(points(out), 1.0, "the arrow at the way out points down, away from the box");
    assert_eq!(points(back), -1.0, "the arrow at the way back points up, to the box");
}

#[test]
fn links_from_the_send_of_an_effects_loop_and_back_to_its_return_close_the_loop() {
    let (mut display, around, echo) = a_loop_and_an_echo();
    let [out, back] = send_and_return(&display);
    display.drag(out, input_of(&display, "Echo"));
    assert!(display.shows("Loop send to Echo"), "{}", display.app.status);
    display.run(Action::Select(noot_app::Selected::Nothing));

    display.drag(output_of(&display, "Echo"), back);
    let [out, back] = &display.app.doc().links[..] else { panic!("two links: {}", display.app.status) };
    assert_eq!((out.from, out.from_port, out.to, out.to_port), (around, SEND, echo, 0));
    assert_eq!((back.from, back.from_port, back.to, back.to_port), (echo, 0, around, RETURN));
    assert!(display.shows("Echo to the return input of Loop"));
}

#[test]
fn the_links_of_the_send_and_of_the_return_go_downwards_from_the_box_and_the_others_sideways() {
    let (mut display, around, echo) = a_loop_and_an_echo();
    display.run(Action::AddLinkFrom { from: around, output: SEND, to: echo, input: 0 });
    display.run(Action::AddLinkTo { from: echo, to: around, input: RETURN });
    display.run(Action::AddLink { from: around, to: display.main_out() });
    display.settle();
    // Each link is a curve: it sets off towards its second point, and comes in from its third.
    let [sent, back, out] = &display.bends[..] else { panic!("three links: {:?}", display.bends) };
    assert!(sent[1].x == sent[0].x && sent[1].y > sent[0].y, "it leaves the send downwards: {sent:?}");
    assert!(sent[2].y == sent[3].y && sent[2].x < sent[3].x, "and comes to the echo from its left: {sent:?}");
    assert!(back[2].x == back[3].x && back[2].y > back[3].y, "it comes to the return from below: {back:?}");
    assert!(out[1].y == out[0].y && out[1].x > out[0].x, "the main output leaves to the right: {out:?}");
}

#[test]
fn a_link_from_an_effect_of_the_loop_goes_to_its_return_wherever_on_the_loop_it_is_let_go() {
    // Nothing else can take it: what the loop sent out can come back to its return alone.
    for let_go_on in ["the box", "input A", "input B"] {
        let (mut display, around, echo) = a_loop_and_an_echo();
        display.run(Action::AddLinkFrom { from: around, output: SEND, to: echo, input: 0 });
        display.run(Action::Select(noot_app::Selected::Nothing));
        let at = match let_go_on {
            "the box" => box_of(&display, "Loop"),
            "input A" => input_beside(&display, "A"),
            _ => input_beside(&display, "B"),
        };
        display.drag(output_of(&display, "Echo"), at);
        assert_eq!(into(&display, around), (echo, RETURN), "let go on {let_go_on}: {}", display.app.status);
    }
}

#[test]
fn a_link_from_a_module_that_is_no_effect_of_the_loop_goes_to_the_input_it_is_let_go_on() {
    let (mut display, around, echo) = a_loop_and_an_echo();
    display.drag(output_of(&display, "Echo"), input_beside(&display, "B"));
    assert_eq!(into(&display, around), (echo, 1));
}

#[test]
fn a_link_that_would_bring_the_output_of_an_effects_loop_back_to_it_is_refused_and_says_what_can_come_back() {
    // The main output of the loop feeds the echo, and not its send.
    for let_go_on in ["the box", "the return"] {
        let (mut display, around, echo) = a_loop_and_an_echo();
        display.run(Action::AddLink { from: around, to: echo });
        display.run(Action::Select(noot_app::Selected::Nothing));
        let at = if let_go_on == "the box" { box_of(&display, "Loop") } else { send_and_return(&display)[1] };
        display.drag(output_of(&display, "Echo"), at);
        assert_eq!(display.app.doc().links.len(), 1, "let go on {let_go_on}");
        assert_eq!(
            display.app.status,
            "the output of Loop comes back to its own return. Only what leaves by its send can come back"
        );
    }
}
