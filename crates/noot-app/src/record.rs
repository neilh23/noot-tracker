//! Recording the moves of controllers into the song: a pattern on the lane of their view.

use crate::App;
use crate::pattern::MAX_ROWS;
use noot_core::{TICKS_PER_BEAT, Tick};
use noot_doc::{ControllerKind, Document, Edit, Id, KNOB_TOP, ParamColumn};
use std::collections::BTreeMap;
use std::ops::Range;

/// What becomes of the moves recorded before, where new ones are recorded.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum RecordMode {
    /// Every old move the song passes goes.
    Overwrite,
    /// The old moves stay, and the new ones are added to them.
    Add,
    /// The old moves of a controller go only while it is held.
    #[default]
    Touch,
}

/// The rows to the beat of a pattern of recorded moves.
pub const MOVES_PER_BEAT: u32 = 16;

/// Old moves are dealt with this far ahead of the song, so that the audio thread does not
/// come to them first.
const AHEAD: Tick = TICKS_PER_BEAT / 2;

/// A recording of moves that is going on.
pub(crate) struct Take {
    /// How far into the song the old moves have been dealt with.
    to: Tick,
    /// The patterns it has made. The last one on a lane grows as the song goes on.
    made: Vec<Id>,
}

/// What a take does at one moment, as an edit.
pub(crate) struct Recorded {
    label: String,
    view: Id,
    /// Where the song is.
    at: Tick,
    /// The old moves that go: a pattern, a column of it and a row.
    clears: Vec<(Id, usize, u32)>,
    /// Where controllers have been put.
    places: Vec<(Id, [f32; 2])>,
}

impl App {
    /// True while the moves of controllers are recorded: record is on and the song plays.
    pub fn recording(&self) -> bool {
        self.view.record && self.playing && self.playing_song
    }

    /// What recording does now on the view that is shown, where `places` is where
    /// controllers have just been put. None unless moves are being recorded.
    pub(crate) fn recorded(&mut self, places: &[(Id, [f32; 2])]) -> Option<Recorded> {
        if !self.recording() {
            return None;
        }
        let (view, at) = (self.desk()?.clone(), self.position());
        let take = self.take.get_or_insert(Take { to: at, made: Vec::new() });
        // Where the song has jumped, nothing lies in between to deal with.
        let from = if (take.to - AHEAD..=take.to).contains(&at) { take.to } else { at };
        take.to = at + AHEAD;
        let on_view = |id: Id| view.controllers.iter().any(|controller| controller.id == id);
        let places: Vec<_> = places.iter().filter(|(id, _)| on_view(*id)).copied().collect();
        let part = |controller: Id| match self.view.record_mode {
            RecordMode::Overwrite => Some(from..at + AHEAD),
            RecordMode::Add => None,
            RecordMode::Touch if self.held.contains(&controller) => Some(from..at + AHEAD),
            // One that is put somewhere now has just been taken hold of.
            RecordMode::Touch => places.iter().any(|(id, _)| *id == controller).then_some(at..at + AHEAD),
        };
        let clears = old_moves(&self.doc, view.id, part);
        Some(Recorded { label: format!("Record moves on {}", view.name), view: view.id, at, clears, places })
    }

    /// Makes a change as part of the take. All that a take does is one step to undo.
    pub(crate) fn record(&mut self, step: Recorded, also: impl FnOnce(&mut Edit) -> Result<(), String>) {
        let mut made = self.take.as_mut().map(|take| std::mem::take(&mut take.made)).unwrap_or_default();
        self.drag(step.label.clone(), false, |e| {
            also(e)?;
            step.write(e, &mut made)
        });
        if let Some(take) = &mut self.take {
            take.made = made;
        }
    }

    /// Keeps a take going as the song plays: the old moves the song comes to, and the
    /// controllers that a scene is taking somewhere.
    pub(crate) fn follow_recording(&mut self) {
        // What a scene is taking somewhere, and what the hardware has just moved.
        let moved = self.hardware.iter().filter(|(id, _)| self.hardware_moved.contains(id));
        let moving: Vec<(Id, [f32; 2])> = self.moving.iter().chain(moved).copied().collect();
        match self.recorded(&moving) {
            Some(step) if step.clears.is_empty() && step.places.is_empty() => {}
            Some(step) => self.record(step, |_| Ok(())),
            // A take that is over is a step of its own.
            None => {
                if self.take.take().is_some() {
                    self.dragging = None;
                }
            }
        }
    }
}

impl Recorded {
    fn write(&self, e: &mut Edit, made: &mut Vec<Id>) -> Result<(), String> {
        for cells in self.clears.chunk_by(|a, b| a.0 == b.0) {
            e.change_pattern(cells[0].0, |pattern| {
                for (_, column, row) in cells {
                    pattern.columns[*column].cells.remove(row);
                }
            })?;
        }
        if self.places.is_empty() {
            return Ok(());
        }
        let (pattern, origin) = pattern_at(e, self.view, self.at, made)?;
        let kind = |id: Id| e.doc().controller(id).map(|(_, controller)| &controller.kind);
        let cells = |(id, at): &(Id, [f32; 2])| Some((*id, cells(kind(*id)?, *at)));
        let cells: Vec<(Id, Vec<(usize, u8)>)> = self.places.iter().filter_map(cells).collect();
        e.change_pattern(pattern, |pattern| {
            let into = (self.at - origin).rem_euclid(pattern.length());
            let row = pattern.row_at(into);
            for (id, axis, cell) in
                cells.iter().flat_map(|(id, cells)| cells.iter().map(|(axis, cell)| (*id, *axis, *cell)))
            {
                let has = pattern.columns.iter().position(|column| (column.module, column.param) == (id, axis));
                let column = has.unwrap_or_else(|| {
                    pattern.columns.push(ParamColumn { module: id, param: axis, cells: BTreeMap::new() });
                    pattern.columns.len() - 1
                });
                pattern.columns[column].cells.insert(row, cell);
            }
        })
    }
}

/// The cells that say where a controller stands: for each column it has, the number of the
/// column and the cell. A viewport has a column for the way across and one for the way down.
/// The cell of a switch is the number of its position.
fn cells(kind: &ControllerKind, at: [f32; 2]) -> Vec<(usize, u8)> {
    let cell = |along: f32| (along.clamp(0.0, 1.0) * KNOB_TOP as f32).round() as u8;
    match kind {
        _ if !kind.has_a_place() => Vec::new(),
        ControllerKind::Switch { .. } => vec![(0, at[0] as u8)],
        ControllerKind::Viewport { .. } => vec![(0, cell(at[0])), (1, cell(at[1]))],
        _ => vec![(0, cell(at[0]))],
    }
}

/// The moves recorded on a view that the song comes to in a part of itself, which may be
/// another part for each controller, or none: the pattern, the column and the row of each.
fn old_moves(doc: &Document, view: Id, part: impl Fn(Id) -> Option<Range<Tick>>) -> Vec<(Id, usize, u32)> {
    let mut found = Vec::new();
    let Some(lane) = doc.lanes.iter().find(|lane| lane.module == view) else { return found };
    for block in &lane.blocks {
        let Some(pattern) = doc.pattern(block.pattern) else { continue };
        let (rows, to_the_beat) = (pattern.rows as Tick, pattern.rows_per_beat as Tick);
        for (c, column) in pattern.columns.iter().enumerate() {
            let Some(part) = part(column.module) else { continue };
            let (from, to) = (part.start.max(block.start), part.end.min(block.end()));
            // The rows that start in this part. The pattern goes round inside its block.
            let origin = block.start - block.offset;
            let row_from = |tick: Tick| ((tick - origin) * to_the_beat + TICKS_PER_BEAT - 1).div_euclid(TICKS_PER_BEAT);
            let (first, end) = (row_from(from), row_from(to));
            for row in (first..end.min(first + rows)).map(|row| row.rem_euclid(rows) as u32) {
                if column.cells.contains_key(&row) {
                    found.push((pattern.id, c, row));
                }
            }
        }
    }
    found
}

/// The pattern that the lane of a view plays at a place in the song, and where in the song
/// that pattern begins. Where there is none, the last pattern this take made grows as far
/// as the end of the bar, or a new one is made for the bar, with a column for each
/// controller of the view.
fn pattern_at(e: &mut Edit, view: Id, at: Tick, made: &mut Vec<Id>) -> Result<(Id, Tick), String> {
    let doc = e.doc();
    let blocks = doc.lanes.iter().find(|lane| lane.module == view).map_or(&[][..], |lane| &lane.blocks);
    if let Some(block) = blocks.iter().find(|block| block.start <= at && at < block.end()) {
        return Ok((block.pattern, block.start - block.offset));
    }
    // As far as the end of the bar, or the next block where that comes first.
    let bar = doc.bar_at(at);
    let next = blocks.iter().map(|block| block.start).filter(|start| *start > at).min();
    let end = next.unwrap_or(Tick::MAX).min(bar.start + bar.length);
    let rows = |length: Tick| ((length * MOVES_PER_BEAT as Tick + TICKS_PER_BEAT - 1) / TICKS_PER_BEAT) as u32;
    let before = blocks.iter().filter(|block| block.end() <= at).max_by_key(|block| block.end());
    if let Some(block) = before.filter(|block| made.contains(&block.pattern) && rows(end - block.start) <= MAX_ROWS) {
        let (id, pattern, start) = (block.id, block.pattern, block.start);
        e.change_pattern(pattern, |pattern| pattern.rows = rows(end - start))?;
        e.change_block(id, |block| block.length = end - start)?;
        return Ok((pattern, start));
    }
    let name = format!("Moves {}", doc.patterns.iter().filter(|pattern| pattern.module == view).count() + 1);
    let controllers = doc.desk(view).map_or(&[][..], |view| &view.controllers);
    let columns = |c: &noot_doc::Controller| {
        let columns = cells(&c.kind, [0.0; 2]).into_iter();
        columns.map(|(axis, _)| ParamColumn { module: c.id, param: axis, cells: BTreeMap::new() }).collect::<Vec<_>>()
    };
    let columns: Vec<ParamColumn> = controllers.iter().flat_map(columns).collect();
    let (start, time_signature) = (bar.start, bar.time_signature);
    let pattern = e.add_pattern(view, &name, rows(end - start), MOVES_PER_BEAT, 0)?;
    // The moves are played back where they were made, whatever the swing of the song.
    e.change_pattern(pattern, |pattern| {
        (pattern.swing, pattern.time_signature, pattern.columns) = (Some(0), time_signature, columns);
    })?;
    e.add_block(pattern, start, end - start)?;
    made.push(pattern);
    Ok((pattern, start))
}
