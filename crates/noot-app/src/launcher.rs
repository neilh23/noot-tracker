//! The launcher: patterns that are started by hand, and the recording of what was started.

use crate::{Action, App, Tab};
use noot_core::Tick;
use noot_doc::{FollowOn, Id, Scene, Slot, Timing};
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
        if self.recording() && self.launching() && self.performance.is_none() {
            // What plays already is recorded from here on.
            let playing = self.lanes_now.iter().filter_map(|(part, now)| Some((*part, now.plays?)));
            let open = playing.map(|(part, playing)| (part, (playing.pattern, playing.since, here)));
            self.performance = Some(Performance { start: here, open: open.collect(), done: Vec::new() });
        }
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
        if self.performance.is_some() && !(self.recording() && self.launching()) {
            self.end_performance(here);
        }
        if !self.launching() {
            self.lanes_now.clear();
        }
    }

    /// Writes what was launched into the song as blocks. The lanes that were played hold
    /// nothing else in that stretch, so the song sounds as the performance did.
    fn end_performance(&mut self, here: Tick) {
        let Some(mut performance) = self.performance.take() else { return };
        let open = performance.open.into_values().map(|(pattern, since, from)| (pattern, since, from, here));
        performance.done.extend(open);
        performance.done.retain(|(pattern, _, from, to)| from < to && self.doc.pattern(*pattern).is_some());
        // As they were played, so that the new ones get their numbers in that order.
        performance.done.sort_by_key(|(pattern, _, from, _)| (*from, *pattern));
        if performance.done.is_empty() {
            return;
        }
        let blocks = crate::counted(performance.done.len(), "block");
        let written = self.as_played(|app| {
            app.edit("Record the performance", |e| {
                let part = |pattern: Id| e.doc().pattern(pattern).map(|pattern| pattern.module);
                let played: BTreeSet<Id> = performance.done.iter().filter_map(|done| part(done.0)).collect();
                for part in played {
                    e.clear_lane(part, performance.start, here)?;
                }
                for (pattern, since, from, to) in &performance.done {
                    let length = e.doc().pattern(*pattern).map_or(1, |pattern| pattern.length()).max(1);
                    let block = e.add_block(*pattern, *from, to - from)?;
                    e.change_block(block, |block| block.offset = (from - since).rem_euclid(length))?;
                }
                Ok(())
            })
        });
        if written {
            self.status = format!("What was launched is in the song now, as {blocks}. The timeline shows it");
        }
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
