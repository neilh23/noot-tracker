//! Automation tracks: a line across the whole song for one setting. They are drawn in the
//! song editor, and made of the knobs that are turned while a performance is recorded.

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

/// The turns of one knob while a performance is recorded.
pub(crate) struct Turned {
    module: Id,
    param: usize,
    /// Where the knob was before it was first turned.
    before: f32,
    /// The corners of the track the setting had. The track is out of the song meanwhile, so
    /// that it does not pull the knob back.
    old: Vec<(Tick, f32)>,
    /// Where the song was at each turn, and where the knob was put.
    turns: Vec<(Tick, f32)>,
    /// The setting has a few places and no travel between them: a switch or a choice.
    stepped: bool,
}

impl Turned {
    /// The corners of the track of this knob, for a recording that ended at `end`. The
    /// setting is where it was before the knob was first turned, from the start of the song
    /// or from the track it had. What that track had after the recording stays.
    fn corners(&self, end: Tick) -> Vec<(Tick, f32)> {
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
        if let Some(after) = old.at(end + 1).filter(|_| self.old.iter().any(|corner| corner.0 > end)) {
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
    /// Takes in a knob that is turned by hand while a performance is recorded: `knob` is
    /// where it is put, from 0 to 1. A setting that is held in beats is not kept.
    pub(crate) fn knob_turned(&mut self, module: Id, param: usize, knob: f32) {
        if self.performance.is_none() {
            return;
        }
        let (Some(m), Some(about)) = (self.doc.module(module), self.setting(module, param)) else { return };
        if m.beats.contains_key(&param) {
            return;
        }
        let before = to_knob(about, m.params.get(param).copied().unwrap_or(about.default));
        let stepped = !about.labels.as_slice().is_empty();
        let at = self.position().max(0);
        let known = |turned: &&mut Turned| (turned.module, turned.param) == (module, param);
        if let Some(turned) = self.performance.as_mut().and_then(|p| p.turned.iter_mut().find(known)) {
            return turned.turns.push((at, knob));
        }
        // The track that the setting has is taken out of the song until the recording ends.
        let old = self.doc.automation_of(module, param).cloned();
        if let Some(old) = &old {
            let name = self.setting_name(module, param);
            self.as_played(|app| {
                app.commit(&format!("Record over the track of {name}"), false, |e| e.remove_automation(old.id))
            });
        }
        let old = old.map_or(Vec::new(), |old| old.line.points.clone());
        let turned = Turned { module, param, before, old, turns: vec![(at, knob)], stepped };
        self.performance.as_mut().expect("it was there a moment ago").turned.push(turned);
    }

    /// Writes the knobs that were turned in a recording into the song, each as an automation
    /// track. Returns how many tracks that is.
    pub(crate) fn write_turns(e: &mut Edit, turned: &[Turned], end: Tick) -> Result<usize, String> {
        let mut written = 0;
        for turned in turned {
            // Its module can have been deleted while the recording ran.
            if e.doc().module(turned.module).is_none() {
                continue;
            }
            let corners = turned.corners(end);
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
