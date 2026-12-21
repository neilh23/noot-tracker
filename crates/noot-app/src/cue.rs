//! The headphones: what is played on a second engine, for the player to hear and not the
//! audience. A slot or a scene of the launcher, or a pattern, is listened to there first.

use crate::{Action, App, Headphones, counted};
use noot_doc::{Document, Id, LinkKind, Scene, Slot};
use noot_engine::{Controller, Telemetry};
use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

/// The scene that the headphones engine plays: it has no other.
const SCENE: Id = 1;

/// What is listened to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cue {
    Slot { scene: Id, part: Id },
    Scene(Id),
    Pattern(Id),
}

/// The app's end of the headphones.
pub(crate) struct CueDesk {
    pub engine: Controller,
    telemetry: Arc<Telemetry>,
    /// The headphones have what is listened to, and not the song with it.
    pub alone: Arc<AtomicBool>,
    to: Option<Cue>,
    /// How many times the engine has been handed a project. It takes one up a block or two
    /// later, and can play what is in it from then on.
    handed: u32,
    /// It has yet to be handed the project as it is now.
    behind: bool,
    /// It has yet to be told to play.
    due: bool,
}

impl CueDesk {
    pub fn new(engine: Controller, alone: Arc<AtomicBool>) -> Self {
        Self { telemetry: engine.telemetry(), engine, alone, to: None, handed: 0, behind: true, due: false }
    }
}

impl App {
    /// What is listened to on the headphones now.
    pub fn listening(&self) -> Option<Cue> {
        self.cue.to
    }

    pub fn has_headphones(&self) -> bool {
        self.settings.audio.headphones != Headphones::Off
    }

    /// The pattern of each part that is listened to.
    fn cued(&self) -> BTreeMap<Id, Id> {
        let launcher = &self.doc.launcher;
        match self.cue.to {
            Some(Cue::Slot { scene, part }) => {
                launcher.slot(scene, part).map(|slot| (part, slot.pattern)).into_iter().collect()
            }
            Some(Cue::Scene(scene)) => {
                let slots = launcher.scene(scene).into_iter().flat_map(|scene| &scene.slots);
                slots.map(|(part, slot)| (*part, slot.pattern)).collect()
            }
            Some(Cue::Pattern(id)) => self.doc.pattern(id).map(|pattern| (pattern.module, id)).into_iter().collect(),
            None => BTreeMap::new(),
        }
    }

    /// The project with nothing in it but what is listened to: the modules that play it, those
    /// that their notes and their sound go on to, and those that move any of them.
    fn cue_project(&self) -> Document {
        let wanted = self.cued();
        let mut doc = self.doc.clone();
        let plays = |id: Id| doc.part_of(id).is_some_and(|part| wanted.contains_key(&part));
        let mut kept: HashSet<Id> = doc.modules.iter().map(|module| module.id).filter(|id| plays(*id)).collect();
        let mut before = 0;
        while kept.len() > before {
            before = kept.len();
            for link in &doc.links {
                match link.kind {
                    LinkKind::Control if kept.contains(&link.to) => _ = kept.insert(link.from),
                    LinkKind::Audio | LinkKind::Note if kept.contains(&link.from) => _ = kept.insert(link.to),
                    _ => {}
                }
            }
        }
        // It is heard though its module is muted: that may be why it is listened to.
        doc.modules.retain(|module| kept.contains(&module.id) && module.kind != "noot.midi_out");
        for module in &mut doc.modules {
            let module = Arc::make_mut(module);
            (module.mute, module.solo) = (false, false);
        }
        doc.groups.iter_mut().for_each(|group| (group.mute, group.solo) = (false, false));
        let there: HashSet<Id> = doc.modules.iter().map(|module| module.id).collect();
        doc.links.retain(|link| there.contains(&link.from) && there.contains(&link.to));
        doc.patterns.retain(|pattern| wanted.contains_key(&pattern.module));
        doc.lanes.clear();
        let slots = wanted.into_iter().map(|(part, pattern)| (part, Slot { pattern, follow: None })).collect();
        doc.launcher.scenes = vec![Scene { id: SCENE, name: String::new(), slots }];
        doc
    }

    /// Hands the headphones engine the project as it is now.
    pub(crate) fn sync_cue(&mut self) {
        if !self.has_headphones() {
            return;
        }
        let doc = self.cue_project();
        let samples = &self.samples;
        let taken = self.cue.engine.update(&doc, &|hash| samples.get(hash).cloned());
        self.cue.behind = taken == Ok(false);
        self.cue.handed += (taken == Ok(true)) as u32;
    }

    /// Starts what is listened to once the engine has it, and stops it when it has gone.
    pub(crate) fn follow_cue(&mut self) {
        self.cue.engine.collect();
        if self.cue.to.is_some() && self.cued().is_empty() {
            self.listen(None);
        }
        if self.cue.behind {
            self.sync_cue();
        }
        if self.cue.due && !self.cue.behind && self.cue.telemetry.plans.load(Relaxed) >= self.cue.handed {
            self.cue.engine.listen(Some(SCENE));
            self.cue.due = false;
            self.cue.alone.store(true, Relaxed);
        }
    }

    pub(crate) fn listen(&mut self, to: Option<Cue>) {
        self.cue.to = to;
        self.cue.due = to.is_some();
        self.cue.engine.listen(None);
        if to.is_none() {
            self.cue.alone.store(false, Relaxed);
        }
        self.sync_cue();
    }

    /// Does the action if it is one of these. Hands it back if it is not.
    pub(crate) fn cue_action(&mut self, action: Action) -> Result<(), Action> {
        match action {
            Action::Listen(to) if !self.has_headphones() && to.is_some() => {
                self.status = "Say where the headphones are first, on the Settings tab under the output".into();
            }
            // Asked for again, it stops.
            Action::Listen(to) => {
                self.listen(to.filter(|_| self.cue.to != to));
                let parts = self.cued();
                self.status = match parts.keys().next() {
                    Some(part) if parts.len() == 1 => format!("{} is on the headphones", self.name_of(*part)),
                    Some(_) => format!("{} are on the headphones", counted(parts.len(), "part")),
                    None => {
                        self.cue.to = None;
                        "Nothing is listened to: the headphones have the song".into()
                    }
                };
            }
            Action::ListenToSelected => {
                let slot = self.view.clip.map(|(scene, part)| Cue::Slot { scene, part });
                self.run(Action::Listen(slot));
            }
            Action::ListenToPattern => self.run(Action::Listen(self.view.pattern.map(Cue::Pattern))),
            other => return Err(other),
        }
        Ok(())
    }
}
