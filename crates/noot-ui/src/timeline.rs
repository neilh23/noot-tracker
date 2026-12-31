//! The song editor's timeline: the ruler, the sections, the tempo, the chord track, a lane of
//! blocks for each module, an overview of the whole song, and a panel for what is selected.

use crate::theme::{self, BODY, CAPS, MONO, SMALL, STRONG, Theme, menu_heading, menu_row, mix, text};
use egui::{Align2, Color32, CursorIcon, Id, Painter, Popup, Pos2, Rect, RichText, Sense, Shape, Stroke, StrokeKind};
use egui::{Ui, pos2, vec2};
use noot_app::{Action, App, Flag, GROUP_OUT, KeyFor, OUT, Purpose, Selected, Snap, Tab, counted, display_that_fits};
use noot_core::{Step, TICKS_PER_BEAT, Tick};
use noot_doc::SongChord;
use noot_doc::{Automation, Block, BlockDisplay, ChangeTo, Desk, Document, Group, Module, NoteSpan, Pattern};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Arc;

/// How wide the names of the lanes are, and the panel on the right.
pub const HEADS: f32 = 224.0;
const PANEL: f32 = 260.0;
pub const RULER: f32 = 26.0;
const SECTIONS: f32 = 24.0;
const TEMPO: f32 = 26.0;
/// The chord track, and the strip along its top that has the keys.
const CHORDS: f32 = 44.0;
const KEYS: f32 = 15.0;
pub const LANE: f32 = 46.0;
const FOLDED: f32 = 22.0;
/// How high the row of an automation track is.
const AUTOMATION: f32 = 40.0;
/// How near the pointer has to be to a corner of an automation track to take hold of it.
const REACH: f32 = 9.0;
const OVERVIEW: f32 = 30.0;
/// How near an end of a block the pointer takes hold of that end, not of the block.
const EDGE: f32 = 6.0;
const SECTION_COLOURS: [u32; 6] = [0x3f7fc4, 0x3f9a6b, 0xc8683a, 0x8a5fc0, 0xc2a23a, 0x3aa3ad];

/// How narrow and how wide a beat can be drawn by zooming. A long song that is fitted into
/// the window has beats of less than a point, and a very long one beats that are narrower
/// than this: from there the view does not zoom out, and it never zooms in when asked to
/// zoom out.
const NARROWEST: f32 = 0.05;
const WIDEST: f32 = 240.0;

/// What a window keeps about its view of the song. None of it is part of the project.
#[derive(Default)]
pub struct State {
    /// How wide a beat is drawn. 0 until the song has been fitted to the window.
    pub beat: f32,
    /// The beat at the left edge.
    pub first: f32,
    folded: HashSet<noot_doc::Id>,
    /// The lanes that have been made taller or shorter, by module.
    heights: HashMap<noot_doc::Id, f32>,
    drag: Option<Drag>,
    /// What the blocks of each pattern are drawn from, with the pattern it was worked out for.
    pictures: HashMap<noot_doc::Id, (Arc<Pattern>, Arc<Picture>)>,
}

/// What a picture of a pattern is drawn from.
pub(crate) struct Picture {
    notes: Vec<NoteSpan>,
    /// The different notes the pattern plays, lowest first.
    pub(crate) sounds: Vec<Step>,
}

/// The picture of a pattern, worked out again only when the pattern has changed.
pub(crate) fn picture_of(state: &mut State, pattern: &Arc<Pattern>) -> Arc<Picture> {
    if let Some((_, picture)) = state.pictures.get(&pattern.id).filter(|(of, _)| Arc::ptr_eq(of, pattern)) {
        return picture.clone();
    }
    let notes = pattern.notes();
    let sounds = notes.iter().map(|note| note.step).collect::<BTreeSet<_>>().into_iter().collect();
    let picture = Arc::new(Picture { notes, sounds });
    state.pictures.insert(pattern.id, (pattern.clone(), picture.clone()));
    picture
}

/// What each display shows, as its line of the menu says it.
fn about(display: BlockDisplay) -> &'static str {
    match display {
        BlockDisplay::Name => "only the name",
        BlockDisplay::Rhythm => "a tick for each note start",
        BlockDisplay::Hits => "a row for each drum sound",
        BlockDisplay::Contour => "one line that follows the tune",
        BlockDisplay::Roll => "every note, by pitch and length",
        BlockDisplay::Activity => "stronger where more is going on",
    }
}

/// A display in the few words there is room for beside the name of a lane.
fn short(display: BlockDisplay) -> &'static str {
    match display {
        BlockDisplay::Name => "name",
        BlockDisplay::Rhythm => "rhythm",
        BlockDisplay::Hits => "hits",
        BlockDisplay::Contour => "contour",
        BlockDisplay::Roll => "piano roll",
        BlockDisplay::Activity => "activity",
    }
}

/// Draws one turn of a pattern into `area`, which is as wide as the pattern is long.
pub(crate) fn draw_picture(
    painter: &Painter,
    display: BlockDisplay,
    picture: &Picture,
    rows: u32,
    area: Rect,
    ink: Color32,
) {
    let rows = rows.max(1) as f32;
    let row = area.width() / rows;
    let x = |at: f32| area.left() + at * row;
    let (low, high) = (picture.sounds.first().copied().unwrap_or(0), picture.sounds.last().copied().unwrap_or(0));
    // The lowest note of the pattern is at the bottom and the highest at the top.
    let y = |step: Step| {
        let up = if high > low { (step - low) as f32 / (high - low) as f32 } else { 0.5 };
        area.bottom() - 2.0 - up * (area.height() - 4.0)
    };
    match display {
        BlockDisplay::Name => {}
        BlockDisplay::Rhythm => {
            let most = (area.height() - 2.0).min(22.0);
            let base = area.center().y + most / 2.0;
            painter.hline(area.x_range(), base, Stroke::new(1.0, ink.gamma_multiply(0.5)));
            for note in &picture.notes {
                // Taller for a louder note.
                let tall = most * (0.35 + 0.65 * note.volume as f32 / noot_doc::FULL_VOLUME as f32);
                let tick = Rect::from_x_y_ranges(x(note.start)..=x(note.start) + 1.8, base - tall..=base);
                painter.rect_filled(tick, 0.9, ink);
            }
        }
        BlockDisplay::Hits => {
            let each = area.height() / picture.sounds.len().max(1) as f32;
            for note in &picture.notes {
                let line = picture.sounds.iter().position(|sound| *sound == note.step).unwrap_or(0) as f32;
                let centre = pos2(x(note.start) + 1.5, area.bottom() - (line + 0.5) * each);
                painter.circle_filled(centre, (each / 2.0 - 0.5).clamp(1.0, 2.2), ink);
            }
        }
        BlockDisplay::Contour => {
            // The top note at each place, each held until the next.
            let mut tune: Vec<NoteSpan> = Vec::new();
            for note in &picture.notes {
                match tune.last_mut() {
                    Some(last) if last.start == note.start => last.step = last.step.max(note.step),
                    Some(last) => {
                        last.length = last.length.min(note.start - last.start);
                        tune.push(*note);
                    }
                    None => tune.push(*note),
                }
            }
            let ends = |n: &NoteSpan| [pos2(x(n.start), y(n.step)), pos2(x(n.start + n.length), y(n.step))];
            painter.add(Shape::line(tune.iter().flat_map(ends).collect(), Stroke::new(1.6, ink)));
        }
        BlockDisplay::Roll => {
            let thick = if area.height() > 30.0 { 3.0 } else { 2.0 };
            for note in &picture.notes {
                let size = vec2((note.length * row - 0.5).max(2.0), thick);
                painter.rect_filled(
                    Rect::from_min_size(pos2(x(note.start), y(note.step) - thick / 2.0), size),
                    1.0,
                    ink,
                );
            }
        }
        BlockDisplay::Activity => {
            let bins = ((area.width() / 9.0).round() as usize).max(4);
            let mut starts = vec![0u32; bins];
            for note in &picture.notes {
                starts[((note.start / rows * bins as f32) as usize).min(bins - 1)] += 1;
            }
            let most = starts.iter().copied().max().unwrap_or(0).max(1) as f32;
            let wide = area.width() / bins as f32;
            for (bin, count) in starts.into_iter().enumerate().filter(|(_, count)| *count > 0) {
                let from = pos2(area.left() + bin as f32 * wide, area.top());
                let shade = ink.gamma_multiply(0.14 + 0.62 * count as f32 / most);
                painter.rect_filled(Rect::from_min_size(from, vec2(wide + 0.3, area.height())), 0.0, shade);
            }
        }
    }
}

/// The bigger picture of what a block plays, that pointing at the block shows: its pattern,
/// once through.
fn preview(
    ui: &mut Ui,
    theme: &Theme,
    doc: &Document,
    pattern: &Pattern,
    picture: &Picture,
    wanted: BlockDisplay,
    colour: Color32,
) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(&pattern.name).strong());
        let holds = format!("{}, {}", bars(doc, pattern.length()), counted(picture.notes.len(), "note"));
        ui.label(RichText::new(holds).color(theme.ink[2]));
    });
    let (rect, _) = ui.allocate_exact_size(vec2(300.0, 84.0), Sense::hover());
    ui.painter().rect_filled(rect, 4.0, mix(colour, 0.26, theme.well));
    let area = rect.shrink(4.0);
    // A name has nothing in it to make bigger, so the notes are shown.
    let wanted = if wanted == BlockDisplay::Name { BlockDisplay::Roll } else { wanted };
    let row = area.width() / pattern.rows.max(1) as f32;
    let display = display_that_fits(wanted, [area.width(), area.height()], row, picture.sounds.len());
    let ink = mix(colour, 0.7, theme.ink[0]);
    draw_picture(&ui.painter().with_clip_rect(rect), display, picture, pattern.rows, area, ink);
    let shown = format!("The pattern once through, as: {}", display.name().to_lowercase());
    ui.label(RichText::new(shown).color(theme.ink[2]));
}

/// What the pointer has hold of. Nothing changes in the project until it lets go.
#[derive(Clone, Copy, PartialEq)]
enum Drag {
    /// A block by its middle, with how far into it the pointer took hold.
    Move(noot_doc::Id, Tick),
    Trim(noot_doc::Id),
    Resize(noot_doc::Id),
    /// A new loop, from where the pointer went down on the ruler.
    Loop(Tick),
    /// A marker by its section, with how far into it the pointer took hold.
    Marker(noot_doc::Id, Tick),
    Change(noot_doc::Id),
    /// A chord by its middle, with how far into it the pointer took hold.
    Chord(noot_doc::Id, Tick),
    ChordEnd(noot_doc::Id),
    KeyChange(noot_doc::Id),
}

/// Where places in the song are on the screen.
#[derive(Clone, Copy)]
struct Scale {
    left: f32,
    beat: f32,
    first: f32,
}

impl Scale {
    fn x(&self, tick: Tick) -> f32 {
        self.left + ((tick as f64 / TICKS_PER_BEAT as f64) as f32 - self.first) * self.beat
    }

    fn tick(&self, x: f32) -> Tick {
        (((x - self.left) / self.beat + self.first) as f64 * TICKS_PER_BEAT as f64) as Tick
    }
}

/// The modules that have a lane: every one but the outputs.
/// What a lane of the song belongs to: a module, a view of the controller editor that has
/// had moves recorded on it, or a group that is not split out, with the colour of its first
/// module. A group that is split out has a lane for the patterns of its own: that is `Part`.
#[derive(Clone, Copy)]
enum Owner<'a> {
    Module(&'a Module),
    View(&'a Desk),
    Group(&'a Group, u32),
    Part(&'a Group, u32),
}

impl<'a> Owner<'a> {
    fn id(self) -> noot_doc::Id {
        match self {
            Owner::Module(module) => module.id,
            Owner::View(view) => view.id,
            Owner::Group(group, _) | Owner::Part(group, _) => group.id,
        }
    }

    fn name(self) -> &'a str {
        match self {
            Owner::Module(module) => &module.name,
            Owner::View(view) => &view.name,
            Owner::Group(group, _) | Owner::Part(group, _) => &group.name,
        }
    }

    fn colour(self, theme: &Theme) -> Color32 {
        match self {
            Owner::Module(module) => theme::colour(module.colour),
            Owner::View(_) => theme.accent,
            Owner::Group(_, colour) | Owner::Part(_, colour) => theme::colour(colour),
        }
    }
}

/// The lanes of the song: the modules that make or change sound, then the views of the
/// controller editor that have recorded moves. A group that is not split out has one lane
/// for all its modules, where the first of them would be. A module that plays the part of
/// another, or none, has no lane. A module with no use for patterns has none either, until
/// it has a pattern.
fn lanes<'a>(app: &App, doc: &'a Document) -> Vec<Owner<'a>> {
    let mut lanes = Vec::new();
    let mut listed = Vec::new();
    for module in doc.modules.iter().filter(|m| m.kind != OUT && m.kind != GROUP_OUT) {
        let lane_group = doc.lane_group(module.id);
        // With no group that has one lane, each group around it that has a part has a lane.
        let parts = doc.groups_of(module.id).into_iter().rev().filter(|id| lane_group.is_none() && doc.has_part(*id));
        for id in lane_group.into_iter().chain(parts) {
            if let Some(group) = doc.group(id).filter(|_| !listed.contains(&id)) {
                listed.push(id);
                lanes.push(match lane_group {
                    Some(_) => Owner::Group(group, module.colour),
                    None => Owner::Part(group, module.colour),
                });
            }
        }
        if lane_group.is_none() && doc.part_of(module.id) == Some(module.id) && app.listed_for_patterns(module) {
            lanes.push(Owner::Module(module));
        }
    }
    let recorded = |view: &&Arc<Desk>| doc.lanes.iter().any(|lane| lane.module == view.id);
    lanes.extend(doc.desks.iter().filter(recorded).map(|view| Owner::View(view)));
    lanes
}

/// A row of the song under the chords: a lane, or an automation track.
enum Row<'a> {
    Lane(Owner<'a>),
    Track(&'a Arc<Automation>),
}

/// The lane that the automation tracks of a module are shown under: the lane of the module,
/// or of the group that has one lane for it. A module with no lane has None: its tracks are
/// shown after the lanes.
fn lane_of(doc: &Document, lanes: &[Owner], module: noot_doc::Id) -> Option<noot_doc::Id> {
    let lane = doc.lane_group(module).unwrap_or(module);
    let whole = |owner: &Owner| matches!(owner, Owner::Module(_) | Owner::Group(..)) && owner.id() == lane;
    lanes.iter().any(whole).then_some(lane)
}

fn blocks_of(doc: &Document, module: noot_doc::Id) -> &[Block] {
    doc.lanes.iter().find(|lane| lane.module == module).map_or(&[], |lane| &lane.blocks)
}

/// A place in the song as a musician reads it: bar and beat, counted from 1.
pub fn place(doc: &Document, tick: Tick) -> String {
    let bar = doc.bar_at(tick.max(0));
    let beat = TICKS_PER_BEAT * 4 / bar.time_signature.1 as Tick;
    format!("{}.{}", bar.number + 1, (tick.max(0) - bar.start) / beat + 1)
}

/// A length of the song in bars of the time signature it starts in: "4 bars", "1.5 bars".
pub(crate) fn bars(doc: &Document, length: Tick) -> String {
    let bars = length as f64 / noot_doc::bar_ticks(doc.time_signature) as f64;
    let number = if bars.fract() == 0.0 { format!("{bars:.0}") } else { format!("{bars:.2}") };
    format!("{number} {}", if bars == 1.0 { "bar" } else { "bars" })
}

pub fn tools(ui: &Ui, app: &mut App, theme: &Theme, tools: Rect, state: &mut State) {
    let painter = ui.painter();
    let centre = tools.center().y;
    let x = crate::heading(ui, theme, tools, "Song editor") + 18.0;
    let mut x = crate::launcher::switch(ui, app, theme, pos2(x, centre)) + 16.0;
    // In both views: whether a knob that is turned while record is on becomes an automation track.
    let on = app.doc().knobs_to_tracks;
    let label = "Knobs to automation tracks";
    let rect = Rect::from_min_size(pos2(x, centre - 12.0), vec2(theme::width(painter, label, STRONG) + 22.0, 24.0));
    let button = theme::button(ui, Id::unique("knobs to tracks"), rect, label, on, theme);
    let tip = "Off: a knob that you turn while this records is not kept. On: it becomes an automation track of \
               the song. That track then has its setting for the whole song, and no letter moves it there";
    if button.on_hover_text(tip).clicked() {
        app.run(Action::SetKnobsToTracks(!on));
    }
    x = rect.right() + 16.0;
    if app.view.launcher {
        return crate::launcher::tools(ui, app, theme, tools.with_min_x(x));
    }
    x = text(painter, pos2(x, centre), Align2::LEFT_CENTER, "Snap", BODY, theme.ink[1]).right() + 8.0;
    let snaps = [Snap::Bar, Snap::Beat, Snap::Off];
    let chosen = snaps.iter().position(|snap| *snap == app.view.snap).unwrap_or(0);
    if let Some(snap) = theme::segmented(ui, pos2(x, centre - 13.0), &["Bar", "Beat", "Off"], chosen, theme) {
        app.run(Action::SetSnap(snaps[snap]));
    }
    x += theme::segmented_width(painter, &["Bar", "Beat", "Off"]) + 14.0;
    let buttons = [
        ("Follow", app.view.follow, Action::ToggleFollow),
        ("Loop", app.doc().loop_region.is_some(), Action::ToggleLoop),
        ("+ Marker", false, Action::AddMarkerHere),
        ("Chord editor", app.view.chord_editor, Action::ToggleChordEditor),
    ];
    // Where a sound is recorded with the song, and there is a loop to record in.
    let punch = app.records().is_some() && app.doc().loop_region.is_some();
    let punch = punch.then_some(("Punch", app.view.punch, Action::SetPunch(!app.view.punch)));
    for (label, lit, action) in buttons.into_iter().chain(punch) {
        let rect = Rect::from_min_size(pos2(x, centre - 12.0), vec2(theme::width(painter, label, STRONG) + 22.0, 24.0));
        let button = theme::button(ui, Id::unique(("song tool", label)), rect, label, lit, theme);
        if crate::tip(app, button, &action).clicked() {
            app.run(action);
        }
        x = rect.right() + 8.0;
    }

    // What is drawn inside the blocks of this project.
    let shown = app.doc().block_display;
    let label = format!("Blocks: {}", shown.name());
    let wide = theme::width(painter, &label, STRONG) + 22.0;
    let rect = Rect::from_min_size(pos2(x + 6.0, centre - 12.0), vec2(wide, 24.0));
    let button = theme::button(ui, Id::unique("block display"), rect, &label, false, theme);
    let buttons_end = rect.right();
    let mut chosen = None;
    Popup::menu(&button).show(|ui| {
        ui.set_min_width(340.0);
        menu_heading(ui, theme, "HOW PATTERN BLOCKS ARE DRAWN - THIS PROJECT");
        for display in BlockDisplay::ALL {
            if menu_row(ui, theme, display.name(), about(display), display == shown) {
                chosen = Some(Action::SetBlockDisplay(display));
            }
        }
        ui.separator();
        let own = app.doc().lanes.iter().filter(|lane| lane.display.is_some()).count();
        let have = match own {
            0 => "no lane has its own".into(),
            1 => "1 lane has its own".into(),
            own => format!("{own} lanes have their own"),
        };
        if menu_row(ui, theme, "Use this on every lane", &have, false) {
            chosen = Some(Action::ClearLaneDisplays);
        }
        ui.label(RichText::new("One lane only: right-click the name of the lane").color(theme.ink[2]));
        ui.label(RichText::new("For new projects: Settings").color(theme.ink[2]));
    });
    if let Some(action) = chosen {
        app.run(action);
    }

    let mut x = tools.right() - 12.0;
    for (label, wide) in [("Fit", 40.0), ("+", 24.0), ("-", 24.0)] {
        let rect = Rect::from_min_size(pos2(x - wide, centre - 12.0), vec2(wide, 24.0));
        if theme::button(ui, Id::unique(("song zoom", label)), rect, label, false, theme).clicked() {
            state.beat = match label {
                "+" => (state.beat * 1.25).min(WIDEST),
                "-" => (state.beat / 1.25).max(NARROWEST.min(state.beat)),
                _ => 0.0,
            };
        }
        x = rect.left() - 4.0;
    }
    let doc = app.doc();
    let blocks: usize = doc.lanes.iter().map(|lane| lane.blocks.len()).sum();
    let counts = format!("{} lanes - {blocks} blocks - {} patterns", lanes(app, doc).len(), doc.patterns.len());
    // Only where the buttons leave room for it.
    if x - 12.0 - theme::width(painter, &counts, BODY) > buttons_end + 12.0 {
        text(painter, pos2(x - 12.0, centre), Align2::RIGHT_CENTER, &counts, BODY, theme.ink[2]);
    }
}

pub fn show(ui: &mut Ui, app: &mut App, theme: &Theme, state: &mut State, editing: &mut Option<(Id, String)>) {
    if app.view.launcher {
        return crate::launcher::show(ui, app, theme, state, editing);
    }
    let mut body = ui.max_rect();
    // The chord progression editor has the bottom of the song editor while it is open.
    let chord_editor = app.view.chord_editor && !app.view.full_screen;
    let editor = body.with_min_y(body.bottom() - if chord_editor { crate::progressions::HEIGHT } else { 0.0 });
    body = body.with_max_y(editor.top());
    // In full-screen editing the lanes have the whole editor.
    let beside = !app.view.full_screen;
    let panel = body.with_min_x(body.right() - if beside { PANEL } else { 0.0 });
    let area = body.with_max_x(panel.left());
    let grid = area.with_min_x(area.left() + HEADS);
    let doc = app.doc().clone();
    let painter = ui.painter_at(area);
    painter.rect_filled(area, 0.0, theme.well);

    // A window that is too narrow to have a grid shows none: with no width there is nothing
    // to fit the song into, and no page for the playhead to be on.
    if grid.width() <= 0.0 {
        return;
    }
    if state.beat == 0.0 {
        // The whole song, or 16 bars of an empty one, with a little room after it.
        let beats = (doc.song_end() as f64 / TICKS_PER_BEAT as f64 * 1.08).max(64.0) as f32;
        (state.beat, state.first) = (grid.width() / beats, 0.0);
    }
    let playhead = app.song_position();
    if let Some(at) = playhead.filter(|_| app.view.follow) {
        // A page at a time, so that what is on the screen keeps still while it plays.
        let (beat, in_view) = ((at as f64 / TICKS_PER_BEAT as f64) as f32, grid.width() / state.beat);
        if beat < state.first || beat > state.first + in_view {
            state.first = (beat / in_view).floor() * in_view;
        }
    }
    zoom_and_scroll(ui, state, grid);
    let scale = Scale { left: grid.left(), beat: state.beat, first: state.first };

    let mut y = area.top();
    let mut row = |height: f32| {
        y += height;
        Rect::from_min_max(pos2(area.left(), y - height), pos2(area.right(), y))
    };
    let (ruler, sections, tempo, chords) = (row(RULER), row(SECTIONS), row(TEMPO), row(CHORDS));
    let overview = area.with_min_y(area.bottom() - OVERVIEW);
    let lanes_area = Rect::from_min_max(chords.left_bottom(), overview.right_top());

    show_lanes(ui, app, theme, state, &doc, scale, lanes_area);
    show_ruler(ui, app, theme, state, &doc, scale, ruler);
    show_sections(ui, app, theme, state, &doc, scale, sections);
    show_tempo(ui, app, theme, state, &doc, scale, tempo);
    show_chords(ui, app, theme, state, editing, &doc, scale, chords);
    show_overview(ui, app, theme, state, &doc, overview, grid);

    // Over everything: the loop, the cursor and the place the song has got to.
    let over = ui.painter_at(Rect::from_min_max(pos2(grid.left(), area.top()), overview.right_top()));
    let tall = area.top()..=overview.top();
    if let Some((start, end)) = doc.loop_region {
        let region = Rect::from_x_y_ranges(scale.x(start)..=scale.x(end), tall.clone());
        over.rect_filled(region, 0.0, theme.sel.gamma_multiply(0.08));
        for edge in [region.left(), region.right()] {
            over.vline(edge, tall.clone(), Stroke::new(1.5, theme.sel));
        }
        over.rect_filled(region.with_max_y(region.top() + 4.0), 0.0, theme.sel);
    }
    let cursor = scale.x(app.view.song_cursor);
    over.vline(cursor, tall.clone(), Stroke::new(1.0, theme.ink[1]));
    over.add(Shape::convex_polygon(
        vec![pos2(cursor - 4.0, area.top()), pos2(cursor + 4.0, area.top()), pos2(cursor, area.top() + 6.0)],
        theme.ink[1],
        Stroke::NONE,
    ));
    if let Some(at) = playhead {
        let x = scale.x(at);
        over.vline(x, tall, Stroke::new(2.0, theme.accent));
        over.add(Shape::convex_polygon(
            vec![pos2(x - 6.0, area.top()), pos2(x + 6.0, area.top()), pos2(x, area.top() + 9.0)],
            theme.accent,
            Stroke::NONE,
        ));
    }
    for line in [ruler.bottom(), sections.bottom(), tempo.bottom(), chords.bottom(), overview.top()] {
        painter.hline(area.x_range(), line - 0.5, Stroke::new(1.0, theme.m[4]));
    }
    painter.vline(grid.left() - 0.5, area.y_range(), Stroke::new(1.0, theme.m[4]));

    if beside {
        ui.painter().rect_filled(panel, 0.0, theme.m[1]);
        ui.painter().vline(panel.left() + 0.5, panel.y_range(), Stroke::new(1.0, theme.m[4]));
        // What is too far down for a short window is not drawn under the chord editor.
        let whole = ui.clip_rect();
        ui.set_clip_rect(whole.intersect(panel));
        show_panel(ui, app, theme, editing, &doc, panel);
        ui.set_clip_rect(whole);
    }
    if chord_editor
        && let Some((at, dropped)) = crate::progressions::show(ui, app, theme, editing, editor)
        && grid.contains(at)
    {
        // The progression is being dragged over the song: where its chords would go.
        let start = app.snap(scale.tick(at.x));
        let under = chords.with_min_y(chords.top() + KEYS);
        let ghost = block_rect(scale, under, start, start + app.view.progression.length());
        ui.painter().rect(ghost, 4.0, theme.sel.gamma_multiply(0.15), Stroke::new(1.5, theme.sel), StrokeKind::Inside);
        if dropped {
            app.run(Action::DropProgression(start));
        }
    }
}

/// The wheel with Ctrl zooms about the pointer. Sideways, or with Shift, it scrolls along the song.
fn zoom_and_scroll(ui: &Ui, state: &mut State, grid: Rect) {
    let Some(pointer) = ui.input(|i| i.pointer.hover_pos()).filter(|at| grid.contains(*at)) else { return };
    let (zoom, along) = ui.input(|i| (i.zoom_delta(), i.smooth_scroll_delta.x));
    if zoom != 1.0 {
        let under = (pointer.x - grid.left()) / state.beat + state.first;
        state.beat = (state.beat * zoom).clamp(NARROWEST.min(state.beat), WIDEST);
        state.first = under - (pointer.x - grid.left()) / state.beat;
    }
    state.first = (state.first - along / state.beat).max(0.0);
}

/// The head of one of the rows above the lanes.
fn row_head(painter: &egui::Painter, theme: &Theme, row: Rect, name: &str) {
    let head = row.with_max_x(row.left() + HEADS);
    painter.rect_filled(head, 0.0, theme.m[2]);
    text(painter, head.left_center() + vec2(12.0, 0.0), Align2::LEFT_CENTER, name, CAPS, theme.ink[1]);
}

/// Every bar that is in view, with where it starts on the screen and how wide it is.
fn bars_in_view(doc: &Document, scale: Scale, right: f32) -> Vec<(noot_doc::Bar, f32, f32)> {
    let mut found = Vec::new();
    let mut bar = doc.bar_at(scale.tick(scale.left).max(0));
    while scale.x(bar.start) < right {
        found.push((bar, scale.x(bar.start), scale.x(bar.start + bar.length) - scale.x(bar.start)));
        bar = doc.bar_at(bar.start + bar.length);
    }
    found
}

/// How many bars from one number on the ruler to the next, for bars this wide.
fn numbered_every(width: f32) -> u32 {
    (0..12).map(|power| 1 << power).find(|every| *every as f32 * width >= 36.0).unwrap_or(4096)
}

fn show_ruler(ui: &Ui, app: &mut App, theme: &Theme, state: &mut State, doc: &Document, scale: Scale, row: Rect) {
    let grid = row.with_min_x(row.left() + HEADS);
    let painter = ui.painter_at(grid);
    painter.rect_filled(grid, 0.0, theme.m[1]);
    for (bar, x, width) in bars_in_view(doc, scale, grid.right()) {
        if bar.number % numbered_every(width) == 0 {
            painter.vline(x, grid.y_range(), Stroke::new(1.0, theme.m[5]));
            let number = (bar.number + 1).to_string();
            text(
                &painter,
                pos2(x + 4.0, grid.top() + 9.0),
                Align2::LEFT_CENTER,
                &number,
                MONO.size(10.0),
                theme.ink[1],
            );
        } else if width >= 4.0 {
            painter.vline(x, grid.top() + 16.0..=grid.bottom(), Stroke::new(1.0, theme.line2));
        }
    }
    row_head(&ui.painter_at(row), theme, row, "BARS");
    let at = row.left_center() + vec2(HEADS - 10.0, 0.0);
    text(ui.painter(), at, Align2::RIGHT_CENTER, &place(doc, app.view.song_cursor), MONO, theme.ink[2]);

    // A click puts the cursor there. A drag makes the loop.
    let response = ui.interact(grid, Id::unique("song ruler"), Sense::click_and_drag());
    let pointer = response.interact_pointer_pos().map(|at| app.snap(scale.tick(at.x)));
    if response.drag_started() {
        let from = ui.input(|i| i.pointer.press_origin()).map(|at| app.snap(scale.tick(at.x)));
        state.drag = from.map(Drag::Loop);
    }
    if let (Some(Drag::Loop(from)), Some(to)) = (state.drag, pointer) {
        let (start, end) = (from.min(to), from.max(to));
        painter.rect_filled(Rect::from_x_y_ranges(scale.x(start)..=scale.x(end), grid.y_range()), 0.0, theme.sel2);
        if response.drag_stopped() {
            state.drag = None;
            app.run(Action::SetLoop { region: (end > start).then_some((start, end)), done: true });
        }
    } else if let (true, Some(to)) = (response.clicked(), pointer) {
        app.run(Action::SetSongCursor(to));
    }
}

fn show_sections(ui: &Ui, app: &mut App, theme: &Theme, state: &mut State, doc: &Document, scale: Scale, row: Rect) {
    let grid = row.with_min_x(row.left() + HEADS);
    let painter = ui.painter_at(grid);
    painter.rect_filled(grid, 0.0, theme.well2);
    let response = ui.interact(grid, Id::unique("song sections"), Sense::click_and_drag());
    let pointer = response.interact_pointer_pos().or(response.hover_pos());
    let end = doc.song_end();
    // Where the section of a marker ends: at the next marker, or with the song.
    let until = |n: usize, marker: &noot_doc::Marker| {
        doc.markers.get(n + 1).map_or(end.max(marker.tick + 4 * TICKS_PER_BEAT), |next| next.tick)
    };
    let mut under = None;
    for (n, marker) in doc.markers.iter().enumerate() {
        let until = until(n, marker);
        let section =
            Rect::from_x_y_ranges(scale.x(marker.tick) + 1.0..=scale.x(until) - 1.0, grid.y_range().shrink(3.0));
        let colour = theme::colour(SECTION_COLOURS[n % SECTION_COLOURS.len()]);
        painter.rect_filled(section, 4.0, colour);
        let name = painter.with_clip_rect(section.intersect(grid));
        text(
            &name,
            section.left_center() + vec2(8.0, 0.0),
            Align2::LEFT_CENTER,
            &marker.name,
            STRONG.size(11.0),
            Color32::WHITE,
        );
        if app.view.selected == Selected::Marker(marker.id) {
            painter.rect_stroke(section.expand(1.0), 5.0, Stroke::new(2.0, theme.sel), StrokeKind::Outside);
        }
        if pointer.is_some_and(|at| section.contains(at)) {
            under = Some(marker.id);
        }
    }
    row_head(&ui.painter_at(row), theme, row, "SECTIONS");

    if response.drag_started() {
        let origin = ui.input(|i| i.pointer.press_origin()).map(|at| scale.tick(at.x));
        let held = doc.markers.iter().enumerate().rev().find_map(|(n, marker)| {
            let at = origin.filter(|at| (marker.tick..until(n, marker)).contains(at))?;
            Some(Drag::Marker(marker.id, at - marker.tick))
        });
        state.drag = held;
    }
    let to = pointer.map(|at| app.snap(scale.tick(at.x)));
    if let (Some(Drag::Marker(id, grab)), Some(at)) = (state.drag, pointer) {
        // The marker moves as far as the pointer does.
        let to = app.snap((scale.tick(at.x) - grab).max(0));
        painter.vline(scale.x(to), grid.y_range(), Stroke::new(2.0, theme.sel));
        if response.drag_stopped() {
            state.drag = None;
            app.run(Action::MoveMarker { id, tick: to, done: true });
        }
    } else if response.double_clicked() && under.is_none() {
        if let Some(tick) = to {
            app.run(Action::AddMarker { tick, name: format!("Part {}", doc.markers.len() + 1) });
        }
    } else if response.clicked() {
        app.run(Action::Select(under.map_or(Selected::Nothing, Selected::Marker)));
    }
}

/// What a change says on the tempo row.
fn change_text(to: ChangeTo) -> String {
    match to {
        ChangeTo::Tempo(tempo) => format!("{tempo:.2}"),
        ChangeTo::Signature(beats, unit) => format!("{beats}/{unit}"),
    }
}

fn show_tempo(ui: &Ui, app: &mut App, theme: &Theme, state: &mut State, doc: &Document, scale: Scale, row: Rect) {
    let grid = row.with_min_x(row.left() + HEADS);
    let painter = ui.painter_at(grid);
    painter.rect_filled(grid, 0.0, theme.well2);
    let response = ui.interact(grid, Id::unique("song tempo"), Sense::click_and_drag());
    let pointer = response.interact_pointer_pos().or(response.hover_pos());
    // How the song starts is written at its start. It is changed in the panel and the transport.
    let starts = format!("{:.2}  {}/{}", doc.tempo, doc.time_signature.0, doc.time_signature.1);
    text(
        &painter,
        pos2(scale.x(0) + 4.0, grid.center().y),
        Align2::LEFT_CENTER,
        &starts,
        MONO.size(10.0),
        theme.ink[1],
    );
    let mut under = None;
    for change in &doc.changes {
        let x = scale.x(change.tick);
        let chosen = app.view.selected == Selected::Change(change.id);
        painter.vline(x, grid.y_range(), Stroke::new(1.0, if chosen { theme.sel } else { theme.ink[2] }));
        // A tempo above, a time signature below, so that both can be at one place.
        let y = grid.center().y + if change.to.is_tempo() { -5.5 } else { 6.0 };
        let wide = theme::width(&painter, &change_text(change.to), MONO.size(10.0)) + 8.0;
        let chip = Rect::from_min_size(pos2(x + 1.0, y - 6.0), vec2(wide, 12.0));
        painter.rect_filled(chip, 3.0, if chosen { theme.sel } else { theme.m[0] });
        let ink = if chosen { Color32::WHITE } else { theme.ink[0] };
        text(&painter, chip.center(), Align2::CENTER_CENTER, &change_text(change.to), MONO.size(10.0), ink);
        if pointer.is_some_and(|at| chip.expand(2.0).contains(at)) {
            under = Some(change.id);
        }
    }
    row_head(&ui.painter_at(row), theme, row, "TEMPO");

    if response.drag_started() {
        state.drag = under.map(Drag::Change);
    }
    let to = pointer.map(|at| app.snap(scale.tick(at.x)));
    if let (Some(Drag::Change(id)), Some(to)) = (state.drag, to) {
        painter.vline(scale.x(to), grid.y_range(), Stroke::new(2.0, theme.sel));
        if response.drag_stopped() {
            state.drag = None;
            app.run(Action::MoveChange { id, tick: to, done: true });
        }
    } else if response.double_clicked() && under.is_none() {
        if let Some(tick) = to {
            app.run(Action::AddChange { tick, to: ChangeTo::Tempo(doc.tempo_at(tick)) });
        }
    } else if response.clicked() {
        app.run(Action::Select(under.map_or(Selected::Nothing, Selected::Change)));
    }
}

/// The chord track: the key of the song and its changes of key along the top, and the chords
/// under them, each with its numeral in the key in force and a warning sign if it has a note
/// that the key has not.
#[allow(clippy::too_many_arguments)]
fn show_chords(
    ui: &mut Ui,
    app: &mut App,
    theme: &Theme,
    state: &mut State,
    editing: &mut Option<(Id, String)>,
    doc: &Document,
    scale: Scale,
    row: Rect,
) {
    let grid = row.with_min_x(row.left() + HEADS);
    let painter = ui.painter_at(grid);
    painter.rect_filled(grid, 0.0, theme.well2);
    let strip = grid.with_max_y(grid.top() + KEYS);
    let under = grid.with_min_y(strip.bottom());
    painter.rect_filled(strip, 0.0, theme.sel2);
    let response = ui.interact(grid, Id::unique("song chords"), Sense::click_and_drag());
    let pointer = response.interact_pointer_pos().or(response.hover_pos());

    // The key the song starts in, then each change of key from where it is.
    let start = doc.key.map(|key| (KeyFor::Song, 0, format!("Key: {}", key.name())));
    let changes =
        doc.key_changes.iter().map(|c| (KeyFor::Change(c.id), c.tick, format!("Key change: {}", c.key.name())));
    let mut keys = Vec::new();
    for (target, tick, words) in start.into_iter().chain(changes) {
        let chip = Rect::from_min_size(
            pos2(scale.x(tick), strip.top()),
            vec2(theme::width(&painter, &words, SMALL) + 12.0, KEYS),
        );
        let ink = match target {
            KeyFor::Change(id) => {
                let chosen = app.view.selected == Selected::KeyChange(id);
                painter.rect_filled(chip, 3.0, if chosen { theme.sel } else { mix(theme.sel, 0.7, theme.well2) });
                Color32::WHITE
            }
            _ => theme.sel,
        };
        text(&painter, chip.left_center() + vec2(6.0, 0.0), Align2::LEFT_CENTER, &words, SMALL, ink);
        keys.push((target, chip));
    }

    for chord in &doc.chords {
        let rect = block_rect(scale, under, chord.start, chord.end());
        if rect.right() < grid.left() || rect.left() > grid.right() {
            continue;
        }
        let key = doc.key_at(chord.start);
        let outside = key.is_some_and(|key| !key.holds_chord(chord.chord));
        let (fill, edge) = match outside {
            true => (mix(theme.accent, 0.16, theme.m[0]), theme.accent),
            false => (theme.m[0], theme.m[4]),
        };
        painter.rect(rect, 4.0, fill, Stroke::new(1.0, edge), StrokeKind::Inside);
        let inside = painter.with_clip_rect(rect.intersect(grid).shrink2(vec2(2.0, 0.0)));
        let mut at = rect.left_center() + vec2(7.0, 0.0);
        if outside {
            let sign = vec![at + vec2(6.0, -6.0), at + vec2(12.0, 5.0), at + vec2(0.0, 5.0)];
            inside.add(Shape::closed_line(sign, Stroke::new(1.2, theme.accent)));
            text(&inside, at + vec2(6.0, 1.0), Align2::CENTER_CENTER, "!", SMALL.size(8.0), theme.accent);
            at.x += 17.0;
        }
        let name = text(&inside, at, Align2::LEFT_CENTER, &chord.chord.name(key), STRONG.size(13.0), theme.ink[0]);
        if let Some(key) = key {
            let numeral = pos2(name.right() + 5.0, at.y + 1.5);
            text(&inside, numeral, Align2::LEFT_CENTER, &key.numeral(chord.chord), SMALL, theme.ink[2]);
        }
        if app.view.selected == Selected::Chord(chord.id) {
            painter.rect_stroke(rect.expand(1.0), 5.0, Stroke::new(2.0, theme.sel), StrokeKind::Outside);
        }
    }

    let head = row.with_max_x(row.left() + HEADS);
    row_head(&ui.painter_at(row), theme, row, "CHORDS");
    let key = doc.key.map_or("Set key".to_string(), |key| format!("Key: {}", key.short_name()));
    let button =
        Rect::from_min_max(pos2(head.right() - 118.0, head.center().y - 11.0), head.right_center() + vec2(-8.0, 11.0));
    if theme::flat_button(ui, Id::unique("song key"), button, &key, theme).clicked() {
        app.run(Action::SetSongKey);
    }

    let chord_at = |at: Pos2| {
        let across = |c: &&SongChord| (scale.x(c.start)..scale.x(c.end())).contains(&at.x);
        doc.chords.iter().find(across).filter(|_| under.contains(at)).copied()
    };
    let key_at = |at: Pos2| keys.iter().rev().find(|(_, chip)| chip.contains(at)).map(|(target, _)| *target);
    /// Which part of a chord the pointer is on.
    fn part(scale: Scale, chord: &SongChord, at: Pos2) -> Drag {
        let edge = EDGE.min((scale.x(chord.end()) - scale.x(chord.start)) / 4.0);
        match scale.x(chord.end()) - at.x < edge {
            true => Drag::ChordEnd(chord.id),
            false => Drag::Chord(chord.id, scale.tick(at.x) - chord.start),
        }
    }
    if let Some((at, chord)) = pointer.and_then(|at| Some((at, chord_at(at)?)))
        && state.drag.is_none()
        && matches!(part(scale, &chord, at), Drag::ChordEnd(_))
    {
        ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
    }

    if response.drag_started() {
        let origin = ui.input(|i| i.pointer.press_origin());
        state.drag = origin.and_then(|at| match (key_at(at), chord_at(at)) {
            (Some(KeyFor::Change(id)), _) => Some(Drag::KeyChange(id)),
            (_, Some(chord)) => Some(part(scale, &chord, at)),
            _ => None,
        });
        match state.drag {
            Some(Drag::Chord(id, _) | Drag::ChordEnd(id)) => app.run(Action::Select(Selected::Chord(id))),
            Some(Drag::KeyChange(id)) => app.run(Action::Select(Selected::KeyChange(id))),
            _ => {}
        }
    }
    let held = state.drag.and_then(|drag| match drag {
        Drag::Chord(id, _) | Drag::ChordEnd(id) => doc.chords.iter().find(|c| c.id == id).map(|c| (drag, *c)),
        _ => None,
    });
    // The chord that was double-clicked, to type another name over it.
    let mut naming = None;
    if let (Some(Drag::KeyChange(id)), Some(at)) = (state.drag, pointer) {
        let tick = app.snap(scale.tick(at.x));
        painter.vline(scale.x(tick), grid.y_range(), Stroke::new(2.0, theme.sel));
        if response.drag_stopped() {
            app.run(Action::MoveKeyChange { id, tick, done: true });
        }
    } else if let (Some((drag, chord)), Some(at)) = (held, pointer) {
        // Where the chord would be, and what would put it there.
        let (start, end, action) = match drag {
            Drag::Chord(id, grab) => {
                let start = app.snap(scale.tick(at.x) - grab);
                (start, start + chord.length, Action::MoveChord { id, start, done: true })
            }
            _ => {
                let end = app.snap(scale.tick(at.x)).max(chord.start + 1);
                (chord.start, end, Action::ResizeChord { id: chord.id, length: end - chord.start, done: true })
            }
        };
        let ghost = block_rect(scale, under, start, end);
        painter.rect(ghost, 4.0, theme.sel.gamma_multiply(0.15), Stroke::new(1.5, theme.sel), StrokeKind::Inside);
        if response.drag_stopped() && (start, end) != (chord.start, chord.end()) {
            app.run(action);
        }
    } else if let Some(at) = pointer.filter(|_| response.double_clicked()) {
        match (key_at(at), chord_at(at)) {
            (Some(target), _) => app.run(Action::ShowKeyPicker(target)),
            (None, _) if strip.contains(at) => app.run(Action::ShowKeyPicker(KeyFor::New(app.snap(scale.tick(at.x))))),
            (None, Some(chord)) => naming = Some(chord.id),
            (None, None) => app.run(Action::AddChordAt(app.snap_before(scale.tick(at.x)))),
        }
    } else if let Some(at) = pointer.filter(|_| response.clicked()) {
        match (key_at(at), chord_at(at)) {
            (Some(KeyFor::Change(id)), _) => app.run(Action::Select(Selected::KeyChange(id))),
            (_, Some(chord)) => app.run(Action::Select(Selected::Chord(chord.id))),
            _ => {
                app.run(Action::Select(Selected::Nothing));
                app.run(Action::SetSongCursor(app.snap(scale.tick(at.x))));
            }
        }
    }
    if response.drag_stopped() {
        state.drag = None;
    }
    // The field is over the chord, and is wide enough to type in on a short chord too.
    for chord in &doc.chords {
        let rect = block_rect(scale, under, chord.start, chord.end());
        let field = Rect::from_min_size(rect.left_top(), vec2(rect.width().max(90.0), rect.height()));
        let (id, name) = (Id::unique(("chord in the track", chord.id)), chord.chord.name(doc.key_at(chord.start)));
        if let Some(name) = theme::field_in_place(ui, id, field, &name, editing, naming == Some(chord.id)) {
            app.run(Action::NameChord { id: chord.id, name });
        }
    }
}

fn show_lanes(ui: &mut Ui, app: &mut App, theme: &Theme, state: &mut State, doc: &Document, scale: Scale, area: Rect) {
    let height = |state: &State, module: noot_doc::Id| match state.folded.contains(&module) {
        true => FOLDED,
        false => state.heights.get(&module).copied().unwrap_or(LANE),
    };
    let lanes = lanes(app, doc);
    if lanes.is_empty() {
        let how = "No modules to play yet. Add one in the module editor, and it gets a lane here.";
        text(ui.painter(), area.center(), Align2::CENTER_CENTER, how, BODY.size(13.0), theme.ink[2]);
    }
    // Each lane, and under it the automation tracks of its modules. A folded lane shows none.
    let tracks = |under: Option<noot_doc::Id>| {
        let lanes = &lanes;
        doc.automation.iter().filter(move |track| lane_of(doc, lanes, track.module) == under)
    };
    let mut rows: Vec<(Row, f32)> = Vec::new();
    for owner in &lanes {
        rows.push((Row::Lane(*owner), height(state, owner.id())));
        if !state.folded.contains(&owner.id()) {
            rows.extend(tracks(Some(owner.id())).map(|track| (Row::Track(track), AUTOMATION)));
        }
    }
    rows.extend(tracks(None).map(|track| (Row::Track(track), AUTOMATION)));
    let total: f32 = rows.iter().map(|row| row.1).sum();
    let bars = bars_in_view(doc, scale, area.right());
    crate::scrolled(ui, area, "lanes", total.max(area.height()), |ui, origin| {
        let mut y = origin.y;
        for (what, height) in rows {
            let row = Rect::from_min_size(pos2(area.left(), y), vec2(area.width(), height));
            y = row.bottom();
            if !ui.is_rect_visible(row) {
                continue;
            }
            let grid = row.with_min_x(row.left() + HEADS);
            match what {
                Row::Lane(owner) => {
                    lane_grid(ui, app, theme, state, doc, scale, owner, grid, &bars);
                    lane_head(ui, app, theme, state, owner, row.with_max_x(grid.left()));
                }
                Row::Track(track) => automation_row(ui, app, theme, doc, scale, track, row, &bars),
            }
            ui.painter().hline(row.x_range(), row.bottom() - 0.5, Stroke::new(1.0, theme.line2));
        }
    });
}

/// The row of an automation track: the name of its setting, a button that deletes the
/// track, and its line across the song. A drag moves a corner or makes one, a click makes
/// one, and a right-click takes one out. A corner goes to the snap of the song unless Shift
/// is held.
#[allow(clippy::too_many_arguments)]
fn automation_row(
    ui: &Ui,
    app: &mut App,
    theme: &Theme,
    doc: &Document,
    scale: Scale,
    track: &Automation,
    row: Rect,
    bars: &[(noot_doc::Bar, f32, f32)],
) {
    let (head, grid) = (row.with_max_x(row.left() + HEADS), row.with_min_x(row.left() + HEADS));
    let colour = doc.module(track.module).map_or(theme.control, |module| theme::colour(module.colour));
    let painter = ui.painter_at(head);
    painter.rect_filled(head, 0.0, theme.m[0]);
    painter.rect_filled(
        Rect::from_x_y_ranges(head.left() + 8.0..=head.left() + 12.0, head.y_range().shrink(5.0)),
        2.0,
        colour.gamma_multiply(0.5),
    );
    let name = app.setting_name(track.module, track.line.param);
    let at = pos2(head.left() + 38.0, head.center().y);
    // The letters that the track takes its setting from while the song plays.
    let letters = app.letters_of(track.module, track.line.param);
    let marks = letters.len().min(3) as f32 * 12.0;
    let room = head.right() - 34.0 - at.x - marks;
    theme::text_within(&painter, at, Align2::LEFT_CENTER, &name, BODY, theme.control, room, 1);
    if !letters.is_empty() {
        let from = pos2(head.right() - 30.0 - marks, head.center().y - 5.5);
        crate::graph::letter_marks(&painter, app, theme, from, track.module, track.line.param);
        let over = Rect::from_min_size(from, vec2(marks, 11.0)).expand(3.0);
        let names: Vec<String> = letters.iter().map(char::to_string).collect();
        let (of, does) = if names.len() == 1 { ("letter", "does") } else { ("letters", "do") };
        let says =
            format!("While the song plays, this track has {name}. The {of} {} {does} not move it.", names.join(", "));
        ui.interact(over, Id::unique(("automation letters", track.id)), Sense::hover()).on_hover_text(says);
    }
    let delete = Rect::from_center_size(pos2(head.right() - 18.0, head.center().y), vec2(18.0, 17.0));
    let button = theme::button(ui, Id::unique(("delete automation", track.id)), delete, "x", false, theme);
    if button.on_hover_text("Delete this automation track").clicked() {
        app.run(Action::RemoveAutomation(track.id));
    }
    painter.vline(head.right() - 0.5, head.y_range(), Stroke::new(1.0, theme.m[4]));

    let painter = ui.painter_at(grid);
    painter.rect_filled(grid, 0.0, theme.m[0]);
    for (bar, x, width) in bars {
        if bar.number % numbered_every(*width) == 0 {
            painter.vline(*x, grid.y_range(), Stroke::new(1.0, theme.line2));
        }
    }
    let plot = grid.shrink2(vec2(0.0, 7.0));
    let place_of = |(tick, knob): (Tick, f32)| pos2(scale.x(tick), plot.bottom() - knob * plot.height());
    let corners: Vec<Pos2> = track.line.points.iter().map(|corner| place_of(*corner)).collect();
    let (Some(first), Some(last)) = (corners.first(), corners.last()) else { return };
    // The line is level before its first corner and after its last one.
    let ends = (pos2(grid.left().min(first.x), first.y), pos2(grid.right().max(last.x), last.y));
    let run: Vec<Pos2> = [ends.0].into_iter().chain(corners.iter().copied()).chain([ends.1]).collect();
    let id = Id::unique(("automation", track.id));
    let response = ui.interact(grid, id, Sense::click_and_drag());
    let near = |at: Pos2| corners.iter().position(|corner| corner.distance(at) <= REACH);
    let pointed = response.hover_pos().and_then(near);
    painter.add(Shape::line(run, Stroke::new(1.8, theme.control)));
    for (c, corner) in corners.iter().enumerate().filter(|(_, corner)| grid.expand(REACH).contains(**corner)) {
        let size = if pointed == Some(c) { 5.5 } else { 3.5 };
        painter.circle(*corner, size, theme.control, Stroke::new(1.5, theme.m[0]));
    }

    let fine = ui.input(|i| i.modifiers.shift);
    let place = |app: &App, at: Pos2| {
        let tick = scale.tick(at.x).max(0);
        let tick = if fine { tick } else { app.snap(tick) };
        (tick, ((plot.bottom() - at.y) / plot.height()).clamp(0.0, 1.0))
    };
    let track = track.id;
    let pointer = response.interact_pointer_pos().or(ui.input(|i| i.pointer.latest_pos()));
    if response.drag_started()
        && let Some(from) = ui.input(|i| i.pointer.press_origin())
    {
        // A drag takes hold of the corner it starts on, or makes one there.
        let held = near(from).or_else(|| {
            let (tick, knob) = place(app, from);
            app.run(Action::SetAutomationPoint { track, point: None, tick, knob, done: false });
            let now = app.doc().automation.iter().find(|now| now.id == track)?;
            now.line.points.iter().position(|corner| corner.0 == tick)
        });
        ui.data_mut(|data| match held {
            Some(corner) => drop(data.insert_temp(id, corner)),
            None => data.remove::<usize>(id),
        });
    }
    let held = ui.data(|data| data.get_temp::<usize>(id));
    if let (Some(point), Some(at)) = (held, pointer)
        && (response.dragged() || response.drag_stopped())
    {
        let (tick, knob) = place(app, at);
        let done = response.drag_stopped();
        app.run(Action::SetAutomationPoint { track, point: Some(point), tick, knob, done });
    }
    if response.drag_stopped() {
        ui.data_mut(|data| data.remove::<usize>(id));
    }
    if let Some(at) = pointer.filter(|_| response.clicked())
        && near(at).is_none()
    {
        let (tick, knob) = place(app, at);
        app.run(Action::SetAutomationPoint { track, point: None, tick, knob, done: true });
    }
    if let Some(point) = pointer.filter(|_| response.secondary_clicked()).and_then(near) {
        app.run(Action::RemoveAutomationPoint { track, point });
    }
}

fn lane_head(ui: &Ui, app: &mut App, theme: &Theme, state: &mut State, owner: Owner, head: Rect) {
    let painter = ui.painter_at(head);
    let (id, colour) = (owner.id(), owner.colour(theme));
    let folded = state.folded.contains(&id);
    let chosen = match owner {
        Owner::Group(..) | Owner::Part(..) => app.view.selected == Selected::Group(id),
        _ => app.view.selected == Selected::Module(id),
    };
    painter.rect_filled(head, 0.0, if chosen { theme.sel2 } else { theme.m[1] });
    painter.rect_filled(
        Rect::from_x_y_ranges(head.left() + 8.0..=head.left() + 12.0, head.y_range().shrink(5.0)),
        2.0,
        colour,
    );
    let response = ui.interact(head, Id::unique(("lane head", id)), Sense::click());
    if let Owner::Module(module) = owner {
        lane_of_module(ui, app, theme, module, &response, head);
    }
    // The innermost group around a module that is split out: "Join" gives it one lane again.
    let split = |group: &noot_doc::Id| app.doc().group(*group).is_some_and(|group| group.split);
    let to_join = match owner {
        Owner::Module(_) | Owner::Part(..) => app.doc().groups_of(id).into_iter().find(split),
        _ => None,
    };
    let (label, action) = match (owner, to_join) {
        (Owner::Group(group, _), _) => ("Split", Some(Action::SplitGroup { id: group.id, split: true })),
        (_, Some(group)) => ("Join", Some(Action::SplitGroup { id: group, split: false })),
        _ => ("", None),
    };
    if let Some(action) = action.clone() {
        let button = Rect::from_center_size(pos2(head.right() - 70.0, head.center().y), vec2(36.0, 17.0));
        if theme::button(ui, Id::unique(("lane split", id)), button, label, false, theme).clicked() {
            app.run(action);
        }
    }
    if matches!(owner, Owner::Group(..) | Owner::Part(..)) && response.clicked() {
        app.run(Action::Select(Selected::Group(id)));
    }
    // The lane of a view says what it holds where a module says what it is.
    let own = app.doc().lanes.iter().find(|lane| lane.module == id).and_then(|lane| lane.display);
    let inside;
    let kind = match owner {
        Owner::Module(module) => app.descriptor(&module.kind).map_or(module.kind.as_str(), |d| d.name.as_str()),
        Owner::View(_) => "Controller moves",
        Owner::Part(..) => "The part of the group",
        Owner::Group(..) => {
            let count = app.doc().members(id).count();
            inside = format!("Group - {count} {}", if count == 1 { "module" } else { "modules" });
            inside.as_str()
        }
    };
    // A lane that draws its blocks in its own way says how.
    let kind = match own {
        Some(display) => format!("{kind} - {}", short(display)),
        None => kind.to_string(),
    };

    // The arrow points down at an open lane and across at a folded one.
    let fold = Rect::from_center_size(pos2(head.left() + 24.0, head.center().y), vec2(16.0, 16.0));
    let (c, r) = (fold.center(), 4.0);
    let arrow = match folded {
        true => vec![c + vec2(-r * 0.6, -r), c + vec2(r * 0.8, 0.0), c + vec2(-r * 0.6, r)],
        false => vec![c + vec2(-r, -r * 0.6), c + vec2(r, -r * 0.6), c + vec2(0.0, r * 0.8)],
    };
    painter.add(Shape::convex_polygon(arrow, theme.ink[2], Stroke::NONE));
    if ui.interact(fold, Id::unique(("fold", id)), Sense::click()).clicked() {
        let _ = if folded { state.folded.remove(&id) } else { state.folded.insert(id) };
    }

    let name = pos2(head.left() + 38.0, head.center().y - if folded || head.height() < 36.0 { 0.0 } else { 7.0 });
    // The names end before the buttons of the lane.
    let room = head.right() - if action.is_some() { 92.0 } else { 50.0 } - name.x;
    theme::text_within(&painter, name, Align2::LEFT_CENTER, owner.name(), STRONG, theme.ink[0], room, 1);
    if !folded && head.height() >= 36.0 {
        theme::text_within(&painter, name + vec2(0.0, 14.0), Align2::LEFT_CENTER, &kind, SMALL, theme.ink[2], room, 1);
    }
    if !folded {
        // The bottom edge is dragged to make the lane taller or shorter.
        let edge = Rect::from_x_y_ranges(head.x_range(), head.bottom() - 4.0..=head.bottom());
        let response = ui.interact(edge, Id::unique(("lane height", id)), Sense::drag());
        if response.hovered() || response.dragged() {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
        }
        if response.dragged() {
            let now = state.heights.get(&id).copied().unwrap_or(LANE);
            state.heights.insert(id, (now + response.drag_delta().y).clamp(30.0, 200.0));
        }
    }
    painter.vline(head.right() - 0.5, head.y_range(), Stroke::new(1.0, theme.m[4]));
}

/// What the head of a module's lane does that the lane of a view does not: a click selects
/// the module, a right-click chooses how its blocks are drawn, and it has mute and solo.
pub(crate) fn lane_of_module(
    ui: &Ui,
    app: &mut App,
    theme: &Theme,
    module: &Module,
    response: &egui::Response,
    head: Rect,
) {
    let painter = ui.painter_at(head);
    if response.clicked() {
        app.run(Action::Select(Selected::Module(module.id)));
    }
    // A right-click chooses what is drawn inside the blocks of this lane alone.
    let own = app.doc().lanes.iter().find(|lane| lane.module == module.id).and_then(|lane| lane.display);
    let mut chosen = None;
    response.context_menu(|ui| {
        ui.set_min_width(240.0);
        menu_heading(ui, theme, &format!("BLOCKS ON THE {} LANE", module.name.to_uppercase()));
        let project = format!("Same as the project ({})", app.doc().block_display.name());
        if menu_row(ui, theme, &project, "", own.is_none()) {
            chosen = Some(None);
        }
        for display in BlockDisplay::ALL {
            if menu_row(ui, theme, display.name(), "", own == Some(display)) {
                chosen = Some(Some(display));
            }
        }
    });
    if let Some(display) = chosen {
        app.run(Action::SetLaneDisplay { module: module.id, display });
    }
    for (n, (label, flag, lit, colour)) in
        [("M", Flag::Mute, module.mute, theme.rec), ("S", Flag::Solo, module.solo, theme.volume)]
            .into_iter()
            .enumerate()
    {
        let button =
            Rect::from_center_size(pos2(head.right() - 38.0 + n as f32 * 20.0, head.center().y), vec2(17.0, 15.0));
        let response = ui.interact(button, Id::unique(("lane", label, module.id)), Sense::click());
        painter.rect(
            button,
            3.0,
            if lit { colour } else { theme.m[0] },
            Stroke::new(1.0, theme.m[4]),
            StrokeKind::Inside,
        );
        let ink = if lit { Color32::WHITE } else { theme.ink[1] };
        text(&painter, button.center(), Align2::CENTER_CENTER, label, STRONG.size(9.5), ink);
        if response.clicked() {
            app.run(Action::Toggle(module.id, flag));
        }
    }
}

/// Each time round of the pattern of a block: where it starts, or would have started if it
/// began before the block, which time round it is, and the stretch of the block that it is
/// played in. A block that starts its pattern again on the bar cuts a time round short there.
fn rounds(doc: &Document, block: &Block, length: Tick) -> Vec<(Tick, i64, Tick, Tick)> {
    let mut rounds = Vec::new();
    for (from, to, origin) in doc.runs(block) {
        let mut turn = (from - origin).div_euclid(length);
        while origin + turn * length < to {
            rounds.push((origin + turn * length, turn, from, to));
            turn += 1;
        }
    }
    rounds
}

/// How the pattern of a block goes against the song, in a few words beside the name of the
/// block: its fit, after how many bars it lines up with the bars again, and whether it
/// starts again on the bar.
fn own_time_tag(doc: &Document, block: &Block, pattern: &Pattern) -> String {
    let mut says = Vec::new();
    if let Some((own, song)) = pattern.fit {
        says.push(format!("fit {own}:{song}"));
    }
    if let Some(bars) = doc.lines_up(block) {
        // Its time signature is said where it is not that of the song.
        let (beats, unit) = pattern.time_signature;
        if pattern.time_signature != doc.bar_at(block.start).time_signature {
            says.push(format!("{beats}/{unit}"));
        }
        says.push(format!("lines up every {bars} bars"));
    }
    match block.restart {
        0 => {}
        1 => says.push("starts again every bar".into()),
        bars => says.push(format!("starts again every {bars} bars")),
    }
    says.join(" - ")
}

/// The marks in a block that show how its pattern goes against the song. A faint line where
/// the pattern starts again. For a pattern that drifts against the bars, a darker line with
/// an arrow head where it starts on a bar line of the song. Dashed lines at the bars of a
/// pattern whose bars are not those of the song. For a pattern that is fitted, a tick at
/// the bottom for each of its own beats.
#[allow(clippy::too_many_arguments)]
fn own_time(
    painter: &Painter,
    theme: &Theme,
    doc: &Document,
    scale: Scale,
    block: &Block,
    pattern: &Pattern,
    rect: Rect,
    colour: Color32,
) {
    let (length, bar, beat) = (pattern.length(), pattern.bar(), pattern.beat());
    let (faint, dark) = (mix(colour, 0.6, theme.well), mix(colour, 0.8, Color32::BLACK));
    let drifts = doc.lines_up(block).is_some();
    let song_bar = noot_doc::bar_ticks(doc.bar_at(block.start).time_signature);
    let wide = |ticks: Tick| scale.x(ticks) - scale.x(0);
    let seen = painter.clip_rect();
    for (from, _, starts, ends) in rounds(doc, block, length) {
        let (first, last) = (from.max(starts), (from + length).min(ends));
        if scale.x(last) < seen.left() || scale.x(first) > seen.right() {
            continue;
        }
        if from > block.start {
            painter.vline(scale.x(from), rect.y_range(), Stroke::new(1.0, faint));
            if drifts && doc.bar_at(from).start == from {
                let top = pos2(scale.x(from), rect.top());
                painter.vline(top.x, rect.y_range(), Stroke::new(1.6, dark));
                let head = vec![top + vec2(-3.5, 0.0), top + vec2(3.5, 0.0), top + vec2(0.0, 4.0)];
                painter.add(Shape::convex_polygon(head, dark, Stroke::NONE));
            }
        }
        // The bars of the pattern, where they are not the bars of the song.
        let own_bars = bar != song_bar && bar > 0 && bar < length && wide(bar) >= 6.0;
        for at in (1..).map(|n| from + n * bar).take_while(|at| own_bars && *at < last) {
            if at > first {
                let line = [pos2(scale.x(at), rect.top()), pos2(scale.x(at), rect.bottom())];
                painter.extend(Shape::dashed_line(&line, Stroke::new(1.0, faint), 2.0, 2.0));
            }
        }
        // The beats of a pattern that is fitted, which are not the beats of the song.
        let own_beats = pattern.fit.is_some() && beat > 0 && wide(beat) >= 4.0;
        for (n, at) in (0..).map(|n| (n, from + n * beat)).take_while(|(_, at)| own_beats && *at < last) {
            if at >= first {
                let tall = if n == 0 { 6.0 } else { 4.0 };
                painter.vline(scale.x(at), rect.bottom() - tall..=rect.bottom(), Stroke::new(1.2, dark));
            }
        }
    }
}

/// A small disc that fills clockwise from the top: how far through its pattern a block is.
fn cycle(painter: &Painter, centre: Pos2, through: f32, colour: Color32, theme: &Theme) {
    let radius = 6.0;
    painter.circle(centre, radius, theme.m[0], Stroke::new(1.0, mix(colour, 0.7, Color32::BLACK)));
    let on_the_rim = |share: f32| {
        let angle = share * std::f32::consts::TAU;
        centre + vec2(angle.sin(), -angle.cos()) * (radius - 1.0)
    };
    // Two halves, so that each piece that is filled bulges outwards only.
    let through = through.clamp(0.0, 1.0);
    for (from, to) in [(0.0, through.min(0.5)), (0.5, through)] {
        if to > from {
            let steps = ((to - from) * 32.0).ceil().max(1.0) as usize;
            let rim = (0..=steps).map(|step| on_the_rim(from + (to - from) * step as f32 / steps as f32));
            painter.add(Shape::convex_polygon([centre].into_iter().chain(rim).collect(), colour, Stroke::NONE));
        }
    }
}

/// Where a block is on a lane.
fn block_rect(scale: Scale, grid: Rect, start: Tick, end: Tick) -> Rect {
    let inset = if grid.height() < 30.0 { 4.0 } else { 3.0 };
    Rect::from_x_y_ranges(scale.x(start) + 1.0..=scale.x(end) - 1.0, grid.y_range().shrink(inset))
}

#[allow(clippy::too_many_arguments)]
fn lane_grid(
    ui: &Ui,
    app: &mut App,
    theme: &Theme,
    state: &mut State,
    doc: &Document,
    scale: Scale,
    owner: Owner,
    grid: Rect,
    bars: &[(noot_doc::Bar, f32, f32)],
) {
    let painter = ui.painter_at(grid);
    for (bar, x, width) in bars {
        let every = numbered_every(*width);
        if bar.number % every == 0 {
            painter.vline(*x, grid.y_range(), Stroke::new(1.0, theme.line));
        } else if *width >= 4.0 {
            painter.vline(*x, grid.y_range(), Stroke::new(1.0, theme.line2));
        }
    }
    let colour = owner.colour(theme);
    let blocks: Vec<Block> = match owner {
        Owner::Group(group, _) => app.group_blocks(group.id),
        _ => blocks_of(doc, owner.id()).to_vec(),
    };
    let wanted = doc.display_of(owner.id());
    let fade = if matches!(owner, Owner::Module(module) if module.mute) { 0.45 } else { 1.0 };
    for block in &blocks {
        let rect = block_rect(scale, grid, block.start, block.end());
        if rect.right() < grid.left() || rect.left() > grid.right() {
            continue;
        }
        let pattern = doc.pattern(block.pattern);
        // The block of a long file player places its file in the song. Its pattern holds nothing.
        let file = pattern.filter(|p| app.plays_files(p.module)).and_then(|p| doc.module(p.module));
        painter.rect_filled(rect, 5.0, mix(colour, 0.26, theme.well).gamma_multiply(fade));
        // A faint line where the pattern starts again, and the marks of a pattern that does
        // not keep to the bars or the beats of the song. They are under the name.
        if let Some(pattern) = pattern.filter(|p| p.length() > 0 && file.is_none()) {
            let marks = rect.with_min_y(rect.top() + if rect.height() >= 24.0 { 15.0 } else { 0.0 });
            own_time(&painter, theme, doc, scale, block, pattern, marks, colour);
        }
        let border = mix(colour, 0.75, Color32::BLACK).gamma_multiply(fade);
        painter.rect_stroke(rect, 5.0, Stroke::new(1.0, border), StrokeKind::Inside);
        if rect.height() >= 24.0 {
            let strip = rect.with_max_y(rect.top() + 15.0);
            let corners = egui::CornerRadius { nw: 5, ne: 5, sw: 0, se: 0 };
            painter.rect_filled(strip, corners, mix(colour, 0.88, Color32::BLACK).gamma_multiply(fade));
            let name = painter.with_clip_rect(strip.intersect(grid).shrink2(vec2(3.0, 0.0)));
            let mut at = strip.left_center() + vec2(5.0, 0.0);
            if blocks_playing(doc, block.pattern) > 1 {
                // Two rings: a linked copy.
                for ring in [0.0, 4.0] {
                    name.circle_stroke(at + vec2(3.0 + ring, 0.0), 2.6, Stroke::new(1.0, Color32::WHITE));
                }
                at.x += 13.0;
            }
            if app.guessed(block) {
                // A warning sign: a scale was guessed for it, and it is to be checked by ear.
                let sign = vec![at + vec2(5.0, -5.0), at + vec2(10.0, 4.0), at + vec2(0.0, 4.0)];
                name.add(Shape::closed_line(sign, Stroke::new(1.0, Color32::WHITE)));
                text(&name, at + vec2(5.0, 0.5), Align2::CENTER_CENTER, "!", SMALL.size(7.0), Color32::WHITE);
                at.x += 14.0;
            }
            let mut named = pattern.map_or("?".into(), |p| doc.pattern_name(p));
            if matches!(owner, Owner::Group(..)) {
                named = app.group_block_name(block.id);
            }
            if !block.order().is_empty() {
                // The variations it plays in turn, in place of the number of the one it names.
                named = format!("{}: {}", pattern.map_or("?", |p| p.name.as_str()), app.order_text(block));
            }
            if let Some(slot) = file.and_then(|module| module.samples.first()?.as_ref()) {
                named = slot.name.clone();
            }
            // At the right of the name, how the pattern goes against the song, where there
            // is the room for it.
            let tag = pattern.filter(|_| file.is_none()).map_or(String::new(), |p| own_time_tag(doc, block, p));
            let name = match tag.is_empty() || strip.width() - tag.len() as f32 * 5.4 < 70.0 {
                true => name,
                false => {
                    let (right, ink) = (strip.right_center() - vec2(6.0, 0.0), Color32::WHITE.gamma_multiply(0.85));
                    let written = text(&name, right, Align2::RIGHT_CENTER, &tag, SMALL, ink);
                    name.with_clip_rect(name.clip_rect().with_max_x(written.left() - 6.0))
                }
            };
            text(&name, at, Align2::LEFT_CENTER, &named, STRONG.size(10.0), Color32::WHITE);
        }
        // What the pattern holds, under the name, if there is the room to draw it clearly. On
        // the lane of a group there is a strip for each module that plays there, in its colour.
        let under = if rect.height() >= 24.0 { 15.0 } else { rect.height() };
        let whole = rect.with_min_y(rect.top() + under).shrink(2.0);
        let together: Vec<Block> = match owner {
            Owner::Group(..) => app.partners(block.id).into_iter().filter_map(|id| Some(*doc.block(id)?.1)).collect(),
            _ => vec![*block],
        };
        let strip = whole.height() / together.len().max(1) as f32;
        for (n, block) in together.iter().enumerate() {
            let Some(pattern) = doc.pattern(block.pattern).filter(|p| p.length() > 0) else { continue };
            let inside =
                whole.with_min_y(whole.top() + n as f32 * strip).with_max_y(whole.top() + (n + 1) as f32 * strip);
            let colour = match owner {
                Owner::Group(..) => doc.module(pattern.module).map_or(colour, |module| theme::colour(module.colour)),
                _ => colour,
            };
            // Darker than the block on a light theme, and lighter on a dark one.
            let ink = mix(colour, 0.7, theme.ink[0]).gamma_multiply(fade);
            // The wave of a long file, where the file is in the song: the times in it go by
            // at the tempos of the song.
            if app.plays_files(pattern.module) {
                let seen = inside.intersect(grid);
                if let Some(file) = app.long_file(pattern.module).filter(|_| seen.is_positive()) {
                    let starts = app.seconds_at(block.start - block.offset);
                    let at = |x: f32| app.seconds_at(scale.tick(x)) - starts;
                    crate::parts::long_wave(&painter, file, at, seen, ink);
                }
                continue;
            }
            let picture = picture_of(state, pattern);
            let room = [inside.width().max(0.0), inside.height().max(0.0)];
            let row = scale.beat * noot_app::row_ticks(pattern) as f32 / TICKS_PER_BEAT as f32;
            let display = display_that_fits(wanted, room, row, picture.sounds.len());
            // Once for each time the pattern plays through. Where the block starts its pattern
            // again on the bar, a time round is drawn as far as that bar.
            let rounds = rounds(doc, block, pattern.length());
            for &(from, turn, starts, ends) in &rounds {
                let turn_rect =
                    Rect::from_x_y_ranges(scale.x(from)..=scale.x(from + pattern.length()), inside.y_range());
                if turn_rect.right() < grid.left() || turn_rect.left() > grid.right() {
                    continue;
                }
                let played = Rect::from_x_y_ranges(scale.x(starts)..=scale.x(ends), inside.y_range());
                let art = painter.with_clip_rect(inside.intersect(grid).intersect(played));
                // The lines drawn in the pattern of a modulator, whatever was chosen for notes.
                for line in pattern.lines.iter().filter(|_| inside.height() >= 8.0) {
                    let run = crate::lines::outline(line, pattern.length(), turn_rect.shrink2(vec2(0.0, 1.5)));
                    art.add(Shape::line(run, Stroke::new(1.4, ink)));
                }
                // The moves recorded on a view: for each controller, a line that steps where
                // it was put.
                let moves = matches!(owner, Owner::View(_)) && inside.height() >= 8.0;
                for column in pattern.columns.iter().filter(|_| moves) {
                    let run = steps(column, pattern.rows, turn_rect.shrink2(vec2(0.0, 1.5)));
                    art.add(Shape::line(run, Stroke::new(1.2, ink)));
                }
                // A block that plays variations in turn shows the one that each time round
                // plays, with its number.
                let in_turn =
                    (!block.order().is_empty()).then(|| doc.pattern(doc.pattern_in_turn(block, turn.max(0) as usize)));
                let plays = in_turn.flatten().unwrap_or(pattern);
                if display != BlockDisplay::Name {
                    draw_picture(&art, display, &picture_of(state, plays), pattern.rows, turn_rect, ink);
                }
                if in_turn.is_some() && inside.height() >= 10.0 {
                    let number = plays.number.max(1).to_string();
                    text(&art, turn_rect.left_top() + vec2(3.0, 0.0), Align2::LEFT_TOP, &number, SMALL.size(8.5), ink);
                }
            }
            // While the song plays in a block whose pattern goes round, a small disc fills
            // as the pattern goes through, so that it can be seen when it comes round.
            let now = app.song_position().filter(|_| n == 0 && rounds.len() > 1 && rect.height() >= 24.0);
            let round = now.and_then(|now| {
                let plays = |&&(from, _, starts, ends): &&(Tick, i64, Tick, Tick)| {
                    (starts.max(from)..ends.min(from + pattern.length())).contains(&now)
                };
                rounds.iter().find(plays).map(|(from, ..)| (now - from) as f32 / pattern.length() as f32)
            });
            if let Some(through) = round {
                cycle(&painter, rect.right_bottom() - vec2(10.0, 10.0), through, colour, theme);
            }
        }
        if app.view.selected == Selected::Block(block.id) {
            painter.rect_stroke(rect.expand(1.0), 6.0, Stroke::new(2.0, theme.sel), StrokeKind::Outside);
        }
    }

    let response = ui.interact(grid, Id::unique(("lane", owner.id())), Sense::click_and_drag());
    let pointer = response.interact_pointer_pos().or(response.hover_pos());
    let block_at = |at: Pos2| blocks.iter().find(|b| (scale.x(b.start)..scale.x(b.end())).contains(&at.x)).copied();
    // Pointing at a block shows a bigger picture of what is in it.
    let pointed = response.hover_pos().and_then(block_at).filter(|_| state.drag.is_none());
    let pointed = pointed.filter(|_| !app.settings().no_block_preview);
    let patterns = pointed.and_then(|block| doc.pattern(block.pattern)).filter(|p| !app.plays_files(p.module));
    let response = match patterns {
        Some(pattern) => {
            let picture = picture_of(state, pattern);
            response.on_hover_ui_at_pointer(|ui| preview(ui, theme, doc, pattern, &picture, wanted, colour))
        }
        None => response,
    };
    /// Which part of a block the pointer is on.
    fn part(scale: Scale, block: &Block, at: Pos2) -> Drag {
        // A short block is all middle, or it could not be moved.
        let edge = EDGE.min((scale.x(block.end()) - scale.x(block.start)) / 4.0);
        match at.x {
            x if x - scale.x(block.start) < edge => Drag::Trim(block.id),
            x if scale.x(block.end()) - x < edge => Drag::Resize(block.id),
            x => Drag::Move(block.id, scale.tick(x) - block.start),
        }
    }
    if let Some((at, block)) = pointer.and_then(|at| Some((at, block_at(at)?)))
        && state.drag.is_none()
        && !matches!(part(scale, &block, at), Drag::Move(..))
    {
        ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
    }

    if response.drag_started() {
        let origin = ui.input(|i| i.pointer.press_origin());
        state.drag = origin.and_then(|at| Some(part(scale, &block_at(at)?, at)));
        if let Some(Drag::Move(id, _) | Drag::Trim(id) | Drag::Resize(id)) = state.drag {
            app.run(Action::Select(Selected::Block(id)));
        }
    }
    let held = state.drag.and_then(|drag| match drag {
        Drag::Move(id, _) | Drag::Trim(id) | Drag::Resize(id) => blocks.iter().find(|b| b.id == id).map(|b| (drag, *b)),
        _ => None,
    });
    if let (Some((drag, block)), Some(at)) = (held, pointer) {
        let copy = ui.input(|i| i.modifiers.command);
        // Where the block would be, and what would put it there.
        let (start, end, action) = match drag {
            Drag::Move(id, grab) => {
                let start = app.snap(scale.tick(at.x) - grab);
                let action = match copy {
                    true => Action::CopyBlock { id, start },
                    false => Action::MoveBlock { id, start, done: true },
                };
                (start, start + block.length, action)
            }
            Drag::Trim(id) => {
                let start = app.snap(scale.tick(at.x)).min(block.end() - 1);
                (start, block.end(), Action::TrimBlock { id, start, done: true })
            }
            _ => {
                // With Alt held, the pattern is fitted to the new length: the block plays what
                // it played, faster or slower. A fit needs whole beats.
                let fit = ui.input(|i| i.modifiers.alt) && matches!(owner, Owner::Module(_) | Owner::Part(..));
                let to_the_beat = |tick: Tick| (tick + TICKS_PER_BEAT / 2).div_euclid(TICKS_PER_BEAT) * TICKS_PER_BEAT;
                let end = match fit && app.view.snap == Snap::Off {
                    true => to_the_beat(scale.tick(at.x)).max(block.start + TICKS_PER_BEAT),
                    false => app.snap(scale.tick(at.x)).max(block.start + 1),
                };
                let action = match fit {
                    true => Action::FitBlock { id: block.id, end, done: true },
                    false => Action::ResizeBlock { id: block.id, length: end - block.start, done: true },
                };
                (block.start, end, action)
            }
        };
        let ghost = block_rect(scale, grid, start, end);
        painter.rect(ghost, 5.0, theme.sel.gamma_multiply(0.15), Stroke::new(1.5, theme.sel), StrokeKind::Inside);
        if response.drag_stopped() {
            state.drag = None;
            if (start, end) != (block.start, block.end()) || copy {
                app.run(action);
            }
        }
    } else if let Some(at) = pointer.filter(|_| response.double_clicked()) {
        match (block_at(at), owner) {
            // Into the pattern editor, to see what the block plays.
            (Some(block), _) => {
                app.run(Action::SelectPattern(block.pattern));
                app.run(Action::ShowTab(Tab::Pattern));
            }
            (None, Owner::Module(_) | Owner::Part(..)) => {
                app.run(Action::AddBlockOn { module: owner.id(), start: app.snap_before(scale.tick(at.x)) })
            }
            (None, Owner::Group(group, _)) => {
                app.run(Action::AddGroupBlock { group: group.id, start: app.snap_before(scale.tick(at.x)) })
            }
            // The blocks of a view are made by recording.
            (None, Owner::View(_)) => {}
        }
    } else if let Some(at) = pointer.filter(|_| response.clicked()) {
        match block_at(at) {
            Some(block) => app.run(Action::Select(Selected::Block(block.id))),
            None => {
                app.run(Action::Select(Selected::Nothing));
                app.run(Action::SetSongCursor(app.snap(scale.tick(at.x))));
            }
        }
    }
    if response.drag_stopped() {
        state.drag = None;
    }
}

/// The moves of one controller as a line across a turn of the pattern: level until the next
/// move, with the top of the travel at the top.
pub(crate) fn steps(column: &noot_doc::ParamColumn, rows: u32, turn: Rect) -> Vec<Pos2> {
    let mut line: Vec<Pos2> = Vec::new();
    for (row, cell) in &column.cells {
        let x = turn.left() + *row as f32 / rows.max(1) as f32 * turn.width();
        let y = turn.bottom() - *cell as f32 / noot_doc::KNOB_TOP as f32 * turn.height();
        line.extend(line.last().map(|before| pos2(x, before.y)));
        line.push(pos2(x, y));
    }
    line.extend(line.last().map(|last| pos2(turn.right(), last.y)));
    line
}

/// How many blocks of the song play a pattern.
fn blocks_playing(doc: &Document, pattern: noot_doc::Id) -> usize {
    doc.lanes.iter().flat_map(|lane| &lane.blocks).filter(|block| block.pattern == pattern).count()
}

/// The whole song in one strip, with the part that is in view marked. A click or a drag
/// brings another part into view.
fn show_overview(ui: &Ui, app: &App, theme: &Theme, state: &mut State, doc: &Document, row: Rect, lanes_grid: Rect) {
    let grid = row.with_min_x(row.left() + HEADS);
    let painter = ui.painter_at(row);
    painter.rect_filled(row, 0.0, theme.m[2]);
    text(&painter, row.left_center() + vec2(12.0, 0.0), Align2::LEFT_CENTER, "WHOLE SONG", CAPS, theme.ink[1]);
    let in_view = lanes_grid.width() / state.beat;
    let beats = ((doc.song_end() as f64 / TICKS_PER_BEAT as f64) as f32).max(state.first + in_view).max(1.0);
    let x = |beat: f32| grid.left() + beat / beats * grid.width();
    let lanes = lanes(app, doc);
    let each = ((grid.height() - 8.0) / lanes.len().max(1) as f32).min(5.0);
    for (n, owner) in lanes.into_iter().enumerate() {
        let y = grid.top() + 4.0 + n as f32 * each;
        let inside = |lane: &&Arc<noot_doc::Lane>| match owner {
            Owner::Group(group, _) => doc.lane_group(lane.module) == Some(group.id),
            _ => lane.module == owner.id(),
        };
        for block in doc.lanes.iter().filter(inside).flat_map(|lane| &lane.blocks) {
            let beat = |tick: Tick| (tick as f64 / TICKS_PER_BEAT as f64) as f32;
            let bar =
                Rect::from_x_y_ranges(x(beat(block.start))..=x(beat(block.end())) - 0.5, y..=y + (each - 1.0).max(1.0));
            painter.rect_filled(bar, 1.0, owner.colour(theme));
        }
    }
    let window = Rect::from_x_y_ranges(x(state.first)..=x(state.first + in_view), grid.y_range().shrink(2.0));
    painter.rect(window, 4.0, theme.sel.gamma_multiply(0.1), Stroke::new(1.5, theme.sel), StrokeKind::Inside);
    let response = ui.interact(grid, Id::unique("song overview"), Sense::click_and_drag());
    if let Some(at) = response.interact_pointer_pos().filter(|_| response.clicked() || response.dragged()) {
        state.first = ((at.x - grid.left()) / grid.width() * beats - in_view / 2.0).max(0.0);
    }
}

/// The panel on the right: the selected block, marker or change, or the song itself.
fn show_panel(
    ui: &mut Ui,
    app: &mut App,
    theme: &Theme,
    editing: &mut Option<(Id, String)>,
    doc: &Document,
    panel: Rect,
) {
    let at = |x: f32, y: f32| panel.min + vec2(x, y);
    let wide = panel.width() - 32.0;
    let heading = |ui: &Ui, y: f32, name: &str| {
        text(ui.painter(), at(16.0, y), Align2::LEFT_CENTER, name, CAPS, theme.ink[2]);
    };
    let line = |ui: &Ui, y: f32, kind: theme::Type, words: &str| {
        // A line may end in the margin of the panel, and no further.
        theme::text_within(ui.painter(), at(16.0, y), Align2::LEFT_CENTER, words, kind, theme.ink[1], wide + 12.0, 1);
    };
    // A column of buttons. Each does one thing.
    let buttons = |ui: &Ui, app: &mut App, mut y: f32, buttons: &[(&str, Action)]| {
        for (label, action) in buttons {
            let rect = Rect::from_min_size(at(16.0, y), vec2(wide, 26.0));
            if theme::button(ui, Id::unique(("song panel", *label)), rect, label, false, theme).clicked() {
                app.run(action.clone());
            }
            y += 32.0;
        }
    };
    let cursor = app.view.song_cursor;

    match app.view.selected {
        Selected::Block(id) => {
            let Some((lane, block)) = doc.block(id) else { return };
            let Some(pattern) = doc.pattern(block.pattern) else { return };
            heading(ui, 22.0, "BLOCK");
            // The block of a long file player places its file in the song. Its pattern holds
            // nothing, so there is nothing to say of a pattern.
            if let Some(player) = doc.module(lane.module).filter(|m| app.plays_files(m.id)) {
                let file = player.samples.first().and_then(Option::as_ref);
                let named = file.map_or("no file", |file| file.name.as_str());
                text(ui.painter(), at(16.0, 44.0), Align2::LEFT_CENTER, named, STRONG.size(14.0), theme.ink[0]);
                line(ui, 64.0, BODY, &format!("{}, from bar {}", player.name, place(doc, block.start)));
                line(ui, 82.0, MONO, &bars(doc, block.length));
                // Where the file is, if it does not start where the block starts.
                match block.offset {
                    1.. => line(ui, 98.0, MONO, &format!("starts {} into the file", bars(doc, block.offset))),
                    0 => {}
                    _ => line(ui, 98.0, MONO, &format!("the file starts {} later", bars(doc, -block.offset))),
                }
                let does = [
                    ("Duplicate", Action::DuplicateBlock),
                    ("Loop this block", Action::SetLoop { region: Some((block.start, block.end())), done: true }),
                    ("Delete block", Action::DeleteSelected),
                ];
                buttons(ui, app, 124.0, &does);
                return;
            }
            // On the lane of a group the block is that of the group, and plays a combined pattern.
            let group = doc.lane_group(lane.module).and_then(|group| doc.group(group));
            let named = if group.is_some() { app.group_block_name(id) } else { doc.pattern_name(pattern) };
            text(ui.painter(), at(16.0, 44.0), Align2::LEFT_CENTER, &named, STRONG.size(14.0), theme.ink[0]);
            let module = group.map_or(app.name_of(lane.module), |group| group.name.clone());
            line(ui, 64.0, BODY, &format!("{module}, from bar {}", place(doc, block.start)));
            let times = block.length as f64 / pattern.length().max(1) as f64;
            let played = if block.restart != 0 {
                // It is not played right through each time: it starts again on the bar.
                format!("started {}", counted(doc.runs(block).len(), "time"))
            } else if times == 1.0 {
                "played once".into()
            } else if times.fract() == 0.0 {
                format!("played {times:.0} times")
            } else {
                format!("played {times:.2} times")
            };
            line(ui, 82.0, MONO, &format!("{}, {played}", bars(doc, block.length)));
            if block.offset > 0 {
                line(ui, 98.0, MONO, &format!("starts {} in", bars(doc, block.offset)));
            }
            let mut y = 124.0;
            if pattern.follow.mode != noot_doc::FollowMode::Off {
                line(ui, 116.0, BODY, &format!("Follows the chords: {}", pattern.follow.mode.name()));
                y += 20.0;
            }
            if app.guessed(block) {
                let words = [
                    "Check by ear: a chord under it is",
                    "outside the key, so the scale for",
                    "its passing notes was guessed.",
                ];
                for (n, words) in words.into_iter().enumerate() {
                    let at = at(16.0, y + 6.0 + n as f32 * 16.0);
                    text(ui.painter(), at, Align2::LEFT_CENTER, words, BODY, theme.accent);
                }
                y += 62.0;
            }

            heading(ui, y, "PLAYS");
            y += 12.0;
            for name in group.map_or(Vec::new(), |group| app.combined(group.id)) {
                let row = Rect::from_min_size(at(12.0, y), vec2(wide + 8.0, 24.0));
                let response = ui.interact(row, Id::unique(("block plays", &name)), Sense::click());
                let chosen = name == pattern.name;
                if chosen {
                    ui.painter().rect_filled(row, 5.0, theme.sel2);
                    ui.painter().rect_filled(row.with_max_x(row.left() + 3.0), 1.0, theme.sel);
                } else if response.hovered() {
                    ui.painter().rect_filled(row, 5.0, theme.m[2]);
                }
                let kind = if chosen { STRONG } else { BODY };
                text(ui.painter(), row.left_center() + vec2(12.0, 0.0), Align2::LEFT_CENTER, &name, kind, theme.ink[0]);
                if response.clicked() && !chosen {
                    app.run(Action::SetGroupBlockPattern { id, name });
                }
                y += 26.0;
            }
            // Each pattern of the module with its variations under it.
            let of_module = |p: &&Arc<Pattern>| group.is_none() && p.module == lane.module && p.base.is_none();
            let originals = doc.patterns.iter().filter(of_module);
            let choices = originals.flat_map(|original| {
                let mut variations: Vec<_> = doc.variations(original.id).collect();
                variations.sort_by_key(|variation| variation.number);
                std::iter::once(original).chain(variations)
            });
            for choice in choices {
                let indent = if choice.base.is_some() { 12.0 } else { 0.0 };
                let row = Rect::from_min_size(at(12.0, y), vec2(wide + 8.0, 24.0));
                let response = ui.interact(row, Id::unique(("block plays", choice.id)), Sense::click());
                let chosen = choice.id == block.pattern;
                if chosen {
                    ui.painter().rect_filled(row, 5.0, theme.sel2);
                    ui.painter().rect_filled(row.with_max_x(row.left() + 3.0), 1.0, theme.sel);
                } else if response.hovered() {
                    ui.painter().rect_filled(row, 5.0, theme.m[2]);
                }
                let kind = if chosen { STRONG } else { BODY };
                text(
                    ui.painter(),
                    row.left_center() + vec2(12.0 + indent, 0.0),
                    Align2::LEFT_CENTER,
                    &doc.pattern_name(choice),
                    kind,
                    theme.ink[0],
                );
                if response.clicked() && !chosen {
                    app.run(Action::SetBlockPattern { id, pattern: choice.id });
                }
                y += 26.0;
            }
            let copies = blocks_playing(doc, block.pattern);
            let linked = match copies {
                1 => "The only block that plays it".to_string(),
                n => format!("{n} linked copies play it"),
            };
            line(ui, y + 16.0, BODY, &linked);
            if doc.variations(pattern.base.unwrap_or(pattern.id)).next().is_some() {
                // The variations it plays in turn, one each time round.
                heading(ui, y + 44.0, "VARIATION ORDER");
                let field = Rect::from_min_size(at(16.0, y + 56.0), vec2(wide, 26.0));
                let order = app.order_text(block);
                if let Some(order) = theme::text_field(ui, Id::unique(("block order", id)), field, &order, editing) {
                    app.run(Action::SetBlockOrder { id, order });
                }
                let how = if order.is_empty() {
                    "Numbers, one each time round: 1 1 1 2"
                } else {
                    "Goes round for as long as the block"
                };
                line(ui, y + 96.0, BODY, how);
                y += 96.0;
            }
            // How the pattern goes against the song: its fit, and whether the block starts it
            // again on the bar. Not for the combined pattern of a group or the moves of a view.
            if group.is_none() && doc.desk(lane.module).is_none() {
                heading(ui, y + 44.0, "AGAINST THE SONG");
                line(ui, y + 70.0, BODY, "Fit, as in 3:4");
                let field = Rect::from_min_size(at(panel.width() - 16.0 - 96.0, y + 57.0), vec2(96.0, 26.0));
                let fit = pattern.fit.map_or(String::new(), |(own, song)| format!("{own}:{song}"));
                if let Some(fit) = theme::text_field(ui, Id::unique(("block fit", id)), field, &fit, editing) {
                    app.run(Action::SetFit { pattern: pattern.id, fit });
                }
                line(ui, y + 104.0, BODY, "Start again on the bar");
                let every = match block.restart {
                    0 => "off".into(),
                    1 => "1 bar".into(),
                    bars => format!("{bars} bars"),
                };
                let corner = at(panel.width() - 16.0 - theme::STEPPER, y + 92.0);
                let step = theme::stepper(ui, Id::unique(("block restart", id)), corner, &every, theme);
                if step != 0 {
                    let bars = (block.restart as i32 + step).clamp(0, 16) as u8;
                    app.run(Action::SetBlockRestart { id, bars });
                }
                let says = match doc.lines_up(block) {
                    Some(bars) => format!("Lines up with the bars every {bars} bars"),
                    None => "Alt and a drag of its end fits the pattern".into(),
                };
                line(ui, y + 132.0, BODY, &says);
                y += 116.0;
            }
            let mut does = vec![
                ("Open pattern", Action::EditPattern(block.pattern)),
                ("New variation", Action::AddVariationOfBlock),
                ("Duplicate", Action::DuplicateBlock),
                ("Loop this block", Action::SetLoop { region: Some((block.start, block.end())), done: true }),
                ("Delete block", Action::DeleteSelected),
            ];
            if copies > 1 {
                does.insert(2, ("Make unique", Action::MakeUnique));
            }
            if group.is_some() {
                // A variation is made of one part, in the pattern editor.
                does.remove(1);
            }
            buttons(ui, app, y + 34.0, &does);
        }
        Selected::Marker(id) => {
            let Some(marker) = doc.markers.iter().find(|m| m.id == id) else { return };
            heading(ui, 22.0, "SECTION");
            let field = Rect::from_min_size(at(16.0, 36.0), vec2(wide, 26.0));
            if let Some(name) = theme::text_field(ui, Id::unique(("marker name", id)), field, &marker.name, editing) {
                app.run(Action::RenameMarker { id, name });
            }
            let Some((from, to)) = app.section(id) else {
                line(ui, 80.0, BODY, &format!("At bar {}. Nothing comes after it.", place(doc, marker.tick)));
                buttons(ui, app, 100.0, &[("Delete marker", Action::DeleteSelected)]);
                return;
            };
            line(ui, 80.0, MONO, &format!("from bar {}, {}", place(doc, from), bars(doc, to - from)));
            line(ui, 100.0, BODY, &format!("The cursor is at bar {}", place(doc, cursor)));
            let does = [
                ("Loop this section", Action::SetLoop { region: Some((from, to)), done: true }),
                ("Copy it to the cursor", Action::CopyTime { from, to, at: cursor }),
                ("Move it to the cursor", Action::MoveTime { from, to, at: cursor }),
                ("Take it out of the song", Action::RemoveTime { from, to }),
                ("Delete the marker only", Action::DeleteSelected),
            ];
            buttons(ui, app, 120.0, &does);
        }
        Selected::Change(id) => {
            let Some(change) = doc.changes.iter().find(|c| c.id == id) else { return };
            heading(ui, 22.0, "CHANGE");
            line(ui, 44.0, BODY, &format!("At bar {}", place(doc, change.tick)));
            let step = |ui: &Ui, y: f32, label: &str, value: String| {
                text(ui.painter(), at(16.0, y + 12.0), Align2::LEFT_CENTER, label, BODY, theme.ink[1]);
                theme::stepper(
                    ui,
                    Id::unique(("change", label)),
                    at(panel.width() - 16.0 - theme::STEPPER, y),
                    &value,
                    theme,
                )
            };
            match change.to {
                ChangeTo::Tempo(tempo) => {
                    let by = step(ui, 64.0, "Tempo", format!("{tempo:.0}"));
                    if by != 0 {
                        let to = ChangeTo::Tempo((tempo + by as f64).round());
                        app.run(Action::SetChange { id, to, done: true });
                    }
                }
                ChangeTo::Signature(beats, unit) => {
                    let more = step(ui, 64.0, "Beats in a bar", beats.to_string());
                    let finer = step(ui, 98.0, "Beat is a 1/", unit.to_string());
                    if (more, finer) != (0, 0) {
                        let beats = (beats as i32 + more).clamp(1, 32) as u32;
                        let unit = if finer > 0 {
                            (unit * 2).min(32)
                        } else if finer < 0 {
                            (unit / 2).max(1)
                        } else {
                            unit
                        };
                        app.run(Action::SetChange { id, to: ChangeTo::Signature(beats, unit), done: true });
                    }
                }
            }
            buttons(ui, app, 140.0, &[("Delete this change", Action::DeleteSelected)]);
        }
        Selected::Chord(id) => {
            let Some(chord) = doc.chords.iter().find(|c| c.id == id) else { return };
            let key = doc.key_at(chord.start);
            heading(ui, 22.0, "CHORD");
            let field = Rect::from_min_size(at(16.0, 36.0), vec2(wide, 26.0));
            let name = chord.chord.name(key);
            if let Some(name) = theme::text_field(ui, Id::unique(("chord name", id)), field, &name, editing) {
                app.run(Action::NameChord { id, name });
            }
            line(ui, 80.0, BODY, &chord.chord.words(key));
            line(ui, 98.0, MONO, &chord.chord.note_names(key).join(" "));
            line(ui, 116.0, MONO, &format!("from bar {}, {}", place(doc, chord.start), bars(doc, chord.length)));
            let mut y = 140.0;
            if let Some(key) = key {
                let inside = key.holds_chord(chord.chord);
                let numeral = key.numeral(chord.chord);
                let (words, ink) = match inside {
                    true => (format!("{numeral} in {}", key.name()), theme.ink[1]),
                    false => (format!("{name} is outside {}", key.name()), theme.accent),
                };
                text(ui.painter(), at(16.0, y), Align2::LEFT_CENTER, &words, STRONG, ink);
                y += 18.0;
                if !inside {
                    let strangers = chord.chord.notes().filter(|(_, note)| !key.holds(*note as Step));
                    let strangers: Vec<String> = strangers.map(|(_, note)| key.note_name(note as Step)).collect();
                    let has = if strangers.len() == 1 { "is not a note" } else { "are not notes" };
                    line(ui, y, BODY, &format!("{} {has} of the key.", strangers.join(" and ")));
                    let fits = noot_music::fit(chord.chord, key);
                    line(ui, y + 18.0, BODY, &format!("It is inside {}.", fits.name()));
                    y += 36.0;
                }
            }
            buttons(ui, app, y + 8.0, &[("Delete chord", Action::DeleteSelected)]);
            for (n, words) in
                ["Type a chord by name: E major,", "C minor 7, Cm7, F add6 or G/B."].into_iter().enumerate()
            {
                text(
                    ui.painter(),
                    at(16.0, y + 56.0 + n as f32 * 16.0),
                    Align2::LEFT_CENTER,
                    words,
                    SMALL,
                    theme.ink[2],
                );
            }
        }
        Selected::KeyChange(id) => {
            let Some(change) = doc.key_changes.iter().find(|c| c.id == id) else { return };
            heading(ui, 22.0, "KEY CHANGE");
            let name = change.key.name();
            text(ui.painter(), at(16.0, 44.0), Align2::LEFT_CENTER, &name, STRONG.size(14.0), theme.ink[0]);
            line(ui, 64.0, BODY, &format!("At bar {}", place(doc, change.tick)));
            if let Some(before) = doc.key_at(change.tick - 1) {
                line(ui, 82.0, BODY, &format!("from {}", before.name()));
            }
            line(ui, 100.0, MONO, &change.key.note_names().join(" "));
            let does = [
                ("Choose another key", Action::ShowKeyPicker(KeyFor::Change(id))),
                ("Delete this change of key", Action::DeleteSelected),
            ];
            buttons(ui, app, 120.0, &does);
        }
        _ => {
            heading(ui, 22.0, "SONG");
            let length = match doc.song_end() {
                0 => "Nothing in it yet".to_string(),
                end => format!("{} long, {:.0} seconds", bars(doc, end), app.seconds_at(end)),
            };
            line(ui, 44.0, BODY, &length);
            let (beats, unit) = doc.time_signature;
            let step = |ui: &Ui, y: f32, label: &str, value: String| {
                text(ui.painter(), at(16.0, y + 12.0), Align2::LEFT_CENTER, label, BODY, theme.ink[1]);
                theme::stepper(
                    ui,
                    Id::unique(("song", label)),
                    at(panel.width() - 16.0 - theme::STEPPER, y),
                    &value,
                    theme,
                )
            };
            let more = step(ui, 64.0, "Beats in a bar", beats.to_string());
            let finer = step(ui, 98.0, "Beat is a 1/", unit.to_string());
            if (more, finer) != (0, 0) {
                let beats = (beats as i32 + more).clamp(1, 32) as u32;
                let unit = if finer > 0 {
                    (unit * 2).min(32)
                } else if finer < 0 {
                    (unit / 2).max(1)
                } else {
                    unit
                };
                app.run(Action::SetSongSignature(beats, unit));
            }

            heading(ui, 150.0, "AT THE CURSOR");
            line(ui, 170.0, MONO, &format!("bar {}", place(doc, cursor)));
            let bar = doc.bar_at(cursor);
            let signature = ChangeTo::Signature(bar.time_signature.0, bar.time_signature.1);
            let does = [
                ("Add a marker", Action::AddMarkerHere),
                (
                    "Add a change of tempo",
                    Action::AddChange { tick: cursor, to: ChangeTo::Tempo(doc.tempo_at(cursor)) },
                ),
                ("Add a change of time signature", Action::AddChange { tick: cursor, to: signature }),
                ("Add a chord", Action::AddChordHere),
                ("Add a change of key", Action::AddKeyChangeHere),
                ("Put an empty bar in", Action::InsertTime { at: bar.start, length: bar.length }),
                ("Take this bar out", Action::RemoveTime { from: bar.start, to: bar.start + bar.length }),
            ];
            buttons(ui, app, 186.0, &does);
            let how = ["Double-click a lane to add a block.", "Drag on the bar numbers to set the loop."];
            for (n, words) in how.into_iter().enumerate() {
                text(ui.painter(), at(16.0, 428.0 + n as f32 * 16.0), Align2::LEFT_CENTER, words, SMALL, theme.ink[2]);
            }
            heading(ui, 478.0, "MIDI FILES");
            let files = [
                ("Import a MIDI file", Action::Browse(Purpose::ImportMidi)),
                ("Export a MIDI file", Action::Browse(Purpose::ExportMidi)),
            ];
            buttons(ui, app, 494.0, &files);
        }
    }
}
