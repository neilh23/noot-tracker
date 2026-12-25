//! Finding the plugins that are on this computer. Each file is tried by another run of the
//! program, so that one that crashes brings down that run and not this one. What was found in
//! a file is kept, and the file is tried again only once it has changed.

#[cfg(any(target_os = "linux", windows))]
use crate::vst3::{self, inside};
use crate::{About, Format, module};
#[cfg(target_os = "linux")]
use crate::{clap, ladspa, lv2};
use noot_module_api::ModuleTable;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

/// What the line starts with on which the other run of the program says what it found. A
/// plugin may write lines of its own.
const FOUND: &str = "noot-plugins: ";

/// Which way of reading a plugin file this build has. What a build with another way found is
/// not used: its files are tried again. 2: the default of a setting is where the setting is
/// in a new plugin, and no longer what the plugin gives as its default.
const READING: u32 = 2;

/// What is kept of the files between runs.
#[derive(Serialize, Deserialize)]
struct Kept {
    reading: u32,
    files: Vec<PluginFile>,
}

/// A plugin file: its plugins, or why they are not used.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PluginFile {
    pub path: PathBuf,
    /// How long the file was, and when it was changed last, when it was tried.
    pub size: u64,
    pub changed: u64,
    pub plugins: Result<Vec<About>, String>,
}

impl PluginFile {
    pub fn modules(&self) -> impl Iterator<Item = &'static ModuleTable> {
        self.plugins.iter().flatten().map(|about| module(&self.path, about.clone()))
    }

    fn untried(path: PathBuf) -> Option<Self> {
        // An LV2 plugin is a folder of files. One for VST3 has its library deeper inside.
        let files_of =
            |folder: &Path| std::fs::read_dir(folder).into_iter().flatten().flatten().map(|file| file.path());
        let inside = files_of(&path).chain(files_of(&inside(&path)));
        let (mut size, mut changed) = (0, 0);
        for file in inside.chain([path.clone()]) {
            // A file inside it that cannot be read, such as a link that leads nowhere, is left
            // out. The plugin is still there.
            let about = match file.metadata() {
                Ok(about) => about,
                Err(_) if file != path => continue,
                Err(_) => return None,
            };
            let since = about.modified().ok()?.duration_since(UNIX_EPOCH).unwrap_or_default();
            (size, changed) = (size + about.len(), changed.max(since.as_secs()));
        }
        Some(Self { path, size, changed, plugins: Err(String::new()) })
    }
}

/// Where VST3 plugins are on Windows: for this user, and for all users.
#[cfg(windows)]
pub fn usual_folders() -> Vec<PathBuf> {
    let listed = std::env::var_os("VST3_PATH").map(|paths| std::env::split_paths(&paths).collect::<Vec<_>>());
    let of = |folder: &str, rest: &str| std::env::var_os(folder).map(|folder| PathBuf::from(folder).join(rest));
    let (user, all) = (of("LOCALAPPDATA", "Programs\\Common\\VST3"), of("CommonProgramFiles", "VST3"));
    listed.into_iter().flatten().chain(user).chain(all).collect()
}

/// Where plugins are on a system like this one: in the home folder, and for all users.
#[cfg(not(windows))]
pub fn usual_folders() -> Vec<PathBuf> {
    let of = |list: &str, name: &str| {
        let listed = std::env::var_os(list).map(|paths| std::env::split_paths(&paths).collect::<Vec<_>>());
        let home = std::env::var_os("HOME").map(|home| PathBuf::from(home).join(format!(".{name}")));
        let system = ["/usr/lib", "/usr/local/lib", "/usr/lib/x86_64-linux-gnu"];
        let system = system.map(|folder| Path::new(folder).join(name));
        listed.into_iter().flatten().chain(home).chain(system).collect::<Vec<_>>()
    };
    [of("CLAP_PATH", "clap"), of("LV2_PATH", "lv2"), of("VST3_PATH", "vst3"), of("LADSPA_PATH", "ladspa")].concat()
}

/// True for a library that says it has LADSPA plugins. Such a file has no name of its own
/// kind: it is known by what a host asks it for.
fn has_ladspa(path: &Path) -> bool {
    let asked: &[u8] = b"ladspa_descriptor";
    std::fs::read(path).is_ok_and(|file| file.windows(asked.len()).any(|part| part == asked))
}

fn format_of(path: &Path) -> Option<Format> {
    match path.extension()?.to_str()? {
        "clap" if path.is_file() => Some(Format::Clap),
        "lv2" if path.join("manifest.ttl").is_file() => Some(Format::Lv2),
        // On Windows a VST3 plugin can also be one file.
        "vst3" if inside(path).is_dir() || cfg!(windows) && path.is_file() => Some(Format::Vst3),
        "so" if path.is_file() && has_ladspa(path) => Some(Format::Ladspa),
        _ => None,
    }
}

/// Where the library of a VST3 plugin is inside its folder.
#[cfg(not(any(target_os = "linux", windows)))]
fn inside(path: &Path) -> PathBuf {
    path.join("Contents")
}

/// How deep into a folder it looks: makers have folders of their own.
const DEEPEST: usize = 4;

fn files_in(folder: &Path, depth: usize, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        // A VST3 folder that is no plugin file has no library for this computer. Its library
        // for another computer is not looked for.
        let for_another_computer = path.extension().is_some_and(|ending| ending == "vst3");
        if format_of(&path).is_some() {
            found.push(path);
        } else if depth < DEEPEST && path.is_dir() && !for_another_computer {
            files_in(&path, depth + 1, found);
        }
    }
}

/// The plugin files of the folders, each once.
fn files(folders: &[PathBuf]) -> Vec<PathBuf> {
    let mut found = Vec::new();
    folders.iter().for_each(|folder| files_in(folder, 0, &mut found));
    found.sort();
    found.dedup();
    found
}

/// What was found when the files were tried last.
pub fn known(cache: &Path) -> Vec<PluginFile> {
    let text = std::fs::read_to_string(cache).unwrap_or_default();
    let kept = serde_json::from_str::<Kept>(&text).ok().filter(|kept| kept.reading == READING);
    kept.map_or(Vec::new(), |kept| kept.files)
}

/// Looks through the folders, and keeps what it finds in the file `cache`. A file that has not
/// changed is not tried again, unless `all` are. `try_out` has another run of the program do
/// `describe`, and gives what that run wrote or why it failed.
pub fn look(
    folders: &[PathBuf],
    cache: &Path,
    all: bool,
    try_out: &(dyn Fn(&Path) -> Result<String, String> + Sync),
) -> Vec<PluginFile> {
    let known = known(cache);
    let mut found: Vec<PluginFile> = files(folders).into_iter().filter_map(PluginFile::untried).collect();
    let same = |file: &PluginFile| {
        known.iter().find(|k| (&k.path, k.size, k.changed) == (&file.path, file.size, file.changed)).filter(|_| !all)
    };
    let mut new: Vec<&mut PluginFile> = Vec::new();
    for file in &mut found {
        match same(file) {
            Some(tried) => file.plugins = tried.plugins.clone(),
            None => new.push(file),
        }
    }
    // Each trial starts a program: as many at once as there are cores.
    let at_once = std::thread::available_parallelism().map_or(1, usize::from);
    for some in new.chunks_mut(at_once) {
        std::thread::scope(|scope| {
            for file in some {
                scope.spawn(|| file.plugins = try_out(&file.path).and_then(|said| read(&said)));
            }
        });
    }
    if found != known {
        let kept = Kept { reading: READING, files: found };
        let _ = std::fs::write(cache, serde_json::to_string(&kept).expect("it can always be written as JSON"));
        return kept.files;
    }
    found
}

/// What the other run of the program does: it loads the file, and writes down what each of its
/// plugins is like.
#[cfg(not(any(target_os = "linux", windows)))]
pub fn describe(_: &Path) -> Result<String, String> {
    Err(crate::LINUX_ONLY.into())
}

/// What the other run of the program does: it loads the file, and writes down what each of its
/// plugins is like.
#[cfg(any(target_os = "linux", windows))]
pub fn describe(path: &Path) -> Result<String, String> {
    let plugins = match format_of(path) {
        #[cfg(target_os = "linux")]
        Some(Format::Clap) => clap::describe(path)?,
        #[cfg(target_os = "linux")]
        Some(Format::Lv2) => lv2::describe(path)?,
        Some(Format::Vst3) => vst3::describe(path)?,
        #[cfg(target_os = "linux")]
        Some(Format::Ladspa) => ladspa::describe(path)?,
        #[cfg(not(target_os = "linux"))]
        Some(_) => return Err(crate::LINUX_ONLY.into()),
        None => return Err("not a plugin file".into()),
    };
    Ok(format!("\n{FOUND}{}\n", serde_json::to_string(&plugins).expect("it can always be written as JSON")))
}

fn read(said: &str) -> Result<Vec<About>, String> {
    let line = said.lines().find_map(|line| line.strip_prefix(FOUND)).ok_or("it said nothing of its plugins")?;
    serde_json::from_str(line).map_err(|e| e.to_string())
}
