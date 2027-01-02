//! The browser: one list of what can be put into a project (modules, presets, samples) and of
//! the projects themselves, with a search, favourites, tags, and a way to hear a sample first.

use crate::files::{Done, PROJECT};
use crate::{Action, App, LFO, ONCE_CALLED, Peaks, Selected};
use noot_core::Sample;
use noot_doc::Id;
use noot_storage::tracker::Loop;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The ending of a preset file.
pub const PRESET: &str = "nootpreset";
/// Goes up when the way a preset is written changes.
const PRESET_FORMAT: u32 = 1;
/// Where the shape switch of an LFO stands for its random shape.
const RANDOM_SHAPE: f32 = 5.0;
/// The module a sample dropped on the floor is given.
const SAMPLE_PLAYER: &str = "noot.sampler";
/// How far below a folder its files are still looked for, and how many files are listed.
const DEEPEST: usize = 8;
const MOST: usize = 20_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ItemKind {
    Module,
    Preset,
    /// A saved group of modules.
    Group,
    Sample,
    /// A SoundFont file: the instruments in it are played by an SF2 player.
    SoundFont,
    Project,
}

/// The choices of what the browser lists, each with the kind it keeps to.
pub const CATEGORIES: [(&str, Option<ItemKind>); 7] = [
    ("All", None),
    ("Modules", Some(ItemKind::Module)),
    ("Presets", Some(ItemKind::Preset)),
    ("Groups", Some(ItemKind::Group)),
    ("Samples", Some(ItemKind::Sample)),
    ("SF2", Some(ItemKind::SoundFont)),
    ("Projects", Some(ItemKind::Project)),
];

/// One thing the browser found.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub kind: ItemKind,
    pub name: String,
    /// The file it is. A module has none, and nor has a preset that comes with a module.
    pub path: PathBuf,
    /// The kind of module it is, or that a preset is for.
    pub module: String,
    /// What is said of it beside its name: the module a preset is for, the folder a file is in.
    pub note: String,
    /// For a module, the place in `MODULE_GROUPS` of the group it is listed in.
    pub group: usize,
    /// What a search looks through.
    search: String,
}

/// What the favourite mark and the tags of a kind of module are kept under.
pub fn module_key(kind: &str) -> String {
    format!("module:{kind}")
}

impl Item {
    fn new(kind: ItemKind, name: String, path: PathBuf, module: String, note: String) -> Self {
        let search = format!("{name} {note}").to_lowercase();
        Self { kind, name, path, module, note, group: 0, search }
    }

    /// What its favourite mark and its tags are kept under.
    pub fn key(&self) -> String {
        match self.kind {
            ItemKind::Module => module_key(&self.module),
            // A preset that comes with a module is not a file.
            ItemKind::Preset if self.path.as_os_str().is_empty() => format!("preset:{}:{}", self.module, self.name),
            _ => self.path.display().to_string(),
        }
    }
}

/// Where an item of the browser is put.
#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    /// The selected module if the item suits it, and else a new module at this place.
    Selected {
        or_at: [f32; 2],
    },
    /// A place on the floor of the module editor.
    Floor([f32; 2]),
    Module(Id),
    Slot {
        module: Id,
        slot: usize,
    },
}

/// A sample file that was read to be heard.
pub struct Heard {
    pub path: PathBuf,
    pub sound: Arc<Sample>,
    pub peaks: Arc<Peaks>,
    /// The loop that a sample of a tracker file has: from this frame up to, not including,
    /// that one. With `true`, it goes back and forth.
    pub round: Option<(usize, usize, bool)>,
}

/// What is done with a sample file once it has been read to be heard.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Hear {
    /// Nothing: it is only shown.
    No,
    /// It plays once, as it was recorded.
    Once,
    /// It plays as a note, so many semitones above its own pitch. While the key is `held`,
    /// it goes round its loop.
    Note { semitones: i32, held: bool },
}

/// What the preview voice of the engine was last given.
#[derive(Clone, Debug, PartialEq)]
pub enum Audition {
    /// A file, from the browser.
    File(PathBuf),
    /// The sample with this hash, from the sample editor.
    Editor(String),
    /// The chord progression that is being written, on the built-in sound.
    Progression,
}

#[derive(Default)]
pub struct Browser {
    pub shown: bool,
    pub query: String,
    /// Which of `CATEGORIES`.
    pub category: usize,
    /// Only the favourites are listed.
    pub favourites: bool,
    /// Only what has this tag is listed.
    pub tag: Option<String>,
    /// All that was found, in the order it is listed.
    pub items: Vec<Item>,
    /// The item the lower part of the panel is about.
    pub chosen: Option<Item>,
    /// The sample file that was read last.
    pub heard: Option<Heard>,
    /// The file that is being read to be heard, and what is done with it then.
    pub(crate) wanted: Option<(PathBuf, Hear)>,
    /// The preview voice goes round the loop of a sample for as long as a note key is down.
    pub(crate) held: bool,
}

/// The settings of a module, as a file.
#[derive(Serialize, Deserialize)]
struct Preset {
    format: u32,
    /// The kind of module it is for.
    module: String,
    /// The value of each setting, under the name of the setting.
    params: BTreeMap<String, f32>,
    /// The time settings that are held in beats, and how many beats each lasts.
    #[serde(default)]
    beats: BTreeMap<String, f32>,
    /// What a plugin keeps beside its settings, as two digits from 0 to f for each byte.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    state: String,
}

/// What a setting is called in a preset. The settings of a plugin can have one name between them.
fn name_in_preset(kind: &str, place: usize, name: &str) -> String {
    if noot_plugins::is_plugin(kind) { format!("{place} {name}") } else { name.into() }
}

fn from_digits(digits: &str) -> Option<Vec<u8>> {
    (0..digits.len()).step_by(2).map(|at| u8::from_str_radix(digits.get(at..at + 2)?, 16).ok()).collect()
}

fn read_preset(path: &Path) -> Result<Preset, String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let mut preset: Preset = serde_json::from_str(&text).map_err(|_| "it is not a preset".to_string())?;
    if preset.format > PRESET_FORMAT {
        return Err("it was made by a later version of noot".into());
    }
    // There was a Random modulator once. It is the random wave of the LFO now, and what it
    // called "every" is the cycle.
    if preset.module == "noot.random" {
        preset.module = LFO.into();
        preset.params.insert("wave".into(), RANDOM_SHAPE);
        for settings in [&mut preset.params, &mut preset.beats] {
            if let Some(every) = settings.remove("every") {
                settings.insert("cycle".into(), every);
            }
        }
    }
    // A preset for the reverb from before it had types says nothing of its type. It was a
    // hall of the usual size, with no low cut, no movement and no first reflections.
    if preset.module == "noot.reverb" && !preset.params.contains_key("type") {
        let as_it_was = [("type", 2.0), ("size", 0.5), ("low cut", 20.0), ("movement", 0.0), ("character", 0.0)];
        preset.params.extend(as_it_was.map(|(name, value)| (name.to_string(), value)));
    }
    // A setting that had another name when the preset was saved.
    for (_, old, now) in ONCE_CALLED.iter().filter(|(kind, ..)| *kind == preset.module) {
        for settings in [&mut preset.params, &mut preset.beats] {
            if let Some(value) = settings.remove(*old) {
                settings.insert((*now).into(), value);
            }
        }
    }
    Ok(preset)
}

/// A folder that holds the source code of noot. The projects and samples in it are for its tests.
fn is_source_of_noot(folder: &Path) -> bool {
    folder.join("crates/noot-app/Cargo.toml").is_file()
}

fn files_below(folder: &Path, depth: usize, found: &mut Vec<PathBuf>) {
    if is_source_of_noot(folder) {
        return;
    }
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if entry.file_name().to_string_lossy().starts_with('.') || found.len() >= MOST {
            continue;
        }
        if !path.is_dir() {
            found.push(path);
        } else if depth < DEEPEST {
            files_below(&path, depth + 1, found);
        }
    }
}

fn name_of(path: &Path) -> String {
    path.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

/// The presets that come with a kind of module, as the browser lists them: none is a file.
fn come_with(kind: &noot_module_api::ModuleTable) -> impl Iterator<Item = Item> {
    let (id, module) = (kind.descriptor.id.as_str(), kind.descriptor.name.as_str());
    let item = move |name: &str| Item::new(ItemKind::Preset, name.into(), PathBuf::new(), id.into(), module.into());
    kind.presets.as_slice().iter().map(move |preset| item(preset.name.as_str()))
}

/// The files of these folders that the browser lists. `kinds` are the id and the name of
/// each kind of module, and `presets` are those that come with the modules.
fn found(
    folders: Vec<PathBuf>,
    recent: Vec<PathBuf>,
    kinds: Vec<(String, String, usize)>,
    presets: Vec<Item>,
) -> Vec<Item> {
    let mut files = recent;
    folders.iter().for_each(|folder| files_below(folder, 0, &mut files));
    files.sort();
    files.dedup();
    let item = |path: PathBuf| {
        let folder = path.parent().map(name_of).unwrap_or_default();
        let ending = path.extension().unwrap_or_default().to_string_lossy().to_lowercase();
        if crate::files::is_sound_file(&path) {
            Some(Item::new(ItemKind::Sample, name_of(&path), path, String::new(), folder))
        } else if ending == crate::SOUND_FONT {
            Some(Item::new(ItemKind::SoundFont, name_of(&path), path, String::new(), folder))
        } else if ending == PROJECT {
            path.exists().then(|| Item::new(ItemKind::Project, name_of(&path), path, String::new(), folder))
        } else if ending == PRESET {
            let preset = read_preset(&path).ok()?;
            let of = kinds.iter().find(|(id, ..)| *id == preset.module).map(|(_, name, _)| name.clone())?;
            let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            Some(Item::new(ItemKind::Preset, name, path, preset.module, of))
        } else if ending == crate::GROUP {
            let saved = crate::groups::read_group(&path).ok()?;
            let modules = saved.modules.iter().filter(|module| module.kind != crate::GROUP_OUT).count();
            let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            Some(Item::new(ItemKind::Group, name, path, String::new(), format!("{modules} modules")))
        } else {
            None
        }
    };
    // A module is found by the name of its group as well as by its own.
    let modules = kinds.iter().map(|(id, name, group)| {
        let search = format!("{name} {}", crate::MODULE_GROUPS[*group].1).to_lowercase();
        let note = if noot_plugins::is_plugin(id) { "plugin" } else { "" };
        let item = Item::new(ItemKind::Module, name.clone(), PathBuf::new(), id.clone(), note.into());
        Item { group: *group, search, ..item }
    });
    let mut items: Vec<Item> = modules.chain(presets).chain(files.into_iter().filter_map(item)).collect();
    items.sort_by_key(|item| (item.kind, item.group, item.name.to_lowercase()));
    items
}

impl App {
    /// Where presets are kept.
    pub fn presets(&self) -> PathBuf {
        self.config.join("presets")
    }

    /// What the browser lists: the items of the chosen kind that the search, the tag and the
    /// favourites switch all let through.
    pub fn browser_items(&self) -> Vec<&Item> {
        let browser = &self.browser;
        let words: Vec<String> = browser.query.to_lowercase().split_whitespace().map(String::from).collect();
        let kind = CATEGORIES[browser.category].1;
        let listed = |item: &&Item| {
            let key = item.key();
            let tags = self.settings.tags.get(&key).map_or(&[][..], Vec::as_slice);
            kind.is_none_or(|kind| kind == item.kind)
                && (!browser.favourites || self.settings.favourites.contains(&key))
                && browser.tag.as_ref().is_none_or(|tag| tags.contains(tag))
                && words.iter().all(|word| item.search.contains(word) || tags.iter().any(|tag| tag.contains(word)))
        };
        browser.items.iter().filter(listed).collect()
    }

    /// Every tag that something has, in order.
    pub fn tags_in_use(&self) -> Vec<String> {
        let mut tags: Vec<String> = self.settings.tags.values().flatten().cloned().collect();
        tags.sort();
        tags.dedup();
        tags
    }

    pub fn tags_of(&self, item: &Item) -> &[String] {
        self.settings.tags.get(&item.key()).map_or(&[], Vec::as_slice)
    }

    pub fn is_favourite(&self, item: &Item) -> bool {
        self.settings.favourites.contains(&item.key())
    }

    /// What is being heard through the preview voice, and the frame it has got to.
    pub fn auditioning(&self) -> Option<(&Audition, usize)> {
        let (audition, at) = self.audition.as_ref().zip(self.engine.previewing())?;
        // The lanes of the sample editor are heard as a sound of their own, which starts
        // where the playing did.
        let from = if matches!(audition, Audition::Editor(_)) { self.audition_from } else { 0 };
        Some((audition, at + from))
    }

    pub(crate) fn browser_action(&mut self, action: Action) {
        use Action::*;
        match action {
            ShowBrowser(shown) => {
                self.browser.shown = shown;
                if shown {
                    self.look_for_items();
                } else if matches!(self.audition, Some(Audition::File(_))) {
                    self.stop_audition();
                }
            }
            SearchBrowser(query) => self.browser.query = query,
            SetBrowserCategory(category) => self.browser.category = category.min(CATEGORIES.len() - 1),
            SetBrowserFavourites(only) => self.browser.favourites = only,
            SetBrowserTag(tag) => self.browser.tag = tag,
            ChooseItem(item) => {
                // A sample plays, or stops if it is the one playing.
                if item.kind == ItemKind::Sample && self.audition == Some(Audition::File(item.path.clone())) {
                    self.stop_audition();
                } else if item.kind == ItemKind::Sample {
                    self.hear(item.path.clone(), Hear::Once);
                }
                self.browser.chosen = Some(*item);
            }
            UseItem { item, on } => self.use_item(*item, on),
            SetFavourite { key, on } => {
                if on {
                    self.settings.favourites.insert(key);
                } else {
                    self.settings.favourites.remove(&key);
                }
                self.save_settings();
            }
            SetTags { key, tags } => {
                let mut tags: Vec<String> =
                    tags.split(',').map(|tag| tag.trim().to_lowercase()).filter(|tag| !tag.is_empty()).collect();
                tags.sort();
                tags.dedup();
                if tags.is_empty() {
                    self.settings.tags.remove(&key);
                } else {
                    self.settings.tags.insert(key, tags);
                }
                // A tag that nothing has any more cannot be what the list keeps to.
                let in_use = self.tags_in_use();
                self.browser.tag.take_if(|tag| !in_use.contains(tag));
                self.save_settings();
            }
            SetPreviewInTime(on) => {
                self.settings.preview_in_time = on;
                self.save_settings();
            }
            StopPreview => self.stop_audition(),
            PlaySample => self.play_sample(),
            SavePreset { module, path } => {
                self.dialog = None;
                self.save_preset(module, path);
            }
            _ => {}
        }
    }

    /// Looks through the folders for samples, projects and presets, on another thread.
    pub(crate) fn look_for_items(&mut self) {
        let settings = &self.settings;
        let folders: Vec<PathBuf> =
            [settings.samples.clone(), settings.projects.clone(), Some(self.presets()), Some(self.saved_groups())]
                .into_iter()
                .flatten()
                .collect();
        let recent = settings.recent.clone();
        let name = |kind: &&'static noot_module_api::ModuleTable| {
            (kind.descriptor.id.as_str().to_string(), kind.descriptor.name.as_str().to_string(), crate::group_of(kind))
        };
        let kinds = self.kinds_to_add().map(name).collect();
        let presets = self.kinds_to_add().flat_map(|kind| come_with(kind)).collect();
        self.job(move || Done::Found(found(folders, recent, kinds, presets)));
    }

    /// The presets for a kind of module: those that come with it, and then those that were
    /// saved, which are known once the browser has looked for them.
    pub fn presets_for(&self, kind: &str) -> Vec<Item> {
        let saved =
            |item: &&Item| item.kind == ItemKind::Preset && item.module == kind && !item.path.as_os_str().is_empty();
        let come_with = self.table(kind).into_iter().flat_map(come_with);
        come_with.chain(self.browser.items.iter().filter(saved).cloned()).collect()
    }

    /// Reads a sample file to be heard, and plays it through the preview voice.
    pub(crate) fn hear(&mut self, path: PathBuf, play: Hear) {
        if self.browser.heard.as_ref().is_some_and(|heard| heard.path == path) {
            return self.start_preview(play);
        }
        // A file that is being read already is not read a second time.
        let reading = self.browser.wanted.as_ref().is_some_and(|(wanted, _)| *wanted == path);
        self.browser.wanted = Some((path.clone(), play));
        if !reading {
            self.job(move || Done::Heard { sound: crate::files::read_sound(&path), path });
        }
    }

    pub(crate) fn read_to_be_heard(&mut self, path: PathBuf, sound: Result<(Sample, Option<Loop>), String>) {
        let Some((_, play)) = self.browser.wanted.take_if(|(wanted, _)| *wanted == path) else { return };
        match sound {
            Ok((sound, round)) => {
                let peaks = Arc::new(Peaks::of(&sound));
                let round = round.map(|round| (round.start as usize, round.end as usize, round.back_and_forth));
                self.browser.heard = Some(Heard { path, sound: Arc::new(sound), peaks, round });
                self.start_preview(play);
            }
            Err(why) => {
                self.status = format!("{} cannot be played: {why}", name_of(&path));
                // The sample loader is in front of the status line, and says it itself.
                if let Some(picker) = self.picker.as_mut().filter(|picker| picker.chosen.as_ref() == Some(&path)) {
                    picker.problem = self.status.clone();
                }
            }
        }
    }

    fn start_preview(&mut self, play: Hear) {
        let Some(heard) = &self.browser.heard else { return };
        let sound = heard.sound.clone();
        self.browser.held = false;
        match play {
            Hear::No => return,
            Hear::Once => self.engine.preview(sound, 0..heard.sound.frames(), self.settings.preview_in_time),
            Hear::Note { semitones, held } => {
                let round = heard.round.filter(|_| held);
                self.browser.held = round.is_some();
                self.engine.preview_note(sound, 2f64.powf(semitones as f64 / 12.0), round);
            }
        }
        self.audition = Some(Audition::File(heard.path.clone()));
    }

    pub(crate) fn stop_audition(&mut self) {
        self.engine.stop_preview();
        (self.audition, self.browser.wanted, self.browser.held) = (None, None, false);
    }

    /// Plays the selection of the sample editor, or from the place for a paste to the end.
    /// While the editor plays, it stops.
    fn play_sample(&mut self) {
        if matches!(self.auditioning(), Some((Audition::Editor(_), _))) {
            return self.stop_audition();
        }
        let Some(frames) = self.sample_in_editor().map(|(_, sound)| sound.frames()) else { return };
        let (a, b) = self.view.sample.as_ref().expect("there is a sample in it").selection;
        self.play_lanes(if a < b { a..b } else { a..frames });
    }

    fn selected_module(&self) -> Option<&noot_doc::Module> {
        match self.view.selected {
            Selected::Module(id) => self.doc.module(id).map(|m| &**m),
            _ => None,
        }
    }

    fn use_item(&mut self, item: Item, on: Target) {
        let selected = self.selected_module().map(|m| (m.id, m.kind == item.module, !m.samples.is_empty()));
        match (item.kind, on) {
            (ItemKind::Project, _) => self.run(Action::Open(item.path)),
            (ItemKind::Module, Target::Floor(at) | Target::Selected { or_at: at }) => {
                self.add_module(&item.module, at, None)
            }
            (ItemKind::Module, _) => self.status = format!("Drop {} on the floor to add it", item.name),
            (ItemKind::Group, Target::Floor(at) | Target::Selected { or_at: at }) => self.load_group(&item, at),
            (ItemKind::Group, _) => self.status = format!("Drop {} on the floor to add it", item.name),

            (ItemKind::Sample, Target::Slot { module, slot }) => self.load_sample(module, slot, item.path),
            (ItemKind::Sample, Target::Module(module)) => self.sample_into(module, item),
            (ItemKind::Sample, Target::Selected { or_at }) => match selected {
                Some((module, _, true)) if !self.plays_sound_fonts(module) => self.sample_into(module, item),
                _ => self.use_item(item, Target::Floor(or_at)),
            },
            (ItemKind::Sample, Target::Floor(at)) => {
                if let Some(module) = self.added(SAMPLE_PLAYER, at) {
                    self.load_sample(module, 0, item.path);
                }
            }

            // A SoundFont file goes into an SF2 player: the one it is dropped on, the one that
            // is selected, or a new one.
            (ItemKind::SoundFont, Target::Module(module) | Target::Slot { module, .. }) => {
                self.load_sample(module, 0, item.path)
            }
            (ItemKind::SoundFont, Target::Selected { or_at }) => match selected {
                Some((module, ..)) if self.plays_sound_fonts(module) => self.load_sample(module, 0, item.path),
                _ => self.use_item(item, Target::Floor(or_at)),
            },
            (ItemKind::SoundFont, Target::Floor(at)) => {
                if let Some(module) = self.added(crate::SF2_PLAYER, at) {
                    self.load_sample(module, 0, item.path);
                }
            }

            (ItemKind::Preset, Target::Module(module) | Target::Slot { module, .. }) => self.load_preset(&item, module),
            (ItemKind::Preset, Target::Selected { or_at }) => match selected {
                Some((module, true, _)) => self.load_preset(&item, module),
                _ => self.use_item(item, Target::Floor(or_at)),
            },
            (ItemKind::Preset, Target::Floor(at)) => {
                if let Some(module) = self.added(&item.module, at) {
                    self.load_preset(&item, module);
                }
            }
        }
    }

    /// Adds a module of this kind to the floor, and says which it is.
    fn added(&mut self, kind: &str, at: [f32; 2]) -> Option<Id> {
        let before = self.doc.modules.len();
        self.add_module(kind, at, None);
        self.selected_module().filter(|_| self.doc.modules.len() > before).map(|m| m.id)
    }

    /// Loads a sample file into the first empty slot of a module.
    fn sample_into(&mut self, module: Id, item: Item) {
        let Some(m) = self.doc.module(module) else { return };
        match m.samples.iter().position(Option::is_none) {
            // Which says that it plays SoundFont files.
            _ if m.kind == crate::SF2_PLAYER => self.load_sample(module, 0, item.path),
            Some(slot) => self.load_sample(module, slot, item.path),
            None if m.samples.is_empty() => self.status = format!("{} does not play samples", m.name),
            None => {
                self.status = format!("Every slot of {} is full: drop {} on the slot to replace", m.name, item.name)
            }
        }
    }

    /// The settings of a new module of a kind, set as the preset of this name that comes
    /// with it. With no such preset, they are as they are in any new module.
    pub(crate) fn preset_that_comes_with(&self, kind: &str, name: &str) -> Vec<f32> {
        let Some(table) = self.table(kind) else { return Vec::new() };
        let mut params: Vec<f32> = table.descriptor.params.as_slice().iter().map(|p| p.default).collect();
        let preset = table.presets.as_slice().iter().find(|preset| preset.name.as_str() == name);
        for set in preset.into_iter().flat_map(|preset| preset.sets.as_slice()) {
            params[set.param as usize] = set.value;
        }
        params
    }

    fn load_preset(&mut self, item: &Item, module: Id) {
        let Some(m) = self.doc.module(module) else { return };
        let Some(d) = self.descriptor(&m.kind) else { return };
        let for_another = format!("{} is a preset for {}, and {} is {}", item.name, item.note, m.name, d.name.as_str());
        // A preset that comes with the module is not a file: it sets every setting.
        let (params, beats, state) = if item.path.as_os_str().is_empty() {
            if item.module != m.kind {
                self.status = for_another;
                return;
            }
            (self.preset_that_comes_with(&m.kind, &item.name), BTreeMap::new(), None)
        } else {
            let preset = match read_preset(&item.path) {
                Ok(preset) if preset.module == m.kind => preset,
                Ok(_) => {
                    self.status = for_another;
                    return;
                }
                Err(why) => {
                    self.status = format!("{} was not loaded: {why}", item.name);
                    return;
                }
            };
            // A setting the preset does not have stays as it is.
            let settings = d.params.as_slice();
            let (mut params, mut beats) = (m.params.clone(), BTreeMap::new());
            params.extend(settings[params.len().min(settings.len())..].iter().map(|p| p.default));
            for (place, param) in settings.iter().enumerate() {
                let name = name_in_preset(&m.kind, place, param.name.as_str());
                if let Some(value) = preset.params.get(&name) {
                    params[place] = value.clamp(param.min, param.max);
                }
                if let Some(held) = preset.beats.get(&name) {
                    beats.insert(place, *held);
                }
            }
            (params, beats, from_digits(&preset.state).filter(|state| !state.is_empty()))
        };
        let (label, name) = (format!("Load preset {} into {}", item.name, m.name), m.name.clone());
        let state = state.map(|state| self.store_state(&name, state));
        self.edit(&label, |e| {
            e.change_module(module, |m| {
                (m.params, m.beats) = (params, beats);
                m.state = state.or(m.state.take());
            })
        });
    }

    fn save_preset(&mut self, module: Id, path: PathBuf) {
        self.keep_states();
        let Some(m) = self.doc.module(module) else { return };
        let Some(d) = self.descriptor(&m.kind) else { return };
        let name = |place: usize| name_in_preset(&m.kind, place, d.params.as_slice()[place].name.as_str());
        let state = m.state.as_ref().and_then(|state| self.samples.get(&state.hash));
        let preset = Preset {
            format: PRESET_FORMAT,
            module: m.kind.clone(),
            params: m.params.iter().enumerate().map(|(place, value)| (name(place), *value)).collect(),
            beats: m.beats.iter().map(|(place, beats)| (name(*place), *beats)).collect(),
            state: state.iter().flat_map(|state| &state.state).map(|byte| format!("{byte:02x}")).collect(),
        };
        let text = serde_json::to_string_pretty(&preset).expect("a preset can always be written as JSON");
        self.status = match std::fs::write(&path, text) {
            Ok(()) => format!("Saved the settings of {} as the preset {}", m.name, name_of(&path.with_extension(""))),
            Err(e) => format!("{}: {e}", path.display()),
        };
        self.look_for_items();
    }
}
