//! The modules that sing a recording again (AutoNoot): the notes that were found in it, where
//! they are in a pattern, and a pattern made from them.

use crate::App;
use crate::pattern::MAX_ROWS;
use noot_core::{TICKS_PER_BEAT, Tick};
use noot_doc::{Cell, Edit, Effect, Id, Module, Note, NoteCut, Pattern, Plays, SungNote, Track, over};
use noot_engine::found::{self, HOPS, Notes, SHORTEST};
use noot_engine::{MOST_FASTER, SungAgain};
use noot_module_api::{Scale, part, voice};
use std::collections::{BTreeMap, HashSet};
use std::ops::Range;
use std::sync::Arc;

/// A recording of a voice, as a module plays it.
#[derive(Clone)]
pub struct Voice {
    pub sung: Arc<SungAgain>,
    /// How many hops of it go by in a beat of the song.
    pub hops: f64,
    /// The beat of it that the pattern starts at.
    pub from: f64,
    /// The notes of a pattern say what is sung.
    pub by_pattern: bool,
}

/// The page with the notes of a recording, which stands in the place of the graph.
#[derive(Clone, Debug, PartialEq)]
pub struct VoiceView {
    pub module: Id,
    /// The hops of the recording that are in view: from the first to the last.
    pub shown: (f64, f64),
    /// The note that is selected, counted from the first, and the hop where it was clicked.
    pub note: Option<(usize, f64)>,
}

/// Cells of a pattern, each with its row: the pattern, the track, and the cells.
type Cells = (Id, usize, Vec<(u32, Cell)>);

/// Every beat there is: see `App::tuned`.
pub const ALL_BEATS: Range<f64> = f64::NEG_INFINITY..f64::INFINITY;

/// Where a row of a pattern is, in beats.
fn beat_of(pattern: &Pattern, row: u32, delay: Option<u8>) -> f64 {
    (row as f64 + delay.map_or(0.0, |delay| delay as f64 / 256.0)) / pattern.rows_per_beat.max(1) as f64
}

/// The fewest hops that the page shows: half a second.
const CLOSEST: f64 = 100.0;

/// How many hops before a note a sound with no pitch can start that is a part of it.
const LEAD: usize = 60;

impl Voice {
    /// The beat of the pattern that a hop of the recording is heard at.
    pub fn beat_at(&self, hop: f64) -> f64 {
        self.heard(hop) / self.hops - self.from
    }

    /// Where a hop of the recording is heard, in hops: somewhere else than it was sung, if the
    /// ends of notes were moved.
    pub fn heard(&self, hop: f64) -> f64 {
        voice::heard(&self.sung.ends, hop)
    }

    /// The other way round: the hop of the recording that is heard there.
    pub fn sung_there(&self, heard: f64) -> f64 {
        voice::between(&self.sung.ends, heard).0
    }

    /// The pitch in the middle of a note, as it is put right by this much to the key.
    pub fn middle(&self, note: usize, scale: &Scale, correct: f32) -> f32 {
        let pitch = self.sung.notes.notes[note].pitch;
        let nearest = scale.nearest(pitch).map_or(pitch, |step| step as f32);
        let put_on = self.sung.by_hand[note].and_then(|hand| hand.pitch);
        put_on.unwrap_or(pitch + (nearest - pitch) * correct)
    }

    /// How much a note keeps of its vibrato, its drift and its slides, where the settings of
    /// the module say this much.
    pub fn keeps(&self, note: usize, settings: [f32; 3]) -> [f32; 3] {
        let own = self.sung.by_hand[note].map_or([None; 3], |hand| hand.keeps);
        std::array::from_fn(|n| own[n].unwrap_or(settings[n]))
    }

    pub fn notes(&self) -> &Notes {
        &self.sung.notes
    }

    /// The hop where the sound of a note starts: a sound with no pitch just before it, such as
    /// an s or a t, is a part of it.
    fn starts_at(&self, note: usize) -> usize {
        let (loud, notes) = (&self.sung.found.loud, &self.notes().notes);
        let start = notes[note].start;
        let loudest = loud[start..notes[note].end].iter().copied().fold(f32::MIN, f32::max);
        let first = note.checked_sub(1).map_or(0, |before| notes[before].end).max(start.saturating_sub(LEAD));
        (first..start).rev().take_while(|hop| loud[*hop] > loudest - 30.0).last().unwrap_or(start)
    }

    /// The markers among these frames of the recording that belong to a note: from the end of
    /// the note before it up to its own end.
    pub fn places_of<'a>(&self, note: usize, slices: &'a [u32]) -> impl Iterator<Item = usize> + use<'a> {
        let notes = &self.notes().notes;
        let hops = note.checked_sub(1).map_or(0, |before| notes[before].end)..notes[note].end;
        let hop = self.sung.found.hop;
        (0..slices.len()).filter(move |n| hops.contains(&((slices[*n] as f64 / hop).round() as usize)))
    }
}

impl App {
    /// The numbers of the settings of its voice part: see `Part::voice`.
    pub fn voice_settings(&self, kind: &str) -> Option<[usize; 11]> {
        let part = self.view_parts(kind).iter().find(|part| part.kind == part::VOICE)?;
        Some(std::array::from_fn(|n| part.params.as_slice()[n] as usize))
    }

    pub(crate) fn sings_again(&self, module: Id) -> bool {
        self.doc.module(module).is_some_and(|module| self.voice_settings(&module.kind).is_some())
    }

    /// The recordings that are sung again in this project.
    pub(crate) fn voices(&self) -> HashSet<String> {
        let sings = self.doc.modules.iter().filter(|module| self.sings_again(module.id));
        sings.flat_map(|module| module.samples.iter().flatten()).map(|sample| sample.hash.clone()).collect()
    }

    /// For a module that sings a recording again: its setting for the tempo the recording was
    /// sung at, and the tempo of the song.
    pub(crate) fn sung_at(&self, module: Id) -> Option<(usize, f32)> {
        let kind = &self.doc.module(module)?.kind;
        let [_, sung_at, ..] = self.voice_settings(kind)?;
        let param = &self.descriptor(kind)?.params.as_slice()[sung_at];
        Some((sung_at, (self.doc.tempo as f32).clamp(param.min, param.max)))
    }

    /// The recording that a module sings again. None for an empty slot, and for any other module.
    pub fn voice(&self, module: &Module) -> Option<Voice> {
        let [_, sung_at, from_bar, follow, tuned_by, ..] = self.voice_settings(&module.kind)?;
        let sung = self.engine.voice(module.id)?.clone();
        let value = |param: usize| module.params.get(param).copied().unwrap_or_default();
        let tempo = if value(follow) > 0.5 { value(sung_at) as f64 } else { self.doc.tempo };
        let (beats, unit) = self.doc.time_signature;
        let from = (value(from_bar).round() as f64 - 1.0).max(0.0) * beats as f64 * 4.0 / unit as f64;
        Some(Voice { sung, hops: HOPS * 60.0 / tempo, from, by_pattern: value(tuned_by) > 0.5 })
    }

    /// The module that plays a recording of a voice along with the patterns of a module or of
    /// a group: the first of those that play them.
    pub fn voice_of(&self, part: Id) -> Option<&Arc<Module>> {
        self.doc.players(part).find(|module| self.sings_again(module.id))
    }

    /// The key that a recording is put right to at a beat of its pattern, as it is heard: in
    /// pattern mode the key that the song starts in, and in song mode the key that is in force
    /// there in the first block that plays it.
    pub fn keys_for_voice(&self, module: Id) -> impl Fn(f64) -> Scale + use<> {
        let doc = self.doc.clone();
        let part = doc.part_of(module).filter(|_| self.view.song_mode);
        let lane = doc.lanes.iter().find(|lane| Some(lane.module) == part);
        let first = lane.and_then(|lane| lane.blocks.first()).map(|block| block.start - block.offset);
        move |beat| {
            let there = first.map_or(0, |start| start + (beat * TICKS_PER_BEAT as f64) as Tick);
            Scale { notes: noot_engine::notes_of(doc.key_at(there.max(0))), ..Scale::ALL }
        }
    }

    /// The stretches of a pattern in which the recording plays on: from where to where, in
    /// beats, and the voice as it is heard there. Each effect that takes it somewhere else
    /// starts one.
    pub fn stretches(&self, pattern: &Pattern, module: &Module, voice: &Voice) -> Vec<(Range<f64>, Voice)> {
        let (beats, unit) = self.doc.time_signature;
        let bar = beats as f64 * 4.0 / unit as f64;
        let slices = module.samples.iter().flatten().next().map_or(&[][..], |sample| &sample.slices);
        let goes_to = |effect: Effect| match effect.command {
            voice::BAR => Some((effect.value as f64 - 1.0).max(0.0) * bar),
            voice::PLACE => {
                let frame = voice::place(slices, effect.value as usize)?;
                Some(voice.heard(frame as f64 / voice.sung.found.hop) / voice.hops)
            }
            _ => None,
        };
        let plays = |track: &&Arc<Track>| track.player.is_none_or(|player| player == module.id);
        let cells = pattern.tracks.iter().filter(plays).flat_map(|track| track.cells.range(..pattern.rows));
        let mut jumps: Vec<(f64, f64)> = cells
            .filter_map(|(row, cell)| Some((beat_of(pattern, *row, cell.delay), cell.effects().find_map(goes_to)?)))
            .collect();
        jumps.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut stretches = vec![(0.0..beat_of(pattern, pattern.rows, None), voice.clone())];
        for (at, to) in jumps {
            let (last, _) = stretches.last_mut().expect("there is one to begin with");
            let end = std::mem::replace(&mut last.end, at);
            stretches.push((at..end, Voice { from: to - at, ..voice.clone() }));
        }
        stretches
    }

    /// The cells that go to a place of the recording of a module which has another number once
    /// its places are these: the pattern, the track, and the cells with the new number.
    pub(crate) fn jumps_after(&self, id: Id, old: &[u32], new: &[u32]) -> Vec<Cells> {
        let part = self.doc.part_of(id).filter(|_| self.sings_again(id));
        let number = |was: u8| {
            let frame = old.get((was as usize).checked_sub(2)?)?;
            let now = new.iter().position(|at| at == frame)? + 2;
            u8::try_from(now).ok().filter(|now| *now != was)
        };
        let mut jumps = Vec::new();
        // The variations of a pattern come after it: they have its cells, but for their own.
        let patterns = self.doc.patterns.iter().filter(|pattern| Some(pattern.module) == part);
        let (originals, variations): (Vec<_>, Vec<_>) = patterns.partition(|pattern| pattern.base.is_none());
        for pattern in originals.into_iter().chain(variations) {
            let own = |cell: &Cell| pattern.base.is_none() || cell.over & over::EFFECT != 0;
            for (n, track) in pattern.tracks.iter().enumerate() {
                // In any of the effect columns of the cell.
                let goes = |(row, cell): (&u32, &Cell)| {
                    let mut changed = *cell;
                    for column in (0..=noot_doc::MORE_EFFECTS).filter(|_| own(cell)) {
                        let effect = changed.effect_in(column);
                        let now = effect.filter(|effect| effect.command == voice::PLACE).and_then(|e| number(e.value));
                        *effect = now.map_or(*effect, |value| Some(Effect { command: voice::PLACE, value }));
                    }
                    (changed != *cell).then_some((*row, changed))
                };
                let cells: Vec<_> = track.cells.iter().filter_map(goes).collect();
                if !cells.is_empty() && track.player.is_none_or(|player| player == id) {
                    jumps.push((pattern.id, n, cells));
                }
            }
        }
        jumps
    }

    /// The notes that were found, each on the nearest note of the key, in the rows of a pattern.
    fn voice_in_rows(&self, module: Id, voice: &Voice, rows: u32, rows_per_beat: u32) -> BTreeMap<u32, Cell> {
        // A note that is sung a little before or after its row is put on the row. One that is
        // further between two rows starts as late as it was sung.
        let row_at = |hop: usize| {
            let at = voice.beat_at(hop as f64) * rows_per_beat as f64;
            let row = (at + 0.15).floor();
            let late = at - row;
            let inside = (0.0..rows as f64).contains(&row);
            inside.then(|| (row as u32, (late > 0.15).then(|| (late * 256.0).min(255.0) as u8)))
        };
        let keys = self.keys_for_voice(module);
        // What was done by hand counts: a silenced note is left out.
        let found = voice.notes().notes.iter().zip(&voice.sung.by_hand);
        let found: Vec<_> = found.filter(|(_, hand)| !hand.is_some_and(|hand| hand.silent)).collect();
        let long = |n: usize| found[n].0.end - found[n].0.start;
        let mut cells = BTreeMap::new();
        for (n, (note, hand)) in found.iter().enumerate() {
            let next = found.get(n + 1).map(|(next, _)| next);
            let put_on = hand.and_then(|hand| hand.pitch).map(|pitch| pitch.round() as i32);
            let step = put_on.or_else(|| keys(voice.beat_at(note.start as f64)).nearest(note.pitch));
            if let (Some((row, delay)), Some(step)) = (row_at(note.start), step) {
                // Where two notes start in one row, the longer one has it.
                let shorter = n > 0 && long(n - 1) > long(n);
                if !(shorter && cells.get(&row).is_some_and(|cell: &Cell| cell.note != Note::Off)) {
                    cells.insert(row, Cell { note: Note::On(step), delay, ..Cell::default() });
                }
            }
            // A note lasts to the next one, or to a note off if there is a gap of a row or more.
            if let Some((row, delay)) = row_at(note.end)
                && next.is_none_or(|next| row_at(next.start).is_none_or(|(next, _)| next > row))
            {
                cells.entry(row).or_insert(Cell { note: Note::Off, delay, ..Cell::default() });
            }
        }
        cells
    }

    /// Makes a pattern of the notes that were found, and has the module tuned by it.
    pub(crate) fn pattern_of_voice(&mut self, id: Id) {
        let Some(module) = self.doc.module(id).cloned() else { return };
        let (Some(voice), Some(settings)) = (self.voice(&module), self.voice_settings(&module.kind)) else {
            self.status = format!("Load a recording into {} first", module.name);
            return;
        };
        let name = module.samples.iter().flatten().next().map_or("", |sample| sample.name.as_str());
        let name = name.rsplit_once('.').map_or(name, |(name, _)| name).to_string();
        let (beats, unit) = self.doc.time_signature;
        let bar = (16 * beats / unit.max(1)).max(1);
        // Whole bars, as many as the recording has.
        let long = voice.beat_at(voice.sung.found.pitch.len() as f64) * 4.0;
        let bars = ((long / bar as f64) - 0.05).ceil().clamp(1.0, (MAX_ROWS / bar) as f64) as u32;
        let cells = self.voice_in_rows(id, &voice, bars * bar, 4);
        let of = self.doc.part_of(id);
        let part = of.unwrap_or(id);
        let mut made = None;
        self.edit(&format!("Pattern of {name}"), |e| {
            if of.is_none() {
                e.set_plays(id, Plays::Own)?;
            }
            let pattern = *made.insert(e.add_pattern(part, &name, bars * bar, 4, 1)?);
            e.change_pattern(pattern, |pattern| pattern.tracks = vec![Track { cells, player: None }.into()])?;
            e.change_module(id, |module| module.params[settings[4]] = 1.0)?;
            e.set_looped(part, Some(pattern))
        });
        self.show_pattern(made);
    }

    /// Writes the notes that were found into the track that the cursor is in, in place of what
    /// is there. The effects that take the recording somewhere else stay.
    pub(crate) fn fill_from_voice(&mut self) {
        let Some(pattern) = self.pattern().cloned() else { return };
        let track = self.view.cursor.track;
        let voice = self.voice_of(pattern.module).and_then(|module| Some((module, self.voice(module)?)));
        let (Some((module, voice)), true) = (voice, track < pattern.tracks.len()) else { return };
        let mut cells = BTreeMap::new();
        for (beats, voice) in self.stretches(&pattern, module, &voice) {
            let mut there = self.voice_in_rows(module.id, &voice, pattern.rows, pattern.rows_per_beat);
            there.retain(|row, cell| beats.contains(&beat_of(&pattern, *row, cell.delay)));
            cells.append(&mut there);
        }
        for (row, cell) in &pattern.tracks[track].cells {
            let goes = |effect: &Effect| [voice::BAR, voice::PLACE].contains(&effect.command);
            for column in
                (0..=noot_doc::MORE_EFFECTS).filter(|column| cell.effect_at(*column).is_some_and(|e| goes(&e)))
            {
                *cells.entry(*row).or_default().effect_in(column) = cell.effect_at(column);
            }
        }
        // The rows that had something and now have nothing are cleared. In a variation this
        // is what the variation has for itself: its original keeps its notes.
        let cleared = pattern.tracks[track].cells.keys().filter(|row| !cells.contains_key(row));
        let mut rows: Vec<(u32, Cell)> = cleared.map(|row| (*row, Cell::default())).collect();
        rows.extend(cells);
        self.edit(&format!("Fill track {} from the recording", track + 1), |e| e.set_cells(pattern.id, track, rows));
    }

    /// The pitch of each hop of the recording as it is played, 0 where it has none or is not
    /// heard. It is what the module works out (`noot.vocalnoot`), but for the effects of notes.
    /// `held` are the notes that its first track holds: see `held_in`. Only the notes that are
    /// heard in these beats of the pattern are worked out.
    pub fn tuned(&self, module: &Module, voice: &Voice, held: &[(f64, f64, i32)], beats: Range<f64>) -> Vec<f32> {
        let (found, notes) = (&voice.sung.found.pitch, voice.notes());
        let mut tuned = vec![0.0; found.len()];
        let Some(settings) = self.voice_settings(&module.kind) else { return tuned };
        let value = |n: usize| module.params.get(settings[n]).copied().unwrap_or_default();
        let [no_note, correct, speed, vibrato, drift, slides] = [5, 6, 7, 8, 9, 10].map(value);
        // All but there after that long, as in `noot_dsp::approach`. A hop lasts for longer where
        // the recording is played more slowly than it was sung.
        let lasts = |hop: usize| (voice.beat_at(hop as f64 + 1.0) - voice.beat_at(hop as f64)) * 60.0 / self.doc.tempo;
        let glide = |hop: usize| 1.0 - (-4600.0 * lasts(hop) as f32 / speed.max(1e-2)).exp();
        let keys = self.keys_for_voice(module.id);
        let mut now = None;
        for (n, note) in notes.notes.iter().enumerate() {
            let heard = [note.start, note.end].map(|hop| voice.beat_at(hop as f64));
            let outside = heard[1] <= beats.start || heard[0] >= beats.end;
            if outside || voice.sung.by_hand[n].is_some_and(|hand| hand.silent) {
                continue;
            }
            let scale = keys(voice.beat_at(note.start as f64));
            let nearest = scale.nearest(note.pitch).map_or(note.pitch, |step| step as f32);
            let put_on = voice.middle(n, &scale, correct);
            let [vibrato, drift, slides] = voice.keeps(n, [vibrato, drift, slides]);
            for hop in (note.start..note.end).filter(|hop| found[*hop] > 0.0) {
                let (sung, drifts, slide) = (found[hop], notes.drift[hop], notes.slide[hop]);
                let kept = (sung - note.pitch - drifts - slide) * vibrato + drifts * drift;
                if !voice.by_pattern {
                    tuned[hop] = put_on + kept + slide * slides;
                    continue;
                }
                let beat = voice.beat_at(hop as f64);
                let last = held.partition_point(|(from, ..)| *from <= beat).checked_sub(1).map(|n| held[n]);
                let to = match last.filter(|(_, to, _)| beat < *to) {
                    Some((.., step)) => Some(step as f32),
                    None => (no_note == 0.0).then_some(nearest),
                };
                tuned[hop] = match to {
                    Some(to) => {
                        let at = now.get_or_insert(to);
                        *at += (to - *at) * glide(hop);
                        *at + kept
                    }
                    None if no_note == 1.0 => *now.insert(sung),
                    None => 0.0,
                };
            }
        }
        tuned
    }

    /// Opens the page with the notes of the recording of a module.
    pub(crate) fn open_voice(&mut self, id: Id) {
        let Some(module) = self.doc.module(id).cloned() else { return };
        let Some(voice) = self.voice(&module) else {
            self.status = format!("Load a recording into {} first", module.name);
            return;
        };
        self.view.voice = Some(VoiceView { module: id, shown: (0.0, voice.sung.found.pitch.len() as f64), note: None });
    }

    /// Shows this part of the recording, or as much of it as there is.
    pub(crate) fn show_in_voice(&mut self, from: f64, to: f64) {
        let Some(view) = self.view.voice.clone() else { return };
        let Some(voice) = self.doc.module(view.module).and_then(|module| self.voice(module)) else { return };
        let all = voice.sung.found.pitch.len() as f64;
        let wide = (to - from).clamp(CLOSEST.min(all), all);
        let from = from.clamp(0.0, all - wide);
        self.view.voice = Some(VoiceView { shown: (from, from + wide), ..view });
    }

    /// Changes what was done by hand to a note of the recording on the page.
    fn by_hand(&mut self, label: &str, note: usize, done: bool, change: impl FnOnce(&mut SungNote)) {
        let Some(id) = self.view.voice.as_ref().map(|view| view.module) else { return };
        let voice = self.doc.module(id).and_then(|module| self.voice(module));
        let Some(voice) = voice.filter(|voice| note < voice.notes().notes.len()) else { return };
        let notes = &voice.notes().notes;
        let seconds = |note: &found::Note| note.start as f64 / HOPS..note.end as f64 / HOPS;
        let inside = seconds(&notes[note]);
        let before = note.checked_sub(1).map(|n| &notes[n]).filter(|before| before.end == notes[note].start);
        let after = notes.get(note + 1).filter(|after| after.start == notes[note].end);
        let beside = [before, after].map(|beside| beside.map(seconds));
        self.drag(label.into(), done, |e: &mut Edit| {
            e.change_module(id, |module| {
                let at = (inside.start + inside.end) / 2.0;
                let was = module.by_hand.iter().find(|hand| inside.contains(&hand.at)).copied();
                let mut hand = was.unwrap_or(SungNote { at, ..SungNote::default() });
                // An end that it shares with the note beside it is its own from now on.
                for other in &mut module.by_hand {
                    for (which, beside) in beside.iter().enumerate() {
                        if beside.as_ref().is_some_and(|beside| beside.contains(&other.at)) {
                            hand.moved[which] += std::mem::take(&mut other.moved[1 - which]);
                        }
                    }
                }
                change(&mut hand);
                module.by_hand.retain(|hand| !inside.contains(&hand.at));
                module.by_hand.push(hand);
                module.by_hand.retain(|hand| *hand != SungNote { at: hand.at, ..SungNote::default() });
            })
        });
    }

    /// Puts a note on a pitch.
    pub(crate) fn put_note_on(&mut self, note: usize, pitch: f32, done: bool) {
        self.by_hand("Put a note on a pitch", note, done, |hand| hand.pitch = Some(pitch.clamp(0.0, 127.0)));
    }

    /// Silences a note, or lets it be heard again.
    pub(crate) fn silence_note(&mut self, note: usize) {
        self.by_hand("Silence a note", note, true, |hand| hand.silent = !hand.silent);
    }

    /// The recording on the page, and where it is marked.
    fn marked(&self) -> Option<(Id, Voice, Vec<u32>)> {
        let module = self.doc.module(self.view.voice.as_ref()?.module)?;
        Some((module.id, self.voice(module)?, module.samples.first()?.as_ref()?.slices.clone()))
    }

    /// Marks the start of the note that is selected as a place that an effect of a pattern can
    /// go to, or takes the mark away.
    pub(crate) fn mark_place(&mut self) {
        let Some((note, _)) = self.view.voice.as_ref().and_then(|view| view.note) else { return };
        let Some((id, voice, mut slices)) = self.marked() else { return };
        if note >= voice.notes().notes.len() {
            return;
        }
        let had: Vec<usize> = voice.places_of(note, &slices).collect();
        if had.is_empty() {
            let at = (voice.starts_at(note) as f64 * voice.sung.found.hop).round() as u32;
            let number = slices.iter().filter(|marker| **marker < at).count() + 2;
            if at == 0 {
                self.status = format!("The start of the recording is always a place: {}01", voice::PLACE);
                return;
            }
            slices.push(at);
            self.put_slices(id, 0, "Mark a place".into(), true, slices);
            self.status = format!("{}{number:02X} in the effect column of a pattern goes to this place", voice::PLACE);
        } else {
            let left = slices.iter().enumerate().filter(|(n, _)| !had.contains(n)).map(|(_, marker)| *marker).collect();
            self.put_slices(id, 0, "Take a place away".into(), true, left);
        }
    }

    /// Moves a mark on the page to another hop of the recording: 0 is the first after its start.
    pub(crate) fn move_place(&mut self, place: usize, to: f64, done: bool) {
        let Some((id, voice, slices)) = self.marked() else { return };
        let Some(frames) = self.sample(id, 0).map(|sound| sound.frames()) else { return };
        let to = (to * voice.sung.found.hop).max(0.0) as usize;
        if let Some(slices) = crate::sample::moved(slices, place, to, frames) {
            self.put_slices(id, 0, "Move a place".into(), done, slices);
        }
    }

    pub(crate) fn remove_place(&mut self, place: usize) {
        let Some((id, _, mut slices)) = self.marked().filter(|(.., slices)| place < slices.len()) else { return };
        slices.remove(place);
        self.put_slices(id, 0, "Take a place away".into(), true, slices);
    }

    /// How much the note that is selected keeps of its vibrato, its drift or its slides.
    pub(crate) fn keep_of_note(&mut self, which: usize, share: f32) {
        let Some((note, _)) = self.view.voice.as_ref().and_then(|view| view.note) else { return };
        let label = format!("Change the {} of a note", ["vibrato", "drift", "slides"][which]);
        self.by_hand(&label, note, true, |hand| hand.keeps[which] = Some(share.clamp(0.0, 1.0)));
    }

    /// Has the start of a note (0) or its end (1) heard at this hop. A note that meets it there
    /// has the same end.
    pub(crate) fn move_note_end(&mut self, note: usize, which: usize, to: f64, done: bool) {
        let Some(view) = self.view.voice.as_ref() else { return };
        let Some(voice) = self.doc.module(view.module).and_then(|module| self.voice(module)) else { return };
        let Some(sung) = voice.notes().notes.get(note).map(|note| [note.start, note.end][which] as f64) else { return };
        let ends = &voice.sung.ends;
        // The start of the recording stays where it is.
        let Some(n) = ends.iter().position(|end| end[1] == sung).filter(|n| *n > 0) else { return };
        // Not so close to the ends beside it that it would be sung too fast.
        let least = |n: usize| (ends[n][1] - ends[n - 1][1]) / MOST_FASTER;
        let most = ends.get(n + 1).map_or(sung, |after| after[0] - least(n + 1));
        let later = (to.min(most).max(ends[n - 1][0] + least(n)) - sung) / HOPS;
        self.by_hand("Move the end of a note", note, done, |hand| hand.moved[which] = later);
    }

    /// Takes away what was done by hand: to one note, or to all of them.
    pub(crate) fn put_back(&mut self, note: Option<usize>) {
        if let Some(note) = note {
            return self.by_hand("Put a note back", note, true, |hand| {
                *hand = SungNote { at: hand.at, ..SungNote::default() };
            });
        }
        let Some(id) = self.view.voice.as_ref().map(|view| view.module) else { return };
        self.edit("Put all notes back", |e| {
            e.change_module(id, |module| (module.by_hand, module.cuts) = (Vec::new(), Vec::new()))
        });
    }

    /// Cuts the note that is selected in two where it was clicked, or joins it to the next one.
    /// What was done to it by hand goes for both halves, or for all of the joined note.
    pub(crate) fn cut_note(&mut self, join: bool) {
        let Some(VoiceView { module: id, note: Some((n, at)), .. }) = self.view.voice else { return };
        let Some(voice) = self.doc.module(id).and_then(|module| self.voice(module)) else { return };
        let notes = &voice.notes().notes;
        let Some(note) = notes.get(n).copied() else { return };
        let next = notes.get(n + 1).filter(|next| next.start == note.end);
        let (cut, pieces) = match (join, next) {
            (true, None) => {
                return self.status = "It does not meet a note after it, so there is nothing to join".into();
            }
            (true, Some(next)) => (note.end, vec![(note.start, next.end)]),
            (false, _) => (at as usize, vec![(note.start, at as usize), (at as usize, note.end)]),
        };
        if pieces.iter().any(|(from, to)| to.saturating_sub(*from) < SHORTEST) {
            self.status = "A note that short cannot be cut there".into();
            return;
        }
        let seconds = |hop: usize| hop as f64 / HOPS;
        let gone = seconds(note.start)..seconds(if join { pieces[0].1 } else { note.end });
        let hand = |n: usize| voice.sung.by_hand[n].unwrap_or_default();
        let (hand, last) = (hand(n), if join { hand(n + 1) } else { hand(n) });
        // Where it is cut is heard where it was before.
        let later = if join { 0.0 } else { voice.heard(cut as f64) / HOPS - seconds(cut) };
        let moved = [[hand.moved[0], if join { last.moved[1] } else { later }], [0.0, last.moved[1]]];
        self.edit(if join { "Join two notes" } else { "Cut a note in two" }, |e| {
            e.change_module(id, |module| {
                module.cuts.push(NoteCut { at: seconds(cut), join });
                module.by_hand.retain(|hand| !gone.contains(&hand.at));
                for ((from, to), moved) in pieces.into_iter().zip(moved) {
                    module.by_hand.push(SungNote { at: (seconds(from) + seconds(to)) / 2.0, moved, ..hand });
                }
                module.by_hand.retain(|hand| *hand != SungNote { at: hand.at, ..SungNote::default() });
            })
        });
    }

    /// The notes that a track holds, from where to where in beats, and their steps.
    pub fn held_in(&self, pattern: &Pattern, track: usize) -> Vec<(f64, f64, i32)> {
        let beat = |row: u32, delay: Option<u8>| beat_of(pattern, row, delay);
        let mut held: Vec<(f64, f64, i32)> = Vec::new();
        let mut open = false;
        let cells = pattern.tracks.get(track).into_iter().flat_map(|track| track.cells.range(..pattern.rows));
        for (row, cell) in cells.filter(|(_, cell)| cell.note != Note::None) {
            let at = beat(*row, cell.delay);
            if let Some(last) = held.last_mut().filter(|_| open) {
                last.1 = at;
            }
            open = matches!(cell.note, Note::On(_));
            if let Note::On(step) = cell.note {
                held.push((at, beat(pattern.rows, None), step));
            }
        }
        held
    }
}
