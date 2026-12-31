//! Plugins for Windows, on Linux. Wine runs a small program for Windows that hosts the plugin
//! (`bin/host-plugin.rs`, built for Windows), and the program reaches it through pipes and a
//! file in memory (`bridge`). A 64-bit plugin needs a 64-bit host, and a 32-bit plugin a
//! 32-bit host, so there are two.
//!
//! Both hosts are inside this program where it was built with them (`build.rs`). It writes
//! the one it needs into the cache folder of the user, once.

use crate::About;
use crate::bridge::{self, Bridged, Folder};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::{Mutex, Once, OnceLock};
use std::time::{Duration, Instant};

/// The two hosts, for 32 and for 64 bits. One that this program was built without is empty.
static HOSTS: [&[u8]; 2] = [
    include_bytes!(concat!(env!("OUT_DIR"), "/wine-host-32.exe")),
    include_bytes!(concat!(env!("OUT_DIR"), "/wine-host-64.exe")),
];
const NAMES: [&str; 2] = ["noot-plugin-host-32.exe", "noot-plugin-host-64.exe"];

/// Names a folder that has the two hosts in it, under the names of `NAMES`. They are taken
/// from there first: a build that has none inside can host plugins for Windows so.
pub const HOSTS_AT: &str = "NOOT_WINE_HOSTS";

/// Why a plugin file for Windows was not tried. One that was not tried for one of these
/// reasons is tried again the next time: the user may have put right what was missing.
pub(crate) const NO_WINE: &str = "it is a plugin for Windows, which needs Wine: the program wine was not found";
pub(crate) const NO_HOST: &str = "it is a plugin for Windows, and this build of the program cannot host those";

/// How long a plugin file may take to load, as for every other plugin file.
const TO_LOAD: Duration = Duration::from_secs(30);
/// How long Wine may take to start. The first start in a prefix takes long, and so does the
/// first one after Wine was updated.
const TO_WAKE_UP: Duration = Duration::from_secs(180);

/// What the user has chosen: the Wine program, and the prefix. None is the usual one.
static CHOSEN: Mutex<(Option<PathBuf>, Option<PathBuf>)> = Mutex::new((None, None));

/// Says which Wine runs the plugins for Windows, and with which prefix. None is the usual
/// one: the program `wine`, and the prefix that Wine itself takes.
pub fn choose(program: Option<PathBuf>, prefix: Option<PathBuf>) {
    *CHOSEN.lock().unwrap() = (program, prefix);
}

/// The prefix that Wine works in where none is chosen: the one that `WINEPREFIX` names, or
/// `.wine` in the home folder.
pub fn usual_prefix() -> Option<PathBuf> {
    let named = std::env::var_os("WINEPREFIX").map(PathBuf::from);
    named.or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".wine")))
}

/// The folders at `rest` inside these, whatever case their names are written in: Windows
/// does not tell `VstPlugins` from `VSTPlugins`, and Linux does.
fn inside(folders: Vec<PathBuf>, rest: &str) -> Vec<PathBuf> {
    rest.split('/').fold(folders, |folders, name| {
        let within = |folder: &PathBuf| std::fs::read_dir(folder).into_iter().flatten().flatten();
        let named = |entry: &std::fs::DirEntry| entry.file_name().to_string_lossy().eq_ignore_ascii_case(name);
        let all = folders.iter().flat_map(within).filter(|entry| name == "*" || named(entry));
        all.map(|entry| entry.path()).filter(|path| path.is_dir()).collect()
    })
}

/// Where plugins for Windows are in a prefix, as far as these folders are there.
pub fn folders_in(prefix: &Path) -> Vec<PathBuf> {
    let places = [
        "Program Files/Common Files/VST3",
        "Program Files (x86)/Common Files/VST3",
        "users/*/AppData/Local/Programs/Common/VST3",
        "Program Files/Common Files/VST2",
        "Program Files/Common Files/Steinberg/VST2",
        "Program Files/VstPlugins",
        "Program Files/Steinberg/VstPlugins",
        "Program Files (x86)/Common Files/VST2",
        "Program Files (x86)/Common Files/Steinberg/VST2",
        "Program Files (x86)/VstPlugins",
        "Program Files (x86)/Steinberg/VstPlugins",
    ];
    places.iter().flat_map(|place| inside(vec![prefix.join("drive_c")], place)).collect()
}

/// The folder of a VST3 plugin with its library for Windows, for this many bits.
fn library_folder(path: &Path, bits: u32) -> PathBuf {
    path.join("Contents").join(if bits == 64 { "x86_64-win" } else { "x86-win" })
}

/// For how many bits a plugin file for Windows is: 32 or 64. None for every other file, and
/// for a VST3 plugin that also has a library for Linux.
pub fn bits(path: &Path) -> Option<u32> {
    if path.is_dir() {
        let has = |bits: u32| path.file_name().is_some_and(|name| library_folder(path, bits).join(name).is_file());
        let for_linux = crate::vst3::inside(path).is_dir();
        return [64, 32].into_iter().find(|bits| !for_linux && has(*bits));
    }
    // A program for Windows says near its start where its header is, and the header says
    // which processor it is for.
    let mut file = std::fs::File::open(path).ok()?;
    let mut start = [0; 64];
    file.read_exact(&mut start).ok().filter(|()| start.starts_with(b"MZ"))?;
    let header = u32::from_le_bytes([start[60], start[61], start[62], start[63]]);
    let mut processor = [0; 6];
    file.seek(SeekFrom::Start(header.into())).ok()?;
    file.read_exact(&mut processor).ok().filter(|()| processor.starts_with(b"PE\0\0"))?;
    match u16::from_le_bytes([processor[4], processor[5]]) {
        0x8664 => Some(64),
        0x14c => Some(32),
        _ => None,
    }
}

/// True for a plugin file for Windows.
pub fn is_for_windows(path: &Path) -> bool {
    bits(path).is_some()
}

/// The files of a VST3 plugin for Windows that tell whether it has changed.
pub(crate) fn library_folders(path: &Path) -> [PathBuf; 2] {
    [library_folder(path, 64), library_folder(path, 32)]
}

/// The host for this many bits, as a file that Wine can run.
fn host(bits: u32) -> Result<PathBuf, String> {
    static WRITTEN: [OnceLock<Result<PathBuf, String>>; 2] = [OnceLock::new(), OnceLock::new()];
    let which = (bits == 64) as usize;
    let named = std::env::var_os(HOSTS_AT).map(|folder| PathBuf::from(folder).join(NAMES[which]));
    if let Some(host) = named.filter(|host| host.is_file()) {
        return Ok(host);
    }
    let write = || {
        let host = HOSTS[which];
        if host.is_empty() {
            return Err(NO_HOST.to_string());
        }
        let cache = std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from);
        let cache = cache.or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".cache")));
        // Each build of the host has a folder of its own: an older run of the program may
        // still use the host that it wrote.
        let sum = host.iter().fold(0xcbf29ce484222325u64, |sum, byte| (sum ^ *byte as u64).wrapping_mul(0x100000001b3));
        let folder = cache.ok_or("there is no folder to keep the host of the plugin in")?.join("noot").join("hosts");
        let folder = folder.join(format!("{sum:016x}"));
        let file = folder.join(NAMES[which]);
        if !file.metadata().is_ok_and(|about| about.len() == host.len() as u64) {
            let words =
                |e: std::io::Error| format!("the host of the plugin could not be written to {}: {e}", folder.display());
            std::fs::create_dir_all(&folder).map_err(words)?;
            // Under another name first: another run of the program may write it just now.
            let unfinished = folder.join(format!("{}.{}", NAMES[which], std::process::id()));
            std::fs::write(&unfinished, host).and_then(|()| std::fs::rename(&unfinished, &file)).map_err(words)?;
        }
        Ok(file)
    };
    WRITTEN[which].get_or_init(write).clone()
}

/// Wine, about to run the host for this many bits.
fn wine(bits: u32) -> Result<Command, String> {
    let (program, prefix) = CHOSEN.lock().unwrap().clone();
    let program = program.unwrap_or_else(|| "wine".into());
    let on_the_path = || {
        std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
            .any(|folder| folder.join(&program).is_file())
    };
    if !(program.is_file() || program.components().count() == 1 && on_the_path()) {
        return Err(NO_WINE.into());
    }
    let mut wine = Command::new(program);
    wine.arg(host(bits)?).stdin(Stdio::null()).stdout(Stdio::null());
    if let Some(prefix) = prefix {
        wine.env("WINEPREFIX", prefix);
    }
    // What Wine has to say of itself is of no use here, unless the user has asked for it.
    if std::env::var_os("WINEDEBUG").is_none() {
        wine.env("WINEDEBUG", "-all").stderr(Stdio::null());
    }
    Ok(wine)
}

/// Runs it to its end. None if it takes longer than this: then it is ended, and with it the
/// host that it started for the folder `told`.
fn run(mut wine: Command, longest: Duration, told: Option<&Path>) -> Result<Option<ExitStatus>, String> {
    let mut run = wine.spawn().map_err(|e| format!("Wine did not start: {e}"))?;
    let until = Instant::now() + longest;
    loop {
        if let Some(ended) = run.try_wait().map_err(|e| e.to_string())? {
            return Ok(Some(ended));
        }
        if Instant::now() > until {
            let _ = run.kill();
            let _ = run.wait();
            let hosts = told.map_or(Vec::new(), |folder| bridge::started_with(bridge::OPTION_DESCRIBE, folder));
            hosts.iter().for_each(|host| host.end());
            return Ok(None);
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// Starts Wine once, with nothing to do, before the first plugin needs it. So the long first
/// start of Wine does not count as a plugin that does not load.
pub(crate) fn wake_up() {
    static AWAKE: Once = Once::new();
    AWAKE.call_once(|| {
        if let Ok(mut wine) = wine(64).or_else(|_| wine(32)) {
            wine.arg(bridge::OPTION_NOTHING);
            let _ = run(wine, TO_WAKE_UP, None);
        }
    });
}

/// What a plugin file for Windows holds: the host loads it, and writes down what each of its
/// plugins is like. A file that brings the host down brings down nothing else.
pub(crate) fn describe(path: &Path) -> Result<String, String> {
    let mut wine = wine(bits(path).ok_or("not a plugin file")?)?;
    wake_up();
    let folder = Folder::new().map_err(|e| e.to_string())?;
    let found = folder.0.join("found");
    wine.arg(bridge::OPTION_DESCRIBE).arg(path).arg(&found);
    let ended =
        run(wine, TO_LOAD, Some(&folder.0))?.ok_or(format!("it did not load in {} seconds", TO_LOAD.as_secs()))?;
    let said = std::fs::read_to_string(&found).unwrap_or_default();
    match ended.code() {
        Some(0) => Ok(said),
        Some(refused) if refused == bridge::REFUSED as i32 => Err(said.trim().to_string()),
        _ => Err("it crashes when it is loaded".into()),
    }
}

/// A plugin for Windows that runs, in a host of its own.
pub(crate) fn hosted(path: &Path, about: &About) -> Result<Bridged, String> {
    let wine = wine(bits(path).ok_or("it is no plugin file for Windows any more")?)?;
    wake_up();
    Bridged::over_pipes(wine, path, about)
}
