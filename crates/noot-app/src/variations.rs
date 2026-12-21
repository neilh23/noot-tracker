//! Variations of a pattern. A variation follows its original and keeps only what is changed
//! in it: the rest of it is the original, shown as ghost notes.

use crate::pattern::AS_HEARD;
use crate::{Action, App, Cursor, Dialog, Selected};
use noot_doc::{Cell, Id, MOST_IN_ORDER, Note, Pattern, over};
use std::sync::Arc;

impl App {
    /// The name a pattern is shown by: with its number once it has variations, "Verse #2".
    pub fn pattern_name(&self, pattern: &Pattern) -> String {
        self.doc.pattern_name(pattern)
    }

    /// The original of the pattern in the editor, if that is a variation.
    pub fn original(&self) -> Option<&Arc<Pattern>> {
        self.pattern().and_then(|pattern| pattern.base).and_then(|id| self.doc.pattern(id))
    }

    /// How many cells of a variation hold something of its own.
    pub fn overwrites(&self, pattern: &Pattern) -> usize {
        pattern.tracks.iter().flat_map(|track| track.cells.values()).filter(|cell| cell.over != 0).count()
    }

    /// The order of a block as it is written: "1 1 1 2". Empty for a block with none.
    pub fn order_text(&self, block: &noot_doc::Block) -> String {
        block.order().iter().map(|number| number.to_string()).collect::<Vec<_>>().join(" ")
    }

    /// Where the blocks of the song are that play a pattern, in words: "3 blocks of the song".
    fn used(&self, pattern: Id) -> String {
        let blocks = self.doc.lanes.iter().flat_map(|lane| &lane.blocks).filter(|block| block.pattern == pattern);
        match blocks.count() {
            0 => "no block of the song".into(),
            1 => "1 block of the song".into(),
            count => format!("{count} blocks of the song"),
        }
    }

    /// Makes a variation of a pattern and shows it in the pattern editor. Made for a block,
    /// that block plays it and the other blocks keep what they had. Made from the list of
    /// patterns, the module or the group plays it.
    fn add_variation(&mut self, of: Id, block: Option<Id>) {
        let Some(pattern) = self.doc.pattern(of).cloned() else { return };
        let mut made = None;
        let added = self.edit(&format!("New variation of {}", pattern.name), |e| {
            let id = e.add_variation(of)?;
            made = Some(id);
            match block {
                Some(block) => e.change_block(block, |b| b.pattern = id),
                None if e.doc().desk(pattern.module).is_none() => e.set_looped(pattern.module, Some(id)),
                None => Ok(()),
            }
        });
        if let Some(variation) = made.filter(|_| added).and_then(|id| self.doc.pattern(id)).cloned() {
            self.show_pattern(Some(variation.id));
            let name = self.pattern_name(&variation);
            self.status = format!("{name} follows {} #1. Only what is changed in it is kept with it", variation.name);
        }
    }

    /// Asks before an original is deleted with its variations: how many there are, and
    /// where each is used.
    fn ask_to_delete(&mut self, pattern: &Pattern) {
        let mut variations: Vec<&Arc<Pattern>> = self.doc.variations(pattern.id).collect();
        variations.sort_by_key(|variation| variation.number);
        let used: Vec<String> =
            variations.iter().map(|v| format!("{} plays in {}", self.pattern_name(v), self.used(v.id))).collect();
        let count = match variations.len() {
            1 => "Its variation goes".to_string(),
            count => format!("Its {count} variations go"),
        };
        let text = format!("{count} with it. {}.", used.join(", "));
        let title = format!("Delete {} and what follows it?", pattern.name);
        let choices =
            vec![("Delete".into(), Action::DeletePatternAnyway(pattern.id)), ("Cancel".into(), Action::CloseDialog)];
        self.dialog = Some(Dialog { title, text, choices });
    }

    fn delete_pattern(&mut self, pattern: &Pattern) {
        let name = self.pattern_name(pattern);
        if self.edit(&format!("Delete {name}"), |e| e.remove_pattern(pattern.id)) {
            // A variation leaves its original in the editor, and any other pattern another of its module.
            self.show_pattern(pattern.base.or(self.doc.first_pattern(pattern.module)));
        }
    }

    /// The variation in the editor, when its cells can be changed. If they cannot, the
    /// status line says why.
    fn variation_to_change(&mut self) -> Option<(Arc<Pattern>, Arc<Pattern>)> {
        if self.view.as_heard {
            self.status = AS_HEARD.into();
            return None;
        }
        match (self.pattern().cloned(), self.original().cloned()) {
            (Some(variation), Some(original)) => Some((variation, original)),
            _ => {
                self.status = "This pattern is not a variation: every note in it is its own".into();
                None
            }
        }
    }

    /// What the variation has overwritten at the cursor, or in the selected cells, is as
    /// the original has it again. With the cursor on a note the note comes back; on another
    /// part of a cell, that part.
    fn clear_overwrites(&mut self) {
        let Some((variation, original)) = self.variation_to_change() else { return };
        let cell_of = |pattern: &Pattern, track: usize, row: u32| {
            pattern.tracks.get(track).and_then(|track| track.cells.get(&row)).copied().unwrap_or_default()
        };
        let mut writes: Vec<(usize, Vec<(u32, Cell)>)> = Vec::new();
        match self.selection() {
            Some(block) => {
                for track in block.tracks.clone().filter(|track| *track < variation.tracks.len()) {
                    writes.push((track, block.rows.clone().map(|row| (row, cell_of(&original, track, row))).collect()));
                }
            }
            None => {
                let Cursor { row, track, part } = self.view.cursor;
                if track >= variation.tracks.len() {
                    return;
                }
                let (mut cell, ghost) = (cell_of(&variation, track, row), cell_of(&original, track, row));
                let left_out = cell.over & over::NOTE != 0 && cell.note == Note::None;
                match part {
                    // A note that was left out comes back with the rest of its cell.
                    0 if left_out => cell = ghost,
                    0 => (cell.note, cell.pin) = (ghost.note, ghost.pin),
                    1 | 2 => cell.volume = ghost.volume,
                    // The effects of a cell are overwritten together, and come back together.
                    _ if crate::pattern::effect_place(part).is_some() => {
                        (cell.effect, cell.more) = (ghost.effect, ghost.more)
                    }
                    6 | 7 => cell.pan = ghost.pan,
                    8 | 9 => cell.delay = ghost.delay,
                    10 | 11 => cell.tune = ghost.tune,
                    12 | 13 => cell.chance = ghost.chance,
                    _ => cell.condition = ghost.condition,
                }
                writes.push((track, vec![(row, cell)]));
            }
        }
        self.edit("Clear overwrites", |e| {
            writes.into_iter().try_for_each(|(track, cells)| e.set_cells(variation.id, track, cells))
        });
    }

    /// Does the action if it is about variations. Hands it back if it is not.
    pub(crate) fn variation_action(&mut self, action: Action) -> Result<(), Action> {
        use Action::*;
        match action {
            AddVariationHere => match self.view.pattern {
                Some(of) => self.add_variation(of, None),
                None => self.status = "There is no pattern to make a variation of".into(),
            },
            AddVariationOfBlock => {
                let Selected::Block(id) = self.view.selected else { return Ok(()) };
                if let Some((_, block)) = self.doc.block(id) {
                    let shown = self.view.pattern;
                    self.add_variation(block.pattern, Some(id));
                    // It is opened to be written in.
                    if self.view.pattern != shown {
                        self.run(ShowTab(crate::Tab::Pattern));
                    }
                }
            }
            DeletePattern(id) => {
                let Some(pattern) = self.doc.pattern(id).cloned() else { return Ok(()) };
                let followed = self.doc.variations(id).next().is_some();
                match followed {
                    true => self.ask_to_delete(&pattern),
                    false => self.delete_pattern(&pattern),
                }
            }
            DeletePatternAnyway(id) => {
                self.dialog = None;
                if let Some(pattern) = self.doc.pattern(id).cloned() {
                    self.delete_pattern(&pattern);
                }
            }
            MakeVariationUnique => {
                let Some(pattern) = self.pattern().filter(|pattern| pattern.base.is_some()).cloned() else {
                    self.status = "This pattern is not a variation: it is a pattern of its own already".into();
                    return Ok(());
                };
                // "Beat #2" becomes "Beat 2", or the next name that no pattern of the module has.
                let taken = |name: &str| self.doc.patterns.iter().any(|p| p.module == pattern.module && p.name == name);
                let mut names = (pattern.number..).map(|n| format!("{} {n}", pattern.name));
                let (was, name) = (self.pattern_name(&pattern), names.find(|name| !taken(name)).unwrap());
                if self.edit(&format!("Make {was} a pattern of its own"), |e| e.make_real(pattern.id, &name)) {
                    self.status =
                        format!("{was} is now {name}, a pattern of its own: it follows {} no longer", pattern.name);
                }
            }
            ClearOverwrites => self.clear_overwrites(),
            ClearAllOverwrites => {
                let Some((variation, original)) = self.variation_to_change() else { return Ok(()) };
                let name = self.pattern_name(&variation);
                self.edit(&format!("Clear all that {name} has of its own"), |e| {
                    // Every cell of the variation is as the original has it again.
                    for (track, own) in variation.tracks.iter().enumerate() {
                        let ghost = |row: &u32| original.tracks[track].cells.get(row).copied().unwrap_or_default();
                        let rows = own.cells.iter().filter(|(_, cell)| cell.over != 0).map(|(row, _)| *row);
                        e.set_cells(variation.id, track, rows.map(|row| (row, ghost(&row))).collect())?;
                    }
                    Ok(())
                });
            }
            ToggleGhosts => self.view.hide_ghosts ^= true,
            InsertRow | RemoveRow if self.view.as_heard => self.status = AS_HEARD.into(),
            InsertRow | RemoveRow => {
                let (Some(pattern), Cursor { row, track, .. }) = (self.pattern().cloned(), self.view.cursor) else {
                    return Ok(());
                };
                if track >= pattern.tracks.len() || self.draws_lines() {
                    self.status = "A row is put into a track of notes, or taken out of one".into();
                    return Ok(());
                }
                let (label, by) = if action == InsertRow { ("Put a row in", 1) } else { ("Take a row out", -1) };
                self.edit(label, |e| e.shift_rows(pattern.id, track, row, by));
                self.view.anchor = None;
            }
            SetBlockOrder { id, order } => {
                let Some(pattern) = self.doc.block(id).and_then(|(_, block)| self.doc.pattern(block.pattern)) else {
                    return Ok(());
                };
                let original = pattern.base.unwrap_or(pattern.id);
                let numbers: Result<Vec<u8>, _> = order.split_whitespace().map(str::parse::<u8>).collect();
                let has = |number: u8| number == 1 || self.doc.variations(original).any(|v| v.number == number as u32);
                let name = pattern.name.clone();
                match numbers {
                    Err(_) => self.status = "An order is the numbers of variations, as in 1 1 1 2".into(),
                    Ok(numbers) if numbers.len() > MOST_IN_ORDER => {
                        self.status = format!("An order has {MOST_IN_ORDER} turns at the most");
                    }
                    Ok(numbers) => match numbers.iter().find(|number| !has(**number)) {
                        Some(number) => self.status = format!("{name} has no variation #{number}"),
                        None => {
                            let mut turns = [0; MOST_IN_ORDER];
                            turns[..numbers.len()].copy_from_slice(&numbers);
                            let label = match numbers.is_empty() {
                                true => format!("A block of {name} plays it every time"),
                                false => format!("A block of {name} plays {order} in turn"),
                            };
                            // On the one lane of a group each module plays its own
                            // variation of that number, or its original if it has none.
                            let all = self.partners(id);
                            self.edit(&label, |e| {
                                all.into_iter().try_for_each(|id| e.change_block(id, |b| b.order = turns))
                            });
                        }
                    },
                }
            }
            other => return Err(other),
        }
        Ok(())
    }
}
