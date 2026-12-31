//! A plugin in a process of its own: a program that does nothing but host that plugin.
//! Whatever the plugin does there, the program plays on.
//!
//! The sound and the notes of a chunk are in memory that both processes see (`Room`). The
//! audio thread of the program writes them, wakes the audio thread of the other process, and
//! sleeps until that one is done. All that is for the main thread goes to the other process
//! as a question and comes back as an answer. The window of the plugin belongs to the other
//! process.
//!
//! The other process is another run of this program, which is handed a socket and the
//! memory. Or it is a program for Windows that Wine runs (`wine`). Nothing can be handed to
//! that one: it opens pipes and a file by their names (`OPTION_OVER_PIPES`).
//!
//! The side of the program is for Linux only. The side of the other process is for Linux and
//! for Windows.

mod room;

use crate::{About, Asks, Handed, Plugin, guarded, plugin_of};
use noot_module_api::RawProcess;
use room::Shared;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::ffi::OsString;
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::RecvTimeoutError;
use std::time::Duration;
#[cfg(target_os = "linux")]
use std::{
    cell::{Cell, RefCell},
    collections::HashSet,
    os::fd::{AsRawFd, OwnedFd},
    os::unix::net::UnixStream,
    process::{Child, Command},
    sync::Mutex,
    time::Instant,
};

pub use room::AUDIO_THREAD;
#[cfg(target_os = "linux")]
pub(crate) use room::{Folder, started_with};

/// How long the other process may take to load the plugin, and to answer a question. After
/// that it counts as crashed.
#[cfg(target_os = "linux")]
const TO_LOAD: Duration = Duration::from_secs(30);
#[cfg(target_os = "linux")]
const TO_ANSWER: Duration = Duration::from_secs(10);
/// How long the other process may take to look at a plugin file, before it ends by itself.
const TO_DESCRIBE: Duration = Duration::from_secs(60);
/// How long the other process may take to end, once the program has gone.
const TO_END: Duration = Duration::from_secs(2);
/// How often the program looks whether the other process is still there, while it waits for it.
#[cfg(target_os = "linux")]
const LOOK: Duration = Duration::from_millis(50);

/// The kinds of modules whose plugins get a process of their own.
#[cfg(target_os = "linux")]
static APART: Mutex<Option<HashSet<String>>> = Mutex::new(None);
#[cfg(target_os = "linux")]
static PROGRAM: Mutex<Option<PathBuf>> = Mutex::new(None);
#[cfg(target_os = "linux")]
static BY_NAMES: AtomicBool = AtomicBool::new(false);

/// Has the plugins of these modules run in a process of their own from now on. It takes
/// effect when one is started.
#[cfg(target_os = "linux")]
pub fn run_apart(kinds: &[String]) {
    *APART.lock().unwrap() = Some(kinds.iter().cloned().collect());
}

/// Which program hosts a plugin when it is run with `OPTION`. It is this one unless told
/// otherwise, which the tests do.
#[cfg(target_os = "linux")]
pub fn set_host(program: &Path) {
    *PROGRAM.lock().unwrap() = Some(program.into());
}

/// Has the program reach a plugin in a process of its own through pipes and a file that have
/// names, as it reaches a program for Windows. The tests do this: so that way is tried where
/// there is no Wine. The host has to be one that takes `OPTION_OVER_PIPES`, which the program
/// itself does not.
#[cfg(target_os = "linux")]
pub fn reach_by_names(on: bool) {
    BY_NAMES.store(on, Relaxed);
}

#[cfg(target_os = "linux")]
pub(crate) fn is_apart(kind: &str) -> bool {
    APART.lock().unwrap().as_ref().is_some_and(|kinds| kinds.contains(kind))
}

/// On Windows no plugin has a process of its own.
#[cfg(windows)]
pub fn run_apart(_: &[String]) {}

#[cfg(windows)]
pub fn set_host(_: &Path) {}

#[cfg(windows)]
pub fn host(_: &Path, _: &str) -> Result<(), String> {
    Err(crate::LINUX_ONLY.into())
}

/// The option that has the program host a plugin.
pub const OPTION: &str = "--host-plugin";
/// The option that has a program host a plugin for a program that it reaches through pipes
/// and a file. After it come the folder that they are in, and the plugin file.
pub const OPTION_OVER_PIPES: &str = "--host-plugin-over";
/// The option that has a program write into a file what a plugin file holds. After it come
/// the plugin file and the file to write.
pub const OPTION_DESCRIBE: &str = "--describe-plugin";
/// The option that has a program do nothing: so Wine is up before it is needed.
pub const OPTION_NOTHING: &str = "--nothing";
/// What a program ends with that could not use a plugin file, and wrote down why.
pub const REFUSED: u8 = 3;

/// The way to the other process for the main thread.
pub struct Line {
    to: File,
    from: File,
}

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
fn say<T: Serialize>(mut to: impl Write, what: &T, bytes: &[u8]) -> std::io::Result<()> {
    let words = serde_json::to_vec(what)?;
    let lengths = [words.len() as u32, bytes.len() as u32].map(u32::to_le_bytes).concat();
    to.write_all(&[&lengths, &words[..], bytes].concat())
}

fn hear<T: DeserializeOwned>(mut from: impl Read) -> std::io::Result<(T, Vec<u8>)> {
    let mut lengths = [[0; 4]; 2];
    from.read_exact(lengths.as_flattened_mut())?;
    let [mut words, mut bytes] = lengths.map(|length| vec![0; u32::from_le_bytes(length) as usize]);
    from.read_exact(&mut words)?;
    from.read_exact(&mut bytes)?;
    Ok((serde_json::from_slice(&words)?, bytes))
}

/// One way of the line, for the program: it waits no longer than until `end`, and not for a
/// process that has ended. A pipe does not say by itself that nobody is at its other end.
#[cfg(target_os = "linux")]
struct Patient<'a> {
    file: &'a File,
    end: Instant,
    child: &'a RefCell<Child>,
}

#[cfg(target_os = "linux")]
impl Patient<'_> {
    /// Waits until there is something to read, or room to write.
    fn wait(&self, what_for: i16) -> std::io::Result<()> {
        loop {
            let left = self.end.checked_duration_since(Instant::now()).ok_or(std::io::ErrorKind::TimedOut)?;
            let mut waits = libc::pollfd { fd: self.file.as_raw_fd(), events: what_for, revents: 0 };
            if unsafe { libc::poll(&mut waits, 1, left.min(LOOK).as_millis() as i32 + 1) } > 0 {
                return Ok(());
            }
            if matches!(self.child.borrow_mut().try_wait(), Ok(Some(_))) {
                return Err(std::io::ErrorKind::BrokenPipe.into());
            }
        }
    }
}

#[cfg(target_os = "linux")]
impl Read for Patient<'_> {
    fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
        loop {
            self.wait(libc::POLLIN)?;
            match self.file.read(into) {
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
                read => return read,
            }
        }
    }
}

#[cfg(target_os = "linux")]
impl Write for Patient<'_> {
    fn write(&mut self, from: &[u8]) -> std::io::Result<usize> {
        loop {
            self.wait(libc::POLLOUT)?;
            match self.file.write(from) {
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
                written => return written,
            }
        }
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// The side of the program.
#[cfg(target_os = "linux")]
pub struct Bridged {
    child: RefCell<Child>,
    /// The folder that the other process was told, where it was told one. The folder is gone
    /// by now. The other process is still known by it.
    named: Option<PathBuf>,
    line: Line,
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

#[cfg(target_os = "linux")]
type InWords = (f32, Option<String>);

#[cfg(target_os = "linux")]
fn no_process(e: std::io::Error) -> String {
    format!("it got no process of its own: {e}")
}

#[cfg(target_os = "linux")]
impl Bridged {
    /// Another run of this program hosts the plugin.
    pub fn new(path: &Path, about: &About) -> Result<Self, String> {
        let program = PROGRAM.lock().unwrap().clone();
        // Not by its path: there can be a newer version there by now.
        let mut command = Command::new(program.unwrap_or("/proc/self/exe".into()));
        if BY_NAMES.load(Relaxed) {
            return Self::over_pipes(command, path, about);
        }
        let room = Shared::new(about).map_err(no_process)?;
        let (socket, theirs) = UnixStream::pair().map_err(no_process)?;
        socket.set_nonblocking(true).map_err(no_process)?;
        command.arg(OPTION).arg(path).arg(serde_json::to_string(about).expect("it can be written as JSON"));
        // The two things that it needs come as its input and its output.
        command.stdin(OwnedFd::from(theirs)).stdout(room.file().map_err(no_process)?);
        let child = command.spawn().map_err(no_process)?;
        drop(command);
        let socket = OwnedFd::from(socket);
        let line = Line { to: socket.try_clone().map_err(no_process)?.into(), from: socket.into() };
        Self::of(child, line, room, about, None)
    }

    /// A program that can be handed nothing hosts the plugin: one for Windows, which Wine
    /// runs. `host` starts it. It finds the pipes and the memory by their names.
    pub fn over_pipes(mut host: Command, path: &Path, about: &About) -> Result<Self, String> {
        let folder = room::Folder::new().map_err(no_process)?;
        let (line, room) = folder.made(about).map_err(no_process)?;
        host.arg(OPTION_OVER_PIPES).arg(&folder.0).arg(path);
        let child = host.spawn().map_err(|e| format!("{} did not start: {e}", host.get_program().display()))?;
        // The folder goes once the other process has opened what is in it, or has failed.
        Self::of(child, line, room, about, Some(folder.0.clone()))
    }

    /// A process that was told a folder is also told what the plugin is like: that is too
    /// long to say as a program for Windows is started.
    fn of(child: Child, line: Line, room: Shared, about: &About, named: Option<PathBuf>) -> Result<Self, String> {
        let tell = named.is_some();
        let plugin = Self {
            child: RefCell::new(child),
            named,
            line,
            room,
            dead: AtomicBool::new(false),
            started: AtomicBool::new(false),
            state: Cell::default(),
            values: RefCell::default(),
            texts: RefCell::new(vec![None; about.settings.len()]),
        };
        if tell {
            say(plugin.patient(&plugin.line.to, TO_LOAD), about, &[]).map_err(no_process)?;
        }
        let made = plugin.answer::<Result<State, String>>(TO_LOAD).ok_or("it crashed as it was made")?.0?;
        plugin.state.set(made);
        Ok(plugin)
    }

    fn patient<'a>(&'a self, file: &'a File, longest: Duration) -> Patient<'a> {
        Patient { file, end: Instant::now() + longest, child: &self.child }
    }

    fn answer<T: DeserializeOwned>(&self, longest: Duration) -> Option<(T, Vec<u8>)> {
        let heard = hear(self.patient(&self.line.from, longest)).ok();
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
        if say(self.patient(&self.line.to, TO_ANSWER), what, bytes).is_err() {
            self.end();
            return None;
        }
        self.answer(TO_ANSWER)
    }

    /// The processes that host the plugin beside the one that was started. With a newer
    /// Wine the program `wine` is not the host: it starts the host, and waits for it.
    fn hosts(&self) -> Vec<room::Held> {
        self.named.as_deref().map_or(Vec::new(), |folder| started_with(OPTION_OVER_PIPES, folder))
    }

    /// Ends the other process, if it has not ended by itself.
    fn end(&self) {
        self.dead.store(true, Relaxed);
        let mut child = self.child.borrow_mut();
        let _ = child.kill();
        let _ = child.wait();
        self.hosts().iter().for_each(room::Held::end);
        self.room.give_up();
    }
}

#[cfg(target_os = "linux")]
impl Plugin for Bridged {
    fn start(&self, rate: f64, max_frames: u32) -> Result<(), String> {
        let (started, _) = self
            .ask::<Result<State, String>>(&Ask::Start { rate, max_frames }, &[])
            .ok_or("it crashed as it was started")?;
        self.state.set(started?);
        self.started.store(true, Relaxed);
        self.values.borrow_mut().clear();
        // A program for Windows cannot ask Linux for the scheduling that its audio thread
        // needs. So the program asks for it.
        for host in self.hosts() {
            if let Some(thread) = host.thread(AUDIO_THREAD) {
                noot_io::rt::promote_thread_of(host.process, thread);
            }
        }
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

#[cfg(target_os = "linux")]
impl Drop for Bridged {
    fn drop(&mut self) {
        self.end();
    }
}

/// The side of the other process. It ends when the program does, or lets go of the plugin.
#[cfg(target_os = "linux")]
pub fn host(path: &Path, about: &str) -> Result<(), String> {
    let serve = || {
        let about: About = serde_json::from_str(about).map_err(|e| e.to_string())?;
        let (line, room) = room::taken_over(&about).map_err(|e| e.to_string())?;
        serve(path, about, line, room)
    };
    guarded(serve).unwrap_or_else(|| room::end_at_once())
}

/// The side of the other process, where it opens the pipes and the memory by their names.
fn host_over_pipes(folder: &Path, path: &Path) -> Result<(), String> {
    let serve = || {
        let gone = |e: std::io::Error| e.to_string();
        let to = std::fs::OpenOptions::new().write(true).open(folder.join(room::ANSWERS)).map_err(gone)?;
        let line = Line { to, from: File::open(folder.join(room::ASKS)).map_err(gone)? };
        let (about, _) = hear::<About>(&line.from).map_err(gone)?;
        let room = room::opened(folder, &about).map_err(gone)?;
        serve(path, about, line, room)
    };
    guarded(serve).unwrap_or_else(|| room::end_at_once())
}

/// What is there only where a program for Windows hosts a plugin for a Linux program.
#[cfg(windows)]
mod under_wine {
    use std::ffi::{CString, OsStr, OsString, c_char, c_void};
    use std::os::windows::ffi::OsStringExt;
    use std::path::PathBuf;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetErrorMode(mode: u32) -> u32;
    }

    #[link(name = "ole32")]
    unsafe extern "system" {
        fn OleInitialize(reserved: *mut c_void) -> i32;
    }

    /// Gives the name that a file of Linux has for a program for Windows.
    type Named = unsafe extern "C" fn(*const c_char) -> *mut u16;

    /// What only Wine has in this library of Windows. None where this is not Wine.
    fn of_wine() -> Option<Named> {
        let wine = libloading::os::windows::Library::open_already_loaded("kernel32.dll").ok()?;
        unsafe { wine.get::<Named>(b"wine_get_dos_file_name\0") }.ok().map(|named| *named)
    }

    /// A plugin that crashes ends this program without a word. A box that tells the user of
    /// the crash would wait for a click, and the program of the user would wait with it.
    pub fn prepare() {
        const NO_BOXES: u32 = 0x8003;
        unsafe { SetErrorMode(NO_BOXES) };
        // Plugins count on this for what is dragged and dropped, and for the clipboard.
        unsafe { OleInitialize(std::ptr::null_mut()) };
        // On Linux the window of a plugin floats, also where the window manager tiles.
        if of_wine().is_some() {
            noot_io::open_as_dialogs();
        }
    }

    /// The name that a file of Linux has for a program for Windows. Wine knows it, by which
    /// drives it has. Where this is not Wine, the name is one of Windows already.
    pub fn local(path: &OsStr) -> PathBuf {
        let asked = || unsafe {
            let named = of_wine()?;
            let name = named(CString::new(path.as_encoded_bytes()).ok()?.as_ptr());
            let length = (!name.is_null()).then(|| (0..).take_while(|at| *name.add(*at) != 0).count())?;
            Some(OsString::from_wide(std::slice::from_raw_parts(name, length)))
        };
        asked().unwrap_or_else(|| path.into()).into()
    }
}

#[cfg(not(windows))]
mod under_wine {
    pub fn prepare() {}

    pub fn local(path: &std::ffi::OsStr) -> std::path::PathBuf {
        path.into()
    }
}

/// What a program does that is there to host a plugin: `bin/host-plugin.rs`, which the tests
/// use, and which Wine runs as a program for Windows. The paths that it is given are those of
/// the program that started it.
pub fn as_host(args: &[OsString]) -> ExitCode {
    under_wine::prepare();
    let option = args.first().and_then(|option| option.to_str()).unwrap_or_default();
    let path = |at: usize| args.get(at).map(|path| under_wine::local(path));
    let code = |done: bool| if done { 0 } else { 1 };
    let code = match (option, path(1), path(2)) {
        #[cfg(target_os = "linux")]
        (OPTION, Some(plugin), Some(_)) => code(host(&plugin, &args[2].to_string_lossy()).is_ok()),
        (OPTION_OVER_PIPES, Some(folder), Some(plugin)) => code(host_over_pipes(&folder, &plugin).is_ok()),
        (OPTION_DESCRIBE, Some(plugin), Some(file)) => {
            // A file that stands still as it is loaded does so with nobody left to end it,
            // where the program has gone.
            std::thread::spawn(|| {
                std::thread::sleep(TO_DESCRIBE);
                room::end_at_once()
            });
            let found = crate::scan::describe(&plugin);
            let written = std::fs::write(file, found.as_ref().unwrap_or_else(|why| why));
            if found.is_ok() && written.is_ok() { 0 } else { REFUSED }
        }
        (OPTION_NOTHING, ..) => 0,
        _ => 1,
    };
    // A plugin for Windows can stand still or crash as it is taken out of the process. The
    // host does not take it out: it ends at once.
    #[cfg(windows)]
    room::end_with(code);
    #[cfg(not(windows))]
    ExitCode::from(code)
}

fn serve(path: &Path, about: About, line: Line, room: Shared) -> Result<(), String> {
    let Line { to, from } = line;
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
        Err(why) => return say(&to, &Err::<State, _>(why), &[]).map_err(gone),
    };
    say(&to, &Ok::<_, String>(state(plugin, false)), &[]).map_err(gone)?;
    let room: &'static Shared = Box::leak(Box::new(room));
    let news = room.news();
    // What the program asks is read on a thread of its own. So this one looks after the
    // plugin while nothing is asked, whatever the line is made of.
    let (send, asked) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        while let Ok(ask) = hear::<Ask>(&from) {
            if send.send(ask).is_err() {
                break;
            }
        }
        // The program has gone. This process ends by itself now, unless the plugin stands still.
        drop(send);
        std::thread::sleep(TO_END);
        room::end_at_once()
    });
    loop {
        // As often as the screen is drawn.
        let ask = match asked.recv_timeout(Duration::from_millis(16)) {
            Ok(ask) => Some(ask),
            Err(RecvTimeoutError::Timeout) => None,
            // The program has gone, or has let go of the plugin.
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        };
        if let Some((ask, bytes)) = ask {
            match ask {
                Ask::Start { rate, max_frames } => {
                    let started = plugin.start(rate, max_frames).map(|()| state(plugin, true));
                    if started.is_ok() {
                        room.serve(plugin);
                    }
                    say(&to, &started, &[])
                }
                Ask::Values => {
                    let values = (0..about.settings.len()).flat_map(|param| plugin.value(param).to_le_bytes());
                    say(&to, &(), &values.collect::<Vec<u8>>())
                }
                Ask::Text(param, value) => say(&to, &plugin.text(param, value), &[]),
                Ask::Save => {
                    let kept = plugin.save();
                    say(&to, &kept.is_some(), &kept.unwrap_or_default())
                }
                Ask::Load => say(&to, &plugin.load(&bytes), &[]),
                Ask::OpenWindow(title) => {
                    let opened = plugin.open_window(&title);
                    news.window.store(plugin.window_is_open(), Relaxed);
                    say(&to, &(opened, state(plugin, true)), &[])
                }
                Ask::CloseWindow => {
                    plugin.close_window();
                    news.window.store(false, Relaxed);
                    say(&to, &(), &[])
                }
            }
            .map_err(gone)?;
        }
        // A plugin for Windows counts on this for its timers and its window.
        #[cfg(windows)]
        noot_io::pump();
        let asks = plugin.idle();
        news.look_at_values.fetch_or(asks.look_at_values, Relaxed);
        news.keep.fetch_or(asks.keep, Relaxed);
        news.restart.fetch_or(asks.restart, Relaxed);
        news.window.store(plugin.window_is_open(), Relaxed);
        if asks.crashed {
            return Err("the plugin crashed".into());
        }
    }
}
