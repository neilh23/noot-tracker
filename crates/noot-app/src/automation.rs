//! Automation tracks: a line across the whole song for one setting. They are drawn in the
//! song editor, and made of the knobs that are turned while a performance is recorded.
//!
//! A recording from the launcher writes its tracks when it ends. A recording of the timeline
//! writes each track as its knob is turned, so that a part of the song that goes round plays
//! what was recorded the time before.

use crate::{Action, App, show_value};
use noot_core::{TICKS_PER_BEAT, Tick};
use noot_doc::{Edit, Id, Line};
use noot_module_api::{from_knob, to_knob};

/// Two turns of a knob that are further apart than this are two moves: the setting stays
/// where it was until the second.
const PAUSE: Tick = TICKS_PER_BEAT / 4;

/// A corner that is this near to the straight line between its neighbours is left out, in
/// parts of the travel of the knob.
const STRAIGHT: f32 = 0.004;

/// The earlier moves of a knob that is held go this far ahead of the song, so that the
/// audio thread does not come to them first.
const AHEAD: Tick = TICKS_PER_BEAT / 2;

/// The step of the history that a recording of the timeline is.
pub(crate) const RECORDING: &str = "Record in the song";

/// The turns of one knob while a performance is recorded.
pub(crate) struct Turned {
    module: Id,
    param: usize,
    /// Where the knob was before it was first turned.
    before: f32,
    /// The corners of the track the setting had. The track is out of the song meanwhile, so
    /// that it does not pull the knob back.
    old: Vec<(Tick, f32)>,
    /// Where the song was at each turn, and where the knob was put, in the order of the song.
    turns: Vec<(Tick, f32)>,
    /// The setting has a few places and no travel between them: a switch or a choice.
    stepped: bool,
    /// Where the song was at the last turn, while that move goes on: the knob is held, or
    /// it was turned less than a pause ago.
    going: Option<Tick>,
    /// The mouse has the knob.
    held: bool,
}

impl Turned {
    /// Takes in a turn of the knob at a place in a part of the song that can go round. A
    /// move that goes on takes the place of the earlier moves it passes. Any other turn
    /// leaves them: the knob holds until the next of them.
    fn turn(&mut self, at: Tick, knob: f32, held: bool) {
        let goes_on = |from: &Tick| at >= *from && (self.held || at - *from <= PAUSE);
        let from = self.going.filter(goes_on).unwrap_or(at);
        self.turns.retain(|turn| turn.0 > at || turn.0 < at.min(from + 1));
        let place = self.turns.partition_point(|turn| turn.0 < at);
        self.turns.insert(place, (at, knob));
        (self.going, self.held) = (Some(at), held);
    }

    /// The song has come to `here` with the knob held still: the earlier moves up to a
    /// little ahead of there go. True if there were any.
    fn hold(&mut self, here: Tick) -> bool {
        let Some(from) = self.going.filter(|_| self.held) else { return false };
        let before = self.turns.len();
        self.turns.retain(|turn| turn.0 <= from || turn.0 > here + AHEAD);
        self.turns.len() != before
    }

    /// The song went round, from `end` back to `start`. A knob that is held goes on from
    /// the start. A move of any other knob is over.
    fn go_round(&mut self, start: Tick, end: Tick) {
        let from = self.going.take().filter(|_| self.held);
        if let Some(from) = from {
            let knob = self.turns.iter().rev().find(|turn| turn.0 <= from).map_or(self.before, |turn| turn.1);
            self.turns.retain(|turn| turn.0 <= from || turn.0 >= end);
            self.turn(start, knob, true);
        }
    }

    /// The corners of the track of this knob, for a recording that ended at `end`. The
    /// setting is where it was before the knob was first turned, from the start of the song
    /// or from the track it had. What that track had after the recording stays. With
    /// `back`, a setting that had no corner after the end goes back there to where it was.
    fn corners(&self, end: Tick, back: bool) -> Vec<(Tick, f32)> {
        let Some(&(first, _)) = self.turns.first() else { return self.old.clone() };
        let old = Line { param: self.param, points: self.old.clone() };
        let mut corners: Vec<(Tick, f32)> = self.old.iter().filter(|corner| corner.0 < first).copied().collect();
        let (mut held, mut last) = (old.at(first).unwrap_or(self.before), None);
        if corners.is_empty() {
            corners.push((0, held));
        }
        for &(tick, knob) in &self.turns {
            if self.stepped || last.is_none_or(|last| tick - last > PAUSE) {
                corners.push((tick - 1, held));
            }
            corners.push((tick, knob));
            (held, last) = (knob, Some(tick));
        }
        let goes_on = self.old.iter().any(|corner| corner.0 > end);
        let after = old.at(end + 1).filter(|_| goes_on).or(back.then(|| old.at(end + 1).unwrap_or(self.before)));
        if let Some(after) = after {
            corners.extend([(end, held), (end + 1, after)]);
            corners.extend(self.old.iter().filter(|corner| corner.0 > end + 1));
        }
        straightened(corners)
    }
}

/// The corners without those that are on the straight line between the ones beside them.
fn straightened(corners: Vec<(Tick, f32)>) -> Vec<(Tick, f32)> {
    let mut kept: Vec<(Tick, f32)> = Vec::new();
    for (i, &(tick, knob)) in corners.iter().enumerate() {
        let on_the_line = match (kept.last(), corners.get(i + 1)) {
            (Some(&(from, a)), Some(&(to, b))) if to > from => {
                (a + (b - a) * (tick - from) as f32 / (to - from) as f32 - knob).abs() < STRAIGHT
            }
            _ => false,
        };
        if !on_the_line {
            kept.push((tick, knob));
        }
    }
    kept
}

impl App {
    /// True while a recording of the timeline keeps the knobs that are turned: the change
    /// of a setting is then a part of the step of the recording.
    pub(crate) fn records_knobs_live(&self) -> bool {
        self.performance.as_ref().is_some_and(|performance| !performance.launched)
    }

    /// Takes in a knob that is turned by hand while a performance is recorded: `knob` is
    /// where it is put, from 0 to 1, and `held` says that the mouse still has it. A setting
    /// that is held in beats is not kept.
    pub(crate) fn knob_turned(&mut self, module: Id, param: usize, knob: f32, held: bool) {
        let Some(live) = self.performance.as_ref().map(|performance| !performance.launched) else { return };
        let (Some(m), Some(about)) = (self.doc.module(module), self.setting(module, param)) else { return };
        if m.beats.contains_key(&param) {
            return;
        }
        let before = to_knob(about, m.params.get(param).copied().unwrap_or(about.default));
        let stepped = !about.labels.as_slice().is_empty();
        let at = self.position().max(0);
        let known = |turned: &&mut Turned| (turned.module, turned.param) == (module, param);
        match self.performance.as_mut().and_then(|p| p.turned.iter_mut().find(known)) {
            Some(turned) if live => turned.turn(at, knob, held),
            Some(turned) => turned.turns.push((at, knob)),
            None => {
                let old = self.doc.automation_of(module, param).cloned();
                // From the launcher, the track that the setting has is taken out of the song
                // until the recording ends.
                if let Some(old) = old.as_ref().filter(|_| !live) {
                    let name = self.setting_name(module, param);
                    self.as_played(|app| {
                        app.commit(&format!("Record over the track of {name}"), false, |e| e.remove_automation(old.id))
                    });
                }
                let old = old.map_or(Vec::new(), |old| old.line.points.clone());
                let (turns, going) = (vec![(at, knob)], Some(at));
                let turned = Turned { module, param, before, old, turns, stepped, going, held };
                self.performance.as_mut().expect("it was there a moment ago").turned.push(turned);
            }
        }
        if live {
            self.write_tracks(&[(module, param)]);
        }
    }

    /// Keeps the tracks of a recording of the timeline as the song plays on to `here`: a
    /// knob that is held still takes out the earlier moves that the song comes to. With
    /// `round`, the song has gone round, from the end of that part back to its start.
    pub(crate) fn follow_knobs(&mut self, here: Tick, round: Option<(Tick, Tick)>) {
        let Some(performance) = self.performance.as_mut().filter(|performance| !performance.launched) else { return };
        let mut changed = Vec::new();
        for turned in &mut performance.turned {
            if let Some((start, end)) = round {
                turned.go_round(start, end);
            }
            if turned.hold(here) || (round.is_some() && turned.held) {
                changed.push((turned.module, turned.param));
            }
        }
        self.write_tracks(&changed);
    }

    /// Writes the tracks of these settings as the recording of the timeline has them now.
    fn write_tracks(&mut self, settings: &[(Id, usize)]) {
        let Some(performance) = &self.performance else { return };
        let (end, back) = performance.ends();
        let of = |turned: &&Turned| settings.contains(&(turned.module, turned.param));
        let tracks: Vec<_> =
            performance.turned.iter().filter(of).map(|t| (t.module, t.param, t.corners(end, back))).collect();
        if tracks.is_empty() {
            return;
        }
        self.as_played(|app| {
            app.drag(RECORDING.into(), false, |e| {
                for (module, param, corners) in tracks {
                    match e.doc().automation_of(module, param).map(|track| track.id) {
                        Some(track) => e.set_automation(track, corners)?,
                        None => _ = e.add_automation(module, param, corners)?,
                    }
                }
                Ok(())
            })
        });
    }

    /// Writes the knobs that were turned in a recording into the song, each as an automation
    /// track. Returns how many tracks that is.
    pub(crate) fn write_turns(e: &mut Edit, turned: &[Turned], end: Tick, back: bool) -> Result<usize, String> {
        let mut written = 0;
        for turned in turned {
            // Its module can have been deleted while the recording ran.
            if e.doc().module(turned.module).is_none() {
                continue;
            }
            let corners = turned.corners(end, back);
            match e.doc().automation_of(turned.module, turned.param).map(|track| track.id) {
                Some(track) => e.set_automation(track, corners)?,
                None => _ = e.add_automation(turned.module, turned.param, corners)?,
            }
            written += 1;
        }
        Ok(written)
    }

    /// What a setting with an automation track is called: "Filter cutoff".
    fn track_name(&self, track: Id) -> Option<(Id, usize, String)> {
        let track = self.doc.automation.iter().find(|t| t.id == track)?;
        Some((track.module, track.line.param, self.setting_name(track.module, track.line.param)))
    }

    /// Does the action if it is one for an automation track. Hands it back if it is not.
    pub(crate) fn automation_action(&mut self, action: Action) -> Result<(), Action> {
        use Action::*;
        match action {
            AddAutomation { module, param } => {
                let (Some(m), Some(about)) = (self.doc.module(module), self.setting(module, param)) else {
                    return Ok(());
                };
                let name = self.setting_name(module, param);
                if m.beats.contains_key(&param) {
                    self.status = format!("{name} is held in beats, and has no automation track");
                    return Ok(());
                }
                if self.doc.automation_of(module, param).is_some() {
                    self.status = format!("{name} has an automation track already: it is in the song editor");
                    return Ok(());
                }
                let knob = to_knob(about, m.params.get(param).copied().unwrap_or(about.default));
                if self.edit(&format!("Add an automation track for {name}"), |e| {
                    e.add_automation(module, param, vec![(0, knob)]).map(|_| ())
                }) {
                    self.status = format!("{name} has an automation track: draw its line in the song editor");
                }
            }
            RemoveAutomation(track) => {
                if let Some((.., name)) = self.track_name(track) {
                    self.edit(&format!("Delete the automation track of {name}"), |e| e.remove_automation(track));
                }
            }
            SetAutomationPoint { track, point, tick, knob, done } => {
                let Some((module, param, name)) = self.track_name(track) else { return Ok(()) };
                let Some(points) = self.doc.automation.iter().find(|t| t.id == track).map(|t| t.line.points.clone())
                else {
                    return Ok(());
                };
                // A corner stays between the ones beside it.
                let (least, most) = match point {
                    Some(i) if i >= points.len() => return Ok(()),
                    Some(i) => (
                        i.checked_sub(1).map_or(0, |before| points[before].0 + 1),
                        points.get(i + 1).map_or(Tick::MAX, |after| after.0 - 1),
                    ),
                    None => (0, Tick::MAX),
                };
                let (tick, knob) = (tick.min(most).max(least), knob.clamp(0.0, 1.0));
                if point.is_none() && points.iter().any(|corner| corner.0 == tick) {
                    return Ok(());
                }
                self.drag(format!("Draw the automation track of {name}"), done, |e| {
                    let mut points = points.clone();
                    match point {
                        Some(i) => points[i] = (tick, knob),
                        None => points.push((tick, knob)),
                    }
                    e.set_automation(track, points)
                });
                if let Some(about) = self.setting(module, param) {
                    let value = show_value(about, from_knob(about, knob));
                    let bar = self.doc.bar_at(tick);
                    let beat = TICKS_PER_BEAT * 4 / bar.time_signature.1.max(1) as Tick;
                    let (bar, beat) = (bar.number + 1, (tick - bar.start) / beat + 1);
                    self.status = format!("{name} is {value} at bar {bar}, beat {beat}");
                }
            }
            RemoveAutomationPoint { track, point } => {
                let Some((.., name)) = self.track_name(track) else { return Ok(()) };
                let Some(mut points) =
                    self.doc.automation.iter().find(|t| t.id == track).map(|t| t.line.points.clone())
                else {
                    return Ok(());
                };
                if point >= points.len() {
                    return Ok(());
                }
                if points.len() == 1 {
                    self.status =
                        format!("The line of {name} keeps one corner. The x at the left of its row deletes the track");
                    return Ok(());
                }
                points.remove(point);
                self.edit(&format!("Take a corner out of the automation track of {name}"), |e| {
                    e.set_automation(track, points)
                });
            }
            other => return Err(other),
        }
        Ok(())
    }
}
