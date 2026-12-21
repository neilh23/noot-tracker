//! The chord track: the key of the song, its chords and its changes of key.

use crate::{Action, App, Selected};
use noot_core::Tick;
use noot_doc::{Edit, Id, SongChord};
use noot_music::{Chord, Key};

/// What the key picker chooses a key for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum KeyFor {
    /// The key the song starts in.
    Song,
    /// A new change of key at this place in the song.
    New(Tick),
    /// The change of key with this id.
    Change(Id),
}

/// The key picker, and what is chosen in it so far.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeyPicker {
    pub target: KeyFor,
    pub key: Key,
    /// The chords that the key reaches are moved as far as the home note moves.
    pub chords: bool,
}

impl App {
    /// The place in the song that the transport shows the key and the chord of: where the
    /// song has got to, or where it would start from.
    fn place_now(&self) -> Tick {
        self.song_position().unwrap_or(self.view.song_cursor)
    }

    /// The key in force at the cursor of the song editor: the key that the chord progression
    /// editor writes in.
    pub fn key_at_cursor(&self) -> Option<Key> {
        self.doc.key_at(self.view.song_cursor)
    }

    pub fn key_now(&self) -> Option<Key> {
        self.doc.key_at(self.place_now())
    }

    pub fn chord_now(&self) -> Option<Chord> {
        self.doc.chord_at(self.place_now()).map(|chord| chord.chord)
    }

    /// The place in the song that a key is chosen for.
    pub fn key_place(&self, target: KeyFor) -> Option<Tick> {
        match target {
            KeyFor::Song => Some(0),
            KeyFor::New(tick) => Some(tick),
            KeyFor::Change(id) => self.doc.key_changes.iter().find(|change| change.id == id).map(|change| change.tick),
        }
    }

    /// The key in force now at the place that a key is chosen for.
    pub fn key_before(&self, target: KeyFor) -> Option<Key> {
        self.doc.key_at(self.key_place(target)?)
    }

    fn choose_key(edit: &mut Edit, picker: KeyPicker) -> Result<Id, String> {
        match picker.target {
            KeyFor::Song => edit.set_key(Some(picker.key), picker.chords).map(|_| 0),
            KeyFor::New(tick) => edit.add_key_change(tick, picker.key, picker.chords),
            KeyFor::Change(id) => edit.set_key_change(id, picker.key, picker.chords).map(|_| id),
        }
    }

    /// The chords that the key picker moves if it is told to move the chords too: each as
    /// it is, and what it would become.
    pub fn chords_moved_by(&self, picker: KeyPicker) -> Vec<(SongChord, Chord)> {
        let mut edit = Edit::new(&self.doc);
        if Self::choose_key(&mut edit, KeyPicker { chords: true, ..picker }).is_err() {
            return Vec::new();
        }
        let moved = self.doc.chords.iter().zip(&edit.doc().chords).filter(|(was, now)| was.chord != now.chord);
        moved.map(|(was, now)| (*was, now.chord)).collect()
    }

    /// Does the action if it is one of the chord track's. Hands it back if it is not.
    pub(crate) fn chord_action(&mut self, action: Action) -> Result<(), Action> {
        use Action::*;
        match action {
            ShowKeyPicker(target) => {
                let target = match target {
                    KeyFor::New(tick) if tick <= 0 => KeyFor::Song,
                    other => other,
                };
                if self.key_place(target).is_some() {
                    let key = self.key_before(target).unwrap_or(Key::C_MAJOR);
                    self.key_picker = Some(KeyPicker { target, key, chords: matches!(target, KeyFor::New(_)) });
                }
            }
            SetSongKey => self.run(ShowKeyPicker(KeyFor::Song)),
            AddKeyChangeHere => self.run(ShowKeyPicker(KeyFor::New(self.view.song_cursor))),
            SetKeyPicker(picker) if self.key_picker.is_some() => self.key_picker = Some(picker),
            SetKeyPicker(_) => {}
            CloseKeyPicker => self.key_picker = None,
            ChooseKey => {
                let Some(picker) = self.key_picker.take() else { return Ok(()) };
                let moved = if picker.chords { self.chords_moved_by(picker).len() } else { 0 };
                let (name, before) = (picker.key.name(), self.key_before(picker.target));
                let label = match picker.target {
                    KeyFor::Song => format!("Set the key to {name}"),
                    KeyFor::New(_) => format!("Add a change of key to {name}"),
                    KeyFor::Change(_) => format!("Change a change of key to {name}"),
                };
                let mut id = 0;
                if self.edit(&label, |e| Self::choose_key(e, picker).map(|change| id = change)) {
                    if id != 0 {
                        self.view.selected = Selected::KeyChange(id);
                    }
                    let from = before.map_or(String::new(), |before| format!("{} to ", before.name()));
                    let chords = match moved {
                        0 => String::new(),
                        1 => ", 1 chord moved with it".into(),
                        moved => format!(", {moved} chords moved with it"),
                    };
                    self.status = format!("Key: {from}{name}{chords}");
                }
            }
            MoveKeyChange { id, tick, done } => {
                self.drag("Move a change of key".into(), done, |e| e.change_key_change(id, |c| c.tick = tick.max(1)));
            }

            AddChord { start, length, chord } => {
                let mut id = 0;
                if self.edit(&format!("Add chord {chord}"), |e| e.add_chord(start, length, chord).map(|new| id = new)) {
                    self.view.selected = Selected::Chord(id);
                }
            }
            AddChordAt(tick) => {
                // The home chord of the key, to the end of the bar or up to the next chord.
                let bar = self.doc.bar_at(tick);
                let next = self.doc.chords.iter().map(|chord| chord.start).find(|start| *start > tick);
                let length = (bar.start + bar.length).min(next.unwrap_or(Tick::MAX)) - tick;
                let chord = self.doc.key_at(tick).unwrap_or(Key::C_MAJOR).chords()[0];
                self.run(AddChord { start: tick, length, chord });
            }
            AddChordHere => self.run(AddChordAt(self.view.song_cursor)),
            NameChord { id, name } => match name.parse::<Chord>() {
                Ok(chord) => {
                    self.edit(&format!("Change chord to {chord}"), |e| e.change_chord(id, |c| c.chord = chord));
                }
                Err(why) => self.status = format!("{why}. A chord is typed as E major, C minor 7, Cm7, F add6 or G/B"),
            },
            MoveChord { id, start, done } => {
                self.drag("Move chord".into(), done, |e| e.move_chord(id, start.max(0)));
            }
            ResizeChord { id, length, done } => {
                self.drag("Resize chord".into(), done, |e| e.change_chord(id, |c| c.length = length.max(1)));
            }
            other => return Err(other),
        }
        Ok(())
    }
}
