//! Edits made of several operations, and the list of them that undo works through.

use crate::{
    Automation, Block, BlockDisplay, Cell, Change, ChangeTo, Controller, ControllerKind, Desk, Document, Follow,
    FollowMode, GROUP_OUT, Group, Id, KeyChange, KeyZone, Lane, Launcher, Line, Link, LinkKind, MOST_IN_ORDER, Marker,
    MidiLink, MidiTarget, Module, Op, ParamColumn, ParamRef, Pattern, Plays, Progression, SILENT, Scene, Slot,
    SongChord, Track,
};
use noot_core::Tick;
use noot_music::{Chord, Key};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;

const LINES_STAY: &str = "a pattern with lines drawn in it is for the settings of its own module";

/// How far to the right of the modules of a group its output is put when it is made.
const OUT_AWAY: f32 = 230.0;

/// One link in place of two that follow each other: from where the first comes to where the
/// second goes, as loud and as far to a side as the two together.
fn joined(first: &Link, second: &Link) -> Link {
    let silent = first.volume <= SILENT || second.volume <= SILENT;
    Link {
        to: second.to,
        to_port: second.to_port,
        volume: if silent { SILENT } else { first.volume + second.volume },
        pan: (first.pan + second.pan).clamp(-1.0, 1.0),
        muted: first.muted || second.muted,
        gate: first.gate.or(second.gate),
        dynamics: first.dynamics.or(second.dynamics),
        ..first.clone()
    }
}

/// A link between the same two ports that changes nothing in the sound.
fn plain(link: &Link) -> Link {
    Link { volume: 0.0, pan: 0.0, muted: false, gate: None, dynamics: None, ..link.clone() }
}

/// One undo step: what a command did, and how to take it back.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HistoryStep {
    pub label: String,
    /// When it was made, in seconds since the start of 1970. 0 where that is not known.
    #[serde(default)]
    pub at: u64,
    pub ops: Vec<Op>,
    /// The opposite of each of `ops`, in the same order.
    pub inverses: Vec<Op>,
}

/// A change in the making. Nothing reaches the document it started from: `finish` hands
/// back a new one.
pub struct Edit {
    doc: Document,
    ops: Vec<Op>,
    inverses: Vec<Op>,
}

const COLOURS: [u32; 8] = [0x3f7fc4, 0xc8683a, 0x3f9a6b, 0x8a5fc0, 0xc2a23a, 0xc24a6a, 0x3aa3ad, 0x7a8591];

impl Edit {
    pub fn new(doc: &Document) -> Self {
        Self { doc: doc.clone(), ops: Vec::new(), inverses: Vec::new() }
    }

    /// The document as the edit has it so far.
    pub fn doc(&self) -> &Document {
        &self.doc
    }

    pub fn apply(&mut self, op: Op) -> Result<(), String> {
        let inverse = self.doc.apply(op.clone())?;
        self.ops.push(op);
        self.inverses.push(inverse);
        Ok(())
    }

    fn new_id(&mut self) -> Id {
        self.doc.next_id += 1;
        self.doc.next_id - 1
    }

    pub fn set_project(&mut self, name: &str, tempo: f64) {
        self.apply(Op::SetProject { name: name.into(), tempo }).unwrap();
    }

    /// The stretch of the song that plays round and round, or none.
    pub fn set_loop(&mut self, region: Option<(Tick, Tick)>) -> Result<(), String> {
        if region.is_some_and(|(start, end)| start < 0 || end <= start) {
            return Err("a loop ends after it starts".into());
        }
        if region == self.doc.loop_region {
            return Ok(());
        }
        self.apply(Op::SetLoop(region))
    }

    /// The swing of every pattern that has none of its own.
    pub fn set_swing(&mut self, swing: u8) -> Result<(), String> {
        self.apply(Op::SetSwing(swing.min(crate::MOST_SWING)))
    }

    /// What is drawn inside the blocks of every lane that has no choice of its own.
    pub fn set_block_display(&mut self, display: BlockDisplay) -> Result<(), String> {
        if display == self.doc.block_display {
            return Ok(());
        }
        self.apply(Op::SetBlockDisplay(display))
    }

    /// What is drawn inside the blocks of a module's lane, or None for what the project
    /// draws. The module gets a lane if it has none.
    pub fn set_lane_display(&mut self, module: Id, display: Option<BlockDisplay>) -> Result<(), String> {
        let lane = match self.doc.lanes.iter().find(|l| l.module == module) {
            Some(lane) => Lane { display, ..Lane::clone(lane) },
            None if display.is_none() => return Ok(()),
            None => Lane { id: self.new_id(), module, blocks: Vec::new(), display },
        };
        self.put_lane(lane)
    }

    /// The time signature the song starts in.
    pub fn set_signature(&mut self, beats: u32, unit: u32) -> Result<(), String> {
        check_signature(beats, unit)?;
        self.apply(Op::SetSignature(beats, unit))
    }

    fn set_markers(&mut self, mut markers: Vec<Marker>) -> Result<(), String> {
        markers.sort_by_key(|m| m.tick);
        if markers.iter().any(|m| m.tick < 0) {
            return Err("a marker cannot be before the start of the song".into());
        }
        if markers == self.doc.markers {
            return Ok(());
        }
        self.apply(Op::SetMarkers(markers))
    }

    pub fn add_marker(&mut self, tick: Tick, name: &str) -> Result<Id, String> {
        let id = self.new_id();
        let mut markers = self.doc.markers.clone();
        markers.push(Marker { id, tick, name: name.into() });
        self.set_markers(markers)?;
        Ok(id)
    }

    pub fn change_marker(&mut self, id: Id, change: impl FnOnce(&mut Marker)) -> Result<(), String> {
        let mut markers = self.doc.markers.clone();
        change(markers.iter_mut().find(|m| m.id == id).ok_or(format!("there is no marker {id}"))?);
        self.set_markers(markers)
    }

    pub fn remove_marker(&mut self, id: Id) -> Result<(), String> {
        self.doc.markers.iter().find(|m| m.id == id).ok_or(format!("there is no marker {id}"))?;
        self.set_markers(self.doc.markers.iter().filter(|m| m.id != id).cloned().collect())
    }

    /// Puts the changes in order. Of two of a kind in one place, the later in the list stays.
    /// One at the very start of the song becomes the tempo or time signature the song starts in.
    fn set_changes(&mut self, changes: Vec<Change>) -> Result<(), String> {
        let mut kept: Vec<Change> = Vec::new();
        for change in changes {
            match change.to {
                ChangeTo::Tempo(tempo) if !(20.0..=400.0).contains(&tempo) => {
                    return Err("a tempo is from 20 to 400 beats a minute".into());
                }
                ChangeTo::Signature(beats, unit) => check_signature(beats, unit)?,
                ChangeTo::Tempo(_) => {}
            }
            if change.tick < 0 {
                return Err("a change cannot be before the start of the song".into());
            }
            kept.retain(|c| c.tick != change.tick || c.to.is_tempo() != change.to.is_tempo());
            kept.push(change);
        }
        for start in kept.iter().filter(|c| c.tick == 0) {
            match start.to {
                ChangeTo::Tempo(tempo) => self.set_project(&self.doc.name.clone(), tempo),
                ChangeTo::Signature(beats, unit) => self.apply(Op::SetSignature(beats, unit))?,
            }
        }
        kept.retain(|c| c.tick > 0);
        kept.sort_by_key(|c| c.tick);
        if kept == self.doc.changes {
            return Ok(());
        }
        self.apply(Op::SetChanges(kept))
    }

    /// A change of tempo or time signature at a place in the song. It takes the place of one
    /// of the same kind that is already there.
    pub fn add_change(&mut self, tick: Tick, to: ChangeTo) -> Result<Id, String> {
        let id = self.new_id();
        let mut changes = self.doc.changes.clone();
        changes.push(Change { id, tick, to });
        self.set_changes(changes)?;
        Ok(id)
    }

    /// As `add_change` for each of these in turn, as one change of the list: a file can have
    /// thousands of them.
    pub fn add_changes(&mut self, added: impl IntoIterator<Item = (Tick, ChangeTo)>) -> Result<(), String> {
        let mut changes = self.doc.changes.clone();
        for (tick, to) in added {
            changes.push(Change { id: self.new_id(), tick, to });
        }
        self.set_changes(changes)
    }

    pub fn change_change(&mut self, id: Id, change: impl FnOnce(&mut Change)) -> Result<(), String> {
        let mut changes = self.doc.changes.clone();
        let at = changes.iter().position(|c| c.id == id).ok_or(format!("there is no change {id}"))?;
        // Moved to the end, so that it is the one that stays where it lands on another.
        let mut changed = changes.remove(at);
        change(&mut changed);
        changes.push(changed);
        self.set_changes(changes)
    }

    pub fn remove_change(&mut self, id: Id) -> Result<(), String> {
        self.doc.changes.iter().find(|c| c.id == id).ok_or(format!("there is no change {id}"))?;
        self.set_changes(self.doc.changes.iter().filter(|c| c.id != id).copied().collect())
    }

    /// The key the song starts in, or none. With `chords`, the chords up to the first change
    /// of key are moved as far as the home note moves.
    pub fn set_key(&mut self, key: Option<Key>, chords: bool) -> Result<(), String> {
        if key == self.doc.key {
            return Ok(());
        }
        if chords && let (Some(from), Some(to)) = (self.doc.key, key) {
            let until = self.doc.key_changes.first().map_or(Tick::MAX, |change| change.tick);
            self.move_chords(0, until, to.home as i32 - from.home as i32)?;
        }
        self.apply(Op::SetKey(key))
    }

    /// Puts the chords in the order they play. Chords that overlap are refused.
    fn set_chords(&mut self, mut chords: Vec<SongChord>) -> Result<(), String> {
        chords.sort_by_key(|c| c.start);
        if chords.iter().any(|c| c.start < 0 || c.length <= 0) {
            return Err("a chord starts at or after the start of the song, and lasts some time".into());
        }
        if chords.windows(2).any(|pair| pair[0].end() > pair[1].start) {
            return Err("there is another chord in the way".into());
        }
        if chords == self.doc.chords {
            return Ok(());
        }
        self.apply(Op::SetChords(chords))
    }

    pub fn add_chord(&mut self, start: Tick, length: Tick, chord: Chord) -> Result<Id, String> {
        let id = self.new_id();
        let mut chords = self.doc.chords.clone();
        chords.push(SongChord { id, start, length, chord });
        self.set_chords(chords)?;
        Ok(id)
    }

    pub fn change_chord(&mut self, id: Id, change: impl FnOnce(&mut SongChord)) -> Result<(), String> {
        let mut chords = self.doc.chords.clone();
        change(chords.iter_mut().find(|c| c.id == id).ok_or(format!("there is no chord {id}"))?);
        self.set_chords(chords)
    }

    /// Moves a chord along the song. The blocks that are locked to it go with it: those
    /// that start under it and play a pattern that follows chords.
    pub fn move_chord(&mut self, id: Id, start: Tick) -> Result<(), String> {
        let chord = *self.doc.chords.iter().find(|c| c.id == id).ok_or(format!("there is no chord {id}"))?;
        self.change_chord(id, |c| c.start = start)?;
        for lane in self.doc.lanes.clone() {
            let follows = |block: &Block| {
                let pattern = self.doc.pattern(block.pattern);
                pattern.is_some_and(|pattern| pattern.follow.mode != FollowMode::Off)
            };
            let mut moved = Lane::clone(&lane);
            for block in moved.blocks.iter_mut() {
                if (chord.start..chord.end()).contains(&block.start) && follows(block) {
                    block.start += start - chord.start;
                }
            }
            self.put_lane(moved)?;
        }
        Ok(())
    }

    pub fn remove_chord(&mut self, id: Id) -> Result<(), String> {
        self.doc.chords.iter().find(|c| c.id == id).ok_or(format!("there is no chord {id}"))?;
        self.set_chords(self.doc.chords.iter().filter(|c| c.id != id).copied().collect())
    }

    /// Moves the root of every chord that starts from `from` on and before `until`.
    fn move_chords(&mut self, from: Tick, until: Tick, semitones: i32) -> Result<(), String> {
        let moved = |c: &SongChord| match (from..until).contains(&c.start) {
            true => SongChord { chord: c.chord.moved(semitones), ..*c },
            false => *c,
        };
        self.set_chords(self.doc.chords.iter().map(moved).collect())
    }

    /// The chords, with one that plays through `at` cut in two there.
    fn cut_chords(&mut self, chords: Vec<SongChord>, at: Tick) -> Vec<SongChord> {
        let mut cut = Vec::with_capacity(chords.len() + 1);
        for chord in chords {
            if chord.start < at && at < chord.end() {
                cut.push(SongChord { length: at - chord.start, ..chord });
                cut.push(SongChord { id: self.new_id(), start: at, length: chord.end() - at, ..chord });
            } else {
                cut.push(chord);
            }
        }
        cut
    }

    /// Keeps a chord progression with the project, in place of one with the same name.
    pub fn save_progression(&mut self, progression: Progression) -> Result<(), String> {
        if progression.name.trim().is_empty() {
            return Err("a chord progression needs a name to be saved".into());
        }
        if progression.chords.is_empty() {
            return Err("there are no chords to save".into());
        }
        let mut all = self.doc.progressions.clone();
        match all.iter_mut().find(|saved| saved.name == progression.name) {
            Some(saved) => *saved = progression,
            None => all.push(progression),
        }
        self.apply(Op::SetProgressions(all))
    }

    pub fn remove_progression(&mut self, name: &str) -> Result<(), String> {
        let mut all = self.doc.progressions.clone();
        all.retain(|saved| saved.name != name);
        if all.len() == self.doc.progressions.len() {
            return Err(format!("there is no chord progression called {name}"));
        }
        self.apply(Op::SetProgressions(all))
    }

    /// Puts the chords of a progression on the chord track from a place on, in place of
    /// what was there for as long as it lasts.
    pub fn drop_progression(&mut self, at: Tick, progression: &Progression) -> Result<(), String> {
        let end = at + progression.length();
        let chords = self.cut_chords(self.doc.chords.clone(), at);
        let mut chords = self.cut_chords(chords, end);
        chords.retain(|chord| chord.end() <= at || chord.start >= end);
        let mut start = at;
        for step in &progression.chords {
            chords.push(SongChord { id: self.new_id(), start, length: step.length, chord: step.chord });
            start += step.length;
        }
        self.set_chords(chords)
    }

    /// Puts the changes of key in order. Of two in one place, the later in the list stays.
    /// One at the very start of the song becomes the key the song starts in.
    fn set_key_changes(&mut self, changes: Vec<KeyChange>) -> Result<(), String> {
        let mut kept: Vec<KeyChange> = Vec::new();
        for change in changes {
            if change.tick < 0 {
                return Err("a change of key cannot be before the start of the song".into());
            }
            kept.retain(|c| c.tick != change.tick);
            kept.push(change);
        }
        if let Some(start) = kept.iter().find(|c| c.tick == 0) {
            self.set_key(Some(start.key), false)?;
        }
        kept.retain(|c| c.tick > 0);
        kept.sort_by_key(|c| c.tick);
        if kept == self.doc.key_changes {
            return Ok(());
        }
        self.apply(Op::SetKeyChanges(kept))
    }

    /// A change of key at a place in the song. It takes the place of one that is already
    /// there. With `chords`, the chords from there to the next change of key or the end of
    /// the section are moved as far as the home note moves.
    pub fn add_key_change(&mut self, tick: Tick, key: Key, chords: bool) -> Result<Id, String> {
        if chords && let Some(from) = self.doc.key_at(tick) {
            self.move_chords(tick, self.doc.key_reach(tick), key.home as i32 - from.home as i32)?;
        }
        let id = self.new_id();
        let mut changes = self.doc.key_changes.clone();
        changes.push(KeyChange { id, tick, key });
        self.set_key_changes(changes)?;
        Ok(id)
    }

    pub fn change_key_change(&mut self, id: Id, change: impl FnOnce(&mut KeyChange)) -> Result<(), String> {
        let mut changes = self.doc.key_changes.clone();
        let at = changes.iter().position(|c| c.id == id).ok_or(format!("there is no change of key {id}"))?;
        // Moved to the end, so that it is the one that stays where it lands on another.
        let mut changed = changes.remove(at);
        change(&mut changed);
        changes.push(changed);
        self.set_key_changes(changes)
    }

    /// Another key for a change of key. With `chords`, the chords it reaches are moved as
    /// far as its home note moves.
    pub fn set_key_change(&mut self, id: Id, key: Key, chords: bool) -> Result<(), String> {
        let found = self.doc.key_changes.iter().find(|c| c.id == id);
        let was = *found.ok_or(format!("there is no change of key {id}"))?;
        if chords {
            self.move_chords(was.tick, self.doc.key_reach(was.tick), key.home as i32 - was.key.home as i32)?;
        }
        self.change_key_change(id, |c| c.key = key)
    }

    pub fn remove_key_change(&mut self, id: Id) -> Result<(), String> {
        self.doc.key_changes.iter().find(|c| c.id == id).ok_or(format!("there is no change of key {id}"))?;
        self.set_key_changes(self.doc.key_changes.iter().filter(|c| c.id != id).copied().collect())
    }

    /// How far a block is from where its pattern first started, `after` ticks from its start.
    /// The times round that it has played are part of that: a block that starts there goes on
    /// with the same turn of its order, the same time round for its conditions and the same
    /// place in a long file.
    pub fn offset_into(&self, block: &Block, after: Tick) -> Tick {
        let at = block.start + after;
        let runs = self.doc.runs(block);
        runs.iter().rev().find(|(from, _, _)| *from <= at).map_or(block.offset + after, |(_, _, origin)| at - origin)
    }

    /// The blocks of a lane, with a block that plays through `at` cut in two there.
    fn cut(&mut self, blocks: &[Block], at: Tick) -> Vec<Block> {
        let mut cut = Vec::with_capacity(blocks.len() + 1);
        for block in blocks {
            if block.start < at && at < block.end() {
                let before = at - block.start;
                let (id, offset) = (self.new_id(), self.offset_into(block, before));
                cut.push(Block { length: before, ..*block });
                cut.push(Block { id, start: at, length: block.length - before, offset, ..*block });
            } else {
                cut.push(*block);
            }
        }
        cut
    }

    /// Makes room in the song: everything from `at` on moves `length` later, on every lane.
    /// A block or a chord that plays through `at` is cut in two there.
    pub fn insert_time(&mut self, at: Tick, length: Tick) -> Result<(), String> {
        if at < 0 || length <= 0 {
            return Err("time is put in at a place in the song, and lasts some time".into());
        }
        let later = |tick: Tick| if tick >= at { tick + length } else { tick };
        for lane in self.doc.lanes.clone() {
            let mut blocks = self.cut(&lane.blocks, at);
            blocks.iter_mut().for_each(|b| b.start = later(b.start));
            self.put_lane(Lane { blocks, ..Lane::clone(&lane) })?;
        }
        let mut chords = self.cut_chords(self.doc.chords.clone(), at);
        chords.iter_mut().for_each(|c| c.start = later(c.start));
        self.set_chords(chords)?;
        self.set_key_changes(self.doc.key_changes.iter().map(|c| KeyChange { tick: later(c.tick), ..*c }).collect())?;
        self.set_markers(self.doc.markers.iter().map(|m| Marker { tick: later(m.tick), ..m.clone() }).collect())?;
        self.set_changes(self.doc.changes.iter().map(|c| Change { tick: later(c.tick), ..*c }).collect())?;
        // An automation track is level through the time that is put in.
        for track in self.doc.automation.clone() {
            let level = track.line.at(at).filter(|_| track.line.runs_through(at));
            let level = level.into_iter().flat_map(|level| [(at, level), (at + length, level)]);
            let moved = track.line.points.iter().filter(|corner| corner.0 != at || level.clone().next().is_none());
            let points = moved.map(|corner| (later(corner.0), corner.1)).chain(level.clone()).collect();
            self.set_automation(track.id, points)?;
        }
        self.set_loop(self.doc.loop_region.map(|(start, end)| (later(start), later(end))))
    }

    /// Takes the time from `from` to `to` out of the song on every lane, with what is in it.
    /// What comes after moves earlier to close the gap. The tempo, time signature and key that
    /// were in force at `to` still are.
    pub fn remove_time(&mut self, from: Tick, to: Tick) -> Result<(), String> {
        if from < 0 || to <= from {
            return Err("the time taken out ends after it starts".into());
        }
        let earlier = |tick: Tick| if tick >= to { tick - (to - from) } else { tick.min(from) };
        for lane in self.doc.lanes.clone() {
            let blocks = self.cut(&lane.blocks, from);
            let mut blocks = self.cut(&blocks, to);
            blocks.retain(|b| b.end() <= from || b.start >= to);
            blocks.iter_mut().for_each(|b| b.start = earlier(b.start));
            self.put_lane(Lane { blocks, ..Lane::clone(&lane) })?;
        }
        let chords = self.cut_chords(self.doc.chords.clone(), from);
        let mut chords = self.cut_chords(chords, to);
        chords.retain(|c| c.end() <= from || c.start >= to);
        chords.iter_mut().for_each(|c| c.start = earlier(c.start));
        self.set_chords(chords)?;
        let keys = self.doc.key_changes.iter().map(|c| KeyChange { tick: earlier(c.tick), ..*c }).collect();
        self.set_key_changes(keys)?;
        let markers = self.doc.markers.iter().filter(|m| m.tick < from || m.tick >= to);
        self.set_markers(markers.map(|m| Marker { tick: earlier(m.tick), ..m.clone() }).collect())?;
        self.set_changes(self.doc.changes.iter().map(|c| Change { tick: earlier(c.tick), ..*c }).collect())?;
        // An automation track goes at once from where it was at `from` to where it was at `to`.
        for track in self.doc.automation.clone() {
            let line = &track.line;
            let cut = line.points.iter().any(|corner| (from..to).contains(&corner.0)) || line.runs_through(from);
            let ends = line.at(from).zip(line.at(to)).filter(|_| cut);
            let ends = ends.into_iter().flat_map(|(before, after)| [(from, before), (from + 1, after)]);
            // A corner at `to` lands on `from`, where the one that was made for `from` is kept.
            let kept = line.points.iter().filter(|corner| corner.0 < from || corner.0 >= to);
            let points = kept.map(|corner| (earlier(corner.0), corner.1)).chain(ends).collect();
            self.set_automation(track.id, points)?;
        }
        let region = self.doc.loop_region.map(|(start, end)| (earlier(start), earlier(end)));
        self.set_loop(region.filter(|(start, end)| end > start))
    }

    /// Makes room at `at` for a copy of the song from `from` to `to`, and puts the copy
    /// there: the blocks and the chords, cut off at the edges, the markers and the changes of
    /// key. The copy is in the key it was written in, and what follows it keeps the key it
    /// had. Changes of tempo and time signature are not copied.
    pub fn copy_time(&mut self, from: Tick, to: Tick, at: Tick) -> Result<(), String> {
        if from < 0 || to <= from {
            return Err("the time copied ends after it starts".into());
        }
        let mut copies = Vec::new();
        for lane in self.doc.lanes.clone() {
            for block in lane.blocks.iter().filter(|b| b.start < to && b.end() > from) {
                let start = block.start.max(from);
                let offset = self.offset_into(block, start - block.start);
                let copy =
                    Block { id: 0, start: at + start - from, length: block.end().min(to) - start, offset, ..*block };
                copies.push((lane.id, copy));
            }
        }
        let markers: Vec<Marker> = self.doc.markers.iter().filter(|m| m.tick >= from && m.tick < to).cloned().collect();
        let chords: Vec<SongChord> =
            self.doc.chords.iter().filter(|c| c.start < to && c.end() > from).copied().collect();
        let keys: Vec<KeyChange> =
            self.doc.key_changes.iter().filter(|c| c.tick >= from && c.tick < to).copied().collect();
        let (starts_in, follows) = (self.doc.key_at(from), self.doc.key_at(at));
        // The line of each automation track in the time that is copied, and where it is at `at`.
        let line_of = |track: &Arc<Automation>| (track.id, track.line.part(from, to), track.line.at(at));
        let lines: Vec<_> = self.doc.automation.iter().map(line_of).collect();
        self.insert_time(at, to - from)?;
        for (id, copied, level) in lines {
            let (Some(level), Some(track)) = (level, self.doc.automation.iter().find(|track| track.id == id)) else {
                continue;
            };
            // The copy is between the line as it was just before `at` and as it goes on after.
            let (end, last) = (at + to - from, to - from - 1);
            let kept = track.line.points.iter().filter(|corner| corner.0 < at - 1 || corner.0 > end).copied();
            let copy = copied.into_iter().map(|(into, knob)| (at + into.min(last), knob));
            let points = kept.chain([(at - 1, level), (end, level)]).chain(copy).filter(|corner| corner.0 >= 0);
            self.set_automation(id, points.collect())?;
        }
        for (lane, copy) in copies {
            let mut lane = Lane::clone(self.doc.lanes.iter().find(|l| l.id == lane).expect("the lane is still there"));
            lane.blocks.push(Block { id: self.new_id(), ..copy });
            self.put_lane(lane)?;
        }
        // A marker that was at `at` moved along with what follows the copy.
        for marker in markers {
            self.add_marker(at + marker.tick - from, &marker.name)?;
        }
        for chord in chords {
            let start = chord.start.max(from);
            self.add_chord(at + start - from, chord.end().min(to) - start, chord.chord)?;
        }
        // The key the copy starts in, the changes of key in it, and the key of what follows it:
        // each only where the key is not that already.
        let keys = keys.into_iter().map(|key| (at + key.tick - from, Some(key.key)));
        for (tick, key) in [(at, starts_in)].into_iter().chain(keys).chain([(at + to - from, follows)]) {
            if let Some(key) = key.filter(|key| self.doc.key_at(tick) != Some(*key)) {
                self.add_key_change(tick, key, false)?;
            }
        }
        Ok(())
    }

    /// `params` holds a value for each parameter of the module, `sample_slots` how many
    /// samples it can hold.
    pub fn add_module(&mut self, kind: &str, name: &str, params: Vec<f32>, sample_slots: usize, pos: [f32; 2]) -> Id {
        let id = self.new_id();
        let module = Module {
            id,
            kind: kind.into(),
            name: name.into(),
            colour: COLOURS[id as usize % COLOURS.len()],
            pos,
            params,
            samples: vec![None; sample_slots],
            mute: false,
            solo: false,
            bypass: false,
            pattern: None,
            small: Vec::new(),
            beats: BTreeMap::new(),
            volume: 0.0,
            pan: 0.0,
            group: None,
            plays: Plays::Own,
            text: Vec::new(),
            sings: Vec::new(),
            by_note: Vec::new(),
            by_hand: Vec::new(),
            cuts: Vec::new(),
            takes: Vec::new(),
            frozen: None,
            state: None,
            records_into: None,
        };
        let at = self.doc.modules.len();
        self.apply(Op::PutModule { module: Arc::new(module), at }).unwrap();
        id
    }

    pub fn change_module(&mut self, id: Id, change: impl FnOnce(&mut Module)) -> Result<(), String> {
        let mut module = Module::clone(self.doc.module(id).ok_or(format!("there is no module {id}"))?);
        change(&mut module);
        self.apply(Op::PutModule { module: Arc::new(module), at: 0 })
    }

    /// Takes the module away, with the links that touch it, the patterns written for it and
    /// its lane in the song.
    pub fn remove_module(&mut self, id: Id) -> Result<(), String> {
        if self.doc.group_with_out(id).is_some_and(|group| self.doc.holds_more_than_its_out(group)) {
            return Err("The output of a group goes when the group does: delete the group, or take it apart".into());
        }
        self.take_module_away(id)?;
        self.tidy_groups()?;
        self.forget_what_is_gone()
    }

    fn take_module_away(&mut self, id: Id) -> Result<(), String> {
        self.clear_module(id)?;
        self.apply(Op::RemoveModule(id))
    }

    /// Takes a module out of all that has to do with it: its links, its patterns and its
    /// lane, and whatever sets its settings or plays its part.
    pub fn clear_module(&mut self, id: Id) -> Result<(), String> {
        let links: Vec<Id> = self.doc.links.iter().filter(|l| l.from == id || l.to == id).map(|l| l.id).collect();
        let patterns: Vec<Id> = self.doc.patterns.iter().filter(|p| p.module == id).map(|p| p.id).collect();
        let lanes: Vec<Id> = self.doc.lanes.iter().filter(|l| l.module == id).map(|l| l.id).collect();
        for link in links {
            self.apply(Op::RemoveLink(link))?;
        }
        for lane in lanes {
            self.apply(Op::RemoveLane(lane))?;
        }
        for pattern in patterns {
            self.apply(Op::RemovePattern(pattern))?;
        }
        let tracks: Vec<Id> = self.doc.automation.iter().filter(|t| t.module == id).map(|t| t.id).collect();
        for track in tracks {
            self.apply(Op::RemoveAutomation(track))?;
        }
        // The parameter columns of other patterns that set a parameter of this module go too.
        self.remove_columns_for(id)?;
        // So do its tags for the controller editor, and what the controllers do with it.
        if self.doc.tagged.iter().any(|tag| tag.module == id) {
            self.set_tagged(self.doc.tagged.iter().filter(|tag| tag.module != id).copied().collect())?;
        }
        let uses = |c: &Controller| c.kind.targets().iter().any(|t| t.module == id) || c.kind.module() == Some(id);
        let desks: Vec<Id> = self.doc.desks.iter().filter(|d| d.controllers.iter().any(uses)).map(|d| d.id).collect();
        for desk in desks {
            self.change_desk(desk, |desk| {
                let controllers = std::mem::take(&mut desk.controllers).into_iter();
                desk.controllers =
                    controllers.filter_map(|c| Some(Controller { kind: c.kind.clone().without(id)?, ..c })).collect();
            })?;
        }
        // What played its part plays its own again.
        let played: Vec<Id> = self.doc.modules.iter().filter(|m| m.plays == Plays::Part(id)).map(|m| m.id).collect();
        for module in played {
            self.change_module(module, |module| module.plays = Plays::Own)?;
        }
        // What recorded into one of its sample slots records into none.
        let records = |m: &Module| m.records_into.is_some_and(|(into, _)| into == id);
        let recorders: Vec<Id> = self.doc.modules.iter().filter(|m| records(m)).map(|m| m.id).collect();
        for module in recorders {
            self.change_module(module, |module| module.records_into = None)?;
        }
        Ok(())
    }

    /// Makes a module one of another kind that takes its place: another version of the same
    /// module. `params` are the settings that it starts with, and `ports` are how many
    /// inputs and outputs the new kind has. `moved` says where each setting of the old kind
    /// is in the new one, with None for a setting that the new kind does not have. Whatever
    /// points at a setting that moved points at its new place. Whatever points at a setting
    /// or a port that is gone is taken away. The name, the patterns and the notes stay.
    pub fn use_kind(
        &mut self,
        id: Id,
        kind: &str,
        params: Vec<f32>,
        sample_slots: usize,
        ports: [usize; 2],
        moved: &[Option<usize>],
    ) -> Result<(), String> {
        let to = |param: usize| moved.get(param).copied().flatten();
        let now = |target: ParamRef| match target.module == id {
            true => Some(ParamRef { module: id, param: to(target.param)? }),
            false => Some(target),
        };
        self.change_module(id, |module| {
            module.kind = kind.into();
            module.params = params;
            module.samples.resize(sample_slots, None);
            module.small = module.small.iter().filter_map(|param| to(*param)).collect();
            let beats = std::mem::take(&mut module.beats).into_iter();
            module.beats = beats.filter_map(|(param, beats)| Some((to(param)?, beats))).collect();
        })?;

        // A control link goes to a setting. A link of sound or of notes goes to a port.
        for link in self.doc.links.clone().iter().filter(|link| link.from == id || link.to == id) {
            let moves_a_setting = link.kind == LinkKind::Control && link.to == id;
            let port = match moves_a_setting {
                true => to(link.to_port),
                false if link.to == id && link.to_port >= ports[0] => None,
                false if link.from == id && link.from_port >= ports[1] => None,
                false => continue,
            };
            match port {
                Some(port) => self.change_link(link.id, |link| link.to_port = port)?,
                None => self.remove_link(link.id)?,
            }
        }
        for track in self.doc.automation.clone().iter().filter(|track| track.module == id) {
            match to(track.line.param) {
                Some(param) => {
                    let line = Line { param, points: track.line.points.clone() };
                    self.apply(Op::PutAutomation {
                        track: Arc::new(Automation { line, ..Automation::clone(track) }),
                        at: 0,
                    })?
                }
                None => self.remove_automation(track.id)?,
            }
        }
        // The columns of any pattern that set it, and the lines of its own patterns.
        let points = |pattern: &Pattern| {
            pattern.columns.iter().any(|column| column.module == id)
                || pattern.module == id && !pattern.lines.is_empty()
        };
        let patterns: Vec<Id> = self.doc.patterns.iter().filter(|p| points(p)).map(|p| p.id).collect();
        for pattern in patterns {
            self.change_pattern(pattern, |pattern| {
                let columns = std::mem::take(&mut pattern.columns).into_iter();
                let moved = |column: ParamColumn| match column.module == id {
                    true => Some(ParamColumn { param: to(column.param)?, ..column }),
                    false => Some(column),
                };
                pattern.columns = columns.filter_map(moved).collect();
                if pattern.module == id {
                    let lines = std::mem::take(&mut pattern.lines).into_iter();
                    pattern.lines = lines.filter_map(|line| Some(Line { param: to(line.param)?, ..line })).collect();
                }
            })?;
        }
        // The knobs on the boxes of groups, the tags for the controller editor, the
        // controllers, and what the MIDI hardware learned.
        let shows = |group: &&Group| group.shown.iter().any(|shown| shown.module == id);
        let groups: Vec<Id> = self.doc.groups.iter().filter(shows).map(|group| group.id).collect();
        for group in groups {
            self.change_group(group, |group| {
                group.shown = group.shown.iter().filter_map(|shown| now(*shown)).collect()
            })?;
        }
        if self.doc.tagged.iter().any(|tag| tag.module == id) {
            self.set_tagged(self.doc.tagged.iter().filter_map(|tag| now(*tag)).collect())?;
        }
        let uses = |controller: &Controller| controller.kind.targets().iter().any(|target| target.module == id);
        let desks: Vec<Id> = self.doc.desks.iter().filter(|d| d.controllers.iter().any(uses)).map(|d| d.id).collect();
        for desk in desks {
            self.change_desk(desk, |desk| {
                let controllers = std::mem::take(&mut desk.controllers).into_iter();
                desk.controllers =
                    controllers.filter_map(|c| Some(Controller { kind: c.kind.clone().aimed(now)?, ..c })).collect();
            })?;
        }
        let learned = |link: &MidiLink| match link.target {
            MidiTarget::Param(target) => Some(MidiLink { target: MidiTarget::Param(now(target)?), ..*link }),
            MidiTarget::Controller { .. } => Some(*link),
        };
        if self.doc.midi.iter().any(|link| matches!(link.target, MidiTarget::Param(target) if target.module == id)) {
            self.set_midi(self.doc.midi.iter().filter_map(learned).collect())?;
        }
        // What recorded into a sample slot that it no longer has records into none.
        let lost = |m: &Module| m.records_into.is_some_and(|(into, slot)| into == id && slot >= sample_slots);
        let recorders: Vec<Id> = self.doc.modules.iter().filter(|m| lost(m)).map(|m| m.id).collect();
        for module in recorders {
            self.change_module(module, |module| module.records_into = None)?;
        }
        self.forget_what_is_gone()
    }

    /// Whose part a module plays. A ring, in which modules play the parts of each other, is
    /// refused.
    pub fn set_plays(&mut self, id: Id, plays: Plays) -> Result<(), String> {
        let (mut next, mut left) = (plays, self.doc.modules.len());
        while let Plays::Part(part) = next {
            // A ring is refused here when it is made. One that a file came with ends the walk.
            if part == id || left == 0 {
                return Err("that makes a ring: the modules play the parts of each other".into());
            }
            left -= 1;
            next = match (self.doc.module(part), self.doc.group(part)) {
                (Some(module), _) => module.plays,
                (_, Some(_)) => Plays::Own,
                _ => return Err(format!("there is no module or group {part}")),
            };
        }
        self.change_module(id, |module| module.plays = plays)
    }

    /// The pattern that a module or a group loops while the song plays in pattern mode.
    pub fn set_looped(&mut self, part: Id, pattern: Option<Id>) -> Result<(), String> {
        match self.doc.group(part) {
            Some(_) => self.change_group(part, |group| group.pattern = pattern),
            None => self.change_module(part, |module| module.pattern = pattern),
        }
    }

    /// Moves a pattern with its variations to the part of another module or group, and the
    /// blocks of the song that play them to the lane of that part. Refused if a block there
    /// is in the way, or if it has lines: those are for the settings of its own module.
    pub fn move_pattern(&mut self, id: Id, to: Id) -> Result<(), String> {
        let pattern = self.doc.pattern(id).ok_or(format!("there is no pattern {id}"))?;
        let (original, from) = (pattern.base.unwrap_or(id), pattern.module);
        if from == to {
            return Ok(());
        }
        let moved: Vec<Arc<Pattern>> =
            self.doc.patterns.iter().filter(|p| p.id == original || p.base == Some(original)).cloned().collect();
        if moved.iter().any(|pattern| !pattern.lines.is_empty()) {
            return Err(LINES_STAY.into());
        }
        let ids: Vec<Id> = moved.iter().map(|pattern| pattern.id).collect();
        let blocks = |doc: &Document, of: Id| {
            doc.lanes.iter().find(|lane| lane.module == of).map_or(Vec::new(), |lane| lane.blocks.clone())
        };
        let (goes, stays): (Vec<Block>, Vec<Block>) =
            blocks(&self.doc, from).into_iter().partition(|block| ids.contains(&block.pattern));
        for pattern in moved {
            let tracks = self.for_players_of(to, &pattern.tracks);
            self.apply(Op::PutPattern {
                pattern: Arc::new(Pattern { module: to, tracks, ..Pattern::clone(&pattern) }),
                at: 0,
            })?;
        }
        if !goes.is_empty() {
            self.set_blocks(from, stays)?;
            let there = blocks(&self.doc, to);
            self.set_blocks(to, there.into_iter().chain(goes).collect())?;
        }
        // Each loops a pattern of its own part: what was left loops another that it has.
        if self.doc.looped(from).is_some_and(|looped| ids.contains(&looped)) {
            self.set_looped(from, self.doc.first_pattern(from))?;
        }
        if self.doc.looped(to).is_none() {
            self.set_looped(to, Some(id))?;
        }
        Ok(())
    }

    /// A pattern as a pattern of the part of another module or group, under a name.
    pub fn copy_pattern_to(&mut self, id: Id, to: Id, name: &str) -> Result<Id, String> {
        let copy = self.copy_pattern(id, name)?;
        if self.doc.pattern(copy).is_some_and(|pattern| !pattern.lines.is_empty()) {
            return Err(LINES_STAY.into());
        }
        let tracks = self.doc.pattern(copy).map_or(Vec::new(), |pattern| self.for_players_of(to, &pattern.tracks));
        self.change_pattern(copy, |pattern| (pattern.module, pattern.tracks) = (to, tracks))?;
        if self.doc.looped(to).is_none() {
            self.set_looped(to, Some(copy))?;
        }
        Ok(copy)
    }

    /// Tracks as they go to another part: a track that is played by one module alone, which
    /// does not play that part, is played by all that do.
    fn for_players_of(&self, part: Id, tracks: &[Arc<Track>]) -> Vec<Arc<Track>> {
        let plays = |id: &Id| self.doc.part_of(*id) == Some(part);
        let here = |track: &Arc<Track>| match track.player {
            Some(id) if !plays(&id) => Arc::new(Track { player: None, ..Track::clone(track) }),
            _ => track.clone(),
        };
        tracks.iter().map(here).collect()
    }

    /// Puts these blocks on the lane of a module or of a group, in place of those it has.
    fn set_blocks(&mut self, part: Id, blocks: Vec<Block>) -> Result<(), String> {
        let lane = match self.doc.lanes.iter().find(|lane| lane.module == part) {
            Some(lane) => Lane { blocks, ..Lane::clone(lane) },
            None => Lane { id: self.new_id(), module: part, blocks, display: None },
        };
        self.put_lane(lane)
    }

    /// Moves every pattern of a part to another part, with the blocks in the song and the
    /// pattern that is looped. The blocks that the other part had go: they are those of a
    /// module that has played the part of another, and were not heard.
    pub fn move_part(&mut self, from: Id, to: Id) -> Result<(), String> {
        let looped = self.doc.looped(from);
        if self.doc.lanes.iter().any(|lane| lane.module == to) {
            self.set_blocks(to, Vec::new())?;
        }
        let of_from = |p: &&Arc<Pattern>| p.module == from && p.base.is_none();
        let patterns: Vec<Id> = self.doc.patterns.iter().filter(of_from).map(|pattern| pattern.id).collect();
        for pattern in patterns {
            self.move_pattern(pattern, to)?;
        }
        if let Some(looped) = looped {
            self.set_looped(to, Some(looped))?;
        }
        Ok(())
    }

    /// A group is to go: its patterns go to the first module that plays them, and the other
    /// modules that play them play the part of that one. With nothing to play them, they go.
    fn give_up_part(&mut self, group: Id) -> Result<(), String> {
        let playing: Vec<Id> =
            self.doc.modules.iter().filter(|m| m.plays == Plays::Part(group)).map(|m| m.id).collect();
        // A module with no patterns of its own comes before one that has some.
        let first = playing.iter().find(|id| self.doc.first_pattern(**id).is_none()).or(playing.first()).copied();
        for &module in &playing {
            let plays = first.filter(|first| *first != module).map_or(Plays::Own, Plays::Part);
            self.change_module(module, |module| module.plays = plays)?;
        }
        if let Some(first) = first {
            return self.move_part(group, first);
        }
        let of_group = |p: &&Arc<Pattern>| p.module == group && p.base.is_none();
        let patterns: Vec<Id> = self.doc.patterns.iter().filter(of_group).map(|pattern| pattern.id).collect();
        patterns.into_iter().try_for_each(|pattern| self.remove_pattern(pattern))
    }

    /// Takes away the lanes of groups that are gone.
    fn tidy_lanes(&mut self) -> Result<(), String> {
        let doc = &self.doc;
        let there = |id: Id| doc.module(id).is_some() || doc.group(id).is_some() || doc.desk(id).is_some();
        let gone: Vec<Id> = doc.lanes.iter().filter(|lane| !there(lane.module)).map(|lane| lane.id).collect();
        gone.into_iter().try_for_each(|lane| self.apply(Op::RemoveLane(lane)))
    }

    /// Makes a group of these modules and groups, which must all be in the same group, or
    /// all in none. The new group goes inside that one, open.
    pub fn add_group(&mut self, name: &str, inside: &[Id]) -> Result<Id, String> {
        let doc = &self.doc;
        let around = |id: &Id| match (doc.module(*id), doc.group(*id)) {
            (Some(module), _) => Ok(module.group),
            (_, Some(group)) => Ok(group.parent),
            _ => Err(format!("there is no module or group {id}")),
        };
        let around = inside.iter().map(around).collect::<Result<Vec<_>, _>>()?;
        let parent = *around.first().ok_or("a group needs something in it")?;
        if around.iter().any(|other| *other != parent) {
            return Err("what goes into a group must be in the same group to start with".into());
        }
        let modules: Vec<Id> = inside.iter().copied().filter(|id| doc.module(*id).is_some()).collect();
        let pos = match (doc.module(inside[0]), doc.group(inside[0])) {
            (Some(module), _) => module.pos,
            (_, Some(group)) => group.pos,
            _ => [0.0; 2],
        };
        let id = self.new_id();
        let mut groups = self.doc.groups.clone();
        groups.iter_mut().filter(|group| inside.contains(&group.id)).for_each(|group| group.parent = Some(id));
        groups.push(Group { id, name: name.into(), parent, pos, ..Group::default() });
        self.apply(Op::SetGroups(groups))?;
        for module in modules {
            self.change_module(module, |module| module.group = Some(id))?;
        }
        self.close_groups()?;
        Ok(id)
    }

    /// Puts right what a group takes for granted: it has an output of its own, and no sound
    /// goes from inside it to the outside but through that. A sound link that leaves a group
    /// by itself is led to the output of the group, as it is, and the output is linked to
    /// where it went. A link from outside to the output of a group goes on to where the
    /// output goes. Links of notes and of knobs are left as they are.
    pub fn close_groups(&mut self) -> Result<(), String> {
        let without: Vec<Id> = self.doc.groups.iter().map(|g| g.id).filter(|g| self.doc.out_of(*g).is_none()).collect();
        for group in without {
            let inside: Vec<[f32; 2]> = self.doc.members(group).map(|module| module.pos).collect();
            let right = inside.iter().map(|pos| pos[0]).fold(f32::MIN, f32::max);
            let top = inside.iter().map(|pos| pos[1]).fold(f32::MAX, f32::min);
            let pos = if inside.is_empty() {
                self.doc.group(group).map_or([0.0; 2], |g| g.pos)
            } else {
                [right + OUT_AWAY, top]
            };
            let out = self.add_module(GROUP_OUT, "Out", Vec::new(), 0, pos);
            self.change_module(out, |module| module.group = Some(group))?;
        }
        // Each step leads a link one group further out, so this ends. The count is for a
        // document that is broken in a way nobody thought of.
        for _ in 0..(self.doc.links.len() + 1) * (self.doc.groups.len() + 1) * 4 {
            let doc = &self.doc;
            let wrong = |link: &&Arc<Link>| {
                link.kind == LinkKind::Audio && doc.link_refused(LinkKind::Audio, link.from, link.to).is_some()
            };
            // First a link from an output back into its group: what fed the output is led on
            // before anything new is led to the output. Then a link with nothing on it: of two
            // links of a module, that is the one to lead to the output as it is.
            let later = |link: &&Arc<Link>| {
                let back = doc.group_with_out(link.from).is_some_and(|group| doc.groups_of(link.to).contains(&group));
                (!back, link.gate.is_some() || link.dynamics.is_some())
            };
            let Some(link) = doc.links.iter().filter(wrong).min_by_key(later).cloned() else { return Ok(()) };
            self.apply(Op::RemoveLink(link.id))?;
            let sound = |l: &&Arc<Link>| l.kind == LinkKind::Audio;
            let back_inside =
                self.doc.group_with_out(link.from).filter(|group| self.doc.groups_of(link.to).contains(group));
            let ways: Vec<Link> = match (self.doc.group_with_out(link.to).is_some(), back_inside) {
                // From outside to the output of a group: on to where the output goes.
                (true, _) => {
                    let goes_on = |on: &&Arc<Link>| on.kind == LinkKind::Audio && on.from == link.to;
                    self.doc.links.iter().filter(goes_on).map(|on| joined(&link, on)).collect()
                }
                // From the output of a group to a module that is in the group now: what went
                // to the output goes to that module. If the output went nowhere else, it goes
                // only there.
                (false, Some(_)) => {
                    let into: Vec<Arc<Link>> =
                        self.doc.links.iter().filter(sound).filter(|l| l.to == link.from).cloned().collect();
                    if !self.doc.links.iter().filter(sound).any(|l| l.from == link.from) {
                        into.iter().try_for_each(|feeds| self.apply(Op::RemoveLink(feeds.id)))?;
                    }
                    into.iter().filter(|feeds| feeds.from != link.to).map(|feeds| joined(feeds, &link)).collect()
                }
                // Out of a group: to the output of the group, and from there on.
                (false, None) => {
                    let group = self.doc.closed_in(link.from).ok_or("a link that is wrong for no reason")?;
                    let out = self.doc.out_of(group).ok_or("a group with no output")?;
                    let there = |l: &&Arc<Link>| {
                        l.kind == LinkKind::Audio && (l.from, l.from_port, l.to) == (link.from, link.from_port, out)
                    };
                    match self.doc.links.iter().find(there) {
                        None => {
                            vec![
                                Link { to: out, to_port: 0, ..Link::clone(&link) },
                                Link { from: out, from_port: 0, ..plain(&link) },
                            ]
                        }
                        // It goes to the output already, as another of its links said. This one
                        // goes on from the output with what it has that the other has not.
                        Some(first) => {
                            let apart = first.volume > SILENT && link.volume > SILENT;
                            vec![Link {
                                from: out,
                                from_port: 0,
                                volume: if apart { link.volume - first.volume } else { link.volume },
                                pan: (link.pan - first.pan).clamp(-1.0, 1.0),
                                gate: link.gate.filter(|_| first.gate.is_none()),
                                dynamics: link.dynamics.filter(|_| first.dynamics.is_none()),
                                ..Link::clone(&link)
                            }]
                        }
                    }
                }
            };
            for way in ways {
                let same = |l: &Arc<Link>| {
                    l.kind == LinkKind::Audio
                        && (l.from, l.from_port, l.to, l.to_port) == (way.from, way.from_port, way.to, way.to_port)
                };
                if !self.doc.links.iter().any(same) {
                    let (id, at) = (self.new_id(), self.doc.links.len());
                    self.apply(Op::PutLink { link: Arc::new(Link { id, ..way }), at })?;
                }
            }
        }
        Err("the links of the groups cannot be put right".into())
    }

    pub fn change_group(&mut self, id: Id, change: impl FnOnce(&mut Group)) -> Result<(), String> {
        let mut groups = self.doc.groups.clone();
        change(groups.iter_mut().find(|group| group.id == id).ok_or(format!("there is no group {id}"))?);
        self.apply(Op::SetGroups(groups))
    }

    /// Takes the group away. What was in it stays, in the group this one was in. The patterns
    /// of the group go to the first module that plays them.
    pub fn remove_group(&mut self, id: Id) -> Result<(), String> {
        let parent = self.doc.group(id).ok_or(format!("there is no group {id}"))?.parent;
        self.give_up_part(id)?;
        // What went to the output of the group goes straight to where the output went.
        let out = self.doc.out_of(id);
        let sound = |link: &&Arc<Link>| link.kind == LinkKind::Audio;
        let into: Vec<Arc<Link>> = self.doc.links.iter().filter(sound).filter(|l| Some(l.to) == out).cloned().collect();
        let onward: Vec<Arc<Link>> =
            self.doc.links.iter().filter(sound).filter(|l| Some(l.from) == out).cloned().collect();
        if let Some(out) = out {
            self.take_module_away(out)?;
        }
        let modules: Vec<Id> = self.doc.modules.iter().filter(|m| m.group == Some(id)).map(|m| m.id).collect();
        for module in modules {
            self.change_module(module, |module| module.group = parent)?;
        }
        let mut groups = self.doc.groups.clone();
        groups.retain(|group| group.id != id);
        groups.iter_mut().filter(|group| group.parent == Some(id)).for_each(|group| group.parent = parent);
        self.apply(Op::SetGroups(groups))?;
        for (first, second) in into.iter().flat_map(|first| onward.iter().map(move |second| (first, second))) {
            let (id, at) = (self.new_id(), self.doc.links.len());
            self.apply(Op::PutLink { link: Arc::new(Link { id, ..joined(first, second) }), at })?;
        }
        self.tidy_lanes()
    }

    /// Puts a module or a group into a group, or takes it out of every group. A module that
    /// played the part of a group it is not in any more plays its own again. If nothing else
    /// plays that part, the patterns go with what was taken out.
    pub fn move_to_group(&mut self, id: Id, group: Option<Id>) -> Result<(), String> {
        if group.is_some_and(|group| self.doc.group(group).is_none()) {
            return Err("there is no such group".into());
        }
        if group.is_some_and(|group| self.doc.groups_of(group).contains(&id)) {
            return Err("a group cannot go into itself".into());
        }
        if self.doc.group_with_out(id).is_some() {
            return Err("The output of a group stays in its group".into());
        }
        let is_group = self.doc.group(id).is_some();
        let modules = if is_group { self.doc.members(id).map(|module| module.id).collect() } else { vec![id] };
        let around: Vec<(Id, Vec<Id>)> = modules.iter().map(|id| (*id, self.doc.groups_of(*id))).collect();
        match is_group {
            true => self.change_group(id, |moved| moved.parent = group)?,
            false => self.change_module(id, |module| module.group = group)?,
        }
        for (module, around) in around {
            let Some(Plays::Part(part)) = self.doc.module(module).map(|module| module.plays) else { continue };
            if !around.contains(&part) || self.doc.groups_of(module).contains(&part) {
                continue;
            }
            let mut others = self.doc.modules.iter().filter(|other| !modules.contains(&other.id));
            match others.any(|other| other.plays == Plays::Part(part)) {
                true => self.change_module(module, |module| module.plays = Plays::Own)?,
                false => self.give_up_part(part)?,
            }
        }
        self.close_groups()?;
        self.tidy_groups()
    }

    /// After a module has gone or moved: no group shows a setting of a module that is not
    /// inside it, and a group with nothing left in it goes too.
    fn tidy_groups(&mut self) -> Result<(), String> {
        let doc = &self.doc;
        let mut groups = doc.groups.clone();
        for group in &mut groups {
            group.shown.retain(|shown| doc.groups_of(shown.module).contains(&group.id));
        }
        let empty = |groups: &[Group]| {
            let holds = |id: Id| {
                doc.modules.iter().any(|m| m.group == Some(id) && m.kind != GROUP_OUT)
                    || groups.iter().any(|g| g.parent == Some(id))
            };
            groups.iter().position(|group| !holds(group.id))
        };
        let mut gone = Vec::new();
        while let Some(at) = empty(&groups) {
            gone.push(groups.remove(at).id);
        }
        if groups == doc.groups {
            return Ok(());
        }
        // The output of a group goes with it.
        let outs: Vec<Id> = gone.iter().filter_map(|group| doc.out_of(*group)).collect();
        gone.into_iter().try_for_each(|group| self.give_up_part(group))?;
        outs.into_iter().try_for_each(|out| self.take_module_away(out))?;
        self.apply(Op::SetGroups(groups))?;
        self.tidy_lanes()
    }

    /// The controls of MIDI hardware that were learned, and what each moves.
    pub fn set_midi(&mut self, midi: Vec<MidiLink>) -> Result<(), String> {
        self.apply(Op::SetMidi(midi))
    }

    /// Takes out the MIDI controls that were learned for what is no longer there.
    fn forget_what_is_gone(&mut self) -> Result<(), String> {
        let doc = &self.doc;
        let there = |link: &MidiLink| match link.target {
            MidiTarget::Controller { id, .. } => doc.controller(id).is_some(),
            MidiTarget::Param(target) => doc.module(target.module).is_some(),
        };
        if doc.midi.iter().all(there) {
            return Ok(());
        }
        self.set_midi(doc.midi.iter().filter(|link| there(link)).copied().collect())
    }

    pub fn set_tagged(&mut self, tagged: Vec<ParamRef>) -> Result<(), String> {
        self.apply(Op::SetTagged(tagged))
    }

    /// The words that were put right, and the sounds of each.
    pub fn set_said(&mut self, said: BTreeMap<String, String>) -> Result<(), String> {
        self.apply(Op::SetSaid(said))
    }

    /// A new view of the controller editor, with nothing on it.
    pub fn add_desk(&mut self, name: &str) -> Id {
        let id = self.new_id();
        let desk = Desk { id, name: name.into(), controllers: Vec::new() };
        let at = self.doc.desks.len();
        self.apply(Op::PutDesk { desk: Arc::new(desk), at }).unwrap();
        id
    }

    pub fn change_desk(&mut self, id: Id, change: impl FnOnce(&mut Desk)) -> Result<(), String> {
        let mut desk = Desk::clone(self.doc.desk(id).ok_or(format!("there is no view {id}"))?);
        change(&mut desk);
        self.apply(Op::PutDesk { desk: Arc::new(desk), at: 0 })
    }

    /// Takes the columns for a module or for a controller out of every pattern.
    fn remove_columns_for(&mut self, id: Id) -> Result<(), String> {
        let pointing: Vec<Id> =
            self.doc.patterns.iter().filter(|p| p.columns.iter().any(|c| c.module == id)).map(|p| p.id).collect();
        for pattern in pointing {
            self.change_pattern(pattern, |pattern| pattern.columns.retain(|column| column.module != id))?;
        }
        Ok(())
    }

    /// Removes a view, with its lane in the song and the patterns of moves recorded on it.
    pub fn remove_desk(&mut self, id: Id) -> Result<(), String> {
        let lanes: Vec<Id> = self.doc.lanes.iter().filter(|l| l.module == id).map(|l| l.id).collect();
        let patterns: Vec<Id> = self.doc.patterns.iter().filter(|p| p.module == id).map(|p| p.id).collect();
        for lane in lanes {
            self.apply(Op::RemoveLane(lane))?;
        }
        for pattern in patterns {
            self.apply(Op::RemovePattern(pattern))?;
        }
        self.apply(Op::RemoveDesk(id))?;
        self.forget_what_is_gone()
    }

    /// Takes a controller off its view, and its column out of the patterns of recorded moves.
    pub fn remove_controller(&mut self, desk: Id, id: Id) -> Result<(), String> {
        self.change_desk(desk, |desk| desk.controllers.retain(|controller| controller.id != id))?;
        self.remove_columns_for(id)?;
        self.forget_what_is_gone()
    }

    pub fn add_controller(
        &mut self,
        desk: Id,
        name: &str,
        pos: [f32; 2],
        size: [f32; 2],
        kind: ControllerKind,
    ) -> Result<Id, String> {
        let id = self.new_id();
        let controller = Controller { id, name: name.into(), pos, size, kind };
        self.change_desk(desk, |desk| desk.controllers.push(controller))?;
        Ok(id)
    }

    pub fn change_controller(&mut self, desk: Id, id: Id, change: impl FnOnce(&mut Controller)) -> Result<(), String> {
        self.change_desk(desk, |desk| {
            if let Some(controller) = desk.controllers.iter_mut().find(|controller| controller.id == id) {
                change(controller);
            }
        })
    }

    /// A second link between the same two ports is refused.
    pub fn add_link(&mut self, kind: LinkKind, from: (Id, usize), to: (Id, usize)) -> Result<Id, String> {
        for module in [from.0, to.0] {
            self.doc.module(module).ok_or(format!("there is no module {module}"))?;
        }
        // An input and a parameter of a module may have the same number.
        let same = |l: &Arc<Link>| (l.kind, l.from, l.from_port, l.to, l.to_port) == (kind, from.0, from.1, to.0, to.1);
        if self.doc.links.iter().any(same) {
            return Err("these two are already linked".into());
        }
        if let Some(why) = self.doc.link_refused(kind, from.0, to.0) {
            return Err(why);
        }
        let id = self.new_id();
        let (pan, muted, gate, dynamics) = (0.0, false, None, None);
        let link = Link {
            id,
            kind,
            from: from.0,
            from_port: from.1,
            to: to.0,
            to_port: to.1,
            volume: 0.0,
            pan,
            muted,
            gate,
            dynamics,
            control: None,
        };
        let at = self.doc.links.len();
        self.apply(Op::PutLink { link: Arc::new(link), at })?;
        Ok(id)
    }

    pub fn set_link_volume(&mut self, id: Id, volume: f32) -> Result<(), String> {
        self.change_link(id, |link| link.volume = volume)
    }

    pub fn change_link(&mut self, id: Id, change: impl FnOnce(&mut Link)) -> Result<(), String> {
        let mut link = Link::clone(self.doc.link(id).ok_or(format!("there is no link {id}"))?);
        change(&mut link);
        self.apply(Op::PutLink { link: Arc::new(link), at: 0 })
    }

    pub fn remove_link(&mut self, id: Id) -> Result<(), String> {
        self.apply(Op::RemoveLink(id))
    }

    /// An empty pattern in 4/4 for a module or a group.
    pub fn add_pattern(
        &mut self,
        module: Id,
        name: &str,
        rows: u32,
        rows_per_beat: u32,
        tracks: usize,
    ) -> Result<Id, String> {
        // A pattern of recorded moves belongs to a view of the controller editor.
        let there = self.doc.module(module).is_some() || self.doc.group(module).is_some();
        if !there && self.doc.desk(module).is_none() {
            return Err(format!("there is no module {module}"));
        }
        let id = self.new_id();
        let pattern = Pattern {
            id,
            module,
            name: name.into(),
            rows,
            rows_per_beat,
            time_signature: (4, 4),
            swing: None,
            tracks: (0..tracks).map(|_| Arc::new(Track::default())).collect(),
            columns: Vec::new(),
            lines: Vec::new(),
            follow: Follow::default(),
            base: None,
            number: 0,
            fit: None,
            more_effects: 0,
        };
        let at = self.doc.patterns.len();
        self.apply(Op::PutPattern { pattern: Arc::new(pattern), at })?;
        Ok(id)
    }

    /// A pattern of its own with everything the other has, under another name.
    pub fn copy_pattern(&mut self, id: Id, name: &str) -> Result<Id, String> {
        let pattern = self.doc.pattern(id).ok_or(format!("there is no pattern {id}"))?;
        // A copy of a variation is an ordinary pattern: every note of it is its own.
        let real = if pattern.base.is_some() { pattern.made_real() } else { Pattern::clone(pattern) };
        let copy = Pattern { id: self.doc.next_id, name: name.into(), ..real };
        let (id, at) = (self.new_id(), self.doc.patterns.len());
        self.apply(Op::PutPattern { pattern: Arc::new(copy), at })?;
        Ok(id)
    }

    /// A variation of a pattern: it starts as the pattern is, follows its original from
    /// then on, and keeps only what is changed in it. A variation of a variation is
    /// another variation of the same original, that starts with the same changes.
    pub fn add_variation(&mut self, of: Id) -> Result<Id, String> {
        let of = self.doc.pattern(of).ok_or(format!("there is no pattern {of}"))?;
        if !of.lines.is_empty() {
            return Err("lines that are drawn have no variations".into());
        }
        let original = of.base.unwrap_or(of.id);
        let number = self.doc.variations(original).map(|v| v.number).max().unwrap_or(1) + 1;
        let variation = Pattern { id: self.doc.next_id, base: Some(original), number, ..Pattern::clone(of) };
        let (id, at) = (self.new_id(), self.doc.patterns.len());
        self.apply(Op::PutPattern { pattern: Arc::new(variation), at })?;
        Ok(id)
    }

    /// Makes a variation an ordinary pattern under a name of its own, with every note of
    /// its original that it had made its own. It follows the original no longer.
    pub fn make_real(&mut self, id: Id, name: &str) -> Result<(), String> {
        let pattern = self.doc.pattern(id).ok_or(format!("there is no pattern {id}"))?;
        let real = Pattern { name: name.into(), ..pattern.made_real() };
        self.apply(Op::PutPattern { pattern: Arc::new(real), at: 0 })
    }

    /// Changes a pattern other than cell by cell. The settings of a variation are those of
    /// its original, so a change to a variation is made to its original, and every
    /// variation of an original follows it.
    pub fn change_pattern(&mut self, id: Id, change: impl FnOnce(&mut Pattern)) -> Result<(), String> {
        let asked = self.doc.pattern(id).ok_or(format!("there is no pattern {id}"))?;
        let old = self.doc.pattern(asked.base.unwrap_or(id)).ok_or("a variation has lost its original")?.clone();
        let mut pattern = Pattern::clone(&old);
        change(&mut pattern);
        let rows_per_beat = pattern.rows_per_beat;
        self.apply(Op::PutPattern { pattern: Arc::new(pattern), at: 0 })?;
        let variations: Vec<Arc<Pattern>> = self.doc.variations(old.id).cloned().collect();
        for variation in variations {
            // What it has overwritten keeps its time when the rows to the beat change.
            let own = match rows_per_beat == old.rows_per_beat {
                true => Pattern::clone(&variation),
                false => variation.overwrites().with_rows_per_beat(rows_per_beat).0,
            };
            let original = self.doc.pattern(old.id).expect("the original was put a moment ago");
            let follows = own.following(original);
            self.apply(Op::PutPattern { pattern: Arc::new(follows), at: 0 })?;
        }
        Ok(())
    }

    /// Gives the tracks of a pattern this many effect columns after the first, and those of
    /// its variations with it. The effects in a column that is taken away are lost.
    pub fn set_more_effects(&mut self, id: Id, more: u8) -> Result<(), String> {
        let asked = self.doc.pattern(id).ok_or(format!("there is no pattern {id}"))?;
        let original = asked.base.unwrap_or(id);
        let more = more.min(crate::MORE_EFFECTS as u8);
        let family: Vec<Arc<Pattern>> =
            self.doc.pattern(original).into_iter().chain(self.doc.variations(original)).cloned().collect();
        for of_family in family {
            let mut pattern = Pattern::clone(&of_family);
            pattern.more_effects = more;
            for track in &mut pattern.tracks {
                let gone = |cell: &Cell| cell.more[more as usize..].iter().any(Option::is_some);
                if track.cells.values().any(gone) {
                    let cells = &mut Arc::make_mut(track).cells;
                    cells.values_mut().for_each(|cell| cell.more[more as usize..].fill(None));
                    cells.retain(|_, cell| !cell.is_empty());
                }
            }
            self.apply(Op::PutPattern { pattern: Arc::new(pattern), at: 0 })?;
        }
        Ok(())
    }

    /// Puts a row in at `row` of a track (`by` is 1), or takes that row out (-1): what is
    /// below moves down or up, and what is pushed past the end of the pattern is lost. In
    /// an original, what its variations have overwritten moves with the rows.
    pub fn shift_rows(&mut self, id: Id, track: usize, row: u32, by: i32) -> Result<(), String> {
        let pattern = self.doc.pattern(id).ok_or(format!("there is no pattern {id}"))?.clone();
        let shifted = |of: &Pattern| {
            let cells = of.tracks.get(track).into_iter().flat_map(|track| &track.cells);
            let kept = cells.filter(|(at, _)| by > 0 || **at != row);
            let moved = kept.map(|(at, cell)| (if *at >= row { at.saturating_add_signed(by) } else { *at }, *cell));
            moved.filter(|(at, _)| *at < of.rows).collect::<BTreeMap<u32, Cell>>()
        };
        if pattern.tracks.get(track).is_none() {
            return Err(format!("pattern {id} has no track {track}"));
        }
        if pattern.base.is_some() {
            // In a variation every cell that is not as the original has it is an overwrite.
            let now = shifted(&pattern);
            let rows = pattern.tracks[track].cells.keys().chain(now.keys()).copied().collect::<Vec<u32>>();
            let cells = rows.into_iter().map(|at| (at, now.get(&at).copied().unwrap_or_default())).collect();
            return self.set_cells(id, track, cells);
        }
        let with = |of: &Pattern, cells: BTreeMap<u32, Cell>| {
            let mut tracks = of.tracks.clone();
            tracks[track] = Arc::new(Track { cells, player: tracks[track].player });
            Pattern { tracks, ..of.clone() }
        };
        let original = with(&pattern, shifted(&pattern));
        let variations: Vec<Arc<Pattern>> = self.doc.variations(id).cloned().collect();
        for variation in variations {
            let own = variation.overwrites();
            let follows = with(&own, shifted(&own)).following(&original);
            self.apply(Op::PutPattern { pattern: Arc::new(follows), at: 0 })?;
        }
        self.apply(Op::PutPattern { pattern: Arc::new(original), at: 0 })
    }

    /// Takes the pattern away, with the blocks of the song that play it. A module that was
    /// playing it plays nothing.
    ///
    /// A variation that is taken away leaves its original in its place: in the blocks that
    /// played it, and for the module. An original takes its variations with it.
    pub fn remove_pattern(&mut self, id: Id) -> Result<(), String> {
        let original = self.doc.pattern(id).and_then(|pattern| pattern.base);
        let variations: Vec<Id> = self.doc.variations(id).map(|v| v.id).collect();
        for variation in variations {
            self.remove_pattern_alone(variation, None)?;
        }
        self.remove_pattern_alone(id, original)
    }

    /// Takes one pattern away. What played it plays `instead`, or nothing.
    fn remove_pattern_alone(&mut self, id: Id, instead: Option<Id>) -> Result<(), String> {
        // A block that had a variation in its order plays the original at that turn. The
        // order says so, and a later variation that gets the number is not played unasked.
        if let Some((original, number)) = self.doc.pattern(id).and_then(|p| Some((p.base?, p.number))) {
            let of_it = |p: &Arc<Pattern>| p.id == original || p.base == Some(original);
            let named = |b: &&Block| b.order().iter().any(|turn| *turn as u32 == number);
            let blocks = self.doc.lanes.iter().flat_map(|lane| &lane.blocks).filter(named);
            let blocks: Vec<Id> =
                blocks.filter(|b| self.doc.pattern(b.pattern).is_some_and(of_it)).map(|b| b.id).collect();
            for block in blocks {
                let original = |b: &mut Block| b.order.iter_mut().filter(|t| **t as u32 == number).for_each(|t| *t = 1);
                self.change_block(block, original)?;
            }
        }
        let playing: Vec<Id> = self.doc.modules.iter().filter(|m| m.pattern == Some(id)).map(|m| m.id).collect();
        for module in playing {
            self.change_module(module, |m| m.pattern = instead)?;
        }
        let playing: Vec<Id> = self.doc.groups.iter().filter(|g| g.pattern == Some(id)).map(|g| g.id).collect();
        for group in playing {
            self.change_group(group, |group| group.pattern = instead)?;
        }
        let lanes: Vec<Arc<Lane>> =
            self.doc.lanes.iter().filter(|l| l.blocks.iter().any(|b| b.pattern == id)).cloned().collect();
        for lane in lanes {
            let kept = lane.blocks.iter().filter(|b| b.pattern != id || instead.is_some());
            let blocks =
                kept.map(|b| Block { pattern: if b.pattern == id { instead.unwrap_or(id) } else { b.pattern }, ..*b });
            self.put_lane(Lane { blocks: blocks.collect(), ..Lane::clone(&lane) })?;
        }
        if let Some(instead) = instead {
            self.change_launcher(|launcher| {
                let slots = launcher.scenes.iter_mut().flat_map(|scene| scene.slots.values_mut());
                slots.filter(|slot| slot.pattern == id).for_each(|slot| slot.pattern = instead);
            })?;
        }
        self.apply(Op::RemovePattern(id))
    }

    pub fn set_keyboard(&mut self, zones: Vec<KeyZone>) -> Result<(), String> {
        if zones == self.doc.keyboard {
            return Ok(());
        }
        self.apply(Op::SetKeyboard(zones))
    }

    pub fn change_launcher(&mut self, change: impl FnOnce(&mut Launcher)) -> Result<(), String> {
        let mut launcher = self.doc.launcher.clone();
        change(&mut launcher);
        if launcher == self.doc.launcher {
            return Ok(());
        }
        self.apply(Op::SetLauncher(launcher))
    }

    pub fn change_scene(&mut self, id: Id, change: impl FnOnce(&mut Scene)) -> Result<(), String> {
        self.doc.launcher.scene(id).ok_or(format!("there is no scene {id}"))?;
        self.change_launcher(|launcher| change(launcher.scenes.iter_mut().find(|scene| scene.id == id).unwrap()))
    }

    /// A new scene with nothing in it, after the others.
    pub fn add_scene(&mut self, name: &str) -> Id {
        let id = self.new_id();
        let scene = Scene { id, name: name.into(), slots: BTreeMap::new() };
        self.change_launcher(|launcher| launcher.scenes.push(scene)).unwrap();
        id
    }

    /// Puts a pattern in the slot of its own lane.
    pub fn put_in_slot(&mut self, scene: Id, slot: Slot) -> Result<(), String> {
        let part = self.doc.pattern(slot.pattern).ok_or(format!("there is no pattern {}", slot.pattern))?.module;
        self.change_scene(scene, |scene| _ = scene.slots.insert(part, slot))
    }

    /// Puts a lane in place of the one with the same id, with its blocks in the order they
    /// play. Blocks that overlap are refused.
    fn put_lane(&mut self, mut lane: Lane) -> Result<(), String> {
        lane.blocks.sort_by_key(|b| b.start);
        if lane.blocks.iter().any(|b| b.start < 0 || b.length <= 0) {
            return Err("a block starts at or after the start of the song, and lasts some time".into());
        }
        if lane.blocks.windows(2).any(|pair| pair[0].end() > pair[1].start) {
            return Err("there is another block in the way".into());
        }
        if self.doc.lanes.iter().any(|old| **old == lane) {
            return Ok(());
        }
        let at = self.doc.lanes.len();
        self.apply(Op::PutLane { lane: Arc::new(lane), at })
    }

    /// Puts a block that plays a pattern on the lane of the pattern's module. The module gets
    /// a lane if it has none.
    pub fn add_block(&mut self, pattern: Id, start: Tick, length: Tick) -> Result<Id, String> {
        let module = self.doc.pattern(pattern).ok_or(format!("there is no pattern {pattern}"))?.module;
        let mut lane = match self.doc.lanes.iter().find(|l| l.module == module) {
            Some(lane) => Lane::clone(lane),
            None => Lane { id: self.new_id(), module, blocks: Vec::new(), display: None },
        };
        let id = self.new_id();
        lane.blocks.push(Block { id, pattern, start, length, offset: 0, order: [0; MOST_IN_ORDER], restart: 0 });
        self.put_lane(lane)?;
        Ok(id)
    }

    /// As `add_block` for each of these blocks of the patterns of one module, as one change of
    /// its lane. Each is a pattern, where the block starts and how long it is.
    pub fn add_blocks(&mut self, module: Id, added: &[(Id, Tick, Tick)]) -> Result<(), String> {
        if added.is_empty() {
            return Ok(());
        }
        let mut lane = match self.doc.lanes.iter().find(|l| l.module == module) {
            Some(lane) => Lane::clone(lane),
            None => Lane { id: self.new_id(), module, blocks: Vec::new(), display: None },
        };
        for &(pattern, start, length) in added {
            let id = self.new_id();
            lane.blocks.push(Block { id, pattern, start, length, offset: 0, order: [0; MOST_IN_ORDER], restart: 0 });
        }
        self.put_lane(lane)
    }

    /// Empties a stretch of a lane. A block that is there in part keeps the rest of itself.
    pub fn clear_lane(&mut self, module: Id, start: Tick, end: Tick) -> Result<(), String> {
        let Some(mut lane) = self.doc.lanes.iter().find(|lane| lane.module == module).map(|lane| Lane::clone(lane))
        else {
            return Ok(());
        };
        for block in std::mem::take(&mut lane.blocks) {
            if block.end() <= start || block.start >= end {
                lane.blocks.push(block);
                continue;
            }
            let before = block.start < start;
            if before {
                lane.blocks.push(Block { length: start - block.start, ..block });
            }
            if block.end() > end {
                let id = if before { self.new_id() } else { block.id };
                let offset = block.offset + end - block.start;
                lane.blocks.push(Block { id, start: end, length: block.end() - end, offset, ..block });
            }
        }
        self.put_lane(lane)
    }

    pub fn change_block(&mut self, id: Id, change: impl FnOnce(&mut Block)) -> Result<(), String> {
        let mut lane = Lane::clone(self.doc.block(id).ok_or(format!("there is no block {id}"))?.0);
        change(lane.blocks.iter_mut().find(|b| b.id == id).expect("the block is on the lane it was found on"));
        self.put_lane(lane)
    }

    pub fn remove_block(&mut self, id: Id) -> Result<(), String> {
        let mut lane = Lane::clone(self.doc.block(id).ok_or(format!("there is no block {id}"))?.0);
        lane.blocks.retain(|b| b.id != id);
        self.put_lane(lane)
    }

    /// An automation track for a setting of a module, with these corners. The setting has
    /// none yet.
    pub fn add_automation(&mut self, module: Id, param: usize, points: Vec<(Tick, f32)>) -> Result<Id, String> {
        self.doc.module(module).ok_or(format!("there is no module {module}"))?;
        if self.doc.automation_of(module, param).is_some() {
            return Err("this setting has an automation track already".into());
        }
        if points.is_empty() {
            return Err("an automation track has a corner at least".into());
        }
        let (id, at) = (self.new_id(), self.doc.automation.len());
        let track = Automation { id, module, line: Line { param, points: Vec::new() } };
        self.apply(Op::PutAutomation { track: Arc::new(track), at })?;
        self.set_automation(id, points)?;
        Ok(id)
    }

    /// Gives an automation track these corners, put in the order of the song. Each is at or
    /// after the start of the song and between the bottom and the top of the knob, and of two
    /// at one place the later one is kept.
    pub fn set_automation(&mut self, id: Id, mut points: Vec<(Tick, f32)>) -> Result<(), String> {
        let track =
            self.doc.automation.iter().find(|t| t.id == id).ok_or(format!("there is no automation track {id}"))?;
        if points.is_empty() {
            return Err("an automation track has a corner at least".into());
        }
        points.iter_mut().for_each(|corner| *corner = (corner.0.max(0), corner.1.clamp(0.0, 1.0)));
        points.sort_by_key(|corner| corner.0);
        points.reverse();
        points.dedup_by_key(|corner| corner.0);
        points.reverse();
        if points == track.line.points {
            return Ok(());
        }
        let line = Line { param: track.line.param, points };
        self.apply(Op::PutAutomation { track: Arc::new(Automation { line, ..Automation::clone(track) }), at: 0 })
    }

    pub fn remove_automation(&mut self, id: Id) -> Result<(), String> {
        self.apply(Op::RemoveAutomation(id))
    }

    /// Empties the song: every block of every lane goes, and every automation track. The
    /// patterns stay, and so do the chords, the markers and the changes of tempo.
    pub fn clear_song(&mut self) -> Result<(), String> {
        for lane in self.doc.lanes.clone().iter().filter(|lane| !lane.blocks.is_empty()) {
            self.put_lane(Lane { blocks: Vec::new(), ..Lane::clone(lane) })?;
        }
        let tracks: Vec<Id> = self.doc.automation.iter().map(|track| track.id).collect();
        tracks.into_iter().try_for_each(|track| self.remove_automation(track))
    }

    /// Sets rows of one track: an empty cell clears its row. In a variation, each part of
    /// a cell that is not as the original has it is an overwrite, and a cell that is as
    /// the original has it is no overwrite any more. The variations of an original have
    /// its new cells, but for the parts they have overwritten.
    pub fn set_cells(&mut self, pattern: Id, track: usize, cells: Vec<(u32, Cell)>) -> Result<(), String> {
        let cell_of = |of: &Pattern, row: u32| of.tracks.get(track).and_then(|t| t.cells.get(&row)).copied();
        let original = self.doc.pattern(pattern).and_then(|p| p.base).and_then(|id| self.doc.pattern(id)).cloned();
        if let Some(original) = original {
            let own = |(row, cell): (u32, Cell)| (row, cell.overwriting(cell_of(&original, row).unwrap_or_default()));
            return self.apply(Op::SetCells { pattern, track, cells: cells.into_iter().map(own).collect() });
        }
        let rows: Vec<u32> = cells.iter().map(|(row, _)| *row).collect();
        let cells = cells.into_iter().map(|(row, cell)| (row, Cell { over: 0, ..cell })).collect();
        self.apply(Op::SetCells { pattern, track, cells })?;
        let variations: Vec<Arc<Pattern>> = self.doc.variations(pattern).cloned().collect();
        for variation in variations {
            let original = self.doc.pattern(pattern).expect("its cells were set a moment ago");
            let follows = |row: &u32| {
                let own = cell_of(&variation, *row).unwrap_or_default();
                (*row, cell_of(original, *row).unwrap_or_default().with_overwrites(own))
            };
            let cells = rows.iter().map(follows).collect();
            self.apply(Op::SetCells { pattern: variation.id, track, cells })?;
        }
        Ok(())
    }

    /// The new document, and the step that goes into the history.
    pub fn finish(mut self, label: &str) -> (Document, HistoryStep) {
        if let Some(launcher) = self.doc.tidy_launcher() {
            self.apply(Op::SetLauncher(launcher)).unwrap();
        }
        let there = |zone: &&KeyZone| self.doc.module(zone.plays).is_some() || self.doc.group(zone.plays).is_some();
        let zones: Vec<KeyZone> = self.doc.keyboard.iter().filter(there).copied().collect();
        self.set_keyboard(zones).unwrap();
        // The button of a scene that has gone goes too.
        let gone = |doc: &Document, controller: &Controller| match controller.kind {
            ControllerKind::Launch { scene, .. } => doc.launcher.scene(scene).is_none(),
            _ => false,
        };
        let doc = self.doc.clone();
        for desk in doc.desks.iter().filter(|desk| desk.controllers.iter().any(|c| gone(&doc, c))) {
            self.change_desk(desk.id, |desk| desk.controllers.retain(|c| !gone(&doc, c))).unwrap();
        }
        (self.doc, HistoryStep { label: label.into(), at: 0, ops: self.ops, inverses: self.inverses })
    }
}

fn check_signature(beats: u32, unit: u32) -> Result<(), String> {
    if !(1..=32).contains(&beats) || ![1, 2, 4, 8, 16, 32].contains(&unit) {
        return Err(format!("{beats}/{unit} is not a time signature"));
    }
    Ok(())
}

/// What has been done, newest last, and what has been undone since.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct History {
    pub done: Vec<HistoryStep>,
    pub undone: Vec<HistoryStep>,
}

impl History {
    /// Adds a step. With `merge`, a step with the same label as the last one becomes part of
    /// it: this is how a drag ends up as one step.
    pub fn record(&mut self, step: HistoryStep, merge: bool) {
        if step.ops.is_empty() {
            return;
        }
        self.undone.clear();
        match self.done.last_mut() {
            Some(last) if merge && last.label == step.label => {
                last.at = step.at;
                last.ops.extend(step.ops);
                last.inverses.extend(step.inverses);
            }
            _ => self.done.push(step),
        }
    }

    /// The document with the last step taken back, or None when there is nothing to undo.
    pub fn undo(&mut self, doc: &Document) -> Option<Document> {
        let step = self.done.pop()?;
        let mut doc = doc.clone();
        for op in step.inverses.iter().rev() {
            doc.apply(op.clone()).expect("an undo step fits the document it was made from");
        }
        self.undone.push(step);
        Some(doc)
    }

    pub fn redo(&mut self, doc: &Document) -> Option<Document> {
        let step = self.undone.pop()?;
        let mut doc = doc.clone();
        for op in &step.ops {
            doc.apply(op.clone()).expect("a redo step fits the document it was made from");
        }
        self.done.push(step);
        Some(doc)
    }
}
