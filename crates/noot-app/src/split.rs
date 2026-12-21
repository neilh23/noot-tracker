//! Split and layer: the keys play several modules at once, each on its own stretch of them.

use crate::{Action, App, Selected, Zone};
use noot_doc::{Id, KeyZone};

/// The last note there is.
pub const LAST_NOTE: i32 = 127;

impl App {
    /// The keys play the split, and not the module that was selected last.
    pub fn plays_split(&self) -> bool {
        self.view.split && !self.doc.keyboard.is_empty()
    }

    /// The stretches of the keys, for the keys to play.
    pub(crate) fn zones(&self) -> Vec<Zone> {
        if !self.plays_split() {
            return Vec::new();
        }
        let zone = |zone: &KeyZone| {
            Some(Zone { module: self.first_player(zone.plays)?, notes: (zone.low, zone.high), up: zone.up })
        };
        self.doc.keyboard.iter().filter_map(zone).collect()
    }

    /// Does the action if it is one of these. Hands it back if it is not.
    pub(crate) fn split_action(&mut self, action: Action) -> Result<(), Action> {
        let mut zones = self.doc.keyboard.clone();
        match action {
            Action::PlaySplit(on) => {
                self.view.split = on;
                // The module that is played now is the first of a new split.
                if let Some(plays) = self.keys_play().filter(|_| on && zones.is_empty()) {
                    self.run(Action::AddZone(plays));
                }
                self.status = match self.plays_split() {
                    true => "The keys play the split".into(),
                    false => "The keys play the module that is selected".into(),
                };
            }
            Action::AddZone(plays) => {
                zones.push(KeyZone { plays, low: 0, high: LAST_NOTE, up: 0 });
                if self.edit(&format!("The keys play {} too", self.name_of(plays)), |e| e.set_keyboard(zones)) {
                    self.view.split = true;
                }
            }
            Action::SetZone { at, zone, done } => {
                let Some(old) = zones.get_mut(at) else { return Ok(()) };
                let low = zone.low.clamp(0, LAST_NOTE);
                *old = KeyZone { low, high: zone.high.clamp(low, LAST_NOTE), up: zone.up.clamp(-48, 48), ..zone };
                let label = format!("The keys of {}", self.name_of(zone.plays));
                self.drag(label, done, |e| e.set_keyboard(zones));
            }
            Action::RemoveZone(at) if at < zones.len() => {
                let gone = zones.remove(at);
                let label = format!("The keys no longer play {}", self.name_of(gone.plays));
                self.edit(&label, |e| e.set_keyboard(zones));
            }
            Action::RemoveZone(_) => {}
            Action::PlayWith(Some(id)) => {
                self.view.split = false;
                self.run(Action::Select(match self.doc.group(id) {
                    Some(_) => Selected::Group(id),
                    None => Selected::Module(id),
                }));
                self.status = format!("The keys play {}", self.name_of(id));
            }
            Action::PlayWith(None) => self.run(Action::PlaySplit(true)),
            other => return Err(other),
        }
        Ok(())
    }

    /// The keys play this now: a module or a group, or with none the split.
    pub fn keys_are_on(&self, id: Option<Id>) -> bool {
        match id {
            Some(id) => !self.plays_split() && self.keys_play() == Some(id),
            None => self.plays_split(),
        }
    }
}
