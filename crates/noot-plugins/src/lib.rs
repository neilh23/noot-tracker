//! Plugins as modules. Each format has an adapter that makes one of its plugins look like any
//! other module, so that the engine and the screen have nothing special to do for it.
//!
//! What a plugin is like (its ports, its parameters) is written down once, by the scanner
//! (`scan`). The program makes its modules from that, and loads a plugin only when a project
//! has it.
//!
//! Plugins are hosted on Linux: the hosts of the five formats, the guard against a crash and
//! the process of its own for a plugin are made of what Linux has. On Windows VST3 and VST2
//! plugins are hosted, with no guard and in the process of the program. For every other
//! plugin file that it is shown there, the program says that it is not hosted.
//!
//! A VST3 or VST2 plugin for Windows is hosted on Linux too: Wine runs a small program for
//! Windows that hosts it, and the program reaches it as it reaches a plugin in a process of
//! its own (`wine`, `bridge`).
#![cfg_attr(not(target_os = "linux"), allow(dead_code, unused_imports))]

#[cfg(any(target_os = "linux", windows))]
pub mod bridge;
#[cfg(target_os = "linux")]
mod clap;
#[cfg(target_os = "linux")]
mod guard;
#[cfg(target_os = "linux")]
mod ladspa;
#[cfg(target_os = "linux")]
mod lv2;
mod main_thread;
mod notes;
pub mod scan;
mod sound;
#[cfg(any(target_os = "linux", windows))]
mod vst2;
#[cfg(any(target_os = "linux", windows))]
mod vst2_32;
#[cfg(any(target_os = "linux", windows))]
mod vst3;
#[cfg(target_os = "linux")]
pub mod wine;

#[cfg(not(target_os = "linux"))]
const LINUX_ONLY: &str = "plugins of this kind are hosted on Linux only so far";

/// What the program asks of the bridge, where there is none.
#[cfg(not(any(target_os = "linux", windows)))]
pub mod bridge {
    use std::path::Path;

    pub const OPTION: &str = "--host-plugin";

    pub fn run_apart(_: &[String]) {}

    pub fn set_host(_: &Path) {}

    pub fn host(_: &Path, _: &str) -> Result<(), String> {
        Err(crate::LINUX_ONLY.into())
    }
}

pub use main_thread::Main;

use noot_module_api::{Descriptor, Help, Hosted, Listing, ModuleTable, Param, Port, RawProcess, Slice, Str, Take};
use serde::{Deserialize, Serialize};
use std::cell::{Cell, RefCell, UnsafeCell};
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::ptr::NonNull;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, Ordering::Relaxed};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Format {
    Clap,
    Lv2,
    Vst3,
    Ladspa,
    Vst2,
}

impl Format {
    const ALL: [Self; 5] = [Self::Clap, Self::Lv2, Self::Vst3, Self::Ladspa, Self::Vst2];

    /// What the id of its modules starts with, before a colon.
    pub fn name(self) -> &'static str {
        match self {
            Self::Clap => "clap",
            Self::Lv2 => "lv2",
            Self::Vst3 => "vst3",
            Self::Ladspa => "ladspa",
            Self::Vst2 => "vst2",
        }
    }
}

/// What a plugin is like, as the scanner wrote it down.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct About {
    pub format: Format,
    /// As the format has it.
    pub id: String,
    pub name: String,
    pub maker: String,
    /// One of the numbers of `noot_module_api::group`.
    pub group: u32,
    /// The names of its audio ports. Each is a stereo port of the module.
    pub inputs: Vec<String>,
    pub outputs: Vec<String>,
    pub settings: Vec<Setting>,
}

/// A parameter of a plugin, in the numbers of the module that stands for it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Setting {
    pub name: String,
    pub min: f32,
    pub max: f32,
    pub default: f32,
    /// For a switch: the name of each position. The value is the position, from 0.
    pub positions: Vec<String>,
}

/// The module of a plugin. The table comes first, so that a pointer to it is one to this.
#[repr(C)]
struct Kind {
    table: ModuleTable,
    path: PathBuf,
    about: About,
    /// It is a plugin for Windows, which Wine runs on Linux.
    for_windows: bool,
}

static HOSTED: Hosted = Hosted { create, save, load };

/// The module that stands for a plugin of the file at `path`. It stays for the life of the
/// program, as the modules of a file do.
pub fn module(path: &Path, about: About) -> &'static ModuleTable {
    fn kept(text: &str) -> Str {
        Str::new(String::leak(text.to_string()))
    }
    let ports = |names: &[String]| -> Slice<Port> {
        Slice::new(Vec::leak(names.iter().map(|name| Port { name: kept(name), channels: 2 }).collect()))
    };
    let param = |setting: &Setting| Param {
        name: kept(&setting.name),
        unit: Str::new("number"),
        min: setting.min,
        max: setting.max,
        default: setting.default,
        curve: noot_module_api::LINEAR,
        labels: Slice::new(Vec::leak(setting.positions.iter().map(|name| kept(name)).collect())),
    };
    let descriptor = Descriptor {
        id: kept(&format!("{}:{}", about.format.name(), about.id)),
        name: kept(&about.name),
        inputs: ports(&about.inputs),
        outputs: ports(&about.outputs),
        params: Slice::new(Vec::leak(about.settings.iter().map(param).collect())),
        sample_slots: 0,
    };
    let table = ModuleTable {
        descriptor: Box::leak(Box::new(descriptor)),
        create: make_none,
        activate,
        process,
        destroy,
        latency,
        help: &Help::NONE,
        listing: Box::leak(Box::new(Listing::new(about.group))),
        parts: Slice::new(&[]),
        presets: Slice::new(&[]),
        hosted: Some(&HOSTED),
    };
    #[cfg(target_os = "linux")]
    let for_windows = wine::is_for_windows(path);
    #[cfg(not(target_os = "linux"))]
    let for_windows = false;
    &Box::leak(Box::new(Kind { table, path: path.into(), about, for_windows })).table
}

/// The library in a file. It is loaded once, and stays for the life of the program: many
/// plugins cannot be taken out again.
fn library(path: &Path) -> Result<&'static libloading::Library, String> {
    static LOADED: Mutex<Vec<(PathBuf, &'static libloading::Library)>> = Mutex::new(Vec::new());
    if let Some((_, library)) = LOADED.lock().unwrap().iter().find(|(known, _)| known == path) {
        return Ok(library);
    }
    let library = unsafe { libloading::Library::new(path) }.map_err(|e| {
        let reason = std::error::Error::source(&e).map(|why| format!(": {why}")).unwrap_or_default();
        format!("not a plugin file: {e}{reason}")
    })?;
    let library = Box::leak(Box::new(library));
    LOADED.lock().unwrap().push((path.into(), library));
    Ok(library)
}

/// True for the id of a module that stands for a plugin, whether the plugin is here or not.
pub fn is_plugin(kind: &str) -> bool {
    kind.split_once(':').is_some_and(|(format, _)| Format::ALL.iter().any(|known| known.name() == format))
}

fn kind(table: &'static ModuleTable) -> Option<&'static Kind> {
    let ours = table.hosted.is_some_and(|hosted| std::ptr::eq(hosted, &HOSTED));
    ours.then(|| unsafe { &*(&raw const *table).cast::<Kind>() })
}

/// True for a module that stands for a plugin for Windows on Linux. Wine runs such a plugin,
/// always in a process of its own.
pub fn runs_under_wine(table: &'static ModuleTable) -> bool {
    kind(table).is_some_and(|kind| kind.for_windows)
}

/// The file a module comes from, and who made it, if it stands for a plugin.
pub fn origin(table: &'static ModuleTable) -> Option<(&'static Path, &'static str)> {
    kind(table).map(|kind| (kind.path.as_path(), kind.about.maker.as_str()))
}

/// What a format gives for one plugin that runs. All of it is called from the main thread,
/// but for `process`.
trait Plugin {
    fn start(&self, rate: f64, max_frames: u32) -> Result<(), String>;
    fn latency(&self) -> u32;
    /// Where a parameter stands now, in the numbers of the module.
    fn value(&self, param: usize) -> f32;
    /// A value of a parameter as the plugin writes it: `440 Hz`.
    fn text(&self, param: usize, value: f32) -> Option<String>;
    fn save(&self) -> Option<Vec<u8>>;
    fn load(&self, kept: &[u8]) -> bool;
    /// Whether it can take what it kept before it is started. Then it does: how late a plugin
    /// is can depend on what it kept, and many can only change that while they are stopped.
    fn loads_before_start(&self) -> bool {
        false
    }
    /// What it keeps can change without a word from it, so it is asked for before each save.
    fn keeps_without_saying(&self) -> bool {
        false
    }
    fn has_window(&self) -> bool;
    fn open_window(&self, title: &str) -> Result<(), String>;
    fn close_window(&self);
    /// Takes away the window that the program made for it, without a word to the plugin: it
    /// has crashed.
    fn take_window_away(&self);
    fn window_is_open(&self) -> bool;
    /// Whether its window is inside the window of the program. `None`: there is no window, or
    /// it cannot be inside.
    fn window_is_docked(&self) -> Option<bool> {
        None
    }
    /// Puts its window into the window of the program, or takes it out.
    fn dock_window(&self, _inside: bool) {}
    /// What has to be done every now and then. Gives what the plugin has asked for since.
    fn idle(&self) -> Asks;
    /// Plays a chunk. `set` are the parameters that have changed, and `told` takes those that
    /// the plugin changes by itself. False if the plugin failed.
    ///
    /// # Safety
    /// `raw` is what the engine hands to a module, and one thread at a time is in here.
    unsafe fn process(&self, raw: &RawProcess, set: &[(usize, f32)], told: &mut dyn FnMut(usize, f32)) -> bool;
}

#[cfg(not(target_os = "linux"))]
fn guarded<T>(work: impl FnOnce() -> T) -> Option<T> {
    Some(work())
}

#[cfg(not(any(target_os = "linux", windows)))]
fn plugin_of(_: &Path, _: &About) -> Result<Box<dyn Plugin>, String> {
    Err(LINUX_ONLY.into())
}

/// Runs the code of a plugin. None if it crashed.
#[cfg(target_os = "linux")]
fn guarded<T>(work: impl FnOnce() -> T) -> Option<T> {
    let made = guard::run(work);
    if made.is_none() {
        // It may have crashed while this was set.
        clap::MAKES_SOUND.set(false);
    }
    made
}

/// The plugin itself, in this process.
#[cfg(any(target_os = "linux", windows))]
fn plugin_of(path: &Path, about: &About) -> Result<Box<dyn Plugin>, String> {
    // The module was made from what the plugin said when it was found. A plugin that has
    // other ports or parameters by now, because its file was changed, is not that module.
    let same = |ports_and_parameters: [usize; 3]| {
        let found = [about.inputs.len(), about.outputs.len(), about.settings.len()];
        let why = "its file is not as it was when it was found: Look again, on the Settings tab, finds it as it is";
        (ports_and_parameters == found).then_some(()).ok_or(why.to_string())
    };
    Ok(match about.format {
        #[cfg(target_os = "linux")]
        Format::Clap => {
            let plugin = clap::Clap::new(path, &about.id)?;
            same(plugin.shape())?;
            Box::new(plugin)
        }
        #[cfg(target_os = "linux")]
        Format::Lv2 => {
            let plugin = lv2::Lv2::new(path, &about.id)?;
            same(plugin.shape())?;
            Box::new(plugin)
        }
        Format::Vst3 => {
            let plugin = vst3::Vst3::new(path, &about.id)?;
            same(plugin.shape())?;
            Box::new(plugin)
        }
        #[cfg(target_os = "linux")]
        Format::Ladspa => {
            let plugin = ladspa::Ladspa::new(path, &about.id)?;
            same(plugin.shape())?;
            Box::new(plugin)
        }
        Format::Vst2 => {
            let plugin = vst2::Vst2::new(path)?;
            same(plugin.shape())?;
            Box::new(plugin)
        }
        #[cfg(not(target_os = "linux"))]
        _ => return Err(LINUX_ONLY.into()),
    })
}

/// What a plugin asks of the program.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
struct Asks {
    /// Its parameters are not where they were.
    look_at_values: bool,
    /// What it keeps beside its parameters has changed.
    keep: bool,
    /// It has to be started again to go on as it wants to.
    restart: bool,
    /// It has crashed in a thread that the program gave it.
    crashed: bool,
}

/// For how long what the program has for a parameter is not handed to a plugin that has just
/// moved it by itself: it is what the parameter was before.
const ECHO_SECONDS: f64 = 0.25;

/// How many moves of its parameters by a plugin wait for the main thread at the most.
const MOST_MOVES: usize = 1024;

/// A plugin that runs, for as long as its module is in the project.
pub struct Live {
    kind: &'static Kind,
    main: Main,
    plugin: Result<Box<dyn Plugin>, String>,
    /// Why it did not start, once it has been asked to.
    failed: RefCell<Option<String>>,
    /// It is never called again.
    crashed: AtomicBool,
    asks: Cell<Asks>,
    /// Where the parameters of the plugin are, as far as the program knows.
    values: Box<[AtomicU32]>,
    /// Whether the audio thread is to take up `values` as what the plugin has been given:
    /// `OLD_NEWS`, `TAKE_UP` or `ITS_OWN`.
    look_at_values: AtomicU8,
    late: AtomicU32,
    /// What it kept, handed over before it was started. It is loaded as it starts.
    kept: RefCell<Option<Vec<u8>>>,
    started: Cell<bool>,
    moves: RefCell<rtrb::Consumer<(usize, f32)>>,
    audio: UnsafeCell<Audio>,
}

/// What belongs to the audio thread.
struct Audio {
    /// What the plugin was given last for each parameter, or told of it itself.
    given: Vec<f32>,
    /// For how many frames more what the program has for a parameter is an echo.
    echo: Vec<u32>,
    echo_frames: u32,
    set: Vec<(usize, f32)>,
    moves: rtrb::Producer<(usize, f32)>,
}

const OLD_NEWS: u8 = 0;
/// What the project has goes to the plugin where it is something else.
const TAKE_UP: u8 = 1;
/// The plugin has moved them by itself, and the project is about to follow.
const ITS_OWN: u8 = 2;

thread_local! {
    /// Every plugin whose main thread this is.
    static ALL: RefCell<Vec<*const Live>> = const { RefCell::new(Vec::new()) };
}

/// What the main thread has to do for the plugins every now and then, as often as it draws.
pub fn idle() {
    main_thread::do_what_was_asked();
    #[cfg(windows)]
    noot_io::pump();
    for live in ALL.with_borrow(Vec::clone) {
        let live = unsafe { &*live };
        if let Some(now) = live.with(|plugin| plugin.idle()) {
            let was = live.asks.get();
            live.crashed.fetch_or(now.crashed, Relaxed);
            live.asks.set(Asks {
                look_at_values: was.look_at_values | now.look_at_values,
                keep: was.keep | now.keep,
                restart: was.restart | now.restart,
                crashed: false,
            });
        }
        if let Ok(plugin) = &live.plugin
            && live.crashed.load(Relaxed)
        {
            plugin.take_window_away();
        }
    }
}

/// The plugin behind an instance of a module.
///
/// # Safety
/// The instance is still there, for as long as the plugin is used.
pub unsafe fn live<'a>(table: &'static ModuleTable, instance: NonNull<c_void>) -> Option<&'a Live> {
    kind(table).map(|_| unsafe { instance.cast::<Live>().as_ref() })
}

/// For the main thread alone.
impl Live {
    fn new(kind: &'static Kind, main: Main) -> Self {
        let count = kind.about.settings.len();
        #[cfg(target_os = "linux")]
        let plugin = guarded(|| match bridge::is_apart(kind.table.descriptor.id.as_str()) {
            _ if kind.for_windows => wine::hosted(&kind.path, &kind.about).map(|plugin| Box::new(plugin) as _),
            true => bridge::Bridged::new(&kind.path, &kind.about).map(|plugin| Box::new(plugin) as _),
            false => plugin_of(&kind.path, &kind.about),
        });
        #[cfg(not(target_os = "linux"))]
        let plugin = guarded(|| plugin_of(&kind.path, &kind.about));
        let plugin = plugin.unwrap_or_else(|| Err("it crashed as it was made".into()));
        let (producer, consumer) = rtrb::RingBuffer::new(MOST_MOVES);
        let audio = Audio {
            given: vec![f32::NAN; count],
            echo: vec![0; count],
            echo_frames: 0,
            set: Vec::with_capacity(count),
            moves: producer,
        };
        Self {
            kind,
            main,
            plugin,
            failed: RefCell::new(None),
            crashed: AtomicBool::new(false),
            asks: Cell::default(),
            values: (0..count).map(|_| AtomicU32::new(f32::NAN.to_bits())).collect(),
            look_at_values: AtomicU8::new(OLD_NEWS),
            late: AtomicU32::new(0),
            kept: RefCell::new(None),
            started: Cell::new(false),
            moves: RefCell::new(consumer),
            audio: UnsafeCell::new(audio),
        }
    }

    /// Asks something of the plugin. None if there is no plugin, or if it has crashed, now or
    /// before.
    fn with<T>(&self, work: impl FnOnce(&dyn Plugin) -> T) -> Option<T> {
        let plugin = self.plugin.as_deref().ok().filter(|_| !self.crashed.load(Relaxed))?;
        let made = guarded(|| work(plugin));
        if made.is_none() {
            self.crashed.store(true, Relaxed);
        }
        made
    }

    fn start(&self, rate: f64, max_frames: u32) {
        if let Err(why) = &self.plugin {
            *self.failed.borrow_mut() = Some(why.clone());
        }
        self.started.set(true);
        let kept = self.kept.borrow_mut().take();
        let started = self.with(|plugin| {
            let first = kept.as_deref().filter(|_| plugin.loads_before_start());
            first.map(|kept| plugin.load(kept));
            plugin.start(rate, max_frames)?;
            if first.is_none() {
                kept.as_deref().map(|kept| plugin.load(kept));
            }
            Ok(plugin.latency())
        });
        match started {
            Some(Ok(late)) => {
                self.late.store(late, Relaxed);
                self.look(TAKE_UP);
            }
            Some(Err(why)) => *self.failed.borrow_mut() = Some(why),
            None => {}
        }
    }

    pub fn has_crashed(&self) -> bool {
        self.crashed.load(Relaxed)
    }

    /// Why it does not run, if it does not.
    pub fn failed(&self) -> Option<String> {
        let crashed = self.crashed.load(Relaxed).then(|| "it crashed".into());
        crashed.or_else(|| self.failed.borrow().clone())
    }

    /// Asks the plugin where its parameters are.
    fn look(&self, why: u8) {
        let values = self.with(|plugin| {
            for (param, value) in self.values.iter().enumerate() {
                value.store(plugin.value(param).to_bits(), Relaxed);
            }
        });
        if values.is_some() {
            self.look_at_values.store(why, Relaxed);
        }
    }

    /// The parameters that the plugin has moved by itself since this was last asked, each with
    /// where it is now.
    pub fn moved(&self) -> Vec<(usize, f32)> {
        let mut moved: Vec<(usize, f32)> = Vec::new();
        let mut moves = self.moves.borrow_mut();
        for (param, value) in std::iter::from_fn(|| moves.pop().ok()) {
            match moved.iter_mut().find(|(known, _)| *known == param) {
                Some((_, last)) => *last = value,
                None => moved.push((param, value)),
            }
        }
        let mut asks = self.asks.get();
        if std::mem::take(&mut asks.look_at_values) {
            self.asks.set(asks);
            let were: Vec<u32> = self.values.iter().map(|value| value.load(Relaxed)).collect();
            self.look(ITS_OWN);
            let now = self.values.iter().map(|value| value.load(Relaxed));
            // These are where they are now, whatever was said of them on the way there. What
            // else was said still counts.
            for (param, (was, now)) in were.into_iter().zip(now).enumerate() {
                let found = moved.iter_mut().find(|(known, _)| *known == param);
                match (found, was != now) {
                    (Some((_, last)), _) => *last = f32::from_bits(now),
                    (None, true) => moved.push((param, f32::from_bits(now))),
                    (None, false) => {}
                }
            }
        }
        moved
    }

    /// Whether what the plugin keeps beside its parameters has changed since this was last asked.
    pub fn has_more_to_keep(&self) -> bool {
        let mut asks = self.asks.get();
        let keep = std::mem::take(&mut asks.keep);
        self.asks.set(asks);
        keep
    }

    /// What the plugin keeps can change without a word from it, so it has to be asked for
    /// before each save.
    pub fn keeps_without_saying(&self) -> bool {
        self.with(|plugin| plugin.keeps_without_saying()).unwrap_or(false)
    }

    /// Whether the plugin has asked to be started again since this was last asked.
    pub fn wants_to_restart(&self) -> bool {
        let mut asks = self.asks.get();
        let restart = std::mem::take(&mut asks.restart);
        self.asks.set(asks);
        restart
    }

    /// How late the plugin is now, if that is not what it was when it was started. The engine
    /// goes by what it was.
    pub fn has_become_late(&self) -> Option<u32> {
        self.with(|plugin| plugin.latency()).filter(|late| *late != self.late.load(Relaxed))
    }

    /// A value of a parameter as the plugin writes it.
    pub fn text(&self, param: usize, value: f32) -> Option<String> {
        self.with(|plugin| plugin.text(param, value)).flatten()
    }

    pub fn has_window(&self) -> bool {
        self.with(|plugin| plugin.has_window()).unwrap_or(false)
    }

    pub fn open_window(&self, title: &str) -> Result<(), String> {
        self.with(|plugin| plugin.open_window(title)).unwrap_or_else(|| Err(self.failed().unwrap_or_default()))
    }

    pub fn close_window(&self) {
        self.with(|plugin| plugin.close_window());
    }

    pub fn window_is_open(&self) -> bool {
        self.with(|plugin| plugin.window_is_open()).unwrap_or(false)
    }

    pub fn window_is_docked(&self) -> Option<bool> {
        self.with(|plugin| plugin.window_is_docked()).flatten()
    }

    pub fn dock_window(&self, inside: bool) {
        self.with(|plugin| plugin.dock_window(inside));
    }

    fn save(&self) -> Option<Vec<u8>> {
        self.with(|plugin| plugin.save()).flatten()
    }

    fn load(&self, kept: &[u8]) -> bool {
        if !self.started.get() {
            *self.kept.borrow_mut() = Some(kept.to_vec());
            return true;
        }
        let done = self.with(|plugin| plugin.load(kept)).unwrap_or(false);
        // Its parameters are where the plugin kept them. What the project has for them goes to
        // the plugin again where it is something else.
        self.look(TAKE_UP);
        done
    }

    /// On the audio thread.
    unsafe fn process(&self, raw: &RawProcess) -> bool {
        let audio = unsafe { &mut *self.audio.get() };
        let why = self.look_at_values.swap(OLD_NEWS, Relaxed);
        if why != OLD_NEWS {
            for ((given, echo), value) in audio.given.iter_mut().zip(&mut audio.echo).zip(&self.values) {
                let value = f32::from_bits(value.load(Relaxed));
                *echo = if why == ITS_OWN && *given != value { audio.echo_frames } else { 0 };
                *given = value;
            }
        }
        let wanted = unsafe { std::slice::from_raw_parts(raw.params, audio.given.len()) };
        audio.set.clear();
        for (param, wanted) in wanted.iter().enumerate() {
            let echo = &mut audio.echo[param];
            if *echo > 0 {
                *echo = echo.saturating_sub(raw.frames);
            } else if audio.given[param] != *wanted {
                audio.given[param] = *wanted;
                self.values[param].store(wanted.to_bits(), Relaxed);
                audio.set.push((param, *wanted));
            }
        }
        let (given, echo, moves) = (&mut audio.given, &mut audio.echo, &mut audio.moves);
        let mut told = |param: usize, value: f32| {
            (given[param], echo[param]) = (value, audio.echo_frames);
            self.values[param].store(value.to_bits(), Relaxed);
            let _ = moves.push((param, value));
        };
        let set = &audio.set;
        let went_well = self.with(|plugin| unsafe { plugin.process(raw, set, &mut told) }).unwrap_or(false);
        // A number that is none would spoil every filter after it.
        for port in 0..self.kind.about.outputs.len() {
            let sound = unsafe { std::slice::from_raw_parts_mut(*raw.outputs.add(port), raw.frames as usize * 2) };
            if !sound.iter().sum::<f32>().is_finite() {
                sound.fill(0.0);
            }
        }
        went_well
    }
}

impl Drop for Live {
    fn drop(&mut self) {
        let plugin = std::mem::replace(&mut self.plugin, Err(String::new()));
        match &plugin {
            // What is left of it stays in memory.
            Ok(its) if self.crashed.load(Relaxed) => {
                its.take_window_away();
                std::mem::forget(plugin);
            }
            _ => _ = guarded(|| drop(plugin)),
        }
    }
}

/// A pointer that is handed to the main thread and back.
struct Handed<T>(T);
unsafe impl<T> Send for Handed<T> {}

impl<T> Handed<T> {
    /// A closure that calls this takes all of it along, and not the pointer inside.
    fn get(self) -> T {
        self.0
    }
}

unsafe extern "C" fn make_none() -> *mut c_void {
    std::ptr::null_mut()
}

unsafe extern "C" fn create(table: &'static ModuleTable) -> *mut c_void {
    let Some(kind) = kind(table) else { return std::ptr::null_mut() };
    let main = Main::of_this_thread();
    let its = main.clone();
    let made = main.ask(move || {
        let live = Box::into_raw(Box::new(Live::new(kind, its)));
        ALL.with_borrow_mut(|all| all.push(live));
        Handed(live)
    });
    made.map_or(std::ptr::null_mut(), |live| live.get().cast())
}

/// It always goes well: a plugin that does not start is a module that has failed, and the
/// rest of the project plays.
unsafe extern "C" fn activate(live: *mut c_void, rate: f64, max_frames: u32) -> i32 {
    let live = live.cast::<Live>();
    unsafe { (*(*live).audio.get()).echo_frames = (rate * ECHO_SECONDS) as u32 };
    let handed = Handed(live);
    unsafe { (*live).main.clone() }.ask(move || unsafe { (*handed.get()).start(rate, max_frames) });
    0
}

unsafe extern "C" fn process(live: *mut c_void, raw: *const RawProcess) -> i32 {
    !unsafe { (*live.cast::<Live>()).process(&*raw) } as i32
}

unsafe extern "C" fn destroy(live: *mut c_void) {
    let live = live.cast::<Live>();
    let handed = Handed(live);
    unsafe { (*live).main.clone() }.tell(move || {
        let live = handed.get();
        ALL.with_borrow_mut(|all| all.retain(|other| !std::ptr::eq(*other, live)));
        drop(unsafe { Box::from_raw(live) });
    });
}

unsafe extern "C" fn latency(live: *mut c_void) -> u32 {
    unsafe { (*live.cast::<Live>()).late.load(Relaxed) }
}

unsafe extern "C" fn save(live: *mut c_void, to: *mut c_void, take: Take) -> i32 {
    match unsafe { (*live.cast::<Live>()).save() } {
        Some(kept) => {
            unsafe { take(to, kept.as_ptr(), kept.len()) };
            0
        }
        None => 1,
    }
}

/// A state is loaded where the plugin is made, which for a render is not the main thread.
unsafe extern "C" fn load(live: *mut c_void, bytes: *const u8, len: usize) -> i32 {
    let live = live.cast::<Live>();
    let kept = unsafe { std::slice::from_raw_parts(bytes, len) }.to_vec();
    let handed = Handed(live);
    let done = unsafe { (*live).main.clone() }.ask(move || unsafe { (*handed.get()).load(&kept) });
    !done.unwrap_or(false) as i32
}
