//! The chord progression editor: a series of chords that is written and heard on its own,
//! kept with the project, and put on the chord track of the song.

use crate::{Action, App, Audition};
use noot_core::{Sample, TICKS_PER_BEAT, Tick};
use noot_doc::{Progression, ProgressionChord, bar_ticks};
use noot_music::{Chord, Key};
use std::f64::consts::TAU;
use std::sync::Arc;

/// A progression that comes with the program.
pub struct Common {
    pub name: &'static str,
    /// The key its chords are written in here. It is used on any home note.
    key: &'static str,
    /// Each chord, and how many bars it lasts.
    chords: &'static [(&'static str, Tick)],
}

pub const COMMON: [Common; 6] = [
    Common { name: "Minor pop", key: "A minor", chords: &[("Am", 1), ("F", 1), ("C", 1), ("G", 1)] },
    Common { name: "Four chords", key: "C major", chords: &[("C", 1), ("G", 1), ("Am", 1), ("F", 1)] },
    Common { name: "Jazz turnaround", key: "C major", chords: &[("Dm7", 1), ("G7", 1), ("Cmaj7", 2)] },
    Common { name: "Andalusian cadence", key: "A minor", chords: &[("Am", 1), ("G", 1), ("F", 1), ("E", 1)] },
    Common {
        name: "12-bar blues",
        key: "C major",
        chords: &[("C", 4), ("F", 2), ("C", 2), ("G", 1), ("F", 1), ("C", 2)],
    },
    Common { name: "Fifties", key: "C major", chords: &[("C", 1), ("Am", 1), ("F", 1), ("G", 1)] },
];

impl Common {
    fn key(&self) -> Key {
        self.key.parse().expect("the key of a common progression is a key")
    }

    fn written(&self) -> impl Iterator<Item = (Chord, Tick)> {
        self.chords.iter().map(|(name, bars)| (name.parse().expect("a common progression is made of chords"), *bars))
    }

    /// Its chords as numerals: "i - VI - III - VII".
    pub fn numerals(&self) -> String {
        numerals(self.key(), self.written().map(|(chord, _)| chord))
    }

    /// Its chords on this home note, with bars this long.
    pub fn on(&self, home: u8, bar: Tick) -> Progression {
        let up = home as i32 - self.key().home as i32;
        let chords =
            self.written().map(|(chord, bars)| ProgressionChord { chord: chord.moved(up), length: bars * bar });
        Progression { name: self.name.into(), chords: chords.collect() }
    }
}

/// Chords as numerals of a key, in a line.
pub fn numerals(key: Key, chords: impl Iterator<Item = Chord>) -> String {
    chords.map(|chord| key.numeral(chord)).collect::<Vec<_>>().join(" - ")
}

/// The frames in a second of the built-in sound.
const RATE: f64 = 48_000.0;

/// A progression played on the built-in sound, soft keys, at a tempo: each chord from its
/// root up, in the octave below middle C, over its bass note.
fn sound_of(progression: &Progression, tempo: f64) -> Sample {
    let frame = |tick: Tick| (tick as f64 * 60.0 / (tempo * TICKS_PER_BEAT as f64) * RATE) as usize;
    let mut data = vec![0.0f32; frame(progression.length())];
    let mut start = 0;
    for ProgressionChord { chord, length } in &progression.chords {
        let (from, to) = (frame(start), frame(start + length));
        let bass = 36 + chord.bass.unwrap_or(chord.root) as i32;
        let notes = chord.kind().notes.iter().map(|(_, up)| 48 + chord.root as i32 + *up as i32);
        for step in notes.chain([bass]) {
            let hz = 440.0 * 2f64.powf((step - 69) as f64 / 12.0);
            for (i, out) in data[from..to].iter_mut().enumerate() {
                let (at, left) = (i as f64 / RATE, (to - from - i) as f64 / RATE);
                // A quick rise, a slow fall, and gone by the end of the chord.
                let level = (at / 0.01).min(1.0) * (-1.5 * at).exp() * (left / 0.05).min(1.0);
                let turn = TAU * hz * at;
                *out += (0.1 * level * (turn.sin() + 0.3 * (2.0 * turn).sin() + 0.1 * (3.0 * turn).sin())) as f32;
            }
        }
        start += length;
    }
    Sample { channels: 1, rate: RATE, bits: 32, data, state: Vec::new() }
}

impl App {
    /// A bar of the song, as long as the song starts with.
    fn bar(&self) -> Tick {
        bar_ticks(self.doc.time_signature)
    }

    /// Which chord of the progression is being heard, while it plays.
    pub fn progression_playing(&self) -> Option<usize> {
        let Some((Audition::Progression, frame)) = self.auditioning() else { return None };
        let tick = (frame as f64 / RATE * self.doc.tempo / 60.0 * TICKS_PER_BEAT as f64) as Tick;
        let mut end = 0;
        self.view.progression.chords.iter().position(|chord| {
            end += chord.length;
            tick < end
        })
    }

    fn add_to_progression(&mut self, chord: Chord) {
        let length = self.bar();
        self.view.progression.chords.push(ProgressionChord { chord, length });
    }

    /// Does the action if it is one of the chord progression editor's. Hands it back if it
    /// is not.
    pub(crate) fn progression_action(&mut self, action: Action) -> Result<(), Action> {
        use Action::*;
        match action {
            ToggleChordEditor => self.view.chord_editor ^= true,
            SetProgression(progression) => self.view.progression = progression,
            AddToProgression(chord) => self.add_to_progression(chord),
            TypeChord(name) => match name.parse::<Chord>() {
                Ok(chord) => self.add_to_progression(chord),
                Err(why) => self.status = format!("{why}. A chord is typed as E major, C minor 7, Cm7, F add6 or G/B"),
            },
            LoadCommon(which) => {
                let home = self.key_at_cursor().map_or(0, |key| key.home);
                self.view.progression = COMMON[which].on(home, self.bar());
            }
            SaveProgression => {
                let progression = self.view.progression.clone();
                let label = format!("Save chord progression {}", progression.name);
                self.edit(&label, |e| e.save_progression(progression));
            }
            DeleteProgression(name) => {
                self.edit(&format!("Delete chord progression {name}"), |e| e.remove_progression(&name));
            }
            PlayProgression => {
                if self.audition == Some(Audition::Progression) {
                    self.stop_audition();
                } else if !self.view.progression.chords.is_empty() {
                    let sound = Arc::new(sound_of(&self.view.progression, self.doc.tempo));
                    self.engine.preview(sound.clone(), 0..sound.frames(), false);
                    self.audition = Some(Audition::Progression);
                }
            }
            DropProgression(tick) => {
                let progression = self.view.progression.clone();
                let name = if progression.name.is_empty() { "chords" } else { &progression.name };
                if self.edit(&format!("Put {name} on the chord track"), |e| e.drop_progression(tick, &progression)) {
                    self.status = format!("{name}: on the chord track from bar {}", self.doc.bar_at(tick).number + 1);
                }
            }
            DropProgressionHere => self.run(DropProgression(self.view.song_cursor)),
            other => return Err(other),
        }
        Ok(())
    }
}
