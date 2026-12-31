//! Plugins: where they are looked for, and what those of the project do by themselves. A
//! plugin has a window of its own, in which the user changes it behind the back of the
//! program. What is changed there becomes a part of the project here.

use crate::{Action, App, Settings, files::Done, module_files};
use noot_core::Sample;
use noot_doc::{Edit, Id, Module, SampleRef};
use noot_module_api::ModuleTable;
use noot_plugins::{Live, scan::PluginFile};
use noot_storage::StoredSample;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Looks for plugins in these folders. With true, every file is tried again, also those that
/// have not changed. It starts other programs, so it is the business of the program that has
/// this library in it.
pub type LookForPlugins = Arc<dyn Fn(&[PathBuf], bool) -> Vec<PluginFile> + Send + Sync>;

/// What a plugin does so soon after a change of the project comes of that change.
const JUST_AFTER: Duration = Duration::from_secs(1);
/// What a plugin keeps is fetched once it has been quiet for this long. It can be big.
const QUIET: Duration = Duration::from_millis(500);

/// Tells the host of the plugins for Windows what the settings say of Wine. On a system
/// that is not Linux there is nothing to tell.
pub(crate) fn settle_wine(_settings: &Settings) {
    #[cfg(target_os = "linux")]
    noot_plugins::wine::choose(_settings.wine.clone(), _settings.wine_prefix.clone());
}

/// The folders of the system, those of the Wine prefix where plugins for Windows are, and
/// those of the user.
fn folders(settings: &Settings) -> Vec<PathBuf> {
    let usual = noot_plugins::scan::usual_folders().into_iter();
    let of_wine = wine_prefix(settings).map_or(Vec::new(), |_prefix| {
        #[cfg(target_os = "linux")]
        return noot_plugins::wine::folders_in(&_prefix);
        #[cfg(not(target_os = "linux"))]
        Vec::new()
    });
    usual.chain(of_wine).chain(settings.plugin_folders.clone()).collect()
}

/// The prefix that Wine works in when it runs a plugin for Windows: the one of the settings,
/// or the one that Wine takes itself. None where plugins for Windows are not run with Wine:
/// on every system but Linux.
fn wine_prefix(_settings: &Settings) -> Option<PathBuf> {
    #[cfg(target_os = "linux")]
    return _settings.wine_prefix.clone().or_else(noot_plugins::wine::usual_prefix);
    #[cfg(not(target_os = "linux"))]
    None
}

/// The folders that are looked through for plugins, by the settings kept in this folder. A
/// program that asks for them is about to look for plugins without the rest of the
/// application, so it is told here what the settings say of Wine.
pub fn plugin_folders(config: &Path) -> Vec<PathBuf> {
    let settings = crate::files::load_settings(config);
    settle_wine(&settings);
    folders(&settings)
}

#[derive(Default)]
pub(crate) struct Plugins {
    look: Option<LookForPlugins>,
    looking: bool,
    /// Each file that was found, with the modules that stand for its plugins.
    files: Vec<(PluginFile, Vec<&'static ModuleTable>)>,
    /// The plugins that have something new to keep, and when they said so last.
    to_keep: HashMap<Id, Instant>,
    /// Those that do not run, once the user has been told.
    told_of: HashSet<Id>,
    /// How late each plugin had become when it was last started again for that.
    started_again_for: HashMap<Id, u32>,
}

/// When the project was changed last, and whether the newest step of the history is that change.
#[derive(Clone, Copy)]
pub(crate) struct Changed {
    pub at: Instant,
    pub is_a_step: bool,
}

impl Plugins {
    /// The project is another one.
    pub fn forget(&mut self) {
        self.to_keep.clear();
        self.told_of.clear();
        self.started_again_for.clear();
    }
}

impl App {
    /// Says which plugins were found when the program ran last, and how to look again. It
    /// looks again at once, on another thread.
    pub fn set_plugins(&mut self, known: Vec<PluginFile>, look: LookForPlugins) {
        self.plugins.look = Some(look);
        self.take_plugins(known);
        self.look_for_plugins(false);
    }

    /// The plugin files that were found, each with its plugins or why they are not used.
    pub fn plugin_files(&self) -> impl Iterator<Item = &PluginFile> {
        self.plugins.files.iter().map(|(file, _)| file)
    }

    /// True while plugins are being looked for.
    pub fn looking_for_plugins(&self) -> bool {
        self.plugins.looking
    }

    /// The folders that are looked through: those of the system, and those of the user.
    pub fn plugin_folders(&self) -> Vec<PathBuf> {
        folders(&self.settings)
    }

    /// The prefix that Wine works in when it runs a plugin for Windows. None where plugins
    /// for Windows are not run with Wine: on every system but Linux.
    pub fn wine_prefix(&self) -> Option<PathBuf> {
        wine_prefix(&self.settings)
    }

    fn look_for_plugins(&mut self, all: bool) {
        let Some(look) = self.plugins.look.clone().filter(|_| !self.plugins.looking) else { return };
        self.plugins.looking = true;
        let folders = self.plugin_folders();
        self.job(move || Done::Plugins(look(&folders, all)));
    }

    pub(crate) fn found_plugins(&mut self, files: Vec<PluginFile>) {
        self.plugins.looking = false;
        if !self.plugin_files().eq(&files) {
            let count = files.iter().flat_map(|file| &file.plugins).flatten().count();
            self.take_plugins(files);
            self.status = format!("Found {}", crate::counted(count, "plugin"));
        }
    }

    /// Takes these as the plugins there are. The modules of a file that has not changed stay
    /// the same modules, so what plays goes on.
    fn take_plugins(&mut self, files: Vec<PluginFile>) {
        let mut known = std::mem::take(&mut self.plugins.files);
        let with_modules = |file: PluginFile| match known.iter().position(|(known, _)| *known == file) {
            Some(at) => known.swap_remove(at),
            None => {
                let modules = file.modules().collect();
                (file, modules)
            }
        };
        self.plugins.files = files.into_iter().map(with_modules).collect();
        self.plugins_changed();
    }

    /// The modules of the plugins that may be used.
    pub(crate) fn plugin_modules(&self) -> impl Iterator<Item = &'static ModuleTable> {
        let blocked = &self.settings.blocked_plugins;
        self.plugins.files.iter().filter(|(file, _)| !blocked.contains(&file.path)).flat_map(|(_, m)| m).copied()
    }

    fn plugins_changed(&mut self) {
        self.kinds.retain(|kind| !noot_plugins::is_plugin(kind.descriptor.id.as_str()));
        let plugins: Vec<_> = self.plugin_modules().collect();
        self.kinds = module_files::each_once(self.kinds.iter().copied().chain(plugins));
        self.versions = crate::versions::families(&self.kinds);
        self.engine.set_modules(self.kinds.clone());
        self.cue.engine.set_modules(self.kinds.clone());
        self.look_for_items();
        self.sync();
    }

    pub(crate) fn plugin_action(&mut self, action: Action) {
        match action {
            Action::RescanPlugins => self.look_for_plugins(true),
            Action::AddPluginFolder(folder) => {
                if !folder.is_dir() {
                    self.status = format!("{} is not a folder", folder.display());
                } else if !self.plugin_folders().contains(&folder) {
                    self.settings.plugin_folders.push(folder);
                    self.save_settings();
                    self.look_for_plugins(false);
                }
            }
            Action::RemovePluginFolder(folder) => {
                self.settings.plugin_folders.retain(|known| *known != folder);
                self.save_settings();
                self.look_for_plugins(false);
            }
            Action::SetWine { program, prefix } => {
                if let Some(folder) = prefix.as_ref().filter(|folder| !folder.is_dir()) {
                    self.status = format!("{} is not a folder", folder.display());
                    return;
                }
                (self.settings.wine, self.settings.wine_prefix) = (program, prefix);
                self.save_settings();
                settle_wine(&self.settings);
                self.look_for_plugins(false);
            }
            Action::BlockPlugins { file, on } => {
                self.settings.blocked_plugins.retain(|known| *known != file);
                if on {
                    self.settings.blocked_plugins.push(file);
                }
                self.save_settings();
                self.plugins_changed();
            }
            Action::PluginWindow(module) => self.toggle_plugin_window(module),
            Action::DockPluginWindow(module) => {
                if let Some((plugin, inside)) = self.plugin(module).zip(self.plugin_window_docked(module)) {
                    plugin.dock_window(!inside);
                }
            }
            Action::StartPlugin(module) => {
                self.plugins.told_of.remove(&module);
                self.engine.renew(module);
                self.sync();
            }
            Action::PluginApart(module) => {
                let Some(kind) = self.doc.module(module).map(|module| module.kind.clone()) else { return };
                self.set_apart(&kind, !self.plugin_is_apart(&kind));
                let same = self.doc.modules.iter().filter(|module| module.kind == kind);
                for id in same.map(|module| module.id).collect::<Vec<_>>() {
                    self.keep_state(id);
                    self.plugins.told_of.remove(&id);
                    self.engine.renew(id);
                }
                self.sync();
            }
            _ => {}
        }
    }

    /// Whether the plugin of this kind of module runs in a process of its own.
    pub fn plugin_is_apart(&self, kind: &str) -> bool {
        self.settings.apart_plugins.iter().any(|known| known == kind)
    }

    /// It holds from the next start of a plugin.
    fn set_apart(&mut self, kind: &str, on: bool) {
        self.settings.apart_plugins.retain(|known| known != kind);
        if on {
            self.settings.apart_plugins.push(kind.into());
        }
        noot_plugins::bridge::run_apart(&self.settings.apart_plugins);
        self.save_settings();
    }

    pub fn plugins_blocked(&self, file: &Path) -> bool {
        self.settings.blocked_plugins.iter().any(|blocked| blocked == file)
    }

    /// The plugin that a module stands for, while it runs.
    fn plugin(&self, module: Id) -> Option<&Live> {
        let instance = self.engine.instance(module)?;
        unsafe { noot_plugins::live(instance.table, instance.ptr) }
    }

    /// Who made a plugin. None for a module that is none.
    pub fn maker(&self, kind: &str) -> Option<&str> {
        let table = self.kinds.iter().find(|table| table.descriptor.id.as_str() == kind)?;
        noot_plugins::origin(table).map(|(_, maker)| maker)
    }

    /// True for a plugin for Windows on Linux: Wine runs it, always in a process of its own.
    pub fn runs_under_wine(&self, kind: &str) -> bool {
        let table = self.kinds.iter().find(|table| table.descriptor.id.as_str() == kind);
        table.is_some_and(|table| noot_plugins::runs_under_wine(table))
    }

    /// Why a plugin does not run, if it does not.
    pub fn plugin_problem(&self, module: Id) -> Option<String> {
        self.plugin(module)?.failed()
    }

    /// Whether the window of a plugin is open. None for a module that has none.
    pub fn plugin_window(&self, module: Id) -> Option<bool> {
        self.plugin(module).filter(|plugin| plugin.has_window()).map(|plugin| plugin.window_is_open())
    }

    /// Whether the open window of a plugin is inside the window of the program. `None`: it is
    /// not open, or it cannot be inside, as on Linux.
    pub fn plugin_window_docked(&self, module: Id) -> Option<bool> {
        self.plugin(module).and_then(|plugin| plugin.window_is_docked())
    }

    fn toggle_plugin_window(&mut self, module: Id) {
        let name = self.module_name(module);
        let Some(plugin) = self.plugin(module) else { return };
        match plugin.window_is_open() {
            true => plugin.close_window(),
            false => {
                if let Err(why) = plugin.open_window(&name) {
                    self.status = format!("{name} has no window to show: {why}");
                }
            }
        }
    }

    /// A value of a setting as the user reads it. A plugin has words of its own.
    pub fn in_words(&self, module: Id, param: usize, value: f32) -> String {
        let by_plugin = self.plugin(module).and_then(|plugin| plugin.text(param, value));
        let ours = || self.setting(module, param).map(|about| crate::show_value(about, value));
        by_plugin.or_else(ours).unwrap_or_default()
    }

    /// Does what the plugins wait for, and takes what they have changed by themselves into the
    /// project.
    pub(crate) fn follow_plugins(&mut self) {
        noot_plugins::idle();
        let all = self.doc.modules.iter().filter(|module| noot_plugins::is_plugin(&module.kind));
        for id in all.map(|module| module.id).collect::<Vec<_>>() {
            let Some(plugin) = self.plugin(id) else { continue };
            let (moved, keeps, restart) = (plugin.moved(), plugin.has_more_to_keep(), plugin.wants_to_restart());
            let late = plugin.has_become_late().filter(|_| restart);
            let (failed, window, crashed) = (plugin.failed(), plugin.window_is_open(), plugin.has_crashed());
            if let Some(why) = failed.filter(|_| !self.plugins.told_of.contains(&id)) {
                self.plugins.told_of.insert(id);
                self.status = format!("{} does not run: {why}", self.module_name(id));
                // The next time it can only harm itself.
                let kind = self.doc.module(id).map(|module| module.kind.clone()).filter(|_| crashed);
                if let Some(kind) = kind.filter(|kind| !self.plugin_is_apart(kind)) {
                    self.set_apart(&kind, true);
                }
            }
            if !moved.is_empty() {
                self.plugin_changed(id, |module| {
                    for (param, value) in moved {
                        if let Some(setting) = module.params.get_mut(param) {
                            *setting = value;
                        }
                    }
                });
            }
            if keeps {
                self.plugins.to_keep.insert(id, Instant::now());
            }
            // A plugin that is started again because it has become late must come up that late.
            // Surge XT Effects does not: each new one is 32 frames late from the first block
            // that is not 32 frames long, and asks again. So it is started again once only for
            // the same number of frames.
            let again = late.is_some_and(|late| self.plugins.started_again_for.insert(id, late) == Some(late));
            if restart && !again {
                self.keep_state(id);
                self.engine.renew(id);
                self.sync();
                if window {
                    self.toggle_plugin_window(id);
                }
            }
        }
        let quiet = self.plugins.to_keep.iter().filter(|(_, at)| at.elapsed() >= QUIET);
        for id in quiet.map(|(id, _)| *id).collect::<Vec<_>>() {
            self.keep_state(id);
        }
    }

    /// Fetches what the plugins have to keep, before the project is written or rendered.
    pub(crate) fn keep_states(&mut self) {
        let has_more =
            |id: &Id| self.plugins.to_keep.contains_key(id) || self.plugin(*id).is_some_and(Live::keeps_without_saying);
        for id in self.doc.modules.iter().map(|module| module.id).filter(has_more).collect::<Vec<_>>() {
            self.keep_state(id);
        }
    }

    fn keep_state(&mut self, module: Id) {
        self.plugins.to_keep.remove(&module);
        let Some(state) = self.engine.instance(module).and_then(|instance| unsafe { instance.save() }) else { return };
        let name = self.module_name(module);
        let state = self.store_state(&name, state);
        let before = self.doc.module(module).and_then(|module| module.state.as_ref());
        if before.is_none_or(|before| before.hash != state.hash) {
            self.engine.is_kept_as(module, &state.hash);
            self.plugin_changed(module, |module| module.state = Some(state));
        }
    }

    /// Puts what a plugin keeps where the samples of the project are.
    pub(crate) fn store_state(&mut self, name: &str, state: Vec<u8>) -> SampleRef {
        let sample = Sample { channels: 0, rate: 0.0, bits: 8, data: Vec::new(), state };
        let bytes = noot_storage::encode(&sample);
        let (hash, name) = (noot_storage::hash(&bytes), format!("{name} state"));
        self.samples.insert(hash.clone(), Arc::new(sample));
        if !self.unsaved.iter().any(|sample| sample.hash == hash) {
            self.unsaved.push(Arc::new(StoredSample { hash: hash.clone(), name: name.clone(), bytes }));
        }
        SampleRef { hash, name, ..Default::default() }
    }

    /// A change that a plugin made by itself. If it comes of a step that the user has just
    /// made, it is a part of that step. If it comes of going back or forward in the history,
    /// it is no step at all, so that the way forward stays open.
    fn plugin_changed(&mut self, module: Id, change: impl FnOnce(&mut Module)) {
        let comes_of_the_last = self.changed.at.elapsed() < JUST_AFTER;
        if comes_of_the_last && !self.changed.is_a_step {
            let mut edit = Edit::new(&self.doc);
            let _ = edit.change_module(module, change);
            let status = std::mem::take(&mut self.status);
            return self.replace(edit.finish("").0, status);
        }
        let last = self.history.done.last().filter(|_| comes_of_the_last);
        let label = last.map_or_else(|| format!("Change {}", self.module_name(module)), |last| last.label.clone());
        self.commit(&label, comes_of_the_last, |e| e.change_module(module, change));
    }
}
