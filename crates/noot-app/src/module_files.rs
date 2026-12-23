//! The modules folder: files with modules that were not built with the program.

use crate::{Action, App, files::Done};
use noot_module_api::ModuleTable;
use std::path::{Path, PathBuf};
use std::sync::Arc;

type Modules = &'static [&'static ModuleTable];

/// A file of the modules folder: its modules, or why they are not used.
#[derive(Clone)]
pub struct ModuleFile {
    pub path: PathBuf,
    pub modules: Result<Modules, String>,
}

/// Looks through the modules folder. It loads programs, so it is the business of the program
/// that has this library in it.
pub type ReadModules = Arc<dyn Fn(&Path) -> Vec<ModuleFile> + Send + Sync>;

/// The modules of the files and then those built in. A module of a file takes the place of a
/// built-in one of the same kind.
pub fn kinds_with(files: &[ModuleFile], built_in: &[&'static ModuleTable]) -> Vec<&'static ModuleTable> {
    let of_files = files.iter().filter_map(|file| file.modules.as_ref().ok()).copied().flatten();
    each_once(of_files.chain(built_in).copied())
}

/// The first module of each kind.
pub(crate) fn each_once(modules: impl Iterator<Item = &'static ModuleTable>) -> Vec<&'static ModuleTable> {
    let mut kinds: Vec<&'static ModuleTable> = Vec::new();
    for module in modules {
        if !kinds.iter().any(|kind| kind.descriptor.id.as_str() == module.descriptor.id.as_str()) {
            kinds.push(module);
        }
    }
    kinds
}

/// The modules folder, in the folder for settings.
pub fn modules_folder(config: &Path) -> PathBuf {
    config.join("modules")
}

#[derive(Default)]
pub(crate) struct FromFiles {
    built_in: Vec<&'static ModuleTable>,
    files: Vec<ModuleFile>,
    read: Option<ReadModules>,
}

impl App {
    /// Says what was found in the modules folder when the program started, and how to look
    /// again. `built_in` are the modules that are there without it.
    pub fn set_module_files(&mut self, built_in: Vec<&'static ModuleTable>, files: Vec<ModuleFile>, read: ReadModules) {
        self.from_files = FromFiles { built_in, files, read: Some(read) };
    }

    pub fn module_files(&self) -> &[ModuleFile] {
        &self.from_files.files
    }

    pub fn modules_folder(&self) -> PathBuf {
        modules_folder(&self.config)
    }

    /// The kinds of the modules of the project that the program does not have. They stay in
    /// the project, and make no sound.
    pub fn missing_kinds(&self) -> Vec<String> {
        let missing = self.doc.modules.iter().map(|module| &module.kind).filter(|kind| self.table(kind).is_none());
        let mut missing: Vec<String> = missing.cloned().collect();
        missing.sort();
        missing.dedup();
        missing
    }

    pub(crate) fn module_files_action(&mut self, action: Action) {
        if let (Action::RescanModules, Some(read)) = (action, self.from_files.read.clone()) {
            let folder = self.modules_folder();
            self.job(move || Done::ModuleFiles(read(&folder)));
        }
    }

    /// What was found the second time. The sound starts again if there is something new.
    pub(crate) fn found_module_files(&mut self, files: Vec<ModuleFile>) {
        let kinds = kinds_with(&files, &self.from_files.built_in).into_iter().chain(self.plugin_modules());
        let kinds = each_once(kinds);
        let same = kinds.len() == self.kinds.len() && kinds.iter().zip(&self.kinds).all(|(a, b)| std::ptr::eq(*a, *b));
        self.from_files.files = files;
        if same {
            self.status = "There is nothing new in the modules folder".into();
            return;
        }
        self.kinds = kinds;
        self.versions = crate::versions::families(&self.kinds);
        self.start_sound_again();
        self.status = "The modules folder was read again".into();
        if let Some(error) = &self.audio_error {
            self.status = format!("No sound: {error}");
        }
    }
}
