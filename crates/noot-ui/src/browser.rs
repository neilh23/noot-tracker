//! The browser: a panel down the left side of any tab, with one list of the modules, presets,
//! samples and projects that were found, a search over all of them, and the item that was
//! chosen below it.

use crate::sample::Lane;
use crate::theme::{self, BODY, CAPS, MONO, SMALL, STRONG, Theme, mix, text};
use egui::{Align2, Color32, Id, Order, Pos2, Rect, Sense, Stroke, Ui, pos2, vec2};
use noot_app::{Action, App, Audition, CATEGORIES, Item, ItemKind, MODULE_GROUPS, Target};

pub const WIDTH: f32 = 290.0;
const PAD: f32 = 10.0;
const ROW: f32 = 24.0;
/// The height of the part about the chosen item.
const CHOSEN: f32 = 186.0;

/// A star with five points: filled for a favourite.
pub(crate) fn star(painter: &egui::Painter, centre: Pos2, filled: bool, theme: &Theme) {
    let point = |i: usize| {
        let turn = std::f32::consts::TAU * i as f32 / 10.0 - std::f32::consts::FRAC_PI_2;
        centre + vec2(turn.cos(), turn.sin()) * if i.is_multiple_of(2) { 6.0 } else { 2.6 }
    };
    let points: Vec<Pos2> = (0..10).map(point).collect();
    if filled {
        // From the middle out, so that the hollows between the points stay hollow.
        for i in 0..10 {
            let corner = vec![centre, points[i], points[(i + 1) % 10]];
            painter.add(egui::Shape::convex_polygon(corner, theme.accent, Stroke::NONE));
        }
    }
    let colour = if filled { theme.accent } else { theme.ink[3] };
    painter.add(egui::Shape::closed_line(points, Stroke::new(1.0, colour)));
}

/// What using an item does, on the button under it.
fn use_label(kind: ItemKind) -> &'static str {
    match kind {
        ItemKind::Module => "Add to the project",
        ItemKind::Preset => "Load preset",
        ItemKind::Group => "Add to the project",
        ItemKind::Sample => "Load sample",
        ItemKind::SoundFont => "Load into an SF2 player",
        ItemKind::Project => "Open project",
    }
}

/// `free` is where on the floor of the module editor a new module goes.
pub fn show(
    ui: &mut Ui,
    app: &mut App,
    theme: &Theme,
    panel: Rect,
    editing: &mut Option<(Id, String)>,
    free: [f32; 2],
) {
    ui.painter().rect_filled(panel, 0.0, theme.m[1]);
    ui.painter().vline(panel.right() - 0.5, panel.y_range(), Stroke::new(1.0, theme.m[4]));
    let inner = panel.shrink2(vec2(PAD, 0.0));
    let mut actions = Vec::new();
    let anywhere = Target::Selected { or_at: free };

    let mut y = panel.top() + 9.0;
    text(ui.painter(), pos2(inner.left(), y + 12.0), Align2::LEFT_CENTER, "Browser", STRONG.size(14.0), theme.ink[0]);
    let hide = Rect::from_min_size(pos2(inner.right() - 46.0, y), vec2(46.0, 24.0));
    if theme::button(ui, Id::unique("hide browser"), hide, "Hide", false, theme).clicked() {
        actions.push(Action::ShowBrowser(false));
    }
    let only = app.browser.favourites;
    let favourites = Rect::from_min_size(pos2(hide.left() - 92.0, y), vec2(88.0, 24.0));
    if theme::button(ui, Id::unique("browser favourites"), favourites, "Favourites", only, theme).clicked() {
        actions.push(Action::SetBrowserFavourites(!only));
    }
    y += 32.0;

    // The search looks through everything as it is typed.
    let field = Rect::from_min_size(pos2(inner.left(), y), vec2(inner.width(), 26.0));
    let search = Id::unique("browser search");
    let query = app.browser.query.clone();
    if let Some(query) = theme::text_field(ui, search, field, &query, editing) {
        actions.push(Action::SearchBrowser(query));
    }
    match editing {
        Some((field, typed)) if *field == search && *typed != query => {
            actions.push(Action::SearchBrowser(typed.clone()))
        }
        Some((field, _)) if *field == search => {}
        _ if query.is_empty() => {
            let at = field.left_center() + vec2(8.0, 0.0);
            text(ui.painter(), at, Align2::LEFT_CENTER, "Search everything", BODY, theme.ink[3]);
        }
        _ => {}
    }
    y += 34.0;

    let mut x = inner.left();
    for (i, (name, _)) in CATEGORIES.iter().enumerate() {
        let wide = theme::width(ui.painter(), name, STRONG) + 10.0;
        // On to a second row when the first is full.
        if x + wide > inner.right() {
            (x, y) = (inner.left(), y + 24.0);
        }
        let chip = Rect::from_min_size(pos2(x, y), vec2(wide, 22.0));
        if theme::button(ui, Id::unique(("browser category", i)), chip, name, i == app.browser.category, theme)
            .clicked()
        {
            actions.push(Action::SetBrowserCategory(i));
        }
        x = chip.right() + 2.0;
    }
    y += 28.0;

    let tags = app.tags_in_use();
    if !tags.is_empty() {
        let mut x = text(ui.painter(), pos2(inner.left(), y + 10.0), Align2::LEFT_CENTER, "TAGS", CAPS, theme.ink[2])
            .right()
            + 8.0;
        for tag in tags {
            let wide = theme::width(ui.painter(), &tag, STRONG) + 12.0;
            if x + wide > inner.right() {
                (x, y) = (inner.left(), y + 24.0);
            }
            let chip = Rect::from_min_size(pos2(x, y), vec2(wide, 20.0));
            let lit = app.browser.tag.as_ref() == Some(&tag);
            if theme::button(ui, Id::unique(("browser tag", &tag)), chip, &tag, lit, theme).clicked() {
                actions.push(Action::SetBrowserTag((!lit).then_some(tag)));
            }
            x = chip.right() + 3.0;
        }
        y += 26.0;
    }

    let chosen = app.browser.chosen.clone();
    // The place for the chosen item is always there: a list that got shorter when an item is
    // clicked would take the item from under the pointer, and the second click of a double
    // click would miss it.
    let bottom = panel.bottom() - PAD - (CHOSEN + 8.0);
    let list = Rect::from_min_max(pos2(inner.left(), y), pos2(inner.right(), bottom));
    theme::well(ui.painter(), list, 5.0, theme.well, theme);
    let playing = match app.auditioning() {
        Some((Audition::File(path), at)) => Some((path.clone(), at)),
        _ => None,
    };

    // A heading over each kind of thing, where more than one kind is listed.
    let items = app.browser_items();
    let mut rows: Vec<Result<&Item, &str>> = Vec::with_capacity(items.len() + CATEGORIES.len() + MODULE_GROUPS.len());
    for (i, item) in items.iter().enumerate() {
        if app.browser.category == 0 && (i == 0 || items[i - 1].kind != item.kind) {
            let heading = CATEGORIES.iter().find(|(_, kind)| *kind == Some(item.kind)).map_or("", |(name, _)| name);
            rows.push(Err(heading));
        }
        // The modules are listed in groups by what they do.
        let grouped = |item: &Item| (item.kind == ItemKind::Module).then_some(item.group);
        if grouped(item).is_some() && (i == 0 || grouped(items[i - 1]) != grouped(item)) {
            rows.push(Err(MODULE_GROUPS[item.group].1));
        }
        rows.push(Ok(*item));
    }
    if items.is_empty() {
        let none = if app.browser.items.is_empty() { "Looking..." } else { "Nothing found" };
        text(ui.painter(), list.center_top() + vec2(0.0, 20.0), Align2::CENTER_CENTER, none, BODY, theme.ink[2]);
    }
    let high = rows.len() as f32 * ROW + 8.0;
    crate::scrolled(ui, list.shrink(1.0), "browser list", high, |ui, origin| {
        let in_view = ui.clip_rect();
        let first = ((in_view.top() - origin.y) / ROW).floor().max(0.0) as usize;
        let last = (((in_view.bottom() - origin.y) / ROW).ceil().max(0.0) as usize).min(rows.len());
        for (place, row) in rows.iter().enumerate().take(last).skip(first) {
            let rect = Rect::from_min_size(origin + vec2(3.0, 4.0 + place as f32 * ROW), vec2(list.width() - 8.0, ROW));
            let item = match row {
                Ok(item) => *item,
                Err(heading) => {
                    let at = rect.left_bottom() + vec2(5.0, -7.0);
                    text(ui.painter(), at, Align2::LEFT_CENTER, &heading.to_uppercase(), CAPS, theme.ink[2]);
                    continue;
                }
            };
            let response = ui.interact(rect, ui.scope_id().with(("item", place)), Sense::click_and_drag());
            let is_chosen = chosen.as_ref() == Some(item);
            if is_chosen {
                ui.painter().rect_filled(rect.shrink2(vec2(0.0, 1.0)), 4.0, mix(theme.sel, 0.28, theme.well));
            } else if response.hovered() {
                ui.painter().rect_filled(rect.shrink2(vec2(0.0, 1.0)), 4.0, theme.sel2);
            }
            let is_playing = playing.as_ref().is_some_and(|(path, _)| *path == item.path);
            let note = if is_playing { "playing" } else { item.note.as_str() };
            let note = text(
                ui.painter(),
                rect.right_center() - vec2(6.0, 0.0),
                Align2::RIGHT_CENTER,
                note,
                SMALL,
                theme.ink[2],
            );
            let name = Rect::from_min_max(rect.left_top() + vec2(24.0, 0.0), pos2(note.left() - 6.0, rect.bottom()));
            let kind = if is_playing || is_chosen { STRONG } else { BODY };
            text(
                &ui.painter().with_clip_rect(name),
                name.left_center(),
                Align2::LEFT_CENTER,
                &item.name,
                kind,
                theme.ink[0],
            );

            let mark = Rect::from_center_size(rect.left_center() + vec2(12.0, 0.0), vec2(20.0, 20.0));
            let favourite = app.is_favourite(item);
            star(ui.painter(), mark.center(), favourite, theme);
            if ui.interact(mark, ui.scope_id().with(("star", place)), Sense::click()).clicked() {
                actions.push(Action::SetFavourite { key: item.key(), on: !favourite });
            } else if response.double_clicked() {
                // What is put into the project has been heard.
                actions.push(Action::UseItem { item: Box::new(item.clone()), on: anywhere.clone() });
                actions.push(Action::StopPreview);
            } else if response.clicked() {
                actions.push(Action::ChooseItem(Box::new(item.clone())));
            }
            if response.drag_started() {
                egui::DragAndDrop::set_payload(ui.ctx(), item.clone());
            }
        }
    });

    // What is being dragged out of the list goes with the pointer.
    if let Some(item) = egui::DragAndDrop::payload::<Item>(ui.ctx())
        && let Some(at) = ui.input(|i| i.pointer.latest_pos())
    {
        let painter = ui.ctx().layer_painter(egui::LayerId::new(Order::Tooltip, Id::unique("browser drag")));
        let wide = theme::width(&painter, &item.name, STRONG) + 20.0;
        let ghost = Rect::from_min_size(at + vec2(10.0, 6.0), vec2(wide, 24.0));
        painter.rect(ghost, 5.0, theme.m[0], Stroke::new(1.0, theme.sel), egui::StrokeKind::Inside);
        text(&painter, ghost.center(), Align2::CENTER_CENTER, &item.name, STRONG, theme.ink[0]);
    }

    let about = Rect::from_min_max(pos2(inner.left(), bottom + 8.0), pos2(inner.right(), panel.bottom() - PAD));
    match chosen {
        Some(item) => {
            show_chosen(ui, app, theme, about, &item, playing.map(|(_, at)| at), editing, &mut actions, anywhere)
        }
        None => {
            theme::cap(ui.painter(), about, 6.0, theme);
            let lines = ["Click an item to see it here.", "Double-click to use it, or drag it into the project."];
            for (n, line) in lines.iter().enumerate() {
                let at = about.left_top() + vec2(8.0, 17.0 + n as f32 * 16.0);
                text(ui.painter(), at, Align2::LEFT_CENTER, line, SMALL, theme.ink[2]);
            }
        }
    }
    actions.into_iter().for_each(|action| app.run(action));
}

/// The item that was chosen: what it is, the wave of a sample, its tags, and the button that
/// puts it into the project.
#[allow(clippy::too_many_arguments)]
fn show_chosen(
    ui: &mut Ui,
    app: &App,
    theme: &Theme,
    about: Rect,
    item: &Item,
    playing_at: Option<usize>,
    editing: &mut Option<(Id, String)>,
    actions: &mut Vec<Action>,
    anywhere: Target,
) {
    theme::cap(ui.painter(), about, 6.0, theme);
    let inner = about.shrink(8.0);
    let name = Rect::from_min_size(inner.min, vec2(inner.width(), 18.0));
    text(&ui.painter().with_clip_rect(name), name.left_center(), Align2::LEFT_CENTER, &item.name, STRONG, theme.ink[0]);
    let what = match item.kind {
        ItemKind::Module => "Module".to_string(),
        ItemKind::Preset => format!("Preset for {}", item.note),
        ItemKind::Group => format!("Group of {}", item.note),
        ItemKind::Sample => format!("Sample in {}", item.note),
        ItemKind::SoundFont => format!("SoundFont file in {}", item.note),
        ItemKind::Project => format!("Project in {}", item.note),
    };
    let line = pos2(inner.left(), inner.top() + 28.0);
    text(ui.painter(), line, Align2::LEFT_CENTER, &what, BODY, theme.ink[1]);

    let wave = Rect::from_min_size(pos2(inner.left(), inner.top() + 40.0), vec2(inner.width(), 40.0));
    if item.kind == ItemKind::Sample {
        theme::well(ui.painter(), wave, 4.0, theme.well, theme);
        if let Some(heard) = app.browser.heard.as_ref().filter(|heard| heard.path == item.path) {
            let sound = &heard.sound;
            let length = format!("{:.2} s", sound.frames() as f64 / sound.rate);
            text(ui.painter(), pos2(inner.right(), line.y), Align2::RIGHT_CENTER, &length, MONO, theme.ink[1]);
            let lane = Lane { rect: wave.shrink(2.0), frames: (0, sound.frames()) };
            let painter = ui.painter().with_clip_rect(wave);
            (0..sound.channels as usize).for_each(|side| lane.wave(&painter, sound, &heard.peaks, side, theme.sel));
            if let Some(at) = playing_at {
                painter.vline(lane.x(at), wave.y_range(), Stroke::new(1.5, theme.accent));
            }
        }
        let play = Rect::from_min_size(pos2(inner.left(), wave.bottom() + 6.0), vec2(52.0, 24.0));
        let label = if playing_at.is_some() { "Stop" } else { "Play" };
        if theme::button(ui, Id::unique("browser play"), play, label, playing_at.is_some(), theme).clicked() {
            actions.push(Action::ChooseItem(Box::new(item.clone())));
        }
        let in_time = app.settings().preview_in_time;
        let switch = Rect::from_min_max(play.right_top() + vec2(6.0, 0.0), pos2(inner.right(), play.bottom()));
        if theme::button(ui, Id::unique("browser in time"), switch, "In time with the song", in_time, theme).clicked() {
            actions.push(Action::SetPreviewInTime(!in_time));
        }
    }

    let tags = Rect::from_min_size(pos2(inner.left(), wave.bottom() + 36.0), vec2(inner.width(), 26.0));
    let caption = text(ui.painter(), tags.left_center(), Align2::LEFT_CENTER, "Tags", BODY, theme.ink[1]);
    let field = tags.with_min_x(caption.right() + 8.0);
    let now = app.tags_of(item).join(", ");
    if let Some(typed) = theme::text_field(ui, Id::unique(("browser tags", item.key())), field, &now, editing) {
        actions.push(Action::SetTags { key: item.key(), tags: typed });
    }
    if now.is_empty() && editing.is_none() {
        let hint = "warm, wide: with commas between";
        text(ui.painter(), field.left_center() + vec2(8.0, 0.0), Align2::LEFT_CENTER, hint, BODY, theme.ink[3]);
    }

    let put = Rect::from_min_size(pos2(inner.left(), tags.bottom() + 8.0), vec2(inner.width(), 26.0));
    if theme::button(ui, Id::unique("browser use"), put, use_label(item.kind), false, theme).clicked() {
        actions.push(Action::UseItem { item: Box::new(item.clone()), on: anywhere });
        actions.push(Action::StopPreview);
    }
}

/// A frame round something a dragged item of the browser can be dropped on, while one is over it.
pub fn drop_frame(painter: &egui::Painter, rect: Rect, radius: f32, colour: Color32) {
    painter.rect_stroke(rect, radius, Stroke::new(2.0, colour), egui::StrokeKind::Outside);
}
