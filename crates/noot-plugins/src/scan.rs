//! Finding the plugins that are on this computer. Each file is tried by another run of the
//! program, so that one that crashes brings down that run and not this one. What was found in
//! a file is kept, and the file is tried again only once it has changed.

use crate::{About, Format, module};
#[cfg(target_os = "linux")]
use crate::{clap, ladspa, lv2};
#[cfg(any(target_os = "linux", windows))]
use crate::{
    vst2,
    vst3::{self, inside},
};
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
        #[cfg(target_os = "linux")]
        let inside = inside.chain(crate::wine::library_folders(&path).into_iter().flat_map(|folder| files_of(&folder)));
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
    [
        of("CLAP_PATH", "clap"),
        of("LV2_PATH", "lv2"),
        of("VST_PATH", "vst"),
        of("VST3_PATH", "vst3"),
        of("LADSPA_PATH", "ladspa"),
    ]
    .concat()
}

/// True for a library that says it has LADSPA plugins. Such a file has no name of its own
/// kind: it is known by what a host asks it for.
fn has_ladspa(path: &Path) -> bool {
    let asked: &[u8] = b"ladspa_descriptor";
    std::fs::read(path).is_ok_and(|file| file.windows(asked.len()).any(|part| part == asked))
}

/// True for a library that says it has a VST2 plugin and that can be hosted here: one of this
/// computer, a 32-bit one of Windows, which goes into a bridge there, or on Linux any one of
/// Windows, which Wine runs. A plugin of that kind is a DLL like any other: it is known by
/// what a host asks it for.
#[cfg(any(target_os = "linux", windows))]
fn has_vst2(path: &Path) -> bool {
    let Ok(file) = std::fs::read(path) else { return false };
    let number = |at: usize| file.get(at..at + 2).map(|two| u16::from_le_bytes([two[0], two[1]]));
    // Where the header of the program is, and there the kind of processor it is for.
    let header = number(0x3c).map(usize::from);
    let kind = header.and_then(|header| number(header + 4));
    let small = crate::vst2_32::is_32_bit(&file);
    // On Linux the loader says of a library for another processor that it cannot be loaded.
    if cfg!(windows) && !small && kind != Some(0x8664) {
        return false;
    }
    let asked = crate::vst2::ENTRY.as_bytes();
    file.windows(asked.len()).any(|part| part == asked) || exports(&file).any(|name| name == b"main")
}

/// The names of the functions that a library of Windows gives out.
#[cfg(any(target_os = "linux", windows))]
fn exports(file: &[u8]) -> impl Iterator<Item = &[u8]> {
    let two = |at: usize| file.get(at..at + 2).map(|b| u16::from_le_bytes([b[0], b[1]]) as usize);
    let four = |at: usize| file.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
    let table = || {
        let header = four(0x3c).filter(|_| file.starts_with(b"MZ"))?;
        let optional = header + 24;
        // Where the list of folders of the header is differs for 32 and 64 bits.
        let folders = optional + if two(optional)? == 0x20b { 112 } else { 96 };
        let sections = optional + two(header + 20)?;
        let count = two(header + 6)?;
        // An address in memory, as a place in the file.
        let place = move |address: usize| {
            (0..count).map(|at| sections + at * 40).find_map(|section| {
                let (length, start, raw) = (four(section + 16)?, four(section + 12)?, four(section + 20)?);
                (start..start + length).contains(&address).then(|| address - start + raw)
            })
        };
        let exports = place(four(folders)?)?;
        let names = place(four(exports + 32)?)?;
        Some((0..four(exports + 24)?.min(4096)).filter_map(move |at| {
            let name = file.get(place(four(names + at * 4)?)?..)?;
            name.split(|c| *c == 0).next()
        }))
    };
    table().into_iter().flatten()
}

fn format_of(path: &Path) -> Option<Format> {
    match path.extension()?.to_str()? {
        "clap" if path.is_file() => Some(Format::Clap),
        "lv2" if path.join("manifest.ttl").is_file() => Some(Format::Lv2),
        // On Windows a VST3 plugin can also be one file.
        "vst3" if inside(path).is_dir() || cfg!(windows) && path.is_file() => Some(Format::Vst3),
        "so" if path.is_file() && has_ladspa(path) => Some(Format::Ladspa),
        #[cfg(windows)]
        "dll" if path.is_file() && has_vst2(path) => Some(Format::Vst2),
        #[cfg(target_os = "linux")]
        "so" if path.is_file() && has_vst2(path) => Some(Format::Vst2),
        // A plugin for Windows runs here too: Wine runs a host for it.
        #[cfg(target_os = "linux")]
        "vst3" if crate::wine::is_for_windows(path) => Some(Format::Vst3),
        #[cfg(target_os = "linux")]
        "dll" if crate::wine::is_for_windows(path) && has_vst2(path) => Some(Format::Vst2),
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
    // A plugin that is here for Linux and for Windows is used as the one for Linux: the
    // first of two files with the same plugin counts.
    #[cfg(target_os = "linux")]
    found.sort_by_key(|path| crate::wine::is_for_windows(path));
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
        let tried = known.iter().find(|k| (&k.path, k.size, k.changed) == (&file.path, file.size, file.changed));
        tried.filter(|tried| !all && !was_not_tried(tried))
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
                scope.spawn(|| file.plugins = tried(&file.path, try_out).and_then(|said| read(&said)));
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

/// A plugin file for Windows that Wine was not there for, or the host. It is tried again each
/// time, until it has been tried.
fn was_not_tried(_file: &PluginFile) -> bool {
    #[cfg(target_os = "linux")]
    return [crate::wine::NO_WINE, crate::wine::NO_HOST]
        .iter()
        .any(|why| _file.plugins.as_ref() == Err(&why.to_string()));
    #[cfg(not(target_os = "linux"))]
    false
}

/// Has another program load the file and say what is in it. For a plugin file for Windows
/// that program is the host that Wine runs, and for every other file it is `try_out`.
fn tried(path: &Path, try_out: &(dyn Fn(&Path) -> Result<String, String> + Sync)) -> Result<String, String> {
    #[cfg(target_os = "linux")]
    if crate::wine::is_for_windows(path) {
        return crate::wine::describe(path);
    }
    try_out(path)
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
    // This program cannot load a plugin file for Windows. The host that Wine runs can.
    #[cfg(target_os = "linux")]
    if crate::wine::is_for_windows(path) {
        return crate::wine::describe(path);
    }
    let plugins = match format_of(path) {
        #[cfg(target_os = "linux")]
        Some(Format::Clap) => clap::describe(path)?,
        #[cfg(target_os = "linux")]
        Some(Format::Lv2) => lv2::describe(path)?,
        Some(Format::Vst3) => vst3::describe(path)?,
        #[cfg(target_os = "linux")]
        Some(Format::Ladspa) => ladspa::describe(path)?,
        Some(Format::Vst2) => vst2::describe(path)?,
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
