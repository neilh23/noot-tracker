//! The launcher: patterns that are started by hand, and the recording of what was started.

use crate::automation::{RECORDING, Turned};
use crate::pattern::{MAX_ROWS, MAX_TRACKS};
use crate::record_notes::NoteTake;
use crate::{Action, App, Dialog, TAP_KEY, Tab, counted};
use noot_core::{TICKS_PER_BEAT, Tick};
use noot_doc::{Edit, FollowOn, Id, Scene, Slot, Timing};
use noot_engine::Played;
use std::collections::{BTreeSet, HashMap};
use std::time::Duration;

/// What a lane of the launcher plays now.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LaneNow {
    pub plays: Option<Playing>,
    /// What it goes over to, and where in the song: the slot of a scene, or None to stop.
    pub waits: Option<(Option<Id>, Tick)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Playing {
    pub scene: Id,
    /// The pattern of the slot, or the variation of it that has followed.
    pub pattern: Id,
    /// Where in the song it was started.
    pub since: Tick,
}

/// A performance that is being recorded: what each lane has played so far.
pub(crate) struct Performance {
    /// Where the recording started.
    start: Tick,
    /// What plays now: the pattern, where it was started, and where the recording of it starts.
    open: HashMap<Id, (Id, Tick, Tick)>,
    /// A pattern, where it was started, and from where to where it was recorded.
    done: Vec<(Id, Tick, Tick, Tick)>,
    /// The knobs that were turned by hand.
    pub(crate) turned: Vec<Turned>,
    /// The keys that were played by hand while the song ran.
    notes: Vec<Played>,
    /// The launcher played when the recording started: what it started and stopped is
    /// written when the recording ends. A recording of the timeline has no such thing. It
    /// writes the knobs and the notes into the song while the song plays.
    pub(crate) launched: bool,
    /// The part of the song that goes round, in a recording of the timeline.
    section: Option<(Tick, Tick)>,
    /// How many times the song has gone round, and where it was a moment ago.
    rounds: u32,
    last: Tick,
    /// The patterns that a recording of the timeline has made for notes: more notes that
    /// are played over one of them go into it.
    made: Vec<Id>,
}

/// A track of a recording of the timeline holds the last place of its knob to here, while
/// the song has no part that goes round and the recording goes on.
const FAR: Tick = Tick::MAX / 2;

impl Performance {
    /// Takes in the keys that were just played.
    pub(crate) fn hear(&mut self, played: &[Played]) {
        self.notes.extend(played.iter().filter(|note| note.running && note.key != TAP_KEY));
    }

    /// Where the tracks of a recording of the timeline end for now, and whether a setting
    /// goes back there to where it was: the end of the part that goes round.
    pub(crate) fn ends(&self) -> (Tick, bool) {
        self.section.map_or((FAR, false), |(_, end)| (end - 1, true))
    }
}

/// Notes that were played by hand in a recording, and the pattern they go into: one time
/// round of the pattern that their lane played, or whole bars where the lane played nothing.
struct Phrase {
    part: Id,
    /// Which of the stretches that were recorded the lane played, if it played one.
    played: Option<usize>,
    /// Where in the song the pattern of the phrase starts, and how long it lasts there.
    start: Tick,
    length: Tick,
    /// Where the lane next plays something else: a phrase of whole bars ends there at the latest.
    until: Tick,
    /// How many rows to the beat a new pattern for the phrase has.
    to_the_beat: u32,
    /// The keys, with their times counted from `start`.
    notes: Vec<Played>,
}

/// The pattern that the notes of a phrase go into: a new variation of the pattern that the
/// lane played, or a new pattern of whole bars, with its block, where the lane played nothing.
fn pattern_for(e: &mut Edit, performance: &Performance, phrase: &Phrase) -> Result<Option<Id>, String> {
    if let Some(played) = phrase.played {
        // A pattern that can have no variation keeps its notes as they are.
        return Ok(e.add_variation(performance.done[played].0).ok());
    }
    let (doc, to_the_beat) = (e.doc(), phrase.to_the_beat);
    let rows = (phrase.length * to_the_beat as Tick + TICKS_PER_BEAT - 1) / TICKS_PER_BEAT;
    let named = |pattern: &&std::sync::Arc<noot_doc::Pattern>| {
        pattern.module == phrase.part && pattern.name.starts_with("Played")
    };
    let name = format!("Played {}", doc.patterns.iter().filter(named).count() + 1);
    let signature = doc.bar_at(phrase.start).time_signature;
    let id = e.add_pattern(phrase.part, &name, (rows as u32).clamp(1, MAX_ROWS), to_the_beat, 1)?;
    // It was played against straight rows, and is played back as it was.
    e.change_pattern(id, |pattern| (pattern.time_signature, pattern.swing) = (signature, Some(0)))?;
    e.add_block(id, phrase.start, phrase.length)?;
    Ok(Some(id))
}

impl App {
    /// The launcher plays: the lanes have what was launched, and not their blocks.
    pub fn launching(&self) -> bool {
        self.playing && self.playing_song && self.playing_launcher
    }

    pub fn lane_now(&self, part: Id) -> LaneNow {
        self.lanes_now.get(&part).copied().unwrap_or_default()
    }

    /// The lanes of the launcher: every module, group and view of the controller editor that
    /// has a pattern, in the order of the project.
    pub fn launch_lanes(&self) -> Vec<Id> {
        let doc = &self.doc;
        let modules = doc.modules.iter().map(|m| m.id).filter(|id| doc.part_of(*id) == Some(*id));
        let all = modules.chain(doc.groups.iter().map(|g| g.id)).chain(doc.desks.iter().map(|desk| desk.id));
        all.filter(|part| doc.first_pattern(*part).is_some()).collect()
    }

    /// Every slot of the scene plays, and nothing else does.
    pub fn scene_plays(&self, scene: &Scene) -> bool {
        let plays = |part: &Id| self.lane_now(*part).plays.is_some_and(|playing| playing.scene == scene.id);
        self.launching()
            && !scene.slots.is_empty()
            && self.launch_lanes().iter().all(|part| plays(part) == scene.slots.contains_key(part))
            && scene.slots.keys().all(plays)
    }

    /// What is launched is written into the song.
    pub fn recording_performance(&self) -> bool {
        self.performance.is_some()
    }

    /// Takes in what the lanes have started and stopped, and keeps the recording of it.
    pub(crate) fn follow_launcher(&mut self) {
        let here = self.position();
        if self.recording() && self.performance.is_none() {
            // What plays already is recorded from here on.
            let playing = self.lanes_now.iter().filter_map(|(part, now)| Some((*part, now.plays?)));
            let open = playing.map(|(part, playing)| (part, (playing.pattern, playing.since, here))).collect();
            let (done, turned, notes, made) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
            let launched = self.launching();
            // The timeline goes round a part that the song has yet to leave.
            let section = self.doc.loop_region.filter(|(_, end)| !launched && here < *end);
            let (rounds, last) = (0, here);
            self.performance =
                Some(Performance { start: here, open, done, turned, notes, launched, section, rounds, last, made });
        }
        self.follow_timeline(here);
        for told in self.engine.launched() {
            let lane = self.lanes_now.entry(told.part).or_default();
            if told.waits {
                lane.waits = Some((told.plays.map(|(scene, _)| scene), told.at));
                continue;
            }
            // What follows by itself does not take back what waits for a later place.
            lane.waits = lane.waits.filter(|(_, at)| *at > told.at);
            lane.plays = told.plays.map(|(scene, pattern)| Playing { scene, pattern, since: told.at });
            if let Some(performance) = &mut self.performance {
                if let Some((pattern, since, from)) = performance.open.remove(&told.part) {
                    performance.done.push((pattern, since, from, told.at));
                }
                if let Some((_, pattern)) = told.plays {
                    performance.open.insert(told.part, (pattern, told.at, told.at));
                }
            }
        }
        match self.performance.as_ref().map(|performance| performance.launched) {
            Some(true) if !(self.recording() && self.launching()) => self.end_performance(here),
            Some(false) if !self.recording() || self.launching() => self.end_recording(here),
            _ => {}
        }
        if !self.launching() {
            self.lanes_now.clear();
        }
    }

    /// The place in the song that a key was played for. A key that is a little early is of
    /// the row it was played for.
    fn played_for(&self, note: &Played) -> Tick {
        let per_second = self.doc.tempo / 60.0 * TICKS_PER_BEAT as f64;
        let early = self.settings.recording.snap_ms as f64 / 1000.0 * per_second;
        (note.at - self.heard_late(note) + early) as Tick
    }

    /// The notes of a recording, each with the pattern it goes into. A note that was played
    /// to a module is of the part of that module. In a time round of a pattern that the lane
    /// played, it goes with that time round. Where the lane played nothing, it goes with
    /// the other notes of that stretch, in whole bars from the bar of the first of them.
    fn phrases(&self, performance: &Performance, here: Tick) -> Vec<Phrase> {
        let mut phrases: Vec<Phrase> = Vec::new();
        let part_of = |pattern: Id| self.doc.pattern(pattern).map(|pattern| pattern.module);
        for (n, note) in performance.notes.iter().enumerate().filter(|(_, note)| note.on) {
            let Some(part) = self.doc.part_of(note.module) else { continue };
            let at = self.played_for(note);
            if self.first_player(note.module) != Some(note.module) || !(performance.start..here).contains(&at) {
                continue;
            }
            // A new pattern has as many rows to the beat as the one that the part loops.
            let looped = self.doc.looped(part).and_then(|id| self.doc.pattern(id));
            let to_the_beat = looped.map_or(4, |pattern| pattern.rows_per_beat).max(1);
            let of_part = || performance.done.iter().enumerate().filter(|(_, done)| part_of(done.0) == Some(part));
            let played = of_part().find(|(_, done)| (done.2..done.3).contains(&at));
            let (played, start, length, until) = match played {
                Some((i, &(pattern, since, ..))) => {
                    let length = self.doc.pattern(pattern).map_or(1, |pattern| pattern.length()).max(1);
                    (Some(i), since + (at - since).div_euclid(length) * length, length, here)
                }
                None => {
                    let after = of_part().map(|(_, done)| done.3).filter(|end| *end <= at).max();
                    let until = of_part().map(|(_, done)| done.2).filter(|start| *start > at).min().unwrap_or(here);
                    // A pattern has no more rows than this. A longer stretch has more than one.
                    let most = MAX_ROWS as Tick * TICKS_PER_BEAT / to_the_beat as Tick;
                    let open =
                        phrases.iter().rev().find(|open| (open.part, open.played, open.until) == (part, None, until));
                    match open.filter(|open| at < open.start + most) {
                        Some(open) => (None, open.start, most, until),
                        None => {
                            let from = open.map(|open| open.start + open.length).or(after);
                            (None, self.doc.bar_at(at).start.max(from.unwrap_or(performance.start)), most, until)
                        }
                    }
                }
            };
            let same = |phrase: &Phrase| (phrase.part, phrase.played, phrase.start) == (part, played, start);
            let phrase = match phrases.iter().position(same) {
                Some(i) => &mut phrases[i],
                None => {
                    phrases.push(Phrase { part, played, start, length, until, to_the_beat, notes: Vec::new() });
                    phrases.last_mut().expect("it was just put there")
                }
            };
            if played.is_none() {
                // As far as the end of the bar of its last note.
                let bar = self.doc.bar_at(at);
                phrase.length = (bar.start + bar.length).min(until).min(phrase.start + length) - phrase.start;
            }
            // A key that was down at the end is let go there.
            let up = |off: &&Played| !off.on && (off.key, off.module) == (note.key, note.module);
            let off = performance.notes[n + 1..].iter().find(up).copied();
            let off = off.unwrap_or(Played { on: false, at: here as f64, ..*note });
            let from = phrase.start as f64;
            phrase.notes.extend([*note, off].map(|key| Played { at: key.at - from, ..key }));
        }
        phrases.iter_mut().for_each(|phrase| phrase.notes.sort_by(|a, b| a.at.total_cmp(&b.at)));
        phrases
    }

    /// Keeps a recording of the timeline as the song plays on to `here`. Where the song has
    /// gone round, the notes of that time round are written, so that the next plays them.
    fn follow_timeline(&mut self, here: Tick) {
        let Some(performance) = self.performance.as_mut().filter(|performance| !performance.launched) else { return };
        let last = std::mem::replace(&mut performance.last, here);
        let round = performance.section.filter(|(start, end)| here < last && (*start..*end).contains(&here));
        if let Some((start, end)) = round {
            let mut performance = self.performance.take().expect("it was there a moment ago");
            // The keys that were played after the song went round are of the next time round.
            let back = |pair: &[Played]| pair[1].at < pair[0].at - (end - start) as f64 / 2.0;
            let after = performance.notes.windows(2).position(back).map_or(performance.notes.len(), |i| i + 1);
            let next = performance.notes.split_off(after);
            // A key that came a little early for the start is of the next time round too.
            let early = performance.notes.extract_if(.., |note| self.played_for(note) >= end);
            let early: Vec<Played> = early.map(|note| Played { at: note.at - (end - start) as f64, ..note }).collect();
            let next = [early, next].concat();
            self.write_played(&mut performance, end);
            (performance.notes, performance.start, performance.rounds) = (next, start, performance.rounds + 1);
            self.performance = Some(performance);
        }
        self.follow_knobs(here, round);
    }

    /// The blocks of the song from one place to another, as stretches that were played: the
    /// pattern of each, where that pattern starts, and from where to where the block is.
    fn blocks_played(&self, from: Tick, to: Tick) -> Vec<(Id, Tick, Tick, Tick)> {
        let blocks = self.doc.lanes.iter().flat_map(|lane| lane.blocks.iter());
        let played =
            blocks.map(|block| (block.pattern, block.start - block.offset, block.start.max(from), block.end().min(to)));
        played.filter(|(_, _, from, to)| from < to).collect()
    }

    /// Writes the notes that were played in a recording of the timeline, up to `here`, into
    /// the song. Notes that were played over a block go into a variation of its pattern for
    /// that time round, and that part of the block plays the variation. Where the lane had
    /// nothing, they go into a new pattern of whole bars. Returns how many notes that is.
    fn write_played(&mut self, performance: &mut Performance, here: Tick) -> usize {
        performance.done = self.blocks_played(performance.start, here);
        let phrases = self.phrases(performance, here);
        let mut made: Vec<Option<Id>> = Vec::new();
        self.as_played(|app| {
            app.drag(RECORDING.into(), false, |e| {
                for phrase in &phrases {
                    let over = phrase.played.map(|played| performance.done[played]);
                    made.push(match over {
                        Some((pattern, ..)) if performance.made.contains(&pattern) => Some(pattern),
                        Some((pattern, since, from, to)) => match e.add_variation(pattern) {
                            Ok(variation) => {
                                let (a, b) = (phrase.start.max(from), (phrase.start + phrase.length).min(to));
                                e.clear_lane(phrase.part, a, b)?;
                                let block = e.add_block(variation, a, b - a)?;
                                e.change_block(block, |block| block.offset = (a - since).rem_euclid(phrase.length))?;
                                Some(variation)
                            }
                            // A pattern that can have no variation keeps its notes as they are.
                            Err(_) => None,
                        },
                        None => pattern_for(e, performance, phrase)?,
                    });
                }
                Ok(())
            });
            for (phrase, id) in phrases.iter().zip(&made).filter_map(|(phrase, made)| Some((phrase, (*made)?))) {
                let Some(pattern) = app.doc.pattern(id) else { continue };
                // After every track that has something in it, so that nothing is written over.
                let free = pattern.tracks.iter().rposition(|track| !track.cells.is_empty()).map_or(0, |last| last + 1);
                let mut take = NoteTake::new(id, free.min(MAX_TRACKS - 1));
                (take.once, take.waiting) = (true, phrase.notes.clone());
                app.write_notes(&mut take, RECORDING, false, f64::MAX);
            }
        });
        performance.made.extend(made.iter().flatten());
        performance.notes.clear();
        let with_a_pattern = phrases.iter().zip(&made).filter(|(_, made)| made.is_some());
        with_a_pattern.map(|(phrase, _)| phrase.notes.iter().filter(|note| note.on).count()).sum()
    }

    /// Ends a recording of the timeline: the notes of the last time round are written, and
    /// the tracks end where the song stopped, or at the end of the part that went round.
    /// Record is off after it.
    fn end_recording(&mut self, here: Tick) {
        let Some(mut performance) = self.performance.take() else { return };
        self.view.record = false;
        self.engine.play_on(false);
        let notes = self.write_played(&mut performance, here);
        // A song that did not go round holds a knob as far as the place where it stopped.
        let (end, back) = if performance.rounds > 0 { performance.ends() } else { (here, false) };
        let mut tracks = 0;
        self.as_played(|app| {
            app.drag(RECORDING.into(), false, |e| {
                tracks = Self::write_turns(e, &performance.turned, end, back)?;
                Ok(())
            });
            app.dragging = None;
        });
        let kept = [(tracks, "automation track"), (notes, "played note")];
        let kept: Vec<String> = kept.into_iter().filter(|(n, _)| *n > 0).map(|(n, what)| counted(n, what)).collect();
        if !kept.is_empty() {
            self.status = format!("The recording is in the song now: {}", kept.join(", "));
        }
    }

    /// Writes a recording into the song: what was launched as blocks, the knobs that were
    /// turned as automation tracks, and the notes that were played as variations of the
    /// patterns they were played over. The lanes that were played hold nothing else in that
    /// stretch, so the song sounds as the performance did. Record is off after it.
    fn end_performance(&mut self, here: Tick) {
        let Some(mut performance) = self.performance.take() else { return };
        self.view.record = false;
        self.engine.play_on(false);
        let open = std::mem::take(&mut performance.open).into_values();
        performance.done.extend(open.map(|(pattern, since, from)| (pattern, since, from, here)));
        performance.done.retain(|(pattern, _, from, to)| from < to && self.doc.pattern(*pattern).is_some());
        // As they were played, so that the new ones get their numbers in that order.
        performance.done.sort_by_key(|(pattern, _, from, _)| (*from, *pattern));
        let phrases = self.phrases(&performance, here);
        let label = "Record the performance";
        let (mut blocks, mut tracks) = (0, 0);
        let mut made: Vec<Option<Id>> = Vec::new();
        self.dragging = None;
        self.as_played(|app| {
            app.drag(label.into(), false, |e| {
                let part = |pattern: Id| e.doc().pattern(pattern).map(|pattern| pattern.module);
                let played = performance.done.iter().filter_map(|done| part(done.0));
                let played: BTreeSet<Id> = played.chain(phrases.iter().map(|phrase| phrase.part)).collect();
                for part in played {
                    e.clear_lane(part, performance.start, here)?;
                }
                for phrase in &phrases {
                    made.push(pattern_for(e, &performance, phrase)?);
                }
                for (i, (pattern, since, from, to)) in performance.done.iter().enumerate() {
                    let length = e.doc().pattern(*pattern).map_or(1, |pattern| pattern.length()).max(1);
                    // A time round that was played in has its variation, and the rest the pattern.
                    let of_this = phrases.iter().zip(&made).filter(|(phrase, _)| phrase.played == Some(i));
                    let mut rounds: Vec<(Tick, Id)> =
                        of_this.filter_map(|(p, made)| Some((p.start, (*made)?))).collect();
                    rounds.sort();
                    let mut stretches = Vec::new();
                    let mut at = *from;
                    for (start, variation) in rounds {
                        let (a, b) = (start.max(*from), (start + length).min(*to));
                        stretches.extend([(*pattern, at, a), (variation, a, b)]);
                        at = b;
                    }
                    stretches.push((*pattern, at, *to));
                    for (pattern, a, b) in stretches.into_iter().filter(|(_, a, b)| a < b) {
                        let block = e.add_block(pattern, a, b - a)?;
                        e.change_block(block, |block| block.offset = (a - since).rem_euclid(length))?;
                        blocks += 1;
                    }
                }
                tracks = Self::write_turns(e, &performance.turned, here, false)?;
                Ok(())
            });
            // The notes go into the patterns that were made for them.
            for (phrase, id) in phrases.iter().zip(&made).filter_map(|(phrase, made)| Some((phrase, (*made)?))) {
                let Some(pattern) = app.doc.pattern(id) else { continue };
                // After every track that has something in it, so that nothing is written over.
                let free = pattern.tracks.iter().rposition(|track| !track.cells.is_empty()).map_or(0, |last| last + 1);
                let mut take = NoteTake::new(id, free.min(MAX_TRACKS - 1));
                (take.once, take.waiting) = (true, phrase.notes.clone());
                app.write_notes(&mut take, label, false, f64::MAX);
            }
            app.dragging = None;
        });
        let with_a_pattern = phrases.iter().zip(&made).filter(|(_, made)| made.is_some());
        let notes: usize = with_a_pattern.map(|(phrase, _)| phrase.notes.iter().filter(|note| note.on).count()).sum();
        let kept = [(blocks, "block"), (tracks, "automation track"), (notes, "played note")];
        let kept: Vec<String> = kept.into_iter().filter(|(n, _)| *n > 0).map(|(n, what)| counted(n, what)).collect();
        self.status = match kept.is_empty() {
            true => "Recording is over. Nothing was started, turned or played".into(),
            false => format!("The recording is in the song now: {}. The timeline shows it", kept.join(", ")),
        };
    }

    /// The record button in the launcher: record goes on to write a new song. A song
    /// that has something in it is asked about first, because it is cleared.
    fn record_from_launcher(&mut self, sure: bool) {
        let blocks: usize = self.doc.lanes.iter().map(|lane| lane.blocks.len()).sum();
        let tracks = self.doc.automation.len();
        if !sure && blocks + tracks > 0 {
            let goes = [(blocks, "block"), (tracks, "automation track")];
            let goes: Vec<String> =
                goes.into_iter().filter(|(n, _)| *n > 0).map(|(n, what)| counted(n, what)).collect();
            self.dialog = Some(Dialog {
                title: "Clear the song and record a new one?".into(),
                text: format!(
                    "A recording from the launcher writes a new song. It clears what the song holds now: {}. \
                     The patterns, the scenes, the modules, the chords, the changes of tempo and the markers stay. \
                     Undo brings the song back.",
                    goes.join(" and ")
                ),
                choices: vec![
                    ("Clear the song and record".into(), Action::RecordFromLauncher { sure: true }),
                    ("Keep the song".into(), Action::CloseDialog),
                ],
            });
            return;
        }
        self.dialog = None;
        if self.playing {
            self.run(Action::Stop);
        }
        if blocks + tracks > 0 && !self.edit("Clear the song to record", |e| e.clear_song()) {
            return;
        }
        self.view.record = true;
        self.status = "Record is on. Start a slot: the song is written from bar 1, with what you start, the knobs \
                       you turn and the notes you play. Stop, or record again, ends it"
            .into();
    }

    /// Has the launcher play, if it does not yet.
    fn start_launcher(&mut self) {
        (self.view.song_mode, self.view.launcher) = (true, true);
        self.catch_up();
        if !self.launching() {
            // Where the timeline plays, the launcher takes over from there.
            self.play(self.song_position().unwrap_or(0));
        }
    }

    /// Starts the slot of a scene in a lane, or stops the lane.
    fn launch(&mut self, part: Id, scene: Option<Id>) {
        self.launches.push((part, scene));
        self.send_launches();
    }

    /// After many changes at once, the engine takes the project in a block or two later. What
    /// is started has to be there first, or it would come in a bar late.
    fn catch_up(&mut self) {
        for _ in 0..20 {
            if !self.behind {
                break;
            }
            std::thread::sleep(Duration::from_millis(1));
            self.sync();
        }
    }

    /// The engine has to have a slot before it is asked to start it.
    pub(crate) fn send_launches(&mut self) {
        if !self.behind {
            let timing = self.doc.launcher.timing;
            self.launches.drain(..).for_each(|(part, scene)| self.engine.launch(part, scene, timing));
        }
    }

    fn slot_label(&self, scene: Id, part: Id) -> String {
        let scene = self.doc.launcher.scene(scene).map_or("?", |scene| scene.name.as_str());
        format!("{scene}, {}", self.name_of(part))
    }

    /// Does the action if it is one of the launcher's. Hands it back if it is not.
    pub(crate) fn launch_action(&mut self, action: Action) -> Result<(), Action> {
        use Action::*;
        match action {
            ShowLauncher(show) => {
                (self.view.launcher, self.view.tab) = (show, Tab::Song);
                if show {
                    self.view.song_mode = true;
                }
            }
            ToggleLauncher => self.run(ShowLauncher(!self.view.launcher || self.view.tab != Tab::Song)),
            Launch { scene, part } => {
                if self.doc.launcher.slot(scene, part).is_some() {
                    self.start_launcher();
                    self.launch(part, Some(scene));
                }
            }
            LaunchScene(scene) => {
                let Some(slots) = self.doc.launcher.scene(scene).map(|scene| scene.slots.clone()) else {
                    return Ok(());
                };
                self.start_launcher();
                for part in self.launch_lanes() {
                    let has = slots.contains_key(&part);
                    let LaneNow { plays, waits } = self.lane_now(part);
                    if has || plays.is_some() || waits.is_some() {
                        self.launch(part, has.then_some(scene));
                    }
                }
            }
            StopLane(part) if self.launching() => self.launch(part, None),
            StopLanes if self.launching() => {
                self.launch_lanes().into_iter().for_each(|part| self.launch(part, None));
            }
            StopLane(_) | StopLanes => {}

            ChooseSlot(slot) => self.view.clip = slot,
            MoveSlot { across, down } => {
                let (scenes, lanes) = (&self.doc.launcher.scenes, self.launch_lanes());
                let (Some(last), Some(end)) = (scenes.len().checked_sub(1), lanes.len().checked_sub(1)) else {
                    return Ok(());
                };
                let at = self.view.clip.and_then(|(scene, part)| {
                    let row = scenes.iter().position(|at| at.id == scene)?;
                    Some((row, lanes.iter().position(|lane| *lane == part)?))
                });
                let step = |at: usize, by: i32, last: usize| at.saturating_add_signed(by as isize).min(last);
                let (row, lane) = at.map_or((0, 0), |(row, lane)| (step(row, down, last), step(lane, across, end)));
                self.view.clip = Some((scenes[row].id, lanes[lane]));
            }
            LaunchSelected => match self.view.clip {
                Some((scene, part)) if self.doc.launcher.slot(scene, part).is_some() => {
                    self.run(Launch { scene, part })
                }
                Some((_, part)) => self.run(StopLane(part)),
                None => {}
            },
            LaunchSelectedScene => self.view.clip.into_iter().for_each(|(scene, _)| self.run(LaunchScene(scene))),
            StopSelectedLane => self.view.clip.into_iter().for_each(|(_, part)| self.run(StopLane(part))),
            ClearSelectedSlot => {
                if let Some((scene, part)) = self.view.clip {
                    self.run(FillSlot { scene, part, pattern: None });
                }
            }

            FillSlot { scene, part, pattern } => {
                let label = match pattern {
                    Some(_) => format!("Fill the slot {}", self.slot_label(scene, part)),
                    None => format!("Empty the slot {}", self.slot_label(scene, part)),
                };
                let follow = self.doc.launcher.slot(scene, part).and_then(|slot| slot.follow);
                self.edit(&label, |e| match pattern {
                    Some(pattern) => e.put_in_slot(scene, Slot { pattern, follow }),
                    None => e.change_scene(scene, |scene| _ = scene.slots.remove(&part)),
                });
            }
            SetFollowOn { scene, part, follow } => {
                let Some(slot) = self.doc.launcher.slot(scene, part).copied() else { return Ok(()) };
                let follow = follow.map(|follow| FollowOn { after: follow.after.clamp(1, 64), ..follow });
                let label = format!("What follows {}", self.slot_label(scene, part));
                self.edit(&label, |e| e.put_in_slot(scene, Slot { follow, ..slot }));
            }
            AddScene => {
                let name = format!("Scene {}", self.doc.launcher.scenes.len() + 1);
                // Each lane puts in the first of its patterns that no scene has yet.
                let used = |id: Id| {
                    self.doc.launcher.scenes.iter().flat_map(|s| s.slots.values()).any(|slot| slot.pattern == id)
                };
                let new = |part: Id| {
                    let mut own = self.doc.patterns.iter().filter(|p| p.module == part && p.base.is_none());
                    own.find(|pattern| !used(pattern.id)).map(|pattern| pattern.id)
                };
                let patterns: Vec<Id> = self.launch_lanes().into_iter().filter_map(new).collect();
                self.edit(&format!("Add {name}"), |e| {
                    let scene = e.add_scene(&name);
                    patterns.into_iter().try_for_each(|pattern| e.put_in_slot(scene, Slot { pattern, follow: None }))
                });
            }
            RenameScene { scene, name } => {
                let name = name.trim().to_string();
                if !name.is_empty() {
                    self.edit(&format!("Rename the scene {name}"), |e| {
                        e.change_scene(scene, |scene| scene.name = name.clone())
                    });
                }
            }
            MoveScene { scene, by } => {
                let Some(at) = self.doc.launcher.scenes.iter().position(|s| s.id == scene) else { return Ok(()) };
                let to = at.saturating_add_signed(by as isize).min(self.doc.launcher.scenes.len() - 1);
                let name = self.doc.launcher.scenes[at].name.clone();
                self.edit(&format!("Move the scene {name}"), |e| {
                    e.change_launcher(|launcher| {
                        let moved = launcher.scenes.remove(at);
                        launcher.scenes.insert(to, moved);
                    })
                });
            }
            DeleteScene(scene) => {
                let Some(name) = self.doc.launcher.scene(scene).map(|scene| scene.name.clone()) else { return Ok(()) };
                self.edit(&format!("Delete the scene {name}"), |e| {
                    e.change_launcher(|launcher| launcher.scenes.retain(|s| s.id != scene))
                });
            }
            RecordFromLauncher { sure } => self.record_from_launcher(sure),
            SetLaunchTiming(timing) => {
                let when = match timing {
                    Timing::Bar => "on the bar",
                    Timing::Beat => "on the beat",
                    Timing::Pattern => "at the end of the pattern",
                };
                self.edit(&format!("Launch {when}"), |e| e.change_launcher(|launcher| launcher.timing = timing));
            }
            other => return Err(other),
        }
        Ok(())
    }
}
