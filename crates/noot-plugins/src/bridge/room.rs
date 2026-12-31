//! The memory that the program and the process of a plugin both see, and how each of the two
//! wakes the other.
//!
//! Two Linux programs sleep on a number in that memory. A program for Windows cannot: it and
//! the Linux program send each other a byte through a pipe, and the memory is a file that
//! both open by its name.

use super::*;
use noot_module_api::{Event, RawNotes, Scale, Song};
#[cfg(windows)]
use std::ffi::c_void;
use std::fs::{File, OpenOptions};
#[cfg(target_os = "linux")]
use std::os::fd::{AsFd, AsRawFd, FromRawFd, OwnedFd};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicU32, Ordering::*};
use std::time::Instant;

/// The longest chunk there can be.
const MOST_FRAMES: usize = 1024;
const MOST_EVENTS: usize = 1024;

/// How long the program waits for a chunk. A plugin that takes longer counts as crashed.
#[cfg(target_os = "linux")]
const PATIENCE: Duration = Duration::from_secs(2);

/// The name of the thread that plays the sound in the process of a plugin.
pub const AUDIO_THREAD: &str = "noot-sound";

/// What the plugin has to say to the main thread, beside its answers.
#[derive(Default)]
#[repr(C)]
pub struct News {
    pub look_at_values: AtomicBool,
    pub keep: AtomicBool,
    pub restart: AtomicBool,
    pub window: AtomicBool,
}

/// After this come the parameters that are set, those that the plugin has moved, and the sound
/// of each input and each output.
#[repr(C)]
struct Room {
    news: News,
    /// The number of the chunk that is to be played, and of the last one that was.
    asked: AtomicU32,
    done: AtomicU32,
    /// How that one went: `WELL`, `BADLY` or `CRASHED`.
    went: u32,
    frames: u32,
    set: u32,
    told: u32,
    notes: u32,
    sent: u32,
    /// 0 if the program takes no notes from the plugin.
    takes_sent: u32,
    has_song: u32,
    song: Song,
    scale: Scale,
    events: [Event; MOST_EVENTS],
    sent_events: [Event; MOST_EVENTS],
}

/// A parameter and where it is.
#[derive(Clone, Copy)]
#[repr(C)]
struct Moved(u32, f32);

/// The room is the same in a program for 64 bits and in one for 32 bits: one of each can
/// share it.
const _: () = assert!(size_of::<Room>() == 65640 && size_of::<Moved>() == 8);

const WELL: u32 = 0;
const BADLY: u32 = 1;
const CRASHED: u32 = 2;

/// The names of what a program for Linux and one for Windows share, in a folder that the
/// Linux program makes: two pipes for what the main thread asks and is answered, two for the
/// bytes that wake the audio threads, and the memory.
pub const ASKS: &str = "asks";
pub const ANSWERS: &str = "answers";
const ASKED: &str = "asked";
const DONE: &str = "done";
const ROOM: &str = "room";

/// How one side wakes the other.
enum Wakes {
    /// Both sleep on a number in the room.
    #[cfg(target_os = "linux")]
    Number,
    /// A byte through `theirs` wakes the other side, and this side sleeps until one comes
    /// through `mine`.
    Pipes { theirs: File, mine: File },
}

pub struct Shared {
    /// The memory itself, for the other process, where it is handed over and not named.
    #[cfg(target_os = "linux")]
    fd: OwnedFd,
    start: *mut u8,
    params: usize,
    inputs: usize,
    outputs: usize,
    wakes: Wakes,
}

unsafe impl Send for Shared {}
unsafe impl Sync for Shared {}

/// Ends this process, with no word to the plugin in it, which has crashed.
#[cfg(target_os = "linux")]
pub fn end_at_once() -> ! {
    unsafe { libc::_exit(1) }
}

#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreateFileMappingW(
        file: *mut c_void,
        security: *const c_void,
        protect: u32,
        high: u32,
        low: u32,
        name: *const u16,
    ) -> *mut c_void;
    fn MapViewOfFile(mapping: *mut c_void, access: u32, high: u32, low: u32, bytes: usize) -> *mut c_void;
    fn GetCurrentProcess() -> *mut c_void;
    fn TerminateProcess(process: *mut c_void, code: u32) -> i32;
}

/// Ends this process, with no word to the plugin in it, which has crashed.
#[cfg(windows)]
pub fn end_at_once() -> ! {
    end_with(1)
}

/// Ends this process with this code, with no word to the plugin in it.
#[cfg(windows)]
pub fn end_with(code: u8) -> ! {
    unsafe { TerminateProcess(GetCurrentProcess(), code.into()) };
    std::process::abort()
}

/// The file as memory that the other process sees too.
#[cfg(target_os = "linux")]
fn mapped(file: &impl AsRawFd, length: usize) -> std::io::Result<*mut u8> {
    let access = libc::PROT_READ | libc::PROT_WRITE;
    let start = unsafe { libc::mmap(null_mut(), length, access, libc::MAP_SHARED, file.as_raw_fd(), 0) };
    if start == libc::MAP_FAILED {
        return Err(std::io::Error::last_os_error());
    }
    Ok(start.cast())
}

/// The file as memory that the other process sees too.
#[cfg(windows)]
fn mapped(file: &File, length: usize) -> std::io::Result<*mut u8> {
    use std::os::windows::io::AsRawHandle;
    const READ_AND_WRITE: u32 = 4;
    const ALL_OF_IT: u32 = 0xf001f;
    // The program made the file as long as the room is. One that is shorter is not its file.
    if file.metadata()?.len() < length as u64 {
        return Err(std::io::Error::other("the shared memory is too short"));
    }
    let mapping = unsafe { CreateFileMappingW(file.as_raw_handle(), null(), READ_AND_WRITE, 0, 0, null()) };
    let start = if mapping.is_null() { null_mut() } else { unsafe { MapViewOfFile(mapping, ALL_OF_IT, 0, 0, length) } };
    if start.is_null() {
        return Err(std::io::Error::last_os_error());
    }
    Ok(start.cast())
}

/// Takes over what the program gave to this process as its input and its output, and puts
/// something harmless in their place: a plugin may write there.
#[cfg(target_os = "linux")]
pub fn taken_over(about: &About) -> std::io::Result<(Line, Shared)> {
    unsafe {
        // It ends with the thread that started it.
        libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
        let (socket, memory) =
            (std::io::stdin().as_fd().try_clone_to_owned()?, std::io::stdout().as_fd().try_clone_to_owned()?);
        let nothing = File::open("/dev/null")?;
        libc::dup2(nothing.as_raw_fd(), 0);
        libc::dup2(2, 1);
        let line = Line { to: socket.try_clone()?.into(), from: socket.into() };
        Ok((line, Shared::of(memory, about, Wakes::Number)?))
    }
}

/// A folder with the pipes and the memory in it, which a program for Windows can open by
/// their names. Only the Linux program makes one. It is taken away once the other process
/// has opened what is in it: both have it for as long as they run.
#[cfg(target_os = "linux")]
pub struct Folder(pub PathBuf);

#[cfg(target_os = "linux")]
impl Folder {
    pub fn new() -> std::io::Result<Self> {
        use std::os::unix::fs::DirBuilderExt;
        static COUNT: AtomicU32 = AtomicU32::new(0);
        // Memory, where there is a folder for that: the sound must not go to a disk.
        let memory = Path::new("/dev/shm");
        let place = if memory.is_dir() { memory.into() } else { std::env::temp_dir() };
        // No name is the start of another name: a process is found by the name it was told.
        let name = format!("noot-plugin-{}-{}-pipes", std::process::id(), COUNT.fetch_add(1, Relaxed));
        let folder = Self(place.join(name));
        std::fs::DirBuilder::new().mode(0o700).create(&folder.0)?;
        Ok(folder)
    }

    /// The side of the program: it makes what is in the folder.
    pub fn made(&self, about: &About) -> std::io::Result<(Line, Shared)> {
        use std::os::unix::fs::OpenOptionsExt;
        // Each pipe is open for both ways here: so it opens at once, and a write does not
        // fail while the other process has not opened it yet.
        let pipe = |name: &str| {
            let path = self.0.join(name);
            let c_path = std::ffi::CString::new(path.as_os_str().as_encoded_bytes())?;
            if unsafe { libc::mkfifo(c_path.as_ptr(), 0o600) } != 0 {
                return Err(std::io::Error::last_os_error());
            }
            OpenOptions::new().read(true).write(true).custom_flags(libc::O_NONBLOCK).open(path)
        };
        let line = Line { to: pipe(ASKS)?, from: pipe(ANSWERS)? };
        let wakes = Wakes::Pipes { theirs: pipe(ASKED)?, mine: pipe(DONE)? };
        let memory = OpenOptions::new().read(true).write(true).create_new(true).mode(0o600).open(self.0.join(ROOM))?;
        Ok((line, Shared::of(memory.into(), about, wakes)?))
    }
}

#[cfg(target_os = "linux")]
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A process, held so that a signal reaches it and not another process that got its number
/// later.
#[cfg(target_os = "linux")]
pub struct Held {
    pub process: i32,
    held: OwnedFd,
}

/// The processes that were started with this option and this folder. The program `wine` of a
/// newer Wine is not the host of the plugin: it starts the host as a process that is no
/// child of this program, and waits for it. That host is known by the folder it was told.
#[cfg(target_os = "linux")]
pub fn started_with(option: &str, folder: &Path) -> Vec<Held> {
    let has = |process: i32| {
        let line = std::fs::read(format!("/proc/{process}/cmdline")).unwrap_or_default();
        let within = |word: &[u8]| line.windows(word.len()).any(|part| part == word);
        within(option.as_bytes()) && within(folder.as_os_str().as_encoded_bytes())
    };
    let all = std::fs::read_dir("/proc").into_iter().flatten().flatten();
    let processes = all.filter_map(|entry| entry.file_name().to_str()?.parse::<i32>().ok());
    let hold = |process: i32| {
        let held = unsafe { libc::syscall(libc::SYS_pidfd_open, process, 0) };
        let held = (held >= 0).then(|| unsafe { OwnedFd::from_raw_fd(held as i32) })?;
        // The process that is held now can be another one than the process that was looked at.
        has(process).then_some(Held { process, held })
    };
    processes.filter(|process| has(*process)).filter_map(hold).collect()
}

#[cfg(target_os = "linux")]
impl Held {
    pub fn end(&self) {
        let nothing = null::<libc::siginfo_t>();
        unsafe { libc::syscall(libc::SYS_pidfd_send_signal, self.held.as_raw_fd(), libc::SIGKILL, nothing, 0) };
    }

    /// The system's number for its thread of this name.
    pub fn thread(&self, name: &str) -> Option<i32> {
        let threads = std::fs::read_dir(format!("/proc/{}/task", self.process)).ok()?.flatten();
        let named = |thread: &std::fs::DirEntry| {
            std::fs::read_to_string(thread.path().join("comm")).is_ok_and(|its| its.trim_end() == name)
        };
        threads.filter(named).find_map(|thread| thread.file_name().to_str()?.parse().ok())
    }
}

/// The side of the other process: it opens what the program made in the folder.
pub fn opened(folder: &Path, about: &About) -> std::io::Result<Shared> {
    let memory = OpenOptions::new().read(true).write(true).open(folder.join(ROOM))?;
    let wakes = Wakes::Pipes {
        theirs: OpenOptions::new().write(true).open(folder.join(DONE))?,
        mine: File::open(folder.join(ASKED))?,
    };
    #[cfg(target_os = "linux")]
    return Shared::of(memory.into(), about, wakes);
    #[cfg(windows)]
    {
        let mut shared = Shared::not_mapped(about, wakes);
        shared.start = mapped(&memory, shared.length())?;
        Ok(shared)
    }
}

#[cfg(target_os = "linux")]
fn wait(on: &AtomicU32, while_it_is: u32, longest: Duration) {
    let time = libc::timespec { tv_sec: longest.as_secs() as _, tv_nsec: longest.subsec_nanos() as _ };
    unsafe { libc::syscall(libc::SYS_futex, on.as_ptr(), libc::FUTEX_WAIT, while_it_is, &time) };
}

#[cfg(target_os = "linux")]
fn wake(those_on: &AtomicU32) {
    unsafe { libc::syscall(libc::SYS_futex, those_on.as_ptr(), libc::FUTEX_WAKE, i32::MAX) };
}

fn send_a_byte(mut pipe: &File) {
    use std::io::Write;
    let _ = pipe.write(&[1]);
}

/// Sleeps until a byte comes through the pipe, and takes it. False if the pipe has ended:
/// whoever wrote to it has gone.
#[cfg(target_os = "linux")]
fn wait_for_a_byte(mut pipe: &File, longest: Duration) -> bool {
    use std::io::Read;
    let mut waits = libc::pollfd { fd: pipe.as_raw_fd(), events: libc::POLLIN, revents: 0 };
    let came = unsafe { libc::poll(&mut waits, 1, longest.as_millis().max(1) as i32) } > 0;
    !(came && matches!(pipe.read(&mut [0]), Ok(0)))
}

/// Sleeps until a byte comes through the pipe, and takes it. False if the pipe has ended:
/// whoever wrote to it has gone. There is no end to how long it sleeps.
#[cfg(windows)]
fn wait_for_a_byte(mut pipe: &File, _: Duration) -> bool {
    use std::io::Read;
    matches!(pipe.read(&mut [0]), Ok(1))
}

impl Shared {
    #[cfg(target_os = "linux")]
    pub fn new(about: &About) -> std::io::Result<Self> {
        let fd = unsafe { libc::memfd_create(c"noot plugin".as_ptr(), libc::MFD_CLOEXEC) };
        if fd < 0 {
            return Err(std::io::Error::last_os_error());
        }
        Self::of(unsafe { OwnedFd::from_raw_fd(fd) }, about, Wakes::Number)
    }

    #[cfg(windows)]
    fn not_mapped(about: &About, wakes: Wakes) -> Self {
        let (params, inputs, outputs) = (about.settings.len(), about.inputs.len(), about.outputs.len());
        Self { start: null_mut(), params, inputs, outputs, wakes }
    }

    #[cfg(target_os = "linux")]
    fn of(fd: OwnedFd, about: &About, wakes: Wakes) -> std::io::Result<Self> {
        let (params, inputs, outputs) = (about.settings.len(), about.inputs.len(), about.outputs.len());
        let mut shared = Self { fd, start: null_mut(), params, inputs, outputs, wakes };
        // A new file of this length is all zeros, and one that has it stays as it is.
        let length = shared.length();
        if unsafe { libc::ftruncate(shared.fd.as_raw_fd(), length as _) } != 0 {
            return Err(std::io::Error::last_os_error());
        }
        shared.start = mapped(&shared.fd, length)?;
        Ok(shared)
    }

    /// Another handle of the same memory, for the other process.
    #[cfg(target_os = "linux")]
    pub fn file(&self) -> std::io::Result<OwnedFd> {
        self.fd.try_clone()
    }

    /// Wakes the other side, which sleeps on this number.
    fn wake(&self, _those_on: &AtomicU32) {
        match &self.wakes {
            #[cfg(target_os = "linux")]
            Wakes::Number => wake(_those_on),
            Wakes::Pipes { theirs, .. } => send_a_byte(theirs),
        }
    }

    /// Sleeps until the other side has changed this number, or for this long. False if the
    /// other side has gone for sure.
    fn wait(&self, _on: &AtomicU32, _while_it_is: u32, longest: Duration) -> bool {
        match &self.wakes {
            #[cfg(target_os = "linux")]
            Wakes::Number => {
                wait(_on, _while_it_is, longest);
                true
            }
            Wakes::Pipes { mine, .. } => wait_for_a_byte(mine, longest),
        }
    }

    fn length(&self) -> usize {
        self.sound_at(self.inputs + self.outputs)
    }

    /// Where the sound of a port starts. The outputs come after the inputs.
    fn sound_at(&self, port: usize) -> usize {
        size_of::<Room>() + 2 * self.params * size_of::<Moved>() + port * 2 * MOST_FRAMES * size_of::<f32>()
    }

    fn sound(&self, port: usize) -> *mut f32 {
        unsafe { self.start.add(self.sound_at(port)).cast() }
    }

    fn room(&self) -> *mut Room {
        self.start.cast()
    }

    /// The parameters that are set, or those that were moved.
    fn moves(&self, told: bool) -> *mut Moved {
        unsafe { self.start.add(size_of::<Room>()).cast::<Moved>().add(if told { self.params } else { 0 }) }
    }

    pub fn news(&self) -> &News {
        unsafe { &(*self.room()).news }
    }

    /// Has nobody wait for a chunk any more.
    #[cfg(target_os = "linux")]
    pub fn give_up(&self) {
        let room = self.room();
        unsafe {
            (*room).went = CRASHED;
            (*room).done.store((*room).asked.load(Acquire), Release);
            match &self.wakes {
                Wakes::Number => wake(&(*room).done),
                // The audio thread of the program sleeps on its own pipe.
                Wakes::Pipes { mine, .. } => send_a_byte(mine),
            }
        }
    }

    /// Has the other process play a chunk, for the audio thread of the program. None if it
    /// crashed or took too long, and otherwise whether the plugin says that it went well.
    #[cfg(target_os = "linux")]
    pub unsafe fn hand_over(
        &self,
        raw: &RawProcess,
        set: &[(usize, f32)],
        told: &mut dyn FnMut(usize, f32),
    ) -> Option<bool> {
        let (room, frames) = (self.room(), raw.frames as usize);
        assert!(frames <= MOST_FRAMES);
        let sound = frames * 2;
        unsafe {
            let notes = (raw.n_events as usize).min(MOST_EVENTS);
            (*room).frames = raw.frames;
            (*room).notes = notes as u32;
            (&raw mut (*room).events).cast::<Event>().copy_from_nonoverlapping(raw.events, notes);
            (*room).set = set.len() as u32;
            for (at, (param, value)) in set.iter().enumerate() {
                self.moves(false).add(at).write(Moved(*param as u32, *value));
            }
            (*room).takes_sent = !raw.sent.is_null() as u32;
            (*room).has_song = !raw.song.is_null() as u32;
            if let Some(song) = raw.song.as_ref() {
                (*room).song = *song;
            }
            (*room).scale = raw.scale.as_ref().copied().unwrap_or(Scale { notes: 0xfff, a: 440.0 });
            for port in 0..self.inputs {
                self.sound(port).copy_from_nonoverlapping(*raw.inputs.add(port), sound);
            }
            let (asked, done) = (&(*room).asked, &(*room).done);
            let chunk = asked.load(Relaxed).wrapping_add(1);
            asked.store(chunk, Release);
            self.wake(asked);
            let start = Instant::now();
            loop {
                let last = done.load(Acquire);
                if last == chunk {
                    break;
                }
                let left = PATIENCE.checked_sub(start.elapsed())?;
                self.wait(done, last, left);
            }
            if (*room).went == CRASHED {
                return None;
            }
            for port in 0..self.outputs {
                (*raw.outputs.add(port)).copy_from_nonoverlapping(self.sound(self.inputs + port), sound);
            }
            for at in 0..((*room).told as usize).min(self.params) {
                let Moved(param, value) = self.moves(true).add(at).read();
                if (param as usize) < self.params {
                    told(param as usize, value);
                }
            }
            if let Some(sent) = raw.sent.as_mut() {
                let count = (*room).sent.min(sent.room - sent.count);
                let events = (&raw const (*room).sent_events).cast::<Event>();
                sent.events.add(sent.count as usize).copy_from_nonoverlapping(events, count as usize);
                sent.count += count;
            }
            Some((*room).went == WELL)
        }
    }

    /// Starts the audio thread of the other process.
    pub fn serve(&'static self, plugin: &'static dyn Plugin) {
        let plugin = Handed(plugin);
        let play = move || {
            let plugin = plugin.get();
            let _ = noot_io::rt::promote() || noot_io::rt::promote_through_realtimekit(noot_io::rt::thread_id());
            noot_io::rt::denormals_off();
            let room = self.room();
            let (asked, done) = unsafe { (&(*room).asked, &(*room).done) };
            let inputs: Vec<*const f32> = (0..self.inputs).map(|port| self.sound(port).cast_const()).collect();
            let outputs: Vec<*mut f32> = (0..self.outputs).map(|port| self.sound(self.inputs + port)).collect();
            let mut set = Vec::with_capacity(self.params);
            loop {
                let last = done.load(Acquire);
                let chunk = asked.load(Acquire);
                if chunk == last {
                    // With no program there is nobody to play for.
                    if !self.wait(asked, last, Duration::from_secs(1)) {
                        end_at_once();
                    }
                    continue;
                }
                let went_well = guarded(|| unsafe { self.play(plugin, &inputs, &outputs, &mut set) });
                let went = went_well.map_or(CRASHED, |well| if well { WELL } else { BADLY });
                unsafe { (*room).went = went };
                done.store(chunk, Release);
                self.wake(done);
                if went == CRASHED {
                    end_at_once();
                }
            }
        };
        // By this name the program finds the thread, where it has to ask for its priority.
        std::thread::Builder::new().name(AUDIO_THREAD.into()).spawn(play).expect("a thread can be started");
    }

    /// Plays the chunk that is in the room.
    unsafe fn play(
        &self,
        plugin: &dyn Plugin,
        inputs: &[*const f32],
        outputs: &[*mut f32],
        set: &mut Vec<(usize, f32)>,
    ) -> bool {
        let room = self.room();
        unsafe {
            let frames = (*room).frames;
            for output in outputs {
                output.write_bytes(0, frames as usize * 2);
            }
            set.clear();
            for at in 0..(*room).set as usize {
                let Moved(param, value) = self.moves(false).add(at).read();
                set.push((param as usize, value));
            }
            let events = (&raw mut (*room).sent_events).cast::<Event>();
            let mut sent = RawNotes { events, room: MOST_EVENTS as u32, count: 0 };
            let raw = RawProcess {
                frames,
                n_events: (*room).notes,
                inputs: inputs.as_ptr(),
                outputs: outputs.as_ptr(),
                events: (&raw const (*room).events).cast(),
                sent: if (*room).takes_sent != 0 { &mut sent } else { null_mut() },
                song: if (*room).has_song != 0 { &(*room).song } else { null() },
                scale: &(*room).scale,
                ..std::mem::zeroed()
            };
            // Each parameter is told once, with where it is at the end.
            let mut moved = 0;
            let mut told = |param: usize, value: f32| {
                let known = (0..moved).find(|at| (*self.moves(true).add(*at)).0 == param as u32);
                let at = known.unwrap_or(moved);
                self.moves(true).add(at).write(Moved(param as u32, value));
                moved = moved.max(at + 1);
            };
            let went_well = plugin.process(&raw, set, &mut told);
            (*room).told = moved as u32;
            (*room).sent = sent.count;
            went_well
        }
    }
}

#[cfg(target_os = "linux")]
impl Drop for Shared {
    fn drop(&mut self) {
        unsafe { libc::munmap(self.start.cast(), self.length()) };
    }
}
