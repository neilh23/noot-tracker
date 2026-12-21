//! How the pattern in the editor follows the chords of the song, and the pattern as it is
//! heard under them.

use crate::{Action, App};
use noot_core::{Step, Tick};
use noot_doc::{Block, Cell, FollowMode, Id, Note, OwnMapping, Pattern};
use noot_music::{Chord, Key};

/// What a note is to the chord helper.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    InChord,
    InKey,
    Outside,
}

/// What the chord helper of the pattern editor goes by, and scale lock with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Helper {
    pub chord: Option<Chord>,
    pub key: Option<Key>,
    /// Whether they are the chord and the key the pattern was written against, and not
    /// those of a place in the song.
    pub reference: bool,
}

impl Helper {
    pub fn tone(&self, step: Step) -> Tone {
        if self.chord.is_some_and(|chord| chord.job_of(step).is_some()) {
            Tone::InChord
        } else if self.key.is_some_and(|key| key.holds(step)) {
            Tone::InKey
        } else {
            Tone::Outside
        }
    }
}

impl App {
    /// Where in the song the row at the cursor of the pattern editor plays, in the time
    /// round of the pattern that is shown as heard. None if the song does not play the
    /// pattern.
    pub fn cursor_in_song(&self) -> Option<Tick> {
        let pattern = self.pattern()?;
        Some(self.heard_from()? + pattern.row_tick(self.view.cursor.row, 0, self.doc.swing))
    }

    /// What the chord helper goes by. For a pattern that changes pitch with the chords it
    /// is the chord and the key the pattern was written against. For any other it is the
    /// chord and the key where the row at the cursor plays in the song, or those at the
    /// cursor of the song editor if the song does not play the pattern.
    pub fn helper(&self) -> Helper {
        let follow = self.pattern().map(|pattern| &pattern.follow).filter(|follow| follow.mode.changes_pitch());
        if let Some((chord, key)) = follow.and_then(|follow| follow.reference) {
            return Helper { chord: Some(chord), key: Some(key), reference: true };
        }
        let at = self.cursor_in_song().unwrap_or(self.view.song_cursor);
        Helper { chord: self.doc.chord_at(at).map(|chord| chord.chord), key: self.doc.key_at(at), reference: false }
    }

    /// The chords of the song, each once with the key in force under it, in the order they
    /// first play: what a pattern may have been written against.
    pub fn harmonies(&self) -> Vec<(Chord, Key)> {
        let mut all = Vec::new();
        for (_, _, harmony) in self.doc.harmony() {
            if !all.contains(&harmony) {
                all.push(harmony);
            }
        }
        all
    }

    /// Where in the song each pass of a pattern begins: every time round of every block
    /// that plays it, in order.
    pub fn passes(&self, pattern: &Pattern) -> Vec<Tick> {
        let length = pattern.length().max(1);
        let original = pattern.base.unwrap_or(pattern.id);
        let family: Vec<Id> = self.doc.variations(original).map(|variation| variation.id).chain([original]).collect();
        let mut passes = Vec::new();
        let blocks = self.doc.lanes.iter().flat_map(|lane| &lane.blocks);
        for block in blocks.filter(|block| family.contains(&block.pattern)) {
            // A block with an order plays the pattern only when its turn comes. A block that
            // starts its pattern again on the bar starts a new pass there.
            let turns = block.order().len().max(1) as i64;
            let plays = |turn: i64| self.doc.pattern_in_turn(block, turn.rem_euclid(turns) as usize) == pattern.id;
            for (from, to, origin) in self.doc.runs(block) {
                let rounds = ((from - origin).div_euclid(length)..).map(|turn| (turn, origin + turn * length));
                let here = rounds.take_while(|(_, pass)| *pass < to).filter(|(turn, _)| plays(*turn));
                passes.extend(here.map(|(_, pass)| pass));
            }
        }
        passes.sort();
        passes
    }

    /// The pass of the pattern in the editor that is shown as it is heard: the one that was
    /// chosen, or the first. None if the song does not play the pattern.
    pub fn heard_from(&self) -> Option<Tick> {
        let passes = self.passes(self.pattern()?);
        self.view.heard_from.filter(|from| passes.contains(from)).or(passes.first().copied())
    }

    /// The note that the engine plays for a cell of a pattern, in the pass of the pattern
    /// that begins at `from`.
    pub fn heard_step(&self, pattern: &Pattern, from: Tick, row: u32, cell: &Cell) -> Option<Step> {
        let Note::On(step) = cell.note else { return None };
        let under = self.doc.harmony_at(from + pattern.note_tick(row, cell, self.doc.swing));
        Some(pattern.follow.heard(step, cell.pin, under))
    }

    /// The names of the chords that play in a stretch of the song, in order: "Am F".
    pub fn chords_under(&self, from: Tick, length: Tick) -> String {
        let under = self.doc.harmony().into_iter().filter(|(start, end, _)| *start < from + length && from < *end);
        let names: Vec<String> = under.map(|(.., (chord, key))| chord.name(Some(key))).collect();
        if names.is_empty() { "no chord".into() } else { names.join(" ") }
    }

    /// Whether a block is to be checked by ear: its pattern follows the smart way and a
    /// chord it plays under is outside the key in force, so that the scale for its passing
    /// notes was guessed.
    pub fn guessed(&self, block: &Block) -> bool {
        let follow = self.doc.pattern(block.pattern).map(|pattern| &pattern.follow);
        let smart = follow.is_some_and(|follow| follow.mode == FollowMode::Smart && follow.reference.is_some());
        let under = |(start, end, _): &(Tick, Tick, (Chord, Key))| *start < block.end() && block.start < *end;
        smart
            && self
                .doc
                .harmony()
                .iter()
                .filter(|stretch| under(stretch))
                .any(|(.., (chord, key))| !key.holds_chord(*chord))
    }

    /// The cell under the cursor of the pattern editor, if it has a note.
    fn note_at_cursor(&self) -> Option<(Step, Cell)> {
        let cursor = self.view.cursor;
        let cell = *self.pattern()?.tracks.get(cursor.track)?.cells.get(&cursor.row)?;
        match cell.note {
            Note::On(step) => Some((step, cell)),
            _ => None,
        }
    }

    fn set_follow(&mut self, mode: FollowMode) {
        let Some(pattern) = self.pattern().cloned() else { return };
        // A pattern that is to change pitch was written against a chord: the one under the
        // first place it plays, or the first chord of the song.
        let mut reference = pattern.follow.reference;
        if mode.changes_pitch() && reference.is_none() {
            let under = self.passes(&pattern).first().and_then(|from| self.doc.harmony_at(*from));
            reference = under.or(self.harmonies().first().copied());
        }
        self.shape(&format!("Follow chords: {}", mode.name()), |pattern| {
            (pattern.follow.mode, pattern.follow.reference) = (mode, reference);
        });
        self.status = match (mode.changes_pitch(), reference) {
            (true, None) => {
                format!("Follow chords: {}. The song has no chords yet, so it plays as written", mode.name())
            }
            (true, Some((chord, key))) => {
                format!("Follow chords: {}, written against {} in {}", mode.name(), chord.name(Some(key)), key.name())
            }
            (false, _) => format!("Follow chords: {}", mode.name()),
        };
    }

    /// Does the action if it is about following chords. Hands it back if it is not.
    pub(crate) fn follow_action(&mut self, action: Action) -> Result<(), Action> {
        use Action::*;
        match action {
            SetFollow(mode) => self.set_follow(mode),
            NextFollow => {
                let now = self.pattern().map_or(FollowMode::Off, |pattern| pattern.follow.mode);
                self.set_follow(FollowMode::ALL[(now as usize + 1) % FollowMode::ALL.len()]);
            }
            SetReference(chord, key) => {
                let label = format!("Written against {} in {}", chord.name(Some(key)), key.name());
                self.shape(&label, |pattern| pattern.follow.reference = Some((chord, key)));
            }
            SetKeepClose(close) => {
                let label = if close { "Keep notes close" } else { "Let notes go the way the root goes" };
                self.shape(label, |pattern| pattern.follow.close = close);
            }
            AddOwnMapping(under) => {
                let Some(pattern) = self.pattern().cloned() else { return Ok(()) };
                let Some((step, _)) = self.note_at_cursor() else {
                    self.status = "Put the cursor on the note that is to play as another under that chord".into();
                    return Ok(());
                };
                let from = step.rem_euclid(12) as u8;
                if pattern.follow.own.iter().any(|own| (own.under, own.from) == (under, from)) {
                    self.status = "That note has a mapping under that chord already".into();
                    return Ok(());
                }
                // It starts as the note that is heard there anyway, to be changed from that.
                let key = self.harmonies().iter().find(|(chord, _)| *chord == under).map_or(Key::C_MAJOR, |h| h.1);
                let to = pattern.follow.heard(step, false, Some((under, key))).rem_euclid(12) as u8;
                self.shape("Add a mapping of my own", |pattern| {
                    pattern.follow.own.push(OwnMapping { under, from, to })
                });
            }
            SetOwnMapping { which, to } => self.shape("Change a mapping of my own", |pattern| {
                if let Some(own) = pattern.follow.own.get_mut(which) {
                    own.to = to % 12;
                }
            }),
            RemoveOwnMapping(which) => self.shape("Remove a mapping of my own", |pattern| {
                if which < pattern.follow.own.len() {
                    pattern.follow.own.remove(which);
                }
            }),
            PinNote if self.view.as_heard => self.status = crate::pattern::AS_HEARD.into(),
            PinNote => match self.note_at_cursor() {
                Some((_, cell)) => {
                    self.write(if cell.pin { "Unpin note" } else { "Pin note" }, false, |cell| cell.pin = !cell.pin);
                    self.status = match cell.pin {
                        true => "The note is not pinned any more: it follows the chords".into(),
                        false => "The note is pinned: the chords never change it".into(),
                    };
                }
                None => self.status = "Put the cursor on a note to pin it".into(),
            },
            ShowAsHeard(on) => self.view.as_heard = on,
            ToggleAsHeard => self.view.as_heard ^= true,
            HearUnder(from) => self.view.heard_from = Some(from),
            ToggleChordHelper => self.view.chord_helper ^= true,
            ToggleScaleLock => {
                self.view.scale_lock ^= true;
                self.status = match (self.view.scale_lock, self.helper().key) {
                    (false, _) => "Scale lock is off".into(),
                    (true, Some(key)) => {
                        format!("Scale lock is on: only the notes of {} can be typed here", key.name())
                    }
                    (true, None) => "Scale lock is on. There is no key here yet, so every note can be typed".into(),
                };
            }
            other => return Err(other),
        }
        Ok(())
    }
}
