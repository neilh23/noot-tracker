//! The launcher: a column of slots for each lane and a row for each scene, with the buttons
//! that start and stop them, and a panel for the slot that is chosen.

use crate::theme::{self, BODY, CAPS, SMALL, STRONG, Theme, menu_row, mix, text};
use crate::timeline::{self, bars, draw_picture, lane_of_module, picture_of, steps};
use egui::{Align2, Color32, Id, Pos2, Rect, ScrollArea, Sense, Shape, Stroke, StrokeKind, Ui, UiBuilder, pos2, vec2};
use noot_app::{Action, App, Cue, LaneNow, NewController, counted, display_that_fits, row_ticks};
use noot_core::{TICKS_PER_BEAT, Tick};
use noot_doc::{BlockDisplay, FollowOn, FollowTo, Pattern, Scene, Timing};

const SCENES: f32 = 176.0;
const HEAD: f32 = 46.0;
const SLOT: f32 = 84.0;
const STOPS: f32 = 38.0;
const PANEL: f32 = 260.0;
const GAP: f32 = 6.0;
/// How wide a lane is at least, and at most.
const LANE: [f32; 2] = [150.0, 240.0];

const TIMINGS: [(Timing, &str); 3] =
    [(Timing::Bar, "Bar"), (Timing::Beat, "Beat"), (Timing::Pattern, "End of pattern")];
const FOLLOWS: [(FollowTo, &str, &str); 5] = [
    (FollowTo::NextSlot, "Next slot", "next"),
    (FollowTo::RandomSlot, "Random slot", "random"),
    (FollowTo::NextVariation, "Next variation", "next variation"),
    (FollowTo::RandomVariation, "Random variation", "random variation"),
    (FollowTo::Stop, "Stop", "stop"),
];

/// The switch between the two views of the song editor. Returns where it ends.
pub fn switch(ui: &Ui, app: &mut App, theme: &Theme, at: Pos2) -> f32 {
    let views = ["Timeline", "Launcher"];
    if let Some(view) = theme::segmented(ui, at - vec2(0.0, 13.0), &views, app.view.launcher as usize, theme) {
        app.run(Action::ShowLauncher(view == 1));
    }
    at.x + theme::segmented_width(ui.painter(), &views)
}

/// The tools of the launcher, to the right of the switch.
pub fn tools(ui: &Ui, app: &mut App, theme: &Theme, tools: Rect) {
    let painter = ui.painter();
    let centre = tools.center().y;
    let mut x = text(painter, pos2(tools.left(), centre), Align2::LEFT_CENTER, "Start on", BODY, theme.ink[1]).right();
    x += 8.0;
    let names = TIMINGS.map(|(_, name)| name);
    let chosen = TIMINGS.iter().position(|(timing, _)| *timing == app.doc().launcher.timing).unwrap_or(0);
    if let Some(timing) = theme::segmented(ui, pos2(x, centre - 13.0), &names, chosen, theme) {
        app.run(Action::SetLaunchTiming(TIMINGS[timing].0));
    }
    x += theme::segmented_width(painter, &names) + 14.0;
    if app.view.record {
        let words = if app.recording_performance() { "Recording into the timeline" } else { "Record is on" };
        let chip = Rect::from_min_size(pos2(x, centre - 11.0), vec2(theme::width(painter, words, STRONG) + 20.0, 22.0));
        painter.rect_filled(chip, 4.0, theme.rec);
        text(painter, chip.center(), Align2::CENTER_CENTER, words, STRONG, Color32::WHITE);
        x = chip.right();
    }
    let (scenes, lanes) = (app.doc().launcher.scenes.len(), app.launch_lanes().len());
    let counts = format!("{} - {}", counted(scenes, "scene"), counted(lanes, "lane"));
    if x + theme::width(painter, &counts, BODY) + 30.0 < tools.right() {
        text(painter, pos2(tools.right() - 12.0, centre), Align2::RIGHT_CENTER, &counts, BODY, theme.ink[2]);
    }
}

/// A triangle for start, or a square for stop.
pub(crate) fn sign(painter: &egui::Painter, centre: Pos2, stop: bool, ink: Color32) {
    if stop {
        painter.rect_filled(Rect::from_center_size(centre, vec2(8.0, 8.0)), 1.0, ink);
        return;
    }
    let corners = vec![centre + vec2(-3.5, -5.0), centre + vec2(5.0, 0.0), centre + vec2(-3.5, 5.0)];
    painter.add(Shape::convex_polygon(corners, ink, Stroke::NONE));
}

/// How long until a place in the song, in beats.
pub(crate) fn until(here: Tick, at: Tick) -> String {
    let beats = ((at - here).max(0) as f64 / TICKS_PER_BEAT as f64).ceil() as usize;
    if beats == 0 { "now".into() } else { format!("in {}", counted(beats, "beat")) }
}

pub fn show(
    ui: &mut Ui,
    app: &mut App,
    theme: &Theme,
    state: &mut timeline::State,
    editing: &mut Option<(Id, String)>,
) {
    let body = ui.max_rect();
    ui.painter().rect_filled(body, 0.0, theme.well);
    let panel = body.with_min_x(body.right() - if app.view.full_screen { 0.0 } else { PANEL });
    let area = body.with_max_x(panel.left()).shrink(10.0);
    let (lanes, scenes) = (app.launch_lanes(), app.doc().launcher.scenes.clone());

    if lanes.is_empty() {
        let words = "Patterns are started here by hand. Write a pattern for a module first";
        text(ui.painter(), area.center(), Align2::CENTER_CENTER, words, BODY, theme.ink[2]);
    } else {
        let grid = Rect::from_min_max(area.min + vec2(SCENES + GAP, HEAD + GAP), area.max - vec2(0.0, STOPS + GAP));
        let wide = (grid.width() / lanes.len() as f32).clamp(LANE[0], LANE[1]);
        // Only the slots are scrolled. The names and the stop buttons go along with them.
        let mut slots = ui.new_child(UiBuilder::new().max_rect(grid));
        let scrolled = ScrollArea::both().id_salt("launcher").auto_shrink(false).show_viewport(&mut slots, |ui, _| {
            let size = vec2(wide * lanes.len() as f32, (SLOT + GAP) * (scenes.len() + 1) as f32);
            let (all, _) = ui.allocate_exact_size(size, Sense::hover());
            for (row, scene) in scenes.iter().enumerate() {
                for (column, lane) in lanes.iter().enumerate() {
                    let at = all.min + vec2(column as f32 * wide, row as f32 * (SLOT + GAP));
                    let slot = Rect::from_min_size(at, vec2(wide - GAP, SLOT));
                    if ui.is_rect_visible(slot) {
                        show_slot(ui, app, theme, state, scene, *lane, slot);
                    }
                }
            }
        });
        let offset = scrolled.state.clamped_offset();
        let heads = Rect::from_min_max(pos2(grid.left(), area.top()), pos2(area.right(), area.top() + HEAD));
        let stops = heads.translate(vec2(0.0, area.height() - STOPS)).with_max_y(area.bottom());
        for (clip, stop) in [(heads, false), (stops, true)] {
            let mut ui = ui.new_child(UiBuilder::new().max_rect(clip));
            ui.set_clip_rect(clip);
            for (column, lane) in lanes.iter().enumerate() {
                let left = clip.left() + column as f32 * wide - offset.x;
                let rect = Rect::from_min_size(pos2(left, clip.top()), vec2(wide - GAP, clip.height()));
                match stop {
                    true => stop_button(&ui, app, theme, *lane, rect),
                    false => lane_head(&ui, app, theme, *lane, rect),
                }
            }
        }
        let beside = Rect::from_min_max(pos2(area.left(), grid.top()), pos2(area.left() + SCENES, grid.bottom()));
        let mut rows = ui.new_child(UiBuilder::new().max_rect(beside));
        rows.set_clip_rect(beside);
        for row in 0..=scenes.len() {
            let top = beside.top() + row as f32 * (SLOT + GAP) - offset.y;
            let rect = Rect::from_min_size(pos2(beside.left(), top), vec2(SCENES, SLOT));
            match scenes.get(row) {
                Some(scene) => scene_head(&rows, app, theme, row, scene, rect),
                None => {
                    let add = rect.with_max_y(rect.top() + 34.0);
                    let button = theme::button(&rows, Id::unique("add scene"), add, "+ Add scene", false, theme);
                    if crate::tip(app, button, &Action::AddScene).clicked() {
                        app.run(Action::AddScene);
                    }
                }
            }
        }
        text(ui.painter(), area.min + vec2(4.0, HEAD / 2.0), Align2::LEFT_CENTER, "SCENES", CAPS, theme.ink[2]);
        let all = Rect::from_min_size(pos2(area.left(), area.bottom() - STOPS), vec2(SCENES, STOPS));
        let button = theme::button(ui, Id::unique("stop lanes"), all, "Stop all", false, theme);
        if crate::tip(app, button, &Action::StopLanes).clicked() {
            app.run(Action::StopLanes);
        }
    }

    if panel.width() > 0.0 {
        ui.painter().rect_filled(panel, 0.0, theme.m[1]);
        ui.painter().vline(panel.left() + 0.5, panel.y_range(), Stroke::new(1.0, theme.m[4]));
        let mut ui = ui.new_child(UiBuilder::new().max_rect(panel.shrink2(vec2(14.0, 12.0))));
        ScrollArea::vertical().id_salt("slot").auto_shrink(false).show(&mut ui, |ui| {
            show_panel(ui, app, theme, editing);
        });
    }
}

/// The colour of a lane: that of its module, or of the first module of its group.
fn colour(app: &App, theme: &Theme, lane: noot_doc::Id) -> Color32 {
    let doc = app.doc();
    let module = doc.module(lane).or_else(|| doc.members(lane).next());
    module.map_or(theme.accent, |module| theme::colour(module.colour))
}

fn lane_head(ui: &Ui, app: &mut App, theme: &Theme, lane: noot_doc::Id, rect: Rect) {
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    let colour = colour(app, theme, lane);
    painter.rect(rect, 5.0, theme.m[1], Stroke::new(1.0, theme.m[4]), StrokeKind::Inside);
    painter.rect_filled(rect.with_max_y(rect.top() + 3.0), 2.0, colour);
    let doc = app.doc().clone();
    let (kind, room) = match doc.module(lane) {
        Some(module) => {
            (app.descriptor(&module.kind).map_or(module.kind.clone(), |d| d.name.as_str().to_string()), 52.0)
        }
        None if doc.group(lane).is_some() => ("The part of the group".into(), 8.0),
        None => ("Controller moves".into(), 8.0),
    };
    let names = painter.with_clip_rect(rect.with_max_x(rect.right() - room).intersect(ui.clip_rect()));
    let at = rect.left_center() + vec2(10.0, 0.0);
    text(&names, at - vec2(0.0, 6.0), Align2::LEFT_CENTER, &app.name_of(lane), STRONG, theme.ink[0]);
    text(&names, at + vec2(0.0, 9.0), Align2::LEFT_CENTER, &kind, SMALL, theme.ink[2]);
    if let Some(module) = doc.module(lane) {
        let response = ui.interact(rect, Id::unique(("launcher lane", lane)), Sense::click());
        lane_of_module(ui, app, theme, module, &response, rect);
    }
}

fn stop_button(ui: &Ui, app: &mut App, theme: &Theme, lane: noot_doc::Id, rect: Rect) {
    let LaneNow { plays, waits } = app.lane_now(lane);
    let stops = waits.filter(|(scene, _)| scene.is_none());
    let label = match stops {
        Some((_, at)) => format!("Stops {}", until(app.position(), at)),
        None => "Stop".into(),
    };
    if theme::button(ui, Id::unique(("stop lane", lane)), rect, &label, stops.is_some(), theme).clicked() {
        app.run(Action::StopLane(lane));
    }
    if plays.is_some() && stops.is_none() {
        painter_dot(ui, rect.left_center() + vec2(14.0, 0.0), theme.volume);
    }
}

/// A pair of headphones: what is listened to.
fn headphones(painter: &egui::Painter, at: Pos2, colour: Color32) {
    let over = (0..=12).map(|n| at + egui::Vec2::angled(std::f32::consts::PI * (1.0 + n as f32 / 12.0)) * 7.0);
    painter.line(over.collect(), Stroke::new(1.8, colour));
    for side in [-7.0, 7.0] {
        painter.rect_filled(Rect::from_center_size(at + vec2(side, 3.0), vec2(4.5, 7.5)), 2.0, colour);
    }
}

/// A dot that says something plays.
fn painter_dot(ui: &Ui, at: Pos2, colour: Color32) {
    ui.painter().circle_filled(at, 3.5, colour);
}

fn scene_head(ui: &Ui, app: &mut App, theme: &Theme, row: usize, scene: &Scene, rect: Rect) {
    let painter = ui.painter();
    let (plays, chosen) = (app.scene_plays(scene), app.view.clip.is_some_and(|(at, _)| at == scene.id));
    let response = ui.interact(rect, Id::unique(("scene", scene.id)), Sense::click());
    painter.rect_filled(rect, 5.0, if chosen { theme.sel2 } else { theme.m[1] });
    let edge = if plays { Stroke::new(2.0, theme.volume) } else { Stroke::new(1.0, theme.m[4]) };
    painter.rect_stroke(rect, 5.0, edge, StrokeKind::Inside);
    let number = rect.left_center() + vec2(18.0, 0.0);
    painter.circle_filled(number, 10.0, if plays { theme.volume } else { theme.m[3] });
    let ink = if plays { Color32::WHITE } else { theme.ink[1] };
    text(painter, number, Align2::CENTER_CENTER, &(row + 1).to_string(), STRONG.size(10.0), ink);
    let start = Rect::from_center_size(rect.right_center() - vec2(24.0, 0.0), vec2(32.0, 32.0));
    let names = painter.with_clip_rect(rect.with_max_x(start.left() - 4.0).intersect(ui.clip_rect()));
    let at = rect.left_center() + vec2(36.0, 0.0);
    text(&names, at - vec2(0.0, 8.0), Align2::LEFT_CENTER, &scene.name, STRONG, theme.ink[0]);
    let holds = counted(scene.slots.len(), "pattern");
    text(&names, at + vec2(0.0, 8.0), Align2::LEFT_CENTER, &holds, SMALL, theme.ink[2]);
    // Choosing a scene keeps the lane that was chosen.
    let lane = app.view.clip.map(|(_, lane)| lane).or(app.launch_lanes().first().copied());
    if response.clicked()
        && let Some(lane) = lane
    {
        app.run(Action::ChooseSlot(Some((scene.id, lane))));
    }
    let button = theme::button(ui, Id::unique(("start scene", scene.id)), start, "", plays, theme);
    sign(painter, start.center(), false, if plays { theme.volume } else { theme.ink[0] });
    if crate::tip(app, button, &Action::LaunchSelectedScene).clicked() {
        app.run(Action::LaunchScene(scene.id));
    }
}

fn show_slot(
    ui: &Ui,
    app: &mut App,
    theme: &Theme,
    state: &mut timeline::State,
    scene: &Scene,
    lane: noot_doc::Id,
    rect: Rect,
) {
    let painter = ui.painter().with_clip_rect(rect.expand(2.0).intersect(ui.clip_rect()));
    let response = ui.interact(rect, Id::unique(("slot", scene.id, lane)), Sense::click());
    let chosen = app.view.clip == Some((scene.id, lane));
    let doc = app.doc().clone();
    let now = app.lane_now(lane);
    let plays = now.plays.filter(|plays| plays.scene == scene.id);
    // A variation may have followed the pattern of the slot.
    let slot = scene.slots.get(&lane);
    let pattern =
        plays.and_then(|plays| doc.pattern(plays.pattern)).or(slot.and_then(|slot| doc.pattern(slot.pattern)));
    let (Some(slot), Some(pattern)) = (slot, pattern) else {
        let edge = if chosen { theme.sel } else { theme.m[4] };
        painter.rect_stroke(rect, 5.0, Stroke::new(1.0, edge), StrokeKind::Inside);
        if response.hovered() || chosen {
            text(&painter, rect.center(), Align2::CENTER_CENTER, "Empty", SMALL, theme.ink[2]);
        }
        if response.clicked() || response.secondary_clicked() {
            app.run(Action::ChooseSlot(Some((scene.id, lane))));
        }
        return;
    };
    let colour = colour(app, theme, lane);
    let here = app.position();
    let waits = now.waits.filter(|(next, _)| *next == Some(scene.id)).map(|(_, at)| at);
    painter.rect_filled(rect, 5.0, mix(colour, if plays.is_some() { 0.45 } else { 0.2 }, theme.m[0]));
    let edge = match () {
        _ if chosen => Stroke::new(2.0, theme.sel),
        _ if waits.is_some() => Stroke::new(2.0, theme.accent),
        _ if plays.is_some() => Stroke::new(2.0, colour),
        _ => Stroke::new(1.0, mix(colour, 0.6, theme.m[4])),
    };
    painter.rect_stroke(rect, 5.0, edge, StrokeKind::Inside);
    let button = Rect::from_min_size(rect.min + vec2(7.0, 7.0), vec2(24.0, 24.0));
    theme::cap(&painter, button, 5.0, theme);
    if plays.is_some() {
        painter.rect_filled(button.shrink(1.0), 4.0, theme.volume);
    }
    sign(&painter, button.center(), false, if plays.is_some() { Color32::WHITE } else { theme.ink[0] });

    let cues = [Cue::Slot { scene: scene.id, part: lane }, Cue::Scene(scene.id)];
    if app.listening().is_some_and(|cue| cues.contains(&cue)) {
        headphones(&painter, rect.right_top() + vec2(-17.0, 17.0), theme.accent);
    }
    let ink = theme.ink[0];
    let names = painter.with_clip_rect(rect.shrink(4.0).intersect(ui.clip_rect()));
    let at = button.right_center() + vec2(8.0, 0.0);
    text(&names, at - vec2(0.0, 6.0), Align2::LEFT_CENTER, &doc.pattern_name(pattern), STRONG, ink);
    text(&names, at + vec2(0.0, 8.0), Align2::LEFT_CENTER, &bars(&doc, pattern.length()), SMALL, theme.ink[1]);
    let art = Rect::from_min_max(pos2(rect.left() + 8.0, button.bottom() + 4.0), rect.max - vec2(8.0, 20.0));
    draw(&names, app, state, pattern, lane, art, mix(colour, 0.7, theme.ink[0]));

    let foot = rect.bottom() - 11.0;
    if let Some(FollowOn { after, to }) = slot.follow {
        let name = FOLLOWS.iter().find(|(follow, ..)| *follow == to).map_or("", |(.., short)| short);
        text(&names, pos2(rect.left() + 8.0, foot), Align2::LEFT_CENTER, &format!("x{after} then {name}"), SMALL, ink);
    }
    let right = pos2(rect.right() - 8.0, foot);
    if let Some(at) = waits {
        text(
            &names,
            right,
            Align2::RIGHT_CENTER,
            &format!("Starts {}", until(here, at)),
            STRONG.size(10.0),
            theme.accent,
        );
    } else if let Some(plays) = plays {
        let length = pattern.length().max(1);
        let played = (here - plays.since).max(0);
        let words = format!("round {}", played / length + 1);
        text(&names, right, Align2::RIGHT_CENTER, &words, SMALL, ink);
        let share = (played % length) as f32 / length as f32;
        let bar = rect.with_min_y(rect.bottom() - 4.0).shrink2(vec2(3.0, 0.0));
        painter.rect_filled(bar.with_max_x(bar.left() + share * bar.width()), 1.0, colour);
    }
    if response.secondary_clicked() {
        app.run(Action::ChooseSlot(Some((scene.id, lane))));
    }
    if response.double_clicked() {
        return;
    }
    if response.clicked() {
        app.run(Action::ChooseSlot(Some((scene.id, lane))));
        app.run(Action::Launch { scene: scene.id, part: lane });
    }
}

/// What a pattern holds, once through, in the way the lane draws its blocks.
fn draw(
    painter: &egui::Painter,
    app: &App,
    state: &mut timeline::State,
    pattern: &std::sync::Arc<Pattern>,
    lane: noot_doc::Id,
    area: Rect,
    ink: Color32,
) {
    let doc = app.doc();
    let inside = area.shrink2(vec2(0.0, 1.5));
    for line in &pattern.lines {
        painter.add(Shape::line(crate::lines::outline(line, pattern.length(), inside), Stroke::new(1.4, ink)));
    }
    if doc.desk(lane).is_some() {
        for column in &pattern.columns {
            painter.add(Shape::line(steps(column, pattern.rows, inside), Stroke::new(1.2, ink)));
        }
    }
    let own = doc.lanes.iter().find(|of| of.module == lane).and_then(|lane| lane.display);
    let wanted = own.unwrap_or(doc.block_display);
    // The name is there already.
    let wanted = if wanted == BlockDisplay::Name { BlockDisplay::Rhythm } else { wanted };
    let picture = picture_of(state, pattern);
    let row = area.width() * row_ticks(pattern) as f32 / pattern.length().max(1) as f32;
    let display = display_that_fits(wanted, [area.width(), area.height()], row, picture.sounds.len());
    draw_picture(painter, display, &picture, pattern.rows, area, ink);
}

fn show_panel(ui: &mut Ui, app: &mut App, theme: &Theme, editing: &mut Option<(Id, String)>) {
    let doc = app.doc().clone();
    let heading = |ui: &mut Ui, words: &str| {
        ui.add_space(8.0);
        ui.label(egui::RichText::new(words).size(9.5).color(theme.ink[2]));
    };
    let say = |ui: &mut Ui, words: &str| ui.label(egui::RichText::new(words).color(theme.ink[2]));
    let chosen = app.view.clip.and_then(|(scene, lane)| Some((doc.launcher.scene(scene)?, lane)));
    let Some((scene, lane)) = chosen else {
        heading(ui, "LAUNCHER");
        say(
            ui,
            "A slot holds a pattern of its lane. Click a slot to start it, and the button of a scene to start its whole row.",
        );
        ui.add_space(6.0);
        say(ui, "A right-click chooses a slot without starting it. What is chosen is set here.");
        ui.add_space(6.0);
        say(ui, "With record on, what you start and stop is written into the timeline when you stop.");
        return;
    };

    // A row of buttons that share the width.
    let buttons = |ui: &mut Ui, app: &mut App, labels: &[(&str, Action)]| {
        let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
        let wide = row.width() / labels.len() as f32;
        for (n, (label, action)) in labels.iter().enumerate() {
            let rect = Rect::from_min_size(row.min + vec2(n as f32 * wide, 0.0), vec2(wide - 4.0, 26.0));
            if theme::button(ui, Id::unique(("launcher panel", *label)), rect, label, false, theme).clicked() {
                app.run(action.clone());
            }
        }
    };

    heading(ui, "SCENE");
    let (field, _) = ui.allocate_exact_size(vec2(ui.available_width() - 4.0, 26.0), Sense::hover());
    if let Some(name) = theme::text_field(ui, Id::unique(("scene name", scene.id)), field, &scene.name, editing) {
        app.run(Action::RenameScene { scene: scene.id, name });
    }
    let moves = |by| Action::MoveScene { scene: scene.id, by };
    buttons(ui, app, &[("Up", moves(-1)), ("Down", moves(1)), ("Delete", Action::DeleteScene(scene.id))]);

    heading(ui, &format!("SLOT OF {}", app.name_of(lane).to_uppercase()));
    let slot = scene.slots.get(&lane).copied();
    let fill = |pattern| Action::FillSlot { scene: scene.id, part: lane, pattern };
    if menu_row(ui, theme, "Empty", "", slot.is_none()) && slot.is_some() {
        app.run(fill(None));
    }
    // Each pattern of the lane with its variations under it.
    for original in doc.patterns.iter().filter(|p| p.module == lane && p.base.is_none()) {
        let mut variations: Vec<_> = doc.variations(original.id).collect();
        variations.sort_by_key(|variation| variation.number);
        for pattern in std::iter::once(original).chain(variations) {
            let indent = if pattern.base.is_some() { "   " } else { "" };
            let is = slot.is_some_and(|slot| slot.pattern == pattern.id);
            let name = format!("{indent}{}", doc.pattern_name(pattern));
            if menu_row(ui, theme, &name, &bars(&doc, pattern.length()), is) && !is {
                app.run(fill(Some(pattern.id)));
            }
        }
    }
    let Some(slot) = slot else { return };
    ui.add_space(4.0);
    let launch = Action::Launch { scene: scene.id, part: lane };
    buttons(ui, app, &[("Start", launch), ("Open pattern", Action::EditPattern(slot.pattern))]);
    ui.add_space(4.0);
    if app.has_headphones() {
        // What the player hears on the headphones and the audience does not.
        let (one, row) = (Cue::Slot { scene: scene.id, part: lane }, Cue::Scene(scene.id));
        let words = |cue, start| if app.listening() == Some(cue) { "Stop listening" } else { start };
        let words = [words(one, "Listen"), words(row, "Listen to scene")];
        buttons(ui, app, &[(words[0], Action::Listen(Some(one))), (words[1], Action::Listen(Some(row)))]);
        ui.add_space(4.0);
    }
    let new = NewController::Launch { scene: scene.id, part: Some(lane) };
    buttons(ui, app, &[("Put a button on the controller view", Action::AddController { new, pos: None })]);

    heading(ui, "AFTERWARDS");
    let set = |follow| Action::SetFollowOn { scene: scene.id, part: lane, follow };
    if menu_row(ui, theme, "Goes on until it is stopped", "", slot.follow.is_none()) {
        app.run(set(None));
    }
    let after = slot.follow.map_or(4, |follow| follow.after);
    for (to, name, _) in FOLLOWS {
        let is = slot.follow.is_some_and(|follow| follow.to == to);
        if menu_row(ui, theme, name, "", is) {
            app.run(set(Some(FollowOn { after, to })));
        }
    }
    if let Some(follow) = slot.follow {
        ui.add_space(4.0);
        let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
        let right = text(ui.painter(), row.left_center(), Align2::LEFT_CENTER, "After", BODY, theme.ink[1]).right();
        let at = pos2(right + 8.0, row.top() + 1.0);
        let step = theme::stepper(ui, Id::unique("follow after"), at, &after.to_string(), theme);
        let times = pos2(at.x + theme::STEPPER + 8.0, row.center().y);
        text(ui.painter(), times, Align2::LEFT_CENTER, "times round", BODY, theme.ink[1]);
        if step != 0 {
            app.run(set(Some(FollowOn { after: after.saturating_add_signed(step), ..follow })));
        }
    }
}
