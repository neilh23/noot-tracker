//! The looper and the routing matrix on the screen: in the panel, on their boxes and on the
//! view of the loop station.

mod common;

use common::Display;
use egui::{Pos2, vec2};
use noot_app::{Action, Selected, TEMPLATES, Tab};
use noot_doc::{ControllerKind, Id};
use noot_module_api::looper::{EMPTY, PLAYING, RECORDING};

fn station() -> Display {
    let mut display = Display::new();
    let template = TEMPLATES.iter().position(|template| template.name == "Loop station").unwrap();
    display.run(Action::CreateProject { template, name: String::new(), beside: false });
    display.settle();
    display
}

fn of_kind(display: &Display, kind: &str) -> Id {
    display.app.doc().modules.iter().find(|module| module.kind == kind).unwrap().id
}

/// What a slot of the looper does, after the engine has heard of what was pressed.
fn does(display: &mut Display, slot: usize) -> u32 {
    display.play_on(48_000);
    display.settle();
    display.app.loop_now(of_kind(display, "noot.looper"), slot).unwrap().does
}

/// The place of the first of these words, from the top to the bottom.
fn first(display: &Display, words: &str) -> Pos2 {
    display.all(words).into_iter().min_by(|a, b| a.y.total_cmp(&b.y)).unwrap()
}

#[test]
fn a_loop_is_recorded_played_and_cleared_with_the_buttons_of_its_slot() {
    let mut display = station();
    let looper = of_kind(&display, "noot.looper");
    display.run(Action::Select(Selected::Module(looper)));
    // The signs of record and play are to the left of the first "Add".
    let add = first(&display, "Add");
    display.click(add - vec2(90.0, 0.0));
    assert_eq!(does(&mut display, 0), RECORDING);
    assert!(display.shows("Recording"));
    display.click(add - vec2(61.0, 0.0));
    assert_eq!(does(&mut display, 0), PLAYING);

    // It is kept as a take: the engine is asked for the sound, and gives it a block later.
    display.play_on(4096);
    display.play_on(4096);
    display.app.wait();
    display.settle();
    display.click(first(&display, "Takes"));
    assert!(display.shows("TAKES OF SLOT 1") && display.shows("Take 1") && display.shows("in the slot"));
    display.click_on("Put the loop in a new sample player");
    assert!(display.app.doc().modules.iter().any(|module| module.kind == "noot.sampler"));

    display.run(Action::Select(Selected::Module(looper)));
    display.click(first(&display, "Clear"));
    assert_eq!(does(&mut display, 0), EMPTY);
    assert_eq!(display.app.takes(looper, 0).len(), 1, "the take is still there");
}

#[test]
fn the_speed_and_the_direction_of_a_slot_are_chips_beside_its_wave() {
    use noot_modules::looper::{BACKWARDS, SPEED};
    let mut display = station();
    let looper = of_kind(&display, "noot.looper");
    display.run(Action::Select(Selected::Module(looper)));
    let value = |display: &Display, param: usize| display.app.doc().module(looper).unwrap().params[param];
    assert_eq!((value(&display, SPEED), value(&display, BACKWARDS)), (1.0, 0.0));
    display.click(first(&display, "x1"));
    display.click(first(&display, "REV"));
    assert_eq!((value(&display, SPEED), value(&display, BACKWARDS)), (2.0, 1.0));
    assert!(display.shows("x2"));
    assert!(!display.shows("SPEED 1"), "they are not shown a second time, as knobs");
}

#[test]
fn a_square_of_the_grid_is_switched_with_a_click_and_set_with_a_drag() {
    let mut display = station();
    let matrix = of_kind(&display, "noot.matrix");
    display.run(Action::Select(Selected::Module(matrix)));
    let level = |display: &Display, square: usize| display.app.doc().module(matrix).unwrap().params[square];
    assert_eq!([0, 1, 2, 3].map(|square| level(&display, square)), [0.0, 0.0, 0.0, 100.0]);
    // Each way is named after the group it goes to, and each row after what comes in.
    let square = |display: &Display, way: &str, row: &str| {
        Pos2::new(first(display, way).x, display.all(row).into_iter().max_by(|a, b| a.x.total_cmp(&b.x)).unwrap().y)
    };
    let echo = square(&display, "DUB ECHO", "LOOPER 1");
    display.click(echo);
    assert_eq!(level(&display, 0), 100.0);
    display.click(echo);
    assert_eq!(level(&display, 0), 0.0);
    display.drag(echo, echo + vec2(20.0, 0.0));
    assert!((10.0..90.0).contains(&level(&display, 0)), "{}", level(&display, 0));
}

#[test]
fn the_loop_station_is_played_from_its_view_with_the_lock_on() {
    let mut display = station();
    let matrix = of_kind(&display, "noot.matrix");
    display.run(Action::ShowTab(Tab::Controllers));
    display.run(Action::ToggleLock);
    display.click(first(&display, "Empty"));
    assert_eq!(does(&mut display, 0), RECORDING);
    assert!(display.shows("Recording"));
    display.click(first(&display, "Recording"));
    assert_eq!(does(&mut display, 0), PLAYING);

    let echo = Pos2::new(first(&display, "DUB ECHO").x, first(&display, "LOOPER 2").y);
    display.click(echo);
    assert_eq!(display.app.doc().module(matrix).unwrap().params[4], 100.0);

    let tempo = display.app.doc().tempo;
    // The lowest of the places that show it: the other is in the bar at the top.
    let shown = display.all(&format!("{tempo:.2}")).into_iter().max_by(|a, b| a.y.total_cmp(&b.y)).unwrap();
    display.drag(shown, shown - vec2(0.0, 10.0));
    assert!(display.app.doc().tempo > tempo + 10.0, "{}", display.app.doc().tempo);
}

#[test]
fn the_tempo_controller_nudges_for_as_long_as_it_is_held() {
    let mut display = station();
    display.run(Action::ShowTab(Tab::Controllers));
    let tap = display.all("Tap").into_iter().max_by(|a, b| a.y.total_cmp(&b.y)).unwrap();
    let faster = tap + vec2(68.0, 0.0);
    display.drag_and_hold(faster, faster + vec2(1.0, 0.0), 3);
    display.settle();
    assert_eq!(display.app.nudging(), 1);
    display.let_go(faster);
    display.settle();
    assert_eq!(display.app.nudging(), 0);
}

#[test]
fn a_looper_a_matrix_and_the_tempo_are_put_on_a_view_from_the_menu() {
    let mut display = station();
    display.run(Action::ShowTab(Tab::Controllers));
    display.run(Action::AddDesk);
    for of in ["Looper", "Routing", "Tempo"] {
        display.click_on("+ Controller");
        display.click(first(&display, of));
    }
    let desk = display.app.desk().unwrap().clone();
    let kinds: Vec<_> = desk.controllers.iter().map(|controller| controller.kind.clone()).collect();
    let (looper, matrix) = (of_kind(&display, "noot.looper"), of_kind(&display, "noot.matrix"));
    assert_eq!(kinds, [ControllerKind::Loops(looper), ControllerKind::Grid(matrix), ControllerKind::Tempo]);
}
