//! The modules that sing: the words in their slots, the slot each track sings, the words
//! that were put right, and where the syllables of a line fall in a pattern.

use crate::{App, Tab};
use noot_doc::{Effect, Id, Module, Note, Pattern};
use noot_module_api::{sung::WORDS, text_slots};
use noot_sung::Reading;
use std::collections::BTreeMap;
use std::sync::Arc;

/// What is shown for a note of a line: its letters, or that it is a breath, where breaths are
/// taken.
fn shown_as(note: &noot_sung::Note, breaths: bool) -> &str {
    if breaths && note.breath { noot_sung::BREATH } else { &note.letters }
}

impl App {
    /// How many text slots a module has. A module that does not sing has none.
    pub fn text_slots(&self, module: &Module) -> usize {
        self.table(&module.kind).map_or(0, |table| text_slots(table.parts.as_slice()))
    }

    /// The module that sings the patterns of a module or of a group: the first that plays
    /// them and has text slots.
    pub fn singer(&self, part: Id) -> Option<&Arc<Module>> {
        self.doc.players(part).find(|module| self.text_slots(module) > 0)
    }

    /// How the line of words in a slot of a module is read.
    pub fn sung(&self, module: &Module, slot: usize) -> Reading {
        self.read_line(module, slot, module.text.get(slot).map_or("", String::as_str)).reading
    }

    /// A setting of a module by its name: its value, and how many beats it is held at.
    fn setting_named(&self, module: &Module, name: &str) -> Option<(f32, Option<f32>)> {
        let params = self.descriptor(&module.kind)?.params.as_slice();
        let param = params.iter().position(|param| param.name.as_str() == name)?;
        Some((module.params.get(param).copied().unwrap_or(params[param].default), module.beats.get(&param).copied()))
    }

    /// Whether a module that sings takes a breath at a comma: its breaths are not at nothing.
    pub fn takes_breaths(&self, module: &Module) -> bool {
        self.setting_named(module, "breaths").is_some_and(|(breaths, _)| breaths > 0.0)
    }

    /// The root note of a module that sings: a line with no pitches is drawn there.
    pub fn root_note(&self, module: &Module) -> f32 {
        self.setting_named(module, "root note").map_or(60.0, |(note, _)| note.round())
    }

    /// The slot that a track of the patterns of a module sings. None for a module that does
    /// not sing, and for one whose slots are fixed: there each slot has a key of its own.
    pub fn track_slot(&self, module: &Module, track: usize) -> Option<usize> {
        let fixed = self.setting_named(module, "slots").is_some_and(|(fixed, _)| fixed.round() == 1.0);
        let last = self.text_slots(module).checked_sub(1).filter(|_| !fixed)?;
        Some(module.sings.get(track).copied().unwrap_or(track).min(last))
    }

    /// The slot that a track of a pattern sings in a row: the one that the last W before it
    /// says, or else the slot that the track has. None where `track_slot` is.
    pub fn slot_at(&self, module: &Module, pattern: &Pattern, track: usize, row: u32) -> Option<usize> {
        let own = self.track_slot(module, track)?;
        let cells = pattern.tracks.get(track).into_iter().flat_map(|track| track.cells.range(..=row).rev());
        let mut changes = cells.filter_map(|(_, cell)| cell.effects().find(|effect| effect.command == WORDS));
        let number = changes.next().map_or(0, |effect| effect.value as usize);
        Some(number.checked_sub(1).map_or(own, |slot| slot.min(self.text_slots(module) - 1)))
    }

    /// What the note keys sing: a slot, and the effect that goes to a syllable of it. In the
    /// pattern editor it is what a note at the cursor sings, and elsewhere the slot that the
    /// full view shows.
    pub(crate) fn what_the_keys_sing(&self) -> (usize, Option<Effect>) {
        let Some(id) = self.keys_play() else { return (0, None) };
        let singer = self.doc.part_of(id).map_or(self.doc.module(id), |part| self.singer(part));
        let Some(module) = singer else { return (0, None) };
        let Some(pattern) = self.pattern().filter(|_| self.view.tab == Tab::Pattern) else {
            return (self.view.slot.min(self.text_slots(module).saturating_sub(1)), None);
        };
        let cursor = self.view.cursor;
        let own = self.slot_at(module, pattern, cursor.track, cursor.row).unwrap_or(0);
        // A recording goes where the music is, not to the cursor: its notes sing the syllables
        // in turn.
        if self.recording_notes() {
            return (own, None);
        }
        // The key puts a note at the cursor, if there is none yet.
        let mut pattern = Pattern::clone(pattern);
        let Some(track) = pattern.tracks.get_mut(cursor.track) else { return (own, None) };
        let cell = Arc::make_mut(track).cells.entry(cursor.row).or_default();
        if !matches!(cell.note, Note::On(_)) {
            cell.note = Note::On(60);
        }
        let Some((slot, number)) = self.sings(&pattern, cursor.track).1.remove(&cursor.row) else { return (own, None) };
        let effect = self.letter(module, "Syllable").zip(u8::try_from(number).ok());
        (slot, effect.map(|(command, value)| Effect { command, value }))
    }

    /// The letter of an effect of a note that the module lists, by its name.
    fn letter(&self, module: &Module, name: &str) -> Option<char> {
        let effects = self.table(&module.kind)?.listing.effects.as_slice();
        char::from_u32(effects.iter().find(|effect| effect.name.as_str() == name)?.letter)
    }

    /// How many rows of a pattern a step of the lines of its module lasts.
    pub fn rows_in_a_step(&self, pattern: &Pattern) -> f32 {
        let step = self.singer(pattern.module).and_then(|module| self.setting_named(module, "step"));
        let beats = match step {
            Some((_, Some(beats))) => beats,
            Some((ms, None)) => ms / 60_000.0 * self.doc.tempo as f32,
            None => 0.25,
        };
        beats * noot_core::TICKS_PER_BEAT as f32 / crate::row_ticks(pattern) as f32
    }

    /// What a track of a pattern sings: the letters of each syllable, at the row it starts
    /// in. Nothing for a module that does not sing.
    pub fn sung_in(&self, pattern: &Pattern, track: usize) -> BTreeMap<u32, String> {
        self.sings(pattern, track).0
    }

    /// What `sung_in` gives, and the slot and the syllable of each note that does not start a
    /// line: one that sings a syllable, or that slides. Syllables are counted from 1.
    fn sings(&self, pattern: &Pattern, track: usize) -> (BTreeMap<u32, String>, BTreeMap<u32, (usize, usize)>) {
        let (mut shown, mut numbers) = (BTreeMap::new(), BTreeMap::new());
        let (Some(module), Some(cells)) = (self.singer(pattern.module), pattern.tracks.get(track)) else {
            return (shown, numbers);
        };
        let (slide, goes_to) = (self.letter(module, "Slide"), self.letter(module, "Syllable"));
        let first_key = self.setting_named(module, "first key").map_or(60, |(key, _)| key.round() as i32);
        let stops = self.setting_named(module, "after the last").is_some_and(|(stop, _)| stop.round() == 1.0);
        let breaths = self.takes_breaths(module);
        // The line of each slot that the track gets to.
        let mut lines: BTreeMap<usize, Reading> = BTreeMap::new();
        let rows = self.rows_in_a_step(pattern).max(0.01);
        // A silence with no breath has no letters, and writes nothing.
        let mut write = |row: f32, letters: &str| {
            if !letters.is_empty() {
                let cell: &mut String = shown.entry(row as u32).or_default();
                cell.push_str(letters);
            }
        };
        // The line that is being sung: its slot, which of its notes it has got to, the row that
        // note started at, and whether the key is still down.
        let mut singing: Option<(usize, usize, f32, bool)> = None;
        // In a slot where each note sings a syllable: the next one, and the slot and the number
        // of the one that is sung.
        let (mut place, mut held) = (0, None);
        for row in 0..=pattern.rows {
            // The notes that have a length end by themselves, and the next one starts.
            while let Some((slot, at, started, key_down)) = &mut singing {
                let notes = &lines[slot].notes;
                let lasts = match notes[*at].steps {
                    Some(steps) => steps,
                    None if *key_down => break,
                    None => 1.0,
                };
                let next = *started + lasts * rows;
                if next > row as f32 + 0.001 || next >= pattern.rows as f32 {
                    break;
                }
                (*at, *started) = (*at + 1, next);
                match notes.get(*at) {
                    Some(note) => write(next + 0.001, shown_as(note, breaths)),
                    None => singing = None,
                }
            }
            let Some(cell) = cells.cells.get(&row) else { continue };
            let effect = |letter: Option<char>| cell.effects().find(|effect| Some(effect.command) == letter);
            if effect(Some(WORDS)).is_some() {
                place = 0;
            }
            match cell.note {
                // A note that slides carries on with the line, or keeps the syllable.
                Note::On(_) if effect(slide).is_some() && (singing.is_some() || held.is_some()) => {
                    singing.iter_mut().for_each(|(.., key_down)| *key_down = true);
                    let line = singing.as_ref().map(|(slot, at, ..)| {
                        let before = lines[slot].notes[..*at].iter().filter(|note| !note.sounds.is_empty());
                        (*slot, before.count() + 1)
                    });
                    numbers.extend(line.or(held).map(|sung| (row, sung)));
                }
                Note::On(step) => {
                    let of_the_track = self.slot_at(module, pattern, track, row);
                    let of_the_key =
                        || usize::try_from(step - first_key).ok().filter(|slot| *slot < self.text_slots(module));
                    let Some(slot) = of_the_track.or_else(of_the_key) else {
                        (singing, held) = (None, None);
                        continue;
                    };
                    let line = lines.entry(slot).or_insert_with(|| self.sung(module, slot));
                    if of_the_track.is_none() || !module.by_note.contains(&slot) {
                        // A slot with no words sings "ah".
                        write(row as f32, line.notes.first().map_or("ah", |note| shown_as(note, breaths)));
                        singing = (!line.notes.is_empty()).then_some((slot, 0, row as f32, true));
                        held = None;
                        continue;
                    }
                    // The note sings the next syllable of the line. A slot with no words sings
                    // "ah". A breath is a syllable, and a silence is not.
                    let written = line.notes.iter().filter(|note| !note.sounds.is_empty() || (breaths && note.breath));
                    let syllables: Vec<&str> = match line.notes.is_empty() {
                        true => vec!["ah"],
                        false => written.map(|note| shown_as(note, breaths)).collect(),
                    };
                    let at = effect(goes_to).map_or(place, |effect| (effect.value as usize).saturating_sub(1));
                    numbers.insert(row, (slot, at + 1));
                    // After the last syllable the line starts again, or the track stops.
                    if syllables.is_empty() || (at >= syllables.len() && stops) {
                        continue;
                    }
                    write(row as f32, syllables[at % syllables.len()]);
                    place = at % syllables.len() + 1;
                    (singing, held) = (None, Some((slot, place)));
                }
                Note::Off => {
                    if let Some((slot, at, started, key_down)) = &mut singing {
                        *key_down = false;
                        // The note that was held ends here, and what is in round brackets starts.
                        let notes = &lines[slot].notes;
                        if notes[*at].steps.is_none() {
                            (*at, *started) = (*at + 1, row as f32);
                            match notes.get(*at) {
                                Some(note) => write(row as f32, shown_as(note, breaths)),
                                None => singing = None,
                            }
                        }
                    }
                }
                Note::Cut => (singing, held) = (None, None),
                Note::None => {}
            }
        }
        (shown, numbers)
    }

    pub(crate) fn set_words(&mut self, module: Id, slot: usize, text: String, done: bool) {
        let label = format!("Change the words of slot {} of {}", slot + 1, self.module_name(module));
        self.drag(label, done, |e| {
            e.change_module(module, |m| {
                m.text.resize(m.text.len().max(slot + 1), String::new());
                m.text[slot] = text;
                // Only the slots up to the last one with words are kept.
                while m.text.last().is_some_and(String::is_empty) {
                    m.text.pop();
                }
            })
        });
    }

    pub(crate) fn set_lyrics(&mut self, module: Id, text: &str) {
        let Some(slots) = self.doc.module(module).map(|module| self.text_slots(module)) else { return };
        let mut lines: Vec<String> = text.lines().take(slots).map(|line| line.trim().to_string()).collect();
        while lines.last().is_some_and(String::is_empty) {
            lines.pop();
        }
        if self.doc.module(module).is_some_and(|module| module.text == lines) {
            return;
        }
        let label = format!("Change the lyrics of {}", self.module_name(module));
        self.edit(&label, |e| e.change_module(module, |m| m.text = lines));
    }

    pub(crate) fn sing_by_note(&mut self, module: Id, slot: usize, on: bool) {
        let (name, slot_number) = (self.module_name(module), slot + 1);
        let label = match on {
            true => format!("Sing slot {slot_number} of {name} a syllable for each note"),
            false => format!("Sing slot {slot_number} of {name} as a line"),
        };
        self.edit(&label, |e| {
            e.change_module(module, |m| {
                m.by_note.retain(|other| *other != slot);
                if on {
                    m.by_note.push(slot);
                    m.by_note.sort_unstable();
                }
            })
        });
    }

    pub(crate) fn sing_all_by_note(&mut self, module: Id, on: bool) {
        let Some(slots) = self.doc.module(module).map(|module| self.text_slots(module)) else { return };
        let by_note: Vec<usize> = if on { (0..slots).collect() } else { Vec::new() };
        if self.doc.module(module).is_some_and(|module| module.by_note == by_note) {
            return;
        }
        let label = match on {
            true => format!("Sing every slot of {} a syllable for each note", self.module_name(module)),
            false => format!("Sing every slot of {} as a line", self.module_name(module)),
        };
        self.edit(&label, |e| e.change_module(module, |m| m.by_note = by_note));
    }

    pub(crate) fn sing_slot(&mut self, module: Id, track: usize, slot: usize) {
        let label = format!("Give track {} of {} slot {}", track + 1, self.module_name(module), slot + 1);
        self.edit(&label, |e| {
            e.change_module(module, |m| {
                // A track that is not listed sings the slot of its own number.
                let listed = m.sings.len();
                m.sings.extend(listed..=track.max(listed));
                m.sings[track] = slot;
                while m.sings.last().is_some_and(|slot| *slot == m.sings.len() - 1) {
                    m.sings.pop();
                }
            })
        });
    }

    pub(crate) fn say_as(&mut self, word: &str, sounds: &str) {
        let word = word.trim().to_lowercase();
        let mut said = self.doc.said.clone();
        let label = match sounds.trim() {
            "" => {
                said.remove(&word);
                format!("Read \"{word}\" as the program does")
            }
            sounds if noot_sung::typed(sounds).is_empty() => {
                self.status = format!("\"{sounds}\" has no sounds in it. Sounds are written like this: m ee - k oo");
                return;
            }
            sounds => {
                said.insert(word.clone(), sounds.to_string());
                format!("Say \"{word}\" as \"{sounds}\"")
            }
        };
        self.edit(&label, |e| e.set_said(said));
    }
}
