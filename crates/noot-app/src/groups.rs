//! Groups of modules: making them and taking them apart, opening and shutting them, and the
//! knobs a group shows on the outside.

use crate::files::Done;
use crate::{Action, App, Cursor, Item, Selected};
use noot_core::{Sample, TICKS_PER_BEAT, Tick};
use noot_doc::{Block, Edit, Group, Id, Link, LinkKind, Module, ParamRef, Pattern, Plays, SampleRef};
use noot_storage::StoredSample;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// What the name of a saved group ends in.
pub const GROUP: &str = "nootgroup";
/// Goes up when the way a group is written changes.
const GROUP_FORMAT: u32 = 12;

/// A group as a file: its modules as they are set, the links between them, and the group
/// with the groups inside it. The ids are those of the project it was saved from.
#[derive(Serialize, Deserialize)]
pub(crate) struct SavedGroup {
    format: u32,
    pub(crate) modules: Vec<Module>,
    links: Vec<Link>,
    groups: Vec<Group>,
}

pub(crate) fn read_group(path: &Path) -> Result<SavedGroup, String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let not_a_group = |_| "it is not a group".to_string();
    let mut saved: serde_json::Value = serde_json::from_str(&text).map_err(not_a_group)?;
    // Format 1 could hold a Random modulator, which is the random shape of the LFO now, and
    // up to format 2 a reverb had no types. Up to format 3 a group said whether it was open:
    // that is not read, and a group from before is not kept open. Up to format 4 a group
    // did not say that its sources play all together: one from before plays each by itself.
    // Up to format 5 a drum synth had four drums, and a note between two played the lower.
    // Up to format 6 that its sources play all together was said by the group, and it had no
    // part that its modules could play. Up to format 7 it had no volume, pan, mute, solo or
    // bypass of its own, and its samples were left out: that is what is read when they are
    // not there. Up to format 8 two kinds of module had other names. Up to format 9 a VocalNoot
    // took no breaths. Up to format 10 a group had no output of its own, and the links that left
    // it were not saved: `load_group` gives one from before its output, and links to it what
    // went nowhere inside the group. Up to format 11 there was a Timpani module, which is the
    // timpani type of the tuned percussion now.
    if saved["format"].as_u64() == Some(1) {
        noot_storage::the_random_modulator_became_a_shape(&mut saved);
    }
    if saved["format"].as_u64().is_some_and(|format| format < 3) {
        noot_storage::the_reverb_has_types(&mut saved);
    }
    if saved["format"].as_u64().is_some_and(|format| format < 6) {
        noot_storage::the_drum_synth_has_more_drums(&mut saved);
    }
    if saved["format"].as_u64().is_some_and(|format| format < 7) {
        noot_storage::a_module_can_play_the_part_of_another(&mut saved);
    }
    if saved["format"].as_u64().is_some_and(|format| format < 9) {
        noot_storage::two_modules_have_other_names(&mut saved);
    }
    if saved["format"].as_u64().is_some_and(|format| format < 10) {
        noot_storage::a_singer_takes_breaths(&mut saved);
    }
    if saved["format"].as_u64().is_some_and(|format| format < 12) {
        noot_storage::the_timpani_are_a_type_of_tuned_percussion(&mut saved);
    }
    let group: SavedGroup = serde_json::from_value(saved).map_err(not_a_group)?;
    if group.format > GROUP_FORMAT {
        return Err("it was made by a later version of noot".into());
    }
    Ok(group)
}

impl App {
    /// The modules and groups that are selected in the module editor: the one that was
    /// selected first, and those picked with it.
    pub fn picked(&self) -> Vec<Id> {
        let first = match self.view.selected {
            Selected::Module(id) | Selected::Group(id) => Some(id),
            _ => None,
        };
        first.into_iter().chain(self.view.also.iter().copied()).collect()
    }

    /// True while a group is drawn open in the module editor, with the modules in it on the
    /// floor: it is kept open, or it is selected, or something in it is. A link is in it
    /// when the modules at both its ends are.
    pub fn is_open(&self, group: Id) -> bool {
        let doc = &self.doc;
        let inside = |id: &Id| match doc.module(*id) {
            Some(module) => doc.groups_from(module.group).contains(&group),
            None => doc.groups_from(Some(*id)).contains(&group),
        };
        let link = match self.view.selected {
            Selected::Link(id) => doc.link(id),
            _ => None,
        };
        doc.group(group).is_some_and(|found| found.kept_open)
            || self.picked().iter().any(inside)
            || link.is_some_and(|link| inside(&link.from) && inside(&link.to))
    }

    /// The group whose box stands for a module in the module editor: the outermost group
    /// around it that is not drawn open.
    pub fn shut_around(&self, module: Id) -> Option<Id> {
        self.doc.groups_of(module).into_iter().rev().find(|id| !self.is_open(*id))
    }

    fn group_name(&self, id: Id) -> String {
        self.doc.group(id).map_or(String::new(), |group| group.name.clone())
    }

    /// The blocks that are handled with a block, the block itself first. On the one lane of a
    /// group they are the blocks of the other parts of the group that start and end with it.
    pub fn partners(&self, block: Id) -> Vec<Id> {
        let Some((lane, found)) = self.doc.block(block) else { return Vec::new() };
        let Some(group) = self.doc.lane_group(lane.module) else { return vec![block] };
        let beside = |other: &&Arc<noot_doc::Lane>| {
            other.id != lane.id && self.doc.lane_group(other.module) == Some(group) && !self.led(other.module)
        };
        let others = self.doc.lanes.iter().filter(beside).flat_map(|other| &other.blocks);
        let same = others.filter(|other| (other.start, other.length) == (found.start, found.length));
        std::iter::once(block).chain(same.map(|other| other.id)).collect()
    }

    /// What can have a part in a group, in the order it is shown: the group and the groups
    /// inside it, and then each module that plays patterns of its own.
    fn parts_in(&self, group: Id) -> impl Iterator<Item = Id> {
        let groups = self.doc.groups.iter().map(|inner| inner.id);
        let modules = self.doc.modules.iter().map(|module| module.id).filter(|id| !self.led(*id));
        groups.chain(modules).filter(move |id| self.doc.groups_of(*id).contains(&group))
    }

    /// The blocks on the one lane of a group, in the order they play: of the blocks of its
    /// parts that start and end together, that of the first.
    pub fn group_blocks(&self, group: Id) -> Vec<Block> {
        let mut blocks: Vec<Block> = Vec::new();
        for part in self.parts_in(group).filter(|part| self.doc.lane_group(*part) == Some(group)) {
            let lane = self.doc.lanes.iter().find(|lane| lane.module == part);
            for block in lane.map_or(&[][..], |lane| &lane.blocks) {
                if !blocks.iter().any(|b| (b.start, b.length) == (block.start, block.length)) {
                    blocks.push(*block);
                }
            }
        }
        blocks.sort_by_key(|block| block.start);
        blocks
    }

    /// What a block on the one lane of a group plays: the name its patterns share, or each name.
    pub fn group_block_name(&self, block: Id) -> String {
        let mut names: Vec<&str> = Vec::new();
        for partner in self.partners(block) {
            let pattern = self.doc.block(partner).and_then(|(_, block)| self.doc.pattern(block.pattern));
            if let Some(pattern) = pattern.filter(|pattern| !names.contains(&pattern.name.as_str())) {
                names.push(&pattern.name);
            }
        }
        names.join(" + ")
    }

    fn patterns_in(&self, group: Id) -> impl Iterator<Item = &Arc<Pattern>> {
        // The patterns that a module does not play are not shown.
        let inside = move |pattern: &&Arc<Pattern>| {
            self.doc.groups_of(pattern.module).contains(&group) && !self.led(pattern.module)
        };
        self.doc.patterns.iter().filter(|pattern| pattern.base.is_none()).filter(inside)
    }

    /// The combined patterns of a group: the names that the patterns of the group and of its
    /// modules have, each once. Those that share a name are one combined pattern.
    pub fn combined(&self, group: Id) -> Vec<String> {
        let mut names: Vec<String> = Vec::new();
        for pattern in self.patterns_in(group) {
            if !names.contains(&pattern.name) {
                names.push(pattern.name.clone());
            }
        }
        names
    }

    /// The parts of a combined pattern: for the group and for each module in it that has a
    /// pattern of this name, the first.
    pub fn parts(&self, group: Id, name: &str) -> Vec<Id> {
        let mut parts: Vec<&Arc<Pattern>> = Vec::new();
        for pattern in self.patterns_in(group).filter(|pattern| pattern.name == name) {
            if !parts.iter().any(|part| part.module == pattern.module) {
                parts.push(pattern);
            }
        }
        parts.into_iter().map(|part| part.id).collect()
    }

    /// The patterns that the pattern editor shows side by side: when the pattern in the editor
    /// is in a group that has one lane, the parts of its combined pattern, that of the group
    /// first and then those of its modules, the pattern in the editor among them. Beside a
    /// variation each other part has its variation of that number, or its original.
    pub fn side_by_side(&self) -> Vec<Id> {
        let Some(pattern) = self.pattern() else { return Vec::new() };
        let Some(group) = self.doc.lane_group(pattern.module) else { return Vec::new() };
        let mut parts = Vec::new();
        let has_cells = |id: &Id| self.doc.module(*id).is_none_or(|module| !self.is_modulator(module));
        for part in self.parts_in(group).filter(has_cells) {
            if part == pattern.module {
                parts.push(pattern.id);
                continue;
            }
            let named = |p: &&Arc<Pattern>| p.module == part && p.base.is_none() && p.name == pattern.name;
            let Some(original) = self.doc.patterns.iter().find(named) else { continue };
            let numbered = |v: &&Arc<Pattern>| pattern.base.is_some() && v.number == pattern.number;
            parts.push(self.doc.variations(original.id).find(numbered).map_or(original.id, |v| v.id));
        }
        if parts.len() < 2 { Vec::new() } else { parts }
    }

    /// Shows another part of the combined pattern in the editor, with the cursor at the time
    /// in the pattern that it was at.
    fn show_part(&mut self, id: Id, on_last_track: bool) {
        let (Some(from), Some(to)) = (self.pattern().cloned(), self.doc.pattern(id).cloned()) else { return };
        let row = self.view.cursor.row as u64 * to.rows_per_beat as u64 / from.rows_per_beat.max(1) as u64;
        let track = if on_last_track { to.tracks.len().saturating_sub(1) } else { 0 };
        let cursor = Cursor { row: (row as u32).min(to.rows.saturating_sub(1)), track, part: 0 };
        (self.view.pattern, self.view.cursor, self.view.anchor) = (Some(id), cursor, None);
    }

    /// Takes the cursor out of the part in the editor into the one beside it: its first track
    /// going right, its last going left. False if there is no part on that side.
    pub(crate) fn go_to_part(&mut self, direction: i64) -> bool {
        let parts = self.side_by_side();
        let Some(at) = parts.iter().position(|part| Some(*part) == self.view.pattern) else { return false };
        let Some(next) = usize::try_from(at as i64 + direction).ok().and_then(|next| parts.get(next)) else {
            return false;
        };
        self.show_part(*next, direction < 0);
        true
    }

    /// Where saved groups are kept.
    pub fn saved_groups(&self) -> PathBuf {
        self.config.join("groups")
    }

    /// Writes a group as a file that the browser lists, to be added to any project. Its samples
    /// go into a folder beside it, each under its hash.
    fn save_group(&mut self, id: Id) {
        self.keep_states();
        let Some(group) = self.doc.group(id) else { return };
        // The patterns of its modules stay with the project, and so do loops, long files and
        // voice banks.
        let on_the_disk = |id: Id| self.plays_files(id) || self.sings_with_a_bank(id);
        let bare = |m: &Arc<Module>| Module {
            pattern: None,
            samples: if on_the_disk(m.id) { vec![None; m.samples.len()] } else { m.samples.clone() },
            takes: Vec::new(),
            frozen: None,
            ..Module::clone(m)
        };
        let modules: Vec<Module> = self.doc.inside(id).map(bare).collect();
        let inside = |module: Id| modules.iter().any(|m| m.id == module);
        let between = self.doc.links.iter().filter(|link| inside(link.from) && inside(link.to));
        let within = |inner: &&Group| inner.id == id || self.doc.groups_from(inner.parent).contains(&id);
        let saved = SavedGroup {
            format: GROUP_FORMAT,
            links: between.map(|link| Link::clone(link)).collect(),
            groups: self.doc.groups.iter().filter(within).map(|g| Group { pattern: None, ..g.clone() }).collect(),
            modules,
        };
        // Each sound as it is now, and as it was loaded if it was edited since.
        let refs = saved.modules.iter().flat_map(Module::sounds);
        let hashes = refs.flat_map(|sample| [&sample.hash, &sample.original]);
        let sounds: BTreeMap<String, Arc<Sample>> =
            hashes.filter_map(|hash| Some((hash.clone(), self.samples.get(hash)?.clone()))).collect();
        let (folder, of) = (self.saved_groups(), group.name.clone());
        // A name can have what no file name has.
        let file: String = of.chars().map(|c| if "/\\:*?\"<>|".contains(c) { '-' } else { c }).collect();
        self.job(move || {
            // Under a name that no saved group has yet.
            let names = std::iter::once(file.clone()).chain((2..).map(|n| format!("{file} {n}")));
            let (name, path) = names
                .map(|name| (name.clone(), folder.join(format!("{name}.{GROUP}"))))
                .find(|(_, path)| !path.exists())
                .unwrap();
            let write = || {
                std::fs::create_dir_all(&folder)?;
                let beside = noot_storage::samples_folder(&path);
                if !sounds.is_empty() {
                    std::fs::create_dir_all(&beside)?;
                }
                for (hash, sound) in &sounds {
                    std::fs::write(beside.join(hash), noot_storage::encode(sound))?;
                }
                let text = serde_json::to_string_pretty(&saved).expect("a group can always be written as JSON");
                std::fs::write(&path, text)
            };
            Done::GroupSaved(match write() {
                Ok(()) => format!("Saved {of} for other projects: the browser lists it as the group {name}"),
                Err(e) => format!("{}: {e}", path.display()),
            })
        });
    }

    /// Reads the samples of a saved group, which its modules are waiting for.
    fn load_samples_of_group(&mut self, path: &Path, samples: Vec<SampleRef>) {
        let (session, voices) = (self.session, self.voices());
        let folder = noot_storage::samples_folder(path);
        self.job(move || {
            let (mut loaded, mut kept, mut problems) = (Vec::new(), Vec::new(), Vec::new());
            for SampleRef { hash, name, original, .. } in samples {
                let read = |hash: &String| {
                    let bytes = std::fs::read(folder.join(hash)).map_err(|e| e.to_string())?;
                    // The name of the file is the hash of what is in it. A file of a group
                    // can come from anyone: one that names another file is not read as a sound.
                    if noot_storage::hash(&bytes) != *hash {
                        return Err("the file is not the one that was saved with the group".into());
                    }
                    let sound = Arc::new(noot_storage::decode(&bytes)?);
                    if voices.contains(hash) {
                        noot_engine::find_notes(&sound);
                    }
                    Ok(((hash.clone(), sound), StoredSample { hash: hash.clone(), name: name.clone(), bytes }))
                };
                for hash in [&hash, &original].into_iter().filter(|hash| !hash.is_empty()) {
                    match read(hash) {
                        Ok((sound, stored)) => {
                            loaded.push(sound);
                            kept.push(stored);
                        }
                        Err::<_, String>(why) => problems.push(format!("{name}: {why}")),
                    }
                }
            }
            Done::Samples { session, loaded, kept, problems }
        });
    }

    /// Adds a saved group to the project, with its first module at this place on the floor.
    pub(crate) fn load_group(&mut self, item: &Item, at: [f32; 2]) {
        let saved = match read_group(&item.path) {
            Ok(saved) => saved,
            Err(why) => {
                self.status = format!("{} was not loaded: {why}", item.name);
                return;
            }
        };
        // Each of its modules, with its kind as this program has it.
        let mut modules = Vec::new();
        for module in &saved.modules {
            let Some(d) = self.descriptor(&module.kind) else {
                self.status = format!("{} needs the module {}, which is not here", item.name, module.kind);
                return;
            };
            modules.push((module, d));
        }
        let Some(first) = saved.modules.first() else { return };
        let moved = |pos: [f32; 2]| [pos[0] + at[0] - first.pos[0], pos[1] + at[1] - first.pos[1]];
        // How many of the saved groups a group is inside.
        let depth = |group: &Group| {
            let around = |id: Id| saved.groups.iter().find(|g| g.id == id);
            let (mut inside, mut parent) = (0, group.parent);
            while let Some(next) = parent.and_then(around).filter(|_| inside < saved.groups.len()) {
                (inside, parent) = (inside + 1, next.parent);
            }
            inside
        };
        // Each module under its name, or under its name and a number if the project has the name.
        let mut names: Vec<String> = self.doc.modules.iter().map(|m| m.name.clone()).collect();
        let mut outermost = 0;
        let added = self.edit(&format!("Add the group {}", item.name), |e| {
            let mut new: BTreeMap<Id, Id> = BTreeMap::new();
            for (module, d) in &modules {
                // A setting the file does not have is as the module starts it.
                let mut params: Vec<f32> = d.params.as_slice().iter().map(|p| p.default).collect();
                params.iter_mut().zip(&module.params).for_each(|(value, saved)| *value = *saved);
                // The output of every group has the same name.
                let is_out = module.kind == crate::GROUP_OUT;
                let numbered = (2..).map(|n| format!("{} {n}", module.name));
                let mut free = std::iter::once(module.name.clone()).chain(numbered);
                let name = free.find(|name| is_out || !names.contains(name)).unwrap();
                let id = e.add_module(&module.kind, &name, params, d.sample_slots as usize, moved(module.pos));
                names.push(name);
                // All of it is as it was saved, but for where it is and what it belongs to.
                e.change_module(id, |m| {
                    let mut samples = module.samples.clone();
                    samples.resize(m.samples.len(), None);
                    let (name, params) = (std::mem::take(&mut m.name), std::mem::take(&mut m.params));
                    let (pos, group, plays) = (m.pos, m.group, m.plays);
                    *m = Module { id, name, params, pos, group, plays, samples, ..Module::clone(module) };
                })?;
                new.insert(module.id, id);
            }
            let now = |new: &BTreeMap<Id, Id>, id: Id| new.get(&id).copied().ok_or("the file is damaged");
            for link in &saved.links {
                let (from, to) = (now(&new, link.from)?, now(&new, link.to)?);
                let id = e.add_link(link.kind, (from, link.from_port), (to, link.to_port))?;
                e.change_link(id, |l| *l = Link { id, from, to, ..link.clone() })?;
            }
            // The innermost groups first, so that each is there to go into the one around it.
            let mut groups: Vec<&Group> = saved.groups.iter().collect();
            groups.sort_by_key(|group| std::cmp::Reverse(depth(group)));
            for group in groups {
                let of_modules = saved.modules.iter().filter(|m| m.group == Some(group.id)).map(|m| m.id);
                let of_groups = saved.groups.iter().filter(|g| g.parent == Some(group.id)).map(|g| g.id);
                let inside = of_modules.chain(of_groups).map(|id| now(&new, id)).collect::<Result<Vec<Id>, _>>()?;
                let id = e.add_group(&group.name, &inside)?;
                let shown = |s: &ParamRef| Some(ParamRef { module: *new.get(&s.module)?, param: s.param });
                let shown: Vec<ParamRef> = group.shown.iter().filter_map(shown).collect();
                e.change_group(id, |g| {
                    let (name, parent, pos) = (std::mem::take(&mut g.name), g.parent, moved(group.pos));
                    *g = Group { id, name, parent, pos, shown, ..group.clone() };
                })?;
                new.insert(group.id, id);
                outermost = id;
            }
            // Whose part each module plays. What was outside the group is not here.
            for module in &saved.modules {
                let plays = match module.plays {
                    Plays::Part(part) => new.get(&part).map_or(Plays::Own, |part| Plays::Part(*part)),
                    other => other,
                };
                e.set_plays(now(&new, module.id)?, plays)?;
                // The same for the slot that a module records into.
                let into = module.records_into.and_then(|(into, slot)| Some((*new.get(&into)?, slot)));
                e.change_module(now(&new, module.id)?, |m| m.records_into = into)?;
            }
            // A group from before groups had outputs: what sent its sound nowhere inside the
            // group sent it outside, so it goes to the output of its group now.
            if saved.format < 11 {
                let loose = |e: &Edit, id: Id| !e.doc().links.iter().any(|l| l.kind == LinkKind::Audio && l.from == id);
                for (module, d) in &modules {
                    let id = now(&new, module.id)?;
                    let out = e.doc().closed_in(id).and_then(|group| e.doc().out_of(group));
                    let sounds = d.outputs.as_slice().first().is_some_and(|port| port.channels == 2);
                    if let Some(out) = out.filter(|_| sounds && loose(e, id)) {
                        e.add_link(LinkKind::Audio, (id, 0), (out, 0))?;
                    }
                }
                let outs: Vec<Id> = new.values().filter_map(|id| e.doc().out_of(*id)).collect();
                for inner in outs {
                    let out = e.doc().closed_in(inner).and_then(|group| e.doc().out_of(group));
                    if let Some(out) = out.filter(|_| loose(e, inner)) {
                        e.add_link(LinkKind::Audio, (inner, 0), (out, 0))?;
                    }
                }
            }
            Ok(())
        });
        if added {
            self.view.selected = Selected::Group(outermost);
            let modules = saved.modules.iter().filter(|module| module.kind != crate::GROUP_OUT).count();
            self.status = format!("Added the group {} with its {modules} modules", item.name);
            let samples: Vec<SampleRef> = saved.modules.iter().flat_map(Module::sounds).cloned().collect();
            if !samples.is_empty() {
                self.load_samples_of_group(&item.path, samples);
            }
        }
    }

    /// What a pattern can be moved or copied to, and whose part a module can play: every
    /// group, and each module that takes notes and plays patterns of its own.
    pub fn part_choices(&self) -> Vec<Id> {
        let groups = self.doc.groups.iter().map(|group| group.id);
        let modules = self.doc.modules.iter().map(|module| module.id);
        groups.chain(modules.filter(|id| self.takes_notes(*id) && !self.led(*id))).collect()
    }

    /// The sources in a group: its modules that make sound of their own.
    pub fn sources(&self, group: Id) -> Vec<Id> {
        let makes_sound = |module: &&Arc<noot_doc::Module>| {
            let takes_none = self.descriptor(&module.kind).is_some_and(|d| d.inputs.as_slice().is_empty());
            takes_none && !self.is_modulator(module)
        };
        self.doc.members(group).filter(makes_sound).map(|module| module.id).collect()
    }

    /// What gets a pattern when a combined pattern is made for a group: the group, if a module
    /// plays its part, and each source in it that plays its own.
    pub fn makers(&self, group: Id) -> Vec<Id> {
        let sources = self.sources(group);
        let plays = |part: &Id| match self.doc.group(*part) {
            Some(_) => self.doc.has_part(*part),
            None => sources.contains(part),
        };
        self.parts_in(group).filter(plays).collect()
    }

    /// Has the modules of a group that play notes play the part of the group, so that they
    /// are played as one. If one of them has patterns, they become those of the group.
    /// Where two or more have patterns that are played, nothing is done unless `anyway`, and it
    /// gives false. With `anyway` the patterns of the group are played, or else those of the
    /// first, and the modules keep the others.
    ///
    /// A module that a note link from another module of the group leads to plays no part: it
    /// is played the notes that the other passes on. But one that had the patterns plays on,
    /// and then the one before it plays none.
    fn play_as_one(e: &mut Edit, group: Id, takes_notes: &[Id], anyway: bool) -> Result<bool, String> {
        let doc = e.doc();
        // A module that plays the part of something outside the group goes on with that.
        let inside = |id: &Id| doc.part_of(*id).is_none_or(|part| doc.groups_of(part).contains(&group));
        let takers = doc.members(group).map(|m| m.id).filter(|id| takes_notes.contains(id));
        let takers: Vec<Id> = takers.filter(inside).collect();
        let has_patterns = |part: &Id| doc.first_pattern(*part).is_some();
        let of_group = Some(group).filter(has_patterns);
        let of_takers: Vec<Id> = takers.iter().filter_map(|id| doc.part_of(*id)).filter(has_patterns).collect();
        let from = of_group.or(of_takers.first().copied());
        if !anyway && of_takers.iter().any(|part| Some(*part) != from) {
            return Ok(false);
        }
        let played: Vec<Id> = from.into_iter().flat_map(|from| doc.players(from)).map(|module| module.id).collect();
        let notes: Vec<(Id, Id)> =
            doc.links.iter().filter(|link| link.kind == LinkKind::Note).map(|link| (link.from, link.to)).collect();
        let feeds = |from: &Id, to: &Id| notes.contains(&(*from, *to));
        if let Some(from) = from.filter(|from| *from != group) {
            e.move_part(from, group)?;
        }
        for id in &takers {
            let fed = takers.iter().any(|other| feeds(other, id)) || played.iter().any(|other| feeds(id, other));
            let plays = if played.contains(id) || !fed { Plays::Part(group) } else { Plays::Nothing };
            e.set_plays(*id, plays)?;
        }
        Ok(true)
    }

    /// The modules of a group with patterns of their own that can be put together into patterns
    /// of the group: two or more, or none.
    pub fn to_join(&self, group: Id) -> Vec<Id> {
        let of_group = self.doc.first_pattern(group).is_some();
        let own = |id: &Id| self.doc.part_of(*id) == Some(*id) && self.doc.first_pattern(*id).is_some();
        let members = self.doc.members(group).map(|module| module.id).filter(|id| self.takes_notes(*id));
        let modules: Vec<Id> = members.filter(own).filter(|_| !of_group).collect();
        if modules.len() > 1 { modules } else { Vec::new() }
    }

    /// Every module of the project that takes notes.
    fn all_that_take_notes(&self) -> Vec<Id> {
        self.doc.modules.iter().map(|module| module.id).filter(|id| self.takes_notes(*id)).collect()
    }

    /// A name for a pattern in the part of a module or of a group: this one, or with a number
    /// after it if another pattern of that part has it.
    fn free_pattern_name(&self, part: Id, name: &str) -> String {
        let taken = |name: &String| self.doc.patterns.iter().any(|p| p.module == part && p.name == *name);
        let numbered = (2..).map(|n| format!("{name} {n}"));
        std::iter::once(name.to_string()).chain(numbered).find(|name| !taken(name)).unwrap()
    }

    /// Makes a combined pattern under a new name, and shows its first part in the editor.
    fn add_group_pattern(&mut self, group: Id) {
        let makers = self.makers(group);
        if makers.is_empty() {
            self.status = format!("{} has no module that plays notes", self.group_name(group));
            return;
        }
        let taken = self.combined(group);
        let name = (1..).map(|n| format!("Pattern {n}")).find(|name| !taken.contains(name)).unwrap();
        let mut first = None;
        if self.edit(&format!("New pattern for {}", self.group_name(group)), |e| {
            for part in makers {
                let pattern = e.add_pattern(part, &name, 64, 4, 4)?;
                e.set_looped(part, Some(pattern))?;
                first = first.or(Some(pattern));
            }
            Ok(())
        }) {
            self.show_pattern(first);
        }
    }

    /// Puts a block of a combined pattern on the one lane of a group: a block for each part.
    fn add_group_block(&mut self, group: Id, start: Tick) {
        // What the pattern editor shows, if it is of this group, and else its first pattern.
        let shown = self.pattern().filter(|pattern| self.doc.groups_of(pattern.module).contains(&group));
        let name = shown.map(|pattern| pattern.name.clone()).or(self.combined(group).into_iter().next());
        let mut lead = 0;
        let added = match name {
            Some(name) => {
                let parts = self.parts(group, &name);
                let lengths = parts.iter().filter_map(|part| self.doc.pattern(*part)).map(|part| part.length());
                let length = lengths.max().unwrap_or(0);
                self.edit(&format!("Add a block of {name}"), |e| {
                    for part in parts {
                        let block = e.add_block(part, start, length)?;
                        lead = if lead == 0 { block } else { lead };
                    }
                    Ok(())
                })
            }
            None => {
                // A first pattern for the group, or for each source in it.
                let makers = self.makers(group);
                if makers.is_empty() {
                    self.status = format!("{} has no module that plays notes", self.group_name(group));
                    return;
                }
                self.edit(&format!("Add a block for {}", self.group_name(group)), |e| {
                    for part in makers {
                        let pattern = e.add_pattern(part, "Pattern 1", 64, 4, 4)?;
                        e.set_looped(part, Some(pattern))?;
                        let block = e.add_block(pattern, start, 16 * TICKS_PER_BEAT)?;
                        lead = if lead == 0 { block } else { lead };
                    }
                    Ok(())
                })
            }
        };
        if added {
            self.view.selected = Selected::Block(lead);
        }
    }

    /// Has a block on the one lane of a group play another combined pattern: the group and
    /// each module that has a part of it plays that part there, and the others play nothing.
    fn set_group_block_pattern(&mut self, id: Id, name: &str) {
        let Some((lane, block)) = self.doc.block(id) else { return };
        let Some(group) = self.doc.lane_group(lane.module) else { return };
        let (start, length) = (block.start, block.length);
        let (partners, parts) = (self.partners(id), self.parts(group, name));
        self.edit(&format!("Block plays {name}"), |e| {
            let mut to_add = parts.clone();
            for partner in partners {
                let module = e.doc().block(partner).map(|(lane, _)| lane.module);
                let of_module = |part: &&Id| e.doc().pattern(**part).map(|p| p.module) == module;
                match parts.iter().find(of_module).copied() {
                    Some(part) => {
                        e.change_block(partner, |b| (b.pattern, b.offset, b.order) = (part, 0, Default::default()))?;
                        to_add.retain(|other| *other != part);
                    }
                    None => e.remove_block(partner)?,
                }
            }
            to_add.into_iter().try_for_each(|part| e.add_block(part, start, length).map(drop))
        });
        let now = self.group_blocks(group).into_iter().find(|b| (b.start, b.length) == (start, length));
        if let Some(block) = now {
            self.view.selected = Selected::Block(block.id);
        }
    }

    /// Does the action if it is one for groups. Hands it back if it is not.
    pub(crate) fn group_action(&mut self, action: Action) -> Result<(), Action> {
        use Action::*;
        match action {
            SelectAlso(id) => {
                let one = if self.doc.group(id).is_some() { Selected::Group(id) } else { Selected::Module(id) };
                match self.view.selected {
                    // Picked a second time, it is let go of.
                    Selected::Module(first) | Selected::Group(first) if first != id => {
                        match self.view.also.iter().position(|also| *also == id) {
                            Some(at) => drop(self.view.also.remove(at)),
                            None => self.view.also.push(id),
                        }
                    }
                    Selected::Module(_) | Selected::Group(_) => {}
                    _ => self.view.selected = one,
                }
            }
            GroupSelected => {
                let picked = self.picked();
                if picked.is_empty() {
                    self.status = "Select what goes into the group first: Shift and a click picks one more".into();
                    return Ok(());
                }
                let taken = |name: &String| self.doc.groups.iter().any(|group| group.name == *name);
                let name = (1..).map(|n| format!("Group {n}")).find(|name| !taken(name)).unwrap();
                let (mut id, mut as_one, takes_notes) = (0, true, self.all_that_take_notes());
                // Where the sound of each module goes that goes outside the new group. In the
                // group all of it leaves by one output, so it all goes to the same places.
                let doc = &self.doc;
                let goes_in = |id: &Id| match doc.module(*id) {
                    Some(_) => vec![*id],
                    None => doc.inside(*id).map(|module| module.id).collect(),
                };
                let inside: Vec<Id> = picked.iter().flat_map(goes_in).collect();
                let leaves = |from: &Id| {
                    let sound = doc.links.iter().filter(|l| l.kind == LinkKind::Audio && l.from == *from);
                    let mut to: Vec<(Id, usize)> =
                        sound.filter(|l| !inside.contains(&l.to)).map(|l| (l.to, l.to_port)).collect();
                    to.sort();
                    to
                };
                let ways: Vec<Vec<(Id, usize)>> = inside.iter().map(leaves).filter(|to| !to.is_empty()).collect();
                let mixed = ways.windows(2).any(|two| two[0] != two[1]);
                if self.edit(&format!("Make {name}"), |e| {
                    id = e.add_group(&name, &picked)?;
                    as_one = Self::play_as_one(e, id, &takes_notes, false)?;
                    Ok(())
                }) {
                    (self.view.selected, self.view.also) = (Selected::Group(id), Vec::new());
                    let modules = self.doc.members(id).count();
                    if mixed {
                        self.status = format!(
                            "{name} holds {modules} modules. They went to different places: \
                             now all of them go to all of those, through the output of the group"
                        );
                        return Ok(());
                    }
                    self.status = match (as_one, self.doc.players(id).count()) {
                        (false, _) => format!(
                            "{name} holds {modules} modules. More than one has patterns, so each still plays its own. \
                             The panel of the group can put them together"
                        ),
                        (true, 0) => format!("{name} holds {modules} modules"),
                        (true, 1) => format!("{name} holds {modules} modules, and its patterns play one of them"),
                        (true, players) => {
                            format!("{name} holds {modules} modules, and its patterns play {players} of them as one")
                        }
                    };
                }
            }
            Ungroup => {
                let Selected::Group(id) = self.view.selected else {
                    self.status = "Select a group to take apart".into();
                    return Ok(());
                };
                let name = self.group_name(id);
                let players: Vec<Id> = self.doc.players(id).map(|module| module.id).collect();
                let had_patterns = self.doc.first_pattern(id).is_some();
                if self.edit(&format!("Take {name} apart"), |e| e.remove_group(id)) {
                    self.view.selected = Selected::Nothing;
                    let has_them = players.into_iter().find(|player| !self.led(*player)).filter(|_| had_patterns);
                    self.status = match has_them {
                        Some(module) => {
                            format!("{name} is no longer a group: its patterns are those of {}", self.name_of(module))
                        }
                        None => format!("{name} is no longer a group: its modules are as they were"),
                    };
                }
            }
            KeepOpen { id, keep } => {
                let name = self.group_name(id);
                let label = if keep { format!("Keep {name} open") } else { format!("Let {name} shut") };
                if self.edit(&label, |e| e.change_group(id, |group| group.kept_open = keep)) {
                    self.status = match keep {
                        true => format!("{name} stays open, whatever is selected"),
                        false => format!("{name} is one box again when something else is selected"),
                    };
                }
            }
            ToggleGroup => {
                if let Selected::Module(id) = self.view.selected {
                    self.run(OpenPattern(id));
                }
                if let Selected::Group(id) = self.view.selected
                    && let Some(kept) = self.doc.group(id).map(|group| group.kept_open)
                {
                    self.run(KeepOpen { id, keep: !kept });
                }
            }
            RenameGroup { id, name } => {
                let label = format!("Rename {} to {name}", self.group_name(id));
                self.edit(&label, |e| e.change_group(id, |group| group.name = name));
            }
            MoveGroup { id, by, done } => {
                // Everything inside moves with it, so that it opens where its box was put.
                let modules: Vec<Id> = self.doc.inside(id).map(|module| module.id).collect();
                let inside = |doc: &noot_doc::Document, group: &noot_doc::Group| {
                    group.id == id || doc.groups_from(group.parent).contains(&id)
                };
                let groups: Vec<Id> = self.doc.groups.iter().filter(|g| inside(&self.doc, g)).map(|g| g.id).collect();
                self.drag(format!("Move {}", self.group_name(id)), done, |e| {
                    for module in modules {
                        e.change_module(module, |m| m.pos = [m.pos[0] + by[0], m.pos[1] + by[1]])?;
                    }
                    groups
                        .into_iter()
                        .try_for_each(|group| e.change_group(group, |g| g.pos = [g.pos[0] + by[0], g.pos[1] + by[1]]))
                });
            }
            ShowOutside { group, param, show } => {
                self.edit("Change what a group shows", |e| {
                    e.change_group(group, |group| {
                        group.shown.retain(|shown| *shown != param);
                        if show {
                            group.shown.push(param);
                        }
                    })
                });
            }
            SplitGroup { id, split } => {
                let name = self.group_name(id);
                let label = if split { format!("Split {name} out") } else { format!("Give {name} one lane") };
                if self.edit(&label, |e| e.change_group(id, |group| group.split = split)) {
                    self.status = match split {
                        true => format!("{name}: each module inside has a lane of its own in the song"),
                        false => format!("{name} has one lane in the song"),
                    };
                }
            }
            SetPlays { module, plays } => {
                let name = self.module_name(module);
                // A module that is to play a part with no patterns brings its own to it.
                let brings = match plays {
                    Plays::Part(id) => self.doc.part_of(id).filter(|part| self.doc.first_pattern(*part).is_none()),
                    _ => None,
                };
                let brings = brings.filter(|_| !self.led(module) && self.doc.first_pattern(module).is_some());
                let label = match plays {
                    Plays::Own => format!("{name} plays its own patterns"),
                    Plays::Part(part) => format!("{name} plays the part of {}", self.name_of(part)),
                    Plays::Nothing => format!("{name} plays only what its note links bring"),
                };
                if self.edit(&label, |e| {
                    e.set_plays(module, plays)?;
                    brings.map_or(Ok(()), |part| e.move_part(module, part))
                }) {
                    self.status = match brings {
                        Some(part) => {
                            format!("{label}. {} had no patterns, and has those of {name}", self.name_of(part))
                        }
                        None => label,
                    };
                }
            }
            AllPlayGroup(group) => {
                let (name, takes_notes) = (self.group_name(group), self.all_that_take_notes());
                if self
                    .edit(&format!("Play {name} as one"), |e| Self::play_as_one(e, group, &takes_notes, true).map(drop))
                {
                    self.status = format!("The patterns of {name} play the modules in it as one");
                }
            }
            JoinParts(group) => {
                let name = self.group_name(group);
                let modules = self.to_join(group);
                let mut why = None;
                if self.edit(&format!("Put the parts in {name} together"), |e| {
                    e.join_parts(&modules, group).inspect_err(|reason| why = Some(reason.clone()))
                }) {
                    self.show_pattern(self.doc.looped(group));
                    self.status =
                        format!("The patterns in {name} are put together: each track is played by its module");
                } else if let Some(why) = why {
                    self.status = format!("The patterns in {name} cannot be put together: {why}");
                }
            }
            SetTrackPlayer { track, player } => {
                let Some(pattern) = self.pattern().map(|pattern| pattern.id) else { return Ok(()) };
                let who = player.map_or("every module of the part".into(), |id| self.module_name(id));
                let label = format!("Track {} is played by {who}", track + 1);
                if self.edit(&label, |e| {
                    e.change_pattern(pattern, |pattern| {
                        if let Some(track) = pattern.tracks.get_mut(track) {
                            Arc::make_mut(track).player = player;
                        }
                    })
                }) {
                    self.status = label;
                }
            }
            MovePattern { pattern, to } => {
                let Some(moved) = self.doc.pattern(pattern).cloned() else { return Ok(()) };
                let (name, whose) = (self.free_pattern_name(to, &moved.name), self.name_of(to));
                if self.edit(&format!("Move {} to {whose}", moved.name), |e| {
                    e.move_pattern(pattern, to)?;
                    if name == moved.name { Ok(()) } else { e.change_pattern(pattern, |p| p.name = name.clone()) }
                }) {
                    self.show_pattern(Some(pattern));
                    self.status = format!("{name} is a pattern of {whose} now, with its blocks in the song");
                }
            }
            CopyPatternTo { pattern, to } => {
                let Some(from) = self.doc.pattern(pattern).cloned() else { return Ok(()) };
                let (name, whose) = (self.free_pattern_name(to, &from.name), self.name_of(to));
                let mut copy = None;
                if self.edit(&format!("Copy {} to {whose}", self.pattern_name(&from)), |e| {
                    copy = Some(e.copy_pattern_to(pattern, to, &name)?);
                    Ok(())
                }) {
                    self.show_pattern(copy);
                    self.status = format!("{whose} has a copy: {name}");
                }
            }
            SaveGroup(id) => self.save_group(id),
            ShowPart(id) => self.show_part(id, false),
            AddGroupPattern(group) => self.add_group_pattern(group),
            AddGroupBlock { group, start } => self.add_group_block(group, start),
            SetGroupBlockPattern { id, name } => self.set_group_block_pattern(id, &name),
            PutInGroup { id: module, group } => {
                let name = self.name_of(module);
                let label = match group {
                    Some(group) => format!("Put {name} into {}", self.group_name(group)),
                    None => format!("Take {name} out of its group"),
                };
                // A module with no patterns that takes notes plays the part of the group it goes
                // into, where others do or there are no others.
                let takes_notes = self.all_that_take_notes();
                let joins = group.filter(|group| {
                    let mut others = self.doc.members(*group).filter(|m| m.id != module && takes_notes.contains(&m.id));
                    let silent = !self.led(module) && self.doc.first_pattern(module).is_none();
                    takes_notes.contains(&module)
                        && silent
                        && (self.doc.players(*group).next().is_some() || others.next().is_none())
                });
                if self.edit(&label, |e| {
                    e.move_to_group(module, group)?;
                    let Some(group) = joins else { return Ok(()) };
                    let fed = |link: &Arc<Link>| {
                        let inside = e.doc().groups_of(link.from).contains(&group);
                        link.kind == LinkKind::Note && link.to == module && inside
                    };
                    let fed = e.doc().links.iter().any(fed);
                    e.set_plays(module, if fed { Plays::Nothing } else { Plays::Part(group) })
                }) && let Some(group) = joins.filter(|group| self.doc.part_of(module) == Some(*group))
                {
                    self.status = format!("{name} plays the part of {}", self.group_name(group));
                }
            }
            other => return Err(other),
        }
        Ok(())
    }

    /// Deletes a group with every module inside it.
    pub(crate) fn delete_group(&mut self, id: Id) {
        let modules: Vec<Id> = self.doc.members(id).map(|module| module.id).collect();
        let label = format!("Delete {} and its {} modules", self.group_name(id), modules.len());
        self.edit(&label, |e| modules.into_iter().try_for_each(|module| e.remove_module(module)));
    }
}
