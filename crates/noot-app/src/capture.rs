//! Capture: what is played on the keys is always remembered, recorded or not, and the last
//! of it becomes a pattern when that is asked for.

use crate::pattern::MAX_ROWS;
use crate::record_notes::NoteTake;
use crate::{Action, App, TAP_KEY, Tab, counted, row_ticks};
use noot_core::{TICKS_PER_BEAT, Tick};
use noot_doc::{Follow, FollowMode, Id, Slot};
use noot_engine::Played;
use std::collections::BTreeSet;

/// The most key moves that are remembered.
const MOST: usize = 8192;

/// How many bars back capture goes, for the choice on the settings page.
pub const CAPTURE_BARS: [u32; 4] = [4, 8, 16, 32];

/// A key that went down or up.
#[derive(Clone, Copy)]
pub(crate) struct Remembered {
    note: Played,
    /// The song played, and not the patterns.
    song: bool,
}

/// What was played last, as whole bars.
struct Phrase {
    notes: Vec<Played>,
    /// Where it starts, in ticks on the clock the notes have.
    start: f64,
    bars: i64,
    rows_per_beat: u32,
    time_signature: (u32, u32),
    /// The song played.
    song: bool,
}

impl App {
    pub(crate) fn remember_notes(&mut self, played: &[Played]) {
        let notes = played.iter().filter(|note| note.key != TAP_KEY);
        self.remembered.extend(notes.map(|note| Remembered { note: *note, song: self.playing_song }));
        let spare = self.remembered.len().saturating_sub(MOST);
        self.remembered.drain(..spare);
    }

    /// There is something to capture.
    pub fn can_capture(&self) -> bool {
        self.remembered.iter().any(|played| played.note.on && self.doc.module(played.note.module).is_some())
    }

    /// The last thing that was played: back to a pause of two bars or a jump of the song, and
    /// no further than the settings say.
    fn phrase(&self) -> Option<Phrase> {
        let there = |played: &&Remembered| self.doc.module(played.note.module).is_some();
        let all: Vec<Remembered> = self.remembered.iter().filter(there).copied().collect();
        let last = *all.iter().rfind(|played| played.note.on)?;
        // The rows and the bars are those of the pattern the module plays already.
        let like = self.doc.part_of(last.note.module).and_then(|part| self.doc.looped(part));
        let like = like.and_then(|id| self.doc.pattern(id));
        let rows_per_beat = like.map_or(4, |pattern| pattern.rows_per_beat);
        let in_song = last.song && last.note.running;
        let time_signature = match in_song {
            true => self.doc.bar_at(last.note.at as Tick).time_signature,
            false => like.map_or(self.doc.time_signature, |pattern| pattern.time_signature),
        };
        let bar = (TICKS_PER_BEAT * 4 * time_signature.0 as Tick / time_signature.1.max(1) as Tick) as f64;
        let row = TICKS_PER_BEAT as f64 / rows_per_beat.max(1) as f64;

        let mut first = all.len() - 1;
        while first > 0 {
            let (before, next) = (all[first - 1], all[first]);
            let goes_on = before.song == next.song && before.note.running == next.note.running;
            // While a key is held there is no pause: the next thing is that it goes up.
            let pause = next.note.at - before.note.at;
            let too_old = last.note.at - before.note.at > self.settings.live.capture_bars as f64 * bar;
            if !goes_on || pause < 0.0 || (next.note.on && pause > 2.0 * bar) || too_old {
                break;
            }
            first -= 1;
        }
        // When each was played, not when it was heard.
        let mut notes: Vec<Played> = all[first..].iter().map(|played| played.note).collect();
        notes.iter_mut().for_each(|note| note.at -= self.heard_late(note));
        let start = notes.iter().find(|note| note.on)?.at;
        let start = match (last.note.running, in_song) {
            // With nothing playing, the first note is where the first bar starts.
            (false, _) => start,
            (true, true) => self.doc.bar_at((start + row / 2.0) as Tick).start as f64,
            (true, false) => ((start + row / 2.0) / bar).floor() * bar,
        };
        let until = notes.iter().rfind(|note| note.on)?.at;
        let bars = ((until - start + row / 2.0) / bar).floor() as i64 + 1;
        let mut phrase = Phrase { notes, start, bars, rows_per_beat, time_signature, song: in_song };
        phrase.keep_the_last_round(bar, row);
        let (start, end) = (phrase.start, phrase.start + phrase.bars as f64 * bar);
        phrase.notes.retain(|note| note.at >= start - row / 2.0 && (!note.on || note.at < end - row / 2.0));
        for note in &mut phrase.notes {
            note.at = (note.at - start).clamp(0.0, end - start - 1.0);
        }
        Some(phrase)
    }

    /// Makes what was played last a pattern of each part that was played.
    pub(crate) fn capture(&mut self) {
        let Some(phrase) = self.phrase() else {
            self.status = "Nothing has been played yet. Play something on the keys, and then capture it".into();
            return;
        };
        let players: BTreeSet<Id> = phrase.notes.iter().filter(|note| note.on).map(|note| note.module).collect();
        let rows = phrase.rows_per_beat as i64 * 4 * phrase.time_signature.0 as i64 * phrase.bars;
        let rows = (rows as u32).div_ceil(phrase.time_signature.1.max(1)).clamp(1, MAX_ROWS);
        let reference = self.doc.harmony_at(phrase.start as Tick).filter(|_| phrase.song);
        let label = "Capture what was played";
        self.dragging = None;
        let mut made = Vec::new();
        for player in players {
            let Some(part) = self.doc.part_of(player) else { continue };
            let like = self.doc.looped(part).and_then(|id| self.doc.pattern(id)).cloned();
            let count = self.doc.patterns.iter().filter(|p| p.module == part && p.name.starts_with("Captured")).count();
            let name = format!("Captured {}", count + 1);
            // The chord it was played under is the one it was written against.
            let mode = like.as_ref().map_or(FollowMode::Off, |pattern| pattern.follow.mode);
            let follow = match reference {
                Some(_) if mode != FollowMode::Off => Follow { mode, reference, ..Follow::default() },
                _ => Follow::default(),
            };
            let mut id = 0;
            self.drag(label.into(), false, |e| {
                id = e.add_pattern(part, &name, rows, phrase.rows_per_beat, 1)?;
                e.change_pattern(id, |pattern| {
                    // It was played against straight rows, and is played back as it was.
                    (pattern.time_signature, pattern.swing) = (phrase.time_signature, Some(0));
                    pattern.follow = follow;
                })?;
                e.set_looped(part, Some(id))
            });
            let Some(pattern) = self.doc.pattern(id).cloned() else { return };
            let mut take = NoteTake::new(id, 0);
            take.waiting = phrase.notes.iter().filter(|note| note.module == player).copied().collect();
            // They have been brought back to when they were played.
            let late: Vec<f64> = take.waiting.iter().map(|note| self.heard_late(note)).collect();
            take.waiting.iter_mut().zip(late).for_each(|(note, late)| note.at += late);
            take.once = true;
            self.write_notes(&mut take, label, false, pattern.rows as f64 * row_ticks(&pattern) as f64);
            made.push((part, id));
        }
        let notes = counted(phrase.notes.iter().filter(|note| note.on).count(), "note");
        let names: Vec<String> = made.iter().map(|(part, _)| self.name_of(*part)).collect();
        let bars = counted(phrase.bars as usize, "bar");
        let mut said = format!("Captured {bars} of {}: {notes}", names.join(" and "));
        if self.view.tab == Tab::Song && self.view.launcher {
            said += &self.put_in_the_launcher(&made, label);
        }
        self.dragging = None;
        self.show_pattern(made.first().map(|(_, pattern)| *pattern));
        self.status = said;
    }

    /// Puts patterns that were just captured in one scene: the one that is chosen if it has
    /// room, or else the first that has, or a new one. If the launcher plays, they start.
    fn put_in_the_launcher(&mut self, made: &[(Id, Id)], label: &str) -> String {
        let room = |scene: &&noot_doc::Scene| made.iter().all(|(part, _)| !scene.slots.contains_key(part));
        let chosen = self.view.clip.and_then(|(scene, _)| self.doc.launcher.scene(scene)).filter(room);
        let mut scene = chosen.or(self.doc.launcher.scenes.iter().find(room)).map(|scene| scene.id);
        let name = format!("Scene {}", self.doc.launcher.scenes.len() + 1);
        self.drag(label.into(), false, |e| {
            let at = *scene.get_or_insert_with(|| e.add_scene(&name));
            made.iter().try_for_each(|(_, pattern)| e.put_in_slot(at, Slot { pattern: *pattern, follow: None }))
        });
        let Some(scene) = scene.and_then(|scene| self.doc.launcher.scene(scene)).cloned() else { return String::new() };
        self.view.clip = made.first().map(|(part, _)| (scene.id, *part));
        if self.launching() {
            made.iter().for_each(|(part, _)| self.run(Action::Launch { scene: scene.id, part: *part }));
        }
        format!(", in {}", scene.name)
    }
}

impl Phrase {
    /// Something that was played round and round is kept once: the last whole time round.
    fn keep_the_last_round(&mut self, bar: f64, row: f64) {
        let played = |from: f64, bars: i64| -> BTreeSet<(Id, i64, i32)> {
            let rows = (bars as f64 * bar / row).round() as i64;
            let place = |note: &Played| (note.module, ((note.at - from) / row).round() as i64, note.step);
            let ons = self.notes.iter().filter(|note| note.on).map(place);
            ons.filter(|(_, at, _)| (0..rows).contains(at)).collect()
        };
        for round in [1, 2, 4, 8] {
            let rounds = self.bars / round;
            let turns: Vec<_> = (0..rounds)
                .map(|n| played(self.start + (n * round) as f64 * bar, round))
                .skip((rounds - 3).max(0) as usize)
                .collect();
            let alike = |pair: &[BTreeSet<(Id, i64, i32)>]| {
                let most = pair[0].len().max(pair[1].len());
                most > 0 && pair[0].intersection(&pair[1]).count() * 10 >= most * 7
            };
            if turns.len() >= 2 && turns.windows(2).all(alike) {
                self.start += ((rounds - 1) * round) as f64 * bar;
                self.bars = round;
                return;
            }
        }
    }
}
