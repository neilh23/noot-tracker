//! Reads the modules folder, and looks for plugins. Each file is first loaded by another run of
//! this program: one that brings a program down when it is loaded brings down that one.

use noot_app::ModuleFile;
use noot_module_api::{ModuleTable, host};
use noot_plugins::scan::PluginFile;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// How long a module file may take to load, and a plugin file: some look for a licence first.
const PATIENCE: Duration = Duration::from_secs(5);
const PATIENCE_WITH_PLUGINS: Duration = Duration::from_secs(30);

/// The modules of one file.
pub fn load(path: &Path) -> Result<&'static [&'static ModuleTable], String> {
    host::load(path).map_err(|e| e.to_string())
}

/// What the other run of the program does with a file: it loads it and reads what each of its
/// modules says of itself.
pub fn try_out(path: &Path) -> Result<(), String> {
    for module in load(path)? {
        println!("{} - {}", module.descriptor.id.as_str(), module.descriptor.name.as_str());
    }
    Ok(())
}

pub fn read(folder: &Path) -> Vec<ModuleFile> {
    let files = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|file| file.path());
    let is_module = |path: &PathBuf| path.extension().is_some_and(|ending| ending == std::env::consts::DLL_EXTENSION);
    let mut files: Vec<PathBuf> = files.filter(is_module).collect();
    files.sort();
    // All at once, so that the slowest is all there is to wait for.
    let tried: Vec<_> = files.iter().map(|path| Trial::start("--try-module", path, PATIENCE)).collect();
    let with_its_trial = files.into_iter().zip(tried);
    with_its_trial
        .map(|(path, trial)| ModuleFile { modules: trial.and_then(Trial::passed).and_then(|_| load(&path)), path })
        .collect()
}

/// Looks for plugins in these folders. What was found is kept in `plugins.json` in the folder
/// for settings.
pub fn plugins(config: &Path, folders: &[PathBuf], all: bool) -> Vec<PluginFile> {
    let _ = std::fs::create_dir_all(config);
    let try_out = |path: &Path| Trial::start("--try-plugin", path, PATIENCE_WITH_PLUGINS)?.passed();
    noot_plugins::scan::look(folders, &found_before(config), all, &try_out)
}

/// Where it is kept what was found in plugin files.
pub fn found_before(config: &Path) -> PathBuf {
    config.join("plugins.json")
}

/// Another run of the program, which tries a file.
struct Trial {
    run: Child,
    until: Instant,
    patience: Duration,
    /// What it writes, and what it complains about. Both are read as they come: a run whose
    /// words nobody takes stands still.
    says: JoinHandle<String>,
    complains: JoinHandle<String>,
}

impl Trial {
    fn start(option: &str, path: &Path, patience: Duration) -> Result<Self, String> {
        // On Linux not by its path: there can be a newer version there by now.
        let itself = if cfg!(target_os = "linux") { Ok("/proc/self/exe".into()) } else { std::env::current_exe() };
        let mut run = Command::new(itself.map_err(|e| e.to_string())?);
        run.arg(option).arg(path).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        let mut run = run.spawn().map_err(|e| e.to_string())?;
        fn all_of(mut from: impl Read + Send + 'static) -> JoinHandle<String> {
            std::thread::spawn(move || {
                let mut all = Vec::new();
                let _ = from.read_to_end(&mut all);
                String::from_utf8_lossy(&all).into_owned()
            })
        }
        let says = all_of(run.stdout.take().unwrap());
        let complains = all_of(run.stderr.take().unwrap());
        Ok(Self { run, until: Instant::now() + patience, patience, says, complains })
    }

    /// What it wrote, if it came to a good end.
    fn passed(mut self) -> Result<String, String> {
        let ended = loop {
            if let Some(ended) = self.run.try_wait().map_err(|e| e.to_string())? {
                break ended;
            }
            if Instant::now() > self.until {
                let _ = self.run.kill();
                let _ = self.run.wait();
                return Err(format!("it did not load in {} seconds", self.patience.as_secs()));
            }
            std::thread::sleep(Duration::from_millis(2));
        };
        match ended.code() {
            Some(0) => Ok(self.says.join().unwrap_or_default()),
            Some(REFUSED) => Err(self.complains.join().unwrap_or_default().trim().to_string()),
            _ => Err("it crashes when it is loaded".into()),
        }
    }
}

/// What the other run of the program ends with where a file is not a module it can use.
pub const REFUSED: i32 = 3;
