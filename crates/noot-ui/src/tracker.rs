//! The pattern editor: the list of patterns, the tracker grid, and the pattern's shape.

use crate::theme::{self, BODY, CAPS, CELL, MONO, SMALL, STRONG, Theme, menu_heading, menu_row, mix, text};
use egui::{Align2, Color32, Id, Popup, Pos2, Rect, Sense, Stroke, Ui, UiBuilder, pos2, vec2};
use noot_app::{Action, App, Cursor, GROUP_OUT, OUT, note_name, play_row};
use noot_doc::{Cell, FollowMode, Note, Pattern};
use noot_music::Key;

pub(crate) const ROW: f32 = 24.0;
const NUMBERS: f32 = 40.0;
pub(crate) const GROUPS: f32 = 26.0;
pub(crate) const HEADS: f32 = 22.0;
/// How wide one character of a cell is, and the space between columns and between tracks.
const CHAR: f32 = 8.43;
const BETWEEN: f32 = 13.0;
const TRACK_GAP: f32 = 19.0;
/// How wide the button after the last track is, which adds one.
const ADD_TRACK: f32 = 68.0;
/// How many characters the column is that shows what a module that sings is singing.
const SUNG: usize = 5;
/// The width of the list of patterns on the left, and of the panel on the right.
pub const LIST: f32 = 220.0;
pub const SHAPE: f32 = 260.0;

/// The columns of a track: how many characters each is, and its heading. The five after
/// the first effect column are in view only when `App::columns` says so, and the last three,
/// which are more effect columns, when `App::effect_columns` does.
const COLUMNS: [(usize, &str); 11] = [
    (3, "NOTE"),
    (2, "VOL"),
    (3, "FX"),
    (2, "PAN"),
    (2, "DLY"),
    (3, "TUNE"),
    (2, "CHN"),
    (3, "COND"),
    (3, "FX2"),
    (3, "FX3"),
    (3, "FX4"),
];
/// The columns from left to right: the effect columns stand together.
const ORDER: [usize; 11] = [0, 1, 2, 8, 9, 10, 3, 4, 5, 6, 7];
/// The column each place of the cursor is in, and which character of it. The first character
/// of the fine tune is its sign, and the middle one of a condition its colon: neither is a
/// place for the cursor.
#[rustfmt::skip]
const PARTS: [(usize, usize); noot_app::PARTS] = [
    (0, 0), (1, 0), (1, 1), (2, 0), (2, 1), (2, 2), (3, 0), (3, 1), (4, 0), (4, 1), (5, 1), (5, 2),
    (6, 0), (6, 1), (7, 0), (7, 2),
    (8, 0), (8, 1), (8, 2), (9, 0), (9, 1), (9, 2), (10, 0), (10, 1), (10, 2),
];

fn column_width(column: usize) -> f32 {
    COLUMNS[column].0 as f32 * CHAR + BETWEEN
}

/// How wide the letter of a letter column is in its heading, with the space round it.
const LETTER_BADGE: f32 = 26.0;

/// A small word beside the letter of a column: why its cells do nothing now.
fn tag(painter: &egui::Painter, theme: &Theme, at: Pos2, word: &str) -> Rect {
    let wide = theme::width(painter, word, CAPS.size(8.0));
    let rect = Rect::from_min_size(pos2(at.x, at.y - 7.0), vec2(wide + 8.0, 14.0));
    painter.rect_filled(rect, 3.0, theme.m[3]);
    text(painter, rect.center(), Align2::CENTER_CENTER, word, CAPS.size(8.0), theme.ink[1]);
    rect
}

/// The half mark beside the letter of a column: an automation track of the song has some
/// of the settings of the letter, and the letter moves the others.
fn half_mark(painter: &egui::Painter, theme: &Theme, centre: Pos2) {
    painter.circle_stroke(centre, 4.5, Stroke::new(1.2, theme.ink[1]));
    let turn = |step: usize| (step as f32 / 8.0 - 0.5) * std::f32::consts::PI;
    let half = (0..=8).map(|step| centre + vec2(turn(step).cos(), turn(step).sin()) * 4.5).collect();
    painter.add(egui::Shape::convex_polygon(half, theme.ink[1], Stroke::NONE));
}

/// How wide the Sung column of each track of a pattern is: nothing for a module that does
/// not sing.
fn sung_width(app: &App, pattern: &Pattern) -> f32 {
    if app.singer(pattern.module).is_some() { SUNG as f32 * CHAR + BETWEEN } else { 0.0 }
}

/// Which of `COLUMNS` are in view.
fn in_view(app: &App) -> [bool; 11] {
    let (extra, effects) = (app.columns(), app.effect_columns());
    [true, true, true, extra[0], extra[1], extra[2], extra[3], extra[4], effects > 1, effects > 2, effects > 3]
}

/// What a cell shows in each of its columns. An empty column is an empty string.
pub fn cell_text(cell: &Cell) -> [String; 11] {
    let note = match cell.note {
        Note::None => String::new(),
        Note::On(step) => note_name(step),
        Note::Off => "OFF".into(),
        Note::Cut => "CUT".into(),
    };
    let volume = cell.volume.map_or(String::new(), |v| format!("{v:02X}"));
    let effect =
        |column: usize| cell.effect_at(column).map_or(String::new(), |e| format!("{}{:02X}", e.command, e.value));
    let pan = cell.pan.map_or(String::new(), |v| format!("{v:02X}"));
    let delay = cell.delay.map_or(String::new(), |v| format!("{v:02X}"));
    let tune = cell.tune.map_or(String::new(), |cents| format!("{cents:+03}"));
    let chance = cell.chance.map_or(String::new(), |chance| format!("{chance:02}"));
    let condition = cell.condition.map_or(String::new(), |condition| condition.name());
    [note, volume, effect(0), pan, delay, tune, chance, condition, effect(1), effect(2), effect(3)]
}

pub fn tools(ui: &Ui, app: &mut App, theme: &Theme, tools: Rect) {
    let painter = ui.painter();
    let mut x = crate::heading(ui, theme, tools, "Pattern editor") + 16.0;
    let centre = tools.center().y;
    // What the last frame had no room for is left out, so that the buttons are all there: at
    // 1 the name of the pattern, and at 2 the names of what the buttons are for are short too.
    let tight: u8 = ui.data(|d| d.get_temp(Id::unique(TIGHT))).unwrap_or(0);
    let mut left_out = [0.0; 2];
    if let Some(pattern) = app.pattern() {
        let named = format!("{} - {}", app.owner_name(pattern), app.pattern_name(pattern));
        let wide = theme::width(painter, &named, BODY).min(NAMED) + 20.0;
        if tight == 0 {
            let at = pos2(x, centre);
            theme::text_within(painter, at, Align2::LEFT_CENTER, &named, BODY, theme.ink[1], NAMED, 1);
            x += wide;
        }
        left_out[0] = wide;
    }
    if app.draws_lines() {
        let how = "Drag a corner to move it, or drag where there is none to make one. \
                   Right-click takes a corner out. Shift goes between the rows.";
        text(painter, pos2(x, centre), Align2::LEFT_CENTER, how, BODY, theme.ink[2]);
        return;
    }
    if app.pattern().is_some() {
        let new = Rect::from_min_size(pos2(x, centre - 12.0), vec2(90.0, 24.0));
        let button = theme::button(ui, Id::unique("new variation"), new, "+ Variation", false, theme);
        if crate::tip(app, button, &Action::AddVariationHere).clicked() {
            app.run(Action::AddVariationHere);
        }
        x = new.right() + 8.0;
    }
    if app.original().is_some() {
        let ghosts = Rect::from_min_size(pos2(x, centre - 12.0), vec2(98.0, 24.0));
        let button = theme::button(ui, Id::unique("ghost notes"), ghosts, "Ghost notes", !app.view.hide_ghosts, theme);
        if crate::tip(app, button, &Action::ToggleGhosts).clicked() {
            app.run(Action::ToggleGhosts);
        }
        x = ghosts.right() + 8.0;
    }
    x += 10.0;
    let follow = Rect::from_min_size(pos2(x, centre - 12.0), vec2(64.0, 24.0));
    let button = theme::button(ui, Id::unique("follow"), follow, "Follow", app.view.follow, theme);
    if crate::tip(app, button, &Action::ToggleFollow).clicked() {
        app.run(Action::ToggleFollow);
    }
    // The gaps between the kinds of button are smaller where there is the least room.
    let gap = if tight < 2 { 18.0 } else { 8.0 };
    left_out[1] += 4.0 * 10.0;
    x = follow.right() + gap;
    let views = ["As written", "As heard"];
    if let Some(view) = theme::segmented(ui, pos2(x, centre - 13.0), &views, app.view.as_heard as usize, theme) {
        app.run(Action::ShowAsHeard(view == 1));
    }
    x += theme::segmented_width(painter, &views) + 8.0;
    if let Some(pattern) = app.pattern().cloned().filter(|_| app.view.as_heard) {
        // Which time round of the pattern, of all the times the song plays it.
        let (from, length) = (app.heard_from(), pattern.length());
        let label = match from {
            Some(from) => {
                format!("at bar {}: {}", crate::timeline::place(app.doc(), from), app.chords_under(from, length))
            }
            None => "the song does not play it".into(),
        };
        let rect = Rect::from_min_size(pos2(x, centre - 12.0), vec2(theme::width(painter, &label, BODY) + 22.0, 24.0));
        let button = theme::button(ui, Id::unique("heard under"), rect, &label, false, theme);
        let mut chosen = None;
        Popup::menu(&button).show(|ui| {
            ui.set_min_width(260.0);
            menu_heading(ui, theme, "HEAR IT UNDER");
            egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                for pass in app.passes(&pattern) {
                    let name = format!("bar {}", crate::timeline::place(app.doc(), pass));
                    if menu_row(ui, theme, &name, &app.chords_under(pass, length), Some(pass) == from) {
                        chosen = Some(Action::HearUnder(pass));
                    }
                }
            });
        });
        if let Some(action) = chosen {
            app.run(action);
        }
        x = rect.right() + 8.0;
    }
    x += 10.0;
    let helper = Rect::from_min_size(pos2(x, centre - 12.0), vec2(104.0, 24.0));
    let button = theme::button(ui, Id::unique("chord helper"), helper, "Chord helper", app.view.chord_helper, theme);
    if crate::tip(app, button, &Action::ToggleChordHelper).clicked() {
        app.run(Action::ToggleChordHelper);
    }
    x = helper.right() + gap;
    let steppers = [
        ("Edit step", "Step", app.view.edit_step.to_string(), Action::ChangeEditStep(-1), Action::ChangeEditStep(1)),
        ("Octave", "Oct", app.view.octave.to_string(), Action::ChangeOctave(-1), Action::ChangeOctave(1)),
    ];
    let label_width = |label: &str| theme::width(painter, label, BODY);
    for (label, short, value, less, more) in steppers {
        left_out[1] += label_width(label) - label_width(short);
        let shown = if tight < 2 { label } else { short };
        x = text(painter, pos2(x, centre), Align2::LEFT_CENTER, shown, BODY, theme.ink[1]).right() + 8.0;
        match theme::stepper(ui, Id::unique(label), pos2(x, centre - 12.0), &value, theme) {
            -1 => app.run(less),
            1 => app.run(more),
            _ => {}
        }
        x += theme::STEPPER + gap;
    }
    // A column that has something in it is in view whatever its switch says.
    let columns = app.columns();
    left_out[1] += label_width("Columns") + 8.0;
    if tight < 2 {
        x = text(painter, pos2(x, centre), Align2::LEFT_CENTER, "Columns", BODY, theme.ink[1]).right() + 8.0;
    }
    for (column, label) in ["Pan", "Delay", "Tune", "Chance", "Cond"].into_iter().enumerate() {
        let switch = Rect::from_min_size(pos2(x, centre - 12.0), vec2(if column == 3 { 62.0 } else { 50.0 }, 24.0));
        if theme::button(ui, Id::unique(("column", column)), switch, label, columns[column], theme).clicked() {
            app.run(Action::ShowColumn { column, show: !columns[column] });
        }
        x = switch.right() + 4.0;
    }
    // While it is on, the cells with the condition FIL play. The F key holds it.
    let fill = Rect::from_min_size(pos2(x + gap - 4.0, centre - 12.0), vec2(44.0, 24.0));
    let button = theme::button(ui, Id::unique("fill"), fill, "Fill", app.fill(), theme);
    if crate::tip(app, button, &Action::SetFill(true)).clicked() {
        app.run(Action::SetFill(!app.fill()));
    }
    // How much of it there is room for in the next frame.
    let (end, limit) = (fill.right(), tools.right() - 12.0);
    let all = end + if tight >= 1 { left_out[0] } else { 0.0 } + if tight >= 2 { left_out[1] } else { 0.0 };
    let next = [all, all - left_out[0]].iter().take_while(|end| **end > limit).count() as u8;
    if next != tight {
        ui.data_mut(|d| d.insert_temp(Id::unique(TIGHT), next));
        ui.ctx().request_repaint();
    }
    if let Some(pattern) = app.pattern() {
        // The note about the rows is at the right, as long as fits beside the buttons.
        let row = if app.playing() { play_row(pattern, app.position()) } else { app.view.cursor.row };
        let rows = format!("row {row} of {}", pattern.rows);
        let notes = [format!("{rows} - {} rows to the beat", pattern.rows_per_beat), rows];
        let kind = MONO.size(12.0);
        if let Some(note) = notes.iter().find(|note| theme::width(painter, note, kind) <= limit - end - 16.0) {
            text(painter, pos2(limit, centre), Align2::RIGHT_CENTER, note, kind, theme.ink[1]);
        }
    }
}

/// Under this name the tools of the pattern editor keep how much they left out for want of
/// room, and how wide the name of the pattern may be in them.
const TIGHT: &str = "pattern tools tight";
const NAMED: f32 = 240.0;

pub fn show(ui: &mut Ui, app: &mut App, theme: &Theme, editing: &mut Option<(Id, String)>) {
    let body = ui.max_rect();
    // In full-screen editing the grid has the whole editor.
    let sides = !app.view.full_screen;
    let list = body.with_max_x(body.left() + if sides { LIST } else { 0.0 });
    let shape = body.with_min_x(body.right() - if sides { SHAPE } else { 0.0 });
    // The chord helper stands between the grid and the panel of the pattern.
    let helping = sides && app.view.chord_helper && app.pattern().is_some() && !app.draws_lines();
    let helper = shape.left() - if helping { crate::helper::WIDTH } else { 0.0 };
    let grid = Rect::from_min_max(list.right_top(), pos2(helper, body.bottom()));
    for side in [list, shape] {
        ui.painter().rect_filled(side, 0.0, theme.m[1]);
    }
    if sides {
        pattern_list(ui, app, theme, list);
    }
    match app.pattern().cloned() {
        Some(pattern) => {
            // The pattern of a modulator has lines to draw in place of cells to type in.
            let lines = app.draws_lines();
            // The parts of the combined pattern of a group stand side by side, in the order of
            // their modules: the one in the editor with all its columns, the others to be read.
            let parts: Vec<std::sync::Arc<Pattern>> = match lines {
                true => Vec::new(),
                false => app.side_by_side().iter().filter_map(|id| app.doc().pattern(*id).cloned()).collect(),
            };
            let beside: f32 = parts.iter().filter(|part| part.id != pattern.id).map(|part| part_width(part)).sum();
            // The pattern in the editor is as wide as its tracks and columns need, if there is the room.
            let columns = in_view(app);
            let track =
                (0..COLUMNS.len()).filter(|c| columns[*c]).map(column_width).sum::<f32>() + sung_width(app, &pattern);
            let (tracks, params) = (pattern.tracks.len() as f32, pattern.value_columns() as f32);
            let needs = NUMBERS + tracks * (track + TRACK_GAP) + params * 64.0 + ADD_TRACK + 12.0;
            let mut left = grid.left();
            ui.painter().rect_filled(grid, 0.0, theme.well);
            for part in &parts {
                let own = part.id == pattern.id;
                let wide = if own { needs.min(grid.width() - beside).max(OWN_PART) } else { part_width(part) };
                let place =
                    Rect::from_min_max(pos2(left, grid.top()), pos2((left + wide).min(grid.right()), grid.bottom()));
                left += wide;
                if place.width() > 0.0 {
                    ui.scope_builder(UiBuilder::new().max_rect(place), |ui| match own {
                        true => show_grid(ui, app, theme, &pattern),
                        false => side_part(ui, app, theme, &pattern, part),
                    });
                }
            }
            if parts.is_empty() {
                // What a recording of a voice sings is drawn beside the rows, if there is the room.
                let sings = app.voice_of(pattern.module).filter(|_| !lines).cloned();
                let sings = sings.and_then(|module| Some((app.voice(&module)?, module)));
                let room = grid.width() - needs;
                let mut grid = grid;
                if let Some((voice, module)) = sings.filter(|_| room >= crate::voice::NARROWEST) {
                    let beside = grid.with_min_x(grid.left() + needs);
                    grid.max.x = beside.left();
                    let first = first_row(ui, app, &pattern, grid);
                    crate::voice::beside(ui, app, theme, &pattern, &module, &voice, beside, first);
                }
                ui.scope_builder(UiBuilder::new().max_rect(grid), |ui| match lines {
                    true => crate::lines::show(ui, app, theme, &pattern),
                    false => show_grid(ui, app, theme, &pattern),
                });
            }
            if helping {
                let panel = Rect::from_min_max(grid.right_top(), shape.left_bottom());
                crate::helper::show(ui, app, theme, &pattern, panel);
            }
            if sides {
                // The panel scrolls where the window is too low for all of it. It is as tall
                // as it was drawn the last time.
                let id = Id::unique("pattern panel height");
                let tall = ui.data(|data| data.get_temp::<f32>(id)).unwrap_or(shape.height());
                crate::scrolled(ui, shape, "pattern panel", tall, |ui, origin| {
                    let panel = Rect::from_min_size(origin, vec2(shape.width(), tall));
                    let ends = shape_panel(ui, app, theme, editing, &pattern, panel);
                    ui.data_mut(|data| data.insert_temp(id, ends));
                });
            }
        }
        None => {
            ui.painter().rect_filled(grid, 0.0, theme.well);
            let how = "No pattern yet. Each module has a + in the list on the left: it makes one.";
            text(ui.painter(), grid.center(), Align2::CENTER_CENTER, how, BODY.size(13.0), theme.ink[2]);
        }
    }
    if sides {
        ui.painter().vline(list.right() - 0.5, list.y_range(), Stroke::new(1.0, theme.m[4]));
        ui.painter().vline(shape.left() + 0.5, shape.y_range(), Stroke::new(1.0, theme.m[4]));
    }
}

/// The colour of a module, or of the first module in a group. A view has none of its own.
pub(crate) fn colour_of(doc: &noot_doc::Document, theme: &Theme, owner: noot_doc::Id) -> Color32 {
    let first = doc.module(owner).or(doc.members(owner).next());
    first.map_or(theme.accent, |module| theme::colour(module.colour))
}

/// The menu of a pattern in the list: the modules and groups it can be copied or moved to.
fn other_parts(ui: &mut Ui, app: &App, theme: &Theme, pattern: &Pattern) -> Option<Action> {
    let mut chosen = None;
    ui.set_min_width(220.0);
    let name = app.pattern_name(pattern).to_uppercase();
    egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
        for (copy, verb) in [(true, "COPY"), (false, "MOVE")] {
            menu_heading(ui, theme, &format!("{verb} {name} TO"));
            for to in app.part_choices().into_iter().filter(|id| *id != pattern.module) {
                let about = if app.doc().group(to).is_some() { "group" } else { "" };
                // The same names are in the menu twice.
                ui.push_id((copy, to), |ui| {
                    if menu_row(ui, theme, &app.name_of(to), about, false) {
                        let pattern = pattern.id;
                        chosen = Some(match copy {
                            true => Action::CopyPatternTo { pattern, to },
                            false => Action::MovePattern { pattern, to },
                        });
                        ui.close();
                    }
                });
            }
        }
    });
    chosen
}

/// Every group and module that can have patterns, each with its patterns under it, and then
/// the views of the controller editor that have recorded moves.
fn pattern_list(ui: &mut Ui, app: &mut App, theme: &Theme, list: Rect) {
    let doc = app.doc().clone();
    let has_moves =
        |view: &&std::sync::Arc<noot_doc::Desk>| doc.patterns.iter().any(|pattern| pattern.module == view.id);
    // What has the patterns: its id, its name, the pattern it plays, and what + does. A group
    // that has one lane in the song has combined patterns: + makes a new one, with a part for
    // the group and for each module in it that plays patterns of its own.
    let groups = doc.groups.iter().filter(|group| !group.split || doc.has_part(group.id)).map(|group| {
        let add = if group.split { Action::AddPattern(group.id) } else { Action::AddGroupPattern(group.id) };
        (group.id, format!("{} - GROUP", group.name.to_uppercase()), group.pattern, Some(add))
    });
    // A module that plays the part of another has no patterns that play, and is left out.
    // So is a module that has no use for patterns, until it has one.
    let of_modules = doc.modules.iter().filter(|m| m.kind != OUT && m.kind != GROUP_OUT && !app.led(m.id));
    let of_modules = of_modules.filter(|m| app.listed_for_patterns(m));
    let of_modules = of_modules.map(|m| (m.id, m.name.to_uppercase(), m.pattern, Some(Action::AddPattern(m.id))));
    // The patterns of a view are made by recording.
    let of_views = doc.desks.iter().filter(has_moves).map(|view| (view.id, view.name.to_uppercase(), None, None));
    let owners: Vec<_> = groups.chain(of_modules).chain(of_views).collect();
    let height = owners.len() as f32 * 34.0 + doc.patterns.len() as f32 * 26.0 + 16.0;
    let shown = app.view.pattern;
    crate::scrolled(ui, list, "pattern list", height, |ui, origin| {
        let mut y = origin.y + 8.0;
        for (owner, name, plays, new) in owners {
            let head = Rect::from_min_size(pos2(origin.x, y), vec2(LIST - 14.0, 30.0));
            let swatch = Rect::from_min_size(head.left_center() + vec2(12.0, -5.0), vec2(10.0, 10.0));
            ui.painter().rect_filled(swatch, 3.0, colour_of(&doc, theme, owner));
            let add = Rect::from_min_size(pos2(head.right() - 26.0, head.top() + 4.0), vec2(22.0, 22.0));
            // The name ends before the button.
            let (at, left) = (head.left_center() + vec2(30.0, 0.0), Align2::LEFT_CENTER);
            theme::text_within(ui.painter(), at, left, &name, CAPS, theme.ink[1], add.left() - 6.0 - at.x, 1);
            if let Some(new) = new
                && theme::button(ui, Id::unique(("new pattern", owner)), add, "+", false, theme).clicked()
            {
                app.run(new);
            }
            y += 34.0;
            // Each pattern with its variations under it, in the order of their numbers.
            let originals = doc.patterns.iter().filter(|p| p.module == owner && p.base.is_none());
            let listed = originals.flat_map(|original| {
                let mut variations: Vec<_> = doc.variations(original.id).collect();
                variations.sort_by_key(|variation| variation.number);
                std::iter::once(original).chain(variations)
            });
            for pattern in listed {
                let indent = if pattern.base.is_some() { 14.0 } else { 0.0 };
                let row = Rect::from_min_size(pos2(origin.x + 8.0, y), vec2(LIST - 22.0, 24.0));
                let response = ui.interact(row, Id::unique(("pattern", pattern.id)), Sense::click());
                if shown == Some(pattern.id) {
                    ui.painter().rect_filled(row, 5.0, theme.sel2);
                    ui.painter().rect_filled(row.with_max_x(row.left() + 3.0), 1.0, theme.sel);
                } else if response.hovered() {
                    ui.painter().rect_filled(row, 5.0, theme.m[2]);
                }
                let kind = if shown == Some(pattern.id) { STRONG } else { BODY };
                let (at, name) = (row.left_center() + vec2(22.0 + indent, 0.0), doc.pattern_name(pattern));
                let room = row.right() - 6.0 - at.x;
                theme::text_within(ui.painter(), at, Align2::LEFT_CENTER, &name, kind, theme.ink[0], room, 1);
                if plays == Some(pattern.id) {
                    // The one the module or the group plays.
                    let tip = row.left_center() + vec2(16.0 + indent, 0.0);
                    let triangle = vec![tip - vec2(6.0, 4.0), tip, tip - vec2(6.0, -4.0)];
                    ui.painter().add(egui::Shape::convex_polygon(triangle, theme.volume, Stroke::NONE));
                }
                if response.clicked() {
                    app.run(Action::SelectPattern(pattern.id));
                }
                // A right-click takes a pattern with notes to the part of another.
                if doc.desk(owner).is_none() && pattern.lines.is_empty() {
                    let mut chosen = None;
                    response.context_menu(|ui| chosen = other_parts(ui, app, theme, pattern));
                    chosen.into_iter().for_each(|action| app.run(action));
                }
                y += 26.0;
            }
        }
    });
}

/// While a selection is dragged with the mouse, the grid stays still under the pointer: the
/// first row in view is held, and when it last moved because the pointer was at an edge.
#[derive(Clone, Copy)]
struct Held {
    first: u32,
    stepped: f64,
    /// A drag that began on a number changes the number: the place it began on, the number
    /// as it was, and how far down the screen the pointer was.
    turning: Option<(Cursor, u8, f32)>,
    /// How far sideways the grid was scrolled when the drag began.
    scrolled: f32,
}

/// How far the pointer moves for one step of a number that is dragged.
const POINTS_A_STEP: f32 = 2.0;

/// How many rows a second the grid scrolls with the pointer at its top or bottom edge, how
/// many more for each point the pointer is past the edge, and the most.
const EDGE_ROWS: f32 = 4.0;
const EDGE_ROWS_A_POINT: f32 = 0.25;
const EDGE_ROWS_MOST: f32 = 30.0;

fn held(ui: &Ui) -> Option<Held> {
    ui.data(|data| data.get_temp(Id::unique("pattern held")))
}

/// How many rows a second the grid scrolls for a pointer at this height, and which way:
/// below 0 is up. Nothing unless the pointer is in the row at the edge, or past it.
fn edge_scroll(at: f32, top: f32, bottom: f32) -> f32 {
    let speed = |past: f32| (EDGE_ROWS + past.max(0.0) * EDGE_ROWS_A_POINT).min(EDGE_ROWS_MOST);
    if at > bottom - ROW {
        speed(at - bottom)
    } else if at < top + ROW {
        -speed(top - at)
    } else {
        0.0
    }
}

/// The first row of the pattern in the editor that is in view in a grid of this height: the
/// playing row, or else the cursor, is kept in the middle. While a selection is dragged
/// with the mouse it is the row that is held.
fn first_row(ui: &Ui, app: &App, pattern: &Pattern, area: Rect) -> u32 {
    let in_view = ((area.bottom() - area.top() - GROUPS - HEADS) / ROW).ceil() as u32;
    let last = pattern.rows.saturating_sub(in_view.saturating_sub(1));
    if let Some(held) = held(ui) {
        return held.first.min(last);
    }
    let playing = app.playing().then(|| play_row(pattern, app.position()));
    let middle = playing.filter(|_| app.view.follow).unwrap_or(app.view.cursor.row);
    middle.saturating_sub(in_view / 2).min(last)
}

/// How wide the pattern in the editor is at the least, beside the other parts of a combined
/// pattern, and how wide each of those is: its notes and volumes.
const OWN_PART: f32 = 300.0;

fn part_width(part: &Pattern) -> f32 {
    (NUMBERS + part.tracks.len() as f32 * (column_width(0) + column_width(1) + TRACK_GAP)).max(170.0)
}

/// A part of a combined pattern beside the one in the editor: its notes and volumes, to be
/// read. A row is as tall as its time is in the grid of the pattern in the editor, so the
/// beats of the two line up: fewer rows to the beat are taller rows. A click puts the cursor in it.
fn side_part(ui: &mut Ui, app: &mut App, theme: &Theme, shown: &Pattern, part: &Pattern) {
    let area = ui.max_rect();
    let painter = ui.painter_at(area);
    painter.rect_filled(area, 0.0, theme.well);
    let colour = colour_of(app.doc(), theme, part.module);
    let head = area.with_max_y(area.top() + GROUPS);
    painter.rect_filled(head, 0.0, mix(colour, 0.16, theme.m[1]));
    painter.rect_filled(head.with_max_y(head.top() + 3.0), 0.0, colour);
    let name = app.name_of(part.module);
    let named = text(&painter, head.left_center() + vec2(9.0, 1.5), Align2::LEFT_CENTER, &name, STRONG, theme.ink[0]);
    let per_beat = format!("{} rows / beat", part.rows_per_beat);
    text(&painter, named.right_center() + vec2(8.0, 0.0), Align2::LEFT_CENTER, &per_beat, SMALL, theme.ink[2]);

    let track_width = column_width(0) + column_width(1) + TRACK_GAP;
    let track_left = |track: usize| area.left() + NUMBERS + track as f32 * track_width;
    for track in 0..part.tracks.len() {
        let heads = pos2(track_left(track), area.top() + GROUPS + HEADS / 2.0);
        text(&painter, heads + vec2(5.0, 0.0), Align2::LEFT_CENTER, "NOTE", CAPS.size(9.0), theme.ink[2]);
        let volume = heads + vec2(column_width(0) + 5.0, 0.0);
        text(&painter, volume, Align2::LEFT_CENTER, "VOL", CAPS.size(9.0), theme.ink[2]);
    }

    // A beat is as tall here as it is in the grid of the pattern in the editor.
    let top = area.top() + GROUPS + HEADS;
    let (per_beat, beat) = (part.rows_per_beat.max(1), ROW * shown.rows_per_beat.max(1) as f32);
    let tall = beat / per_beat as f32;
    let first = first_row(ui, app, shown, area) as f32 / shown.rows_per_beat.max(1) as f32;
    let row_top = |row: u32| top + (row as f32 / per_beat as f32 - first) * beat;
    let (beats, unit) = part.time_signature;
    let rows_per_bar = (per_beat * beats * 4 / unit.max(1)).max(1);
    let playing = app.playing().then(|| play_row(part, app.position()));
    let rows = painter.with_clip_rect(area.with_min_y(top));
    for row in (0..part.rows).filter(|row| row_top(*row) + tall > top && row_top(*row) < area.bottom()) {
        let line = Rect::from_min_size(pos2(area.left(), row_top(row)), vec2(area.width(), tall));
        if row % rows_per_bar == 0 {
            rows.rect_filled(line, 0.0, mix(theme.m[3], 0.6, theme.well));
        } else if row % per_beat == 0 {
            rows.rect_filled(line, 0.0, theme.well2);
        }
        if playing == Some(row) {
            rows.rect_filled(line, 0.0, theme.accent2);
        }
        // What a row holds is written at its top, where its time is.
        let middle = line.top() + tall.min(ROW) / 2.0;
        let ink = if row % per_beat == 0 { theme.ink[1] } else { theme.ink[3] };
        let number = pos2(area.left() + NUMBERS - 9.0, middle);
        text(&rows, number, Align2::RIGHT_CENTER, &format!("{row:02}"), CELL.size(12.0), ink);
        for (t, track) in part.tracks.iter().enumerate() {
            let [note, volume, ..] = track.cells.get(&row).map(cell_text).unwrap_or_default();
            let at = pos2(track_left(t) + 5.0, middle);
            let (written, ink) =
                if note.is_empty() { ("---", theme.empty_cell) } else { (note.as_str(), theme.ink[0]) };
            text(&rows, at, Align2::LEFT_CENTER, written, CELL, ink);
            let at = at + vec2(column_width(0), 0.0);
            let (written, ink) =
                if volume.is_empty() { ("..", theme.empty_cell) } else { (volume.as_str(), theme.volume) };
            text(&rows, at, Align2::LEFT_CENTER, written, CELL, ink);
        }
    }
    painter.vline(area.right() - 0.5, area.y_range(), Stroke::new(1.0, theme.m[4]));
    painter.vline(area.left() + 0.5, area.y_range(), Stroke::new(1.0, theme.m[4]));

    let response = ui.interact(area, Id::unique(("part", part.id)), Sense::click());
    if response.clicked()
        && let Some(at) = response.interact_pointer_pos()
    {
        let row = (((at.y - top) / beat + first) * per_beat as f32).floor().clamp(0.0, (part.rows - 1) as f32) as u32;
        let track = (((at.x - area.left() - NUMBERS) / track_width).max(0.0) as usize).min(part.tracks.len() - 1);
        app.run(Action::ShowPart(part.id));
        app.run(Action::SetCursor { cursor: Cursor { row, track, part: 0 }, select: false });
    }
}

/// Draws the pattern in the space that is left. The playing row, or else the cursor, is kept
/// in the middle. Only the rows and tracks in view are drawn.
fn show_grid(ui: &mut Ui, app: &mut App, theme: &Theme, pattern: &Pattern) {
    let area = ui.max_rect();
    ui.set_clip_rect(area);
    let painter = ui.painter_at(area);
    let cursor = app.view.cursor;
    let playing = app.playing().then(|| play_row(pattern, app.position()));
    let colour = colour_of(app.doc(), theme, pattern.module);
    let (rows_per_beat, (beats, unit)) = (pattern.rows_per_beat.max(1), pattern.time_signature);
    let rows_per_bar = (rows_per_beat * beats * 4 / unit.max(1)).max(1);
    let shown = in_view(app);
    let columns = || ORDER.into_iter().map(|c| (c, COLUMNS[c])).filter(|(c, _)| shown[*c]);
    // A module that sings has a column after the notes that shows, dimmed, the syllable
    // that starts in each row. It is worked out, not typed, and the cursor does not stop there.
    let sung_wide = sung_width(app, pattern);
    let sung: Vec<_> = (0..pattern.tracks.len()).filter(|_| sung_wide > 0.0).map(|t| app.sung_in(pattern, t)).collect();
    let singer = app.singer(pattern.module).cloned();
    let track_width = columns().map(|(c, _)| column_width(c)).sum::<f32>() + sung_wide + TRACK_GAP;
    // The columns of values come after the tracks, the letter columns first: for each, its
    // heading, and where it starts and ends, counted from the end of the last track. Each is
    // as wide as its heading needs.
    let note_tracks = pattern.tracks.len();
    let letters: Vec<(char, noot_app::LetterColumn)> =
        pattern.letters.keys().map(|letter| (*letter, app.letter_column(pattern, *letter))).collect();
    let mut params: Vec<(String, f32, f32)> = Vec::new();
    let heads = letters.iter().map(|(letter, state)| {
        // The mark beside the letter says why the column is grey.
        let mark = match &state.grey {
            Some(noot_app::Grey::Song) => 44.0,
            Some(noot_app::Grey::Owner(owner)) => {
                theme::width(ui.painter(), &app.name_of(*owner).to_uppercase(), CAPS.size(8.0)).min(60.0) + 12.0
            }
            _ if state.half => 14.0,
            _ => 0.0,
        };
        (app.letter_head(*letter).to_uppercase(), LETTER_BADGE + mark)
    });
    let heads: Vec<(String, f32)> =
        heads.chain(pattern.columns.iter().map(|column| (app.column_head(column).to_uppercase(), 0.0))).collect();
    for (head, least) in heads {
        let left = params.last().map_or(0.0, |before| before.2);
        let wide = theme::width(ui.painter(), &head, CAPS.size(9.0)).max(2.0 * CHAR).max(least) + BETWEEN;
        params.push((head, left, left + wide));
    }

    painter.rect_filled(area, 0.0, theme.well);
    let top = area.top() + GROUPS + HEADS;
    let in_view = ((area.bottom() - top) / ROW).ceil() as u32;
    let first = first_row(ui, app, pattern, area);
    let rows = first..pattern.rows.min(first + in_view);
    // Sideways, far enough to keep the cursor's track in view.
    let across = area.width() - NUMBERS;
    let tracks_end = note_tracks as f32 * track_width;
    let cursor_ends = match cursor.track.checked_sub(note_tracks) {
        // A pattern of the moves of controllers that have all gone has no column at all.
        Some(column) => tracks_end + params.get(column).map_or(0.0, |param| param.2 + TRACK_GAP),
        None => (cursor.track + 1) as f32 * track_width,
    };
    let all_end = tracks_end + params.last().map_or(0.0, |last| last.2 + TRACK_GAP);
    // With the cursor at the right end, the button after it is in view too.
    let cursor_ends = if cursor_ends >= all_end { all_end + ADD_TRACK + 6.0 } else { cursor_ends };
    // While a selection is dragged the grid stays where it is: it would move under the pointer
    // with the cursor, and the selection with it.
    let scrolled = held(ui).map_or((cursor_ends - across).max(0.0), |held| held.scrolled);
    let track_left = |track: usize| area.left() + NUMBERS + track as f32 * track_width - scrolled;
    let params_left = area.left() + NUMBERS + tracks_end - scrolled;
    let row_top = |row: u32| top + (row - first) as f32 * ROW;
    let selection = app.selection();
    // Where the list of effects goes: under the cell the cursor is in.
    let mut effects_at = None;
    // As heard: the pass of the pattern in the song whose notes are shown.
    let heard_from = app.heard_from().filter(|_| app.view.as_heard);

    for row in rows.clone() {
        let line = Rect::from_min_size(pos2(area.left(), row_top(row)), vec2(area.width(), ROW));
        let on_beat = row % rows_per_beat == 0;
        if row % rows_per_bar == 0 {
            painter.rect_filled(line, 0.0, mix(theme.m[3], 0.6, theme.well));
        } else if on_beat {
            painter.rect_filled(line, 0.0, theme.well2);
        }
        if row == cursor.row {
            painter.rect_filled(line, 0.0, theme.sel2);
        }
        if playing == Some(row) {
            painter.rect_filled(line, 0.0, theme.accent2);
            painter.hline(line.x_range(), line.top() + 0.5, Stroke::new(1.0, theme.accent));
            painter.hline(line.x_range(), line.bottom() - 0.5, Stroke::new(1.0, theme.accent));
        }
        let number = pos2(area.left() + NUMBERS - 9.0, line.center().y);
        let ink = if on_beat { theme.ink[1] } else { theme.ink[3] };
        text(&painter, number, Align2::RIGHT_CENTER, &format!("{row:02}"), CELL.size(12.0), ink);
    }

    let cells = painter.with_clip_rect(area.with_min_x(area.left() + NUMBERS));
    // In a variation, what is not its own is a ghost of the original.
    let original = app.original().cloned();
    let known: Vec<char> = app.effects().iter().map(|(letter, ..)| *letter).collect();
    for (t, track) in pattern.tracks.iter().enumerate() {
        let left = track_left(t);
        if left > area.right() || left + track_width < area.left() {
            continue;
        }
        if let Some(block) = selection.as_ref().filter(|block| block.tracks.contains(&t)) {
            let from = row_top((*block.rows.start()).max(first));
            let to = row_top((*block.rows.end()).min(rows.end.saturating_sub(1)).max(first)) + ROW;
            let chosen = Rect::from_min_max(pos2(left, from), pos2(left + track_width - TRACK_GAP + 6.0, to));
            cells.rect_filled(chosen, 3.0, mix(theme.sel, 0.25, theme.well));
        }
        for row in rows.clone() {
            let cell = track.cells.get(&row);
            let mut shown = cell.map(cell_text).unwrap_or_default();
            // The note the engine plays, in another ink where it is not the note as written.
            let heard = cell.zip(heard_from).and_then(|(cell, from)| app.heard_step(pattern, from, row, cell));
            let changed = heard.is_some_and(|step| cell.map(|cell| cell.note) != Some(Note::On(step)));
            if let Some(step) = heard {
                shown[0] = note_name(step);
            }
            let over = cell.map_or(0, |cell| cell.over);
            // The effect columns are overwritten together.
            let part_of = |c: usize| if c > 7 { noot_doc::over::EFFECT } else { 1 << c };
            let ghost = |c: usize| original.is_some() && over & part_of(c) == 0;
            // A note of the original that the variation leaves out is shown struck through.
            let left_out = over & noot_doc::over::NOTE != 0 && cell.is_some_and(|cell| cell.note == Note::None);
            if left_out {
                let there = original.as_ref().and_then(|original| original.tracks.get(t)?.cells.get(&row));
                shown[0] = there.map(cell_text).map_or(String::new(), |[note, ..]| note);
            }
            if app.view.hide_ghosts {
                (0..shown.len()).filter(|c| ghost(*c)).for_each(|c| shown[c].clear());
            }
            let mut x = left;
            for (c, (width, _)) in columns() {
                let centre = pos2(x + column_width(c) / 2.0, row_top(row) + ROW / 2.0);
                let at_cursor = (cursor.row, cursor.track) == (row, t) && PARTS[cursor.part].0 == c;
                if at_cursor {
                    effects_at = Some(pos2(x, row_top(row) + ROW));
                    // The note is one place for the cursor. In the other columns it sits on one character.
                    let (wide, along) = match c {
                        0 => (column_width(c) - 5.0, 0.0),
                        _ => (CHAR + 3.0, (PARTS[cursor.part].1 as f32 - (width - 1) as f32 / 2.0) * CHAR),
                    };
                    let on = Rect::from_center_size(centre + vec2(along, 0.0), vec2(wide, ROW - 2.0));
                    cells.rect_filled(on.expand(2.0), 6.0, theme.sel2);
                    cells.rect_filled(on, 4.0, theme.sel);
                }
                let ink = match (shown[c].as_str(), c) {
                    ("", _) => theme.empty_cell,
                    ("OFF" | "CUT", _) => theme.rec,
                    (_, 0) if changed => theme.accent,
                    (_, 0) => theme.ink[0],
                    (_, 1) => theme.volume,
                    (_, 2 | 8..) => theme.effect,
                    (_, 3) => theme.audio,
                    (_, 4) => theme.ink[1],
                    (_, 5) => theme.accent,
                    (_, 6) => theme.control,
                    _ => theme.sel,
                };
                let ink = match (c, shown[c].is_empty()) {
                    (0, false) if left_out => theme.rec,
                    (_, false) if ghost(c) => mix(ink, 0.42, theme.well),
                    _ => ink,
                };
                let empty = ["---", "..", "---", "..", "..", "...", "..", "...", "---", "---", "---"][c];
                let written = if shown[c].is_empty() { empty } else { &shown[c] };
                if at_cursor && c > 0 {
                    // Character by character, so the one under the cursor can be white.
                    for (i, letter) in written.chars().enumerate() {
                        let at = centre + vec2((i as f32 - (width - 1) as f32 / 2.0) * CHAR, 0.0);
                        let ink = if i == PARTS[cursor.part].1 { Color32::WHITE } else { ink };
                        text(&cells, at, Align2::CENTER_CENTER, &letter.to_string(), CELL, ink);
                    }
                } else {
                    let ink = if at_cursor { Color32::WHITE } else { ink };
                    text(&cells, centre, Align2::CENTER_CENTER, written, CELL, ink);
                }
                if c == 0 && left_out && !shown[0].is_empty() {
                    let through = centre.x - 1.7 * CHAR..=centre.x + 1.7 * CHAR;
                    cells.hline(through, centre.y, Stroke::new(1.5, theme.rec));
                }
                // An effect that means nothing to the module that plays the pattern does nothing.
                if matches!(c, 2 | 8..) && shown[c].chars().next().is_some_and(|letter| !known.contains(&letter)) {
                    let through = centre.x - 1.7 * CHAR..=centre.x + 1.7 * CHAR;
                    cells.hline(through, centre.y, Stroke::new(1.5, theme.effect));
                }
                // A line under a pinned note: the chords never change it.
                if c == 0 && cell.is_some_and(|cell| cell.pin) {
                    let under = centre.x - 1.5 * CHAR..=centre.x + 1.5 * CHAR;
                    cells.hline(under, centre.y + ROW / 2.0 - 3.0, Stroke::new(1.5, theme.ink[1]));
                }
                x += column_width(c);
                if c == 0 && sung_wide > 0.0 {
                    if let Some(letters) = sung[t].get(&row) {
                        let letters: String = letters.chars().take(SUNG).collect();
                        let centre = pos2(x + sung_wide / 2.0, row_top(row) + ROW / 2.0);
                        text(&cells, centre, Align2::CENTER_CENTER, &letters, CELL.size(12.0), theme.ink[2]);
                    }
                    x += sung_wide;
                }
            }
        }
    }

    for (c, place) in params.iter().enumerate() {
        let Some(column) = pattern.value_cells(c) else { continue };
        // The cells of a letter column that do nothing now are grey.
        let grey = letters.get(c).is_some_and(|(_, state)| state.grey.is_some());
        let (left, right) = (params_left + place.1, params_left + place.2);
        if let Some(block) = selection.as_ref().filter(|block| block.tracks.contains(&(note_tracks + c))) {
            let from = row_top((*block.rows.start()).max(first));
            let to = row_top((*block.rows.end()).min(rows.end.saturating_sub(1)).max(first)) + ROW;
            let chosen = Rect::from_min_max(pos2(left, from), pos2(right - BETWEEN + 6.0, to));
            cells.rect_filled(chosen, 3.0, mix(theme.sel, 0.25, theme.well));
        }
        for row in rows.clone() {
            let centre = pos2((left + right) / 2.0, row_top(row) + ROW / 2.0);
            let digit = ((cursor.row, cursor.track) == (row, note_tracks + c)).then(|| cursor.part - 1);
            if let Some(digit) = digit {
                let on = Rect::from_center_size(
                    centre + vec2((digit as f32 - 0.5) * CHAR, 0.0),
                    vec2(CHAR + 3.0, ROW - 2.0),
                );
                cells.rect_filled(on.expand(2.0), 6.0, theme.sel2);
                cells.rect_filled(on, 4.0, theme.sel);
            }
            let knob = column.get(&row);
            let written = knob.map_or("..".into(), |knob| format!("{knob:02X}"));
            let ink = match (knob.is_some(), grey) {
                (true, false) => theme.control,
                (true, true) => mix(theme.control, 0.4, theme.empty_cell),
                (false, _) => theme.empty_cell,
            };
            if digit.is_none() {
                text(&cells, centre, Align2::CENTER_CENTER, &written, CELL, ink);
                continue;
            }
            // Digit by digit, so the one under the cursor can be white.
            for (i, letter) in written.chars().enumerate() {
                let at = centre + vec2((i as f32 - 0.5) * CHAR, 0.0);
                let ink = if digit == Some(i) { Color32::WHITE } else { ink };
                text(&cells, at, Align2::CENTER_CENTER, &letter.to_string(), CELL, ink);
            }
        }
    }

    let heads = painter.with_clip_rect(area.with_min_x(area.left() + NUMBERS).with_max_y(top));
    painter.rect_filled(area.with_max_y(top), 0.0, theme.m[1]);
    // Over a letter column, its letter, and why it is grey if it is. Under that, its name.
    for (c, (letter, state)) in letters.iter().enumerate() {
        let (left, right) = (params_left + params[c].1, params_left + params[c].2);
        let group = Rect::from_min_max(pos2(left, area.top()), pos2(right, area.top() + GROUPS));
        heads.rect_filled(group, 0.0, mix(theme.control, 0.10, theme.m[1]));
        let badge = Rect::from_min_size(pos2(left + 4.0, group.center().y - 8.0), vec2(18.0, 17.0));
        theme::letter_badge(&heads, theme, badge, *letter, state.grey.is_some());
        let beside = badge.right_center() + vec2(5.0, 0.5);
        match &state.grey {
            Some(noot_app::Grey::Song) => drop(tag(&heads, theme, beside, "SONG")),
            Some(noot_app::Grey::Owner(owner)) => {
                let room = heads.with_clip_rect(group.with_max_x(right - 4.0).intersect(area));
                tag(&room, theme, beside, &app.name_of(*owner).to_uppercase());
            }
            // The letter moves nothing: it is struck through.
            Some(noot_app::Grey::Nothing) => {
                heads.hline(badge.x_range().shrink(2.0), badge.center().y, Stroke::new(1.5, theme.rec));
            }
            None if state.half => half_mark(&heads, theme, beside + vec2(5.0, 0.0)),
            None => {}
        }
        let centre = pos2((left + right) / 2.0, area.top() + GROUPS + HEADS / 2.0);
        let ink = if state.grey.is_some() { theme.ink[2] } else { theme.control };
        text(&heads, centre, Align2::CENTER_CENTER, &params[c].0, CAPS.size(9.0), ink);
    }
    // Over the parameter columns, the name of the module they set: once for columns side by side.
    for (c, column) in pattern.columns.iter().enumerate() {
        let at = letters.len() + c;
        let (left, right) = (params_left + params[at].1, params_left + params[at].2);
        // A column of recorded moves is for a controller, and its view is named over it.
        let module = app.doc().module(column.module);
        let view = app.doc().controller(column.module).map(|(view, _)| view);
        let colour =
            module.map_or(if view.is_some() { theme.accent } else { theme.ink[2] }, |m| theme::colour(m.colour));
        let same_owner = |other: &noot_doc::ParamColumn| match view {
            Some(view) => view.controllers.iter().any(|controller| controller.id == other.module),
            None => other.module == column.module,
        };
        let group = Rect::from_min_max(pos2(left, area.top()), pos2(right, area.top() + GROUPS));
        heads.rect_filled(group, 0.0, mix(colour, 0.14, theme.m[1]));
        heads.rect_filled(group.with_max_y(group.top() + 3.0), 0.0, colour);
        if c == 0 || !same_owner(&pattern.columns[c - 1]) {
            let same = pattern.columns[c..].iter().take_while(|other| same_owner(other)).count();
            // The name ends with the last of the columns of its module.
            let end = params_left + params[at + same - 1].2;
            let named = heads.with_clip_rect(group.with_max_x(end).intersect(area));
            let name = module.map(|m| m.name.as_str()).or(view.map(|view| view.name.as_str())).unwrap_or("");
            let (at, left, room) =
                (group.left_center() + vec2(7.0, 1.0), Align2::LEFT_CENTER, end - group.left() - 10.0);
            theme::text_within(&named, at, left, name, STRONG, theme.ink[0], room, 1);
        }
        let centre = pos2((left + right) / 2.0, area.top() + GROUPS + HEADS / 2.0);
        text(&heads, centre, Align2::CENTER_CENTER, &params[at].0, CAPS.size(9.0), theme.control);
    }
    if let Some(last) = params.last() {
        cells.vline(params_left + last.2 + TRACK_GAP / 2.0, area.y_range(), Stroke::new(1.0, theme.line2));
    }
    for t in 0..pattern.tracks.len() {
        let left = track_left(t);
        let group = Rect::from_min_size(pos2(left, area.top()), vec2(track_width, GROUPS));
        heads.rect_filled(group, 0.0, mix(colour, 0.14, theme.m[1]));
        heads.rect_filled(group.with_max_y(group.top() + 3.0), 0.0, colour);
        let name = format!("Track {}", t + 1);
        let name = text(&heads, group.left_center() + vec2(9.0, 1.0), Align2::LEFT_CENTER, &name, STRONG, theme.ink[0]);
        // A track that one module of the part plays alone says which.
        let name = match pattern.tracks[t].player {
            Some(player) => {
                let room = heads.with_clip_rect(group.with_max_x(group.right() - TRACK_GAP).intersect(area));
                let at = pos2(name.right() + 8.0, group.center().y + 1.0);
                text(&room, at, Align2::LEFT_CENTER, &player_name(app, player), BODY, theme.ink[1])
            }
            None => name,
        };
        // The track of a module that sings shows the slot it sings in the row that plays, or in
        // the row of the cursor, and the words in it.
        let row = playing.unwrap_or(cursor.row);
        let sings = singer.as_ref().and_then(|module| Some((module, app.slot_at(module, pattern, t, row)?)));
        if let Some((module, slot)) = sings {
            let words = format!("{} {}", slot + 1, module.text.get(slot).map_or("", String::as_str));
            let room = heads.with_clip_rect(group.with_max_x(group.right() - TRACK_GAP).intersect(area));
            let at = pos2(name.right() + 8.0, group.center().y + 1.0);
            text(&room, at, Align2::LEFT_CENTER, &words, MONO, theme.ink[1]);
        }
        // Whether the module that plays the track is silenced, or the only one heard.
        let flags = app.doc().module(pattern.module).map(|m| (m.mute, m.solo));
        let flag = match flags.or(app.doc().group(pattern.module).map(|g| (g.mute, g.solo))) {
            Some((true, _)) => Some(("MUTED", theme.rec)),
            Some((_, true)) => Some(("SOLO", theme.accent)),
            _ => None,
        };
        if let Some((flag, ink)) = flag {
            let at = group.right_center() + vec2(-TRACK_GAP / 2.0 - 6.0, 1.0);
            text(&heads, at, Align2::RIGHT_CENTER, flag, CAPS.size(9.0), ink);
        }
        let mut x = left;
        for (c, (_, head)) in columns() {
            let centre = pos2(x + column_width(c) / 2.0, area.top() + GROUPS + HEADS / 2.0);
            text(&heads, centre, Align2::CENTER_CENTER, head, CAPS.size(9.0), theme.ink[2]);
            x += column_width(c);
            if c == 0 && sung_wide > 0.0 {
                let centre = pos2(x + sung_wide / 2.0, area.top() + GROUPS + HEADS / 2.0);
                text(&heads, centre, Align2::CENTER_CENTER, "SUNG", CAPS.size(9.0), theme.ink[3]);
                x += sung_wide;
            }
        }
        cells.vline(left + track_width - TRACK_GAP / 2.0, area.y_range(), Stroke::new(1.0, theme.line2));
    }
    painter.hline(area.x_range(), top - 0.5, Stroke::new(1.0, theme.line2));
    painter.hline(area.x_range(), area.top() + GROUPS - 0.5, Stroke::new(1.0, theme.line2));

    // The mouse: a click puts the cursor on a cell, and a drag selects from there.
    let places = app.parts_in_view();
    let cell_at = |at: Pos2| -> Option<Cursor> {
        let along = at.x - area.left() - NUMBERS + scrolled;
        if at.y < top || along < 0.0 {
            return None;
        }
        let row = (first + ((at.y - top) / ROW) as u32).min(pattern.rows - 1);
        // Past the tracks: the parameter column the pointer is in, and which of its two digits.
        let past = along - tracks_end;
        if let Some(c) = params.iter().rposition(|column| past >= column.1) {
            let middle = (params[c].1 + params[c].2) / 2.0;
            return Some(Cursor { row, track: note_tracks + c, part: if past < middle { 1 } else { 2 } });
        }
        let track = ((along / track_width) as usize).min(pattern.tracks.len().checked_sub(1)?);
        let inside = along - track as f32 * track_width;
        // The last place for the cursor that starts at or before the pointer.
        let starts = |(column, letter): (usize, usize)| {
            let before = ORDER.into_iter().take_while(|c| *c != column).filter(|c| shown[*c]);
            let column_starts = before.map(column_width).sum::<f32>() + if column > 0 { sung_wide } else { 0.0 };
            // The first place of a column starts where the column starts. The sign of a fine
            // tune is no place for the cursor: a click on it is a click on the fine tune.
            let first = !PARTS.iter().any(|(of, earlier)| *of == column && *earlier < letter);
            if first { column_starts } else { column_starts + BETWEEN / 2.0 + letter as f32 * CHAR }
        };
        let part = places.iter().rev().find(|part| inside >= starts(PARTS[**part])).copied().unwrap_or(0);
        Some(Cursor { row, track, part })
    };
    let grid = ui.interact(area, ui.scope_id().with("grid"), Sense::click_and_drag());
    // After the last track, or at the edge of a grid that is too narrow to show it there.
    let add = (area.left() + NUMBERS + all_end - scrolled).min(area.right() - ADD_TRACK - 6.0);
    let add = Rect::from_min_size(pos2(add, area.top() + 4.0), vec2(ADD_TRACK, 20.0));
    let button = theme::button(ui, Id::unique("add track"), add, "+ Track", false, theme);
    if crate::tip(app, button, &Action::AddTrack).clicked() {
        app.run(Action::AddTrack);
    }
    // While a selection is dragged the grid stays still, so that a few rows can be picked.
    // With the pointer at its top or bottom edge it scrolls, a row at a time and slowly.
    let now = ui.input(|i| i.time);
    let holding = Id::unique("pattern held");
    if grid.drag_started() {
        // On a volume, or on an effect that is there, the drag changes the number. A note with
        // no volume is at full volume. Anywhere else it selects.
        let turning = ui.input(|i| i.pointer.press_origin()).and_then(|at| {
            let cursor = cell_at(at)?;
            // A cell of a column of values that has a value is dragged as a volume is.
            let of_column = cursor.track.checked_sub(note_tracks).and_then(|column| pattern.value_cells(column));
            if let Some(from) = of_column.and_then(|cells| cells.get(&cursor.row)) {
                return Some((cursor, *from, at.y));
            }
            let cell = pattern.tracks.get(cursor.track)?.cells.get(&cursor.row)?;
            let sounds = cell.volume.is_some() || matches!(cell.note, Note::On(_));
            let from = match noot_app::effect_place(cursor.part) {
                Some((column, _)) => cell.effect_at(column)?.value,
                None if matches!(cursor.part, 1 | 2) && sounds => cell.volume.unwrap_or(noot_doc::FULL_VOLUME),
                None => return None,
            };
            Some((cursor, from, at.y))
        });
        ui.data_mut(|data| data.insert_temp(holding, Held { first, stepped: now, turning, scrolled }));
    } else if let Some((cursor, from, pressed_at)) = held(ui).and_then(|held| held.turning)
        && let Some(at) = grid.interact_pointer_pos().filter(|_| grid.dragged() || grid.drag_stopped())
    {
        // Up for more and down for less.
        let value = (from as i32 + ((pressed_at - at.y) / POINTS_A_STEP).round() as i32).clamp(0, 0xff) as u8;
        app.run(Action::TurnCell { cursor, value, done: grid.drag_stopped() });
    } else if grid.dragged()
        && let (Some(mut held), Some(at)) = (held(ui), grid.interact_pointer_pos())
    {
        let speed = edge_scroll(at.y, top, area.bottom());
        if speed != 0.0 && now - held.stepped >= 1.0 / speed.abs() as f64 {
            let last = pattern.rows.saturating_sub(in_view.saturating_sub(1));
            held.first = if speed > 0.0 { (first + 1).min(last) } else { first.saturating_sub(1) };
            held.stepped = now;
            ui.data_mut(|data| data.insert_temp(holding, held));
        }
    } else if !grid.is_pointer_button_down_on() {
        ui.data_mut(|data| data.remove::<Held>(holding));
    }
    // Dragged past an edge, the pointer picks the row at that edge.
    let reached = |at: Pos2| match grid.dragged() {
        true => pos2(at.x, at.y.clamp(top, (area.bottom() - 1.0).max(top))),
        false => at,
    };
    // A drag starts where the button went down, not where the pointer has got to since.
    let pressed = ui.input(|i| i.pointer.press_origin()).filter(|_| grid.drag_started());
    if let Some(cursor) = pressed.or(grid.interact_pointer_pos().map(reached)).and_then(cell_at) {
        if grid.clicked() || grid.drag_started() {
            let select = ui.input(|i| i.modifiers.shift);
            app.run(Action::SetCursor { cursor, select });
            app.run(Action::ShowEffects(false));
        } else if grid.secondary_clicked() {
            // A right click on an effect lists the effects that can go there.
            app.run(Action::SetCursor { cursor, select: false });
            app.run(Action::ShowEffects(true));
        } else if grid.dragged() && held(ui).is_none_or(|held| held.turning.is_none()) {
            app.run(Action::SetCursor { cursor, select: true });
        }
    }
    if let Some(at) = effects_at.filter(|_| app.view.effects) {
        let mut chosen = None;
        egui::Area::new(Id::unique("effects")).order(egui::Order::Foreground).fixed_pos(at).show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_min_width(460.0);
                let effects = app.effects();
                let shared = noot_app::effects_of_the_program().count();
                for (i, (letter, name, about)) in effects.iter().enumerate() {
                    if i == 0 {
                        menu_heading(ui, theme, "WITH EVERY MODULE");
                    } else if i == shared {
                        menu_heading(ui, theme, &format!("WITH {}", app.name_of(pattern.module).to_uppercase()));
                    }
                    if menu_row(ui, theme, &format!("{letter}   {name}"), about, false) {
                        chosen = Some(*letter);
                    }
                }
            });
        });
        if let Some(letter) = chosen {
            app.run(Action::SetEffect(letter));
        }
    }
    // The wheel moves the cursor, two rows for each notch.
    let wheel = |event: &egui::Event| match event {
        egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta, .. } => delta.y / 20.0,
        egui::Event::MouseWheel { delta, .. } => delta.y * 2.0,
        _ => 0.0,
    };
    let turned: f32 = ui.input(|i| i.events.iter().map(wheel).sum());
    if turned != 0.0 && grid.contains_pointer() {
        let rows = -(turned.signum() * turned.abs().ceil()) as i32;
        app.run(Action::MoveCursor { rows, parts: 0, tracks: 0, select: false });
    }
}

/// The pattern's name, length and the rest of its shape. Returns how tall all of it is.
fn shape_panel(
    ui: &mut Ui,
    app: &mut App,
    theme: &Theme,
    editing: &mut Option<(Id, String)>,
    pattern: &Pattern,
    panel: Rect,
) -> f32 {
    let at = |x: f32, y: f32| panel.min + vec2(x, y);
    text(ui.painter(), at(16.0, 22.0), Align2::LEFT_CENTER, "PATTERN", CAPS, theme.ink[2]);
    if pattern.base.is_some() || app.doc().variations(pattern.id).next().is_some() {
        // The name is that of the pattern and of all its variations: this is which of them.
        let number = format!("#{}", pattern.number.max(1));
        text(ui.painter(), at(panel.width() - 16.0, 22.0), Align2::RIGHT_CENTER, &number, MONO, theme.ink[1]);
    }
    let field = Rect::from_min_size(at(16.0, 36.0), vec2(panel.width() - 32.0, 26.0));
    if let Some(name) = theme::text_field(ui, Id::unique(("pattern name", pattern.id)), field, &pattern.name, editing) {
        app.run(Action::RenamePattern(name));
    }

    let (beats, unit) = pattern.time_signature;
    let rows_per_bar = (pattern.rows_per_beat * beats * 4 / unit.max(1)).max(1);
    let shift = ui.input(|i| i.modifiers.shift);
    // The length goes to the next whole bar, and inside the first bar to the next whole beat.
    // Shift steps it a row at a time.
    let length_of = |by: i32| {
        let rows = pattern.rows.max(1);
        let grown = (by > 0 && rows >= rows_per_bar) || (by < 0 && rows > rows_per_bar);
        let step = if grown { rows_per_bar } else { pattern.rows_per_beat.max(1) };
        match (shift, by > 0) {
            (true, _) => (rows as i32 + by).max(1) as u32,
            (_, true) => (rows / step + 1) * step,
            (_, false) => ((rows - 1) / step * step).max(1),
        }
    };
    let units = [1, 2, 4, 8, 16];
    let unit_at = units.iter().position(|u| *u == unit).unwrap_or(2) as i32;
    // Swing steps from 50% by fours, which lands on the 66% of triplets. Shift steps by one.
    let swing_step = if shift { 1 } else { 4 };
    let swing_of = |swing: u8, by: i32| (swing as i32 + by * swing_step).clamp(0, noot_doc::MOST_SWING as i32) as u8;
    // A swing that is typed is from 50, as it is shown.
    let swing_typed = |percent: u32| percent.checked_sub(50).filter(|own| *own <= noot_doc::MOST_SWING as u32);
    let song_swing = app.doc().swing;
    let effects = app.effect_columns();
    // A setting: what a step of -1 or 1 does to it, and what a number that is typed does.
    type Step<'a> = &'a dyn Fn(i32) -> Action;
    type Typed<'a> = &'a dyn Fn(u32) -> Option<Action>;
    const BY_ONE: [&str; 2] = ["-", "+"];
    let settings: [(&str, String, [&str; 2], Step, Typed); 8] = [
        ("Length in rows", pattern.rows.to_string(), BY_ONE, &|by| Action::SetRows(length_of(by)), &|rows| {
            Some(Action::SetRows(rows))
        }),
        // Half and twice keep every note on a row, where one more or one less does not.
        (
            "Rows to the beat",
            pattern.rows_per_beat.to_string(),
            ["/2", "*2"],
            &|by| {
                Action::SetRowsPerBeat(if by > 0 {
                    pattern.rows_per_beat * 2
                } else {
                    (pattern.rows_per_beat / 2).max(1)
                })
            },
            &|rows| Some(Action::SetRowsPerBeat(rows)),
        ),
        (
            "Beats in a bar",
            beats.to_string(),
            BY_ONE,
            &|by| Action::SetTimeSignature((beats as i32 + by).max(1) as u32, unit),
            &|beats| (1..=32).contains(&beats).then_some(Action::SetTimeSignature(beats, unit)),
        ),
        (
            "Beat is a 1/",
            unit.to_string(),
            BY_ONE,
            &|by| Action::SetTimeSignature(beats, units[(unit_at + by).clamp(0, units.len() as i32 - 1) as usize]),
            &|unit| units.contains(&unit).then_some(Action::SetTimeSignature(beats, unit)),
        ),
        (
            "Tracks",
            pattern.tracks.len().to_string(),
            BY_ONE,
            &|by| Action::SetTracks((pattern.tracks.len() as i32 + by).max(1) as usize),
            &|tracks| Some(Action::SetTracks(tracks.max(1) as usize)),
        ),
        // Each track has this many effect columns, for several effects in one row.
        (
            "FX columns",
            effects.to_string(),
            BY_ONE,
            &|by| Action::SetEffectColumns((effects as i32 + by).max(1) as usize),
            &|columns| Some(Action::SetEffectColumns(columns.max(1) as usize)),
        ),
        // Below 50% of its own, a pattern has the swing of the song.
        (
            "Swing",
            pattern.swing.map_or("song".into(), |swing| format!("{}%", 50 + swing)),
            BY_ONE,
            &|by| {
                Action::SetSwing(match (pattern.swing, by) {
                    (None, 1) => Some(0),
                    (None, _) | (Some(0), -1) => None,
                    (Some(own), _) => Some(swing_of(own, by)),
                })
            },
            &|percent| swing_typed(percent).map(|own| Action::SetSwing(Some(own as u8))),
        ),
        (
            "Swing of the song",
            format!("{}%", 50 + song_swing),
            BY_ONE,
            &|by| Action::SetSongSwing(swing_of(song_swing, by)),
            &|percent| swing_typed(percent).map(|swing| Action::SetSongSwing(swing as u8)),
        ),
    ];
    // Lines have no tracks, and are not swung.
    let lines = app.draws_lines();
    let mut y = 80.0;
    for (label, value, buttons, step, typed) in settings.into_iter().take(if lines { 4 } else { 8 }) {
        text(ui.painter(), at(16.0, y + 12.0), Align2::LEFT_CENTER, label, BODY, theme.ink[1]);
        let place = at(panel.width() - 16.0 - theme::STEPPER, y);
        let (by, written) =
            theme::stepper_typed(ui, Id::unique(("shape", label)), place, &value, buttons, editing, theme);
        // What is typed is a whole number, with or without the sign that it is shown with.
        let number = written.and_then(|written| written.trim().trim_end_matches('%').trim().parse::<u32>().ok());
        if let Some(action) = (by != 0).then(|| step(by)).or_else(|| number.and_then(typed)) {
            app.run(action);
        }
        y += 34.0;
    }
    let mut bars = format!("{:.2} bars", pattern.rows as f32 / rows_per_bar as f32);
    if let Some((own, song)) = pattern.fit {
        // It is written at its own beat. The fit is set in the song editor.
        bars += &format!(", fit {own}:{song}");
    }
    text(ui.painter(), at(16.0, y + 8.0), Align2::LEFT_CENTER, &bars, MONO, theme.ink[2]);

    let delete = Rect::from_min_size(at(16.0, y + 30.0), vec2(120.0, 26.0));
    let label = if pattern.base.is_some() { "Delete variation" } else { "Delete pattern" };
    if theme::button(ui, Id::unique("delete pattern"), delete, label, false, theme).clicked() {
        app.run(Action::DeletePattern(pattern.id));
    }

    if lines {
        return lines_list(ui, app, theme, pattern, panel, y + 86.0);
    }
    let mut y = y + 86.0;
    if let Some(original) = app.original().cloned() {
        y = variation_panel(ui, app, theme, pattern, &original, panel, y);
    }
    // The slot that each track of a module that sings is given.
    let singer = app.singer(pattern.module).filter(|module| app.track_slot(module, 0).is_some()).cloned();
    if let Some(module) = singer {
        text(ui.painter(), at(16.0, y), Align2::LEFT_CENTER, "TRACKS AND THEIR SLOTS", CAPS, theme.ink[2]);
        y += 14.0;
        let slots = app.text_slots(&module);
        for track in 0..pattern.tracks.len() {
            let slot = app.track_slot(&module, track).unwrap_or(0);
            let name = format!("Track {}", track + 1);
            let name = text(ui.painter(), at(16.0, y + 12.0), Align2::LEFT_CENTER, &name, BODY, theme.ink[1]);
            let stepper = at(panel.width() - 16.0 - theme::STEPPER, y);
            let words = module.text.get(slot).map_or("", String::as_str);
            let room = Rect::from_min_max(
                pos2(name.right() + 8.0, panel.top() + y),
                pos2(stepper.x - 6.0, panel.top() + y + 24.0),
            );
            let clipped = ui.painter().with_clip_rect(room);
            text(&clipped, room.left_center(), Align2::LEFT_CENTER, words, MONO, theme.ink[2]);
            let id = Id::unique(("track slot", track));
            let step = theme::stepper(ui, id, stepper, &(slot + 1).to_string(), theme);
            let to = (slot as i32 + step).clamp(0, slots as i32 - 1) as usize;
            if to != slot {
                app.run(Action::SingSlot { module: module.id, track, slot: to });
            }
            y += 30.0;
        }
        let how = ["W in the FX column changes the slot:", "W03 sings slot 3 from that row on."];
        for (line, words) in how.into_iter().enumerate() {
            text(ui.painter(), at(16.0, y + 8.0 + line as f32 * 16.0), Align2::LEFT_CENTER, words, BODY, theme.ink[2]);
        }
        y += 54.0;
    }
    // In a part that several modules play, which of them plays each track.
    let players: Vec<(noot_doc::Id, String)> =
        app.doc().players(pattern.module).map(|module| (module.id, module.name.clone())).collect();
    if players.len() > 1 || pattern.tracks.iter().any(|track| track.player.is_some()) {
        text(ui.painter(), at(16.0, y), Align2::LEFT_CENTER, "WHO PLAYS EACH TRACK", CAPS, theme.ink[2]);
        y += 14.0;
        for (track, of) in pattern.tracks.iter().enumerate() {
            let name = format!("Track {}", track + 1);
            text(ui.painter(), at(16.0, y + 12.0), Align2::LEFT_CENTER, &name, BODY, theme.ink[1]);
            let row = Rect::from_min_size(at(panel.width() - 16.0 - 170.0, y), vec2(170.0, 24.0));
            let now = of.player.map_or("All".into(), |player| player_name(app, player));
            let button = theme::button(ui, Id::unique(("track player", track)), row, &now, false, theme);
            let mut chosen = None;
            Popup::menu(&button).show(|ui| {
                ui.set_min_width(220.0);
                theme::menu_heading(ui, theme, &format!("TRACK {} IS PLAYED BY", track + 1));
                if theme::menu_row(ui, theme, "All", "every module of the part", of.player.is_none()) {
                    chosen = Some(None);
                }
                for (id, name) in &players {
                    if theme::menu_row(ui, theme, name, "alone", of.player == Some(*id)) {
                        chosen = Some(Some(*id));
                    }
                }
            });
            if let Some(player) = chosen.filter(|player| *player != of.player) {
                app.run(Action::SetTrackPlayer { track, player });
            }
            y += 30.0;
        }
        y += 24.0;
    }
    // The letters: a click gives the pattern a column of a letter, or takes that column away.
    text(ui.painter(), at(16.0, y), Align2::LEFT_CENTER, "LETTERS", CAPS, theme.ink[2]);
    y += 14.0;
    let mut chosen = None;
    let pitch = (panel.width() - 32.0) / 13.0;
    for (i, letter) in noot_doc::LETTERS.enumerate() {
        let corner = at(16.0 + (i % 13) as f32 * pitch, y + (i / 13) as f32 * 24.0);
        let rect = Rect::from_min_size(corner, vec2(pitch - 2.0, 20.0));
        let here = pattern.letters.contains_key(&letter);
        let does = app.letter_head(letter);
        let button = ui.interact(rect, Id::unique(("letter column", letter)), Sense::click());
        // Filled: a column here. An outline: the letter moves something. Flat: a free letter.
        let (fill, ink, line) = match (here, does.is_empty()) {
            (true, _) => (theme.control, Color32::WHITE, theme.control),
            (false, false) => (theme.m[1], theme.control, theme.control),
            (false, true) => (theme.m[2], theme.ink[2], theme.m[4]),
        };
        let fill = if button.hovered() && !here { theme.m[3] } else { fill };
        ui.painter().rect_filled(rect, 4.0, fill);
        ui.painter().rect_stroke(rect, 4.0, Stroke::new(1.0, line), egui::StrokeKind::Inside);
        text(ui.painter(), rect.center(), Align2::CENTER_CENTER, &letter.to_string(), STRONG.size(11.0), ink);
        let tip = match (here, does.is_empty()) {
            (true, true) => format!("Take the column of {letter} away, with its cells. {letter} moves nothing yet"),
            (true, false) => format!("Take the column of {letter} ({does}) away, with its cells"),
            (false, true) => format!("Give this pattern a column of {letter}. {letter} moves nothing yet"),
            (false, false) => format!("Give this pattern a column of {letter}: {does}"),
        };
        if button.on_hover_text(tip).clicked() {
            chosen = Some(Action::LetterColumn(letter));
        }
    }
    y += 62.0;
    if pattern.letters.is_empty() && pattern.columns.is_empty() {
        let how = ["A letter column moves settings of modules", "from the rows. Click a letter to add one."];
        for (line, words) in how.into_iter().enumerate() {
            text(ui.painter(), at(16.0, y - 6.0 + line as f32 * 16.0), Align2::LEFT_CENTER, words, BODY, theme.ink[2]);
        }
        y += 36.0;
    }
    if let Some(letter) = app.letter_at_cursor() {
        y = letter_card(ui, app, theme, pattern, letter, panel, y, &mut chosen);
    }
    // The parameter columns of a project from before the letters, where it had more than 26.
    if !pattern.columns.is_empty() {
        text(ui.painter(), at(16.0, y), Align2::LEFT_CENTER, "OLD PARAMETER COLUMNS", CAPS, theme.ink[2]);
        y += 14.0;
    }
    for (c, column) in pattern.columns.iter().enumerate() {
        let row = Rect::from_min_size(at(12.0, y), vec2(panel.width() - 24.0, 24.0));
        let name = ui.interact(row.with_max_x(row.right() - 28.0), Id::unique(("parameter column", c)), Sense::click());
        let here = app.column_at_cursor() == Some(pattern.letters.len() + c);
        if here {
            ui.painter().rect_filled(row, 5.0, theme.sel2);
        } else if name.hovered() {
            ui.painter().rect_filled(row, 5.0, theme.m[2]);
        }
        let kind = if here { STRONG } else { BODY };
        let (at, left, room) = (row.left_center() + vec2(6.0, 0.0), Align2::LEFT_CENTER, row.width() - 36.0);
        theme::text_within(ui.painter(), at, left, &app.column_name(column), kind, theme.ink[0], room, 1);
        // A click on the name puts the cursor in the column.
        if name.clicked() {
            let track = pattern.tracks.len() + pattern.letters.len() + c;
            chosen = Some(Action::SetCursor { cursor: Cursor { track, part: 1, ..app.view.cursor }, select: false });
        }
        let remove = Rect::from_min_size(pos2(row.right() - 24.0, row.top() + 1.0), vec2(22.0, 22.0));
        let remove = theme::button(ui, Id::unique(("remove parameter column", c)), remove, "x", false, theme);
        if remove.on_hover_text("Remove this column and what is in it").clicked() {
            chosen = Some(Action::RemoveParamColumn(c));
        }
        y += 26.0;
    }
    if let Some(action) = chosen {
        app.run(action);
    }
    follow_panel(ui, app, theme, pattern, panel, y + 14.0)
}

/// What the panel says of the letter whose column the cursor is in: what it moves, who has
/// it, and its value now. Returns where the panel goes on.
#[allow(clippy::too_many_arguments)]
fn letter_card(
    ui: &mut Ui,
    app: &App,
    theme: &Theme,
    pattern: &Pattern,
    letter: char,
    panel: Rect,
    mut y: f32,
    chosen: &mut Option<Action>,
) -> f32 {
    let at = |x: f32, y: f32| panel.min + vec2(x, y);
    let right = panel.width() - 16.0;
    text(ui.painter(), at(16.0, y), Align2::LEFT_CENTER, "AT THE CURSOR", CAPS, theme.ink[2]);
    y += 16.0;
    let of = app.doc().letters.get(&letter).cloned().unwrap_or_default();
    theme::letter_badge(ui.painter(), theme, Rect::from_min_size(at(16.0, y), vec2(18.0, 18.0)), letter, false);
    let edit = Rect::from_min_size(at(right - 78.0, y - 2.0), vec2(78.0, 22.0));
    let name = if of.name.is_empty() { "No name" } else { of.name.as_str() };
    let ink = if of.name.is_empty() { theme.ink[2] } else { theme.ink[0] };
    let room = edit.left() - panel.left() - 48.0;
    theme::text_within(ui.painter(), at(42.0, y + 9.0), Align2::LEFT_CENTER, name, STRONG, ink, room, 1);
    let button = theme::button(ui, Id::unique("edit letter"), edit, "Edit letter", false, theme);
    if button.on_hover_text("Shows this letter on the Letters tab: its settings, ranges and order").clicked() {
        *chosen = Some(Action::ShowLetter(letter));
    }
    y += 28.0;
    // Each setting, and where 00 and FF put it.
    let tracks = app.letter_tracks(letter);
    const SHOWN: usize = 5;
    for assignment in of.moves.iter().take(SHOWN) {
        let target = assignment.target;
        let says = match (app.assignment_value(assignment, 0x00), app.assignment_value(assignment, 0xff)) {
            _ if tracks.contains(&target) => "automation track".to_string(),
            (Some(low), Some(high)) if matches!(assignment.how, noot_doc::How::Range { .. }) => {
                format!("{low} - {high}")
            }
            (Some(_), Some(_)) => "by position".into(),
            _ => "rests".into(),
        };
        let rests = tracks.contains(&target) || app.assignment_rests(assignment);
        let ink = if rests { theme.ink[2] } else { theme.ink[0] };
        let name = app.setting_name(target.module, target.param);
        let (left, room) = (Align2::LEFT_CENTER, right - 16.0);
        theme::text_within(ui.painter(), at(16.0, y + 8.0), left, &name, BODY, ink, room, 1);
        theme::text_within(ui.painter(), at(16.0, y + 25.0), left, &says, MONO, theme.ink[2], room, 1);
        y += 38.0;
    }
    if of.moves.len() > SHOWN {
        let more = format!("and {} more: see Edit letter", of.moves.len() - SHOWN);
        text(ui.painter(), at(16.0, y + 8.0), Align2::LEFT_CENTER, &more, BODY, theme.ink[2]);
        y += 20.0;
    }
    if of.moves.is_empty() {
        let how = ["It moves nothing yet. The menu of a knob", "has a row Letter that gives it a setting."];
        for (line, words) in how.into_iter().enumerate() {
            text(ui.painter(), at(16.0, y + 8.0 + line as f32 * 16.0), Align2::LEFT_CENTER, words, BODY, theme.ink[2]);
        }
        y += 36.0;
    }
    y += 6.0;
    // Who has the letter where two patterns with a column of it play at once.
    let order: Vec<String> = app.doc().owners_of(letter).iter().map(|owner| app.name_of(*owner)).collect();
    let order: Vec<String> = order.iter().enumerate().map(|(place, name)| format!("{} {name}", place + 1)).collect();
    let head = format!("Who has {letter}");
    let head = text(ui.painter(), at(16.0, y + 8.0), Align2::LEFT_CENTER, &head, BODY, theme.ink[2]);
    let room = panel.left() + right - head.right() - 10.0;
    let (place, side) = (at(right, y + 8.0), Align2::RIGHT_CENTER);
    theme::text_within(ui.painter(), place, side, &order.join("  "), BODY, theme.ink[1], room, 1);
    y += 20.0;
    let owner = app.letter_owner(letter).filter(|_| app.playing());
    let value = app.letter_now(letter).filter(|_| app.playing());
    let now = match (owner, value) {
        (Some(owner), Some(value)) => format!("{} has it. Its value is {value:02X}", app.name_of(owner)),
        (Some(owner), None) => format!("{} has it. No cell was played yet", app.name_of(owner)),
        (None, Some(value)) => format!("Its value is {value:02X}"),
        (None, None) if app.playing() => "No pattern with its column plays".into(),
        (None, None) => "Nothing plays".into(),
    };
    text(ui.painter(), at(16.0, y + 8.0), Align2::LEFT_CENTER, "Now", BODY, theme.ink[2]);
    let room = right - 56.0;
    theme::text_within(ui.painter(), at(right, y + 8.0), Align2::RIGHT_CENTER, &now, BODY, theme.ink[1], room, 1);
    y += 26.0;
    // Why the cells of the column do nothing now, if they do nothing.
    let why = match app.letter_column(pattern, letter).grey {
        Some(noot_app::Grey::Song) => {
            "The song has automation tracks for all its settings: the cells do nothing in Song mode"
        }
        Some(noot_app::Grey::Owner(_)) => {
            "A pattern of an owner that is higher in its order plays: the cells here do nothing now"
        }
        _ => "",
    };
    if !why.is_empty() {
        let (place, wide) = (at(16.0, y), panel.width() - 32.0);
        theme::text_within(ui.painter(), place, Align2::LEFT_TOP, why, BODY, theme.ink[2], wide, 3);
        y += 52.0;
    }
    y + 12.0
}

/// The name of the module that plays a track alone. One that does not play the part of the
/// pattern any more leaves the track silent.
fn player_name(app: &App, player: noot_doc::Id) -> String {
    let plays = app.pattern().is_some_and(|pattern| app.doc().part_of(player) == Some(pattern.module));
    if plays { app.name_of(player) } else { "Nobody: choose".into() }
}

/// How the pattern follows the chords of the song: the way, and for a pattern whose notes
/// change, the chord it was written against, whether notes are kept close, the mappings of
/// the user's own and how many notes are pinned.
/// What a variation follows, how much of it is its own, and the ways for it to stop being
/// one. Gives where the panel goes on under it.
fn variation_panel(
    ui: &mut Ui,
    app: &mut App,
    theme: &Theme,
    pattern: &Pattern,
    original: &Pattern,
    panel: Rect,
    y: f32,
) -> f32 {
    let at = |x: f32, y: f32| panel.min + vec2(x, y);
    text(ui.painter(), at(16.0, y), Align2::LEFT_CENTER, "VARIATION", CAPS, theme.ink[2]);
    let follows = format!("Follows {}", app.pattern_name(original));
    // It ends before the button that opens the pattern it follows.
    let (left, room) = (Align2::LEFT_CENTER, panel.width() - 32.0 - 56.0 - 8.0);
    theme::text_within(ui.painter(), at(16.0, y + 28.0), left, &follows, BODY, theme.ink[1], room, 1);
    let own = format!("Of its own: {} cells", app.overwrites(pattern));
    text(ui.painter(), at(16.0, y + 58.0), Align2::LEFT_CENTER, &own, BODY, theme.ink[1]);
    let right = |y: f32, wide: f32| Rect::from_min_size(at(panel.width() - 16.0 - wide, y), vec2(wide, 24.0));
    let buttons = [
        ("Open", right(y + 16.0, 56.0), Action::SelectPattern(original.id)),
        ("Clear all", right(y + 46.0, 76.0), Action::ClearAllOverwrites),
        ("Make unique", Rect::from_min_size(at(16.0, y + 80.0), vec2(120.0, 26.0)), Action::MakeVariationUnique),
    ];
    for (label, rect, action) in buttons {
        if theme::button(ui, Id::unique(("variation", label)), rect, label, false, theme).clicked() {
            app.run(action);
        }
    }
    let words = ["The settings above are those of the", "pattern and of all its variations."];
    for (n, words) in words.into_iter().enumerate() {
        text(ui.painter(), at(16.0, y + 124.0 + n as f32 * 16.0), Align2::LEFT_CENTER, words, BODY, theme.ink[2]);
    }
    y + 172.0
}

fn follow_panel(ui: &mut Ui, app: &mut App, theme: &Theme, pattern: &Pattern, panel: Rect, mut y: f32) -> f32 {
    let at = |x: f32, y: f32| panel.min + vec2(x, y);
    let right = panel.width() - 16.0;
    let follow = &pattern.follow;
    text(ui.painter(), at(16.0, y), Align2::LEFT_CENTER, "FOLLOW CHORDS", CAPS, theme.ink[2]);
    let modes = FollowMode::ALL.map(FollowMode::name);
    if let Some(mode) = theme::segmented(ui, at(16.0, y + 12.0), &modes, follow.mode as usize, theme) {
        app.run(Action::SetFollow(FollowMode::ALL[mode]));
    }
    let about = match follow.mode {
        FollowMode::Off => "Never moves or changes pitch",
        FollowMode::Lock => "Moves with the chords, pitch stays",
        FollowMode::Shift => "All of it moves as far as the root",
        FollowMode::Smart => "Each note keeps its job in the chord",
    };
    text(ui.painter(), at(16.0, y + 52.0), Align2::LEFT_CENTER, about, BODY, theme.ink[2]);
    if !follow.mode.changes_pitch() {
        return y + 72.0;
    }
    y += 78.0;
    let mut chosen = None;

    // The reference chord and the reference key.
    text(ui.painter(), at(16.0, y), Align2::LEFT_CENTER, "Written against", BODY, theme.ink[1]);
    let name = |(chord, key): (noot_music::Chord, Key)| format!("{} in {}", chord.name(Some(key)), key.short_name());
    let label = follow.reference.map_or("Choose a chord".into(), name);
    let wide = theme::width(ui.painter(), &label, BODY) + 20.0;
    let rect = Rect::from_min_size(at(right - wide, y - 12.0), vec2(wide, 24.0));
    let button = theme::button(ui, Id::unique("reference chord"), rect, &label, false, theme);
    let harmonies = app.harmonies();
    Popup::menu(&button).show(|ui| {
        ui.set_min_width(220.0);
        menu_heading(ui, theme, "THE CHORD IT WAS WRITTEN AGAINST");
        for (chord, key) in &harmonies {
            let is = follow.reference == Some((*chord, *key));
            if menu_row(ui, theme, &chord.name(Some(*key)), &key.name(), is) {
                chosen = Some(Action::SetReference(*chord, *key));
            }
        }
        if harmonies.is_empty() {
            ui.label(egui::RichText::new("The song has no chords yet").color(theme.ink[2]));
        }
    });
    y += 30.0;

    text(ui.painter(), at(16.0, y), Align2::LEFT_CENTER, "Keep notes close", BODY, theme.ink[1]);
    let rect = Rect::from_min_size(at(right - 44.0, y - 12.0), vec2(44.0, 24.0));
    let label = if follow.close { "On" } else { "Off" };
    if theme::button(ui, Id::unique("keep close"), rect, label, follow.close, theme).clicked() {
        chosen = Some(Action::SetKeepClose(!follow.close));
    }
    y += 30.0;

    // The user's own mappings: under a chord, a note of the pattern plays as another.
    text(ui.painter(), at(16.0, y), Align2::LEFT_CENTER, "Own mappings", BODY, theme.ink[1]);
    let add = Rect::from_min_size(at(right - 22.0, y - 11.0), vec2(22.0, 22.0));
    let add = theme::button(ui, Id::unique("new own mapping"), add, "+", false, theme);
    Popup::menu(&add).show(|ui| {
        ui.set_min_width(220.0);
        menu_heading(ui, theme, "THE NOTE AT THE CURSOR, UNDER");
        for (n, (chord, key)) in harmonies.iter().enumerate() {
            let first = !harmonies[..n].iter().any(|(before, _)| before == chord);
            if first && menu_row(ui, theme, &chord.name(Some(*key)), "", false) {
                chosen = Some(Action::AddOwnMapping(*chord));
            }
        }
    });
    y += 26.0;
    let key = follow.reference.map_or(Key::C_MAJOR, |(_, key)| key);
    for (which, own) in follow.own.iter().enumerate() {
        let words = format!("Under {}, {} plays", own.under.name(Some(key)), key.note_name(own.from as i32));
        text(ui.painter(), at(16.0, y + 12.0), Align2::LEFT_CENTER, &words, BODY, theme.ink[0]);
        let stepper = at(right - 26.0 - theme::STEPPER, y);
        let to = key.note_name(own.to as i32);
        let turned = theme::stepper(ui, Id::unique(("own mapping", which)), stepper, &to, theme);
        if turned != 0 {
            chosen = Some(Action::SetOwnMapping { which, to: (own.to as i32 + turned).rem_euclid(12) as u8 });
        }
        let remove = Rect::from_min_size(at(right - 22.0, y + 1.0), vec2(22.0, 22.0));
        if theme::button(ui, Id::unique(("remove own mapping", which)), remove, "x", false, theme).clicked() {
            chosen = Some(Action::RemoveOwnMapping(which));
        }
        y += 28.0;
    }
    let pinned = pattern.tracks.iter().flat_map(|track| track.cells.values()).filter(|cell| cell.pin).count();
    let words = format!("Pinned notes, never changed: {pinned}");
    text(ui.painter(), at(16.0, y + 8.0), Align2::LEFT_CENTER, &words, BODY, theme.ink[1]);
    if let Some(action) = chosen {
        app.run(action);
    }
    y + 28.0
}

/// The lines of the pattern of a modulator: one for each setting that follows a line.
fn lines_list(ui: &mut Ui, app: &mut App, theme: &Theme, pattern: &Pattern, panel: Rect, mut y: f32) -> f32 {
    let at = |x: f32, y: f32| panel.min + vec2(x, y);
    text(ui.painter(), at(16.0, y), Align2::LEFT_CENTER, "LINES", CAPS, theme.ink[2]);
    let add = Rect::from_min_size(at(panel.width() - 38.0, y - 11.0), vec2(22.0, 22.0));
    let add = theme::button(ui, Id::unique("new line"), add, "+", false, theme);
    let module = app.doc().module(pattern.module);
    let params = module.and_then(|m| app.descriptor(&m.kind)).map_or(&[][..], |d| d.params.as_slice());
    let mut chosen = None;
    Popup::menu(&add).show(|ui| {
        ui.set_min_width(220.0);
        menu_heading(ui, theme, "DRAW A LINE FOR");
        for (param, about) in params.iter().enumerate() {
            let has = pattern.lines.iter().any(|line| line.param == param);
            if menu_row(ui, theme, about.name.as_str(), if has { "has a line" } else { "" }, false) {
                chosen = Some(Action::AddLine(param));
            }
        }
    });
    y += 18.0;
    if pattern.lines.is_empty() {
        let how = ["None yet. + draws a line for a setting,", "which follows it while this plays."];
        for (line, words) in how.into_iter().enumerate() {
            text(ui.painter(), at(16.0, y + 8.0 + line as f32 * 16.0), Align2::LEFT_CENTER, words, BODY, theme.ink[2]);
        }
    }
    for line in &pattern.lines {
        let row = Rect::from_min_size(at(12.0, y), vec2(panel.width() - 24.0, 24.0));
        let name = app.setting_name(pattern.module, line.param);
        let corners = noot_app::counted(line.points.len(), "corner");
        let (at, right) = (row.right_center() - vec2(32.0, 0.0), Align2::RIGHT_CENTER);
        let corners = text(ui.painter(), at, right, &corners, SMALL, theme.ink[2]);
        let (at, left) = (row.left_center() + vec2(6.0, 0.0), Align2::LEFT_CENTER);
        theme::text_within(ui.painter(), at, left, &name, BODY, theme.ink[0], corners.left() - 6.0 - at.x, 1);
        let remove = Rect::from_min_size(pos2(row.right() - 24.0, row.top() + 1.0), vec2(22.0, 22.0));
        let remove = theme::button(ui, Id::unique(("remove line", line.param)), remove, "x", false, theme);
        if remove.on_hover_text("Remove this line and what is drawn").clicked() {
            chosen = Some(Action::RemoveLine(line.param));
        }
        y += 26.0;
    }
    if let Some(action) = chosen {
        app.run(action);
    }
    y + 40.0
}
