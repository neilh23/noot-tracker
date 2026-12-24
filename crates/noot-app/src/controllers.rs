//! The controller editor: the settings tagged for it, its views, and the controllers on them.

use crate::{Action, App, RecordMode, Selected, Tab, show_value, value_of};
use noot_doc::{Controller, ControllerKind, Curve, Desk, Edit, Id, ParamRef, Position, Way};
use noot_engine::along;
use noot_module_api::Param;
use std::sync::Arc;

/// What can be put on a view of the controller editor.
#[derive(Clone, Debug, PartialEq)]
pub enum NewController {
    /// A knob for a setting, over the whole of its range.
    Knob(ParamRef),
    CrossFader,
    Viewport,
    Switch,
    /// A button that takes the controllers of the view back to where they stand now.
    Scene,
    /// A meter of how loud a module is.
    Meter(Id),
    Label,
    /// The slots of a looper.
    Loops(Id),
    /// A button that has the keys play a module or a group, or with none the split.
    Play(Option<Id>),
    /// A button for a scene of the launcher, or for the slot it has for a part.
    Launch {
        scene: Id,
        part: Option<Id>,
    },
    /// The squares of a routing matrix.
    Grid(Id),
    Tempo,
}

/// The smallest a controller can be made, in points.
pub const SMALLEST_CONTROLLER: f32 = 40.0;

impl App {
    /// The view of the controller editor that is shown: the one chosen, or the first.
    pub fn desk(&self) -> Option<&Arc<Desk>> {
        self.view.desk.and_then(|id| self.doc.desk(id)).or(self.doc.desks.first())
    }

    /// Where a controller stands, from 0 to 1 along its travel. A knob, a slider and a button
    /// stand where their setting is. A viewport has a place across and a place down, and a
    /// switch the number of its position.
    pub fn controller_at(&self, controller: &Controller) -> [f32; 2] {
        // One that the audio thread is taking somewhere, or that a pattern of recorded moves
        // has put somewhere, is where the audio thread has it.
        if let Some((_, at)) = self.placed_live().find(|(id, _)| *id == controller.id) {
            return *at;
        }
        match &controller.kind {
            ControllerKind::Knob(way) | ControllerKind::Slider(way) | ControllerKind::Button { way, .. } => {
                [self.way_at(way).unwrap_or(0.0), 0.0]
            }
            kind => kind.place().unwrap_or_default(),
        }
    }

    /// True while the audio thread is taking controllers somewhere: a scene that fades.
    pub fn controllers_moving(&self) -> bool {
        !self.moving.is_empty()
    }

    /// The controllers that are where the audio thread has them, and not where the project does.
    fn placed_live(&self) -> impl Iterator<Item = &(Id, [f32; 2])> {
        self.hardware.iter().chain(&self.moving).chain(&self.driven)
    }

    /// The value a setting has in the project, as it is shown: "-4.0 dB".
    pub fn shown(&self, target: ParamRef) -> String {
        self.set_to(target).map_or(String::new(), |value| self.in_words(target.module, target.param, value))
    }

    pub(crate) fn set_to(&self, target: ParamRef) -> Option<f32> {
        let about = self.setting(target.module, target.param)?;
        // What a controller on its way sets is where that controller has it.
        let on_the_way = |(id, at): &(Id, [f32; 2])| Some(self.controller_sets(&self.doc.controller(*id)?.1.kind, *at));
        if let Some((_, value)) = self.placed_live().filter_map(on_the_way).flatten().find(|(set, _)| *set == target) {
            return Some(value);
        }
        Some(self.doc.module(target.module)?.params.get(target.param).copied().unwrap_or(about.default))
    }

    /// How far along its way a setting is.
    fn way_at(&self, way: &Way) -> Option<f32> {
        let about = self.setting(way.target.module, way.target.param)?;
        Some(along(way, about, self.set_to(way.target)?))
    }

    /// What a controller sets when it stands at `at`: the audio thread works it out the same way.
    pub fn controller_sets(&self, kind: &ControllerKind, at: [f32; 2]) -> Vec<(ParamRef, f32)> {
        let mut sets = Vec::new();
        let about = |target: ParamRef| self.setting(target.module, target.param);
        noot_engine::controller_sets(kind, at, about, |target, value| sets.push((target, value)));
        sets
    }

    /// Writes values to settings.
    fn writing(&self, sets: Vec<(ParamRef, f32)>) -> impl Fn(&mut Edit) -> Result<(), String> + use<> {
        let params = |(target, value): (ParamRef, f32)| {
            let module = self.doc.module(target.module)?;
            Some((target, self.descriptor(&module.kind)?.params.as_slice(), value))
        };
        let writes: Vec<(ParamRef, &'static [Param], f32)> = sets.into_iter().filter_map(params).collect();
        move |e| {
            for (target, params, value) in &writes {
                e.change_module(target.module, |m| *value_of(m, params, target.param) = *value)?;
            }
            Ok(())
        }
    }

    pub(crate) fn controller_action(&mut self, action: Action) -> Result<(), Action> {
        use Action::*;
        match action {
            TagParam { module, param, on } => {
                let target = ParamRef { module, param };
                if self.setting(module, param).is_none() || self.doc.tagged.contains(&target) == on {
                    return Ok(());
                }
                let name = self.setting_name(module, param);
                let mut tagged = self.doc.tagged.clone();
                match on {
                    true => tagged.push(target),
                    false => tagged.retain(|tag| *tag != target),
                }
                let label = match on {
                    true => format!("Tag {name} for the controller editor"),
                    false => format!("Take the tag off {name}"),
                };
                self.edit(&label, |e| e.set_tagged(tagged));
            }
            AddDesk => {
                let name = format!("View {}", self.doc.desks.len() + 1);
                let mut made = None;
                self.edit(&format!("Add the view {name}"), |e| {
                    made = Some(e.add_desk(&name));
                    Ok(())
                });
                self.show_desk(made);
            }
            ShowDesk(id) => self.show_desk(Some(id)),
            RenameDesk { id, name } => {
                let Some(desk) = self.doc.desk(id) else { return Ok(()) };
                let label = format!("Rename the view {} to {name}", desk.name);
                self.edit(&label, |e| e.change_desk(id, |desk| desk.name = name));
            }
            DeleteDesk(id) => {
                let Some(desk) = self.doc.desk(id) else { return Ok(()) };
                let label = format!("Delete the view {}", desk.name);
                self.edit(&label, |e| e.remove_desk(id));
                self.show_desk(None);
            }
            ToggleLayout => {
                self.view.layout = !self.view.layout;
                self.status = match self.view.layout {
                    true => "Edit layout: drag a controller to move it, and its corner to resize it".into(),
                    false => "The controllers are played again".into(),
                };
            }
            AddController { new, pos } => self.add_controller(new, pos),
            MoveController { id, pos, done } => {
                let Some((desk, controller)) = self.doc.controller(id) else { return Ok(()) };
                let (desk, label) = (desk.id, format!("Move the controller {}", controller.name));
                let pos = pos.map(|along| along.max(0.0));
                self.drag(label, done, |e| e.change_controller(desk, id, |controller| controller.pos = pos));
            }
            ResizeController { id, size, done } => {
                let Some((desk, controller)) = self.doc.controller(id) else { return Ok(()) };
                let (desk, label) = (desk.id, format!("Resize the controller {}", controller.name));
                let size = size.map(|along| along.max(SMALLEST_CONTROLLER));
                self.drag(label, done, |e| e.change_controller(desk, id, |controller| controller.size = size));
            }
            RenameController { id, name } => {
                let Some((desk, controller)) = self.doc.controller(id) else { return Ok(()) };
                let (desk, label) = (desk.id, format!("Rename the controller {} to {name}", controller.name));
                self.edit(&label, |e| e.change_controller(desk, id, |controller| controller.name = name));
            }
            SetController { id, kind, done } => {
                let Some((desk, controller)) = self.doc.controller(id) else { return Ok(()) };
                let (desk, label) = (desk.id, format!("Change the controller {}", controller.name));
                self.drag(label, done, |e| e.change_controller(desk, id, |controller| controller.kind = kind));
            }
            PlayController { id, at, done } => self.play_controller(id, at, done),
            StoreScene(id) => {
                let Some((desk, scene)) = self.doc.controller(id) else { return Ok(()) };
                let (places, name) = (self.places_on(desk), scene.name.clone());
                let (desk, stored) = (desk.id, crate::counted(places.len(), "controller"));
                let store = |controller: &mut Controller| {
                    if let ControllerKind::Scene { places: kept, .. } = &mut controller.kind {
                        *kept = places;
                    }
                };
                if self.edit(&format!("Store the scene {name}"), |e| e.change_controller(desk, id, store)) {
                    self.status = format!("The scene {name} has where {stored} stand now");
                }
            }
            // In the launcher, record writes a new song, and asks first.
            ToggleRecord if !self.view.record && self.view.song_mode && self.view.launcher => {
                self.run(RecordFromLauncher { sure: false })
            }
            ToggleRecord => {
                self.view.record = !self.view.record;
                // A song that is recorded into plays on past its end.
                self.engine.play_on(self.view.record);
                self.status = match (self.view.record, self.records()) {
                    (true, Some(module)) => format!(
                        "Record is on: {} and the moves of controllers are recorded while the song plays",
                        self.name_of(module)
                    ),
                    (true, None) => "Record is on: the moves of controllers are kept while the song plays".into(),
                    (false, _) => "Record is off".into(),
                };
            }
            SetRecordMode(mode) => {
                self.view.record_mode = mode;
                self.status = match mode {
                    RecordMode::Overwrite => "Recording takes out every move that was there before",
                    RecordMode::Add => "Recording adds to the moves that were there before",
                    RecordMode::Touch => "Recording takes out the moves of a controller while it is held",
                }
                .into();
            }
            TogglePerformance => {
                self.view.performing = !self.view.performing;
                if self.view.performing {
                    self.run(Action::ShowTab(Tab::Controllers));
                    self.view.layout = false;
                    self.status = "Performance mode: Esc goes back".into();
                }
                self.lock_on_stage();
            }
            other => return Err(other),
        }
        Ok(())
    }

    fn show_desk(&mut self, desk: Option<Id>) {
        self.view.desk = desk;
        if let Selected::Controller(id) = self.view.selected
            && self.desk().is_none_or(|desk| desk.controllers.iter().all(|controller| controller.id != id))
        {
            self.view.selected = Selected::Nothing;
        }
    }

    pub(crate) fn delete_controller(&mut self, id: Id) {
        let Some((desk, controller)) = self.doc.controller(id) else { return };
        let (desk, label) = (desk.id, format!("Delete the controller {}", controller.name));
        self.edit(&label, |e| e.remove_controller(desk, id));
        self.view.selected = Selected::Nothing;
    }

    /// Puts a controller on the view that is shown, at `pos` or below everything that is
    /// there. The first controller of a project makes its first view.
    fn add_controller(&mut self, new: NewController, pos: Option<[f32; 2]>) {
        let (name, size, kind) = match new {
            NewController::Knob(target) => {
                let Some(about) = self.setting(target.module, target.param) else { return };
                let way = Way { target, from: about.min, to: about.max, curve: Curve::Linear };
                (self.setting_name(target.module, target.param), [112.0, 161.0], ControllerKind::Knob(way))
            }
            NewController::CrossFader => {
                ("Cross-fader".into(), [420.0, 132.0], ControllerKind::CrossFader { ends: [None, None], at: 0.5 })
            }
            NewController::Viewport => {
                let kind = ControllerKind::Viewport { sets: Vec::new(), curves: [Curve::Linear; 2], at: [0.5; 2] };
                ("Viewport".into(), [368.0, 330.0], kind)
            }
            NewController::Switch => {
                let positions = ["On", "Off"].map(|name| Position { name: name.into(), sets: Vec::new() }).to_vec();
                ("Switch".into(), [300.0, 220.0], ControllerKind::Switch { positions, at: 0 })
            }
            NewController::Meter(module) => {
                let Some(module) = self.doc.module(module) else { return };
                (module.name.clone(), [96.0, 330.0], ControllerKind::Meter(module.id))
            }
            NewController::Scene => {
                let scenes = |desk: &Arc<Desk>| {
                    desk.controllers.iter().filter(|c| matches!(c.kind, ControllerKind::Scene { .. })).count()
                };
                let name = format!("Scene {}", self.desk().map_or(0, scenes) + 1);
                let places = self.desk().map_or(Vec::new(), |desk| self.places_on(desk));
                (name, [112.0, 80.0], ControllerKind::Scene { places, fade: 0.0 })
            }
            NewController::Label => ("Label".into(), [300.0, 28.0], ControllerKind::Label),
            NewController::Loops(module) => (self.module_name(module), [560.0, 236.0], ControllerKind::Loops(module)),
            NewController::Grid(module) => (self.module_name(module), [400.0, 236.0], ControllerKind::Grid(module)),
            NewController::Play(id) => {
                let name = id.map_or("Split".into(), |id| self.name_of(id));
                (name, [148.0, 92.0], ControllerKind::Play(id))
            }
            NewController::Launch { scene, part } => {
                let Some(of) = self.doc.launcher.scene(scene) else { return };
                let slot = part.and_then(|part| of.slots.get(&part)).and_then(|slot| self.doc.pattern(slot.pattern));
                let name = slot.map_or(of.name.clone(), |pattern| self.doc.pattern_name(pattern));
                (name, [148.0, 92.0], ControllerKind::Launch { scene, part })
            }
            NewController::Tempo => ("Tempo".into(), [220.0, 132.0], ControllerKind::Tempo),
        };
        let desk = self.desk().map(|desk| desk.id);
        let lowest = self.desk().into_iter().flat_map(|desk| &desk.controllers).map(|c| c.pos[1] + c.size[1]);
        let pos = pos.unwrap_or([20.0, lowest.fold(0.0, f32::max) + 20.0]).map(|along| along.max(0.0));
        let mut made = None;
        self.edit(&format!("Add the controller {name}"), |e| {
            let desk = desk.unwrap_or_else(|| e.add_desk("View 1"));
            made = Some((desk, e.add_controller(desk, &name, pos, size, kind)?));
            Ok(())
        });
        if let Some((desk, controller)) = made {
            self.view.desk = Some(desk);
            self.view.selected = Selected::Controller(controller);
        }
    }

    /// Where each controller of a view that can be put somewhere stands now.
    fn places_on(&self, desk: &Desk) -> Vec<(Id, [f32; 2])> {
        let placed = |controller: &&Controller| controller.kind.has_a_place();
        desk.controllers
            .iter()
            .filter(placed)
            .map(|controller| (controller.id, self.controller_at(controller)))
            .collect()
    }

    /// Moves a controller as a player does, and sets what it sets. A scene goes to what it
    /// has stored.
    fn play_controller(&mut self, id: Id, at: [f32; 2], done: bool) {
        let Some((_, controller)) = self.doc.controller(id) else { return };
        let (mut kind, name) = (controller.kind.clone(), controller.name.clone());
        if let ControllerKind::Scene { places, fade } = kind {
            return self.go_to_scene(id, name, places, fade);
        }
        if let ControllerKind::Launch { scene, part } = kind {
            let plays = |part: Id| self.lane_now(part).plays.is_some_and(|playing| playing.scene == scene);
            return self.run(match part {
                Some(part) if plays(part) => Action::StopLane(part),
                Some(part) => Action::Launch { scene, part },
                None => Action::LaunchScene(scene),
            });
        }
        if let ControllerKind::Play(id) = kind {
            return self.run(Action::PlayWith(id));
        }
        // A switch is given the number of a position.
        let put = kind.put(at);
        // The user has hold of it now: the audio thread lets go of it, and has it where the
        // hand does.
        if self.placed_live().any(|(live, _)| *live == id) {
            self.engine.take_controller(id, put);
            self.moving.retain(|(moving, _)| *moving != id);
            self.driven.retain(|(driven, _)| *driven != id);
        }
        let sets = self.controller_sets(&kind, put);
        let said = match (&kind, &sets[..]) {
            (ControllerKind::Switch { positions, at }, _) => positions.get(*at).map(|position| position.name.clone()),
            (_, [(target, value)]) => self.setting(target.module, target.param).map(|about| show_value(about, *value)),
            _ => None,
        };
        self.place_controllers(format!("Set {name}"), &[(id, at)], done);
        // It is held until it is let go of.
        self.held.retain(|held| *held != id);
        if !done {
            self.held.push(id);
        }
        if let Some(said) = said {
            self.status = format!("{name}: {said}");
        }
    }

    /// Puts controllers where they are said to stand, and sets what they set there, as one step.
    pub(crate) fn place_controllers(&mut self, label: String, places: &[(Id, [f32; 2])], done: bool) {
        self.place(label, places, done, true);
    }

    /// The same. Without `as_moves`, where they are put is not written into the song while
    /// moves are recorded: for a control of the hardware that has come to rest, whose moves
    /// were recorded on the way.
    pub(crate) fn place(&mut self, label: String, places: &[(Id, [f32; 2])], done: bool, as_moves: bool) {
        let (mut kinds, mut sets, mut put_at) = (Vec::new(), Vec::new(), Vec::new());
        for (id, at) in places {
            let Some((desk, controller)) = self.doc.controller(*id) else { continue };
            let mut kind = controller.kind.clone();
            let put = kind.put(*at);
            sets.extend(self.controller_sets(&kind, put));
            kinds.push((desk.id, *id, kind));
            put_at.push((*id, put));
        }
        let write = self.writing(sets);
        let change = |e: &mut Edit| {
            for (desk, id, kind) in kinds {
                e.change_controller(desk, id, |controller| controller.kind = kind)?;
            }
            write(e)
        };
        // While moves are recorded, where the controllers were put is written into the song too.
        let recorded = self.recorded(if as_moves { &put_at } else { &[] });
        self.as_played(|app| match recorded {
            Some(step) => app.record(step, change),
            None => app.drag(label, done, change),
        });
    }

    /// Takes the controllers back to where a scene has them: at once, or on the audio
    /// thread in the time of the scene.
    fn go_to_scene(&mut self, id: Id, name: String, places: Vec<(Id, [f32; 2])>, fade: f32) {
        let label = format!("Go to the scene {name}");
        if fade > 0.0 {
            self.engine.move_controller(id, [0.0; 2], 0);
            self.landing = Some(label);
            return self.status = format!("Going to the scene {name} in {fade:.1} s");
        }
        self.place_controllers(label, &places, true);
        self.status = format!("Scene {name}");
    }

    /// Follows the controllers that the audio thread is taking somewhere, and writes where
    /// it took them into the project.
    pub(crate) fn follow_controllers(&mut self) {
        let ids = || self.doc.desks.iter().flat_map(|desk| &desk.controllers).map(|controller| controller.id);
        let landed: Vec<(Id, [f32; 2])> = ids().filter_map(|id| Some((id, self.engine.landed(id)?))).collect();
        self.driven = ids().filter_map(|id| Some((id, self.engine.driven(id)?))).collect();
        self.moving = ids().filter_map(|id| Some((id, self.engine.moving(id)?))).collect();
        if landed.is_empty() {
            return;
        }
        let done = self.moving.is_empty();
        let label = self.landing.clone().unwrap_or_else(|| "Move the controllers".into());
        self.place_controllers(label, &landed, done);
        if done {
            self.landing = None;
        }
    }
}
