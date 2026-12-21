//! The controller editor: a desk the user lays out from knobs, sliders, faders, switches
//! and buttons, which play the settings tagged for it.

use crate::theme::{self, BODY, CAPS, MONO, SMALL, STRONG, Theme, Turn, menu_heading, menu_row, mix, text};
use egui::emath::TSTransform;
use egui::{
    Align2, Color32, Id, LayerId, Popup, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, UiBuilder, Vec2, pos2,
    vec2,
};
use noot_app::{Action, App, NewController, RecordMode, Selected, from_knob, show_value, to_knob};
use noot_doc::{Controller, ControllerKind, Corners, Curve, MidiTarget, ParamRef, Position, Way};
use noot_module_api::{Param, part};

/// The width of the list of tagged settings on the left, and of the panel on the right.
pub const TAGGED: f32 = 250.0;
pub const PANEL: f32 = 292.0;
/// In edit layout, controllers go on a grid this fine unless Shift is held.
pub const SNAP: f32 = 20.0;
/// The height of the strip at the top of a controller that has its name.
pub const HEAD: f32 = 26.0;

/// A button for each view, from `x` on. Gives back where the last of them ends.
fn view_buttons(ui: &Ui, app: &mut App, theme: &Theme, mut x: f32, top: f32) -> f32 {
    let shown = app.desk().map(|desk| desk.id);
    let views: Vec<(noot_doc::Id, String)> = app.doc().desks.iter().map(|desk| (desk.id, desk.name.clone())).collect();
    for (id, name) in views {
        let tab = Rect::from_min_size(pos2(x, top), vec2(theme::width(ui.painter(), &name, STRONG) + 24.0, 24.0));
        if theme::button(ui, Id::unique(("view", id)), tab, &name, shown == Some(id), theme).clicked() {
            app.run(Action::ShowDesk(id));
        }
        x = tab.right() + 4.0;
    }
    x
}

/// Record, and what recording does with the moves that were recorded before. Returns where
/// they end.
fn record_tools(ui: &Ui, app: &mut App, theme: &Theme, x: f32, top: f32) -> f32 {
    let record = Rect::from_min_size(pos2(x, top), vec2(84.0, 24.0));
    let button = theme::button(ui, Id::unique("record moves"), record, "", app.view.record, theme);
    let name = record.center() + vec2(8.0, 0.0);
    let kind = if app.view.record { STRONG } else { BODY };
    text(ui.painter(), name, Align2::CENTER_CENTER, "Record", kind, theme.ink[0]);
    // The light is on while moves are being kept: record is on and the song plays.
    let light = record.left_center() + vec2(14.0, 0.0);
    match app.recording() {
        true => ui.painter().circle_filled(light, 4.5, theme.rec),
        false => ui.painter().circle_stroke(light, 4.0, Stroke::new(1.5, theme.rec)),
    };
    if crate::tip(app, button, &Action::ToggleRecord).clicked() {
        app.run(Action::ToggleRecord);
    }
    let modes = [RecordMode::Overwrite, RecordMode::Add, RecordMode::Touch];
    let chosen = modes.iter().position(|mode| *mode == app.view.record_mode).unwrap_or(0);
    let names = ["Overwrite", "Add", "Touch"];
    let at = pos2(record.right() + 8.0, top - 1.0);
    if let Some(mode) = theme::segmented(ui, at, &names, chosen, theme) {
        app.run(Action::SetRecordMode(modes[mode]));
    }
    at.x + theme::segmented_width(ui.painter(), &names)
}

/// What is above the desk in performance mode: the views, record, and the way back.
pub fn performance_tools(ui: &Ui, app: &mut App, theme: &Theme, tools: Rect) {
    let x = crate::heading(ui, theme, tools, "Performance mode") + 16.0;
    let top = tools.center().y - 12.0;
    let x = view_buttons(ui, app, theme, x, top);
    record_tools(ui, app, theme, x + 14.0, top);
    let back = Rect::from_min_size(pos2(tools.right() - 112.0, top), vec2(100.0, 24.0));
    if theme::button(ui, Id::unique("leave performance"), back, "Esc - go back", false, theme).clicked() {
        app.run(Action::TogglePerformance);
    }
}

pub fn tools(ui: &Ui, app: &mut App, theme: &Theme, tools: Rect) {
    let x = crate::heading(ui, theme, tools, "Controller editor") + 16.0;
    let top = tools.center().y - 12.0;
    let x = view_buttons(ui, app, theme, x, top);
    let add = Rect::from_min_size(pos2(x, top), vec2(24.0, 24.0));
    if theme::button(ui, Id::unique("new view"), add, "+", false, theme).on_hover_text("Adds a view").clicked() {
        app.run(Action::AddDesk);
    }
    let layout = Rect::from_min_size(pos2(add.right() + 18.0, top), vec2(96.0, 24.0));
    let button = theme::button(ui, Id::unique("edit layout"), layout, "Edit layout", app.view.layout, theme);
    if crate::tip(app, button, &Action::ToggleLayout).clicked() {
        app.run(Action::ToggleLayout);
    }
    let new = Rect::from_min_size(pos2(layout.right() + 8.0, top), vec2(104.0, 24.0));
    let new = theme::button(ui, Id::unique("new controller"), new, "+ Controller", false, theme);
    let mut chosen = None;
    Popup::menu(&new).show(|ui| {
        ui.set_min_width(260.0);
        let kinds = [
            ("Cross-fader", "two settings, one at each end", NewController::CrossFader),
            ("Viewport", "a dot that blends four corners", NewController::Viewport),
            ("Switch", "two or three positions", NewController::Switch),
            ("Scene", "back to where the controllers stand now", NewController::Scene),
            ("Tempo", "tap, faster and slower", NewController::Tempo),
            ("Label", "a name and a rule", NewController::Label),
        ];
        for (name, about, kind) in kinds {
            if menu_row(ui, theme, name, about, false) {
                chosen = Some(kind);
            }
        }
        for module in app.doc().modules.iter() {
            for part in app.view_parts(&module.kind) {
                let (about, new) = match part.kind {
                    part::LOOPS => ("its slots, as buttons", NewController::Loops(module.id)),
                    part::GRID => ("where each sound goes", NewController::Grid(module.id)),
                    _ => continue,
                };
                if menu_row(ui, theme, &module.name, about, false) {
                    chosen = Some(new);
                }
            }
        }
        for scene in app.doc().launcher.scenes.iter() {
            if menu_row(ui, theme, &scene.name, "starts this scene of the launcher", false) {
                chosen = Some(NewController::Launch { scene: scene.id, part: None });
            }
        }
        menu_heading(ui, theme, "A METER OF");
        for module in app.doc().modules.iter() {
            if menu_row(ui, theme, &module.name, "", false) {
                chosen = Some(NewController::Meter(module.id));
            }
        }
    });
    if let Some(new) = chosen {
        app.run(Action::AddController { new, pos: None });
    }
    let perform = Rect::from_min_size(pos2(new.rect.right() + 8.0, top), vec2(80.0, 24.0));
    let perform = theme::button(ui, Id::unique("perform"), perform, "Perform", false, theme);
    let after = perform.rect.right() + 18.0;
    if crate::tip(app, perform, &Action::TogglePerformance).clicked() {
        app.run(Action::TogglePerformance);
    }
    record_tools(ui, app, theme, after, top);
}

/// Performance mode: the view that is shown fills the editor, as large as it goes.
pub fn perform(ui: &mut Ui, app: &mut App, theme: &Theme) {
    let area = ui.max_rect();
    ui.painter().rect_filled(area, 0.0, theme.well);
    let controllers = app.desk().map_or(Vec::new(), |desk| desk.controllers.clone());
    // The part of the desk that is used, with a margin round it.
    let room = |controller: &Controller| Rect::from_min_size(controller.pos.into(), controller.size.into());
    let used = controllers.iter().fold(Rect::NOTHING, |used, controller| used.union(room(controller))).expand(SNAP);
    if controllers.is_empty() {
        let how = "This view has no controllers yet. Esc goes back.";
        text(ui.painter(), area.center(), Align2::CENTER_CENTER, how, BODY.size(13.0), theme.ink[2]);
        return;
    }
    let zoom = (area.size() / used.size()).min_elem().clamp(0.5, 3.0);
    let to_screen = TSTransform::new(area.center().to_vec2() - zoom * used.center().to_vec2(), zoom);
    let layer = LayerId::new(ui.layer_id().order, ui.scope_id().with("performance"));
    ui.ctx().set_sublayer(ui.layer_id(), layer);
    let mut large = ui.new_child(UiBuilder::new().layer_id(layer).max_rect(used));
    large.set_clip_rect(to_screen.inverse() * area);
    ui.ctx().set_transform_layer(layer, to_screen);
    for controller in &controllers {
        show_controller(&large, app, theme, Pos2::ZERO, controller);
    }
}

pub fn show(ui: &mut Ui, app: &mut App, theme: &Theme, editing: &mut Option<(Id, String)>) {
    let body = ui.max_rect();
    // In full-screen editing the desk has the whole editor.
    let sides = !app.view.full_screen;
    let list = body.with_max_x(body.left() + if sides { TAGGED } else { 0.0 });
    let panel = body.with_min_x(body.right() - if sides { PANEL } else { 0.0 });
    let desk = Rect::from_min_max(list.right_top(), panel.left_bottom());
    ui.painter().rect_filled(desk, 0.0, theme.well);
    ui.scope_builder(UiBuilder::new().max_rect(desk), |ui| show_desk(ui, app, theme, desk));
    if !sides {
        return;
    }
    for side in [list, panel] {
        ui.painter().rect_filled(side, 0.0, theme.m[1]);
    }
    ui.painter().vline(list.right() - 0.5, list.y_range(), Stroke::new(1.0, theme.m[4]));
    ui.painter().vline(panel.left() + 0.5, panel.y_range(), Stroke::new(1.0, theme.m[4]));
    match app.view.selected {
        Selected::Controller(id) => controller_panel(ui, app, theme, editing, id, panel),
        _ => view_panel(ui, app, theme, editing, panel),
    }
    tagged_list(ui, app, theme, list, desk);
}

/// Where the top left corner of the desk is on the screen: the desk scrolls.
fn desk_origin(ui: &Ui) -> Option<Pos2> {
    ui.data(|data| data.get_temp(Id::unique("desk origin")))
}

fn show_desk(ui: &mut Ui, app: &mut App, theme: &Theme, area: Rect) {
    ui.set_clip_rect(area);
    let controllers = app.desk().map_or(Vec::new(), |desk| desk.controllers.clone());
    if controllers.is_empty() {
        let how = match app.doc().tagged.is_empty() {
            true => "Nothing here yet. Right-click a knob of a module and tag it: it is then listed on the left.",
            false => "Nothing here yet. Drag a setting here from the list on the left, or add with + Controller.",
        };
        text(ui.painter(), area.center(), Align2::CENTER_CENTER, how, BODY.size(13.0), theme.ink[2]);
    }
    // The desk is as big as its controllers need, and scrolls where the window is smaller.
    let end = |c: &Controller| vec2(c.pos[0] + c.size[0], c.pos[1] + c.size[1]);
    let reach = controllers.iter().fold(Vec2::ZERO, |reach, controller| reach.max(end(controller)));
    egui::ScrollArea::both().id_salt("desk").auto_shrink(false).show(ui, |ui| {
        let size = (reach + Vec2::splat(SNAP)).max(ui.available_size());
        let (desk, background) = ui.allocate_exact_size(size, Sense::click());
        if background.clicked() {
            app.run(Action::Select(Selected::Nothing));
        }
        ui.data_mut(|data| data.insert_temp(Id::unique("desk origin"), desk.min));
        for controller in &controllers {
            show_controller(ui, app, theme, desk.min, controller);
        }
        // A controller that has just been chosen, as a new one is, is brought into view.
        let chosen = match app.view.selected {
            Selected::Controller(id) => Some(id),
            _ => None,
        };
        let was = Id::unique("desk chosen");
        let before = ui.data(|data| data.get_temp::<Option<noot_doc::Id>>(was).flatten());
        ui.data_mut(|data| data.insert_temp(was, chosen));
        if let Some(controller) = controllers.iter().find(|c| Some(c.id) == chosen && chosen != before) {
            let [across, down] = controller.pos;
            ui.scroll_to_rect(Rect::from_min_size(desk.min + vec2(across, down), end(controller)), None);
        }
    });
}

/// The colour of the module a setting belongs to.
fn module_colour(app: &App, theme: &Theme, module: noot_doc::Id) -> Color32 {
    app.doc().module(module).map_or(theme.ink[2], |module| theme::colour(module.colour))
}

fn show_controller(ui: &Ui, app: &mut App, theme: &Theme, origin: Pos2, controller: &Controller) {
    let [across, down] = controller.pos;
    let rect = Rect::from_min_size(origin + vec2(across, down), vec2(controller.size[0], controller.size[1]));
    let id = Id::unique(("controller", controller.id));
    let painter = ui.painter();
    let of = controller.kind.module().or(controller.kind.targets().first().map(|target| target.module));
    let colour = of.map_or(theme.ink[2], |module| module_colour(app, theme, module));
    let name = controller.name.to_uppercase();
    let label = controller.kind == ControllerKind::Label;
    if label {
        let end = text(painter, rect.left_center(), Align2::LEFT_CENTER, &name, CAPS.size(11.0), theme.ink[1]).right();
        painter.hline(end + 10.0..=rect.right(), rect.center().y, Stroke::new(1.0, theme.line));
    } else {
        painter.rect_filled(rect, 6.0, theme.m[1]);
        painter.rect_stroke(rect, 6.0, Stroke::new(1.0, theme.m[4]), StrokeKind::Inside);
        painter.rect_filled(Rect::from_min_size(rect.min + vec2(10.0, 9.0), vec2(8.0, 8.0)), 2.0, colour);
        text(painter, rect.min + vec2(24.0, HEAD / 2.0), Align2::LEFT_CENTER, &name, CAPS, theme.ink[0]);
        // The controls of MIDI hardware that move it, or that one is waited for.
        let target = |axis| MidiTarget::Controller { id: controller.id, axis };
        let learned = |axis| app.learned(target(axis)).map(|link| format!("CC {}", link.control));
        let (badge, ink) = match app.learning() {
            Some(MidiTarget::Controller { id, .. }) if id == controller.id => ("LEARN".to_string(), theme.sel),
            _ => ((0..2).filter_map(learned).collect::<Vec<_>>().join(" "), theme.ink[2]),
        };
        text(painter, rect.right_top() + vec2(-8.0, HEAD / 2.0), Align2::RIGHT_CENTER, &badge, SMALL, ink);
    }
    // In performance mode the controllers are played, and none is chosen to be changed.
    let selected = app.view.selected == Selected::Controller(controller.id) || app.view.performing;
    if selected && !app.view.performing {
        painter.rect_stroke(rect.expand(2.0), 7.0, Stroke::new(2.0, theme.sel), StrokeKind::Outside);
    }
    let body = Rect::from_min_max(rect.min + vec2(8.0, HEAD), rect.max - vec2(8.0, 8.0));
    let live = !app.view.layout;
    let played = play(ui, app, theme, id, body, controller, colour, live);
    if !live {
        return lay_out(ui, app, theme, id, rect, controller);
    }
    // A click on its name chooses a controller, and so does playing it.
    let head = if label { rect } else { rect.with_max_y(rect.top() + HEAD) };
    if (ui.interact(head, id.with("name"), Sense::click()).clicked() || played.is_some()) && !selected {
        app.run(Action::Select(Selected::Controller(controller.id)));
    }
    if let Some(action) = played {
        app.run(action);
    }
}

/// A big dial: three quarters of a turn, from the bottom left round the top to the bottom right.
fn dial_face(painter: &egui::Painter, centre: Pos2, radius: f32, at: f32, colour: Color32, theme: &Theme) {
    let point = |at: f32, radius: f32| {
        let angle = (0.75 + at * 1.5) * std::f32::consts::PI;
        centre + vec2(angle.cos(), angle.sin()) * radius
    };
    let sweep = |to: f32| (0..=32).map(|step| point(to * step as f32 / 32.0, radius)).collect::<Vec<_>>();
    painter.line(sweep(1.0), Stroke::new(3.0, theme.line2));
    painter.line(sweep(at), Stroke::new(3.0, colour));
    painter.circle_filled(centre, radius * 0.7, theme.cap[1]);
    painter.circle_stroke(centre, radius * 0.7, Stroke::new(1.0, theme.m[5]));
    painter.line_segment([point(at, radius * 0.2), point(at, radius * 0.6)], Stroke::new(2.0, theme.ink[1]));
}

/// Where a drag up and down has taken a dial that stood at `at`: finely with Shift held.
fn turned(ui: &Ui, response: &Response, id: Id, at: f32) -> Option<(f32, bool)> {
    if !(response.dragged() || response.drag_stopped()) {
        return None;
    }
    let whole_turn = if ui.input(|i| i.modifiers.shift) { 1500.0 } else { 150.0 };
    let from = if response.drag_started() { at } else { ui.data(|d| d.get_temp(id)).unwrap_or(at) };
    let to = (from - response.drag_delta().y / whole_turn).clamp(0.0, 1.0);
    ui.data_mut(|d| d.insert_temp(id, to));
    Some((to, response.drag_stopped()))
}

/// Where in `track` the pointer is while it is pressed there: from 0 at the left and at the
/// top to 1 at the right and at the bottom. True when it has been let go.
fn pressed(ui: &Ui, response: &Response, track: Rect) -> Option<([f32; 2], bool)> {
    let done = response.drag_stopped() || response.clicked();
    if !(done || response.is_pointer_button_down_on()) {
        return None;
    }
    let pointer = response.interact_pointer_pos().or(ui.input(|i| i.pointer.latest_pos()))?;
    // A controller can be made too small for its track to have any length.
    let along = |at: f32, from: f32, to: f32| if to > from { ((at - from) / (to - from)).clamp(0.0, 1.0) } else { 0.0 };
    Some(([along(pointer.x, track.left(), track.right()), along(pointer.y, track.top(), track.bottom())], done))
}

/// Draws the part of a controller that is played, and gives back what the player did to it.
#[allow(clippy::too_many_arguments)]
fn play(
    ui: &Ui,
    app: &App,
    theme: &Theme,
    id: Id,
    body: Rect,
    controller: &Controller,
    colour: Color32,
    live: bool,
) -> Option<Action> {
    // Nothing a controller draws goes outside its card.
    let painter = &ui.painter().with_clip_rect(body.expand(8.0).intersect(ui.clip_rect()));
    let sense = if live { Sense::click_and_drag() } else { Sense::hover() };
    let at = app.controller_at(controller);
    let to = |at: [f32; 2], done: bool| Action::PlayController { id: controller.id, at, done };
    let under = pos2(body.center().x, body.bottom() - 7.0);
    let named = |target: ParamRef| app.setting_name(target.module, target.param);
    match &controller.kind {
        ControllerKind::Knob(way) => {
            let room = body.with_max_y(body.bottom() - 18.0);
            let radius = (room.width().min(room.height()) / 2.0 - 4.0).max(8.0);
            dial_face(painter, room.center(), radius, at[0], colour, theme);
            text(painter, under, Align2::CENTER_CENTER, &app.shown(way.target), MONO, theme.ink[0]);
            let response = ui.interact(body, id.with("play"), sense);
            turned(ui, &response, id, at[0]).map(|(along, done)| to([along, 0.0], done))
        }
        ControllerKind::Slider(way) => {
            let middle = body.center().x;
            let track = Rect::from_x_y_ranges(middle - 3.0..=middle + 3.0, body.top() + 10.0..=body.bottom() - 28.0);
            theme::well(painter, track.expand2(vec2(1.0, 4.0)), 3.0, theme.well2, theme);
            let y = track.bottom() - at[0] * track.height();
            painter.rect_filled(track.with_min_y(y), 2.0, colour);
            let cap = Rect::from_center_size(pos2(middle, y), vec2((body.width() - 12.0).min(36.0), 14.0));
            theme::cap(painter, cap, 3.0, theme);
            painter.hline(cap.x_range().shrink(5.0), y, Stroke::new(2.0, colour));
            text(painter, under, Align2::CENTER_CENTER, &app.shown(way.target), MONO, theme.ink[0]);
            let response = ui.interact(body.with_max_y(track.bottom() + 8.0), id.with("play"), sense);
            pressed(ui, &response, track).map(|(place, done)| to([1.0 - place[1], 0.0], done))
        }
        ControllerKind::Button { way, toggle } => {
            let on = at[0] >= 0.5;
            let face = body.shrink(2.0);
            if on {
                painter.rect_filled(face, 6.0, colour);
            } else {
                theme::cap(painter, face, 6.0, theme);
            }
            let ink = if on { Color32::WHITE } else { theme.ink[0] };
            let shown = app.shown(way.target);
            text(painter, face.center() - vec2(0.0, 8.0), Align2::CENTER_CENTER, &shown, STRONG.size(13.0), ink);
            let how = if *toggle { "toggle" } else { "hold" };
            text(painter, face.center() + vec2(0.0, 10.0), Align2::CENTER_CENTER, how, SMALL, ink);
            let response = ui.interact(face, id.with("play"), sense);
            if *toggle {
                return response.clicked().then(|| to([if on { 0.0 } else { 1.0 }, 0.0], true));
            }
            // A button that is held is on for as long as it is pressed.
            let down = response.is_pointer_button_down_on();
            let was: bool = ui.data(|d| d.get_temp(id)).unwrap_or(false);
            ui.data_mut(|d| d.insert_temp(id, down));
            (down != was).then(|| to([if down { 1.0 } else { 0.0 }, 0.0], !down))
        }
        ControllerKind::CrossFader { ends, .. } => {
            let across = body.left() + 16.0..=body.right() - 16.0;
            let track = Rect::from_x_y_ranges(across, body.top() + 20.0..=body.top() + 26.0);
            let x = track.left() + at[0] * track.width();
            let colours = ends.map(|end| end.map_or(theme.ink[3], |way| module_colour(app, theme, way.target.module)));
            painter.rect_filled(track.with_max_x(x), 3.0, colours[0]);
            painter.rect_filled(track.with_min_x(x), 3.0, colours[1]);
            let cap = Rect::from_center_size(pos2(x, track.center().y), vec2(14.0, 34.0));
            theme::cap(painter, cap, 3.0, theme);
            painter.vline(x, cap.y_range().shrink(5.0), Stroke::new(2.0, theme.ink[1]));
            let line = body.bottom() - 10.0;
            let end = |end: Option<Way>| {
                end.map_or("no setting".to_string(), |way| format!("{} {}", named(way.target), app.shown(way.target)))
            };
            let share = format!("{:.0} : {:.0}", (1.0 - at[0]) * 100.0, at[0] * 100.0);
            let share = text(painter, pos2(body.center().x, line), Align2::CENTER_CENTER, &share, MONO, theme.ink[0]);
            // Each end has the room up to the figures in the middle.
            let wide = share.left() - 8.0 - (body.left() + 4.0);
            let (left, right) = (pos2(body.left() + 4.0, line), pos2(body.right() - 4.0, line));
            theme::text_within(painter, left, Align2::LEFT_CENTER, &end(ends[0]), SMALL, theme.ink[1], wide, 1);
            theme::text_within(painter, right, Align2::RIGHT_CENTER, &end(ends[1]), SMALL, theme.ink[1], wide, 1);
            let response = ui.interact(body.with_max_y(track.bottom() + 20.0), id.with("play"), sense);
            pressed(ui, &response, track).map(|(place, done)| to([place[0], 0.0], done))
        }
        ControllerKind::Viewport { sets, .. } => {
            theme::well(painter, body, 6.0, theme.well2, theme);
            let pad = body.shrink(12.0);
            let dot = pos2(pad.left() + at[0] * pad.width(), pad.top() + at[1] * pad.height());
            painter.hline(body.x_range(), dot.y, Stroke::new(1.0, theme.line2));
            painter.vline(dot.x, body.y_range(), Stroke::new(1.0, theme.line2));
            // What each corner sets: the first three settings.
            let corners = [
                (Align2::LEFT_TOP, body.left_top() + vec2(8.0, 6.0)),
                (Align2::RIGHT_TOP, body.right_top() + vec2(-8.0, 6.0)),
                (Align2::LEFT_BOTTOM, body.left_bottom() + vec2(8.0, -6.0)),
                (Align2::RIGHT_BOTTOM, body.right_bottom() + vec2(-8.0, -6.0)),
            ];
            let lines = sets.len().min(3);
            for (corner, (anchor, place)) in corners.into_iter().enumerate() {
                for (line, set) in sets.iter().take(lines).enumerate() {
                    let Some(about) = app.setting(set.target.module, set.target.param) else { continue };
                    let words = format!("{} {}", named(set.target), show_value(about, set.values[corner]));
                    let down = if corner < 2 { line as f32 } else { line as f32 + 1.0 - lines as f32 } * 12.0;
                    // A corner has half the width of the pad.
                    let wide = body.width() / 2.0 - 14.0;
                    theme::text_within(painter, place + vec2(0.0, down), anchor, &words, SMALL, theme.ink[2], wide, 1);
                }
            }
            painter.circle_filled(dot, 9.0, colour);
            painter.circle_stroke(dot, 9.0, Stroke::new(2.0, theme.well));
            let response = ui.interact(body, id.with("play"), sense);
            pressed(ui, &response, pad).map(|(place, done)| to(place, done))
        }
        ControllerKind::Switch { positions, at: on } => {
            let lever = body.with_max_x(body.left() + 30.0);
            theme::well(painter, lever.shrink2(vec2(4.0, 2.0)), 11.0, theme.well2, theme);
            let each = body.height() / positions.len().max(1) as f32;
            let mut chosen = None;
            for (i, position) in positions.iter().enumerate() {
                let top = pos2(lever.right() + 6.0, body.top() + i as f32 * each);
                let row = Rect::from_min_max(top, pos2(body.right(), top.y + each)).shrink2(vec2(0.0, 3.0));
                // The position the lever is in is lit, and its name is in stronger type.
                let lit = i == *on;
                if lit {
                    painter.rect_filled(row, 5.0, mix(colour, 0.18, theme.m[1]));
                    painter.rect_stroke(row, 5.0, Stroke::new(1.0, colour), StrokeKind::Inside);
                }
                let sets = |(target, value): &(ParamRef, f32)| {
                    Some(format!(
                        "{} {}",
                        named(*target),
                        show_value(app.setting(target.module, target.param)?, *value)
                    ))
                };
                let sets: Vec<String> = position.sets.iter().filter_map(sets).collect();
                let (kind, ink) = if lit { (STRONG, theme.ink[0]) } else { (BODY, theme.ink[2]) };
                let up = if sets.is_empty() { 0.0 } else { 8.0 };
                // As much of each as there is room for in the row.
                let (wide, left) = (row.width() - 20.0, Align2::LEFT_CENTER);
                theme::text_within(
                    painter,
                    row.left_center() + vec2(10.0, -up),
                    left,
                    &position.name,
                    kind,
                    ink,
                    wide,
                    1,
                );
                let under = row.left_center() + vec2(10.0, 8.0);
                theme::text_within(painter, under, left, &sets.join(" - "), SMALL, theme.ink[2], wide, 1);
                if ui.interact(row.with_min_x(lever.left()), id.with(("position", i)), sense).clicked() {
                    chosen = Some(to([i as f32, 0.0], true));
                }
            }
            // A lever on a pivot: it lies against the position it is in, and never in between.
            let tip = pos2(lever.center().x, body.top() + (*on as f32 + 0.5) * each);
            painter.circle_filled(lever.center(), 6.0, theme.m[5]);
            painter.line_segment([lever.center(), tip], Stroke::new(8.0, theme.m[5]));
            painter.line_segment([lever.center(), tip], Stroke::new(5.0, theme.cap[1]));
            painter.circle_filled(tip, 9.0, theme.cap[0]);
            painter.circle_stroke(tip, 9.0, Stroke::new(2.0, colour));
            chosen
        }
        ControllerKind::Scene { places, fade } => {
            let face = body.shrink(2.0);
            theme::cap(painter, face, 6.0, theme);
            let stored = noot_app::counted(places.len(), "controller");
            let how = if *fade > 0.0 { format!("in {fade:.1} s") } else { "at once".to_string() };
            text(painter, face.center() - vec2(0.0, 7.0), Align2::CENTER_CENTER, &stored, SMALL, theme.ink[1]);
            text(painter, face.center() + vec2(0.0, 7.0), Align2::CENTER_CENTER, &how, SMALL, theme.ink[1]);
            ui.interact(face, id.with("play"), sense).clicked().then(|| to([1.0, 0.0], true))
        }
        ControllerKind::Meter(module) => {
            let meter = app.meter(*module);
            let bars = body.with_max_y(body.bottom() - 18.0);
            for (side, level) in meter.sides.into_iter().enumerate() {
                let left = bars.center().x - 13.0 + side as f32 * 14.0;
                let bar = Rect::from_x_y_ranges(left..=left + 12.0, bars.y_range());
                painter.rect_filled(bar, 2.0, theme.lcd);
                // From -48 dB at the bottom to full level at the top.
                let share = ((20.0 * level.max(1e-6).log10() + 48.0) / 48.0).clamp(0.0, 1.0);
                painter.rect_filled(bar.with_min_y(bar.bottom() - share * bar.height()), 2.0, theme.audio);
            }
            text(painter, under, Align2::CENTER_CENTER, &crate::decibels(meter.peak), MONO, theme.ink[0]);
            None
        }
        ControllerKind::Label => None,
        ControllerKind::Loops(module) => {
            let module = app.doc().module(*module)?;
            let part = app.view_parts(&module.kind).iter().find(|part| part.kind == part::LOOPS)?;
            crate::parts::loop_buttons(ui, app, theme, module, part, body, live)
        }
        ControllerKind::Grid(module) => {
            let module = app.doc().module(*module)?;
            let part = app.view_parts(&module.kind).iter().find(|part| part.kind == part::GRID)?;
            let params = app.descriptor(&module.kind)?.params.as_slice();
            let done = crate::parts::squares(ui, app, theme, module, params, part, body, colour);
            done.into_iter().next().filter(|_| live).map(|action| Action::AsPlayed(Box::new(action)))
        }
        ControllerKind::Play(plays) => {
            let lit = app.keys_are_on(*plays);
            let face = body.shrink(2.0);
            let button = theme::button(ui, id.with("play"), face, "Keys", lit, theme);
            button.clicked().then(|| to([1.0, 0.0], true))
        }
        ControllerKind::Launch { scene, part } => {
            let doc = app.doc();
            let of = doc.launcher.scene(*scene)?;
            let now = part.map(|part| app.lane_now(part)).unwrap_or_default();
            let plays = match part {
                Some(_) => now.plays.is_some_and(|playing| playing.scene == *scene),
                None => app.scene_plays(of),
            };
            let waits = now.waits.filter(|(next, _)| *next == Some(*scene));
            let face = body.shrink(2.0);
            theme::cap(painter, face, 6.0, theme);
            if plays {
                painter.rect_filled(face.shrink(1.0), 5.0, theme.volume);
            }
            let ink = if plays { Color32::WHITE } else { theme.ink[1] };
            let words = match (part, waits) {
                (_, Some((_, at))) => crate::launcher::until(app.position(), at),
                (Some(_), _) if plays => "press to stop".into(),
                (Some(part), _) if !of.slots.contains_key(part) => "empty".into(),
                (Some(part), _) => app.name_of(*part),
                (None, _) => noot_app::counted(of.slots.len(), "pattern"),
            };
            crate::launcher::sign(painter, face.center() - vec2(0.0, 8.0), plays && part.is_some(), ink);
            text(painter, face.center() + vec2(0.0, 10.0), Align2::CENTER_CENTER, &words, SMALL, ink);
            ui.interact(face, id.with("play"), sense).clicked().then(|| to([1.0, 0.0], true))
        }
        ControllerKind::Tempo => {
            let tempo = app.doc().tempo;
            let shown = pos2(body.center().x, body.top() + 14.0);
            text(painter, shown, Align2::CENTER_CENTER, &format!("{tempo:.2}"), MONO.size(17.0), theme.ink[0]);
            // Drawn up and down, as a knob is.
            let number = ui.interact(body.with_max_y(body.top() + 30.0), id.with("play"), sense);
            let along = ((tempo - 20.0) / 380.0) as f32;
            let tempo = turned(ui, &number, id, along).map(|(along, done)| Action::SetTempo {
                tempo: ((20.0 + along as f64 * 380.0) * 10.0).round() / 10.0,
                done,
            });
            let third = body.width() / 3.0;
            let button = |n: usize, label: &str, lit: bool| {
                let left = body.left() + n as f32 * third;
                let rect = Rect::from_x_y_ranges(left..=left + third - 4.0, body.top() + 34.0..=body.bottom());
                theme::button(ui, id.with(("tempo", n)), rect, label, lit, theme)
            };
            let (slower, tap, faster) =
                (button(0, "-", app.nudging() < 0), button(1, "Tap", false), button(2, "+", app.nudging() > 0));
            let way = faster.is_pointer_button_down_on() as i32 - slower.is_pointer_button_down_on() as i32;
            // Only what this controller has started does it end: a key can nudge as well.
            let was: i32 = ui.data(|d| d.get_temp(id.with("way"))).unwrap_or(0);
            ui.data_mut(|d| d.insert_temp(id.with("way"), way));
            let nudge = (way != was).then_some(Action::NudgeTempo(way));
            let tapped = tap.clicked().then_some(Action::TapTempo);
            nudge.or(tapped).or(tempo).filter(|_| live).map(|action| Action::AsPlayed(Box::new(action)))
        }
    }
}

/// Edit layout: a drag moves a controller, and a drag of its bottom right corner resizes it.
fn lay_out(ui: &Ui, app: &mut App, theme: &Theme, id: Id, rect: Rect, controller: &Controller) {
    let snap = |free: [f32; 2]| match ui.input(|i| i.modifiers.shift) {
        true => free,
        false => free.map(|along| (along / SNAP).round() * SNAP),
    };
    // Where a drag has taken what started at `from`. It is kept from frame to frame as it
    // is before it is put on the grid.
    let dragged = |response: &Response, key: Id, from: [f32; 2]| {
        if !(response.dragged() || response.drag_stopped()) {
            return None;
        }
        let from = if response.drag_started() { from } else { ui.data(|d| d.get_temp(key)).unwrap_or(from) };
        let free = [from[0] + response.drag_delta().x, from[1] + response.drag_delta().y];
        ui.data_mut(|d| d.insert_temp(key, free));
        Some((snap(free), response.drag_stopped()))
    };
    let whole = ui.interact(rect, id, Sense::click_and_drag());
    if whole.clicked() || whole.drag_started() {
        app.run(Action::Select(Selected::Controller(controller.id)));
    }
    if let Some((pos, done)) = dragged(&whole, id, controller.pos) {
        app.run(Action::MoveController { id: controller.id, pos, done });
    }
    let corner = Rect::from_min_max(rect.max - vec2(14.0, 14.0), rect.max);
    for inset in [5.0, 9.0] {
        let line = [corner.max - vec2(inset, 3.0), corner.max - vec2(3.0, inset)];
        ui.painter().line_segment(line, Stroke::new(1.0, theme.ink[1]));
    }
    let handle = ui.interact(corner, id.with("size"), Sense::drag());
    if let Some((size, done)) = dragged(&handle, id.with("size"), controller.size) {
        app.run(Action::ResizeController { id: controller.id, size, done });
    }
}

/// The settings that are tagged, by module. A setting is dragged from here onto the desk.
fn tagged_list(ui: &Ui, app: &mut App, theme: &Theme, list: Rect, desk: Rect) {
    let painter = ui.painter_at(list);
    let at = |x: f32, y: f32| list.min + vec2(x, y);
    text(&painter, at(16.0, 22.0), Align2::LEFT_CENTER, "TAGGED SETTINGS", CAPS, theme.ink[2]);
    let tagged = app.doc().tagged.clone();
    let on_the_desk = |desk: &std::sync::Arc<noot_doc::Desk>| -> Vec<ParamRef> {
        desk.controllers.iter().flat_map(|controller| controller.kind.targets()).collect()
    };
    let placed = app.desk().map_or(Vec::new(), on_the_desk);
    let how: &[&str] = match tagged.is_empty() {
        true => &["None yet. Right-click a knob of", "a module and choose Tag for the", "controller editor."],
        false => &["Drag a setting onto the desk to", "make a knob for it."],
    };
    for (line, words) in how.iter().enumerate() {
        text(&painter, at(16.0, 44.0 + line as f32 * 15.0), Align2::LEFT_CENTER, words, BODY, theme.ink[2]);
    }
    if !tagged.is_empty() {
        let count = format!("{} of {} placed", tagged.iter().filter(|tag| placed.contains(tag)).count(), tagged.len());
        text(&painter, at(list.width() - 16.0, 22.0), Align2::RIGHT_CENTER, &count, SMALL, theme.ink[2]);
    }
    let mut y = 88.0;
    let mut actions = Vec::new();
    for module in app.doc().modules.iter() {
        let of_module: Vec<ParamRef> = tagged.iter().filter(|tag| tag.module == module.id).copied().collect();
        if of_module.is_empty() {
            continue;
        }
        painter.rect_filled(Rect::from_min_size(at(16.0, y - 4.0), vec2(8.0, 8.0)), 2.0, theme::colour(module.colour));
        let (name, wide) = (module.name.to_uppercase(), list.width() - 44.0);
        theme::text_within(&painter, at(32.0, y), Align2::LEFT_CENTER, &name, CAPS, theme.ink[0], wide, 1);
        y += 22.0;
        for target in of_module {
            let Some(about) = app.setting(target.module, target.param) else { continue };
            let row = Rect::from_min_size(at(12.0, y - 11.0), vec2(list.width() - 24.0, 22.0));
            let id = Id::unique(("tagged", target.module, target.param));
            let grip = ui.interact(row.with_max_x(row.right() - 26.0), id, Sense::drag());
            // The mark is filled when the view that is shown has a controller for the setting.
            let line = row.center().y;
            let mark = Rect::from_center_size(pos2(row.left() + 12.0, line), vec2(9.0, 9.0));
            painter.rect_stroke(mark, 2.0, Stroke::new(1.0, theme.ink[2]), StrokeKind::Inside);
            if placed.contains(&target) {
                painter.rect_filled(mark.shrink(2.0), 1.0, theme.sel);
            }
            let value = pos2(row.right() - 32.0, line);
            let value = text(&painter, value, Align2::RIGHT_CENTER, &app.shown(target), MONO, theme.ink[1]);
            let (name, wide) = (pos2(row.left() + 26.0, line), value.left() - 6.0 - (row.left() + 26.0));
            theme::text_within(&painter, name, Align2::LEFT_CENTER, about.name.as_str(), BODY, theme.ink[0], wide, 1);
            let untag = Rect::from_min_size(pos2(row.right() - 22.0, row.top()), vec2(22.0, 22.0));
            let untag = theme::button(ui, id.with("untag"), untag, "x", false, theme);
            if untag.on_hover_text("Takes the tag off. A controller that uses the setting keeps it").clicked() {
                actions.push(Action::TagParam { module: target.module, param: target.param, on: false });
            }
            let pointer = grip.interact_pointer_pos().or(ui.input(|i| i.pointer.latest_pos()));
            if let Some(pointer) = pointer.filter(|_| grip.dragged() || grip.drag_stopped()) {
                // The name goes with the pointer, and a knob is made where it is let go on the desk.
                let over = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, id));
                let name = app.setting_name(target.module, target.param);
                text(&over, pointer + vec2(12.0, 0.0), Align2::LEFT_CENTER, &name, STRONG, theme.ink[0]);
                if grip.drag_stopped() && desk.contains(pointer) {
                    let free = pointer - desk_origin(ui).unwrap_or(desk.min);
                    let pos = [free.x, free.y].map(|along| (along / SNAP).floor() * SNAP);
                    actions.push(Action::AddController { new: NewController::Knob(target), pos: Some(pos) });
                }
            }
            y += 22.0;
        }
        y += 8.0;
    }
    actions.into_iter().for_each(|action| app.run(action));
}

/// The panel when no controller is chosen: the view that is shown.
fn view_panel(ui: &mut Ui, app: &mut App, theme: &Theme, editing: &mut Option<(Id, String)>, panel: Rect) {
    let at = |x: f32, y: f32| panel.min + vec2(x, y);
    text(ui.painter(), at(16.0, 22.0), Align2::LEFT_CENTER, "VIEW", CAPS, theme.ink[2]);
    let Some(desk) = app.desk().cloned() else {
        let how = "No view yet. The first controller makes one.";
        text(ui.painter(), at(16.0, 48.0), Align2::LEFT_CENTER, how, BODY, theme.ink[2]);
        return;
    };
    let field = Rect::from_min_size(at(16.0, 36.0), vec2(panel.width() - 32.0, 26.0));
    if let Some(name) = theme::text_field(ui, Id::unique(("view name", desk.id)), field, &desk.name, editing) {
        app.run(Action::RenameDesk { id: desk.id, name });
    }
    let count = noot_app::counted(desk.controllers.len(), "controller");
    text(ui.painter(), at(16.0, 82.0), Align2::LEFT_CENTER, &count, MONO, theme.ink[2]);
    let delete = Rect::from_min_size(at(16.0, 100.0), vec2(110.0, 26.0));
    if theme::button(ui, Id::unique("delete view"), delete, "Delete view", false, theme).clicked() {
        app.run(Action::DeleteDesk(desk.id));
    }
    let how = ["A click on the name of a controller chooses it.", "Edit layout moves and resizes the controllers."];
    for (line, words) in how.into_iter().enumerate() {
        text(ui.painter(), at(16.0, 152.0 + line as f32 * 15.0), Align2::LEFT_CENTER, words, SMALL, theme.ink[2]);
    }
}

/// A button that names a setting, or says `none` when there is none, and opens the list of
/// tagged settings to choose one.
fn setting_button(
    ui: &Ui,
    app: &App,
    theme: &Theme,
    id: Id,
    rect: Rect,
    now: Option<ParamRef>,
    none: &str,
) -> Option<ParamRef> {
    let name = now.map_or(none.to_string(), |target| app.setting_name(target.module, target.param));
    let button = theme::button(ui, id, rect, &name, false, theme);
    let mut chosen = None;
    Popup::menu(&button).show(|ui| {
        ui.set_min_width(240.0);
        egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
            let doc = app.doc();
            if doc.tagged.is_empty() {
                ui.label("No setting is tagged yet. Right-click a knob of a module.");
            }
            for module in doc.modules.iter().filter(|module| doc.tagged.iter().any(|tag| tag.module == module.id)) {
                menu_heading(ui, theme, &module.name.to_uppercase());
                for target in doc.tagged.iter().filter(|tag| tag.module == module.id) {
                    let Some(about) = app.setting(target.module, target.param) else { continue };
                    if menu_row(ui, theme, about.name.as_str(), &app.shown(*target), now == Some(*target)) {
                        chosen = Some(*target);
                    }
                }
            }
        });
    });
    chosen
}

/// A small dial for a value of a setting, with a name and the value under it. Gives what
/// it was turned to, and whether the turning is over.
#[allow(clippy::too_many_arguments)]
fn value_dial(
    ui: &Ui,
    theme: &Theme,
    id: Id,
    centre: Pos2,
    name: &str,
    about: &Param,
    value: f32,
    usual: f32,
) -> Option<(f32, bool)> {
    let turned = theme::dial(ui, id, centre, to_knob(about, value), theme.control, theme, 1.0);
    text(ui.painter(), centre + vec2(0.0, 25.0), Align2::CENTER_CENTER, name, CAPS.size(8.5), theme.ink[1]);
    let shown = show_value(about, value);
    text(ui.painter(), centre + vec2(0.0, 39.0), Align2::CENTER_CENTER, &shown, MONO.size(10.0), theme.ink[0]);
    turned_to(turned, about, usual)
}

/// The value a dial of a setting was turned to, and whether the turning is over. A
/// double-click puts it at `usual`.
fn turned_to(turned: Option<Turn>, about: &Param, usual: f32) -> Option<(f32, bool)> {
    match turned? {
        Turn::To(to, done) => Some((from_knob(about, to), done)),
        Turn::Reset => Some((usual, true)),
    }
}

/// How tall `way_editor` is.
const WAY: f32 = 146.0;

/// The part of the panel for one way: its setting, the two ends of the way and its curve.
/// Gives back the way as the user changed it, and whether the change is finished.
#[allow(clippy::too_many_arguments)]
fn way_editor(
    ui: &Ui,
    app: &App,
    theme: &Theme,
    id: Id,
    at: Pos2,
    wide: f32,
    way: Option<Way>,
    ends: [&str; 2],
    curved: bool,
) -> Option<(Way, bool)> {
    let button = Rect::from_min_size(at, vec2(wide, 26.0));
    let now = way.map(|way| way.target);
    if let Some(target) = setting_button(ui, app, theme, id.with("setting"), button, now, "Choose a setting") {
        let about = app.setting(target.module, target.param)?;
        let curve = way.map_or(Curve::Linear, |way| way.curve);
        return Some((Way { target, from: about.min, to: about.max, curve }, true));
    }
    let way = way?;
    let about = app.setting(way.target.module, way.target.param)?;
    let mut changed = None;
    let from = value_dial(ui, theme, id.with("from"), at + vec2(44.0, 56.0), ends[0], about, way.from, about.min);
    if let Some((from, done)) = from {
        changed = Some((Way { from, ..way }, done));
    }
    let to = value_dial(ui, theme, id.with("to"), at + vec2(128.0, 56.0), ends[1], about, way.to, about.max);
    if let Some((to, done)) = to {
        changed = Some((Way { to, ..way }, done));
    }
    if curved {
        let curves = Curve::ALL.map(Curve::name);
        let chosen = Curve::ALL.iter().position(|curve| *curve == way.curve).unwrap_or(0);
        text(ui.painter(), at + vec2(0.0, 121.0), Align2::LEFT_CENTER, "CURVE", CAPS.size(8.5), theme.ink[1]);
        let across = at.x + wide - theme::segmented_width(ui.painter(), &curves);
        if let Some(curve) = theme::segmented(ui, pos2(across, at.y + 108.0), &curves, chosen, theme) {
            changed = Some((Way { curve: Curve::ALL[curve], ..way }, true));
        }
    }
    changed
}

/// The panel for the controller that is chosen: its name, its size and what it does.
fn controller_panel(
    ui: &mut Ui,
    app: &mut App,
    theme: &Theme,
    editing: &mut Option<(Id, String)>,
    id: noot_doc::Id,
    panel: Rect,
) {
    let Some(controller) = app.doc().controller(id).map(|(_, controller)| controller.clone()) else { return };
    let (what, rows) = match &controller.kind {
        ControllerKind::Knob(_) => ("KNOB", 60.0 + WAY),
        ControllerKind::Slider(_) => ("SLIDER", 60.0 + WAY),
        ControllerKind::Button { .. } => ("BUTTON", 100.0 + WAY),
        ControllerKind::CrossFader { .. } => ("CROSS-FADER", 2.0 * (WAY + 24.0)),
        ControllerKind::Viewport { sets, .. } => ("VIEWPORT", 120.0 + sets.len() as f32 * 96.0),
        ControllerKind::Switch { positions, .. } => {
            let sets: usize = positions.iter().map(|position| position.sets.len()).sum();
            ("SWITCH", 50.0 + positions.len() as f32 * 76.0 + sets as f32 * 34.0)
        }
        ControllerKind::Scene { .. } => ("SCENE", 120.0),
        ControllerKind::Meter(_) => ("METER", 30.0),
        ControllerKind::Label => ("LABEL", 0.0),
        ControllerKind::Loops(_) => ("LOOPS", 30.0),
        ControllerKind::Grid(_) => ("GRID", 30.0),
        ControllerKind::Tempo => ("TEMPO", 30.0),
        ControllerKind::Launch { .. } => ("LAUNCH BUTTON", 100.0),
        ControllerKind::Play(_) => ("KEYS BUTTON", 100.0),
    };
    // What a control of MIDI hardware can be learned for: each way of a viewport, or the controller.
    let ways: &[&str] = match &controller.kind {
        ControllerKind::Meter(_)
        | ControllerKind::Label
        | ControllerKind::Loops(_)
        | ControllerKind::Grid(_)
        | ControllerKind::Tempo => &[],
        ControllerKind::Viewport { .. } => &["Across", "Down"],
        _ => &[""],
    };
    let midi = if ways.is_empty() { 0.0 } else { 30.0 + ways.len() as f32 * 30.0 };
    crate::scrolled(ui, panel, "controller panel", 190.0 + midi + rows, |ui, origin| {
        let at = |x: f32, y: f32| origin + vec2(x, y);
        let wide = panel.width() - 32.0;
        let caption = |ui: &Ui, y: f32, words: &str| {
            text(ui.painter(), at(16.0, y), Align2::LEFT_CENTER, words, CAPS, theme.ink[2]);
        };
        caption(ui, 22.0, what);
        let field = Rect::from_min_size(at(16.0, 36.0), vec2(wide, 26.0));
        if let Some(name) = theme::text_field(ui, Id::unique(("controller name", id)), field, &controller.name, editing)
        {
            app.run(Action::RenameController { id, name });
        }
        text(ui.painter(), at(16.0, 86.0), Align2::LEFT_CENTER, "Size", BODY, theme.ink[1]);
        for axis in 0..2 {
            let across = panel.width() - 16.0 - (2 - axis) as f32 * (theme::STEPPER + 6.0) + 6.0;
            let shown = format!("{:.0}", controller.size[axis]);
            let step = theme::stepper(ui, Id::unique(("controller size", axis)), at(across, 74.0), &shown, theme);
            if step != 0 {
                let mut size = controller.size;
                size[axis] += step as f32 * SNAP;
                app.run(Action::ResizeController { id, size, done: true });
            }
        }

        let mut y = 124.0;
        if !ways.is_empty() {
            caption(ui, y, "MIDI");
            y += 26.0;
        }
        for (axis, way) in ways.iter().enumerate() {
            let target = MidiTarget::Controller { id, axis };
            let learned = app.learned(target).map(noot_app::midi_name);
            let waiting = app.learning() == Some(target);
            let shown = match &learned {
                _ if waiting => "move a control",
                Some(control) => control,
                None => "none",
            };
            text(ui.painter(), at(16.0, y), Align2::LEFT_CENTER, way, BODY, theme.ink[1]);
            let across = if way.is_empty() { 16.0 } else { 64.0 };
            text(
                ui.painter(),
                at(across, y),
                Align2::LEFT_CENTER,
                shown,
                MONO,
                theme.ink[if learned.is_some() { 0 } else { 2 }],
            );
            let learn = Rect::from_min_size(at(panel.width() - 16.0 - 52.0 - 6.0 - 50.0, y - 12.0), vec2(50.0, 24.0));
            if theme::button(ui, Id::unique(("midi learn", axis)), learn, "Learn", waiting, theme).clicked() {
                app.run(Action::LearnMidi(target));
            }
            let forget = Rect::from_min_size(at(panel.width() - 16.0 - 52.0, y - 12.0), vec2(52.0, 24.0));
            if learned.is_some()
                && theme::button(ui, Id::unique(("midi forget", axis)), forget, "Forget", false, theme).clicked()
            {
                app.run(Action::ForgetMidi(target));
            }
            y += 30.0;
        }
        if !ways.is_empty() {
            y += 4.0;
        }
        let mut change: Option<(ControllerKind, bool)> = None;
        let own = Id::unique(("controller panel", id));
        match &controller.kind {
            ControllerKind::Knob(way) | ControllerKind::Slider(way) | ControllerKind::Button { way, .. } => {
                // The same setting can be a knob, a slider or a button.
                let looks = ["Knob", "Slider", "Button"];
                let toggle = matches!(controller.kind, ControllerKind::Button { toggle: true, .. });
                let look = match controller.kind {
                    ControllerKind::Knob(_) => 0,
                    ControllerKind::Slider(_) => 1,
                    _ => 2,
                };
                let make = |look: usize, way: Way, toggle: bool| match look {
                    0 => ControllerKind::Knob(way),
                    1 => ControllerKind::Slider(way),
                    _ => ControllerKind::Button { way, toggle },
                };
                caption(ui, y, "LOOK");
                let across = panel.width() - 16.0 - theme::segmented_width(ui.painter(), &looks);
                if let Some(chosen) = theme::segmented(ui, at(across, y - 13.0), &looks, look, theme) {
                    change = Some((make(chosen, *way, toggle), true));
                }
                y += 36.0;
                let ends = if look == 2 { ["OFF", "ON"] } else { ["FROM", "TO"] };
                if let Some((way, done)) =
                    way_editor(ui, app, theme, own, at(16.0, y), wide, Some(*way), ends, look != 2)
                {
                    change = Some((make(look, way, toggle), done));
                }
                y += WAY;
                if look == 2 {
                    caption(ui, y, "WHEN PRESSED");
                    let hows = ["Hold", "Toggle"];
                    let across = panel.width() - 16.0 - theme::segmented_width(ui.painter(), &hows);
                    if let Some(chosen) = theme::segmented(ui, at(across, y - 13.0), &hows, toggle as usize, theme) {
                        change = Some((make(2, *way, chosen == 1), true));
                    }
                    y += 40.0;
                }
            }
            ControllerKind::CrossFader { ends, at: stands } => {
                for (end, name) in ["LEFT END", "RIGHT END"].into_iter().enumerate() {
                    caption(ui, y, name);
                    let editor = way_editor(
                        ui,
                        app,
                        theme,
                        own.with(end),
                        at(16.0, y + 12.0),
                        wide,
                        ends[end],
                        ["FROM", "TO"],
                        true,
                    );
                    if let Some((way, done)) = editor {
                        let mut ends = *ends;
                        ends[end] = Some(way);
                        change = Some((ControllerKind::CrossFader { ends, at: *stands }, done));
                    }
                    y += if ends[end].is_some() { WAY + 24.0 } else { 56.0 };
                }
            }
            ControllerKind::Viewport { sets, curves, at: stands } => {
                let made =
                    |sets: Vec<Corners>, curves: [Curve; 2]| ControllerKind::Viewport { sets, curves, at: *stands };
                let names = Curve::ALL.map(Curve::name);
                for (axis, name) in ["ACROSS", "DOWN"].into_iter().enumerate() {
                    caption(ui, y, name);
                    let chosen = Curve::ALL.iter().position(|curve| *curve == curves[axis]).unwrap_or(0);
                    let across = panel.width() - 16.0 - theme::segmented_width(ui.painter(), &names);
                    if let Some(curve) = theme::segmented(ui, at(across, y - 13.0), &names, chosen, theme) {
                        let mut curves = *curves;
                        curves[axis] = Curve::ALL[curve];
                        change = Some((made(sets.clone(), curves), true));
                    }
                    y += 32.0;
                }
                // Each setting, with the value it has at each of the four corners.
                for (n, set) in sets.iter().enumerate() {
                    let Some(about) = app.setting(set.target.module, set.target.param) else { continue };
                    let name = app.setting_name(set.target.module, set.target.param);
                    let (left, wide) = (Align2::LEFT_CENTER, panel.width() - 60.0);
                    theme::text_within(ui.painter(), at(16.0, y + 6.0), left, &name, STRONG, theme.ink[0], wide, 1);
                    let remove = Rect::from_min_size(at(panel.width() - 38.0, y - 5.0), vec2(22.0, 22.0));
                    if theme::button(ui, own.with(("remove", n)), remove, "x", false, theme).clicked() {
                        let mut sets = sets.clone();
                        sets.remove(n);
                        change = Some((made(sets, *curves), true));
                    }
                    for (corner, name) in ["TOP L", "TOP R", "BOT L", "BOT R"].into_iter().enumerate() {
                        let centre = at(44.0 + corner as f32 * 66.0, y + 40.0);
                        let dial = own.with((n, corner));
                        let usual = about.default;
                        if let Some((value, done)) =
                            value_dial(ui, theme, dial, centre, name, about, set.values[corner], usual)
                        {
                            let mut sets = sets.clone();
                            sets[n].values[corner] = value;
                            change = Some((made(sets, *curves), done));
                        }
                    }
                    y += 96.0;
                }
                let add = Rect::from_min_size(at(16.0, y), vec2(wide, 26.0));
                if let Some(target) = setting_button(ui, app, theme, own.with("add"), add, None, "+ Add a setting") {
                    let value = app.doc().module(target.module).and_then(|m| m.params.get(target.param).copied());
                    let mut sets = sets.clone();
                    sets.push(Corners { target, values: [value.unwrap_or(0.0); 4] });
                    change = Some((made(sets, *curves), true));
                }
                y += 40.0;
            }
            ControllerKind::Switch { positions, at: stands } => {
                let made = |positions: Vec<Position>| {
                    let at = (*stands).min(positions.len().saturating_sub(1));
                    ControllerKind::Switch { positions, at }
                };
                for (p, position) in positions.iter().enumerate() {
                    let field = Rect::from_min_size(at(16.0, y), vec2(wide, 26.0));
                    let field_id = own.with(("position", p));
                    if let Some(name) = theme::text_field(ui, field_id, field, &position.name, editing) {
                        let mut positions = positions.clone();
                        positions[p].name = name;
                        change = Some((made(positions), true));
                    }
                    y += 34.0;
                    for (s, (target, value)) in position.sets.iter().enumerate() {
                        let Some(about) = app.setting(target.module, target.param) else { continue };
                        let name = app.setting_name(target.module, target.param);
                        // The value the position gives it, on a dial with the value beside it.
                        let centre = at(panel.width() - 60.0, y + 14.0);
                        let stands = to_knob(about, *value);
                        let turned = theme::dial(ui, own.with((p, s)), centre, stands, theme.control, theme, 1.0);
                        let shown = show_value(about, *value);
                        let (right, mono) = (Align2::RIGHT_CENTER, MONO);
                        let shown = text(ui.painter(), centre - vec2(22.0, 0.0), right, &shown, mono, theme.ink[0]);
                        let (left, wide) = (at(24.0, y + 14.0), shown.left() - 8.0 - at(24.0, 0.0).x);
                        theme::text_within(ui.painter(), left, Align2::LEFT_CENTER, &name, BODY, theme.ink[0], wide, 1);
                        if let Some((value, done)) = turned_to(turned, about, about.default) {
                            let mut positions = positions.clone();
                            positions[p].sets[s].1 = value;
                            change = Some((made(positions), done));
                        }
                        let remove = Rect::from_min_size(at(panel.width() - 38.0, y + 3.0), vec2(22.0, 22.0));
                        if theme::button(ui, own.with(("remove", p, s)), remove, "x", false, theme).clicked() {
                            let mut positions = positions.clone();
                            positions[p].sets.remove(s);
                            change = Some((made(positions), true));
                        }
                        y += 34.0;
                    }
                    let add = Rect::from_min_size(at(24.0, y), vec2(wide - 8.0, 26.0));
                    let adds = setting_button(ui, app, theme, own.with(("add", p)), add, None, "+ Add a setting");
                    if let Some(target) = adds {
                        let value = app.doc().module(target.module).and_then(|m| m.params.get(target.param).copied());
                        let mut positions = positions.clone();
                        positions[p].sets.push((target, value.unwrap_or(0.0)));
                        change = Some((made(positions), true));
                    }
                    y += 42.0;
                }
                let (words, middle) =
                    if positions.len() < 3 { ("Add a middle position", true) } else { ("Take the middle out", false) };
                let button = Rect::from_min_size(at(16.0, y), vec2(170.0, 26.0));
                if theme::button(ui, own.with("middle"), button, words, false, theme).clicked() {
                    let mut positions = positions.clone();
                    match middle {
                        true => positions.insert(1, Position { name: "Middle".into(), sets: Vec::new() }),
                        false => drop(positions.remove(1)),
                    }
                    change = Some((made(positions), true));
                }
                y += 40.0;
            }
            ControllerKind::Scene { places, fade } => {
                let stored = format!("Has where {} stood.", noot_app::counted(places.len(), "controller"));
                text(ui.painter(), at(16.0, y), Align2::LEFT_CENTER, &stored, BODY, theme.ink[1]);
                let store = Rect::from_min_size(at(16.0, y + 16.0), vec2(wide, 26.0));
                let words = "Store where they stand now";
                if theme::button(ui, own.with("store"), store, words, false, theme).clicked() {
                    app.run(Action::StoreScene(id));
                }
                // How long the controllers take to get there: half a second more or less a step.
                text(ui.painter(), at(16.0, y + 72.0), Align2::LEFT_CENTER, "Fade", BODY, theme.ink[1]);
                let shown = if *fade > 0.0 { format!("{fade:.1} s") } else { "at once".to_string() };
                let stepper = at(panel.width() - 16.0 - theme::STEPPER, y + 60.0);
                let step = theme::stepper(ui, own.with("fade"), stepper, &shown, theme);
                if step != 0 {
                    let fade = (fade + step as f32 * 0.5).clamp(0.0, 30.0);
                    change = Some((ControllerKind::Scene { places: places.clone(), fade }, true));
                }
                y += 104.0;
            }
            ControllerKind::Meter(module) => {
                let name = app.doc().module(*module).map_or(String::new(), |module| module.name.clone());
                let words = format!("Shows how loud {name} is.");
                text(ui.painter(), at(16.0, y), Align2::LEFT_CENTER, &words, BODY, theme.ink[1]);
                y += 30.0;
            }
            ControllerKind::Label => {}
            ControllerKind::Loops(module) | ControllerKind::Grid(module) => {
                let words = format!("Plays {}.", app.name_of(*module));
                text(ui.painter(), at(16.0, y), Align2::LEFT_CENTER, &words, BODY, theme.ink[1]);
                y += 30.0;
            }
            ControllerKind::Play(plays) => {
                let words = match plays {
                    Some(plays) => format!("Has the keys play {}.", app.name_of(*plays)),
                    None => "Has the keys play the split.".into(),
                };
                text(ui.painter(), at(16.0, y), Align2::LEFT_CENTER, &words, BODY, theme.ink[1]);
                y += 30.0;
            }
            ControllerKind::Launch { scene, part } => {
                let scene = app.doc().launcher.scene(*scene).map_or("", |scene| scene.name.as_str());
                let words = match part {
                    Some(part) => format!("Starts and stops {}, in the scene {scene}.", app.name_of(*part)),
                    None => format!("Starts the scene {scene} of the launcher."),
                };
                text(ui.painter(), at(16.0, y), Align2::LEFT_CENTER, &words, BODY, theme.ink[1]);
                y += 30.0;
            }
            ControllerKind::Tempo => {
                let words = "Drag the number, tap the beat, or hold - or +.";
                text(ui.painter(), at(16.0, y), Align2::LEFT_CENTER, words, BODY, theme.ink[1]);
                y += 30.0;
            }
        }
        if let Some((kind, done)) = change {
            app.run(Action::SetController { id, kind, done });
        }
        let delete = Rect::from_min_size(at(16.0, y + 8.0), vec2(130.0, 26.0));
        if theme::button(ui, Id::unique("delete controller"), delete, "Delete controller", false, theme).clicked() {
            app.run(Action::DeleteSelected);
        }
    });
}
