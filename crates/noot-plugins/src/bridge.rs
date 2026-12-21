//! A plugin in a process of its own: another run of the program, which does nothing but host
//! that plugin. Whatever the plugin does there, the program plays on.
//!
//! The sound and the notes of a chunk are in memory that both processes see (`Room`). The
//! audio thread of the program writes them, wakes the audio thread of the other process, and
//! sleeps until that one is done. All that is for the main thread goes through a socket as a
//! question and an answer. The window of the plugin belongs to the other process.

mod room;

use crate::{About, Asks, Handed, Plugin, guarded, plugin_of};
use noot_module_api::RawProcess;
use room::Shared;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::Duration;

/// How long the other process may take to load the plugin, and to answer a question. After
/// that it counts as crashed.
const TO_LOAD: Duration = Duration::from_secs(30);
const TO_ANSWER: Duration = Duration::from_secs(10);

/// The kinds of modules whose plugins get a process of their own.
static APART: Mutex<Option<HashSet<String>>> = Mutex::new(None);
static PROGRAM: Mutex<Option<PathBuf>> = Mutex::new(None);

/// Has the plugins of these modules run in a process of their own from now on. It takes
/// effect when one is started.
pub fn run_apart(kinds: &[String]) {
    *APART.lock().unwrap() = Some(kinds.iter().cloned().collect());
}

/// Which program hosts a plugin when it is run with `OPTION`. It is this one unless told
/// otherwise, which the tests do.
pub fn set_host(program: &Path) {
    *PROGRAM.lock().unwrap() = Some(program.into());
}

pub(crate) fn is_apart(kind: &str) -> bool {
    APART.lock().unwrap().as_ref().is_some_and(|kinds| kinds.contains(kind))
}

/// The option that has the program host a plugin.
pub const OPTION: &str = "--host-plugin";

#[derive(Serialize, Deserialize)]
enum Ask {
    Start { rate: f64, max_frames: u32 },
    Values,
    Text(usize, f32),
    Save,
    Load,
    OpenWindow(String),
    CloseWindow,
}

/// What the program wants to know of a plugin that is made, and again once it has started.
#[derive(Clone, Copy, Default, Serialize, Deserialize)]
struct State {
    latency: u32,
    keeps_without_saying: bool,
    has_window: bool,
}

/// A message: how long its two parts are, what it says, and bytes that go with it.
fn say<T: Serialize>(mut to: &UnixStream, what: &T, bytes: &[u8]) -> std::io::Result<()> {
    let words = serde_json::to_vec(what)?;
    let lengths = [words.len() as u32, bytes.len() as u32].map(u32::to_le_bytes).concat();
    to.write_all(&[&lengths, &words[..], bytes].concat())
}

fn hear<T: DeserializeOwned>(mut from: &UnixStream) -> std::io::Result<(T, Vec<u8>)> {
    let mut lengths = [[0; 4]; 2];
    from.read_exact(lengths.as_flattened_mut())?;
    let [mut words, mut bytes] = lengths.map(|length| vec![0; u32::from_le_bytes(length) as usize]);
    from.read_exact(&mut words)?;
    from.read_exact(&mut bytes)?;
    Ok((serde_json::from_slice(&words)?, bytes))
}

/// The side of the program.
pub struct Bridged {
    child: RefCell<Child>,
    socket: UnixStream,
    room: Shared,
    /// The other process has ended, or does not answer.
    dead: AtomicBool,
    /// The plugin has started there. One that refused is handed no sound: the audio thread
    /// would wait for an answer that does not come.
    started: AtomicBool,
    state: Cell<State>,
    /// Where the parameters are, until they have to be asked for again.
    values: RefCell<Vec<f32>>,
    /// The last value of each parameter that was asked for in words: the screen asks for the
    /// same ones each time it is drawn. All are forgotten when one has moved, as the words for
    /// one can depend on another.
    texts: RefCell<Vec<Option<InWords>>>,
}

type InWords = (f32, Option<String>);

impl Bridged {
    pub fn new(path: &Path, about: &About) -> Result<Self, String> {
        let words = |e: std::io::Error| format!("it got no process of its own: {e}");
        let room = Shared::new(about).map_err(words)?;
        let (socket, theirs) = UnixStream::pair().map_err(words)?;
        let program = PROGRAM.lock().unwrap().clone();
        // Not by its path: there can be a newer version there by now.
        let mut command = Command::new(program.unwrap_or("/proc/self/exe".into()));
        command.arg(OPTION).arg(path).arg(serde_json::to_string(about).expect("it can be written as JSON"));
        // The two things that it needs come as its input and its output.
        command.stdin(OwnedFd::from(theirs)).stdout(room.file().map_err(words)?);
        let child = RefCell::new(command.spawn().map_err(words)?);
        drop(command);
        let count = about.settings.len();
        let plugin = Self {
            child,
            socket,
            room,
            dead: AtomicBool::new(false),
            started: AtomicBool::new(false),
            state: Cell::default(),
            values: RefCell::default(),
            texts: RefCell::new(vec![None; count]),
        };
        plugin.socket.set_read_timeout(Some(TO_LOAD)).map_err(words)?;
        let made = plugin.answer::<Result<State, String>>().ok_or("it crashed as it was made")?.0?;
        plugin.state.set(made);
        plugin.socket.set_read_timeout(Some(TO_ANSWER)).map_err(words)?;
        Ok(plugin)
    }

    fn answer<T: DeserializeOwned>(&self) -> Option<(T, Vec<u8>)> {
        let heard = hear(&self.socket).ok();
        if heard.is_none() {
            self.end();
        }
        heard
    }

    /// Asks the other process something. None if it is not there any more.
    fn ask<T: DeserializeOwned>(&self, what: &Ask, bytes: &[u8]) -> Option<(T, Vec<u8>)> {
        if self.dead.load(Relaxed) {
            return None;
        }
        // If this fails, so does the answer.
        let _ = say(&self.socket, what, bytes);
        self.answer()
    }

    /// Ends the other process, if it has not ended by itself.
    fn end(&self) {
        self.dead.store(true, Relaxed);
        let mut child = self.child.borrow_mut();
        let _ = child.kill();
        let _ = child.wait();
        self.room.give_up();
    }
}

impl Plugin for Bridged {
    fn start(&self, rate: f64, max_frames: u32) -> Result<(), String> {
        let (started, _) = self
            .ask::<Result<State, String>>(&Ask::Start { rate, max_frames }, &[])
            .ok_or("it crashed as it was started")?;
        self.state.set(started?);
        self.started.store(true, Relaxed);
        self.values.borrow_mut().clear();
        Ok(())
    }

    fn latency(&self) -> u32 {
        self.state.get().latency
    }

    fn value(&self, param: usize) -> f32 {
        let mut values = self.values.borrow_mut();
        if values.is_empty()
            && let Some(((), bytes)) = self.ask(&Ask::Values, &[])
        {
            *values = bytes.as_chunks().0.iter().map(|bytes| f32::from_le_bytes(*bytes)).collect();
        }
        values.get(param).copied().unwrap_or(f32::NAN)
    }

    fn text(&self, param: usize, value: f32) -> Option<String> {
        let mut texts = self.texts.borrow_mut();
        if texts.get(param)?.as_ref().is_some_and(|(of, _)| *of != value) {
            texts.fill(None);
        }
        if texts[param].is_none() {
            texts[param] = Some((value, self.ask(&Ask::Text(param, value), &[])?.0));
        }
        texts[param].as_ref()?.1.clone()
    }

    fn save(&self) -> Option<Vec<u8>> {
        let (there, kept) = self.ask::<bool>(&Ask::Save, &[])?;
        there.then_some(kept)
    }

    fn load(&self, kept: &[u8]) -> bool {
        let done = self.ask(&Ask::Load, kept).is_some_and(|(done, _)| done);
        self.values.borrow_mut().clear();
        done
    }

    fn keeps_without_saying(&self) -> bool {
        self.state.get().keeps_without_saying
    }

    fn has_window(&self) -> bool {
        self.state.get().has_window
    }

    fn open_window(&self, title: &str) -> Result<(), String> {
        let answer = self.ask::<(Result<(), String>, State)>(&Ask::OpenWindow(title.into()), &[]);
        let ((opened, state), _) = answer.ok_or("it crashed as its window was opened")?;
        self.state.set(state);
        opened
    }

    fn close_window(&self) {
        self.ask::<()>(&Ask::CloseWindow, &[]);
    }

    /// The window goes with the process.
    fn take_window_away(&self) {
        self.end();
    }

    fn window_is_open(&self) -> bool {
        self.room.news().window.load(Relaxed)
    }

    fn idle(&self) -> Asks {
        let ended = matches!(self.child.borrow_mut().try_wait(), Ok(Some(_)));
        if ended && !self.dead.load(Relaxed) {
            self.end();
        }
        let news = self.room.news();
        let look_at_values = news.look_at_values.swap(false, Relaxed);
        if look_at_values {
            self.values.borrow_mut().clear();
        }
        Asks {
            look_at_values,
            keep: news.keep.swap(false, Relaxed),
            restart: news.restart.swap(false, Relaxed),
            crashed: self.dead.load(Relaxed),
        }
    }

    unsafe fn process(&self, raw: &RawProcess, set: &[(usize, f32)], told: &mut dyn FnMut(usize, f32)) -> bool {
        if self.dead.load(Relaxed) || !self.started.load(Relaxed) {
            return false;
        }
        let went_well = unsafe { self.room.hand_over(raw, set, told) };
        if went_well.is_none() {
            self.dead.store(true, Relaxed);
        }
        went_well == Some(true)
    }
}

impl Drop for Bridged {
    fn drop(&mut self) {
        self.end();
    }
}

/// The side of the other process. It ends when the program does, or lets go of the plugin.
pub fn host(path: &Path, about: &str) -> Result<(), String> {
    guarded(|| serve(path, about)).unwrap_or_else(|| room::end_at_once())
}

fn serve(path: &Path, about: &str) -> Result<(), String> {
    let about: About = serde_json::from_str(about).map_err(|e| e.to_string())?;
    let (socket, room) = room::taken_over(&about).map_err(|e| e.to_string())?;
    let plugin = plugin_of(path, &about);
    // How late it is can be asked only once it has started.
    let state = |plugin: &dyn Plugin, started: bool| State {
        latency: if started { plugin.latency() } else { 0 },
        keeps_without_saying: plugin.keeps_without_saying(),
        has_window: plugin.has_window(),
    };
    let gone = |e: std::io::Error| e.to_string();
    let plugin: &'static dyn Plugin = match plugin {
        Ok(plugin) => Box::leak(plugin),
        Err(why) => return say(&socket, &Err::<State, _>(why), &[]).map_err(gone),
    };
    say(&socket, &Ok::<_, String>(state(plugin, false)), &[]).map_err(gone)?;
    let room: &'static Shared = Box::leak(Box::new(room));
    let news = room.news();
    loop {
        let mut waits = libc::pollfd { fd: socket.as_raw_fd(), events: libc::POLLIN, revents: 0 };
        // As often as the screen is drawn.
        unsafe { libc::poll(&mut waits, 1, 16) };
        if waits.revents != 0 {
            let Ok((ask, bytes)) = hear::<Ask>(&socket) else { return Ok(()) };
            match ask {
                Ask::Start { rate, max_frames } => {
                    let started = plugin.start(rate, max_frames).map(|()| state(plugin, true));
                    if started.is_ok() {
                        room.serve(plugin);
                    }
                    say(&socket, &started, &[])
                }
                Ask::Values => {
                    let values = (0..about.settings.len()).flat_map(|param| plugin.value(param).to_le_bytes());
                    say(&socket, &(), &values.collect::<Vec<u8>>())
                }
                Ask::Text(param, value) => say(&socket, &plugin.text(param, value), &[]),
                Ask::Save => {
                    let kept = plugin.save();
                    say(&socket, &kept.is_some(), &kept.unwrap_or_default())
                }
                Ask::Load => say(&socket, &plugin.load(&bytes), &[]),
                Ask::OpenWindow(title) => {
                    let opened = plugin.open_window(&title);
                    news.window.store(plugin.window_is_open(), Relaxed);
                    say(&socket, &(opened, state(plugin, true)), &[])
                }
                Ask::CloseWindow => {
                    plugin.close_window();
                    news.window.store(false, Relaxed);
                    say(&socket, &(), &[])
                }
            }
            .map_err(gone)?;
        }
        let asks = plugin.idle();
        news.look_at_values.fetch_or(asks.look_at_values, Relaxed);
        news.keep.fetch_or(asks.keep, Relaxed);
        news.restart.fetch_or(asks.restart, Relaxed);
        news.window.store(plugin.window_is_open(), Relaxed);
        if asks.crashed {
            return Err("the plugin has crashed".into());
        }
    }
}
