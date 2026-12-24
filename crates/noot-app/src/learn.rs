//! MIDI learn: a control of MIDI hardware is given something to move, what the hardware does
//! with it is followed, and the controls of a project are kept as a setup for other projects.

use crate::{Action, App, Selected};
use noot_doc::{ControllerKind, Id, MidiLink, MidiTarget, ParamColumn, ParamRef};
use noot_engine::hardware_place;
use noot_module_api::from_knob;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// The ticks a control has to rest before where it was left is written into the project.
/// Until then the audio thread has it, and the project is not told of every step on the way.
const REST: u32 = 6;

/// What the screen has seen of a learned control.
#[derive(Default)]
pub(crate) struct Followed {
    /// The count of its moves when where it stood was last written into the project.
    written: u32,
    /// The count at the last tick, and the ticks it has stayed there.
    seen: u32,
    rested: u32,
    /// It is over the middle of its travel: a button that is pressed.
    down: bool,
}

const SETUP: &str = "nootsetup";
const SETUP_FORMAT: u32 = 1;

/// The learned controls of a project, kept for other projects: each by the names of what it
/// moves, since ids are a project's own.
#[derive(Serialize, Deserialize)]
struct Setup {
    format: u32,
    controls: Vec<SetupControl>,
}

#[derive(Serialize, Deserialize)]
struct SetupControl {
    channel: u8,
    control: u8,
    /// The view of a controller, or the module of a setting.
    on: String,
    /// The controller or the setting.
    name: String,
    /// For a controller: 1 for the way down of a viewport, or else 0. None for a setting.
    axis: Option<usize>,
}

/// "1 control", "2 controls".
fn counted(count: usize) -> String {
    format!("{count} control{}", if count == 1 { "" } else { "s" })
}

/// A learned control as it is shown: "CC 20 - ch 1".
pub fn midi_name(link: &MidiLink) -> String {
    format!("CC {} - ch {}", link.control, link.channel + 1)
}

impl App {
    /// What is waiting for a control of the hardware to be moved, to be moved by it from then on.
    pub fn learning(&self) -> Option<MidiTarget> {
        self.learning
    }

    /// The control of MIDI hardware that was learned for this.
    pub fn learned(&self, target: MidiTarget) -> Option<&MidiLink> {
        self.doc.midi.iter().find(|link| link.target == target)
    }

    /// What a control moves, by name: "Lead level", or "Space down" for the way down of a viewport.
    pub fn midi_target_name(&self, target: MidiTarget) -> String {
        match target {
            MidiTarget::Controller { id, axis } => {
                self.column_name(&ParamColumn { module: id, param: axis, cells: Default::default() })
            }
            MidiTarget::Param(target) => self.setting_name(target.module, target.param),
        }
    }

    /// The hardware setups that are saved, by name. Looked for when the settings page is opened.
    pub fn setups(&self) -> &[String] {
        &self.setups
    }

    fn setup_file(&self, name: &str) -> PathBuf {
        self.config.join("setups").join(format!("{name}.{SETUP}"))
    }

    pub(crate) fn find_setups(&mut self) {
        let files = std::fs::read_dir(self.config.join("setups")).into_iter().flatten().flatten();
        let named = |file: std::fs::DirEntry| {
            let path = file.path();
            (path.extension()? == SETUP).then(|| path.file_stem()?.to_str().map(str::to_string))?
        };
        self.setups = files.filter_map(named).collect();
        self.setups.sort();
    }

    /// The names a setup knows a target by.
    fn names_of(&self, target: MidiTarget) -> Option<(String, String, Option<usize>)> {
        match target {
            MidiTarget::Controller { id, axis } => {
                let (view, controller) = self.doc.controller(id)?;
                Some((view.name.clone(), controller.name.clone(), Some(axis)))
            }
            MidiTarget::Param(target) => {
                let about = self.setting(target.module, target.param)?;
                Some((self.doc.module(target.module)?.name.clone(), about.name.as_str().to_string(), None))
            }
        }
    }

    /// What in this project has the names a control of a setup was saved with.
    fn named(&self, control: &SetupControl) -> Option<MidiTarget> {
        let Some(axis) = control.axis else {
            let module = self.doc.modules.iter().find(|module| module.name == control.on)?;
            let params = self.descriptor(&module.kind)?.params.as_slice();
            let name = crate::name_now(&module.kind, &control.name);
            let param = params.iter().position(|about| about.name.as_str() == name)?;
            return Some(MidiTarget::Param(ParamRef { module: module.id, param }));
        };
        let view = self.doc.desks.iter().find(|view| view.name == control.on)?;
        let controller = view.controllers.iter().find(|controller| controller.name == control.name)?;
        Some(MidiTarget::Controller { id: controller.id, axis })
    }

    fn save_setup(&mut self, name: &str) -> Result<String, String> {
        if name.is_empty() || name.contains(['/', '\\']) {
            return Err("A setup needs a name, with no / in it".into());
        }
        let control = |link: &MidiLink| {
            let (on, name, axis) = self.names_of(link.target)?;
            Some(SetupControl { channel: link.channel, control: link.control, on, name, axis })
        };
        let controls: Vec<SetupControl> = self.doc.midi.iter().filter_map(control).collect();
        if controls.is_empty() {
            return Err("There is nothing to save: no control of MIDI hardware is learned in this project".into());
        }
        let (file, count) = (self.setup_file(name), controls.len());
        let text = serde_json::to_string_pretty(&Setup { format: SETUP_FORMAT, controls }).unwrap();
        let written = std::fs::create_dir_all(file.parent().unwrap()).and_then(|()| std::fs::write(&file, text));
        written.map_err(|e| format!("The setup was not saved: {e}"))?;
        self.find_setups();
        Ok(format!("Saved the setup {name}: {}", counted(count)))
    }

    fn use_setup(&mut self, name: &str) -> Result<String, String> {
        let text = std::fs::read_to_string(self.setup_file(name)).map_err(|e| format!("{name} was not read: {e}"))?;
        let setup: Setup = serde_json::from_str(&text).map_err(|e| format!("{name} is not a setup: {e}"))?;
        if setup.format > SETUP_FORMAT {
            return Err(format!("{name} was made by a later version of noot"));
        }
        let found: Vec<MidiLink> = setup
            .controls
            .iter()
            .filter_map(|control| {
                Some(MidiLink { channel: control.channel, control: control.control, target: self.named(control)? })
            })
            .collect();
        // What the setup has a control for is moved by that control, and no longer by another.
        let kept = self.doc.midi.iter().filter(|link| found.iter().all(|new| new.target != link.target));
        let links: Vec<MidiLink> = kept.chain(&found).copied().collect();
        if !found.is_empty() {
            self.edit(&format!("Use the setup {name}"), |e| e.set_midi(links));
        }
        Ok(format!("{name}: {} of {} matched by name in this project", found.len(), counted(setup.controls.len())))
    }

    pub(crate) fn learn_action(&mut self, action: Action) -> Result<(), Action> {
        match action {
            Action::LearnSelected => match self.view.selected {
                Selected::Controller(id) => self.run(Action::LearnMidi(MidiTarget::Controller { id, axis: 0 })),
                _ => {
                    self.status = "Select a controller, then a control of the MIDI hardware can learn to move it".into()
                }
            },
            Action::LearnMidi(target) if self.learning == Some(target) => {
                self.learning = None;
                self.status = "MIDI learn is off".into();
            }
            Action::LearnMidi(target) => {
                // A control that was moved before now does not count.
                self.live.moved_control();
                self.learning = Some(target);
                let name = self.midi_target_name(target);
                self.status = format!("Move a control of the MIDI hardware: it will move {name}");
            }
            Action::ForgetMidi(target) => {
                let name = self.midi_target_name(target);
                let links: Vec<MidiLink> = self.doc.midi.iter().filter(|link| link.target != target).copied().collect();
                if self.edit(&format!("Forget the MIDI control of {name}"), |e| e.set_midi(links)) {
                    self.status = format!("No control of the MIDI hardware moves {name} any more");
                }
            }
            Action::SaveSetup(name) => self.status = self.save_setup(&name).unwrap_or_else(|why| why),
            Action::UseSetup(name) => self.status = self.use_setup(&name).unwrap_or_else(|why| why),
            other => return Err(other),
        }
        Ok(())
    }

    /// Where a learned control at `knob` of its travel has a controller, the rest of which is
    /// where the project has it.
    fn hardware_at(&self, id: Id, axis: usize, knob: f32) -> Option<[f32; 2]> {
        let (_, controller) = self.doc.controller(id)?;
        if !controller.kind.has_a_place() {
            return None;
        }
        let mut at = self.controller_at(controller);
        at[axis.min(1)] = hardware_place(&controller.kind, knob);
        Some(at)
    }

    /// Learns the control that was moved, if one is waited for. Then follows what the
    /// hardware has done with the learned controls: the audio thread has moved the sound
    /// already. Here the screen is shown where each stands, and once a control rests, where
    /// it was left is written into the project.
    pub(crate) fn follow_hardware(&mut self) {
        if let (Some((channel, control)), Some(target)) = (self.live.moved_control(), self.learning) {
            self.learning = None;
            let others = self.doc.midi.iter().filter(|link| link.target != target).copied();
            let links: Vec<MidiLink> = others.chain([MidiLink { channel, control, target }]).collect();
            let name = self.midi_target_name(target);
            self.edit("MIDI learn", |e| e.set_midi(links));
            // The press that is learned presses nothing.
            self.followed.entry(target).or_default().down = true;
            self.status = format!("CC {control} on channel {} moves {name}", channel + 1);
        }
        let waiting = |link: &&MidiLink| self.engine.hardware_waiting(link.target).is_some();
        let waits = self.doc.midi.iter().find(waiting).map(|link| link.target);
        if let Some((target, knob)) = waits.and_then(|target| Some((target, self.engine.hardware_waiting(target)?)))
            && self.waits != Some((target, knob))
            && let Some(stands) = self.stands_at(target)
        {
            let way = if knob < stands { "up" } else { "down" };
            let percent = |at: f32| (at * 100.0).round();
            self.status = format!(
                "Turn the control {way} to take hold of {}: the control is at {} %, and the value at {} %",
                self.midi_target_name(target),
                percent(knob),
                percent(stands)
            );
        }
        self.waits = waits.and_then(|target| Some((target, self.engine.hardware_waiting(target)?)));
        let (mut held, mut rested, mut pressed) = (Vec::new(), Vec::new(), Vec::new());
        for link in &self.doc.midi {
            let Some((moves, knob)) = self.engine.hardware(link.target) else { continue };
            let followed = self.followed.entry(link.target).or_default();
            if moves == followed.written {
                continue;
            }
            let moved = moves != followed.seen;
            if let MidiTarget::Controller { id, .. } = link.target {
                if knob >= 0.5 && !followed.down {
                    pressed.push(id);
                }
                followed.down = knob >= 0.5;
            }
            (followed.seen, followed.rested) = (moves, if moved { 0 } else { followed.rested + 1 });
            if followed.rested >= REST {
                followed.written = moves;
                rested.push((link.target, knob));
            } else {
                held.push((link.target, knob, moved));
            }
        }
        self.by_hardware =
            held.iter().map(|(target, ..)| *target).chain(rested.iter().map(|(target, _)| *target)).collect();
        // The places of the tick before are not where the project has the controllers.
        self.hardware.clear();
        self.hardware_moved.clear();
        for (target, knob, moved) in held {
            // A control that moves a setting is a knob turned by hand: a recording keeps it.
            // A control that has yet to catch up with its setting moves nothing.
            if let (MidiTarget::Param(ParamRef { module, param }), true) = (target, moved)
                && self.engine.hardware_waiting(target).is_none()
            {
                self.knob_turned(module, param, knob, false);
            }
            let MidiTarget::Controller { id, axis } = target else { continue };
            let Some(at) = self.hardware_at(id, axis, knob) else { continue };
            // A viewport can have a control for each way.
            match self.hardware.iter_mut().find(|(held, _)| *held == id) {
                Some((_, place)) => place[axis.min(1)] = at[axis.min(1)],
                None => self.hardware.push((id, at)),
            }
            if moved {
                self.hardware_moved.push(id);
            }
        }
        // These buttons are pressed here. The audio thread has pressed the others.
        for id in pressed {
            let kind = self.doc.controller(id).map(|(_, controller)| &controller.kind);
            if let Some(ControllerKind::Launch { .. } | ControllerKind::Play(_)) = kind {
                self.run(Action::PlayController { id, at: [1.0, 0.0], done: true });
            }
        }
        for (target, knob) in rested {
            match target {
                MidiTarget::Controller { id, axis } => {
                    let name = self.doc.controller(id).map(|(_, controller)| controller.name.clone());
                    if let Some((name, at)) = name.zip(self.hardware_at(id, axis, knob)) {
                        self.place(format!("Set {name}"), &[(id, at)], true, false);
                    }
                }
                MidiTarget::Param(ParamRef { module, param }) => {
                    if let Some(about) = self.setting(module, param) {
                        let value = from_knob(about, knob);
                        self.as_played(|app| app.run(Action::SetParam { module, param, value, done: true }));
                    }
                }
            }
        }
    }
}
