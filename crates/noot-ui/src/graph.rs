//! The module editor: boxes on a floor, joined by links, with every setting of the selected
//! one beside it.

use crate::theme::{self, BODY, CAPS, MONO, SMALL, STRONG, Surfaces, Theme, Turn, mix, text};
use egui::epaint::{CubicBezierShape, Shadow};
use egui::{Align2, Color32, Id, Pos2, Rect, Scene, Sense, Stroke, StrokeKind, TextEdit, Ui, UiBuilder, pos2, vec2};
use noot_app::{
    ADD_PAGES, Action, App, CLIP_PLAYER, CONTROL_MULTIPLIER, ClipLength, Flag, Item, ItemKind, LENGTHS, LINK_CEILING,
    LINK_GATE_LEVEL, LINK_GATE_RELEASE, LINK_MAKEUP, LINK_PAN, LINK_RATIO, LINK_THRESHOLD, MODULE_GROUPS,
    MODULE_VOLUME, Purpose, Selected, Target, can_be_in_beats, from_knob, group_of, is_plugin, module_key,
    nearest_length, show_value, to_knob, whole_range,
};
use noot_doc::{Control, Curve, Document, Dynamics, Gate, Group, LinkKind, Module, ParamRef, Plays};
use noot_module_api::{Param, Part, clip, group, part};

pub struct State {
    /// The part of the floor that the whole editor shows, the panel beside the floor included.
    /// `Rect::ZERO` shows every module.
    pub view: Rect,
    /// The module a new link is being pulled out of and which of its outputs, where the
    /// pointer has taken it, and whether it is a note link.
    wire: Option<(noot_doc::Id, usize, Pos2, bool)>,
    /// A modulator that was let go of on a module, beside its knobs, that module, and where
    /// on the screen: the settings of the module are listed there until one is chosen.
    settings: Option<(noot_doc::Id, noot_doc::Id, Pos2)>,
    /// What was typed to filter the list of modules that can be added.
    add_filter: String,
    /// That list was open in the last frame.
    add_open: bool,
}

impl Default for State {
    fn default() -> Self {
        Self { view: Rect::ZERO, wire: None, settings: None, add_filter: String::new(), add_open: false }
    }
}

pub const BOX: egui::Vec2 = vec2(164.0, 103.0);
const HEAD: f32 = 25.0;
const FOOT: f32 = 18.0;
/// How far down the side of a box its note ports are: under the names of its knobs.
const NOTE_PORT: f32 = 82.0;
/// How far apart the ports of a module are that has a row of them down its edge.
const PORT_GAP: f32 = 13.0;
/// Where the two ways round of an effects loop are, from the middle of the bottom edge of its
/// box: the main way to the right and the way of the dry sound to the left. Each is a pair,
/// the way out to the effects and the way back, this far to each side of its middle and just
/// under the words in the foot.
const FX_WAYS: [f32; 2] = [42.0, -42.0];
const FX_PAIR: egui::Vec2 = vec2(26.0, 2.0);
const PANEL: f32 = 380.0;
/// Below this zoom the small print cannot be read, so a module is drawn as its box and name only.
const FULL_DETAIL: f32 = 0.6;

/// How far the frame of an open group is from what is in it, and how tall the strip with its
/// name is, above them.
/// Under this name the editor keeps which group was clicked last, where and when.
const BOX_CLICKED: &str = "group clicked";
const FRAME: f32 = 14.0;
const TAB: f32 = 22.0;
/// How far the right side of the frame is from what is in it: there is room for the links
/// that go to the connector of the output.
const OUT_ROOM: f32 = 60.0;
/// The radius of the connector that is the output of a group.
const CONNECTOR: f32 = 7.0;

/// Where the output of a group is: a connector in the middle of the right side of its frame.
fn connector(app: &App, group: &Group) -> Pos2 {
    let frame = frame_of(app, app.doc(), group);
    pos2(frame.right(), (frame.top() + TAB + frame.bottom()) / 2.0)
}

/// The group whose output a module is, for the module that is one.
fn out_of<'a>(app: &'a App, module: &Module) -> Option<&'a Group> {
    module.group.filter(|_| module.kind == noot_app::GROUP_OUT).and_then(|group| app.doc().group(group))
}

/// The box of a module. It is taller where a row of ports down its side needs the room.
/// The output of a group is no box: it has the place of its connector.
fn rect_of(app: &App, module: &Module) -> Rect {
    if let Some(group) = out_of(app, module) {
        return Rect::from_center_size(connector(app, group), vec2(2.0 * CONNECTOR, 2.0 * CONNECTOR));
    }
    // A module whose sound is drawn is as large as it was made.
    if app.has_picture(&module.kind) {
        let size = match module.size {
            [0.0, 0.0] => crate::visual::new_size(&module.kind),
            [wide, tall] => vec2(wide, tall),
        };
        return Rect::from_min_size(pos2(module.pos[0], module.pos[1]), size);
    }
    let ports = app.descriptor(&module.kind).map_or(0, |d| d.inputs.as_slice().len().max(d.outputs.as_slice().len()));
    let tall = HEAD + FOOT + 3.0 + ports as f32 * PORT_GAP;
    Rect::from_min_size(pos2(module.pos[0], module.pos[1]), vec2(BOX.x, BOX.y.max(tall)))
}

/// The box that stands for everything in a group while it is shut. It is at the top left
/// of the modules in it, so that it is where they are when the group opens.
fn group_box(doc: &Document, group: &Group) -> Rect {
    let boxes = doc.inside(group.id).filter(|m| m.kind != noot_app::GROUP_OUT);
    let corner = boxes.map(|m| m.pos).reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1])]);
    let [x, y] = corner.unwrap_or(group.pos);
    Rect::from_min_size(pos2(x, y), BOX)
}

/// The frame of an open group: around the modules in it, and the groups in it as they are
/// shown. Its output is on the frame, and not in it.
fn frame_of(app: &App, doc: &Document, group: &Group) -> Rect {
    let boxes = doc.modules.iter().filter(|m| m.group == Some(group.id) && m.kind != noot_app::GROUP_OUT);
    let modules = boxes.map(|m| rect_of(app, m));
    let inner = doc.groups.iter().filter(|inner| inner.parent == Some(group.id));
    let groups =
        inner.map(|inner| if app.is_open(inner.id) { frame_of(app, doc, inner) } else { group_box(doc, inner) });
    let around = modules.chain(groups).reduce(|a, b| a.union(b)).unwrap_or(group_box(doc, group));
    Rect::from_min_max(around.min - vec2(FRAME, FRAME + TAB), around.max + vec2(OUT_ROOM, FRAME))
}

/// The colour of a group: that of the first module in it.
fn group_colour(doc: &Document, group: &Group) -> Color32 {
    doc.members(group.id).next().map_or(Color32::GRAY, |module| theme::colour(module.colour))
}

/// Where the links to an input of a module end. Its first input is in the middle of the left
/// edge, and the ones after it are above that, under the head.
/// More than two inputs are in a row down the edge. The return of an effects loop is on the
/// bottom edge, beside its send.
fn input(app: &App, module: &Module, port: usize) -> Pos2 {
    let rect = rect_of(app, module);
    if module.kind == noot_app::GROUP_OUT {
        return rect.center();
    }
    if let Some(way) = noot_app::LOOP_RETURNS.iter().position(|back| module.kind == noot_app::LOOP && port == *back) {
        return rect.center_bottom() + vec2(FX_WAYS[way] + FX_PAIR.x, FX_PAIR.y);
    }
    if app.has_picture(&module.kind) {
        return rect.left_center();
    }
    match (app.descriptor(&module.kind).map_or(0, |d| d.inputs.as_slice().len()), port) {
        (..=2, 0) => rect.left_top() + vec2(0.0, BOX.y / 2.0),
        (..=2, _) => rect.left_top() + vec2(0.0, HEAD + 8.0),
        _ => rect.left_top() + vec2(0.0, HEAD + 8.0 + port as f32 * PORT_GAP),
    }
}

/// Where the links from an output of a module start: the middle of its right edge, or a row
/// down the edge for a module that has more outputs than one.
fn output(app: &App, module: &Module, port: usize) -> Pos2 {
    let rect = rect_of(app, module);
    if module.kind == noot_app::GROUP_OUT {
        return rect.center();
    }
    if let Some(way) = noot_app::LOOP_SENDS.iter().position(|send| module.kind == noot_app::LOOP && port == *send) {
        return rect.center_bottom() + vec2(FX_WAYS[way] - FX_PAIR.x, FX_PAIR.y);
    }
    match app.descriptor(&module.kind).map_or(0, |d| d.outputs.as_slice().len()) {
        ..=1 => rect.right_center(),
        _ => rect.right_top() + vec2(0.0, HEAD + 8.0 + port as f32 * PORT_GAP),
    }
}

/// Where the note links that lead to a module end, and where the ones it has start.
fn note_input(app: &App, module: &Module) -> Pos2 {
    let ports = app.descriptor(&module.kind).map_or(0, |d| d.inputs.as_slice().len());
    rect_of(app, module).left_top() + vec2(0.0, below(ports))
}

fn note_output(app: &App, module: &Module) -> Pos2 {
    let ports = app.descriptor(&module.kind).map_or(0, |d| d.outputs.as_slice().len());
    rect_of(app, module).right_top() + vec2(0.0, below(ports))
}

/// Where a note port goes: in its usual place, or under a row of ports that reaches down to it.
fn below(ports: usize) -> f32 {
    NOTE_PORT.max(HEAD + 8.0 + ports as f32 * PORT_GAP)
}

/// The knobs on a module's box: the number of each parameter that has one, what it is, and
/// the middle of its knob.
fn knobs_on(app: &App, module: &Module) -> Vec<(usize, &'static Param, Pos2)> {
    // A picture has the room of the knobs.
    if app.has_picture(&module.kind) {
        return Vec::new();
    }
    let rect = rect_of(app, module);
    let params = app.descriptor(&module.kind).map_or(&[][..], |d| d.params.as_slice());
    let knobs: Vec<(usize, &Param)> = module.small.iter().filter_map(|p| Some((*p, params.get(*p)?))).collect();
    // An output that says how late the sound leaves it does so in the place of one more knob.
    let made_up = app.latency_made_up().is_some() && module.kind == noot_app::OUT;
    // A module whose wave is drawn has it on its box too, in the place of a first knob.
    let wave = has_wave(app, module) as usize;
    let each = rect.width() / (knobs.len() + made_up as usize + wave).max(1) as f32;
    let centre = |i: usize| pos2(rect.left() + each * ((i + wave) as f32 + 0.5), rect.top() + HEAD + 22.0);
    knobs.into_iter().enumerate().map(|(i, (index, param))| (index, param, centre(i))).collect()
}

/// How many of the readings of what a module puts out are drawn on its box.
const BOX_WAVE: usize = 120;

/// The full view of the module draws what it puts out, as it moves.
fn has_wave(app: &App, module: &Module) -> bool {
    app.view_parts(&module.kind).iter().any(|part| part.kind == part::WAVE)
}

/// Where a control link ends: on the bottom edge of the box, under the knob it moves. A
/// setting with no knob on the box has the right end of the edge, which is under no knob.
fn under_the_knob(app: &App, module: &Module, param: usize) -> Pos2 {
    let rect = rect_of(app, module);
    let knob = knobs_on(app, module).into_iter().find(|(index, ..)| *index == param);
    pos2(knob.map_or(rect.right() - 12.0, |(.., centre)| centre.x), rect.bottom())
}

/// The area that holds every module, with room around it.
pub fn bounds(app: &App, doc: &Document) -> Rect {
    doc.modules.iter().map(|m| rect_of(app, m)).reduce(|a, b| a.union(b)).unwrap_or(Rect::ZERO).expand(60.0)
}

pub fn tools(ui: &Ui, app: &mut App, theme: &Theme, tools: Rect) {
    let x = crate::heading(ui, theme, tools, "Module editor");
    // The same modules, as boxes joined by links or as the channels of a mixing desk.
    let views = ["Graph", "Mixer"];
    if let Some(view) =
        theme::segmented(ui, pos2(x + 16.0, tools.center().y - 13.0), &views, app.view.mixer as usize, theme)
    {
        app.run(Action::ShowMixer(view == 1));
    }
    let x = x + 16.0 + theme::segmented_width(ui.painter(), &views);
    if app.view.mixer {
        let note =
            format!("{} strips - the same modules as the graph, drawn as a mixing desk", app.doc().modules.len());
        let at = tools.right_center() - vec2(12.0, 0.0);
        text(ui.painter(), at, Align2::RIGHT_CENTER, &note, BODY, theme.ink[1]);
        return;
    }
    let add = Rect::from_min_size(pos2(x + 16.0, tools.center().y - 12.0), vec2(108.0, 24.0));
    let button = theme::button(ui, Id::unique("add module"), add, "+ Add module", app.view.adding, theme);
    if crate::tip(app, button, &Action::TurnAddPage(1)).clicked() {
        app.run(Action::ShowAdd(!app.view.adding));
    }
    let full = Rect::from_min_size(pos2(add.right() + 8.0, add.top()), vec2(84.0, 24.0));
    let button = theme::button(ui, Id::unique("full view"), full, "Full view", app.view.full_view, theme);
    if crate::tip(app, button, &Action::ToggleFullView).clicked() {
        app.run(Action::ToggleFullView);
    }
    let group = Rect::from_min_size(pos2(full.right() + 8.0, add.top()), vec2(64.0, 24.0));
    let button = theme::button(ui, Id::unique("group"), group, "Group", false, theme);
    if crate::tip(app, button, &Action::GroupSelected).clicked() {
        app.run(Action::GroupSelected);
    }
    if let Some(ms) = app.latency_made_up() {
        let note = format!("Timing lined up automatically ({ms:.1} ms)");
        text(ui.painter(), group.right_center() + vec2(14.0, 0.0), Align2::LEFT_CENTER, &note, BODY, theme.ink[1]);
    }
    // The output of a group is part of its group, and is not counted.
    let modules = app.doc().modules.iter().filter(|module| module.kind != noot_app::GROUP_OUT).count();
    let mut note = format!("{modules} modules - {} links", app.doc().links.len());
    if !app.doc().groups.is_empty() {
        note += &format!(" - {} groups", app.doc().groups.len());
    }
    let at = tools.right_center() - vec2(12.0, 0.0);
    text(ui.painter(), at, Align2::RIGHT_CENTER, &note, MONO.size(12.0), theme.ink[1]);
}

pub fn show(
    ui: &mut Ui,
    app: &mut App,
    theme: &Theme,
    surfaces: &Surfaces,
    state: &mut State,
    editing: &mut Option<(Id, String)>,
) {
    let body = ui.max_rect();
    // In full-screen editing the floor has the whole editor.
    let beside = app.view.full_view
        && !app.view.full_screen
        && matches!(app.view.selected, Selected::Module(_) | Selected::Link(_) | Selected::Group(_));
    let floor = if beside { body.with_max_x(body.right() - PANEL) } else { body };
    ui.scope_builder(UiBuilder::new().max_rect(floor), |ui| {
        ui.set_clip_rect(floor);
        match app.view.voice {
            Some(_) => crate::voice::page(ui, app, theme),
            None => show_floor(ui, app, theme, surfaces, state, body.size()),
        }
    });
    if beside {
        let panel = body.with_min_x(floor.right());
        ui.painter().rect_filled(panel, 0.0, theme.m[1]);
        ui.painter().vline(panel.left() + 0.5, panel.y_range(), Stroke::new(1.0, theme.m[4]));
        match app.view.selected {
            Selected::Module(id) => module_panel(ui, app, theme, editing, id, panel),
            Selected::Link(id) => link_panel(ui, app, theme, id, panel),
            Selected::Group(id) => group_panel(ui, app, theme, editing, id, panel),
            _ => {}
        }
    }
    if app.view.adding {
        let free = free_place(app, state, body);
        let (at, bottom) = (floor.left_top() + vec2(150.0, 4.0), ui.ctx().content_rect().bottom() - 8.0);
        add_list(ui, app, theme, at, bottom, free, state);
    } else {
        state.add_filter.clear();
    }
    state.add_open = app.view.adding;
    settings_list(ui, app, theme, state);
}

/// Where a new module goes: the middle of the floor as it is in view, and not on top of a
/// module that was put there before. `body` is where the module editor is drawn.
pub fn free_place(app: &App, state: &State, body: Rect) -> Pos2 {
    if state.view == Rect::ZERO {
        // The floor has not been looked at yet: beside what is there.
        let all = bounds(app, app.doc());
        return pos2(all.right(), all.center().y - BOX.y / 2.0);
    }
    // In full-screen editing the floor has the whole editor.
    let beside = app.view.full_view
        && !app.view.full_screen
        && matches!(app.view.selected, Selected::Module(_) | Selected::Link(_) | Selected::Group(_));
    let floor = if beside { body.with_max_x(body.right() - PANEL) } else { body };
    let zoom = body.width() / state.view.width();
    let mut free = state.view.min + (floor.center() - body.min) / zoom - BOX / 2.0;
    while app.doc().modules.iter().any(|m| m.pos == [free.x, free.y]) {
        free += vec2(24.0, 24.0);
    }
    free
}

/// The modules that can be added, as a list over the floor: one page of `ADD_PAGES` at a
/// time, with a button for each page over it. While something is typed in `filter`, it
/// lists instead the modules of every page that have that in their name, in any case. It
/// ends at `bottom` at the latest, and scrolls where it is longer than that.
fn add_list(ui: &Ui, app: &mut App, theme: &Theme, at: Pos2, bottom: f32, new_module_at: Pos2, state: &mut State) {
    let (opened, filter) = (!state.add_open, &mut state.add_filter);
    // The groups on each page of built-in modules, with a list for each column: the inputs,
    // the effects with what sound leaves by, and what moves settings. No column is so long
    // that its page has to scroll in a window of 1280 by 720.
    const PAGES: [&[&[u32]]; 4] = [
        &[&[group::SYNTH], &[group::DRUMS], &[group::SAMPLE_BASED], &[group::SOURCE, group::VOICE]],
        &[
            &[group::DYNAMICS, group::EQ_AND_FILTER, group::DELAY_AND_REVERB],
            &[group::DRIVE, group::MODULATION],
            &[group::LIVE, group::NOTES],
            &[group::UTILITY, group::OUTPUT],
        ],
        &[&[group::MODULATOR]],
        &[&[group::VISUALIZER]],
    ];
    const COLUMNS: usize = 4;
    const WIDE: f32 = 180.0;
    const ROW: f32 = 24.0;
    /// The height of the part with the buttons of the pages and the filter.
    const BAR: f32 = 62.0;
    /// How far down a column the plugins go before the next column starts.
    const PLUGINS_DOWN: usize = 16;
    // A row is a heading, or the id and the name of a module.
    type Row = (Option<String>, String);

    // Every kind that can be added, in the order of the names, with its group. A plugin has none.
    let mut kinds: Vec<(Row, Option<u32>)> = Vec::new();
    for kind in app.kinds_to_add() {
        let (id, name) = (kind.descriptor.id.as_str(), kind.descriptor.name.as_str());
        kinds.push((
            (Some(id.to_string()), name.to_string()),
            (!is_plugin(id)).then(|| MODULE_GROUPS[group_of(kind)].0),
        ));
    }
    kinds.sort_by_key(|((_, name), _)| name.to_lowercase());
    let of_group = |group: Option<u32>| kinds.iter().filter(move |(_, of)| *of == group).map(|(row, _)| row.clone());
    let column = |groups: &&[u32]| {
        let mut rows: Vec<Row> = Vec::new();
        for (group, heading) in MODULE_GROUPS.iter().filter(|(group, _)| groups.contains(group)) {
            if of_group(Some(*group)).next().is_some() {
                rows.push((None, heading.to_uppercase()));
            }
            rows.extend(of_group(Some(*group)));
        }
        rows
    };
    let mut pages: Vec<Vec<Vec<Row>>> = PAGES.iter().map(|page| page.iter().map(column).collect()).collect();
    let tallest = pages.iter().flatten().map(Vec::len).max().unwrap_or(0);
    let plugins: Vec<Row> = of_group(None).collect();
    let down = plugins.len().div_ceil(COLUMNS).max(PLUGINS_DOWN);
    pages.push(plugins.chunks(down).map(<[Row]>::to_vec).collect());
    // The favourites of each of those pages, under the name of the page.
    let is_favourite = |app: &App, kind: &str| app.settings().favourites.contains(&module_key(kind));
    let mut favourites: Vec<Vec<Row>> = Vec::new();
    for (page, name) in pages.iter().zip(&ADD_PAGES[1..]) {
        let liked = |(kind, _): &&Row| kind.as_deref().is_some_and(|kind| is_favourite(app, kind));
        let mut rows: Vec<Row> = page.iter().flatten().filter(liked).cloned().collect();
        if !rows.is_empty() {
            rows.insert(0, (None, name.to_uppercase()));
            favourites.push(rows);
        }
    }
    let wanted = filter.trim().to_lowercase();
    let mut found: Vec<Row> = Vec::new();
    for (page, name) in pages.iter().zip(&ADD_PAGES[1..]) {
        let named = |(kind, module): &&Row| kind.is_some() && module.to_lowercase().contains(&wanted);
        let mut rows = page.iter().flatten().filter(named).cloned().peekable();
        if rows.peek().is_some() {
            found.push((None, name.to_uppercase()));
            found.extend(rows);
        }
    }
    pages.insert(0, favourites);

    let page = app.view.add_page;
    let columns = if wanted.is_empty() {
        pages.swap_remove(page)
    } else {
        let down = found.len().div_ceil(COLUMNS).max(PLUGINS_DOWN);
        found.chunks(down).map(<[Row]>::to_vec).collect()
    };
    let nothing: &[&str] = match page {
        _ if !columns.is_empty() => &[],
        _ if !wanted.is_empty() => &["No module has that in its name."],
        0 => &[
            "No module is a favourite yet.",
            "To make one a favourite, click the star beside its name on another page.",
        ],
        _ if app.looking_for_plugins() => &["Looking for plugins ..."],
        _ => &["No plugins were found.", "The Settings tab says where they are looked for."],
    };
    let longest = columns.iter().map(Vec::len).max().unwrap_or(0);
    egui::Area::new(Id::unique("add list")).order(egui::Order::Foreground).fixed_pos(at).show(ui.ctx(), |ui| {
        // The list is as tall on every page of built-in modules, so that it does not jump.
        let all = vec2(WIDE * COLUMNS as f32 + 8.0, BAR + longest.max(tallest) as f32 * ROW + 8.0);
        let list = Rect::from_min_size(at, vec2(all.x, all.y.min(bottom - at.y)));
        ui.allocate_rect(list, Sense::hover());
        ui.painter().add(Shadow { offset: [0, 3], blur: 10, spread: 0, color: theme.lo }.as_shape(list, 7.0));
        ui.painter().rect(list, 7.0, theme.m[0], Stroke::new(1.0, theme.m[4]), StrokeKind::Inside);
        let mut take_keyboard = opened;
        if let Some(to) = theme::segmented(ui, at + vec2(5.0, 5.0), &ADD_PAGES, page, theme) {
            take_keyboard = true;
            filter.clear();
            app.run(Action::TurnAddPage(to as i32 - page as i32));
        }
        let keys = ["modules.add", "modules.add_back"].map(|command| crate::key_of(app, command));
        if keys.iter().all(|key| !key.is_empty()) {
            let hint = format!("{} next page - {} page before", keys[0], keys[1]);
            let at = pos2(list.right() - 10.0, list.top() + 18.0);
            text(ui.painter(), at, Align2::RIGHT_CENTER, &hint, SMALL, theme.ink[2]);
        }
        let field = Rect::from_min_size(list.left_top() + vec2(8.0, 34.0), vec2(300.0, 22.0));
        let words = ui.put(field, TextEdit::singleline(filter).hint_text("Filter by name"));
        if words.changed() {
            // The list above was made before the field was read.
            ui.ctx().request_repaint();
        }
        // What is typed goes here without a click on it first.
        if take_keyboard {
            words.request_focus();
        }
        // While a field has the keyboard the program runs no commands: those of the list are
        // run from here. Not in the frame it opens in, whose key opened it.
        if words.has_focus() {
            let keep = egui::EventFilter { tab: true, escape: true, horizontal_arrows: true, vertical_arrows: true };
            ui.memory_mut(|memory| memory.set_focus_lock_filter(words.id, keep));
            if !opened {
                list_keys(ui, app);
            }
        }
        for (n, line) in nothing.iter().enumerate() {
            let at = list.left_top() + vec2(12.0, BAR + 16.0 + n as f32 * 18.0);
            text(ui.painter(), at, Align2::LEFT_CENTER, line, BODY, theme.ink[1]);
        }
        let rows = list.with_min_y(list.top() + BAR);
        crate::scrolled(ui, rows, ADD_PAGES[page], longest as f32 * ROW + 8.0, |ui, origin| {
            for (c, rows) in columns.into_iter().enumerate() {
                for (i, (kind, name)) in rows.into_iter().enumerate() {
                    let row = Rect::from_min_size(
                        origin + vec2(4.0 + c as f32 * WIDE, 4.0 + i as f32 * ROW),
                        vec2(WIDE, 22.0),
                    );
                    let Some(kind) = kind else {
                        let at = row.left_bottom() + vec2(8.0, -6.0);
                        text(ui.painter(), at, Align2::LEFT_CENTER, &name, CAPS, theme.ink[2]);
                        continue;
                    };
                    let response = ui.interact(row, Id::unique(("add", page, c, i)), Sense::click());
                    if response.hovered() {
                        ui.painter().rect_filled(row, 5.0, theme.sel2);
                    }
                    let mark = Rect::from_center_size(row.left_center() + vec2(14.0, 0.0), vec2(20.0, 20.0));
                    let favourite = is_favourite(app, &kind);
                    crate::browser::star(ui.painter(), mark.center(), favourite, theme);
                    let named = row.with_min_x(mark.right() + 2.0);
                    let painter = ui.painter().with_clip_rect(named.intersect(ui.clip_rect()));
                    text(&painter, named.left_center(), Align2::LEFT_CENTER, &name, BODY, theme.ink[0]);
                    if ui.interact(mark, Id::unique(("add star", page, c, i)), Sense::click()).clicked() {
                        app.run(Action::SetFavourite { key: module_key(&kind), on: !favourite });
                    } else if response.clicked() {
                        app.run(Action::AddModule { kind, pos: [new_module_at.x, new_module_at.y] });
                    }
                }
            }
        });
    });
}

fn list_keys(ui: &Ui, app: &mut App) {
    for event in ui.input(|i| i.events.clone()) {
        let egui::Event::Key { key, pressed: true, modifiers, .. } = event else { continue };
        let pressed = crate::keys::combo(modifiers, key);
        if key == egui::Key::Escape {
            app.run(Action::ShowAdd(false));
        } else if pressed == crate::key_of(app, "modules.add") {
            app.run(Action::TurnAddPage(1));
        } else if pressed == crate::key_of(app, "modules.add_back") {
            app.run(Action::TurnAddPage(-1));
        }
    }
}

/// A link's curve from an output to an input. Returns the middle of it, where its handle goes.
/// `below` says which of its two ends is on the bottom edge of a box: there it goes downwards.
fn wire(painter: &egui::Painter, from: Pos2, to: Pos2, below: [bool; 2], colour: Color32, theme: &Theme) -> Pos2 {
    let reach = ((to.x - from.x) / 2.0).abs().max(40.0);
    let away = |below: bool, side: f32| if below { vec2(0.0, 60.0) } else { vec2(side * reach, 0.0) };
    let points = [from, from + away(below[0], 1.0), to + away(below[1], -1.0), to];
    let curve = CubicBezierShape::from_points_stroke(points, false, Color32::TRANSPARENT, Stroke::new(2.5, colour));
    let handle = curve.sample(0.5);
    painter.add(curve);
    painter.circle(handle, 4.5, theme.m[0], Stroke::new(2.0, colour));
    handle
}

/// A control link's dashed curve, from an output to the bottom edge of the box it goes to.
/// Returns the middle of it, where its handle goes.
fn control_wire(painter: &egui::Painter, from: Pos2, to: Pos2, colour: Color32, theme: &Theme) -> Pos2 {
    let points = [from, from + vec2(60.0, 0.0), to + vec2(0.0, 60.0), to];
    let curve = CubicBezierShape::from_points_stroke(points, false, Color32::TRANSPARENT, Stroke::NONE);
    let handle = curve.sample(0.5);
    painter.extend(egui::Shape::dashed_line(&curve.flatten(Some(0.5)), Stroke::new(2.0, colour), 7.0, 4.0));
    painter.circle(handle, 4.5, theme.m[0], Stroke::new(2.0, colour));
    handle
}

fn show_floor(ui: &mut Ui, app: &mut App, theme: &Theme, surfaces: &Surfaces, state: &mut State, whole: egui::Vec2) {
    let area = ui.max_rect();
    surfaces.dotted(ui.painter(), area, theme);
    theme::gradient(ui.painter(), area.with_max_y(area.top() + 5.0), 0.0, theme.lo, Color32::TRANSPARENT);
    // An edit makes a new document, so this one stays as it is while the frame is drawn.
    let doc = app.doc().clone();
    if state.view == Rect::ZERO {
        // Every module in view, none larger than life, and none where the panel opens.
        let all = bounds(app, &doc);
        let clear = vec2(whole.x - if app.view.full_view { PANEL } else { 0.0 }, whole.y);
        let zoom = (clear.x / all.width()).min(clear.y / all.height()).min(1.0);
        state.view = Rect::from_min_size(all.center() - clear / zoom / 2.0, whole / zoom);
    }
    let selected = app.view.selected;
    let mut actions = Vec::new();
    // The view is kept in the shape of the whole editor, so that the floor neither moves nor
    // changes size when the panel beside it opens.
    let zoom = whole.x / state.view.width();
    let mut view = Rect::from_min_size(state.view.min, area.size() / zoom);
    let scene = Scene::new().zoom_range(0.05..=2.0).show(ui, &mut view, |ui| {
        let in_view = ui.clip_rect();
        let zoom = ui.ctx().layer_transform_to_global(ui.layer_id()).map_or(1.0, |t| t.scaling);
        for link in &doc.links {
            let (Some(from), Some(to)) = (doc.module(link.from), doc.module(link.to)) else { continue };
            let (control, notes) = (link.kind == LinkKind::Control, link.kind == LinkKind::Note);
            // The box of a shut group stands for the modules in it, and what links two of
            // them is inside the box.
            let shut = |module: &Module| app.shut_around(module.id).and_then(|id| doc.group(id));
            let (shut_from, shut_to) = (shut(from), shut(to));
            if shut_from.is_some() && shut_from.map(|group| group.id) == shut_to.map(|group| group.id) {
                continue;
            }
            // The way out to the effects and the way back of an effects loop are under its box.
            let under = |module: &Module, shut: Option<&Group>, port: usize, pair: [usize; 2]| {
                link.kind == LinkKind::Audio && shut.is_none() && module.kind == noot_app::LOOP && pair.contains(&port)
            };
            let below = [
                under(from, shut_from, link.from_port, noot_app::LOOP_SENDS),
                under(to, shut_to, link.to_port, noot_app::LOOP_RETURNS),
            ];
            let (from, to) = match link.kind {
                LinkKind::Control => (output(app, from, link.from_port), under_the_knob(app, to, link.to_port)),
                LinkKind::Note => (note_output(app, from), note_input(app, to)),
                LinkKind::Audio => (output(app, from, link.from_port), input(app, to, link.to_port)),
            };
            let from = shut_from.map_or(from, |group| group_box(&doc, group).right_center());
            let to = shut_to.map_or(to, |group| group_box(&doc, group).left_center());
            if !in_view.intersects(Rect::from_two_pos(from, to).expand(60.0)) {
                continue;
            }
            let chosen = selected == Selected::Link(link.id);
            let colour = match link.kind {
                _ if chosen => theme.sel,
                LinkKind::Control => theme.control,
                LinkKind::Note => theme.note,
                LinkKind::Audio => theme.audio,
            };
            // A link that lets nothing through is dimmed, so that it is easy to see why.
            let shut = link.gate.is_some() && app.gate_shut(link.id);
            let colour = if link.muted || shut { colour.gamma_multiply(0.35) } else { colour };
            let handle = match control {
                true => control_wire(ui.painter(), from, to, colour, theme),
                false => wire(ui.painter(), from, to, below, colour, theme),
            };
            let on_handle = Rect::from_center_size(handle, vec2(18.0, 18.0));
            if ui.interact(on_handle, ui.scope_id().with(("link", link.id)), Sense::click()).clicked() {
                actions.push(Action::Select(Selected::Link(link.id)));
            }
            if zoom >= FULL_DETAIL && link.volume != 0.0 && !control && !notes {
                let level =
                    if link.volume <= noot_doc::SILENT { "-inf dB".into() } else { format!("{:+.1} dB", link.volume) };
                text(
                    ui.painter(),
                    handle - vec2(0.0, 13.0),
                    Align2::CENTER_CENTER,
                    &level,
                    MONO.size(9.5),
                    theme.ink[1],
                );
            }
            // A small mark for each option that is switched on.
            let marks = [
                link.muted.then_some("MUTED"),
                link.gate.map(|_| if shut { "SHUT" } else { "GATE" }),
                link.dynamics.map(|dynamics| match dynamics {
                    Dynamics::Limiter { .. } => "LIMIT",
                    Dynamics::Compressor { .. } => "COMP",
                }),
            ];
            let marks = marks.into_iter().flatten().collect::<Vec<_>>().join(" ");
            if zoom >= FULL_DETAIL && !marks.is_empty() {
                let at = handle + vec2(0.0, 13.0);
                // On a patch of the floor, so that a steep wire does not run through the words.
                let patch = vec2(theme::width(ui.painter(), &marks, CAPS.size(8.0)) + 6.0, 11.0);
                ui.painter().rect_filled(Rect::from_center_size(at, patch), 3.0, theme.well2);
                text(ui.painter(), at, Align2::CENTER_CENTER, &marks, CAPS.size(8.0), theme.ink[1]);
            }
        }
        // The groups that can be seen: those that are in no shut group. The frames of the
        // open ones are under the boxes, the outer ones first.
        let seen = |group: &&Group| doc.groups_from(group.parent).iter().all(|id| app.is_open(*id));
        let mut frames: Vec<&Group> = doc.groups.iter().filter(seen).filter(|group| app.is_open(group.id)).collect();
        frames.sort_by_key(|group| doc.groups_from(group.parent).len());
        for group in frames {
            let chosen = selected == Selected::Group(group.id) || app.view.also.contains(&group.id);
            group_frame(ui, app, theme, &doc, group, chosen, &mut actions);
        }
        for module in &doc.modules {
            if app.shut_around(module.id).is_none() && in_view.intersects(rect_of(app, module).expand(8.0)) {
                let chosen = selected == Selected::Module(module.id) || app.view.also.contains(&module.id);
                module_box(ui, app, theme, &doc, module, zoom, chosen, &mut state.wire, &mut actions);
            }
        }
        for group in doc.groups.iter().filter(seen).filter(|group| !app.is_open(group.id)) {
            let chosen = selected == Selected::Group(group.id) || app.view.also.contains(&group.id);
            shut_group(ui, app, theme, &doc, group, zoom, chosen, &mut actions);
        }
        // A click on the box of a group opens the group. For a moment after it, a second
        // click at the same place is taken here, as the second click of a double click on
        // the group, and not by a module or a knob that the box hid.
        let clicked: Option<(noot_doc::Id, Rect, f64)> = ui.data(|data| data.get_temp(Id::unique(BOX_CLICKED)));
        if let Some((id, on, at)) = clicked
            && ui.input(|i| i.time) - at < 0.4
            && ui.interact(on, ui.scope_id().with("group again"), Sense::click()).clicked()
        {
            actions.push(Action::KeepOpen { id, keep: true });
            ui.data_mut(|data| data.remove::<(noot_doc::Id, Rect, f64)>(Id::unique(BOX_CLICKED)));
        }
        if let Some((from, port, to, notes)) = state.wire
            && let Some(from) = doc.module(from)
        {
            // While a modulator is being linked, every knob it can be let go on is lit, and
            // the pointer says what to do.
            if !notes && app.is_modulator(from) {
                let others = doc.modules.iter().filter(|m| m.id != from.id && app.shut_around(m.id).is_none());
                for (.., knob) in others.flat_map(|module| knobs_on(app, module)) {
                    ui.painter().circle_stroke(knob, 16.0, Stroke::new(2.0, theme.control));
                }
                let words = "Let go on a knob to move it";
                text(ui.painter(), to + vec2(14.0, 16.0), Align2::LEFT_CENTER, words, SMALL, theme.ink[0]);
            }
            let below = [!notes && from.kind == noot_app::LOOP && noot_app::LOOP_SENDS.contains(&port), false];
            let from = if notes { note_output(app, from) } else { output(app, from, port) };
            wire(ui.painter(), from, to, below, theme.sel, theme);
        }
        ui.allocate_rect(bounds(app, &doc), Sense::hover());
    });
    state.view = Rect::from_min_size(view.min, whole * (view.width() / area.width()));
    // A link that is pulled is let go with the mouse button, even where the box it came from
    // has left the view meanwhile and is not drawn.
    if !ui.input(|i| i.pointer.any_down()) {
        state.wire = None;
    }
    if scene.response.clicked() {
        actions.push(Action::Select(Selected::Nothing));
    }
    // Something dragged out of the browser and let go of over the floor: its middle goes there.
    if let Some(item) = scene.response.dnd_release_payload::<Item>()
        && let Some(at) = ui.input(|i| i.pointer.interact_pos())
    {
        let at = view.min + (at - area.min) * (view.width() / area.width()) - BOX / 2.0;
        actions.push(Action::UseItem { item: Box::new((*item).clone()), on: Target::Floor([at.x, at.y]) });
    }
    // A modulator let go of on a module, beside its knobs: the settings of that module are
    // listed there, so that one with no knob on its box can be picked. A module that takes
    // what a modulator puts out as an input is linked as any other.
    let on_a_module = actions.iter().find_map(|action| match action {
        Action::AddLink { from, to } if from != to => Some((*from, *to)),
        _ => None,
    });
    let about = |id: noot_doc::Id| app.doc().module(id).and_then(|module| app.descriptor(&module.kind));
    if let Some((from, to)) = on_a_module
        && app.doc().module(from).is_some_and(|module| app.is_modulator(module))
        && about(to).is_some_and(|d| d.inputs.as_slice().first().is_none_or(|port| port.channels != 1))
        && let Some(at) = ui.input(|i| i.pointer.interact_pos())
    {
        state.settings = Some((from, to, at));
    }
    actions.into_iter().for_each(|action| app.run(action));
}

/// The settings of a module, listed where a modulator was let go of on it: the one that is
/// chosen is moved by the modulator from then on. A click anywhere else, or Esc, shuts the list.
fn settings_list(ui: &Ui, app: &mut App, theme: &Theme, state: &mut State) {
    let Some((from, to, at)) = state.settings else { return };
    let module = app.doc().module(to).cloned();
    let params =
        module.as_ref().and_then(|module| app.descriptor(&module.kind)).map_or(&[][..], |d| d.params.as_slice());
    let Some(module) = module.filter(|_| !params.is_empty()) else {
        state.settings = None;
        return;
    };
    let mut chosen = None;
    let list = egui::Area::new(Id::unique("settings to move")).order(egui::Order::Foreground).fixed_pos(at);
    let list = list.show(ui.ctx(), |ui| {
        egui::Frame::popup(ui.style()).show(ui, |ui| {
            ui.set_min_width(240.0);
            theme::menu_heading(ui, theme, &format!("MOVE A SETTING OF {}", module.name.to_uppercase()));
            egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                for (param, about) in params.iter().enumerate() {
                    let moved = app.moved_by(to, param).map_or("", |_| "moved");
                    if theme::menu_row(ui, theme, about.name.as_str(), moved, false) {
                        chosen = Some(param);
                    }
                }
            });
        });
    });
    if let Some(param) = chosen {
        app.run(Action::AddControl { from, to, param });
    }
    let pointer = ui.input(|i| i.pointer.interact_pos());
    let away = ui.input(|i| i.pointer.any_pressed()) && pointer.is_some_and(|at| !list.response.rect.contains(at));
    if chosen.is_some() || away || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        state.settings = None;
    }
}

#[allow(clippy::too_many_arguments)]
fn module_box(
    ui: &Ui,
    app: &App,
    theme: &Theme,
    doc: &Document,
    module: &Module,
    zoom: f32,
    chosen: bool,
    pulled: &mut Option<(noot_doc::Id, usize, Pos2, bool)>,
    actions: &mut Vec<Action>,
) {
    if module.kind == noot_app::GROUP_OUT {
        return group_out(ui, app, theme, doc, module, pulled, actions);
    }
    let rect = rect_of(app, module);
    let id = ui.scope_id().with(("module", module.id));
    let whole = ui.interact(rect, id, Sense::click_and_drag());
    // A double click shows every setting of the module. With Shift, it opens its pattern.
    if whole.double_clicked() {
        let shift = ui.input(|i| i.modifiers.shift);
        actions.push(if shift { Action::OpenPattern(module.id) } else { Action::OpenFullView(module.id) });
    } else if whole.clicked() && ui.input(|i| i.modifiers.shift) {
        // Shift and a click picks it as one more: to make a group of.
        actions.push(Action::SelectAlso(module.id));
    } else if whole.clicked() || whole.drag_started() {
        actions.push(Action::Select(Selected::Module(module.id)));
    }
    if whole.dragged() || whole.drag_stopped() {
        let to = rect.min + whole.drag_delta();
        actions.push(Action::MoveModule { id: module.id, pos: [to.x, to.y], done: whole.drag_stopped() });
    }
    // A right click on a module that plays notes offers an arpeggiator to play it, and on one
    // that makes sound, to record it.
    let (takes_notes, makes_sound) = (app.takes_notes(module.id), app.makes_sound(module.id));
    let recorded = app.records() == Some(module.id);
    if takes_notes || makes_sound {
        whole.context_menu(|ui| {
            ui.set_min_width(220.0);
            if takes_notes && theme::menu_row(ui, theme, "Add an arpeggiator", "", false) {
                actions.push(Action::AddArpeggiatorFor { module: module.id });
            }
            let words = if recorded { "Do not record it with the song" } else { "Record it with the song" };
            if makes_sound && theme::menu_row(ui, theme, words, "", false) {
                actions.push(Action::RecordsSoundOf((!recorded).then_some(module.id)));
            }
        });
    }
    // A sample or a preset dragged out of the browser can be dropped on a module.
    let dropping = whole.dnd_hover_payload::<Item>().is_some_and(|item| item.kind != ItemKind::Module);
    if dropping && let Some(item) = whole.dnd_release_payload::<Item>() {
        actions.push(Action::UseItem { item: Box::new((*item).clone()), on: Target::Module(module.id) });
    }

    let painter = ui.painter();
    let colour = theme::colour(module.colour);
    let soft = Color32::from_rgba_premultiplied(4, 6, 8, 56);
    painter.add(Shadow { offset: [0, 2], blur: 5, spread: 0, color: soft }.as_shape(rect, 9.0));
    painter.rect_filled(rect, 9.0, theme.m[0]);
    let head = rect.with_max_y(rect.top() + HEAD);
    let top = egui::CornerRadius { nw: 9, ne: 9, sw: 0, se: 0 };
    painter.rect_filled(head, top, colour);
    painter.rect_filled(head.with_min_y(head.top() + 3.0), 0.0, mix(colour, 0.16, theme.m[1]));
    painter.hline(head.x_range(), head.bottom() - 0.5, Stroke::new(1.0, theme.line2));
    // A long name ends where the buttons start.
    let room = if zoom >= FULL_DETAIL { head.with_max_x(head.right() - 57.0) } else { head };
    title(painter, head.left_center() + vec2(9.0, 1.5), &module.name, room.width() - 11.0, theme.ink[0]);
    if dropping {
        crate::browser::drop_frame(painter, rect, 9.0, theme.sel);
    }

    let descriptor = app.descriptor(&module.kind);
    let drawn = app.has_picture(&module.kind);
    if drawn {
        // The picture is drawn at every zoom: it is what the box is for.
        let foot = if zoom >= FULL_DETAIL { FOOT } else { 0.0 };
        let body = Rect::from_min_max(pos2(rect.left(), head.bottom()), pos2(rect.right(), rect.bottom() - foot));
        crate::visual::show(ui, app, theme, module, body.shrink2(vec2(7.0, 5.0)));
        // The corner of the box is dragged to make the picture larger or smaller.
        let grip =
            ui.interact(Rect::from_min_max(rect.max - vec2(14.0, 14.0), rect.max), id.with("size"), Sense::drag());
        if grip.dragged() || grip.drag_stopped() {
            let to = rect.size() + grip.drag_delta();
            actions.push(Action::SizeModule { id: module.id, size: [to.x, to.y], done: grip.drag_stopped() });
        }
        grip.on_hover_cursor(egui::CursorIcon::ResizeNwSe).on_hover_text("Drag to make the picture larger or smaller");
        for line in 1..=3 {
            let far = 2.0 + line as f32 * 3.5;
            painter
                .line_segment([rect.max - vec2(far, 3.0), rect.max - vec2(3.0, far)], Stroke::new(1.0, theme.ink[2]));
        }
    }
    if zoom >= FULL_DETAIL {
        let flags =
            [("M", Flag::Mute, module.mute), ("S", Flag::Solo, module.solo), ("B", Flag::Bypass, module.bypass)];
        for (i, (letter, flag, on)) in flags.into_iter().enumerate() {
            let at = pos2(head.right() - 52.0 + i as f32 * 16.0, head.top() + 6.0);
            let button = Rect::from_min_size(at, vec2(14.0, 14.0));
            if flag_button(ui, theme, id.with(letter), button, letter, on) {
                actions.push(Action::Toggle(module.id, flag));
            }
        }

        // The module that is recorded with the song. The light is full while it is.
        if recorded {
            let at = pos2(head.right() - 61.0, head.top() + 13.0);
            painter.circle(
                at,
                4.5,
                if app.recording_sound() { theme.rec } else { theme.m[0] },
                Stroke::new(2.0, theme.rec),
            );
        }

        let body = Rect::from_min_max(pos2(rect.left(), head.bottom()), pos2(rect.right(), rect.bottom() - FOOT));
        let knobs = knobs_on(app, module);
        // An output says how late the sound leaves it, where modules on the way are late.
        let made_up = app.latency_made_up().filter(|_| module.kind == noot_app::OUT);
        if let Some(ms) = made_up {
            let each = body.width() / (knobs.len() + 1) as f32;
            let centre = pos2(body.right() - each / 2.0, body.top() + 22.0);
            let ms = format!("{ms:.1} ms");
            text(painter, centre, Align2::CENTER_CENTER, &ms, MONO.size(11.0), theme.ink[0]);
            let at = pos2(body.right() - 6.0, centre.y + 23.0);
            text(painter, at, Align2::RIGHT_CENTER, "LATENCY MADE UP", CAPS.size(7.5), theme.ink[2]);
        }
        if has_wave(app, module) {
            // What it puts out, moving, so that it is clear what it is doing and how fast.
            let each = body.width() / (knobs.len() + 1) as f32;
            let wave = Rect::from_min_size(body.left_top() + vec2(8.0, 6.0), vec2(each - 10.0, 34.0));
            // The last two seconds: there is not the room for more to be clear.
            let kept = app.wave(module.id);
            let recent = &kept[kept.len().saturating_sub(BOX_WAVE)..];
            crate::parts::wave(painter, recent, BOX_WAVE, wave, colour, theme);
        }
        crate::parts::on_the_box(ui, app, theme, module, body, actions);
        // A name has the room of its knob: a long one is in two lines, or in smaller type.
        let names = CAPS.size(if knobs.len() > 3 { 7.0 } else { 8.5 });
        let each = knobs.get(1).map_or(body.width() - 16.0, |(.., next)| next.x - knobs[0].2.x) - 3.0;
        for (index, param, centre) in knobs {
            let at = knob_at(module, index, param);
            let (turned, knob) = theme::dial_with(ui, id.with(("knob", index)), centre, at, colour, theme, zoom);
            if let Some(action) = turn(module, index, param, turned) {
                actions.push(action);
            }
            moving_ring(painter, app, theme, module, index, param, centre, zoom);
            // A right-click has the menu of the knob in the panel, and pointing at a setting
            // that is being moved says what moves it.
            actions.extend(knob_menu(&knob, app, theme, module.id, index, param));
            let name = param.name.as_str().to_uppercase();
            let (under, middle) = (centre + vec2(0.0, 24.0), Align2::CENTER_CENTER);
            let all = theme::name_within(painter, under, middle, &name, names, theme.ink[2], each);
            letter_marks(painter, app, theme, centre + vec2(9.0 * zoom, -17.0 * zoom), module.id, index);
            let hint = app.moved_by(module.id, index).or((!all).then(|| param.name.as_str().to_string()));
            if let Some(hint) = hint {
                knob.on_hover_text(hint);
            }
        }

        let meter = app.meter(module.id);
        // The corner of a box with a picture is kept free for the hand.
        let foot = rect.with_min_y(rect.bottom() - FOOT).shrink2(vec2(8.0, 0.0));
        let foot = foot.with_max_x(foot.right() - if drawn { 10.0 } else { 0.0 });
        let frozen = app.is_frozen(module.id);
        let (kind, ink) = match app.failed(module.id) {
            true => ("Stopped: it failed".to_string(), theme.rec),
            false if frozen => ("Frozen".to_string(), theme.ink[1]),
            false => match (descriptor, app.version(&module.kind)) {
                // An older version of a module says that it is one: a newer one is there.
                (Some(descriptor), Some((number, of))) if number < of => {
                    (format!("{} v{number} of {of}", descriptor.name.as_str()), theme.accent)
                }
                (Some(descriptor), _) => (descriptor.name.as_str().to_string(), theme.ink[2]),
                // It was made with a module file that this program does not have.
                (None, _) => (format!("Not here: {}", module.kind), theme.rec),
            },
        };
        // A modulator says how many settings it moves. One that is linked to nothing says so,
        // and under its box what to do about it.
        let moves = doc.links.iter().filter(|l| l.kind == LinkKind::Control && l.from == module.id).count();
        let idle = app.is_modulator(module) && !doc.links.iter().any(|l| l.from == module.id);
        let kind = match moves {
            _ if ink != theme.ink[2] || frozen => kind,
            0 if idle => "Moves nothing yet".to_string(),
            0 => match doc.part_of(module.id) {
                Some(part) if part != module.id => format!("Plays {}", app.name_of(part)),
                _ => kind,
            },
            _ => format!("{kind} - moves {moves}"),
        };
        if idle {
            let under = pos2(rect.center().x, rect.bottom() + 11.0);
            text(painter, under, Align2::CENTER_CENTER, "Drag from the port onto a knob", SMALL, theme.ink[1]);
        }
        let percent = format!("{:.1}%", meter.load * 100.0);
        let percent = text(painter, foot.right_center(), Align2::RIGHT_CENTER, &percent, MONO.size(9.5), theme.ink[2]);
        // What it is ends before the load. The level has the room between them.
        let wide = (percent.left() - 8.0 - foot.left()).min(theme::width(painter, &kind, SMALL));
        theme::text_within(painter, foot.left_center(), Align2::LEFT_CENTER, &kind, SMALL, ink, wide, 1);
        let kind = Rect::from_min_size(foot.left_center(), vec2(wide, 0.0));
        let level = Rect::from_min_max(
            pos2(kind.right() + 6.0, foot.center().y - 2.0),
            pos2(percent.left() - 6.0, foot.center().y + 2.0),
        );
        theme::bar(painter, level, meter.peak, if meter.peak > 1.0 { theme.rec } else { theme.volume }, theme);
        painter.hline(rect.x_range().shrink(9.0), rect.top() + 3.5, Stroke::new(1.0, theme.hi));
    }

    painter.rect_stroke(rect, 9.0, Stroke::new(1.0, theme.m[5]), StrokeKind::Inside);
    if chosen {
        painter.rect_stroke(rect.expand(1.0), 10.0, Stroke::new(2.0, theme.sel), StrokeKind::Outside);
    }
    let has = |ports: fn(&noot_module_api::Descriptor) -> usize| descriptor.is_some_and(|d| ports(d) > 0);
    if has(|d| d.inputs.as_slice().len()) {
        painter.circle(input(app, module, 0), 4.5, theme.m[0], Stroke::new(2.5, theme.audio));
    }
    for (port, about) in descriptor.map_or(&[][..], |d| d.inputs.as_slice()).iter().enumerate() {
        let at = input(app, module, port);
        // An input after the first, such as the key input of a gate: smaller, and it says what it is.
        if port > 0 {
            painter.circle(at, 3.5, theme.m[0], Stroke::new(2.0, theme.audio));
            let over = ui.interact(Rect::from_center_size(at, vec2(14.0, 12.0)), id.with(("in", port)), Sense::hover());
            over.on_hover_text(format!("The {} input: drop a link on it", about.name.as_str()));
        }
        // An input with a job of its own has its name beside it, over where its link comes in:
        // also the first input, as the voice input of a vocoder. The inputs of a mixer are
        // numbered from the top, and an effects loop has its marks.
        if module.kind != noot_app::LOOP && !about.name.as_str().starts_with("in") {
            let name = about.name.as_str().to_uppercase();
            text(painter, at + vec2(-7.0, -3.0), Align2::RIGHT_BOTTOM, &name, CAPS, theme.ink[1]);
        }
    }
    if module.kind == noot_app::LOOP {
        loop_marks(painter, app, module, theme);
    }
    let outputs = descriptor.map_or(&[][..], |d| d.outputs.as_slice());
    let modulator = app.is_modulator(module);
    // An output of a module that has several is smaller, and it says which it is.
    let several = outputs.len() > 1;
    for (out, about) in outputs.iter().enumerate() {
        let port = output(app, module, out);
        let (radius, reach) = if several { (3.5, vec2(18.0, 12.0)) } else { (4.5, vec2(18.0, 18.0)) };
        painter.circle(port, radius, theme.m[0], Stroke::new(2.5, if modulator { theme.control } else { theme.audio }));
        // A link is made by dragging from the output onto the module it should feed.
        let pull = ui.interact(Rect::from_center_size(port, reach), id.with(("out", out)), Sense::drag());
        if pull.dragged() {
            *pulled = Some((module.id, out, pull.interact_pointer_pos().unwrap_or(port), false));
        }
        if pull.drag_stopped()
            && let Some((from, out, at, _)) = pulled.take()
            && let Some(onto) = module_at(app, doc, at)
        {
            actions.push(let_go_on(app, onto, at, from, out, modulator));
        }
        if several {
            pull.on_hover_text(format!("The {} output: drag onto a module to link it", about.name.as_str()));
        } else if modulator {
            pull.on_hover_text("Drag onto a knob: this then moves that setting");
        }
    }
    // Every module but an output can be played, and can pass on what it is played.
    if module.kind != noot_app::OUT && module.kind != noot_app::GROUP_OUT {
        if doc.links.iter().any(|link| link.kind == LinkKind::Note && link.to == module.id) {
            painter.circle(note_input(app, module), 3.5, theme.m[0], Stroke::new(2.0, theme.note));
        }
        let port = note_output(app, module);
        painter.circle(port, 3.5, theme.m[0], Stroke::new(2.0, theme.note));
        let pull = ui.interact(Rect::from_center_size(port, vec2(16.0, 16.0)), id.with("notes out"), Sense::drag());
        if pull.dragged() {
            *pulled = Some((module.id, 0, pull.interact_pointer_pos().unwrap_or(port), true));
        }
        if pull.drag_stopped()
            && let Some((from, _, at, _)) = pulled.take()
            && let Some(onto) = module_at(app, doc, at)
        {
            actions.push(Action::AddNoteLink { from, to: onto.id });
        }
        pull.on_hover_text("Notes: drag onto a module, and every note that plays this one plays that one too");
    }
}

/// What a link does that is pulled out of an output and let go of on a module.
/// What tells the ports of an effects loop apart. A letter is beside each of its two inputs.
/// Under its bottom edge are its two ways round, each with its name under it: "DRY FX" for
/// the effects of the dry sound, and "MAIN FX" for the effects that are mixed in. An arrow
/// beside each way out points away from the box, and one beside each way back points to it.
/// The arrows are between the two, where a link to an effect under the box does not go.
fn loop_marks(painter: &egui::Painter, app: &App, module: &Module, theme: &Theme) {
    let ink = theme.ink[0];
    for (port, letter) in ["A", "B"].into_iter().enumerate() {
        text(painter, input(app, module, port) + vec2(9.0, 0.0), Align2::LEFT_CENTER, letter, SMALL, ink);
    }
    for (way, name) in ["MAIN FX", "DRY FX"].into_iter().enumerate() {
        let (out, back) =
            (output(app, module, noot_app::LOOP_SENDS[way]), input(app, module, noot_app::LOOP_RETURNS[way]));
        text(painter, pos2((out.x + back.x) / 2.0, out.y + 23.0), Align2::CENTER_CENTER, name, CAPS, ink);
        // Each arrow is a line with a head at its tip: the tip of the first is its lower end.
        for (x, tip, end) in [(out.x + 9.0, out.y + 14.0, out.y + 3.0), (back.x - 9.0, back.y + 3.0, back.y + 14.0)] {
            let head = (end - tip).signum() * 4.5;
            painter.vline(x, egui::Rangef::new(tip.min(end), tip.max(end)), Stroke::new(1.5, ink));
            let corners = vec![pos2(x, tip), pos2(x - 3.5, tip + head), pos2(x + 3.5, tip + head)];
            painter.add(egui::Shape::convex_polygon(corners, ink, Stroke::NONE));
        }
    }
}

fn let_go_on(app: &App, onto: &Module, at: Pos2, from: noot_doc::Id, out: usize, modulator: bool) -> Action {
    // A modulator let go of over a knob moves that knob.
    let knob = knobs_on(app, onto).into_iter().find(|(.., centre)| modulator && centre.distance(at) <= 16.0);
    // A link let go of on an input after the first goes to that input: the nearest one.
    let inputs = app.descriptor(&onto.kind).map_or(0, |d| d.inputs.as_slice().len());
    let away = |port: &usize| input(app, onto, *port).distance(at);
    let near = (0..inputs).filter(|port| away(port) <= 12.0).min_by(|a, b| away(a).total_cmp(&away(b)));
    match (knob, near.unwrap_or(0), out) {
        (Some((param, ..)), ..) => Action::AddControl { from, to: onto.id, param },
        (None, 0, 0) => Action::AddLink { from, to: onto.id },
        (None, input, 0) => Action::AddLinkTo { from, to: onto.id, input },
        (None, input, output) => Action::AddLinkFrom { from, output, to: onto.id, input },
    }
}

/// The output of a group: a connector on the right side of the frame of the group. A link
/// is let go of on it, and a link to a module outside is pulled out of it. A click selects
/// the group.
fn group_out(
    ui: &Ui,
    app: &App,
    theme: &Theme,
    doc: &Document,
    module: &Module,
    pulled: &mut Option<(noot_doc::Id, usize, Pos2, bool)>,
    actions: &mut Vec<Action>,
) {
    let at = rect_of(app, module).center();
    let painter = ui.painter();
    painter.circle(at, CONNECTOR, theme.m[0], Stroke::new(2.5, theme.audio));
    painter.circle_filled(at, 2.5, theme.audio);
    let reach = Rect::from_center_size(at, vec2(22.0, 22.0));
    let pull = ui.interact(reach, ui.scope_id().with(("module", module.id)), Sense::click_and_drag());
    if let Some(group) = module.group.filter(|_| pull.clicked()) {
        actions.push(Action::Select(Selected::Group(group)));
    }
    if pull.dragged() {
        *pulled = Some((module.id, 0, pull.interact_pointer_pos().unwrap_or(at), false));
    }
    if pull.drag_stopped()
        && let Some((from, out, at, _)) = pulled.take()
        && let Some(onto) = module_at(app, doc, at)
    {
        actions.push(let_go_on(app, onto, at, from, out, false));
    }
    pull.on_hover_text("The output of the group. Drop a link on it, or drag from it to a module outside");
}

/// The module whose box a link is let go of on: the topmost at that place. A module that is
/// hidden in a shut group is not on the floor, so a link cannot be let go of on it.
fn module_at<'a>(app: &App, doc: &'a Document, at: Pos2) -> Option<&'a std::sync::Arc<Module>> {
    let on_the_floor = |m: &&std::sync::Arc<Module>| app.shut_around(m.id).is_none();
    doc.modules.iter().rev().filter(on_the_floor).find(|m| rect_of(app, m).expand(8.0).contains(at))
}

/// What a click, a drag and a double click do to a group, on the strip of its frame or on
/// its box. A click selects it, which opens it. A drag moves everything in it and selects
/// nothing, so that a group that is one box stays one box while it is moved. A double
/// click keeps it open, or lets it shut again. True when a click selected it.
fn handle_group(ui: &Ui, group: &Group, on: Rect, actions: &mut Vec<Action>) -> bool {
    let whole = ui.interact(on, ui.scope_id().with(("group", group.id)), Sense::click_and_drag());
    let selects = whole.clicked() && !whole.double_clicked() && !ui.input(|i| i.modifiers.shift);
    if whole.double_clicked() {
        actions.push(Action::KeepOpen { id: group.id, keep: !group.kept_open });
    } else if whole.clicked() && !selects {
        actions.push(Action::SelectAlso(group.id));
    } else if selects {
        actions.push(Action::Select(Selected::Group(group.id)));
    }
    if whole.dragged() || whole.drag_stopped() {
        let by = whole.drag_delta();
        actions.push(Action::MoveGroup { id: group.id, by: [by.x, by.y], done: whole.drag_stopped() });
    }
    selects
}

/// The names of the settings a group shows on its box: "Kick Tune, Hats Decay".
fn outside_names(app: &App, doc: &Document, group: &Group) -> String {
    let name = |shown: &ParamRef| {
        let module = doc.module(shown.module)?;
        let param = app.descriptor(&module.kind)?.params.as_slice().get(shown.param)?;
        Some(format!("{} {}", module.name, param.name.as_str()))
    };
    group.shown.iter().filter_map(name).collect::<Vec<_>>().join(", ")
}

/// An open group: a frame around what is in it, with its name on a strip along the top.
fn group_frame(
    ui: &Ui,
    app: &App,
    theme: &Theme,
    doc: &Document,
    group: &Group,
    chosen: bool,
    actions: &mut Vec<Action>,
) {
    let (frame, colour) = (frame_of(app, doc, group), group_colour(doc, group));
    let painter = ui.painter();
    painter.rect_filled(frame, 12.0, colour.gamma_multiply(0.07));
    let edge = if chosen { Stroke::new(2.0, theme.sel) } else { Stroke::new(1.5, colour.gamma_multiply(0.7)) };
    painter.rect_stroke(frame, 12.0, edge, StrokeKind::Inside);
    let strip = frame.with_max_y(frame.top() + TAB);
    // The name ends before the buttons, and what is said about the group after it does too.
    let (name, end) = (strip.left_center() + vec2(12.0, 1.0), strip.right() - 64.0);
    let name = Rect::from_min_max(name, pos2(title(painter, name, &group.name, end - name.x, colour), name.y));
    let (count, shown) = (doc.members(group.id).count(), outside_names(app, doc, group));
    let kept = if group.kept_open { "group, kept open" } else { "group" };
    let about = match shown.is_empty() {
        true => format!("- {kept} - {count} {}", if count == 1 { "module" } else { "modules" }),
        false => format!("- {kept} - shows {shown} outside"),
    };
    // As much of it as there is room for before the buttons.
    let (at, room) = (name.right_center() + vec2(8.0, 0.0), strip.right() - 64.0 - name.right() - 8.0);
    if room > 0.0 {
        theme::text_within(painter, at, Align2::LEFT_CENTER, &about, SMALL, theme.ink[2], room, 1);
    }
    handle_group(ui, group, strip, actions);
    group_flags(ui, theme, group, strip, actions);
}

/// The name in the head of a box: whole, in smaller type if that is what it takes, and then
/// in two lines. A name that is too long for that is cut off at a letter. Returns where it
/// ends.
fn title(painter: &egui::Painter, at: Pos2, name: &str, wide: f32, colour: Color32) -> f32 {
    let fits = |size: &f32| theme::width(painter, name, STRONG.size(*size)) <= wide;
    let (kind, lines) = match [12.0, 11.0, 10.0].into_iter().find(fits) {
        Some(size) => (STRONG.size(size), 1),
        None if theme::fits_within(painter, name, STRONG.size(9.0), wide, 2) => (STRONG.size(9.0), 2),
        None => (STRONG.size(10.0), 1),
    };
    theme::text_within(painter, at, Align2::LEFT_CENTER, name, kind, colour, wide, lines);
    at.x + theme::width(painter, name, kind).min(wide)
}

/// The buttons that mute, solo and bypass a group, at the right end of its head.
fn group_flags(ui: &Ui, theme: &Theme, group: &Group, head: Rect, actions: &mut Vec<Action>) {
    let flags = [("M", Flag::Mute, group.mute), ("S", Flag::Solo, group.solo), ("B", Flag::Bypass, group.bypass)];
    for (i, (letter, flag, on)) in flags.into_iter().enumerate() {
        let at = pos2(head.right() - 58.0 + i as f32 * 16.0, head.center().y - 7.0);
        let button = Rect::from_min_size(at, vec2(14.0, 14.0));
        if flag_button(ui, theme, ui.scope_id().with(("group", group.id, letter)), button, letter, on) {
            actions.push(Action::Toggle(group.id, flag));
        }
    }
}

/// A small button with a letter, for the head of a box. True when it was clicked.
fn flag_button(ui: &Ui, theme: &Theme, id: Id, button: Rect, letter: &str, on: bool) -> bool {
    let painter = ui.painter();
    let (fill, ink) = if on { (theme.accent, Color32::WHITE) } else { (theme.m[2], theme.ink[2]) };
    painter.rect(button, 3.0, fill, Stroke::new(1.0, theme.line2), StrokeKind::Inside);
    text(painter, button.center(), Align2::CENTER_CENTER, letter, CAPS.size(8.5), ink);
    if on {
        // Lit, and underlined: told apart by more than colour.
        painter.hline(button.x_range().shrink(2.0), button.bottom() + 1.5, Stroke::new(1.5, theme.ink[0]));
    }
    ui.interact(button, id, Sense::click()).clicked()
}

/// A shut group: one box for everything in it, with the knobs that were chosen for its outside.
#[allow(clippy::too_many_arguments)]
fn shut_group(
    ui: &Ui,
    app: &App,
    theme: &Theme,
    doc: &Document,
    group: &Group,
    zoom: f32,
    chosen: bool,
    actions: &mut Vec<Action>,
) {
    let (rect, colour) = (group_box(doc, group), group_colour(doc, group));
    if handle_group(ui, group, rect, actions) {
        let now = ui.input(|i| i.time);
        ui.data_mut(|data| data.insert_temp(Id::unique(BOX_CLICKED), (group.id, rect, now)));
    }
    let painter = ui.painter();
    let soft = Color32::from_rgba_premultiplied(4, 6, 8, 56);
    // Two edges under it: a stack of modules.
    painter.rect_filled(rect.translate(vec2(5.0, 5.0)), 9.0, theme.m[2]);
    painter.add(Shadow { offset: [0, 2], blur: 5, spread: 0, color: soft }.as_shape(rect, 9.0));
    painter.rect_filled(rect, 9.0, theme.m[0]);
    let head = rect.with_max_y(rect.top() + HEAD);
    painter.rect_filled(head, egui::CornerRadius { nw: 9, ne: 9, sw: 0, se: 0 }, colour);
    painter.rect_filled(head.with_min_y(head.top() + 3.0), 0.0, mix(colour, 0.16, theme.m[1]));
    painter.hline(head.x_range(), head.bottom() - 0.5, Stroke::new(1.0, theme.line2));
    let buttons = if zoom >= FULL_DETAIL { 57.0 } else { 0.0 };
    title(painter, head.left_center() + vec2(9.0, 1.5), &group.name, head.width() - 11.0 - buttons, theme.ink[0]);
    if zoom >= FULL_DETAIL {
        group_flags(ui, theme, group, head, actions);
    }
    if zoom >= FULL_DETAIL {
        let knobs: Vec<(&std::sync::Arc<Module>, usize, &Param)> = group
            .shown
            .iter()
            .filter_map(|shown| {
                let module = doc.module(shown.module)?;
                Some((module, shown.param, app.descriptor(&module.kind)?.params.as_slice().get(shown.param)?))
            })
            .collect();
        let each = rect.width() / knobs.len().max(1) as f32;
        for (i, (module, index, param)) in knobs.into_iter().enumerate() {
            let centre = pos2(rect.left() + each * (i as f32 + 0.5), rect.top() + HEAD + 22.0);
            let id = ui.scope_id().with(("group knob", group.id, module.id, index));
            let (turned, knob) = theme::dial_with(ui, id, centre, knob_at(module, index, param), colour, theme, zoom);
            if let Some(action) = turn(module, index, param, turned) {
                actions.push(action);
            }
            moving_ring(painter, app, theme, module, index, param, centre, zoom);
            actions.extend(knob_menu(&knob, app, theme, module.id, index, param));
            let name = param.name.as_str().to_uppercase();
            text(painter, centre + vec2(0.0, 23.0), Align2::CENTER_CENTER, &name, CAPS.size(8.5), theme.ink[2]);
        }
        let count = doc.members(group.id).count();
        let about = format!("Group - {count} {}", if count == 1 { "module" } else { "modules" });
        let foot = rect.with_min_y(rect.bottom() - FOOT).shrink2(vec2(8.0, 0.0));
        let about = text(painter, foot.left_center(), Align2::LEFT_CENTER, &about, SMALL, theme.ink[2]);
        let peak = app.meter(group.id).peak;
        let level = Rect::from_min_max(
            pos2(about.right() + 6.0, foot.center().y - 2.0),
            pos2(foot.right(), foot.center().y + 2.0),
        );
        theme::bar(painter, level, peak, if peak > 1.0 { theme.rec } else { theme.volume }, theme);
    }
    painter.rect_stroke(rect, 9.0, Stroke::new(1.0, theme.m[5]), StrokeKind::Inside);
    if chosen {
        painter.rect_stroke(rect.expand(1.0), 10.0, Stroke::new(2.0, theme.sel), StrokeKind::Outside);
    }
    painter.circle(rect.left_center(), 4.5, theme.m[0], Stroke::new(2.5, theme.audio));
    painter.circle(rect.right_center(), 4.5, theme.m[0], Stroke::new(2.5, theme.audio));
}

/// How tall the part of the panel of a group is that is about the group as a whole.
const WHOLE: f32 = 100.0;

/// Whose part a module plays, as a button that opens the choices: itself, the groups, the
/// other modules that play patterns of their own, and none.
fn plays_button(ui: &mut Ui, app: &mut App, theme: &Theme, module: &Module, rect: Rect) {
    let doc = app.doc().clone();
    let now = match module.plays {
        Plays::Own => "Itself".into(),
        Plays::Part(_) => doc.part_of(module.id).map_or("Nothing".into(), |part| app.name_of(part)),
        Plays::Nothing => "Nothing".into(),
    };
    let button = theme::button(ui, Id::unique(("plays", module.id)), rect, &now, false, theme);
    let mut chosen = None;
    egui::Popup::menu(&button).show(|ui| {
        ui.set_min_width(250.0);
        theme::menu_heading(ui, theme, &format!("{} PLAYS THE PART OF", module.name.to_uppercase()));
        egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
            let around = doc.groups_of(module.id);
            let mut row = |ui: &mut Ui, name: &str, about: &str, plays: Plays| {
                if theme::menu_row(ui, theme, name, about, module.plays == plays) {
                    chosen = Some(plays);
                }
            };
            row(ui, "Itself", "its own patterns", Plays::Own);
            for id in app.part_choices().into_iter().filter(|id| *id != module.id) {
                let about = match doc.group(id) {
                    Some(_) if around.contains(&id) => "the group it is in",
                    Some(_) => "a group",
                    None => "",
                };
                row(ui, &app.name_of(id), about, Plays::Part(id));
            }
            row(ui, "Nothing", "only its note links", Plays::Nothing);
        });
    });
    if let Some(plays) = chosen.filter(|plays| *plays != module.plays) {
        app.run(Action::SetPlays { module: module.id, plays });
    }
}

/// A group: its name, whether it is open, how it is in the song, whose part each module in it
/// plays, and which settings of the modules inside have a knob on its box.
fn group_panel(
    ui: &mut Ui,
    app: &mut App,
    theme: &Theme,
    editing: &mut Option<(Id, String)>,
    id: noot_doc::Id,
    panel: Rect,
) {
    let doc = app.doc().clone();
    let Some(group) = doc.group(id) else { return };
    // Each module inside, with the settings it has.
    let members: Vec<(&std::sync::Arc<Module>, &'static [Param])> = doc
        .members(id)
        .map(|module| (module, app.descriptor(&module.kind).map_or(&[][..], |d| d.params.as_slice())))
        .collect();
    let rows = |params: &[Param]| params.len().div_ceil(3);
    // Each module inside that takes notes is listed with whose part it plays.
    let players: Vec<&std::sync::Arc<Module>> = doc.members(id).filter(|module| app.takes_notes(module.id)).collect();
    let playing = if players.is_empty() { 0.0 } else { 34.0 + players.len() as f32 * PLAYER };
    let joins = !app.to_join(id).is_empty();
    let playing = playing + if joins { 40.0 } else { 0.0 };
    // With another group in the project there is a row to put this one into it.
    let whole = if doc.groups.len() > 1 { WHOLE + 40.0 } else { WHOLE };
    let height =
        214.0 + whole + playing + members.iter().map(|(_, params)| 30.0 + rows(params) as f32 * 28.0).sum::<f32>();
    crate::scrolled(ui, panel, "group panel", height, |ui, origin| {
        let at = |x: f32, y: f32| origin + vec2(x, y);
        ui.painter().rect_filled(Rect::from_min_size(origin, vec2(panel.width(), 3.0)), 0.0, group_colour(&doc, group));
        let field = Rect::from_min_size(at(16.0, 14.0), vec2(190.0, 26.0));
        if let Some(name) = theme::text_field(ui, Id::unique(("group name", id)), field, &group.name, editing) {
            app.run(Action::RenameGroup { id, name });
        }
        let count = format!("Group - {} {}", members.len(), if members.len() == 1 { "module" } else { "modules" });
        text(ui.painter(), at(18.0, 54.0), Align2::LEFT_CENTER, &count, BODY.size(11.0), theme.ink[1]);

        let button = |x: f32, y: f32, wide: f32| Rect::from_min_size(at(x, y), vec2(wide, 26.0));
        // Lit while the group is kept open. If not, it is one box unless it is selected.
        let keep =
            theme::button(ui, Id::unique("group open"), button(16.0, 72.0, 84.0), "Keep open", group.kept_open, theme);
        if keep.clicked() {
            app.run(Action::KeepOpen { id, keep: !group.kept_open });
        }
        keep.on_hover_text("Kept open, the group stays open when something else is selected");
        if theme::button(ui, Id::unique("group apart"), button(108.0, 72.0, 76.0), "Ungroup", false, theme).clicked() {
            app.run(Action::Ungroup);
        }
        // The group as a file that the browser lists, for other projects.
        let save = theme::button(ui, Id::unique("group save"), button(192.0, 72.0, 56.0), "Save", false, theme);
        if save.clicked() {
            app.run(Action::SaveGroup(id));
        }
        save.on_hover_text("Saves the group as a file for other projects: the browser lists it under Groups");
        let delete = button(panel.width() - 16.0 - 110.0, 72.0, 110.0);
        if theme::button(ui, Id::unique("group delete"), delete, "Delete group", false, theme).clicked() {
            app.run(Action::DeleteSelected);
        }

        // The group as a whole: what is done to everything that leaves it.
        text(ui.painter(), at(16.0, 122.0), Align2::LEFT_CENTER, "THE GROUP AS A WHOLE", CAPS, theme.ink[2]);
        let colour = group_colour(&doc, group);
        let knob = |ui: &Ui, x: f32, name: &str, param: &Param, value: f32, shown: String| {
            let centre = at(x, 154.0);
            let turned =
                theme::dial(ui, Id::unique(("group", name)), centre, to_knob(param, value), colour, theme, 1.0);
            let below = |down: f32| centre + vec2(0.0, down);
            text(ui.painter(), below(25.0), Align2::CENTER_CENTER, name, CAPS.size(8.5), theme.ink[1]);
            text(ui.painter(), below(39.0), Align2::CENTER_CENTER, &shown, MONO.size(10.0), theme.ink[0]);
            match turned {
                Some(Turn::To(to, done)) => Some((from_knob(param, to), done)),
                Some(Turn::Reset) => Some((param.default, true)),
                None => None,
            }
        };
        let shown = show_value(&MODULE_VOLUME, group.volume);
        if let Some((volume, done)) = knob(ui, 46.0, "VOLUME", &MODULE_VOLUME, group.volume, shown) {
            app.run(Action::SetModuleVolume { id, volume, done });
        }
        if let Some((pan, done)) = knob(ui, 116.0, "PAN", &LINK_PAN, group.pan, crate::mixer::pan_name(group.pan)) {
            app.run(Action::SetModulePan { id, pan, done });
        }
        let flags = [
            ("Mute", Flag::Mute, group.mute, "Silences everything that leaves the group"),
            ("Solo", Flag::Solo, group.solo, "Only the group is heard, with what its sound goes through"),
            ("Bypass", Flag::Bypass, group.bypass, "The sound that comes into the group goes past the modules in it"),
        ];
        for (n, (name, flag, on, about)) in flags.into_iter().enumerate() {
            let rect = button(164.0 + n as f32 * 62.0, 141.0, 58.0);
            let button = theme::button(ui, Id::unique(("group flag", n)), rect, name, on, theme);
            if button.clicked() {
                app.run(Action::Toggle(id, flag));
            }
            button.on_hover_text(about);
        }

        groups_around(ui, app, theme, id, group.parent, at(16.0, 112.0 + WHOLE), panel.width() - 32.0);
        let at = |x: f32, y: f32| at(x, y + whole);
        let button = |x: f32, y: f32, wide: f32| Rect::from_min_size(at(x, y), vec2(wide, 26.0));
        text(ui.painter(), at(16.0, 122.0), Align2::LEFT_CENTER, "IN THE SONG", CAPS, theme.ink[2]);
        let chosen = theme::segmented(ui, at(16.0, 134.0), &["One lane", "Split out"], group.split as usize, theme);
        if let Some(choice) = chosen {
            app.run(Action::SplitGroup { id, split: choice == 1 });
        }
        if !players.is_empty() {
            text(ui.painter(), at(16.0, 182.0), Align2::LEFT_CENTER, "WHO PLAYS WHAT", CAPS, theme.ink[2]);
            let all = button(panel.width() - 16.0 - 170.0, 169.0, 170.0);
            let all = theme::button(ui, Id::unique("group plays as one"), all, "All play this group", false, theme);
            if all.clicked() {
                app.run(Action::AllPlayGroup(id));
            }
            all.on_hover_text("The patterns of the group play every module in it that takes notes, as one sound");
        }
        for (n, module) in players.iter().enumerate() {
            let y = 200.0 + n as f32 * PLAYER;
            let swatch = Rect::from_min_size(at(16.0, y + 8.0), vec2(10.0, 10.0));
            ui.painter().rect_filled(swatch, 3.0, theme::colour(module.colour));
            let plays = button(panel.width() - 16.0 - 170.0, y, 170.0);
            let (name, room) = (at(34.0, y + 13.0), plays.left() - 48.0 - at(34.0, 0.0).x);
            theme::text_within(ui.painter(), name, Align2::LEFT_CENTER, &module.name, STRONG, theme.ink[0], room, 1);
            let to = plays.left_center() - vec2(8.0, 0.0);
            text(ui.painter(), to, Align2::RIGHT_CENTER, "plays", BODY, theme.ink[2]);
            plays_button(ui, app, theme, module, plays);
        }

        // Each of two or more has patterns of its own: they can be put together.
        if joins {
            let row = button(16.0, 134.0 + playing, panel.width() - 32.0);
            let join = theme::button(ui, Id::unique("join parts"), row, "Put their patterns together", false, theme);
            if join.clicked() {
                app.run(Action::JoinParts(id));
            }
            join.on_hover_text(
                "Makes one part of the patterns of the modules, side by side. Each track is still played by its own module",
            );
        }

        text(ui.painter(), at(16.0, 182.0 + playing), Align2::LEFT_CENTER, "KNOBS ON THE OUTSIDE", CAPS, theme.ink[2]);
        let mut y = 198.0 + playing;
        let wide = (panel.width() - 32.0 - 16.0) / 3.0;
        for (module, params) in &members {
            text(ui.painter(), at(16.0, y + 8.0), Align2::LEFT_CENTER, &module.name, STRONG, theme.ink[0]);
            y += 22.0;
            for (index, param) in params.iter().enumerate() {
                let shown = ParamRef { module: module.id, param: index };
                let on = group.shown.contains(&shown);
                let place = button(16.0 + (index % 3) as f32 * (wide + 8.0), y + (index / 3) as f32 * 28.0, wide);
                let id = Id::unique(("group shows", module.id, index));
                if theme::button(ui, id, place, param.name.as_str(), on, theme).clicked() {
                    app.run(Action::ShowOutside { group: group.id, param: shown, show: !on });
                }
            }
            y += rows(params) as f32 * 28.0 + 8.0;
        }
    });
}

/// The ring round the knob of a setting that a modulator is moving, or that a pattern has
/// set to something else than the knob. A time held in beats has none: its knob counts in
/// lengths of notes, not in the time the modulator moves.
#[allow(clippy::too_many_arguments)]
pub(crate) fn moving_ring(
    painter: &egui::Painter,
    app: &App,
    theme: &Theme,
    module: &Module,
    index: usize,
    param: &Param,
    centre: Pos2,
    zoom: f32,
) {
    if let Some(now) = app.moved(module.id, index).filter(|_| !module.beats.contains_key(&index)) {
        theme::ring(painter, centre, knob_at(module, index, param), to_knob(param, now), theme.control, zoom);
    }
}

/// The lengths a setting held in beats can have are spread evenly round its knob.
const LAST_LENGTH: f32 = (LENGTHS.len() - 1) as f32;

/// Where the knob of a module's parameter stands, from 0 to 1.
pub(crate) fn knob_at(module: &Module, index: usize, param: &Param) -> f32 {
    match module.beats.get(&index) {
        Some(beats) => nearest_length(*beats) as f32 / LAST_LENGTH,
        None => to_knob(param, module.params.get(index).copied().unwrap_or(param.default)),
    }
}

/// What turning a dial does to a parameter.
pub(crate) fn turn(module: &Module, param: usize, about: &Param, turned: Option<Turn>) -> Option<Action> {
    let (id, held) = (module.id, module.beats.contains_key(&param));
    let length = |at: f32| LENGTHS[(at * LAST_LENGTH).round() as usize].0;
    Some(match turned? {
        Turn::To(at, done) if held => Action::SetBeats { module: id, param, beats: length(at), done },
        Turn::To(at, done) => Action::SetParam { module: id, param, value: from_knob(about, at), done },
        Turn::Reset if held => Action::SetBeats { module: id, param, beats: 1.0, done: true },
        Turn::Reset => Action::SetParam { module: id, param, value: about.default, done: true },
    })
}

pub(crate) const CELL: egui::Vec2 = vec2(88.0, 80.0);
/// A plugin with more settings than this has a field to find one in.
const MANY: usize = 24;
/// Room for why a plugin does not run.
const PROBLEM: f32 = 52.0;
/// How tall a line of the list of what a modulator moves is.
const MOVE: f32 = 26.0;
/// How tall the line of a module is that says whose part it plays.
const PLAYER: f32 = 30.0;
const SWITCH: f32 = 40.0;
const SLOT: f32 = 26.0;

/// Under a slot of a clip player: how many beats its clip lasts, the tempo that gives it, and a
/// button that makes a pattern of it.
fn clip_row(ui: &Ui, app: &mut App, theme: &Theme, module: noot_doc::Id, slot: usize, now: ClipLength, row: Rect) {
    let beats = |beats: f64| format!("{beats} {}", if beats == 1.0 { "beat" } else { "beats" });
    let chip = Rect::from_min_size(row.min + vec2(26.0, 0.0), vec2(84.0, 22.0));
    let response = theme::button(ui, Id::unique(("clip beats", slot)), chip, &beats(now.beats), now.set, theme);
    let mut set = None;
    egui::Popup::menu(&response).show(|ui| {
        ui.set_min_width(190.0);
        theme::menu_heading(ui, theme, "THE CLIP LASTS");
        if theme::menu_row(ui, theme, "As its length suggests", "", !now.set) {
            set = Some(0.0);
        }
        for choice in [1.0, 2.0, 3.0, 4.0, 6.0, 8.0, 12.0, 16.0, 24.0, 32.0, 64.0] {
            if theme::menu_row(ui, theme, &beats(choice), "", now.set && now.beats == choice) {
                set = Some(choice as f32);
            }
        }
    });
    response.on_hover_text("How many beats the clip lasts. This keeps the clip in time with the song");
    if let Some(value) = set {
        app.run(Action::SetParam { module, param: clip::BEATS + slot, value, done: true });
    }
    let tempo = format!("{:.1} BPM", now.tempo);
    let beside = chip.right_center() + vec2(8.0, 0.0);
    text(ui.painter(), beside, Align2::LEFT_CENTER, &tempo, MONO.size(10.0), theme.ink[1]);
    let make = Rect::from_min_size(pos2(row.right() - 104.0, row.top()), vec2(104.0, 22.0));
    if theme::button(ui, Id::unique(("clip pattern", slot)), make, "Make pattern", false, theme).clicked() {
        app.run(Action::PatternOfClip { module, slot });
        app.run(Action::ShowTab(noot_app::Tab::Pattern));
    }
}
/// The height of the row of an instrument in the panel of an SF2 player.
const INSTRUMENT: f32 = 20.0;

/// The instruments of the SoundFont file that the instrument of an SF2 player came out
/// of, once the file has been read.
fn instruments_of<'a>(app: &'a App, module: &Module) -> Option<&'a Result<Vec<noot_app::Instrument>, String>> {
    app.instruments(&module.samples.first()?.as_ref()?.file)
}

/// The instrument of an SF2 player, from `top_left` down: its name, the SoundFont file it
/// came out of, and the instruments of that file to choose from.
fn instrument_rows(ui: &mut Ui, app: &mut App, theme: &Theme, module: &Module, top_left: Pos2, wide: f32) {
    let id = module.id;
    let chosen = module.samples.first().and_then(Option::as_ref);
    text(ui.painter(), top_left + vec2(0.0, 8.0), Align2::LEFT_CENTER, "INSTRUMENT", CAPS, theme.ink[2]);
    let row = Rect::from_min_size(top_left + vec2(0.0, 26.0), vec2(wide, SLOT - 2.0));
    // A SoundFont file dragged out of the browser can be dropped on the row.
    let on_row = ui.interact(row, Id::unique("instrument drop"), Sense::hover());
    if on_row.dnd_hover_payload::<Item>().is_some_and(|item| item.kind == ItemKind::SoundFont) {
        crate::browser::drop_frame(ui.painter(), row.expand2(vec2(4.0, 0.0)), 4.0, theme.sel);
        if let Some(item) = on_row.dnd_release_payload::<Item>() {
            app.run(Action::UseItem { item: Box::new((*item).clone()), on: Target::Slot { module: id, slot: 0 } });
        }
    }
    let load = Rect::from_min_size(pos2(row.right() - 104.0, row.top()), vec2(50.0, 22.0));
    let (name, ink) = match chosen {
        Some(instrument) => (instrument.name.as_str(), theme.ink[0]),
        None => ("none", theme.ink[3]),
    };
    let named = Rect::from_min_max(row.min, pos2(load.left() - 6.0, row.bottom()));
    text(&ui.painter().with_clip_rect(named), row.left_center(), Align2::LEFT_CENTER, name, STRONG, ink);
    if theme::button(ui, Id::unique("load instrument"), load, "Load", false, theme).clicked() {
        app.run(Action::Browse(Purpose::Sample { module: id, slot: 0 }));
    }
    let clear = load.translate(vec2(54.0, 0.0));
    if chosen.is_some() && theme::button(ui, Id::unique("clear instrument"), clear, "Clear", false, theme).clicked() {
        app.run(Action::ClearSample { module: id, slot: 0 });
    }

    // What is said under the name: the file, or why there is no list.
    let file = chosen.map(|instrument| instrument.file.rsplit(['/', '\\']).next().unwrap_or_default().to_string());
    let listed = instruments_of(app, module).cloned();
    let said = match (&file, &listed) {
        (None, _) => "Load a SoundFont file (.sf2) to play one of its instruments".to_string(),
        (Some(file), None) => format!("Reading {file}"),
        (Some(file), Some(Err(why))) => format!("{file} cannot be read: {why}"),
        (Some(file), Some(Ok(_))) => format!("From {file}"),
    };
    let line = Rect::from_min_size(row.left_bottom() + vec2(0.0, 2.0), vec2(wide, 20.0));
    text(&ui.painter().with_clip_rect(line), line.left_center(), Align2::LEFT_CENTER, &said, SMALL, theme.ink[1]);

    let Some(Ok(instruments)) = listed else { return };
    let in_view = ui.clip_rect();
    let first = ((in_view.top() - line.bottom()) / INSTRUMENT).floor().max(0.0) as usize;
    let last = (((in_view.bottom() - line.bottom()) / INSTRUMENT).ceil().max(0.0) as usize).min(instruments.len());
    for (place, instrument) in instruments.iter().enumerate().take(last).skip(first) {
        let rect =
            Rect::from_min_size(line.left_bottom() + vec2(0.0, place as f32 * INSTRUMENT), vec2(wide, INSTRUMENT));
        let response = ui.interact(rect, Id::unique(("instrument", place)), Sense::click());
        let is_chosen = chosen.is_some_and(|chosen| chosen.name == instrument.name);
        if is_chosen {
            ui.painter().rect_filled(rect.shrink2(vec2(0.0, 1.0)), 4.0, mix(theme.sel, 0.28, theme.well));
        } else if response.hovered() {
            ui.painter().rect_filled(rect.shrink2(vec2(0.0, 1.0)), 4.0, theme.sel2);
        }
        let number = format!("{:03}:{:03}", instrument.bank, instrument.number);
        text(ui.painter(), rect.left_center() + vec2(6.0, 0.0), Align2::LEFT_CENTER, &number, MONO, theme.ink[2]);
        let kind = if is_chosen { STRONG } else { BODY };
        let at = rect.left_center() + vec2(66.0, 0.0);
        text(&ui.painter().with_clip_rect(rect), at, Align2::LEFT_CENTER, &instrument.name, kind, theme.ink[0]);
        if response.clicked() && !is_chosen {
            app.run(Action::ChooseInstrument { module: id, instrument: place });
        }
    }
}

/// Settings of a module in the panel, from `from` down and `wide` across: the switches as
/// rows, then the knobs four to a row. `group` is the name they stand under, which a setting
/// does not say again. Gives how tall they are.
#[allow(clippy::too_many_arguments)]
pub(crate) fn settings_rows(
    ui: &mut Ui,
    app: &mut App,
    theme: &Theme,
    module: &Module,
    params: &[Param],
    from: Pos2,
    wide: f32,
    switches: &[usize],
    knobs: &[usize],
    group: &str,
) -> f32 {
    let (id, colour) = (module.id, theme::colour(module.colour));
    let at = |x: f32, y: f32| from + vec2(x, y);
    // Without the words that the name of the setting and the name of the group both start with.
    let said = |param: &Param| {
        let name = param.name.as_str();
        let shared = group.split(' ').zip(name.split(' ')).take_while(|(of_group, word)| of_group == word).count();
        let rest: Vec<&str> = name.split(' ').skip(shared).collect();
        if rest.is_empty() { name.to_string() } else { rest.join(" ") }
    };
    let mut y = 0.0;
    for &index in switches {
        let param = &params[index];
        let value = module.params.get(index).copied().unwrap_or(param.default);
        let name = said(param).to_uppercase();
        let name = text(ui.painter(), at(0.0, y + SWITCH / 2.0), Align2::LEFT_CENTER, &name, CAPS, theme.ink[1]);
        letter_marks(ui.painter(), app, theme, name.right_top() + vec2(4.0, -2.0), id, index);
        let marks = app.letters_of(id, index).len().min(3) as f32 * 12.0;
        let beside = wide - name.width() - 12.0 - marks;
        // A right-click on the name of a switch has the menu a knob has.
        let name = ui.interact(name.expand(4.0), Id::unique(("switch name", index)), Sense::click());
        let chosen = knob_menu(&name, app, theme, id, index, param);
        chosen.into_iter().for_each(|action| app.run(action));
        let labels: Vec<&str> = param.labels.as_slice().iter().map(|l| l.as_str()).collect();
        // The positions lie side by side where there are few of them and they fit beside the name.
        let chosen = if labels.len() <= 4 && theme::segmented_width(ui.painter(), &labels) <= beside {
            let from = at(wide - theme::segmented_width(ui.painter(), &labels), y + 7.0);
            theme::segmented(ui, from, &labels, value.round() as usize, theme).map(|i| i as f32)
        } else {
            // One position is shown, with a button to each side. There is room for the longest name.
            let needs = |label: &&str| theme::width(ui.painter(), label, MONO.size(12.0)) + 12.0;
            let room = labels.iter().map(needs).fold(40.0, f32::max);
            let from = at(wide - theme::STEPPER - (room - 40.0), y + 8.0);
            let (id, shown) = (Id::unique(("switch", index)), labels[value.round() as usize]);
            let step = theme::stepper_of(ui, id, from, shown, room, theme);
            (step != 0).then_some(value + step as f32)
        };
        if let Some(value) = chosen {
            app.run(Action::SetParam { module: id, param: index, value, done: true });
        }
        y += SWITCH;
    }
    for (n, &index) in knobs.iter().enumerate() {
        let param = &params[index];
        let cell = Rect::from_min_size(at((n % 4) as f32 * (wide / 4.0), y + (n / 4) as f32 * CELL.y), CELL);
        // A plugin can have thousands.
        if !ui.is_rect_visible(cell) {
            continue;
        }
        let centre = pos2(cell.center().x, cell.top() + 24.0);
        let value = module.params.get(index).copied().unwrap_or(param.default);
        let at = knob_at(module, index, param);
        // A knob that does nothing while the switch of its group is off is grey. It still turns.
        let waits = app.waits_for(id, index);
        let (colour, ink) =
            if waits.is_some() { (theme.m[5], [theme.ink[2]; 2]) } else { (colour, [theme.ink[0], theme.ink[1]]) };
        let (turned, knob) = theme::dial_with(ui, Id::unique(("panel knob", index)), centre, at, colour, theme, 1.0);
        if let Some(action) = turn(module, index, param, turned) {
            app.run(action);
        }
        moving_ring(ui.painter(), app, theme, module, index, param, centre, 1.0);
        let chosen = knob_menu(&knob, app, theme, id, index, param);
        let (name, under) = (said(param).to_uppercase(), centre + vec2(0.0, 25.0));
        let (middle, small, wide) = (Align2::CENTER_CENTER, CAPS.size(8.5), CELL.x - 4.0);
        let all = theme::text_within(ui.painter(), under, middle, &name, small, ink[1], wide, 2);
        letter_marks(ui.painter(), app, theme, centre + vec2(11.0, -19.0), id, index);
        let waits = waits.map(|switch| format!("Does nothing while \"{switch}\" is off"));
        let hint = waits.or(app.moved_by(id, index)).or((!all).then(|| param.name.as_str().to_string()));
        if let Some(hint) = hint {
            knob.on_hover_text(hint);
        }
        chosen.into_iter().for_each(|action| app.run(action));
        let held = module.beats.get(&index);
        let shown =
            held.map_or_else(|| app.in_words(id, index, value), |beats| LENGTHS[nearest_length(*beats)].1.into());
        text(ui.painter(), centre + vec2(0.0, 39.0), Align2::CENTER_CENTER, &shown, MONO.size(10.0), ink[0]);
        if can_be_in_beats(param) {
            // A time is held in milliseconds, or in beats so that it follows the tempo.
            let chip = Rect::from_min_size(cell.min + vec2(1.0, 2.0), vec2(26.0, 12.0));
            let (unit, fill, ink) = match held {
                Some(_) => ("BEAT", theme.sel, Color32::WHITE),
                None => ("MS", theme.m[1], theme.ink[2]),
            };
            ui.painter().rect(chip, 3.0, fill, Stroke::new(1.0, theme.m[5]), StrokeKind::Inside);
            text(ui.painter(), chip.center(), Align2::CENTER_CENTER, unit, CAPS.size(7.5), ink);
            if ui.interact(chip, Id::unique(("beats", index)), Sense::click()).clicked() {
                app.run(Action::HoldInBeats { module: id, param: index, on: held.is_none() });
            }
        }
        // The dot puts this knob on the module's box in the graph, or takes it off.
        let pin = Rect::from_center_size(pos2(cell.right() - 14.0, cell.top() + 8.0), vec2(14.0, 14.0));
        let on_box = module.small.contains(&index);
        ui.painter().circle(pin.center(), 3.5, if on_box { colour } else { theme.m[1] }, Stroke::new(1.0, theme.m[5]));
        if ui.interact(pin, Id::unique(("pin", index)), Sense::click()).clicked() {
            app.run(Action::ToggleSmall { module: id, param: index });
        }
    }
    y + settings_height(0, knobs.len())
}

/// How tall `settings_rows` draws so many switches and knobs.
fn settings_height(switches: usize, knobs: usize) -> f32 {
    switches as f32 * SWITCH + knobs.div_ceil(4) as f32 * CELL.y
}

/// The switches and the knobs of a group of settings (`part::GROUP`), each in the order given.
fn grouped(part: &Part, params: &[Param]) -> (Vec<usize>, Vec<usize>) {
    let named = part.params.as_slice().iter().map(|param| *param as usize);
    named.partition(|param| !params[*param].labels.as_slice().is_empty())
}

/// The gap between the name of a group of settings and its first row, and under its last.
const UNDER_NAME: f32 = 14.0;
const UNDER_GROUP: f32 = 12.0;

/// Every setting of a module, laid out from its descriptor.
fn module_panel(
    ui: &mut Ui,
    app: &mut App,
    theme: &Theme,
    editing: &mut Option<(Id, String)>,
    id: noot_doc::Id,
    panel: Rect,
) {
    let Some(module) = app.doc().module(id).cloned() else { return };
    let params = app.descriptor(&module.kind).map_or(&[][..], |d| d.params.as_slice());
    let is_switch = |p: &Param| !p.labels.as_slice().is_empty();
    let parts = app.view_parts(&module.kind);
    // The beats of a clip are beside its slot.
    let beside = |i: usize| module.kind == CLIP_PLAYER && i >= clip::BEATS;
    let below: Vec<usize> =
        (0..params.len()).filter(|i| !beside(*i) && !parts.iter().any(|part| crate::parts::alone(part, *i))).collect();
    let (switches, mut knobs): (Vec<usize>, Vec<usize>) = below.into_iter().partition(|i| is_switch(&params[*i]));
    // The volume of a module is the last of its knobs, wherever it is in the list of its settings.
    if !is_plugin(&module.kind) {
        knobs.sort_by_key(|i| params[*i].name.as_str() == "volume");
    }
    let plays_sound_fonts = module.kind == noot_app::SF2_PLAYER;
    let samples = if plays_sound_fonts {
        let instruments = instruments_of(app, &module).and_then(|listed| listed.as_ref().ok()).map_or(0, Vec::len);
        56.0 + SLOT + instruments as f32 * INSTRUMENT
    } else if module.samples.is_empty() {
        0.0
    } else {
        let clips = (0..module.samples.len()).filter(|slot| app.clip(id, *slot).is_some()).count();
        34.0 + (module.samples.len() + clips) as f32 * SLOT
    };
    let modulator = app.is_modulator(&module);
    let moving = if modulator { 98.0 + app.moves(id).len() as f32 * MOVE } else { 0.0 };
    // The window of a plugin, why it does not run, and a way to find one of many settings.
    let plugin = is_plugin(&module.kind);
    let (window, problem) = (app.plugin_window(id), app.plugin_problem(id));
    let finds = plugin && knobs.len() + switches.len() > MANY;
    let of_plugin = (window.is_some() || finds || problem.is_some()) as u32 as f32 * 34.0
        + plugin as u32 as f32 * 34.0
        + problem.is_some() as u32 as f32 * PROBLEM;
    let like = app.view.settings_like.to_lowercase();
    let wanted = |i: &usize| !finds || params[*i].name.as_str().to_lowercase().contains(&like);
    let (switches, knobs): (Vec<usize>, Vec<usize>) =
        (switches.into_iter().filter(wanted).collect(), knobs.into_iter().filter(wanted).collect());
    // A group with the name of the part before it stands under the name of that part. A group
    // that starts with a switch of its own name has the row of that switch for its name.
    let named = |n: usize| {
        let name = parts[n].name.as_str();
        let first = parts[n].params.as_slice().first().map(|param| &params[*param as usize]);
        let own_switch = first.is_some_and(|param| !param.labels.as_slice().is_empty() && param.name.as_str() == name);
        !own_switch && (n == 0 || parts[n - 1].name.as_str() != name)
    };
    let tall = |(n, part): (usize, &Part)| match part.kind {
        part::GROUP => {
            let (switches, knobs) = grouped(part, params);
            named(n) as u32 as f32 * UNDER_NAME + settings_height(switches.len(), knobs.len()) + UNDER_GROUP
        }
        _ => crate::parts::height(ui, &module, part),
    };
    let drawn: f32 = parts.iter().enumerate().map(tall).sum();
    let takes_notes = if app.takes_notes(id) { PLAYER + 8.0 } else { 0.0 };
    let height = 150.0
        + of_plugin
        + takes_notes
        + moving
        + drawn
        + settings_height(switches.len(), knobs.len())
        + samples
        + 100.0
        + match (app.versions(&module.kind).is_empty(), app.view.versions == Some(id)) {
            (true, _) => 0.0,
            (false, false) => VERSIONS,
            (false, true) => VERSIONS + VERSIONS_SHOWN,
        };
    let colour = theme::colour(module.colour);

    crate::scrolled(ui, panel, "module panel", height, |ui, origin| {
        let at = |x: f32, y: f32| origin + vec2(x, y);
        let wide = panel.width() - 32.0;
        ui.painter().rect_filled(Rect::from_min_size(origin, vec2(panel.width(), 3.0)), 0.0, colour);

        let field = Rect::from_min_size(at(16.0, 14.0), vec2(190.0, 26.0));
        if let Some(name) = theme::text_field(ui, Id::unique(("module name", id)), field, &module.name, editing) {
            app.run(Action::RenameModule { id, name });
        }
        let help = Rect::from_min_size(at(214.0, 15.0), vec2(24.0, 24.0));
        let help = theme::button(ui, Id::unique("panel help"), help, "?", false, theme);
        if crate::tip(app, help, &Action::HelpForSelected).clicked() {
            app.run(Action::HelpForSelected);
        }
        let flags =
            [("M", Flag::Mute, module.mute), ("S", Flag::Solo, module.solo), ("B", Flag::Bypass, module.bypass)];
        for (i, (letter, flag, on)) in flags.into_iter().enumerate() {
            let button = Rect::from_min_size(at(panel.width() - 100.0 + i as f32 * 28.0, 15.0), vec2(24.0, 24.0));
            if theme::button(ui, Id::unique(("panel flag", letter)), button, letter, on, theme).clicked() {
                app.run(Action::Toggle(id, flag));
            }
        }
        let freeze = Rect::from_min_size(at(panel.width() - 128.0, 15.0), vec2(24.0, 24.0));
        let freeze = theme::button(ui, Id::unique("panel freeze"), freeze, "F", module.frozen.is_some(), theme);
        if crate::tip(app, freeze, &Action::FreezeSelected).clicked() {
            app.run(Action::Freeze(id));
        }
        let mut kind = app.descriptor(&module.kind).map_or(module.kind.clone(), |d| d.name.as_str().to_string());
        if let Some((number, of)) = app.version(&module.kind).filter(|(number, of)| number < of) {
            kind += &format!(", version {number} of {of}");
        }
        if let Some(maker) = app.maker(&module.kind) {
            kind += &format!(" by {maker}");
        }
        if app.is_frozen(id) {
            kind += ", frozen";
        }
        text(ui.painter(), at(18.0, 54.0), Align2::LEFT_CENTER, &kind, BODY.size(11.0), theme.ink[1]);
        let level = format!("PEAK {}", crate::decibels(app.meter(id).peak));
        text(ui.painter(), at(panel.width() - 16.0, 54.0), Align2::RIGHT_CENTER, &level, MONO.size(10.0), theme.ink[1]);

        for (i, choice) in theme::PALETTE.into_iter().enumerate() {
            let swatch = Rect::from_min_size(at(16.0 + i as f32 * 24.0, 70.0), vec2(20.0, 20.0));
            ui.painter().rect_filled(swatch, 5.0, theme::colour(choice));
            if choice == module.colour {
                ui.painter().rect_stroke(swatch.expand(2.0), 6.0, Stroke::new(1.5, theme.ink[0]), StrokeKind::Outside);
            }
            if ui.interact(swatch, Id::unique(("colour", i)), Sense::click()).clicked() {
                app.run(Action::RecolourModule { id, colour: choice });
            }
        }

        if app.descriptor(&module.kind).is_some_and(|d| !d.params.as_slice().is_empty()) {
            let button = Rect::from_min_size(at(panel.width() - 16.0 - 80.0 - 8.0 - 68.0, 67.0), vec2(68.0, 26.0));
            if theme::button(ui, Id::unique("panel random"), button, "Random", false, theme).clicked() {
                app.run(Action::Randomise(id));
            }
        }

        // The presets for this kind of module: those that come with it, and those that were saved.
        let presets = app.presets_for(&module.kind);
        if !presets.is_empty() {
            let button = Rect::from_min_size(at(panel.width() - 16.0 - 80.0, 67.0), vec2(80.0, 26.0));
            let button = theme::button(ui, Id::unique("panel presets"), button, "Presets", false, theme);
            let mut chosen = None;
            egui::Popup::menu(&button).show(|ui| {
                ui.set_min_width(180.0);
                egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                    for item in presets {
                        let saved = if item.path.as_os_str().is_empty() { "" } else { "saved" };
                        if theme::menu_row(ui, theme, &item.name, saved, false) {
                            chosen = Some(item);
                        }
                    }
                });
            });
            if let Some(item) = chosen {
                app.run(Action::UseItem { item: Box::new(item), on: Target::Module(id) });
            }
        }

        let mut y = 112.0;
        if let Some(why) = &problem {
            let why = format!("It does not run: {why}");
            let (from, top) = (at(16.0, y - 8.0), Align2::LEFT_TOP);
            theme::text_within(ui.painter(), from, top, &why, BODY.size(11.0), theme.rec, wide, 3);
            y += PROBLEM;
        }
        let button = Rect::from_min_size(at(16.0, y - 13.0), vec2(130.0, 26.0));
        if problem.is_some() {
            if theme::button(ui, Id::unique("start plugin"), button, "Start it again", false, theme).clicked() {
                app.run(Action::StartPlugin(id));
            }
        } else if let Some(open) = window {
            let words = if open { "Close its window" } else { "Open its window" };
            if theme::button(ui, Id::unique("plugin window"), button, words, open, theme).clicked() {
                app.run(Action::PluginWindow(id));
            }
            if let Some(inside) = app.plugin_window_docked(id) {
                let (words, does) = match inside {
                    true => ("Undock its window", "Makes it a window of its own, beside the window of the program"),
                    false => ("Dock its window", "Puts it into the window of the program"),
                };
                let button = button.translate(vec2(button.width() + 8.0, 0.0));
                if theme::button(ui, Id::unique("dock plugin window"), button, words, false, theme)
                    .on_hover_text(does)
                    .clicked()
                {
                    app.run(Action::DockPluginWindow(id));
                }
            }
        }
        if finds {
            let field = Rect::from_min_size(at(panel.width() - 16.0 - 190.0, y - 13.0), vec2(190.0, 26.0));
            let like = app.view.settings_like.clone();
            let typed = theme::text_field(ui, Id::unique("settings like"), field, &like, editing);
            if like.is_empty() && !matches!(editing, Some((id, _)) if *id == Id::unique("settings like")) {
                text(
                    ui.painter(),
                    field.left_center() + vec2(8.0, 0.0),
                    Align2::LEFT_CENTER,
                    "Find a setting",
                    BODY,
                    theme.ink[2],
                );
            }
            if let Some(like) = typed {
                app.run(Action::FindSettings(like));
            }
        }
        if window.is_some() || finds || problem.is_some() {
            y += 34.0;
        }
        // Only on Linux can a plugin run in a process of its own. A plugin for Windows
        // always does there.
        if plugin && app.runs_under_wine(&module.kind) {
            let words = "Runs under Wine, in its own process";
            text(ui.painter(), at(16.0, y), Align2::LEFT_CENTER, words, BODY, theme.ink[2]);
            y += 34.0;
        } else if plugin && cfg!(target_os = "linux") {
            let button = Rect::from_min_size(at(16.0, y - 13.0), vec2(190.0, 26.0));
            let apart = app.plugin_is_apart(&module.kind);
            let pressed = theme::button(ui, Id::unique("plugin apart"), button, "In its own process", apart, theme);
            let about = "A crash there cannot harm the program. This holds for every module of this plugin";
            if pressed.on_hover_text(about).clicked() {
                app.run(Action::PluginApart(id));
            }
            y += 34.0;
        }
        if takes_notes > 0.0 {
            let words = "PLAYS THE PART OF";
            text(ui.painter(), at(16.0, y), Align2::LEFT_CENTER, words, CAPS, theme.ink[2]);
            let button = Rect::from_min_size(at(panel.width() - 16.0 - 190.0, y - 13.0), vec2(190.0, 26.0));
            plays_button(ui, app, theme, &module, button);
            y += takes_notes;
        }
        if modulator {
            y += moves_list(ui, app, theme, id, at(16.0, y), wide) + 10.0;
        }
        // The parts that suit the module: its envelopes as shapes, its bands as sliders, what
        // it puts out as it moves, what its meter reads. Every setting has its knob below.
        let mut meters = 0;
        for (n, part) in parts.iter().enumerate() {
            if part.kind == part::GROUP {
                let name = part.name.as_str();
                if named(n) {
                    text(ui.painter(), at(16.0, y), Align2::LEFT_CENTER, &name.to_uppercase(), CAPS, theme.ink[2]);
                    y += UNDER_NAME;
                }
                let (switches, knobs) = grouped(part, params);
                y += settings_rows(ui, app, theme, &module, params, at(16.0, y), wide, &switches, &knobs, name);
                y += UNDER_GROUP;
                continue;
            }
            let tall = crate::parts::height(ui, &module, part);
            let place = Rect::from_min_size(at(16.0, y - 7.0), vec2(wide, tall));
            crate::parts::show(ui, app, theme, &module, part, meters, place, editing);
            meters += part.readings();
            y += tall;
        }
        // A module whose parts show all it has, has nothing to list here.
        if !(switches.is_empty() && knobs.is_empty()) {
            text(ui.painter(), at(16.0, y), Align2::LEFT_CENTER, "SETTINGS", CAPS, theme.ink[2]);
        }
        y += UNDER_NAME;
        y += settings_rows(ui, app, theme, &module, params, at(16.0, y), wide, &switches, &knobs, "") + 8.0;

        if plays_sound_fonts {
            instrument_rows(ui, app, theme, &module, at(16.0, y), wide);
            y += samples;
        } else if !module.samples.is_empty() {
            // A long file is played from the disk: it is not a sample, and is not edited.
            // A voice bank is read from the disk as well.
            let bank = app.sings_with_a_bank(id);
            let files = app.plays_files(id) || bank;
            let heading = if bank {
                "BANK FOLDER OR ZIP FILE"
            } else if files {
                "LONG FILE"
            } else {
                "SAMPLES"
            };
            text(ui.painter(), at(16.0, y + 8.0), Align2::LEFT_CENTER, heading, CAPS, theme.ink[2]);
            y += 26.0;
            for (slot, sample) in module.samples.iter().enumerate() {
                let row = Rect::from_min_size(at(16.0, y), vec2(wide, SLOT - 2.0));
                // A sample dragged out of the browser can be dropped on a slot.
                let on_row = ui.interact(row, Id::unique(("slot drop", slot)), Sense::hover());
                if on_row.dnd_hover_payload::<Item>().is_some_and(|item| item.kind == ItemKind::Sample) {
                    crate::browser::drop_frame(ui.painter(), row.expand2(vec2(4.0, 0.0)), 4.0, theme.sel);
                    if let Some(item) = on_row.dnd_release_payload::<Item>() {
                        app.run(Action::UseItem {
                            item: Box::new((*item).clone()),
                            on: Target::Slot { module: id, slot },
                        });
                    }
                }
                let number = format!("{:02}", slot + 1);
                text(ui.painter(), row.left_center(), Align2::LEFT_CENTER, &number, MONO, theme.ink[2]);
                let (name, ink) = match sample {
                    Some(sample) => (sample.name.as_str(), theme.ink[0]),
                    None => ("empty", theme.ink[3]),
                };
                // A name that is too long for the room before the buttons is cut off there.
                // The whole name shows when the pointer is over the row.
                let named = row.left_center() + vec2(26.0, 0.0);
                let room = row.right() - 164.0 - named.x;
                if !theme::text_within(ui.painter(), named, Align2::LEFT_CENTER, name, BODY, ink, room, 1) {
                    on_row.on_hover_text(name);
                }
                let load = Rect::from_min_size(pos2(row.right() - 104.0, row.top()), vec2(50.0, 22.0));
                if theme::button(ui, Id::unique(("load", slot)), load, "Load", false, theme).clicked() {
                    app.run(Action::Browse(Purpose::Sample { module: id, slot }));
                }
                let clear = load.translate(vec2(54.0, 0.0));
                if sample.is_some()
                    && theme::button(ui, Id::unique(("clear", slot)), clear, "Clear", false, theme).clicked()
                {
                    app.run(Action::ClearSample { module: id, slot });
                }
                // An empty slot can be recorded into.
                let records = app.recording_to_slot(id, slot);
                let words = if records { "Stop" } else { "Rec" };
                let loops = app.loop_now(id, slot).is_some();
                if (sample.is_none() && !files && !loops || records)
                    && theme::button(ui, Id::unique(("record", slot)), clear, words, records, theme).clicked()
                {
                    app.run(Action::RecordToSlot { module: id, slot });
                }
                let edit = load.translate(vec2(-54.0, 0.0));
                if sample.is_some()
                    && !files
                    && theme::button(ui, Id::unique(("edit", slot)), edit, "Edit", false, theme).clicked()
                {
                    app.run(Action::EditSample { module: id, slot });
                }
                y += SLOT;
                if let Some(clip) = app.clip(id, slot) {
                    clip_row(ui, app, theme, id, slot, clip, row.translate(vec2(0.0, SLOT)));
                    y += SLOT;
                }
            }
            y += 8.0;
        }

        let new_pattern = Rect::from_min_size(at(16.0, y + 8.0), vec2(110.0, 26.0));
        if theme::button(ui, Id::unique("panel pattern"), new_pattern, "New pattern", false, theme).clicked() {
            app.run(Action::AddPattern(id));
            app.run(Action::ShowTab(noot_app::Tab::Pattern));
        }
        // The settings as they are now, as a file the browser lists for modules of this kind.
        let preset = Rect::from_min_size(new_pattern.right_top() + vec2(8.0, 0.0), vec2(100.0, 26.0));
        if theme::button(ui, Id::unique("panel preset"), preset, "Save preset", false, theme).clicked() {
            app.run(Action::Browse(Purpose::Preset { module: id }));
        }
        let delete = Rect::from_min_size(at(panel.width() - 16.0 - 110.0, y + 8.0), vec2(110.0, 26.0));
        if theme::button(ui, Id::unique("panel delete"), delete, "Delete module", false, theme).clicked() {
            app.run(Action::DeleteSelected);
        }
        groups_around(ui, app, theme, id, module.group, at(16.0, y + 46.0), panel.width() - 32.0);
        versions_of(ui, app, theme, &module, at(16.0, y + 84.0));
    });
}

/// How much room the row "Versions" takes at the bottom of the panel of a module, and how
/// much more the versions take when they are shown.
const VERSIONS: f32 = 34.0;
const VERSIONS_SHOWN: f32 = 62.0;

/// The versions of a module that has more than one, at the very bottom of its panel. They
/// are hidden until they are asked for, because the newest is nearly always the one to use.
fn versions_of(ui: &Ui, app: &mut App, theme: &Theme, module: &noot_doc::Module, from: Pos2) {
    let versions = app.versions(&module.kind).to_vec();
    if versions.is_empty() {
        return;
    }
    let shown = app.view.versions == Some(module.id);
    let label = if shown { "Hide versions" } else { "Versions" };
    let toggle = Rect::from_min_size(from, vec2(theme::width(ui.painter(), label, BODY) + 20.0, 24.0));
    if theme::flat_button(ui, Id::unique("panel versions"), toggle, label, theme).clicked() {
        app.run(Action::ShowVersions((!shown).then_some(module.id)));
    }
    if !shown {
        return;
    }
    let mut next = from + vec2(0.0, 30.0);
    for (at, kind) in versions.iter().enumerate() {
        let newest = if at + 1 == versions.len() { " (newest)" } else { "" };
        let label = format!("Version {}{newest}", at + 1);
        let button = Rect::from_min_size(next, vec2(theme::width(ui.painter(), &label, BODY) + 24.0, 26.0));
        let in_use = *kind == module.kind;
        if theme::button(ui, Id::unique(("panel version", at)), button, &label, in_use, theme).clicked() {
            app.run(Action::UseVersion { id: module.id, kind: kind.to_string() });
        }
        next.x = button.right() + 8.0;
    }
    let note = "A setting that both versions have keeps its value.";
    text(ui.painter(), from + vec2(2.0, 72.0), Align2::LEFT_CENTER, note, SMALL, theme.ink[1]);
}

/// The group that a module or a group is in, with the way out of it, or the groups it can be
/// put into.
fn groups_around(
    ui: &Ui,
    app: &mut App,
    theme: &Theme,
    id: noot_doc::Id,
    inside: Option<noot_doc::Id>,
    from: Pos2,
    wide: f32,
) {
    let doc = app.doc().clone();
    let mut next = Rect::from_min_size(from, vec2(0.0, 26.0));
    if let Some(group) = inside.and_then(|group| doc.group(group)) {
        let inside = format!("In the group {}", group.name);
        let said = text(ui.painter(), next.left_center(), Align2::LEFT_CENTER, &inside, BODY, theme.ink[1]);
        let out = Rect::from_min_size(pos2(said.right() + 10.0, next.top()), vec2(80.0, 26.0));
        if theme::button(ui, Id::unique("panel out of group"), out, "Take out", false, theme).clicked() {
            app.run(Action::PutInGroup { id, group: None });
        }
        return;
    }
    for group in doc.groups.iter().filter(|group| !doc.groups_of(group.id).contains(&id)) {
        let label = format!("Into {}", group.name);
        // As many as there is room for on the row.
        let across = theme::width(ui.painter(), &label, BODY) + 24.0;
        if next.left() + across > from.x + wide {
            break;
        }
        let into = Rect::from_min_size(next.left_top(), vec2(across, 26.0));
        if theme::button(ui, Id::unique(("panel into", group.id)), into, &label, false, theme).clicked() {
            app.run(Action::PutInGroup { id, group: Some(group.id) });
        }
        next = next.translate(vec2(across + 8.0, 0.0));
    }
}

/// The settings of a control link: what it moves, how far and with what shape.
/// What a modulator moves, in its panel: each setting with how far its link takes it, and a
/// way to have it move another. Choosing a line shows that link. Gives how tall the list is.
fn moves_list(ui: &Ui, app: &mut App, theme: &Theme, id: noot_doc::Id, from: Pos2, wide: f32) -> f32 {
    let moves = app.moves(id);
    text(ui.painter(), from, Align2::LEFT_CENTER, "MOVES", CAPS, theme.ink[2]);
    let mut y = 14.0;
    if moves.is_empty() {
        let words = "Nothing yet. Drag from its port onto a knob, or:";
        text(ui.painter(), from + vec2(0.0, y + 10.0), Align2::LEFT_CENTER, words, BODY, theme.ink[1]);
        y += 24.0;
    }
    for (link, setting, range) in &moves {
        let row = Rect::from_min_size(from + vec2(0.0, y), vec2(wide, MOVE - 2.0));
        let over = ui.interact(row, Id::unique(("moves", *link)), Sense::click());
        if over.hovered() {
            ui.painter().rect_filled(row.expand2(vec2(6.0, 0.0)), 4.0, theme.hi);
        }
        let range = text(ui.painter(), row.right_center(), Align2::RIGHT_CENTER, range, MONO.size(10.0), theme.ink[1]);
        // The name has the room that how far it is moved leaves.
        let (left, room) = (Align2::LEFT_CENTER, range.left() - 8.0 - row.left());
        theme::text_within(ui.painter(), row.left_center(), left, setting, BODY, theme.ink[0], room, 1);
        if over.clicked() {
            app.run(Action::Select(Selected::Link(*link)));
        }
        y += MOVE;
    }
    let add = Rect::from_min_size(from + vec2(0.0, y + 4.0), vec2(170.0, 24.0));
    let button = theme::button(ui, Id::unique("move another"), add, "Move another setting", false, theme);
    let mut chosen = None;
    egui::Popup::menu(&button).show(|ui| {
        ui.set_min_width(240.0);
        egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
            let doc = app.doc();
            for other in doc.modules.iter().filter(|other| other.id != id) {
                let params = app.descriptor(&other.kind).map_or(&[][..], |d| d.params.as_slice());
                if !params.is_empty() {
                    theme::menu_heading(ui, theme, &other.name.to_uppercase());
                }
                for (param, about) in params.iter().enumerate() {
                    let linked = |l: &std::sync::Arc<noot_doc::Link>| {
                        l.kind == LinkKind::Control && (l.from, l.to, l.to_port) == (id, other.id, param)
                    };
                    let moved = if doc.links.iter().any(linked) { "moved" } else { "" };
                    if theme::menu_row(ui, theme, about.name.as_str(), moved, false) {
                        chosen = Some((other.id, param));
                    }
                }
            }
        });
    });
    if let Some((to, param)) = chosen {
        app.run(Action::AddControl { from: id, to, param });
    }
    y + 32.0
}

/// The menu of a knob, on a right-click: it tags the setting for the controller editor, has
/// the MIDI hardware learn it, or links it to a modulator, which then moves it. Gives what
/// was chosen.
pub(crate) fn knob_menu(
    knob: &egui::Response,
    app: &App,
    theme: &Theme,
    id: noot_doc::Id,
    index: usize,
    param: &Param,
) -> Vec<Action> {
    let mut chosen = Vec::new();
    knob.context_menu(|ui| {
        ui.set_min_width(220.0);
        chosen.extend(tag_row(ui, app, theme, id, index).map(|on| Action::TagParam { module: id, param: index, on }));
        chosen.extend(learn_row(ui, app, theme, id, index));
        // A line across the whole song for this setting. It is drawn in the song editor.
        let about = if app.doc().automation_of(id, index).is_some() { "has one" } else { "" };
        if theme::menu_row(ui, theme, "Automation track in the song", about, false) {
            chosen.push(Action::AddAutomation { module: id, param: index });
        }
        ui.separator();
        chosen.extend(letter_grid(ui, app, theme, id, index));
        ui.separator();
        theme::menu_heading(ui, theme, &format!("MOVE {} WITH", param.name.as_str().to_uppercase()));
        let doc = app.doc();
        for modulator in doc.modules.iter().filter(|m| app.is_modulator(m)) {
            let linked = |l: &std::sync::Arc<noot_doc::Link>| {
                l.kind == LinkKind::Control && (l.from, l.to, l.to_port) == (modulator.id, id, index)
            };
            let about = if doc.links.iter().any(linked) { "linked" } else { "" };
            if theme::menu_row(ui, theme, &modulator.name, about, false) {
                chosen.push(Action::AddControl { from: modulator.id, to: id, param: index });
            }
        }
        // A new LFO, linked to this setting already.
        if theme::menu_row(ui, theme, "Add an LFO here", "", false) {
            chosen.push(Action::AddLfoFor { module: id, param: index });
        }
    });
    chosen
}

/// The letters in the menu of a setting, as a grid. A click gives the setting to a letter, or
/// takes it out of a letter that has it. A click with Shift clears the letter first, so
/// that it moves only this setting. Gives what was chosen.
fn letter_grid(ui: &mut Ui, app: &App, theme: &Theme, module: noot_doc::Id, param: usize) -> Option<Action> {
    let target = noot_doc::ParamRef { module, param };
    let doc = app.doc();
    let free = ('A'..='Z').find(|letter| !doc.letters.contains_key(letter));
    theme::menu_heading(ui, theme, "LETTER");
    let wide = ui.available_width();
    let (grid, _) = ui.allocate_exact_size(vec2(wide, 48.0), Sense::hover());
    let pitch = (wide - 12.0) / 13.0;
    let mut chosen = None;
    for (i, letter) in noot_doc::LETTERS.enumerate() {
        let corner = grid.min + vec2(6.0 + (i % 13) as f32 * pitch, (i / 13) as f32 * 24.0 + 2.0);
        let rect = Rect::from_min_size(corner, vec2(pitch - 2.0, 20.0));
        let of = doc.letters.get(&letter);
        let has = of.is_some_and(|of| of.moves.iter().any(|assignment| assignment.target == target));
        let button = ui.interact(rect, ui.scope_id().with(("letter", letter)), Sense::click());
        // Filled: the letter has this setting. An outline: it is in use. Flat: it is free.
        let (fill, ink, line) = match (has, of.is_some()) {
            (true, _) => (theme.control, Color32::WHITE, theme.control),
            (false, true) => (theme.m[1], theme.control, theme.control),
            (false, false) => (theme.m[2], theme.ink[1], theme.m[4]),
        };
        let fill = if button.hovered() && !has { theme.hi } else { fill };
        ui.painter().rect_filled(rect, 4.0, fill);
        ui.painter().rect_stroke(rect, 4.0, Stroke::new(1.0, line), egui::StrokeKind::Inside);
        text(ui.painter(), rect.center(), Align2::CENTER_CENTER, &letter.to_string(), STRONG.size(11.0), ink);
        // The first free letter has a mark under it.
        if free == Some(letter) {
            ui.painter().hline(rect.x_range().shrink(4.0), rect.bottom() + 1.5, Stroke::new(1.5, theme.accent));
        }
        let does = app.letter_head(letter);
        let tip = match (has, of.is_some()) {
            (true, _) => format!("{letter} moves this setting. A click takes it out. Shift and a click: only this"),
            (false, true) if does.is_empty() => format!("{letter} has a column and moves nothing yet"),
            (false, true) => format!("{letter} moves {does}. Shift and a click clears it first"),
            (false, false) => format!("{letter} is free"),
        };
        if button.on_hover_text(tip).clicked() {
            let alone = ui.input(|i| i.modifiers.shift);
            chosen = Some(Action::AssignLetter { letter, target, alone });
            ui.close();
        }
    }
    let how = match free {
        Some(_) => "Click: give or take. Shift and click: only this setting",
        None => "All 26 letters are in use. The setting can join one",
    };
    ui.label(egui::RichText::new(how).size(9.5).color(theme.ink[2]));
    chosen
}

/// The letters that move a setting, as small marks from `at` on to the right.
pub(crate) fn letter_marks(
    painter: &egui::Painter,
    app: &App,
    theme: &Theme,
    at: Pos2,
    module: noot_doc::Id,
    param: usize,
) {
    for (i, letter) in app.letters_of(module, param).into_iter().take(3).enumerate() {
        let rect = Rect::from_min_size(at + vec2(i as f32 * 12.0, 0.0), vec2(11.0, 11.0));
        painter.rect_filled(rect, 3.0, theme.control);
        let kind = STRONG.size(8.0);
        text(painter, rect.center(), Align2::CENTER_CENTER, &letter.to_string(), kind, Color32::WHITE);
    }
}

/// The row of the menu of a setting that tags it for the controller editor, or takes the
/// tag off. Gives what the tag is to be, when it is clicked.
fn tag_row(ui: &mut Ui, app: &App, theme: &Theme, module: noot_doc::Id, param: usize) -> Option<bool> {
    let tagged = app.doc().tagged.contains(&noot_doc::ParamRef { module, param });
    let words = if tagged { "Take the tag off" } else { "Tag for the controller editor" };
    theme::menu_row(ui, theme, words, if tagged { "tagged" } else { "" }, false).then_some(!tagged)
}

/// The row of the menu of a setting that has a control of the MIDI hardware learn to move
/// it, or forget the one that does. Gives what is to be done, when it is clicked.
fn learn_row(ui: &mut Ui, app: &App, theme: &Theme, module: noot_doc::Id, param: usize) -> Option<Action> {
    let target = noot_doc::MidiTarget::Param(noot_doc::ParamRef { module, param });
    if let Some(link) = app.learned(target) {
        let forget = theme::menu_row(ui, theme, "Forget the MIDI control", &noot_app::midi_name(link), false);
        return forget.then_some(Action::ForgetMidi(target));
    }
    let about = if app.learning() == Some(target) { "move a control" } else { "" };
    theme::menu_row(ui, theme, "MIDI learn", about, false).then_some(Action::LearnMidi(target))
}

fn control_panel(ui: &mut Ui, app: &mut App, theme: &Theme, id: noot_doc::Id, panel: Rect) {
    let Some((link, from, to, about)) = app.control(id) else { return };
    let (link, from, to) = (noot_doc::Link::clone(link), from.clone(), to.clone());
    let control = link.control.unwrap_or(whole_range(about));
    let at = |x: f32, y: f32| panel.min + vec2(x, y);
    let painter = ui.painter();
    let setting = about.name.as_str();
    text(painter, at(16.0, 26.0), Align2::LEFT_CENTER, "Control link", STRONG.size(14.0), theme.ink[0]);
    let ends = format!("{} moves {} {setting}", from.name, to.name);
    let wide = panel.width() - 32.0;
    theme::text_within(painter, at(16.0, 50.0), Align2::LEFT_CENTER, &ends, BODY, theme.ink[1], wide, 1);
    painter.hline(panel.x_range().shrink(16.0), at(0.0, 64.0).y, Stroke::new(2.0, theme.control));
    let caption = |ui: &Ui, y: f32, words: &str| {
        text(ui.painter(), at(16.0, y), Align2::LEFT_CENTER, words, CAPS.size(8.5), theme.ink[1]);
    };
    // A knob with a name and its value under it. Returns what it was turned to, from 0 to 1
    // of its travel, and whether the turning is over.
    let knob = |ui: &Ui, x: f32, y: f32, name: &str, travel: f32, shown: String| {
        let centre = at(x, y);
        let turned = theme::dial(ui, Id::unique(("control", name)), centre, travel, theme.control, theme, 1.0);
        let below = |down: f32| centre + vec2(0.0, down);
        text(ui.painter(), below(25.0), Align2::CENTER_CENTER, name, CAPS.size(8.5), theme.ink[1]);
        text(ui.painter(), below(39.0), Align2::CENTER_CENTER, &shown, MONO.size(10.0), theme.ink[0]);
        turned
    };

    // The base value is the setting itself: the same knob as on the module.
    caption(ui, 86.0, "BASE VALUE");
    let held = to.beats.get(&link.to_port);
    let value = to.params.get(link.to_port).copied().unwrap_or(about.default);
    let in_words = |app: &App, value: f32| app.in_words(to.id, link.to_port, value);
    let shown = held.map_or_else(|| in_words(app, value), |beats| LENGTHS[nearest_length(*beats)].1.into());
    let turned = knob(ui, 60.0, 124.0, "BASE", knob_at(&to, link.to_port, about), shown);
    if let Some(action) = turn(&to, link.to_port, about, turned) {
        app.run(action);
    }
    moving_ring(ui.painter(), app, theme, &to, link.to_port, about, at(60.0, 124.0), 1.0);
    if let Some(now) = app.moved(to.id, link.to_port) {
        let now = format!("now {}", in_words(app, now));
        text(ui.painter(), at(110.0, 124.0), Align2::LEFT_CENTER, &now, MONO.size(11.0), theme.ink[0]);
    }

    caption(ui, 190.0, "RANGE");
    let set = |app: &mut App, control: Control, done: bool| app.run(Action::SetControl { id, control, done });
    let travel = |turned: Option<Turn>, usual: f32| match turned? {
        Turn::To(to, done) => Some((from_knob(about, to), done)),
        Turn::Reset => Some((usual, true)),
    };
    let bottom = knob(ui, 60.0, 228.0, "FROM", to_knob(about, control.min), in_words(app, control.min));
    if let Some((min, done)) = travel(bottom, about.min) {
        set(app, Control { min, ..control }, done);
    }
    let top = knob(ui, 140.0, 228.0, "TO", to_knob(about, control.max), in_words(app, control.max));
    if let Some((max, done)) = travel(top, about.max) {
        set(app, Control { max, ..control }, done);
    }
    let times = format!("x {:.2}", control.multiplier);
    let turned = knob(ui, 220.0, 228.0, "MULTIPLIER", to_knob(&CONTROL_MULTIPLIER, control.multiplier), times);
    match turned {
        Some(Turn::To(to, done)) => {
            set(app, Control { multiplier: from_knob(&CONTROL_MULTIPLIER, to), ..control }, done)
        }
        Some(Turn::Reset) => set(app, Control { multiplier: CONTROL_MULTIPLIER.default, ..control }, true),
        None => {}
    }

    caption(ui, 303.0, "CURVE");
    let curves = Curve::ALL.map(Curve::name);
    let across = PANEL - 16.0 - theme::segmented_width(ui.painter(), &curves);
    let chosen = Curve::ALL.iter().position(|curve| *curve == control.curve).unwrap_or(0);
    if let Some(curve) = theme::segmented(ui, at(across, 290.0), &curves, chosen, theme) {
        set(app, Control { curve: Curve::ALL[curve], ..control }, true);
    }

    let lines = [
        "While the modulator puts out 0 the setting is at its base value.",
        "At 1 it is at TO and at -1 it is at FROM, times the multiplier.",
    ];
    for (n, line) in lines.iter().enumerate() {
        text(ui.painter(), at(16.0, 340.0 + n as f32 * 15.0), Align2::LEFT_CENTER, line, SMALL, theme.ink[2]);
    }

    let mute = Rect::from_min_size(at(16.0, 392.0), vec2(70.0, 26.0));
    if theme::button(ui, Id::unique("mute link"), mute, "Mute", link.muted, theme).clicked() {
        app.run(Action::MuteLink { id, muted: !link.muted });
    }
    let delete = Rect::from_min_size(at(96.0, 392.0), vec2(100.0, 26.0));
    if theme::button(ui, Id::unique("delete link"), delete, "Delete link", false, theme).clicked() {
        app.run(Action::DeleteSelected);
    }
}

fn link_panel(ui: &mut Ui, app: &mut App, theme: &Theme, id: noot_doc::Id, panel: Rect) {
    let doc = app.doc().clone();
    let Some(link) = doc.link(id) else { return };
    if link.kind == LinkKind::Control {
        return control_panel(ui, app, theme, id, panel);
    }
    let name = |module| doc.module(module).map_or("?", |m| m.name.as_str());
    let at = |x: f32, y: f32| panel.min + vec2(x, y);
    let painter = ui.painter();
    if link.kind == LinkKind::Note {
        text(painter, at(16.0, 26.0), Align2::LEFT_CENTER, "Note link", STRONG.size(14.0), theme.ink[0]);
        let ends = format!("{} to {}", name(link.from), name(link.to));
        let wide = panel.width() - 32.0;
        theme::text_within(painter, at(16.0, 50.0), Align2::LEFT_CENTER, &ends, BODY, theme.ink[1], wide, 1);
        // A note effect that is not bypassed sends on notes of its own.
        let sends = app.is_note_effect(link.from) && !doc.module(link.from).is_some_and(|m| m.bypass);
        let lines = if sends {
            [
                format!("{} plays {} with the notes it sends out:", name(link.from), name(link.to)),
                "what it makes of the notes that play it.".to_string(),
            ]
        } else {
            [
                format!("Every note that plays {} also plays {}:", name(link.from), name(link.to)),
                "by its patterns, by hand, and along other note links.".to_string(),
            ]
        };
        // With long names the first of them takes two lines.
        let wraps = theme::width(painter, &lines[0], SMALL) > wide;
        theme::text_within(painter, at(16.0, 76.0), Align2::LEFT_TOP, &lines[0], SMALL, theme.ink[2], wide, 2);
        let under = at(16.0, if wraps { 109.0 } else { 97.0 });
        text(painter, under, Align2::LEFT_CENTER, &lines[1], SMALL, theme.ink[2]);
        let mute = Rect::from_min_size(at(16.0, 126.0), vec2(70.0, 26.0));
        if theme::button(ui, Id::unique("mute note link"), mute, "Mute", link.muted, theme).clicked() {
            app.run(Action::MuteLink { id, muted: !link.muted });
        }
        let delete = Rect::from_min_size(at(96.0, 126.0), vec2(100.0, 26.0));
        if theme::button(ui, Id::unique("delete note link"), delete, "Delete link", false, theme).clicked() {
            app.run(Action::DeleteSelected);
        }
        return;
    }
    text(painter, at(16.0, 26.0), Align2::LEFT_CENTER, "Link", STRONG.size(14.0), theme.ink[0]);
    let to = doc.module(link.to).and_then(|module| app.descriptor(&module.kind));
    // A module with more outputs than one is named with the output the link leaves.
    let outputs = doc.module(link.from).and_then(|module| app.descriptor(&module.kind)).map(|d| d.outputs.as_slice());
    let from = match outputs.filter(|outputs| outputs.len() > 1).and_then(|outputs| outputs.get(link.from_port)) {
        Some(port) => format!("{} {}", name(link.from), port.name.as_str()),
        None => name(link.from).to_string(),
    };
    let ends = match to.and_then(|d| d.inputs.as_slice().get(link.to_port)).filter(|_| link.to_port > 0) {
        Some(port) => format!("{from} to the {} input of {}", port.name.as_str(), name(link.to)),
        None => format!("{from} to {}", name(link.to)),
    };
    theme::text_within(
        painter,
        at(16.0, 50.0),
        Align2::LEFT_CENTER,
        &ends,
        BODY,
        theme.ink[1],
        panel.width() - 32.0,
        1,
    );
    let caption = |ui: &Ui, y: f32, words: &str| {
        text(ui.painter(), at(16.0, y), Align2::LEFT_CENTER, words, CAPS.size(8.5), theme.ink[1]);
    };
    // A knob with its name and its value under it. Returns what it was turned to, and
    // whether the turning is over.
    let knob = |ui: &Ui, x: f32, y: f32, param: &Param, value: f32, shown: String| {
        let centre = at(x, y);
        // The gate and the compressor each have a threshold: a knob is known by its place as well.
        let (name, id) = (param.name.as_str(), Id::unique(("link", param.name.as_str(), y as u32)));
        let turned = theme::dial(ui, id, centre, to_knob(param, value), theme.audio, theme, 1.0);
        let below = |down: f32| centre + vec2(0.0, down);
        text(ui.painter(), below(25.0), Align2::CENTER_CENTER, &name.to_uppercase(), CAPS.size(8.5), theme.ink[1]);
        text(ui.painter(), below(39.0), Align2::CENTER_CENTER, &shown, MONO.size(10.0), theme.ink[0]);
        match turned {
            Some(Turn::To(to, done)) => Some((from_knob(param, to), done)),
            Some(Turn::Reset) => Some((param.default, true)),
            None => None,
        }
    };
    let db = |value: f32| format!("{value:+.1} dB");

    let volume = Param::new("volume", "dB", noot_doc::SILENT, 6.0, 0.0);
    if let Some((volume, done)) = knob(ui, 60.0, 104.0, &volume, link.volume, show_value(&volume, link.volume)) {
        app.run(Action::SetLinkVolume { id, volume, done });
    }
    let side = crate::mixer::pan_name(link.pan);
    if let Some((pan, done)) = knob(ui, 140.0, 104.0, &LINK_PAN, link.pan, side) {
        app.run(Action::SetLinkPan { id, pan, done });
    }
    let mute = Rect::from_min_size(at(200.0, 91.0), vec2(70.0, 26.0));
    if theme::button(ui, Id::unique("mute link"), mute, "Mute", link.muted, theme).clicked() {
        app.run(Action::MuteLink { id, muted: !link.muted });
    }

    // The sound goes through the gate first, then the limiter or compressor, then the
    // volume and pan above.
    caption(ui, 183.0, "GATE");
    if let Some(on) = theme::segmented(ui, at(200.0, 170.0), &["Off", "On"], link.gate.is_some() as usize, theme) {
        let gate = (on == 1).then_some(Gate { level: LINK_GATE_LEVEL.default, release: LINK_GATE_RELEASE.default });
        app.run(Action::SetLinkGate { id, gate, done: true });
    }
    if let Some(gate) = link.gate {
        if let Some((level, done)) = knob(ui, 60.0, 230.0, &LINK_GATE_LEVEL, gate.level, db(gate.level)) {
            app.run(Action::SetLinkGate { id, gate: Some(Gate { level, ..gate }), done });
        }
        let shown = show_value(&LINK_GATE_RELEASE, gate.release);
        if let Some((release, done)) = knob(ui, 140.0, 230.0, &LINK_GATE_RELEASE, gate.release, shown) {
            app.run(Action::SetLinkGate { id, gate: Some(Gate { release, ..gate }), done });
        }
    }

    caption(ui, 309.0, "LOUD PARTS");
    let kinds = ["None", "Limit", "Compress"];
    let kind = match link.dynamics {
        None => 0,
        Some(Dynamics::Limiter { .. }) => 1,
        Some(Dynamics::Compressor { .. }) => 2,
    };
    let across = PANEL - 16.0 - theme::segmented_width(ui.painter(), &kinds);
    if let Some(kind) = theme::segmented(ui, at(across, 296.0), &kinds, kind, theme) {
        let dynamics = match kind {
            1 => Some(Dynamics::Limiter { ceiling: LINK_CEILING.default }),
            2 => Some(Dynamics::Compressor {
                threshold: LINK_THRESHOLD.default,
                ratio: LINK_RATIO.default,
                makeup: LINK_MAKEUP.default,
            }),
            _ => None,
        };
        app.run(Action::SetLinkDynamics { id, dynamics, done: true });
    }
    match link.dynamics {
        Some(Dynamics::Limiter { ceiling }) => {
            if let Some((ceiling, done)) = knob(ui, 60.0, 356.0, &LINK_CEILING, ceiling, db(ceiling)) {
                app.run(Action::SetLinkDynamics { id, dynamics: Some(Dynamics::Limiter { ceiling }), done });
            }
        }
        Some(Dynamics::Compressor { threshold, ratio, makeup }) => {
            let mut set = |threshold: f32, ratio: f32, makeup: f32, done: bool| {
                let dynamics = Some(Dynamics::Compressor { threshold, ratio, makeup });
                app.run(Action::SetLinkDynamics { id, dynamics, done });
            };
            if let Some((threshold, done)) = knob(ui, 60.0, 356.0, &LINK_THRESHOLD, threshold, db(threshold)) {
                set(threshold, ratio, makeup, done);
            }
            if let Some((ratio, done)) = knob(ui, 140.0, 356.0, &LINK_RATIO, ratio, show_value(&LINK_RATIO, ratio)) {
                set(threshold, ratio, makeup, done);
            }
            if let Some((makeup, done)) = knob(ui, 220.0, 356.0, &LINK_MAKEUP, makeup, db(makeup)) {
                set(threshold, ratio, makeup, done);
            }
        }
        None => {}
    }

    let delete = Rect::from_min_size(at(16.0, 430.0), vec2(100.0, 26.0));
    if theme::button(ui, Id::unique("delete link"), delete, "Delete link", false, theme).clicked() {
        app.run(Action::DeleteSelected);
    }
}
