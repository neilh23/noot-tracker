//! The pattern editor's commands: the cursor, typing, and the clipboard.

use crate::{Action, App, Selected, from_knob, show_value, to_knob};
use noot_core::Tick;
use noot_doc::{
    Cell, Condition, ControllerKind, Effect, Id, KNOB_TOP, Line, MORE_EFFECTS, MOST_SWING, Note, PAN_RIGHT,
    ParamColumn, Pattern, Plays, Track,
};
use std::collections::BTreeMap;
use std::ops::RangeInclusive;
use std::sync::Arc;

/// Where typing goes. A cell has these places for the cursor: the note (part 0), the two digits
/// of the volume (1 and 2), the letter of the effect and the two digits of its value (3 to 5),
/// and then two digits each of the pan, the delay, the fine tune, the chance and the condition
/// (6 to 15). The effect columns after the first have the parts from `MORE_PARTS` on, three
/// each, though they stand straight after the first effect column.
///
/// The parameter columns of a pattern come after its tracks and are counted on from them:
/// in a pattern of four tracks, `track` 4 is the first parameter column. A parameter column
/// has two places for the cursor, its two digits, which are parts 1 and 2 as those of the
/// volume are.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cursor {
    pub row: u32,
    pub track: usize,
    pub part: usize,
}

pub const PARTS: usize = MORE_PARTS + 3 * MORE_EFFECTS;
/// The first place for the cursor in the effect columns after the first.
pub const MORE_PARTS: usize = 16;

/// The columns that are only in view when they are switched on or have something in them.
pub const COLUMNS: [&str; 5] = ["pan", "delay", "fine tune", "chance", "condition"];

/// Which of `COLUMNS` a place for the cursor is in.
pub(crate) fn column_of(part: usize) -> Option<usize> {
    (6..MORE_PARTS).contains(&part).then(|| (part - 6) / 2)
}

/// Which effect column a place for the cursor is in, counted from 0, and which of the three
/// characters of the effect: its letter, or one of the two digits of its value.
pub fn effect_place(part: usize) -> Option<(usize, usize)> {
    match part {
        3..=5 => Some((0, part - 3)),
        MORE_PARTS..PARTS => Some(((part - MORE_PARTS) / 3 + 1, (part - MORE_PARTS) % 3)),
        _ => None,
    }
}

/// The first place for the cursor in an effect column.
pub fn effect_part(column: usize) -> usize {
    match column.checked_sub(1) {
        Some(more) => MORE_PARTS + 3 * more,
        None => 3,
    }
}

/// The cells that are selected.
#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub rows: RangeInclusive<u32>,
    pub tracks: RangeInclusive<usize>,
}

/// Cells that were copied: for each track or parameter column, the row (counted from the top
/// of the block) and what was in it.
pub(crate) struct Clip {
    rows: u32,
    lanes: Vec<Lane>,
}

/// What was copied from a track, or from a parameter column.
enum Lane {
    Notes(Vec<(u32, Cell)>),
    Knobs(Vec<(u32, u8)>),
}

pub(crate) const MAX_ROWS: u32 = 1024;
pub(crate) const MAX_TRACKS: usize = 32;
/// What the status line says when a change is tried while the pattern is shown as heard.
pub(crate) const AS_HEARD: &str = "This is the pattern as it is heard, which cannot be changed. Go back to As written";

impl App {
    /// The pattern in the pattern editor.
    pub fn pattern(&self) -> Option<&Arc<Pattern>> {
        self.view.pattern.and_then(|id| self.doc.pattern(id))
    }

    /// The selected cells, when there is a selection.
    pub fn selection(&self) -> Option<Block> {
        // With neither a track nor a column there is nothing to select: the moves of a view
        // whose controllers have all gone are like that.
        self.pattern().filter(|pattern| pattern.tracks.len() + pattern.columns.len() > 0)?;
        let (row, track) = self.view.anchor?;
        let cursor = self.view.cursor;
        Some(Block {
            rows: row.min(cursor.row)..=row.max(cursor.row),
            tracks: track.min(cursor.track)..=track.max(cursor.track),
        })
    }

    /// Which of `COLUMNS` the pattern editor shows: the ones that are switched on, and the
    /// ones the pattern has something in, so that nothing plays out of sight.
    pub fn columns(&self) -> [bool; 5] {
        let Some(pattern) = self.pattern() else { return self.view.columns };
        let used = |has: fn(&Cell) -> bool| pattern.tracks.iter().any(|track| track.cells.values().any(has));
        let used = [
            used(|c| c.pan.is_some()),
            used(|c| c.delay.is_some()),
            used(|c| c.tune.is_some()),
            used(|c| c.chance.is_some()),
            used(|c| c.condition.is_some()),
        ];
        [0, 1, 2, 3, 4].map(|column| self.view.columns[column] || used[column])
    }

    /// How many effect columns each track of the pattern in the editor shows: the ones the
    /// pattern was given, and any that has something in it, so that nothing plays out of sight.
    pub fn effect_columns(&self) -> usize {
        let Some(pattern) = self.pattern() else { return 1 };
        let used = pattern.tracks.iter().flat_map(|track| track.cells.values()).map(Cell::effect_columns).max();
        used.unwrap_or(0).max(1 + pattern.more_effects as usize)
    }

    /// The places for the cursor in a track that are in view, from left to right.
    pub fn parts_in_view(&self) -> Vec<usize> {
        let columns = self.columns();
        let more = MORE_PARTS..effect_part(self.effect_columns());
        (0..6).chain(more).chain((6..MORE_PARTS).filter(|part| column_of(*part).is_some_and(|c| columns[c]))).collect()
    }

    /// The parameter column the cursor is in, counted from the first of them.
    pub fn column_at_cursor(&self) -> Option<usize> {
        let pattern = self.pattern()?;
        let column = self.view.cursor.track.checked_sub(pattern.tracks.len())?;
        // The moves of a view whose controllers have all gone have no column at all.
        (column < pattern.columns.len()).then_some(column)
    }

    /// The pattern in the editor is a modulator's: it has lines to draw in place of cells. The
    /// pattern of a modulator that is played notes has cells.
    pub fn draws_lines(&self) -> bool {
        let module = self.pattern().and_then(|pattern| self.doc.module(pattern.module));
        module.is_some_and(|module| self.is_modulator(module) && !self.takes_notes(module.id))
    }

    /// What a parameter column sets: "Filter cutoff".
    pub fn column_name(&self, column: &ParamColumn) -> String {
        // A column of recorded moves is for a controller.
        match self.doc.controller(column.module) {
            Some((_, controller)) => match (&controller.kind, column.param) {
                (ControllerKind::Viewport { .. }, 0) => format!("{} across", controller.name),
                (ControllerKind::Viewport { .. }, _) => format!("{} down", controller.name),
                _ => controller.name.clone(),
            },
            None => self.setting_name(column.module, column.param),
        }
    }

    /// What a pattern belongs to, by name: the module or the group whose part it is in, or
    /// the view of the controller editor whose moves it has.
    pub fn owner_name(&self, pattern: &Pattern) -> String {
        self.name_of(pattern.module)
    }

    /// What stands over a parameter column: the name of the setting without its module, or
    /// of the controller.
    pub fn column_head(&self, column: &ParamColumn) -> String {
        match self.column_param(column) {
            Some(about) => about.name.as_str().into(),
            None => self.column_name(column),
        }
    }

    /// What the module says about the setting of a parameter column: its name, unit and range.
    pub fn column_param(&self, column: &ParamColumn) -> Option<&'static noot_module_api::Param> {
        self.setting(column.module, column.param)
    }

    /// What a module says about one of its settings.
    pub fn setting(&self, module: Id, param: usize) -> Option<&'static noot_module_api::Param> {
        let module = self.doc.module(module)?;
        self.descriptor(&module.kind)?.params.as_slice().get(param)
    }

    /// What a setting is called where its module is named too: "Filter cutoff".
    pub fn setting_name(&self, module: Id, param: usize) -> String {
        let name = self.doc.module(module).map_or("?", |m| m.name.as_str());
        format!("{name} {}", self.setting(module, param).map_or("?", |p| p.name.as_str()))
    }

    /// With no pattern in the editor, shows one: the selected module's, or the first there is.
    pub(crate) fn find_a_pattern(&mut self) {
        let of_selected = match self.view.selected {
            Selected::Module(id) | Selected::Group(id) => {
                self.doc.part_of(id).and_then(|part| self.doc.looped(part).or(self.doc.first_pattern(part)))
            }
            _ => None,
        };
        let shown = self.view.pattern.filter(|_| of_selected.is_none());
        self.view.pattern = of_selected.or(shown).or(self.doc.patterns.first().map(|p| p.id));
    }

    pub(crate) fn pattern_action(&mut self, action: Action) {
        use Action::*;
        // The pattern of a modulator has lines to draw, and no cells that can be seen or typed in.
        let for_cells = matches!(
            action,
            EnterNote(_) | NoteOff | NoteCut | Type(_) | Clear | Cut | Paste | PasteMix | Transpose(_) | Interpolate
        ) || matches!(action, Stretch | Squash | Humanise | AddParamColumn { .. });
        if for_cells && self.draws_lines() {
            self.status = "The pattern of a modulator has lines to draw, and no cells".into();
            return;
        }
        if for_cells && self.view.as_heard && !matches!(action, AddParamColumn { .. }) {
            self.status = AS_HEARD.into();
            return;
        }
        match action {
            AddPattern(module) => {
                // For a module that plays the part of another, it is a pattern of that part. A
                // module that plays none has one of its own from now on.
                let of = self.doc.part_of(module);
                let part = of.unwrap_or(module);
                let count = self.doc.patterns.iter().filter(|p| p.module == part).count();
                let (name, label) =
                    (format!("Pattern {}", count + 1), format!("New pattern for {}", self.name_of(part)));
                let mut id = None;
                let added = self.edit(&label, |e| {
                    if of.is_none() {
                        e.set_plays(module, Plays::Own)?;
                    }
                    let pattern = e.add_pattern(part, &name, 64, 4, 4)?;
                    id = Some(pattern);
                    e.set_looped(part, Some(pattern))
                });
                // An edit that is refused (the stage lock, a frozen module) leaves the editor as it is.
                if added {
                    self.show_pattern(id);
                }
            }
            OpenPattern(module) => {
                let Some(part) = self.doc.part_of(module) else {
                    self.status =
                        format!("{} plays no pattern: it plays what its note links bring", self.name_of(module));
                    return;
                };
                match self.doc.looped(part).or(self.doc.first_pattern(part)) {
                    Some(pattern) => self.show_pattern(Some(pattern)),
                    None => self.run(AddPattern(part)),
                }
                let of_group = self.doc.group(part).is_some();
                self.run(Select(if of_group { Selected::Group(part) } else { Selected::Module(part) }));
                self.run(ShowTab(crate::Tab::Pattern));
            }
            DeleteRow => self.run(if self.selection().is_some() { Clear } else { RemoveRow }),
            SetEffect(letter) => {
                if let Some((column, _)) = effect_place(self.view.cursor.part).filter(|_| self.on_an_effect()) {
                    self.view.cursor.part = effect_part(column);
                    self.type_into_cell(letter);
                }
                self.view.effects = false;
            }
            TurnCell { cursor, value, done } => {
                let Some(pattern) = self.pattern().cloned() else { return };
                let cell = pattern.tracks.get(cursor.track).and_then(|track| track.cells.get(&cursor.row));
                let Some(mut cell) = cell.copied() else { return };
                match effect_place(cursor.part) {
                    Some((column, _)) => match cell.effect_at(column) {
                        Some(effect) => *cell.effect_in(column) = Some(Effect { value, ..effect }),
                        None => return,
                    },
                    None => cell.volume = Some(value.min(0x7f)),
                }
                let written = vec![(cursor.row, cell)];
                self.drag("Drag a number".into(), done, |e| e.set_cells(pattern.id, cursor.track, written));
            }
            SetEffectColumns(columns) => {
                let Some(pattern) = self.pattern().filter(|_| !self.draws_lines()).cloned() else { return };
                let (had, columns) = (self.effect_columns(), columns.clamp(1, 1 + MORE_EFFECTS));
                if columns == had {
                    self.status = match columns {
                        1 => "A track always has one effect column".into(),
                        _ => format!("A track has {} effect columns at the most", 1 + MORE_EFFECTS),
                    };
                    return;
                }
                let label = if columns > had { "Add an effect column" } else { "Remove an effect column" };
                self.edit(label, |e| e.set_more_effects(pattern.id, columns as u8 - 1));
                // The cursor does not stay in a column that has gone.
                let now = self.effect_columns();
                if effect_place(self.view.cursor.part).is_some_and(|(column, _)| column >= now) {
                    self.view.cursor.part = effect_part(now - 1);
                }
            }
            ShowEffects(show) => self.view.effects = show && self.on_an_effect(),
            EditPattern(id) => {
                self.run(SelectPattern(id));
                // The pattern editor opens on a pattern of the module or the group that is
                // selected: with another one selected, the owner of this pattern is.
                let owner = self.doc.pattern(id).map(|pattern| pattern.module);
                if let (Some(owner), Selected::Module(_) | Selected::Group(_)) = (owner, self.view.selected) {
                    let selected = match (self.doc.module(owner), self.doc.group(owner)) {
                        (Some(_), _) => Selected::Module(owner),
                        (_, Some(_)) => Selected::Group(owner),
                        _ => Selected::Nothing,
                    };
                    self.run(Select(selected));
                }
                self.run(ShowTab(crate::Tab::Pattern));
            }
            SelectPattern(id) => {
                let Some(pattern) = self.doc.pattern(id).cloned() else { return };
                // A pattern of recorded moves is played by the song alone, and by no module.
                if self.doc.desk(pattern.module).is_none() {
                    let label = format!("{} plays {}", self.owner_name(&pattern), self.pattern_name(&pattern));
                    self.edit(&label, |e| e.set_looped(pattern.module, Some(id)));
                }
                self.show_pattern(Some(id));
            }
            RenamePattern(name) => {
                // The parts of a combined pattern share its name, and are renamed together.
                let parts = self.side_by_side();
                match parts.is_empty() {
                    true => self.shape(&format!("Rename pattern to {name}"), |p| p.name = name),
                    false => drop(self.edit(&format!("Rename pattern to {name}"), |e| {
                        parts.iter().try_for_each(|part| e.change_pattern(*part, |p| p.name = name.clone()))
                    })),
                }
            }
            SetRows(rows) => self.shape("Change pattern length", |p| p.rows = rows.clamp(1, MAX_ROWS)),
            SetRowsPerBeat(rows) => self.set_rows_per_beat(rows.clamp(1, 64), false),
            SetSwing(swing) => self.shape("Change swing", |p| p.swing = swing.map(|s| s.min(MOST_SWING))),
            SetSongSwing(swing) => drop(self.edit("Change swing of the song", |e| e.set_swing(swing))),
            ShowColumn { column, show } => {
                self.view.columns[column] = show;
                if self.columns()[column] && !show {
                    self.status = format!("The {} column has something in it, so it stays in view", COLUMNS[column]);
                }
            }
            SetRowsPerBeatAnyway(rows) => {
                self.dialog = None;
                self.set_rows_per_beat(rows, true);
            }
            SetTimeSignature(beats, unit) if [1, 2, 4, 8, 16].contains(&unit) => {
                self.shape("Change time signature", |p| p.time_signature = (beats.clamp(1, 32), unit))
            }
            SetTracks(tracks) => {
                let Some(had) = self.pattern().map(|p| p.tracks.len()) else { return };
                let tracks = tracks.clamp(1, MAX_TRACKS);
                self.shape("Change the number of tracks", |p| {
                    p.tracks.resize_with(tracks, || Arc::new(Track::default()))
                });
                // A cursor in a parameter column stays in that column.
                let cursor = &mut self.view.cursor;
                if cursor.track >= had {
                    cursor.track = cursor.track + tracks - had;
                }
                self.view.anchor = None;
            }
            AddTrack => {
                let Some(had) = self.pattern().map(|p| p.tracks.len()).filter(|_| !self.draws_lines()) else { return };
                if had == MAX_TRACKS {
                    self.status = format!("A pattern has {MAX_TRACKS} tracks at the most");
                    return;
                }
                self.run(SetTracks(had + 1));
                // It is not there if the project is locked.
                if self.pattern().is_some_and(|p| p.tracks.len() > had) {
                    self.view.cursor = Cursor { row: self.view.cursor.row, track: had, part: 0 };
                }
            }
            AddParamColumn { module, param } => self.add_column(module, param),
            AddLine(param) => self.add_line(param),
            RemoveLine(param) => {
                let Some(pattern) = self.pattern().filter(|p| p.lines.iter().any(|l| l.param == param)) else { return };
                let label = format!("Remove the line for {}", self.setting_name(pattern.module, param));
                self.shape(&label, |p| p.lines.retain(|line| line.param != param));
            }
            SetLinePoint { param, point, tick, knob, done } => self.set_line_point(param, point, tick, knob, done),
            RemoveLinePoint { param, point } => {
                let line = |p: &Pattern| p.lines.iter().position(|l| l.param == param && point < l.points.len());
                let Some((pattern, line)) = self.pattern().and_then(|p| Some((p.clone(), line(p)?))) else { return };
                if pattern.lines[line].points.len() == 1 {
                    self.status = "A line keeps its last corner: the x beside its name takes the line out".into();
                    return;
                }
                let label = format!("Remove a corner of the line for {}", self.setting_name(pattern.module, param));
                self.shape(&label, |p| {
                    p.lines[line].points.remove(point);
                });
            }
            RemoveParamColumn(column) => {
                let Some(pattern) = self.pattern().filter(|p| column < p.columns.len()).cloned() else { return };
                let label = format!("Remove the column for {}", self.column_name(&pattern.columns[column]));
                self.shape(&label, |p| drop(p.columns.remove(column)));
                self.view.anchor = None;
            }

            MoveCursor { rows, parts, tracks, select } => {
                let Some(pattern) = self.pattern() else { return };
                let (last_row, note_tracks) = (pattern.rows - 1, pattern.tracks.len());
                // The moves of a view whose controllers have all gone leave nowhere to be.
                let Some(last_lane) = (note_tracks + pattern.columns.len()).checked_sub(1) else { return };
                let cursor = self.view.cursor;
                self.view.anchor = if select { self.view.anchor.or(Some((cursor.row, cursor.track))) } else { None };
                let row = (cursor.row as i64 + rows as i64).clamp(0, last_row as i64) as u32;
                // Left and right walk through every part in view of every track in turn, and
                // then through the two digits of every parameter column.
                let in_view = self.parts_in_view();
                let of_tracks = (0..note_tracks).flat_map(|track| in_view.iter().map(move |part| (track, *part)));
                let places: Vec<(usize, usize)> =
                    of_tracks.chain((note_tracks..=last_lane).flat_map(|column| [(column, 1), (column, 2)])).collect();
                let place = places.iter().position(|place| *place == (cursor.track, cursor.part)).unwrap_or(0);
                let (track, part) = match tracks {
                    0 => places[(place as i64 + parts as i64).clamp(0, places.len() as i64 - 1) as usize],
                    _ => {
                        // Past the last track of a part of a combined pattern is the part beside it.
                        let to = cursor.track as i64 + tracks as i64;
                        if !(0..=last_lane as i64).contains(&to) && self.go_to_part(to.signum()) {
                            return;
                        }
                        let track = to.clamp(0, last_lane as i64) as usize;
                        (track, (track >= note_tracks) as usize)
                    }
                };
                self.view.cursor = Cursor { row, track, part };
            }
            SetCursor { cursor, select } => {
                let from = self.view.cursor;
                self.view.anchor = if select { self.view.anchor.or(Some((from.row, from.track))) } else { None };
                self.view.cursor = Cursor { part: cursor.part.min(PARTS - 1), ..cursor };
            }
            SelectAll => {
                let Some(pattern) = self.pattern() else { return };
                let (rows, lanes) = (pattern.rows, pattern.tracks.len() + pattern.columns.len());
                let Some(last_lane) = lanes.checked_sub(1) else { return };
                self.view.anchor = Some((0, 0));
                self.view.cursor = Cursor { row: rows - 1, track: last_lane, part: 0 };
            }

            EnterNote(key) => {
                let step = 12 * (self.view.octave + 1) + key as i32;
                let locked = self.helper().key.filter(|key| self.view.scale_lock && !key.holds(step));
                if let Some(key) = locked {
                    self.status = format!("Scale lock: {} is not in {}", key.note_name(step), key.name());
                    return;
                }
                if step > 127 {
                    self.status = "That key is above the highest note there is. Go down an octave".into();
                    return;
                }
                self.write("Enter note", true, |cell| cell.note = Note::On(step));
            }
            NoteOff => self.write("Enter note off", true, |cell| cell.note = Note::Off),
            NoteCut => self.write("Enter note cut", true, |cell| cell.note = Note::Cut),
            Type(typed) => self.type_into_cell(typed.to_ascii_uppercase()),
            Clear => match self.selection() {
                Some(block) => self.clear(&block, "Clear cells"),
                None if self.column_at_cursor().is_some() => {
                    let (Some(block), Some(rows)) = (self.block(), self.pattern().map(|p| p.rows)) else { return };
                    self.clear(&block, "Clear");
                    self.view.cursor.row = (self.view.cursor.row + self.view.edit_step).min(rows - 1);
                }
                None => {
                    let part = self.view.cursor.part;
                    let effect = effect_place(part).map(|(column, _)| column);
                    self.write("Clear", true, |cell| match part {
                        _ if effect.is_some() => *cell.effect_in(effect.unwrap_or(0)) = None,
                        0 => (cell.note, cell.volume, cell.pin) = (Note::None, None, false),
                        1 | 2 => cell.volume = None,
                        6 | 7 => cell.pan = None,
                        8 | 9 => cell.delay = None,
                        10 | 11 => cell.tune = None,
                        12 | 13 => cell.chance = None,
                        _ => cell.condition = None,
                    });
                }
            },
            Copy => self.copy(),
            Cut => {
                self.copy();
                if let Some(block) = self.block() {
                    self.clear(&block, "Cut cells");
                }
            }
            Paste => self.paste(false),
            PasteMix => self.paste(true),
            Transpose(by) => self.transpose(by),
            Interpolate => self.interpolate(),
            Stretch => self.change_speed(true),
            Squash => self.change_speed(false),
            Humanise => self.humanise(),
            _ => {}
        }
    }

    pub(crate) fn show_pattern(&mut self, id: Option<Id>) {
        if id != self.view.pattern {
            (self.view.pattern, self.view.cursor, self.view.anchor) = (id, Cursor::default(), None);
        }
    }

    /// Changes the pattern in the editor other than its cells.
    pub(crate) fn shape(&mut self, label: &str, change: impl FnOnce(&mut Pattern)) {
        if let Some(id) = self.view.pattern {
            self.edit(label, |e| e.change_pattern(id, change));
        }
    }

    fn set_rows_per_beat(&mut self, rows_per_beat: u32, anyway: bool) {
        // The rows to the beat of a variation are those of its original.
        let Some(pattern) = self.original().or(self.pattern()).cloned() else { return };
        let (changed, moved, lost) = pattern.with_rows_per_beat(rows_per_beat);
        if changed.rows > MAX_ROWS {
            self.status = format!(
                "At {rows_per_beat} rows to the beat this pattern is {} rows long, and {MAX_ROWS} is the most",
                changed.rows
            );
            return;
        }
        if moved + lost > 0 && !anyway {
            let text = format!(
                "Cells that are not on a row at {rows_per_beat} rows to the beat: {}. \
                 Moved to the nearest row: {moved}. Lost, because that row is taken: {lost}.",
                moved + lost
            );
            let title = format!("Change {} to {rows_per_beat} rows to the beat?", pattern.name);
            let choices = vec![
                ("Change".into(), Action::SetRowsPerBeatAnyway(rows_per_beat)),
                ("Cancel".into(), Action::CloseDialog),
            ];
            self.dialog = Some(crate::Dialog { title, text, choices });
            return;
        }
        let row = self.view.cursor.row as u64 * rows_per_beat as u64 / pattern.rows_per_beat.max(1) as u64;
        if self.edit("Change rows per beat", |e| e.change_pattern(pattern.id, |p| *p = changed)) {
            (self.view.cursor.row, self.view.anchor) = (row as u32, None);
        }
    }

    /// A parameter column for a setting of a module, after the ones the pattern has, with the
    /// cursor in it. A setting has one column at the most.
    fn add_column(&mut self, module: Id, param: usize) {
        let Some(pattern) = self.pattern().cloned() else { return };
        let column = ParamColumn { module, param, cells: BTreeMap::new() };
        if self.column_param(&column).is_none() {
            return;
        }
        let name = self.column_name(&column);
        let had = pattern.columns.iter().position(|c| (c.module, c.param) == (module, param));
        match had {
            Some(_) => self.status = format!("{name} has a column already"),
            None => self.shape(&format!("Add a column for {name}"), |p| p.columns.push(column)),
        }
        let track = pattern.tracks.len() + had.unwrap_or(pattern.columns.len());
        (self.view.cursor, self.view.anchor) = (Cursor { track, part: 1, ..self.view.cursor }, None);
    }

    /// A line for a setting of the module that plays the pattern in the editor. It starts
    /// level, at where the knob of the setting is.
    fn add_line(&mut self, param: usize) {
        let Some(pattern) = self.pattern().cloned() else { return };
        let (Some(module), Some(about)) = (self.doc.module(pattern.module), self.setting(pattern.module, param)) else {
            return;
        };
        let name = self.setting_name(pattern.module, param);
        if pattern.lines.iter().any(|line| line.param == param) {
            self.status = format!("{name} has a line already");
            return;
        }
        let knob = to_knob(about, module.params.get(param).copied().unwrap_or(about.default));
        self.shape(&format!("Add a line for {name}"), |p| p.lines.push(Line { param, points: vec![(0, knob)] }));
    }

    /// Moves a corner of a line, or adds one. A corner stays between its neighbours and
    /// inside the pattern, and two corners are never at the same time.
    fn set_line_point(&mut self, param: usize, point: Option<usize>, tick: Tick, knob: f32, done: bool) {
        let Some(pattern) = self.pattern().cloned() else { return };
        let Some(line) = pattern.lines.iter().position(|line| line.param == param) else { return };
        let points = &pattern.lines[line].points;
        let (least, most) = match point {
            Some(i) if i >= points.len() => return,
            Some(i) => (
                i.checked_sub(1).map_or(0, |before| points[before].0 + 1),
                points.get(i + 1).map_or(pattern.length(), |after| after.0 - 1),
            ),
            None => (0, pattern.length()),
        };
        let (tick, knob) = (tick.min(most).max(least), knob.clamp(0.0, 1.0));
        if point.is_none() && points.iter().any(|corner| corner.0 == tick) {
            return;
        }
        let name = self.setting_name(pattern.module, param);
        self.drag(format!("Draw the line for {name}"), done, |e| {
            e.change_pattern(pattern.id, |p| {
                let points = &mut p.lines[line].points;
                match point {
                    Some(i) => points[i] = (tick, knob),
                    None => points.insert(points.partition_point(|corner| corner.0 < tick), (tick, knob)),
                }
            })
        });
        if let Some(about) = self.setting(pattern.module, param) {
            let row = tick as f64 / crate::row_ticks(&pattern) as f64;
            let value = show_value(about, from_knob(about, knob));
            self.status = format!("{name} is {value} at row {}", (row * 100.0).round() / 100.0);
        }
    }

    /// A digit of a cell of a parameter column. The two digits say where the knob goes: 00 is
    /// the bottom of its travel and FF the top.
    fn type_into_column(&mut self, column: usize, typed: char) {
        let Some(pattern) = self.pattern().cloned() else { return };
        let Some(digit) = typed.to_digit(16).map(|d| d as u8) else {
            self.status = "A parameter column takes two digits: 00 is the bottom of the knob and FF the top".into();
            return;
        };
        let Cursor { row, part, .. } = self.view.cursor;
        let (about, name) = (self.column_param(&pattern.columns[column]), self.column_name(&pattern.columns[column]));
        let old = pattern.columns[column].cells.get(&row).copied().unwrap_or(0);
        // The first digit is the sixteens, the second the ones.
        let knob = if part == 1 { digit << 4 | old & 0x0f } else { old & 0xf0 | digit };
        let write = |p: &mut Pattern| {
            p.columns[column].cells.insert(row, knob);
        };
        if !self.edit(&format!("Enter {name}"), |e| e.change_pattern(pattern.id, write)) {
            return;
        }
        // In the unit of the setting, which the two digits do not show.
        if let Some(about) = about {
            let value = show_value(about, from_knob(about, knob as f32 / KNOB_TOP as f32));
            self.status = format!("{name} goes to {value} on row {row}");
        }
        self.view.anchor = None;
        self.view.cursor.part = if part == 1 { 2 } else { 1 };
        if part == 2 {
            self.view.cursor.row = (row + self.view.edit_step).min(pattern.rows - 1);
        }
    }

    /// Changes the cell under the cursor, and then moves down by the edit step.
    pub(crate) fn write(&mut self, label: &str, step_down: bool, change: impl FnOnce(&mut Cell)) {
        let Some(pattern) = self.pattern().cloned() else { return };
        let Cursor { row, track, .. } = self.view.cursor;
        // A parameter column has no cells of this kind.
        let Some(cells) = pattern.tracks.get(track).map(|track| &track.cells) else { return };
        let mut cell = cells.get(&row).copied().unwrap_or_default();
        change(&mut cell);
        if self.edit(label, |e| e.set_cells(pattern.id, track, vec![(row, cell)])) && step_down {
            self.view.cursor.row = (row + self.view.edit_step).min(pattern.rows - 1);
        }
        self.view.anchor = None;
    }

    /// A digit of the volume, the letter of an effect, or a digit of its value.
    fn type_into_cell(&mut self, typed: char) {
        if let Some(column) = self.column_at_cursor() {
            return self.type_into_column(column, typed);
        }
        let part = self.view.cursor.part;
        let digit = typed.to_digit(16).map(|d| d as u8);
        // The first digit is the sixteens, the second the ones.
        let with_digit = |old: u8, d: u8, first: bool| if first { d << 4 | old & 0x0f } else { old & 0xf0 | d };
        if let Some((column, place)) = effect_place(part) {
            return self.type_effect(column, place, typed);
        }
        let last = matches!(part, 2 | 7 | 9 | 11 | 13 | 15);
        let typed_in = match (part, digit) {
            (1 | 2, Some(d)) if with_digit(0, d, part == 1) <= 0x7f => {
                self.write("Enter volume", last, |cell| {
                    cell.volume = Some(with_digit(cell.volume.unwrap_or(0), d, part == 1).min(0x7f))
                });
                true
            }
            (1 | 2, _) => {
                self.status = "The volume goes from 00 to 7F".into();
                false
            }
            (6 | 7, Some(d)) if with_digit(0, d, part == 6) <= PAN_RIGHT => {
                self.write("Enter pan", last, |cell| {
                    cell.pan = Some(with_digit(cell.pan.unwrap_or(0), d, part == 6).min(PAN_RIGHT))
                });
                true
            }
            (6 | 7, _) => {
                self.status = "The pan goes from 00 on the left to 80 on the right, and 40 is the middle".into();
                false
            }
            (8 | 9, Some(d)) => {
                self.write("Enter delay", last, |cell| {
                    cell.delay = Some(with_digit(cell.delay.unwrap_or(0), d, part == 8))
                });
                true
            }
            (10 | 11, _) => self.type_fine_tune(typed, last),
            // Two digits, in tens: 75 plays three times out of four.
            (12 | 13, Some(d)) if d <= 9 => {
                self.write("Enter chance", last, |cell| {
                    let old = cell.chance.unwrap_or(0);
                    cell.chance = Some(if part == 12 { d * 10 + old % 10 } else { old / 10 * 10 + d });
                });
                true
            }
            (12 | 13, _) => {
                self.status = "The chance goes from 00, never, to 99 times in a hundred".into();
                false
            }
            (14 | 15, _) => self.type_condition(typed),
            _ => false,
        };
        if typed_in {
            // On to the next place of the same column, or back to its first.
            self.view.cursor.part = match part {
                1 => 2,
                2 => 1,
                7 => 6,
                9 => 8,
                11 => 10,
                13 => 12,
                15 => 14,
                other => other + 1,
            };
        }
    }

    /// The letter of an effect in one of the effect columns, or a digit of its value. `place`
    /// is which of the three characters of the effect the cursor is on.
    fn type_effect(&mut self, column: usize, place: usize, typed: char) {
        let Some(pattern) = self.pattern() else { return };
        let cursor = self.view.cursor;
        let Some(track) = pattern.tracks.get(cursor.track) else { return };
        let had = track.cells.get(&cursor.row).and_then(|cell| cell.effect_at(column));
        let module = pattern.module;
        match (place, typed.to_digit(16).map(|d| d as u8)) {
            // A letter that means nothing to the module is not taken.
            (0, _) if typed.is_ascii_uppercase() && !self.effects().iter().any(|(letter, ..)| *letter == typed) => {
                self.status = format!(
                    "{} has no effect {typed}: the list of effects shows the ones it has",
                    self.name_of(module)
                );
                return;
            }
            (0, _) if typed.is_ascii_uppercase() => self.write("Enter effect", false, |cell| {
                *cell.effect_in(column) = Some(Effect { command: typed, value: had.map_or(0, |e| e.value) })
            }),
            (0, _) => return,
            (_, Some(d)) => {
                let Some(effect) = had else {
                    self.status = "Type the letter of an effect first".into();
                    return;
                };
                // The first digit is the sixteens, the second the ones.
                let value = if place == 1 { d << 4 | effect.value & 0x0f } else { effect.value & 0xf0 | d };
                self.write("Enter effect", place == 2, |cell| {
                    *cell.effect_in(column) = Some(Effect { value, ..effect })
                });
            }
            _ => return,
        }
        // On to the next place of the column, or back to its first.
        self.view.cursor.part = effect_part(column) + (place + 1) % 3;
    }

    /// A condition is F, for a cell that plays while fill is held, or two numbers: which
    /// time round, of how many. The first number alone is 1 for the first time round only,
    /// or the last of that many: 2 is every second time.
    fn type_condition(&mut self, typed: char) -> bool {
        let first = self.view.cursor.part == 14;
        let old = self.pattern().and_then(|pattern| {
            let cursor = self.view.cursor;
            pattern.tracks.get(cursor.track)?.cells.get(&cursor.row)?.condition
        });
        let (turn, of) = match old {
            Some(Condition::Every { turn, of }) => (turn, Some(of)),
            _ => (1, None),
        };
        let digit = typed.to_digit(10).filter(|d| *d > 0).map(|d| d as u8);
        let condition = match (typed, digit, first) {
            ('F', ..) => Condition::Fill,
            (_, Some(d), true) => match of.filter(|of| d <= *of) {
                Some(of) => Condition::Every { turn: d, of },
                None if d == 1 => Condition::First,
                None => Condition::Every { turn: d, of: d },
            },
            (_, Some(d), false) if d >= turn.max(2) => Condition::Every { turn, of: d },
            (_, Some(_), false) => {
                self.status = "The second number is how many times round are counted: 2 at the least, \
                               and not less than the first"
                    .into();
                return false;
            }
            _ => {
                self.status =
                    "A condition is F for a fill, or two numbers: 3 and 4 is the 3rd of every 4 times round".into();
                return false;
            }
        };
        // A fill is all there is to type: on to the next row. A number goes on to the next.
        let done = condition == Condition::Fill || !first;
        self.write("Enter condition", done, |cell| cell.condition = Some(condition));
        self.status = match condition {
            Condition::First => "Plays the first time round only".into(),
            Condition::Every { turn, of } => format!("Plays time {turn} of every {of} times round"),
            Condition::Fill => "Plays while fill is held".into(),
        };
        if condition == Condition::Fill {
            self.view.cursor.part = 14;
            return false;
        }
        true
    }

    /// The fine tune is in cents: two digits, and a minus sign to put the note below its pitch.
    /// The minus sign can come first: it starts the cell at one cent below, and the digits
    /// that follow take the place of the one.
    fn type_fine_tune(&mut self, typed: char, last: bool) -> bool {
        let part = self.view.cursor.part;
        match (typed, typed.to_digit(10).map(|d| d as i8)) {
            ('-', _) => {
                self.write("Enter fine tune", false, |cell| cell.tune = Some(-cell.tune.unwrap_or(1)));
                false
            }
            (_, Some(d)) => {
                self.write("Enter fine tune", last, |cell| {
                    let old = cell.tune.unwrap_or(0);
                    let size = if part == 10 { d * 10 + old.abs() % 10 } else { old.abs() / 10 * 10 + d };
                    cell.tune = Some(if old < 0 { -size } else { size });
                });
                true
            }
            _ => {
                self.status = "The fine tune is in cents, up to 99: type - for below the note, and the digits".into();
                false
            }
        }
    }

    /// The selection, or the cell under the cursor when nothing is selected.
    fn block(&self) -> Option<Block> {
        let pattern = self.pattern()?;
        let cursor = self.view.cursor;
        if cursor.track >= pattern.tracks.len() + pattern.columns.len() {
            return None;
        }
        Some(self.selection().unwrap_or(Block { rows: cursor.row..=cursor.row, tracks: cursor.track..=cursor.track }))
    }

    fn copy(&mut self) {
        let (Some(block), Some(pattern)) = (self.block(), self.pattern()) else { return };
        let (top, note_tracks) = (*block.rows.start(), pattern.tracks.len());
        let lane = |track: usize| match pattern.tracks.get(track) {
            Some(track) => Lane::Notes(track.cells.range(block.rows.clone()).map(|(row, c)| (row - top, *c)).collect()),
            None => {
                let cells = &pattern.columns[track - note_tracks].cells;
                Lane::Knobs(cells.range(block.rows.clone()).map(|(row, knob)| (row - top, *knob)).collect())
            }
        };
        let lanes = block.tracks.clone().map(lane).collect();
        let rows = block.rows.end() - top + 1;
        self.status = format!("Copied {rows} rows of {} tracks", block.tracks.clone().count());
        self.clip = Some(Clip { rows, lanes });
    }

    fn clear(&mut self, block: &Block, label: &str) {
        let Some(pattern) = self.pattern().cloned() else { return };
        let (id, note_tracks) = (pattern.id, pattern.tracks.len());
        let empty: Vec<(u32, Cell)> = block.rows.clone().map(|row| (row, Cell::default())).collect();
        let lanes = block.tracks.clone();
        self.edit(label, |e| {
            lanes.clone().filter(|t| *t < note_tracks).try_for_each(|track| e.set_cells(id, track, empty.clone()))?;
            e.change_pattern(id, |p| {
                for column in lanes.filter(|t| *t >= note_tracks) {
                    p.columns[column - note_tracks].cells.retain(|row, _| !block.rows.contains(row));
                }
            })
        });
    }

    /// Writes the copied cells with their top left corner at the cursor. What does not fit
    /// in the pattern is left out. With `mix`, only into cells that are empty.
    fn paste(&mut self, mix: bool) {
        let (Some(clip), Some(pattern)) = (&self.clip, self.pattern().cloned()) else {
            self.status = "There is nothing to paste: nothing was copied".into();
            return;
        };
        let cursor = self.view.cursor;
        let rows = cursor.row..(cursor.row + clip.rows).min(pattern.rows);
        let note_tracks = pattern.tracks.len();
        let mut notes: Vec<(usize, Vec<(u32, Cell)>)> = Vec::new();
        // What goes into the cells of parameter columns, as (column, row, value): no value
        // takes the cell away.
        let mut knobs: Vec<(usize, u32, Option<u8>)> = Vec::new();
        let mut left_out = 0;
        for (track, copied) in (cursor.track..note_tracks + pattern.columns.len()).zip(&clip.lanes) {
            match copied {
                Lane::Notes(copied) if track < note_tracks => {
                    let cell = |row: u32| {
                        copied.iter().find(|(at, _)| at + cursor.row == row).map_or(Cell::default(), |c| c.1)
                    };
                    let free = |row: &u32| !pattern.tracks[track].cells.contains_key(row);
                    let rows = rows.clone().filter(|row| !mix || (free(row) && !cell(*row).is_empty()));
                    notes.push((track, rows.map(|row| (row, cell(row))).collect()));
                }
                Lane::Knobs(copied) if track >= note_tracks => {
                    let knob = |row: u32| copied.iter().find(|(at, _)| at + cursor.row == row).map(|c| c.1);
                    let free = |row: &u32| !pattern.columns[track - note_tracks].cells.contains_key(row);
                    let rows = rows.clone().filter(|row| !mix || (free(row) && knob(*row).is_some()));
                    knobs.extend(rows.map(|row| (track - note_tracks, row, knob(row))));
                }
                // Notes do not go into a parameter column, nor the other way round.
                _ => left_out += 1,
            }
        }
        let pasted = self.edit(if mix { "Paste mix" } else { "Paste cells" }, |e| {
            notes.into_iter().try_for_each(|(track, cells)| e.set_cells(pattern.id, track, cells))?;
            e.change_pattern(pattern.id, |p| {
                for (column, row, knob) in knobs {
                    match knob {
                        Some(knob) => drop(p.columns[column].cells.insert(row, knob)),
                        None => drop(p.columns[column].cells.remove(&row)),
                    }
                }
            })
        });
        if pasted && left_out > 0 {
            self.status = format!(
                "{left_out} of what was copied was left out: notes go into tracks, values into parameter columns"
            );
        }
    }

    /// Rewrites cells of the pattern in the editor as one step: for each track, its rows and
    /// what goes in them.
    fn rewrite(&mut self, label: &str, writes: Vec<(usize, Vec<(u32, Cell)>)>) -> bool {
        let Some(id) = self.view.pattern else { return false };
        self.edit(label, |e| writes.into_iter().try_for_each(|(track, cells)| e.set_cells(id, track, cells)))
    }

    /// The tracks of the selection, or of the cursor: the parameter columns are left out.
    fn note_block(&self) -> Option<Block> {
        let (block, last) = (self.block()?, self.pattern()?.tracks.len().checked_sub(1)?);
        (*block.tracks.start() <= last)
            .then(|| Block { tracks: *block.tracks.start()..=(*block.tracks.end()).min(last), ..block })
    }

    fn transpose(&mut self, by: i32) {
        let (Some(block), Some(pattern)) = (self.note_block(), self.pattern().cloned()) else { return };
        let moved = |(row, cell): (&u32, &Cell)| match cell.note {
            Note::On(step) => Some((*row, Cell { note: Note::On(step + by), ..*cell })),
            _ => None,
        };
        let writes: Vec<(usize, Vec<(u32, Cell)>)> = block
            .tracks
            .clone()
            .map(|track| (track, pattern.tracks[track].cells.range(block.rows.clone()).filter_map(moved).collect()))
            .collect();
        // All the notes move or none does: one that stopped at the end would change the tune.
        let fits = |cell: &(u32, Cell)| matches!(cell.1.note, Note::On(0..=127));
        if !writes.iter().all(|(_, cells)| cells.iter().all(fits)) {
            self.status = "That takes a note past the lowest or the highest note there is".into();
            return;
        }
        self.rewrite(&format!("Transpose by {by:+}"), writes);
    }

    /// Fills the rows between the first and the last of the selection, in each selected
    /// parameter column that has a value on both.
    fn interpolate_columns(&mut self, block: &Block, pattern: &Pattern) {
        let (first, last, note_tracks) = (*block.rows.start(), *block.rows.end(), pattern.tracks.len());
        let mut filled: Vec<(usize, u8, u8)> = Vec::new();
        for column in block.tracks.clone().filter_map(|track| track.checked_sub(note_tracks)) {
            let cells = &pattern.columns[column].cells;
            if let (Some(from), Some(to)) = (cells.get(&first), cells.get(&last)) {
                filled.push((column, *from, *to));
            }
        }
        if filled.is_empty() {
            self.status = "To fill the rows between, put a value on the first and the last row of the selection".into();
            return;
        }
        let between = |from: u8, to: u8, row: u32| {
            let (from, to) = (from as f32, to as f32);
            (from + (to - from) * (row - first) as f32 / (last - first) as f32).round() as u8
        };
        let write = |p: &mut Pattern| {
            for &(column, from, to) in &filled {
                p.columns[column].cells.extend((first + 1..last).map(|row| (row, between(from, to, row))));
            }
        };
        if self.edit("Fill parameter values", |e| e.change_pattern(pattern.id, write))
            && let [(column, from, to)] = filled[..]
        {
            let name = self.column_name(&pattern.columns[column]);
            self.status = format!("{name} filled from {from:02X} to {to:02X} over {} rows", last - first + 1);
        }
    }

    fn interpolate(&mut self) {
        let (Some(block), Some(pattern)) = (self.block(), self.pattern().cloned()) else { return };
        let (first, last, part) = (*block.rows.start(), *block.rows.end(), self.view.cursor.part);
        if part == 0 || last < first + 2 {
            self.status = "To fill a column, select more than two rows with the cursor in the column to fill".into();
            return;
        }
        // With the cursor in a parameter column, it is the parameter columns that are filled.
        if self.column_at_cursor().is_some() {
            return self.interpolate_columns(&block, &pattern);
        }
        let Some(block) = self.note_block() else { return };
        // What the column of the cursor holds in a cell, and a cell with something else there.
        // An effect is filled with the letter it has on the first row.
        let effect = effect_place(part).map(|(column, _)| column);
        let part = if effect.is_some() { 3 } else { part };
        let effect = effect.unwrap_or(0);
        if matches!(part, 14 | 15) {
            self.status = "A condition is not a number: there is nothing between two of them to fill in".into();
            return;
        }
        let (name, what) = match part {
            1 | 2 => ("volumes", "a volume"),
            3..=5 => ("effect values", "the same effect"),
            6 | 7 => ("pans", "a pan"),
            8 | 9 => ("delays", "a delay"),
            10 | 11 => ("fine tunes", "a fine tune"),
            _ => ("chances", "a chance"),
        };
        let value = |cell: &Cell| match part {
            1 | 2 => cell.volume.map(i32::from),
            3..=5 => cell.effect_at(effect).map(|e| e.value as i32),
            6 | 7 => cell.pan.map(i32::from),
            8 | 9 => cell.delay.map(i32::from),
            10 | 11 => cell.tune.map(i32::from),
            _ => cell.chance.map(i32::from),
        };
        let with = |mut cell: Cell, value: i32, command: char| match part {
            1 | 2 => Cell { volume: Some(value as u8), ..cell },
            3..=5 => {
                *cell.effect_in(effect) = Some(Effect { command, value: value as u8 });
                cell
            }
            6 | 7 => Cell { pan: Some(value as u8), ..cell },
            8 | 9 => Cell { delay: Some(value as u8), ..cell },
            10 | 11 => Cell { tune: Some(value as i8), ..cell },
            _ => Cell { chance: Some(value as u8), ..cell },
        };
        let mut writes = Vec::new();
        for track in block.tracks.clone() {
            let cell = |row: u32| pattern.tracks[track].cells.get(&row).copied().unwrap_or_default();
            let (top, bottom) = (cell(first), cell(last));
            let command = |cell: &Cell| cell.effect_at(effect).map_or(' ', |e| e.command);
            let (Some(from), Some(to)) = (value(&top), value(&bottom)) else { continue };
            if (3..=5).contains(&part) && command(&top) != command(&bottom) {
                continue;
            }
            // A value on the way from the first row's to the last row's.
            let between = |row: u32| {
                (from as f32 + (to - from) as f32 * (row - first) as f32 / (last - first) as f32).round() as i32
            };
            let filled = (first + 1..last).map(|row| (row, with(cell(row), between(row), command(&top))));
            writes.push((track, filled.collect()));
        }
        if writes.is_empty() {
            self.status =
                format!("To fill the rows between, put {what} on the first and the last row of the selection");
            return;
        }
        self.rewrite(&format!("Fill {name}"), writes);
    }

    /// Stretches the selection to twice its length, or squashes it to half. The cells keep
    /// their order. What would go past the end of the pattern, or onto a row that is taken,
    /// is lost.
    fn change_speed(&mut self, stretch: bool) {
        let (Some(block), Some(pattern)) = (self.note_block(), self.pattern().cloned()) else { return };
        let (top, length) = (*block.rows.start(), block.rows.end() - block.rows.start() + 1);
        let new_length = if stretch { (length * 2).min(pattern.rows - top) } else { length.div_ceil(2) };
        let mut lost = 0;
        let mut writes = Vec::new();
        for track in block.tracks.clone() {
            let end = top + length.max(new_length);
            let mut cells: BTreeMap<u32, Cell> = (top..end).map(|row| (row, Cell::default())).collect();
            // The rows under the selection keep what is on them: those rows are taken.
            cells.extend(pattern.tracks[track].cells.range(top + length..end).map(|(row, cell)| (*row, *cell)));
            let old = pattern.tracks[track].cells.range(block.rows.clone());
            // When squashing, a cell that lands exactly on a row comes before one that does not.
            let (even, odd): (Vec<_>, Vec<_>) = old.partition(|(row, _)| stretch || (*row - top).is_multiple_of(2));
            for (row, cell) in even.into_iter().chain(odd) {
                let to = top + if stretch { (row - top) * 2 } else { (row - top) / 2 };
                match cells.get_mut(&to).filter(|taken| taken.is_empty()) {
                    Some(free) => *free = *cell,
                    None => lost += 1,
                }
            }
            writes.push((track, cells.into_iter().collect()));
        }
        if self.rewrite(if stretch { "Stretch cells" } else { "Squash cells" }, writes) {
            // What was selected is still selected, at its new length.
            self.view.anchor = Some((top, *block.tracks.start()));
            self.view.cursor =
                Cursor { row: top + new_length - 1, track: *block.tracks.end(), part: self.view.cursor.part };
            if lost > 0 {
                self.status = format!("{lost} cells had no row to go to and were left out");
            }
        }
    }

    /// The volume of each selected note goes up or down by up to 10, and the note comes up to
    /// a tenth of a row later than it did. A note cannot come early.
    fn humanise(&mut self) {
        let (Some(block), Some(pattern)) = (self.note_block(), self.pattern().cloned()) else { return };
        // Different each time, and the same again when a test repeats it.
        let mut seed = (self.changes as u32).wrapping_mul(2_654_435_761).wrapping_add(12_345) | 1;
        let mut chance = |most: u32| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) % (most + 1)
        };
        let mut writes = Vec::new();
        for track in block.tracks.clone() {
            let notes = pattern.tracks[track]
                .cells
                .range(block.rows.clone())
                .filter(|(_, cell)| matches!(cell.note, Note::On(_)));
            let changed = notes.map(|(row, cell)| {
                let volume = cell.volume.unwrap_or(0x7f) as i32 + chance(20) as i32 - 10;
                let late = cell.delay.unwrap_or(0) as u32 + chance(25);
                (*row, Cell { volume: Some(volume.clamp(1, 0x7f) as u8), delay: Some(late.min(255) as u8), ..*cell })
            });
            writes.push((track, changed.collect()));
        }
        self.rewrite("Humanise", writes);
    }
}
