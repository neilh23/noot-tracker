//! The launcher: patterns that are started by hand while the music plays, in place of the
//! blocks of the song.

use crate::{Document, Id};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Launcher {
    pub scenes: Vec<Scene>,
    pub timing: Timing,
}

/// When a pattern starts that was launched.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Timing {
    #[default]
    Bar,
    Beat,
    /// Where the pattern that its lane plays now gets to its end.
    Pattern,
}

/// A row of the launcher: patterns that can be started together.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Scene {
    pub id: Id,
    pub name: String,
    /// By the module, the group or the view of the controller editor whose pattern it is.
    /// Where there is none, starting the scene stops that lane.
    pub slots: BTreeMap<Id, Slot>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Slot {
    pub pattern: Id,
    /// What happens by itself once the pattern has played. With none, it goes round until
    /// something else is started.
    pub follow: Option<FollowOn>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FollowOn {
    /// After the pattern has gone round this many times.
    pub after: u32,
    pub to: FollowTo,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FollowTo {
    Stop,
    /// The slot of the next scene that has one in this lane, and after the last the first.
    NextSlot,
    /// Any other slot of this lane.
    RandomSlot,
    /// The next variation of the pattern, in this slot, and after the last the first.
    NextVariation,
    RandomVariation,
}

impl Launcher {
    pub fn scene(&self, id: Id) -> Option<&Scene> {
        self.scenes.iter().find(|scene| scene.id == id)
    }

    pub fn slot(&self, scene: Id, part: Id) -> Option<&Slot> {
        self.scene(scene)?.slots.get(&part)
    }
}

impl Document {
    /// A slot holds a pattern of its own lane. One whose pattern has gone, or is the pattern
    /// of another part now, is empty.
    pub(crate) fn tidy_launcher(&self) -> Option<Launcher> {
        let there = |part: &Id, slot: &Slot| self.pattern(slot.pattern).is_some_and(|p| p.module == *part);
        let mut launcher = self.launcher.clone();
        launcher.scenes.iter_mut().for_each(|scene| scene.slots.retain(|part, slot| there(part, slot)));
        (launcher != self.launcher).then_some(launcher)
    }
}
