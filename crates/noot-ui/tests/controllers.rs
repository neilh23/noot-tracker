//! The controller editor, worked with the mouse and the keys.

mod common;

use common::{CTRL, Display};
use egui::{Event, Key, Modifiers, PointerButton, Pos2, pos2, vec2};
use noot_app::{Action, NewController, Selected, Tab};
use noot_doc::{Controller, ControllerKind, Corners, Curve, Id, ParamRef, Position, Way};
use noot_modules::{filter, sine};
use noot_ui::desk;

/// A sine called Lead and a filter, with the level of the sine and the cutoff of the filter
/// tagged, shown in the controller editor. Returns (display, level, cutoff).
fn with_tags() -> (Display, ParamRef, ParamRef) {
    let mut display = Display::new();
    let filter = display.add("noot.filter", [500.0, 200.0]);
    let sine = display.add("noot.sine", [200.0, 200.0]);
    display.run(Action::RenameModule { id: sine, name: "Lead".into() });
    let level = ParamRef { module: sine, param: sine::LEVEL };
    let cutoff = ParamRef { module: filter, param: filter::CUTOFF };
    for tag in [level, cutoff] {
        display.run(Action::TagParam { module: tag.module, param: tag.param, on: true });
    }
    display.run(Action::ShowTab(Tab::Controllers));
    (display, level, cutoff)
}

/// The same, with a controller of this kind for the level of the Lead at (100, 100) on the
/// desk, and nothing selected. A knob is 112 by 161, and so are the others made from it.
fn with_a(kind: fn(Way) -> ControllerKind) -> (Display, ParamRef, Id) {
    let (mut display, level, _) = with_tags();
    display.run(Action::AddController { new: NewController::Knob(level), pos: Some([100.0, 100.0]) });
    let id = display.app.desk().unwrap().controllers[0].id;
    let whole = Way { target: level, from: 0.0, to: 1.0, curve: Curve::Linear };
    display.run(Action::SetController { id, kind: kind(whole), done: true });
    display.run(Action::Select(Selected::Nothing));
    (display, level, id)
}

/// Where a place on the desk is on the screen. The desk starts at the right of the list of
/// tagged settings, whose heading is 22 points down from the top of the editor.
fn on_desk(display: &Display, across: f32, down: f32) -> Pos2 {
    pos2(desk::TAGGED + across, display.find("TAGGED SETTINGS").y - 22.0 + down)
}

fn value(display: &Display, of: ParamRef) -> f32 {
    display.app.doc().module(of.module).unwrap().params[of.param]
}

fn controller(display: &Display, id: Id) -> Controller {
    display.app.doc().controller(id).unwrap().1.clone()
}

/// Presses the mouse button at a place, or lets it go there.
fn mouse(display: &mut Display, at: Pos2, pressed: bool) {
    let button = Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
    display.frame(vec![Event::PointerMoved(at)], Modifiers::NONE);
    display.frame(vec![button], Modifiers::NONE);
    display.settle();
}

#[test]
fn f9_shows_the_controller_editor_which_says_how_to_begin() {
    let mut display = Display::new();
    display.press(Key::F9);
    assert_eq!(display.app.view.tab, Tab::Controllers);
    assert!(display.shows("Controller editor") && display.shows("TAGGED SETTINGS"));
    assert!(display.shows("None yet. Right-click a knob of"));
    assert!(display.shows("No view yet. The first controller makes one."));
}

#[test]
fn a_right_click_on_a_knob_of_a_module_tags_it_and_the_controller_editor_lists_it() {
    let mut display = Display::new();
    let sine = display.add("noot.sine", [200.0, 100.0]);
    let knob_in_the_panel = *display.all("LEVEL").last().unwrap() - vec2(0.0, 25.0);
    display.right_click(knob_in_the_panel);
    display.click_on("Tag for the controller editor");
    assert_eq!(display.app.doc().tagged, [ParamRef { module: sine, param: sine::LEVEL }]);
    assert!(display.shows("Undo: Tag Sine level for the controller editor"));

    display.press(Key::F9);
    assert!(display.shows("SINE") && display.shows("level") && display.shows("50 %"));
    assert!(display.shows("0 of 1 placed"));
}

#[test]
fn the_x_beside_a_tagged_setting_takes_its_tag_off() {
    let (mut display, _, cutoff) = with_tags();
    display.click(display.beside("level", "x"));
    assert_eq!(display.app.doc().tagged, [cutoff]);
    assert!(!display.shows("LEAD"));
}

#[test]
fn a_setting_dragged_from_the_list_onto_the_desk_becomes_a_knob_where_it_is_let_go() {
    let (mut display, level, _) = with_tags();
    display.drag(display.find("level"), on_desk(&display, 130.0, 70.0));
    let [knob] = &display.app.desk().unwrap().controllers[..] else { panic!("one knob: {}", display.app.status) };
    assert_eq!((knob.name.as_str(), knob.pos), ("Lead level", [120.0, 60.0]), "on the grid of 20 points");
    assert!(matches!(knob.kind, ControllerKind::Knob(way) if way.target == level));
    assert!(display.shows("LEAD LEVEL"), "its name on the desk");
    assert!(display.shows("1 of 2 placed"));
    assert!(display.shows("KNOB"), "the new knob is chosen, and the panel on the right is about it");
}

#[test]
fn a_knob_on_the_desk_is_turned_by_dragging_up_and_down_and_its_setting_goes_with_it() {
    let (mut display, level, _) = with_a(ControllerKind::Knob);
    let knob = on_desk(&display, 156.0, 180.0);
    display.drag(knob, knob - vec2(0.0, 45.0));
    assert!((value(&display, level) - 0.8).abs() < 0.01, "150 points is the whole of its travel");
    assert_eq!(display.count("80 %"), 2, "under the knob, and in the list of tagged settings");
    assert!(display.shows("Undo: Set Lead level"));

    display.press_with(CTRL, Key::Z);
    assert_eq!(value(&display, level), 0.5, "the drag is one step");
}

#[test]
fn a_slider_goes_to_where_it_is_pressed() {
    let (mut display, level, id) = with_a(ControllerKind::Slider);
    display.run(Action::ResizeController { id, size: [80.0, 300.0], done: true });
    // The slot of the slider runs from 36 points below the top of the controller to 36
    // above its bottom. A press just past an end of it is at that end.
    display.click(on_desk(&display, 140.0, 132.0));
    assert_eq!(value(&display, level), 1.0, "the top of the slot");
    display.click(on_desk(&display, 140.0, 368.0));
    assert_eq!(value(&display, level), 0.0, "and the bottom");
    display.click(on_desk(&display, 140.0, 193.0));
    assert!((value(&display, level) - 0.75).abs() < 0.01);
}

#[test]
fn a_button_that_is_held_is_on_for_as_long_as_the_mouse_button_is_down() {
    let (mut display, level, id) = with_a(|way| ControllerKind::Button { way, toggle: false });
    let button = on_desk(&display, 156.0, 190.0);
    mouse(&mut display, button, true);
    assert_eq!(value(&display, level), 1.0);
    mouse(&mut display, button, false);
    assert_eq!(value(&display, level), 0.0);
    assert!(display.shows("hold"));

    // Held for three seconds, with the pointer off the button by then.
    display.drag_and_hold(button, button + vec2(90.0, 0.0), 180);
    assert_eq!(value(&display, level), 1.0, "still on");
    display.let_go(button + vec2(90.0, 0.0));
    assert_eq!(value(&display, level), 0.0);

    display.click_with(Modifiers::SHIFT, button);
    assert_eq!(value(&display, level), 1.0, "a click with Shift keeps it on");
    display.click(button);
    assert_eq!(value(&display, level), 0.0, "and the next click lets it go");

    let way = Way { target: level, from: 0.0, to: 1.0, curve: Curve::Linear };
    display.run(Action::SetController { id, kind: ControllerKind::Button { way, toggle: true }, done: true });
    display.click(button);
    assert_eq!(value(&display, level), 1.0, "a toggle stays on when it is let go");
    display.click(button);
    assert_eq!(value(&display, level), 0.0, "until it is pressed again");
}

#[test]
fn the_plus_controller_menu_adds_the_kinds_that_set_more_than_one_setting() {
    let (mut display, ..) = with_tags();
    display.click_on("+ Controller");
    assert!(display.shows("A METER OF"));
    display.click_on("Cross-fader");
    let fader = &display.app.desk().unwrap().controllers[0];
    assert_eq!(fader.kind, ControllerKind::CrossFader { ends: [None, None], at: 0.5 });
    assert_eq!(display.count("CROSS-FADER"), 2, "on the desk, and at the top of its panel");
    assert!(display.shows("View 1"), "the first controller made the first view");
}

#[test]
fn the_panel_of_a_cross_fader_gives_each_end_a_setting_and_the_fader_goes_where_it_is_pressed() {
    let (mut display, level, cutoff) = with_tags();
    display.run(Action::AddController { new: NewController::CrossFader, pos: Some([20.0, 20.0]) });
    // The settings are named in the list on the left too: the copies in the menu are on the right.
    display.click(display.find("Choose a setting"));
    display.click(*display.all("level").last().unwrap());
    display.click_on("Choose a setting");
    display.click(*display.all("cutoff").last().unwrap());
    let whole = |target, from, to| Some(Way { target, from, to, curve: Curve::Linear });
    let ends = [whole(level, 0.0, 1.0), whole(cutoff, 20.0, 20_000.0)];
    let fader = &display.app.desk().unwrap().controllers[0];
    assert_eq!(fader.kind, ControllerKind::CrossFader { ends, at: 0.5 });

    // The slot of the fader runs from 24 points inside the left of the controller to 24
    // inside its right, 49 points down.
    display.click(on_desk(&display, 44.0, 69.0));
    assert_eq!(
        (value(&display, level), value(&display, cutoff)),
        (1.0, 20.0),
        "at the left the first is all the way up"
    );
    assert!(display.shows("100 : 0"));
    display.click(on_desk(&display, 416.0, 69.0));
    assert_eq!((value(&display, level), value(&display, cutoff)), (0.0, 20_000.0));
}

#[test]
fn the_dot_of_a_viewport_goes_where_it_is_pressed_and_blends_the_corners() {
    let (mut display, level, _) = with_tags();
    display.run(Action::AddController { new: NewController::Viewport, pos: Some([20.0, 20.0]) });
    let id = display.app.desk().unwrap().controllers[0].id;
    // Loud at the top and silent at the bottom.
    let sets = vec![Corners { target: level, values: [1.0, 1.0, 0.0, 0.0] }];
    let kind = ControllerKind::Viewport { sets, curves: [Curve::Linear; 2], at: [0.5; 2] };
    display.run(Action::SetController { id, kind, done: true });
    assert_eq!(display.count("Lead level 100 %"), 2, "what the two top corners set is written in them");

    // The box is 368 by 330: the dot moves in a field that starts 20 points in and 38 down.
    // A press just past an edge of the field is at that edge.
    display.click(on_desk(&display, 204.0, 52.0));
    assert_eq!(value(&display, level), 1.0, "the top edge");
    display.click(on_desk(&display, 204.0, 336.0));
    assert_eq!(value(&display, level), 0.0, "the bottom edge");
    display.drag(on_desk(&display, 204.0, 330.0), on_desk(&display, 100.0, 126.0));
    assert!((value(&display, level) - 0.75).abs() < 0.01, "a quarter of the way down: {}", value(&display, level));
}

#[test]
fn a_viewport_that_is_too_small_for_its_dot_to_move_still_sets_a_number_when_it_is_pressed() {
    let (mut display, level, _) = with_tags();
    display.run(Action::AddController { new: NewController::Viewport, pos: Some([20.0, 20.0]) });
    let id = display.app.desk().unwrap().controllers[0].id;
    let sets = vec![Corners { target: level, values: [1.0, 1.0, 0.0, 0.0] }];
    let kind = ControllerKind::Viewport { sets, curves: [Curve::Linear; 2], at: [0.5; 2] };
    display.run(Action::SetController { id, kind, done: true });
    // The smallest there is: 40 by 40. The field of the dot is no points wide, at 40 across.
    display.run(Action::ResizeController { id, size: [0.0, 0.0], done: true });
    display.run(Action::Select(Selected::Nothing));
    display.click(on_desk(&display, 40.0, 50.0));
    let ControllerKind::Viewport { at, .. } = controller(&display, id).kind else { panic!("it is a viewport") };
    assert!(at.iter().all(|along| along.is_finite()), "{at:?}");
    assert!(value(&display, level).is_finite());
}

#[test]
fn a_click_on_a_position_of_a_switch_puts_the_lever_there() {
    let (mut display, level, _) = with_tags();
    display.run(Action::AddController { new: NewController::Switch, pos: Some([20.0, 20.0]) });
    let id = display.app.desk().unwrap().controllers[0].id;
    let positions = vec![
        Position { name: "Verse".into(), sets: vec![(level, 0.3)] },
        Position { name: "Chorus".into(), sets: vec![(level, 0.9)] },
    ];
    display.run(Action::SetController { id, kind: ControllerKind::Switch { positions, at: 0 }, done: true });
    display.run(Action::Select(Selected::Nothing));
    assert!(display.shows("Lead level 30 %") && display.shows("Lead level 90 %"), "each position says what it sets");

    display.click_on("Chorus");
    assert_eq!(value(&display, level), 0.9);
    assert!(matches!(controller(&display, id).kind, ControllerKind::Switch { at: 1, .. }));
    assert!(display.shows("Switch: Chorus"));
}

#[test]
fn in_edit_layout_a_drag_moves_a_controller_on_the_grid_and_a_drag_of_its_corner_resizes_it() {
    let (mut display, level, id) = with_a(ControllerKind::Knob);
    display.press(Key::E);
    assert!(display.app.view.layout && display.shows("Controller editor - edit layout"));

    let middle = on_desk(&display, 156.0, 180.0);
    display.drag(middle, middle + vec2(47.0, 33.0));
    assert_eq!(controller(&display, id).pos, [140.0, 140.0], "147, 133 on a grid of 20");
    assert_eq!(value(&display, level), 0.5, "the knob was moved, not turned");
    assert_eq!(display.app.view.selected, Selected::Controller(id));
    assert!(display.shows("Undo: Move the controller Lead level"));

    // Its corner is now at 252, 301.
    let corner = on_desk(&display, 247.0, 296.0);
    display.drag(corner, corner + vec2(38.0, 22.0));
    assert_eq!(controller(&display, id).size, [160.0, 180.0], "150 by 183 on the grid");
    assert!(display.shows("160") && display.shows("180"), "the panel says how big it is");

    display.press(Key::E);
    assert!(!display.app.view.layout);
}

#[test]
fn the_panel_of_a_knob_sets_its_look_its_range_and_its_curve() {
    let (mut display, level, id) = with_a(ControllerKind::Knob);
    display.run(Action::Select(Selected::Controller(id)));
    let way_of = |display: &Display| match controller(display, id).kind {
        ControllerKind::Knob(way) | ControllerKind::Slider(way) => way,
        other => panic!("{other:?}"),
    };
    let from = display.find("FROM") - vec2(0.0, 25.0);
    display.drag(from, from - vec2(0.0, 30.0));
    let to = display.find("TO") - vec2(0.0, 25.0);
    display.drag(to, to + vec2(0.0, 30.0));
    let way = way_of(&display);
    assert!((way.from - 0.2).abs() < 0.01 && (way.to - 0.8).abs() < 0.01, "{way:?}");
    assert!(display.shows("Undo: Change the controller Lead level"));

    display.click_on("Exp");
    assert_eq!(way_of(&display).curve, Curve::Exp);
    display.click_on("Slider");
    assert!(matches!(controller(&display, id).kind, ControllerKind::Slider(_)));
    assert!(display.shows("SLIDER"));
    assert_eq!(value(&display, level), 0.5, "none of this moves the setting");
}

#[test]
fn the_panel_names_and_resizes_a_controller_and_delete_takes_it_off_the_desk() {
    let (mut display, _, id) = with_a(ControllerKind::Knob);
    display.click(on_desk(&display, 150.0, 112.0));
    assert_eq!(display.app.view.selected, Selected::Controller(id), "a click on its name chooses it");

    display.click(display.beside("Size", "+"));
    assert_eq!(controller(&display, id).size, [132.0, 161.0], "20 points wider");

    display.press(Key::Delete);
    assert!(display.app.desk().unwrap().controllers.is_empty());
    assert!(display.shows("Undo: Delete the controller Lead level"));
}

#[test]
fn the_desk_scrolls_to_a_controller_that_is_put_below_the_edge_of_the_window() {
    let (mut display, ..) = with_tags();
    // Each is put under the lowest one: six of them need more room than the window has.
    (0..6).for_each(|_| display.run(Action::AddController { new: NewController::Tempo, pos: None }));
    let last = display.app.desk().unwrap().controllers[5].clone();
    assert_eq!((last.pos[1], display.app.view.selected), (780.0, Selected::Controller(last.id)));
    // How far down the screen the name of each controller is. They are 220 wide, 20 from the
    // left of the desk. The top bar has a "TEMPO" too.
    let names = |display: &Display| -> Vec<f32> {
        let on_the_desk = display.all("TEMPO").into_iter().filter(|at| at.x < on_desk(display, 240.0, 0.0).x);
        on_the_desk.map(|at| at.y).collect()
    };
    let bottom = display.find("Delete").y;
    assert!(names(&display)[5] < bottom, "the new one is in view, above the last button of its panel");
    assert!(names(&display)[0] < on_desk(&display, 0.0, 20.0).y, "the first has moved up to make room");

    // The wheel turns the desk back to its top.
    display.run(Action::Select(Selected::Nothing));
    display.scroll(on_desk(&display, 300.0, 300.0), -2000.0);
    assert_eq!(names(&display)[0], on_desk(&display, 0.0, 33.0).y, "13 points down the first, which is at 20");
}

#[test]
fn each_view_has_a_button_and_the_plus_beside_them_adds_a_view() {
    let (mut display, level, _) = with_tags();
    display.run(Action::AddController { new: NewController::Knob(level), pos: None });
    display.run(Action::Select(Selected::Nothing));
    display.click(display.beside("View 1", "+"));
    assert_eq!(display.app.desk().unwrap().name, "View 2");
    assert!(!display.shows("LEAD LEVEL"), "the new view is shown, and it is empty");
    assert!(display.shows("0 controllers"));

    display.click_on("View 1");
    assert!(display.shows("LEAD LEVEL") && display.shows("1 controller"));

    display.click_on("Delete view");
    assert_eq!(display.app.doc().desks.len(), 1);
    assert!(display.shows("Undo: Delete the view View 1"));
}

/// A knob for the level of the Lead, at 50 %, with a scene that has it there. Nothing is
/// selected. Returns (display, level, knob, scene).
fn with_a_scene() -> (Display, ParamRef, Id, Id) {
    let (mut display, level, knob) = with_a(ControllerKind::Knob);
    display.run(Action::AddController { new: NewController::Scene, pos: Some([300.0, 100.0]) });
    let scene = display.app.desk().unwrap().controllers[1].id;
    display.run(Action::Select(Selected::Nothing));
    (display, level, knob, scene)
}

#[test]
fn a_scene_from_the_plus_controller_menu_has_where_the_controllers_stand() {
    let (mut display, _, knob) = with_a(ControllerKind::Knob);
    display.click_on("+ Controller");
    display.click_on("Scene");
    let scene = &display.app.desk().unwrap().controllers[1];
    assert_eq!(scene.kind, ControllerKind::Scene { places: vec![(knob, [0.5, 0.0])], fade: 0.0 });
    assert_eq!(display.count("SCENE 1"), 1, "its name is on the desk");
    assert!(display.shows("1 controller") && display.shows("at once"));
    assert!(display.shows("Has where 1 controller stood."), "and its panel is open");
}

#[test]
fn a_click_on_a_scene_takes_the_controllers_back_to_where_they_stood() {
    let (mut display, level, ..) = with_a_scene();
    let knob = on_desk(&display, 156.0, 180.0);
    display.drag(knob, knob - vec2(0.0, 45.0));
    assert!((value(&display, level) - 0.8).abs() < 0.01);

    display.click_on("at once");
    assert_eq!(value(&display, level), 0.5);
    assert!(display.shows("Undo: Go to the scene Scene 1"));
}

#[test]
fn the_panel_of_a_scene_stores_it_again_and_gives_it_a_time_to_fade_in() {
    let (mut display, _, knob, scene) = with_a_scene();
    display.run(Action::PlayController { id: knob, at: [0.2, 0.0], done: true });
    display.run(Action::Select(Selected::Controller(scene)));
    display.click_on("Store where they stand now");
    display.click(display.beside("Fade", "+"));
    display.click(display.beside("Fade", "+"));
    assert_eq!(controller(&display, scene).kind, ControllerKind::Scene { places: vec![(knob, [0.2, 0.0])], fade: 1.0 });
    assert_eq!(display.count("in 1.0 s"), 1, "the scene says how long it takes");
    assert!(display.shows("1.0 s"), "and so does its panel");
}

#[test]
fn while_a_scene_fades_in_the_controllers_are_seen_to_move() {
    let (mut display, level, knob, scene) = with_a_scene();
    let places = vec![(knob, [0.5, 0.0])];
    display.run(Action::SetController { id: scene, kind: ControllerKind::Scene { places, fade: 0.2 }, done: true });
    display.run(Action::PlayController { id: knob, at: [1.0, 0.0], done: true });
    display.play_on(4800);

    display.click_on("in 0.2 s");
    // A tenth of a second on: half of the way from 100 % back to 50 %.
    display.play_on(4800);
    assert!(["74 %", "75 %", "76 %"].iter().any(|shown| display.shows(shown)), "{:?}", display.app.status);
    assert_eq!(value(&display, level), 1.0, "the project follows when it has got there");

    display.play_on(9600);
    display.settle();
    assert_eq!(value(&display, level), 0.5);
    assert_eq!(display.count("50 %"), 2, "under the knob, and in the list of tagged settings");
}

#[test]
fn f12_gives_the_window_to_the_controllers_made_large_and_esc_goes_back() {
    let (mut display, level, id) = with_a(|way| ControllerKind::Button { way, toggle: true });
    let small = display.find("toggle");
    display.press(Key::F12);
    assert!(display.shows("Performance mode") && display.shows("Esc - go back"));
    assert!(!display.shows("TAGGED SETTINGS") && !display.shows("Modules"), "the rest is out of the way");
    assert!(display.shows("View 1"), "the views can still be gone between");
    assert_ne!(display.find("toggle"), small, "the one controller fills the window");

    display.run(Action::PlayController { id, at: [0.0, 0.0], done: true });
    display.click_on("toggle");
    assert_eq!(value(&display, level), 1.0, "and is played there");
    assert_eq!(display.app.view.selected, Selected::Nothing, "it is played, and not chosen to be changed");

    display.press(Key::Escape);
    assert!(!display.app.view.performing && display.shows("TAGGED SETTINGS"));
}

#[test]
fn the_perform_button_of_the_controller_editor_starts_performance_mode() {
    let (mut display, ..) = with_a(ControllerKind::Knob);
    display.click_on("Perform");
    assert!(display.app.view.performing && display.shows("Performance mode"));
    display.click_on("Esc - go back");
    assert!(!display.app.view.performing && display.shows("Controller editor"));
}
