//! What keeps a set safe on stage: panic, lock mode, the tempo nudge, values sent back to the
//! MIDI hardware, and whether everything the project needs is loaded.

use crate::{Action, App, MidiSettings, size_text};
use noot_doc::{ControllerKind, MidiTarget};
use noot_module_api::to_knob;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LiveSettings {
    /// A control of MIDI hardware that is not where the value is moves it only once it has
    /// caught up with it. Or else the value jumps to the control.
    pub soft_takeover: bool,
    /// Where a learned value is goes back to the hardware that it was learned from.
    pub send_back: bool,
    /// Performance mode switches the lock on, and leaving it puts the lock back as it was.
    pub lock_on_stage: bool,
    /// How much faster or slower the song goes while the tempo is nudged, in percent.
    pub nudge: f64,
    /// Capture goes back no further than this many bars.
    pub capture_bars: u32,
}

impl Default for LiveSettings {
    fn default() -> Self {
        Self { soft_takeover: true, send_back: true, lock_on_stage: true, nudge: 2.0, capture_bars: 16 }
    }
}

/// How far the tempo can be nudged, in percent.
pub const NUDGES: [f64; 5] = [0.5, 1.0, 2.0, 4.0, 8.0];

/// Whether all that the project plays is there.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ready {
    /// How many samples it has, and the memory they take, in bytes.
    pub samples: usize,
    pub bytes: usize,
    /// How many long files are played from the disk, and how many voice banks are read from it.
    pub long_files: usize,
    pub banks: usize,
    /// Samples and files that were not found, by name.
    pub missing: Vec<String>,
}

impl Ready {
    /// What the settings page says of it.
    pub fn words(&self) -> String {
        let counted = |count: usize, what: &str| format!("{count} {what}{}", if count == 1 { "" } else { "s" });
        let mut there = format!("{} in memory, {}", counted(self.samples, "sample"), size_text(self.bytes));
        if self.long_files > 0 {
            there += &format!(", and {} played from the disk", counted(self.long_files, "long file"));
        }
        if self.banks > 0 {
            there += &format!(", and {} read from the disk", counted(self.banks, "voice bank"));
        }
        match self.missing.as_slice() {
            [] => format!("Ready: {there}"),
            missing => format!("Not ready: {} missing ({there})", missing.join(", ")),
        }
    }
}

impl App {
    /// The lock is on: the project is played, and not changed.
    pub fn locked(&self) -> bool {
        self.locked
    }

    /// Which way the tempo is being nudged: 1 is faster, -1 slower and 0 not at all.
    pub fn nudging(&self) -> i32 {
        self.nudging
    }

    /// The word for what was asked for and not done, because the lock is on.
    pub(crate) fn say_locked(&mut self) {
        let command = crate::COMMANDS.iter().find(|command| command.action == Action::ToggleLock);
        let key = command.map_or("", |command| self.key_of(command));
        self.status = format!("Locked: switch the lock off to change the project ({key})");
    }

    /// With the lock on, an action that would put another project or another step of the
    /// history in the place of this one is not done. Every other change goes through
    /// `commit`, which looks at the lock itself.
    pub(crate) fn kept_out_by_the_lock(&self, action: &Action) -> bool {
        use Action::*;
        let replaces = matches!(
            action,
            New | Open(_) | CreateProject { .. } | Recover(_) | Undo | Redo | GoToStep(_) | GoToSnapshot(_)
        );
        // In song mode, record keeps the moves of controllers. In pattern mode it keeps notes.
        self.locked
            && (replaces
                || (matches!(action, Record | RecordFromStart) && !self.view.song_mode && self.note_take.is_none()))
    }

    /// Does something that is playing and not editing, though it changes the project: a
    /// controller that is moved. It is done with the lock on too.
    pub(crate) fn as_played<T>(&mut self, act: impl FnOnce(&mut Self) -> T) -> T {
        let locked = std::mem::take(&mut self.locked);
        let done = act(self);
        self.locked = locked;
        done
    }

    /// Tells the engine what it has to know of these settings.
    pub(crate) fn set_up_live(&mut self) {
        self.engine.set_soft_takeover(self.settings.live.soft_takeover);
        self.nudge(0);
    }

    fn nudge(&mut self, way: i32) {
        self.nudging = way.signum();
        self.engine.nudge_tempo(1.0 + self.nudging as f64 * self.settings.live.nudge / 100.0);
    }

    /// Performance mode was entered or left.
    pub(crate) fn lock_on_stage(&mut self) {
        if self.view.performing {
            self.locked_before = self.locked;
            self.locked |= self.settings.live.lock_on_stage;
        } else {
            self.locked = self.locked_before;
        }
    }

    pub(crate) fn live_action(&mut self, action: Action) {
        match action {
            Action::Panic => {
                self.engine.panic();
                self.listen(None);
                self.cue.engine.panic();
                self.status = "Every note was stopped".into();
            }
            Action::ToggleLock => {
                self.locked = !self.locked;
                self.status = match self.locked {
                    true => "Locked: the controllers play, and nothing else of the project can be changed",
                    false => "The lock is off",
                }
                .into();
            }
            Action::NudgeTempo(way) => {
                self.nudge(way);
                let percent = self.settings.live.nudge;
                self.status = match self.nudging {
                    1 => format!("The tempo is {percent} % faster while the key is held"),
                    -1 => format!("The tempo is {percent} % slower while the key is held"),
                    _ => "The tempo is as it was".into(),
                };
            }
            Action::SetLive(live) => {
                self.settings.live = live;
                self.save_settings();
                self.set_up_live();
                // Switched on, every value is sent afresh.
                self.stood.clear();
            }
            _ => {}
        }
    }

    /// How far along its travel a target of a learned control is, from 0 to 1. None for one
    /// that does not stand anywhere, such as a scene.
    pub(crate) fn stands_at(&self, target: MidiTarget) -> Option<f32> {
        match target {
            MidiTarget::Controller { id, axis } => {
                let (_, controller) = self.doc.controller(id)?;
                let at = self.controller_at(controller)[axis.min(1)];
                match &controller.kind {
                    kind if !kind.has_a_place() => None,
                    ControllerKind::Switch { positions, .. } => {
                        Some(at / positions.len().saturating_sub(1).max(1) as f32)
                    }
                    _ => Some(at),
                }
            }
            MidiTarget::Param(target) => {
                let held_in_beats = self.doc.module(target.module)?.beats.contains_key(&target.param);
                let about = self.setting(target.module, target.param).filter(|_| !held_in_beats)?;
                Some(to_knob(about, self.set_to(target)?))
            }
        }
    }

    /// Looks at where each learned value is now. One that something other than its control has
    /// moved is out of the hand of the control, and where it went is sent back to the hardware.
    pub(crate) fn follow_values(&mut self) {
        let mut stood = HashMap::new();
        let mut moved = Vec::new();
        for link in &self.doc.midi {
            let Some(stands) = self.stands_at(link.target) else { continue };
            let value = (stands.clamp(0.0, 1.0) * 127.0).round() as u8;
            stood.insert(link.target, value);
            if self.stood.get(&link.target) != Some(&value) && !self.by_hardware.contains(&link.target) {
                self.engine.let_go_of_hardware(link.target);
                moved.push([0xB0 | link.channel.min(15), link.control, value]);
            }
        }
        self.stood = stood;
        if !self.settings.live.send_back || moved.is_empty() {
            return;
        }
        // To the outputs that are listened to as well: those are controls, and not synths.
        let MidiSettings { inputs, outputs, .. } = &self.settings.midi;
        let controls: Vec<String> = outputs.iter().filter(|name| inputs.contains(name)).cloned().collect();
        if !controls.is_empty() {
            self.midi.send_back(&controls, &moved);
        }
    }

    /// What the project needs to be played, and what of it was not found.
    pub fn ready(&self) -> Ready {
        let mut ready = Ready::default();
        let mut seen = HashSet::new();
        for module in &self.doc.modules {
            let long = self.plays_files(module.id);
            let bank = self.bank(module);
            for slot in module.samples.iter().flatten().filter(|slot| seen.insert(&slot.hash)) {
                match self.samples.get(&slot.hash) {
                    _ if matches!(bank, Some(Ok(_))) => ready.banks += 1,
                    _ if long && self.long_file(module.id).is_some() => ready.long_files += 1,
                    Some(sound) if !long => {
                        ready.samples += 1;
                        ready.bytes += std::mem::size_of_val(&sound.data[..]);
                    }
                    _ => ready.missing.push(slot.name.clone()),
                }
            }
        }
        ready
    }
}
