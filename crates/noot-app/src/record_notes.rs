//! Recording notes into the pattern in the editor while it plays round and round.

use crate::pattern::MAX_TRACKS;
use crate::{Action, App, row_ticks};
use noot_core::{TICKS_PER_BEAT, Tick};
use noot_doc::{Cell, Id, Note, Pattern, Track};
use noot_engine::Played;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// How notes are recorded.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NoteRecording {
    /// A bar of the metronome comes before the pattern starts.
    pub count_in: bool,
    /// A note played this many milliseconds before a row, or fewer, goes on that row. 0 for
    /// no such window.
    pub snap_ms: u32,
    /// Every note goes on the row nearest to it, and its timing is not kept.
    pub to_rows: bool,
    /// Each time round takes out what was there, in place of adding to it.
    pub replace: bool,
    /// Each time round goes into a pattern of its own: a take.
    pub takes: bool,
}

impl Default for NoteRecording {
    fn default() -> Self {
        Self { count_in: true, snap_ms: 20, to_rows: false, replace: false, takes: false }
    }
}

/// A recording of notes that is going on.
pub(crate) struct NoteTake {
    pub(crate) pattern: Id,
    /// The track the first note of a chord goes in: the one the cursor was in.
    track: usize,
    /// The keys that are down, each with the track its note was written in.
    held: Vec<(u32, usize)>,
    /// The time round that last took out what was there, where each time round replaces.
    cleared: Option<i64>,
    /// Notes that go on a row the pattern has yet to reach. Written before then, they would
    /// be heard twice.
    pub(crate) waiting: Vec<Played>,
    /// The pattern does not go round: no note-off goes on from its end to its start.
    pub(crate) once: bool,
    /// The pattern that was in the editor, where each time round is a take.
    original: Id,
    takes: usize,
}

impl NoteTake {
    pub(crate) fn new(pattern: Id, track: usize) -> Self {
        let (held, waiting) = (Vec::new(), Vec::new());
        Self { pattern, track, held, cleared: None, waiting, once: false, original: pattern, takes: 0 }
    }
}

impl App {
    /// True while what is played is recorded into the pattern in the editor.
    pub fn recording_notes(&self) -> bool {
        self.note_take.is_some()
    }

    /// The record button. In pattern mode it starts recording notes into the track at the
    /// cursor, or ends it. In song mode it records into the song.
    pub(crate) fn press_record(&mut self, from_the_start: bool) {
        if self.note_take.is_some() {
            return self.end_note_take();
        }
        if self.view.song_mode {
            return self.record_song(from_the_start);
        }
        let track = self.view.cursor.track;
        let Some(pattern) = self.pattern().filter(|p| track < p.tracks.len() && !self.draws_lines()) else {
            self.status = "To record notes, open a pattern and put the cursor in the track they are to go in".into();
            return;
        };
        let (beats, unit) = pattern.time_signature;
        let bar = TICKS_PER_BEAT * 4 * beats as Tick / unit.max(1) as Tick;
        self.note_take = Some(NoteTake::new(pattern.id, track));
        // Patterns that are playing go on playing, and recording starts where they are.
        if !self.playing || self.playing_song {
            // What was played until now is not of this recording.
            self.engine.played();
            self.play(if self.settings.recording.count_in { -bar } else { 0 });
        }
        self.status = "Recording what is played into the pattern. Record again, or stop, ends it".into();
    }

    /// Record in song mode. In the launcher it writes a new song, and asks first. In the
    /// timeline it switches record on and starts the song: at the cursor, or at the start of
    /// the part that goes round when the cursor is not in it. With `from_the_start` the song
    /// starts at the start of that part, or at its own start where no part goes round. A
    /// song that plays already is recorded from where it is. With record on, it switches
    /// record off, and the song plays on.
    fn record_song(&mut self, from_the_start: bool) {
        if self.view.record || self.view.launcher {
            return self.run(Action::ToggleRecord);
        }
        self.run(Action::ToggleRecord);
        let (cursor, round) = (self.view.song_cursor, self.doc.loop_region);
        let from = match round {
            Some((start, _)) if from_the_start => start,
            Some((start, end)) if !(start..end).contains(&cursor) => start,
            None if from_the_start => 0,
            _ => cursor,
        };
        if from_the_start || !(self.playing && self.playing_song) {
            // What was played until now is not of this recording.
            self.engine.played();
            self.play(from);
        }
        self.status = "Recording into the song: the knobs you turn, the notes you play and the moves of \
                       controllers. Record again, or stop, ends it"
            .into();
    }

    pub(crate) fn end_note_take(&mut self) {
        if let Some(take) = self.note_take.take() {
            self.status = "Recording is over".into();
            // The last take is the one that is heard from now on.
            if let Some(last) = self.doc.pattern(take.pattern).filter(|_| take.takes > 0).cloned() {
                self.drag("Record notes".into(), false, |e| e.set_looped(last.module, Some(last.id)));
                let takes = crate::counted(take.takes, "take");
                self.status = format!("Recording is over: {takes}, each in the list of patterns");
            }
            // All of a recording is one step to undo, and the next is another.
            self.dragging = None;
        }
    }

    /// Writes notes that were played into the pattern that is being recorded into.
    pub(crate) fn record_notes(&mut self, played: Vec<Played>) {
        let of_take = self.note_take.as_ref().and_then(|take| self.doc.pattern(take.pattern));
        let Some(pattern) = of_take.cloned() else { return };
        let mut take = self.note_take.take().expect("its pattern was found");
        // They were played to the first of the modules that play the part of the pattern.
        let played_to = self.first_player(pattern.module);
        take.waiting.extend(played.into_iter().filter(|note| note.running && Some(note.module) == played_to));
        let (how, now) = (self.settings.recording, self.position() as f64);
        while self.write_notes(&mut take, "Record notes", how.replace, now) {
            self.start_take(&mut take);
        }
        self.note_take = Some(take);
    }

    /// A pattern of its own for the notes of this time round, with all that the original has
    /// but for the tracks that are recorded into.
    fn start_take(&mut self, take: &mut NoteTake) {
        let Some(original) = self.doc.pattern(take.original).cloned() else { return };
        take.takes += 1;
        let (number, first, mut made) = (take.takes, take.track, 0);
        self.drag("Record notes".into(), false, |e| {
            let name = format!("{} take {number}", original.name);
            made = e.add_pattern(original.module, &name, original.rows, original.rows_per_beat, 0)?;
            e.change_pattern(made, |pattern| {
                *pattern = Pattern { id: made, name, base: None, number: 0, ..Pattern::clone(&original) };
                pattern.tracks.iter_mut().skip(first).for_each(|track| *track = Arc::new(Track::default()));
            })
        });
        let cursor = self.view.cursor;
        self.show_pattern(Some(made));
        (self.view.cursor, take.pattern) = (cursor, made);
    }

    /// How long after it was played a note was heard, in ticks.
    pub(crate) fn heard_late(&self, note: &Played) -> f64 {
        let per_second = self.doc.tempo / 60.0 * TICKS_PER_BEAT as f64;
        // What the player hears was made a block before. A note that says when it was played
        // is heard a block after that, to the frame: two blocks after what it was played to.
        // Any other is heard at the start of the next block: a block and a half after, taken
        // one with another.
        // A sound card can ask for more frames at a time than it was set to.
        let frames = match self.audio.state().block {
            0 => self.settings.audio.frames,
            asked => asked,
        };
        let block = frames as f64 / self.settings.audio.rate as f64 * per_second;
        if note.timed { 2.0 * block } else { 1.5 * block }
    }

    /// Writes the notes of a take that the music has come to, up to `now`, into its pattern.
    /// With `replace`, the first note of a time round takes out what was there. True if it
    /// has stopped at a note that starts a take of its own.
    pub(crate) fn write_notes(&mut self, take: &mut NoteTake, label: &str, replace: bool, now: f64) -> bool {
        let Some(pattern) = self.doc.pattern(take.pattern).cloned() else { return false };
        let (how, mut next_take) = (self.settings.recording, false);
        let per_second = self.doc.tempo / 60.0 * TICKS_PER_BEAT as f64;
        let (row_ticks, rows) = (row_ticks(&pattern) as f64, pattern.rows.max(1) as i64);
        let window = how.snap_ms as f64 / 1000.0 * per_second;
        // The row a note goes on, counted from where the pattern first started, and how far
        // into the row the note came, in 256ths.
        let place = |note: &Played| {
            let late = self.heard_late(note);
            // A millionth of a row on, so that a note dead on a row is not taken for one just
            // before it.
            let rows = (note.at - late) / row_ticks + 1e-6;
            let (row, into) = (rows.floor(), rows - rows.floor());
            match () {
                _ if how.to_rows => (rows.round() as i64, 0),
                _ if (1.0 - into) * row_ticks <= window => (row as i64 + 1, 0),
                _ => (row as i64, (into * 256.0).round() as u8),
            }
        };
        let (mut tracks, mut clear) = (pattern.tracks.len(), false);
        let mut writes: Vec<(usize, u32, Cell)> = Vec::new();
        let cell_at = |writes: &[(usize, u32, Cell)], clear: bool, track: usize, row: u32| {
            let written = writes.iter().rev().find(|(t, r, _)| (*t, *r) == (track, row)).map(|write| write.2);
            let had = pattern.tracks.get(track).filter(|_| !clear).and_then(|track| track.cells.get(&row)).copied();
            written.or(had).unwrap_or_default()
        };
        while let Some(note) = take.waiting.first().copied() {
            let (at, delay) = place(&note);
            if at as f64 * row_ticks > now {
                break;
            }
            if note.on && at >= 0 && how.takes && !take.once && take.cleared != Some(at.div_euclid(rows)) {
                take.cleared = Some(at.div_euclid(rows));
                next_take = true;
                break;
            }
            take.waiting.remove(0);
            // A key let go in the count-in ends its note where the pattern starts.
            let at = if note.on { at } else { at.max(0) };
            // Where nothing goes round, the last note ends where the pattern does.
            let (at, delay) = if take.once && at >= rows { (rows - 1, 255) } else { (at, delay) };
            let (round, row) = (at.div_euclid(rows), at.rem_euclid(rows) as u32);
            let delay = (delay > 0).then_some(delay);
            // What is played in the count-in is not kept.
            if note.on && at >= 0 {
                // The first note of a time round takes out what was there.
                if replace && !how.takes && take.cleared != Some(round) {
                    (take.cleared, clear) = (Some(round), true);
                    writes.clear();
                }
                // A chord goes across the tracks, from the one the cursor was in.
                let free = (take.track..MAX_TRACKS).find(|track| !take.held.iter().any(|(_, held)| held == track));
                let Some(track) = free else { continue };
                tracks = tracks.max(track + 1);
                let volume = (note.velocity < 1.0).then(|| (note.velocity * 127.0).round() as u8);
                let cell = Cell { note: Note::On(note.step), delay, volume, ..cell_at(&writes, clear, track, row) };
                writes.push((track, row, cell));
                take.held.push((note.key, track));
            } else if let Some(held) = take.held.iter().position(|(key, _)| *key == note.key).filter(|_| !note.on) {
                let (_, track) = take.held.remove(held);
                // Where its own note is, or another, the note-off goes on the row after.
                let taken = cell_at(&writes, clear, track, row).note != Note::None;
                if taken && take.once && row + 1 == rows as u32 {
                    continue;
                }
                let (row, delay) = if taken { ((row + 1) % rows as u32, None) } else { (row, delay) };
                let cell = cell_at(&writes, clear, track, row);
                if cell.note == Note::None {
                    writes.push((track, row, Cell { note: Note::Off, delay, volume: None, ..cell }));
                }
            }
        }
        if clear || !writes.is_empty() {
            let (id, first) = (pattern.id, take.track);
            self.drag(label.into(), false, |e| {
                if tracks > pattern.tracks.len() {
                    e.change_pattern(id, |p| p.tracks.resize_with(tracks, || Arc::new(Track::default())))?;
                }
                for track in (first..pattern.tracks.len()).filter(|_| clear) {
                    let empty = pattern.tracks[track].cells.keys().map(|row| (*row, Cell::default())).collect();
                    e.set_cells(id, track, empty)?;
                }
                writes.into_iter().try_for_each(|(track, row, cell)| e.set_cells(id, track, vec![(row, cell)]))
            });
        }
        next_take
    }
}
