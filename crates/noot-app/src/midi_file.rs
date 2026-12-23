//! MIDI files: the song written as one, with the notes as they are heard, and the notes of
//! one read into patterns, a new module with a lane of blocks for each of its tracks.

use crate::files::Done;
use crate::pattern::{MAX_ROWS, MAX_TRACKS};
use crate::{App, counted, held_in_beats, small_view};
use noot_core::{TICKS_PER_BEAT, Tick};
use noot_doc::{Cell, ChangeTo, Document, Edit, Id, LinkKind, Note, Track};
use noot_module_api::Descriptor;
use noot_storage::midi_file::{MidiFile, MidiNote, MidiTrack};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The ending of a MIDI file.
pub const MIDI_FILE: &str = "mid";

/// How many ticks a beat has in a file that this program writes.
const BEAT: u16 = 960;
/// The channel of the drums, counted from 0.
const DRUMS: u8 = 9;
/// How many bars a pattern has that is made of a file.
const BARS: u32 = 4;
/// The rows to a beat that are tried, in this order.
const GRIDS: [u32; 5] = [4, 3, 6, 8, 12];
/// A row is cut into this many parts by the delay column.
const PARTS: Tick = 256;

/// What became of a file: how many parts and notes it had, and how many notes were left out.
type Imported = (usize, usize, usize);

impl App {
    /// Writes the notes of the song to a MIDI file.
    pub(crate) fn export_midi(&mut self, path: PathBuf) {
        if self.doc.song_end() == 0 {
            self.status = "There is nothing in the song yet to write to a MIDI file".into();
            return;
        }
        let (doc, kinds) = (self.doc.clone(), self.kinds.clone());
        let players: Vec<(Id, String, bool)> = noot_render::players(&doc, &kinds)
            .into_iter()
            .filter(|id| self.takes_notes(*id))
            .filter_map(|id| doc.module(id).map(|m| (id, m.name.clone(), m.kind == "noot.drums")))
            .collect();
        self.status = "Writing the MIDI file".into();
        self.job(move || {
            let write = || -> Result<(usize, usize), String> {
                let file = file_of(&doc, players, |id| noot_render::notes(&doc, &kinds, id))?;
                std::fs::write(&path, file.write()).map_err(|e| e.to_string())?;
                Ok((file.tracks.len(), file.tracks.iter().map(|track| track.notes.len()).sum()))
            };
            Done::MidiWritten { result: write(), path }
        });
    }

    pub(crate) fn midi_written(&mut self, path: &Path, result: Result<(usize, usize), String>) {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        self.status = match result {
            Ok((tracks, notes)) => {
                format!("Wrote {name}: {}, {}", counted(tracks, "track"), counted(notes, "note"))
            }
            Err(why) => format!("{name} was not written: {why}"),
        };
    }

    /// Puts the notes of a MIDI file into the song, from its start. Where the song is empty
    /// it takes the tempo and the time signature of the file too.
    pub(crate) fn import_midi(&mut self, path: &Path) {
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let read = std::fs::read(path).map_err(|e| e.to_string()).and_then(|bytes| MidiFile::read(&bytes));
        let file = match read {
            Ok(file) if file.tracks.is_empty() => Err("there are no notes in it".to_string()),
            Ok(file) if beats_of(&file) > LONGEST => Err(format!("the song in it is longer than {LONGEST} beats")),
            read => read,
        };
        let file = match file {
            Ok(file) => file,
            Err(why) => {
                self.status = format!("{name} was not read: {why}");
                return;
            }
        };
        let (Some(synth), Some(drums)) = (self.descriptor("noot.synth"), self.descriptor("noot.drums")) else {
            return;
        };
        let mut imported = (0, 0, 0);
        if self.edit(&format!("Import {name}"), |e| {
            imported = put_in_the_song(e, &file, synth, drums)?;
            Ok(())
        }) {
            let (parts, notes, left_out) = imported;
            let lost =
                if left_out > 0 { format!(", and {} left out", counted(left_out, "note")) } else { String::new() };
            self.status = format!("{name}: {}, {}{lost}", counted(parts, "part"), counted(notes, "note"));
        }
    }
}

/// The longest song that is taken from a file, in beats: a day at 120 beats a minute. A
/// damaged file can say that a note is much later than that.
const LONGEST: u64 = 172_800;

/// How many beats it is to the end of the last note, or to the last tempo or time signature.
fn beats_of(file: &MidiFile) -> u64 {
    let notes = file.tracks.iter().flat_map(|track| &track.notes).map(|note| note.start.saturating_add(note.length));
    let changes = file.tempos.iter().map(|(at, _)| *at).chain(file.signatures.iter().map(|(at, _)| *at));
    notes.chain(changes).max().unwrap_or(0) / file.beat as u64
}

/// The song as a MIDI file: a track for each module that is played a note.
fn file_of(
    doc: &Document,
    players: Vec<(Id, String, bool)>,
    notes: impl Fn(Id) -> Result<Vec<noot_render::HeardNote>, String>,
) -> Result<MidiFile, String> {
    let place = |tick: Tick| (tick as f64 * BEAT as f64 / TICKS_PER_BEAT as f64).round() as u64;
    let mut file = MidiFile {
        beat: BEAT,
        tempos: vec![(0, doc.tempo)],
        signatures: vec![(0, doc.time_signature)],
        ..Default::default()
    };
    for change in &doc.changes {
        match change.to {
            ChangeTo::Tempo(tempo) => file.tempos.push((place(change.tick), tempo)),
            ChangeTo::Signature(beats, unit) => file.signatures.push((place(change.tick), (beats, unit))),
        }
    }
    // Every channel but that of the drums, over and over.
    let mut channels = (0..16).filter(|channel| *channel != DRUMS).cycle();
    for (id, name, drums) in players {
        let note = |heard: noot_render::HeardNote| {
            let (start, end) = (place(heard.start), place(heard.end));
            MidiNote { start, key: heard.key, length: (end - start).max(1), velocity: heard.velocity }
        };
        let notes: Vec<MidiNote> = notes(id)?.into_iter().map(note).collect();
        if !notes.is_empty() {
            let channel = if drums { DRUMS } else { channels.next().unwrap() };
            file.tracks.push(MidiTrack { name, channel, notes });
        }
    }
    Ok(file)
}

fn put_in_the_song(e: &mut Edit, file: &MidiFile, synth: &Descriptor, drums: &Descriptor) -> Result<Imported, String> {
    let place = |at: u64| (at as i128 * TICKS_PER_BEAT as i128 / file.beat as i128) as Tick;
    if e.doc().song_end() == 0 {
        take_the_time(e, file, place)?;
    }
    let out = e.doc().modules.iter().find(|m| m.kind == noot_engine::OUT).map(|m| m.id);
    let lowest = e.doc().modules.iter().map(|m| m.pos[1]).fold(0.0, f32::max);
    let (mut notes, mut left_out) = (0, 0);
    for (n, track) in file.tracks.iter().enumerate() {
        let kind = if track.channel == DRUMS { drums } else { synth };
        let name = match track.name.as_str() {
            "" if track.channel == DRUMS => "Drums".to_string(),
            "" => format!("Track {}", n + 1),
            name => name.to_string(),
        };
        let taken = |name: &String| e.doc().modules.iter().any(|m| m.name == *name);
        let numbered = (2..).map(|n| format!("{name} {n}"));
        let name = std::iter::once(name.clone()).chain(numbered).find(|name| !taken(name)).unwrap();
        let values = kind.params.as_slice().iter().map(|p| p.default).collect();
        let pos = [80.0, lowest + 140.0 * (n + 1) as f32];
        let module = e.add_module(kind.id.as_str(), &name, values, kind.sample_slots as usize, pos);
        e.change_module(module, |m| {
            m.small = small_view(kind);
            m.beats.extend(held_in_beats(kind));
        })?;
        if let Some(out) = out {
            e.add_link(LinkKind::Audio, (module, 0), (out, 0))?;
        }
        let places: Vec<(Tick, Tick, MidiNote)> =
            track.notes.iter().map(|note| (place(note.start), place(note.start + note.length), *note)).collect();
        left_out += write_part(e, module, &places)?;
        notes += track.notes.len();
    }
    Ok((file.tracks.len(), notes - left_out, left_out))
}

/// The tempos and the time signatures of a file become those of the song.
fn take_the_time(e: &mut Edit, file: &MidiFile, place: impl Fn(u64) -> Tick) -> Result<(), String> {
    let name = e.doc().name.clone();
    // A file that says nothing is at 120 beats a minute, in 4/4.
    e.set_project(&name, 120.0);
    e.set_signature(4, 4)?;
    // All at once: a file can have thousands of them. One at the start is that of the song.
    let tempo = |tempo: f64| ChangeTo::Tempo(((tempo * 1000.0).round() / 1000.0).clamp(20.0, 400.0));
    let tempos = file.tempos.iter().map(|(at, beats_a_minute)| (place(*at), tempo(*beats_a_minute)));
    let signature = |(at, (beats, unit)): &(u64, (u32, u32))| (place(*at), ChangeTo::Signature(*beats, *unit));
    e.add_changes(tempos.chain(file.signatures.iter().map(signature)))
}

/// The number of rows to a beat on which nearly all of the notes start on a row. Where there
/// is none it is four, and the delay column has the rest.
fn grid_of(notes: &[(Tick, Tick, MidiNote)]) -> u32 {
    let on_a_row = |rows: &u32| {
        let row = TICKS_PER_BEAT / *rows as Tick;
        let near = |tick: Tick| (tick + row / 2).rem_euclid(row).abs_diff(row / 2) <= row as u64 / 32;
        notes.iter().filter(|(start, ..)| near(*start)).count() * 10 >= notes.len() * 9
    };
    GRIDS.into_iter().find(on_a_row).unwrap_or(GRIDS[0])
}

/// A stretch of the song, of a few bars, that becomes a pattern with a block.
struct Stretch {
    from: Tick,
    to: Tick,
    time_signature: (u32, u32),
    rows: u32,
    tracks: Vec<Track>,
    /// How many of its tracks may have a note that is held from the stretch before.
    held: usize,
}

impl Stretch {
    /// The cell of a track, of which there are as many as are asked for.
    fn set(&mut self, track: usize, row: u32, cell: Cell) {
        self.tracks.resize_with(self.tracks.len().max(track + 1), Track::default);
        self.tracks[track].cells.insert(row, cell);
    }

    fn starts_a_note(&self, track: usize, row: u32) -> bool {
        let cell = self.tracks.get(track).and_then(|track| track.cells.get(&row));
        cell.is_some_and(|cell| matches!(cell.note, Note::On(_)))
    }

    fn is_silent(&self) -> bool {
        self.held == 0 && !self.tracks.iter().flat_map(|t| t.cells.values()).any(|c| matches!(c.note, Note::On(_)))
    }
}

/// The song from one place to another, cut into stretches of four bars. A new time signature
/// starts a new one.
fn stretches(doc: &Document, from: Tick, to: Tick, row: Tick) -> Vec<Stretch> {
    let mut made = Vec::new();
    let mut at = doc.bar_at(from).start;
    while at < to || made.is_empty() {
        let first = doc.bar_at(at);
        let mut end = at + first.length;
        for _ in 1..BARS {
            let next = doc.bar_at(end);
            if next.time_signature != first.time_signature || (end + next.length - at) / row > MAX_ROWS as Tick {
                break;
            }
            end += next.length;
        }
        let rows = ((end - at + row - 1) / row) as u32;
        let time_signature = first.time_signature;
        made.push(Stretch { from: at, to: end, time_signature, rows, tracks: Vec::new(), held: 0 });
        at = end;
    }
    made
}

/// Writes notes into patterns of a module, with a block for each stretch of the song. The
/// same notes in two places are one pattern. Gives how many notes there was no track for.
fn write_part(e: &mut Edit, module: Id, notes: &[(Tick, Tick, MidiNote)]) -> Result<usize, String> {
    let (Some((first, ..)), Some(end)) = (notes.first(), notes.iter().map(|(_, end, _)| *end).max()) else {
        return Ok(0);
    };
    let grid = grid_of(notes);
    let row = TICKS_PER_BEAT / grid as Tick;
    // Less than this is less than the delay column can say.
    let nearest = row / PARTS / 2;
    let mut stretches = stretches(e.doc(), first + nearest, end - nearest, row);
    let left_out = write_cells(&mut stretches, notes, row, nearest);

    let straight = (e.doc().swing != 0).then_some(0);
    let mut made: Vec<Id> = Vec::new();
    let mut blocks = Vec::new();
    for mut stretch in stretches.into_iter().filter(|stretch| !stretch.is_silent()) {
        let count = stretch.tracks.len().max(stretch.held);
        stretch.tracks.resize_with(count, Track::default);
        let tracks: Vec<Arc<Track>> = stretch.tracks.into_iter().map(Arc::new).collect();
        let shape = (stretch.rows, stretch.time_signature);
        let same = |id: &&Id| {
            let pattern = e.doc().pattern(**id);
            pattern.is_some_and(|p| (p.rows, p.time_signature) == shape && p.tracks == tracks)
        };
        let pattern = match made.iter().find(same) {
            Some(pattern) => *pattern,
            None => {
                let name = format!("Pattern {}", made.len() + 1);
                let pattern = e.add_pattern(module, &name, stretch.rows, grid, count)?;
                e.change_pattern(pattern, |p| {
                    (p.time_signature, p.swing, p.tracks) = (stretch.time_signature, straight, tracks);
                })?;
                made.push(pattern);
                pattern
            }
        };
        blocks.push((pattern, stretch.from, stretch.to - stretch.from));
    }
    e.add_blocks(module, &blocks)?;
    if let Some(pattern) = made.first() {
        e.change_module(module, |m| m.pattern = Some(*pattern))?;
    }
    Ok(left_out)
}

/// Writes each note into the first track that is free: a track plays one note at a time. A
/// note that is held goes on from one pattern into the next. Gives how many notes there was
/// no track for.
fn write_cells(stretches: &mut [Stretch], notes: &[(Tick, Tick, MidiNote)], row: Tick, nearest: Tick) -> usize {
    let cell_at = |stretches: &[Stretch], tick: Tick| {
        let n = stretches.partition_point(|s| s.to <= tick + nearest).min(stretches.len() - 1);
        let parts = ((tick - stretches[n].from) * PARTS + row / 2).div_euclid(row).max(0);
        (n, (parts / PARTS) as u32, Some((parts % PARTS) as u8).filter(|delay| *delay > 0))
    };
    let last = stretches.last().map_or(0, |stretch| stretch.to);
    // Where the last note of each track ends.
    let mut free: Vec<Tick> = Vec::new();
    let mut left_out = 0;
    for (start, end, note) in notes {
        let (n, at, delay) = cell_at(stretches, *start);
        let is_free = |t: &usize| free[*t] <= start + nearest && !stretches[n].starts_a_note(*t, at);
        let track = (0..free.len()).find(is_free).unwrap_or(free.len());
        if track == MAX_TRACKS {
            left_out += 1;
            continue;
        }
        let volume = Some(note.velocity).filter(|velocity| *velocity < 127);
        stretches[n].set(track, at, Cell { note: Note::On(note.key as i32), volume, delay, ..Default::default() });
        // One cell cannot start a note and end it too.
        let end = (*end).max(stretches[n].from + (at as Tick + 1) * row);
        free.resize(free.len().max(track + 1), 0);
        free[track] = end;
        let ends_in = if end + nearest < last {
            let (ends_in, at, delay) = cell_at(stretches, end);
            stretches[ends_in].set(track, at, Cell { note: Note::Off, delay, ..Default::default() });
            // At the very top of a pattern it is let go, and not held.
            if (at, delay) == (0, None) { ends_in - 1 } else { ends_in }
        } else {
            stretches.len() - 1
        };
        for held in &mut stretches[n..=ends_in][1..] {
            held.held = held.held.max(track + 1);
        }
    }
    left_out
}
