//! The memory that the program and the process of a plugin both see.

use super::*;
use noot_module_api::{Event, RawNotes, Scale, Song};
use std::fs::File;
use std::os::fd::{AsFd, FromRawFd};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicU32, Ordering::*};
use std::time::Instant;

/// The longest chunk there can be.
const MOST_FRAMES: usize = 1024;
const MOST_EVENTS: usize = 1024;

/// How long the program waits for a chunk. A plugin that takes longer counts as crashed.
const PATIENCE: Duration = Duration::from_secs(2);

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

type Moved = (u32, f32);

const WELL: u32 = 0;
const BADLY: u32 = 1;
const CRASHED: u32 = 2;

pub struct Shared {
    fd: OwnedFd,
    start: *mut u8,
    params: usize,
    inputs: usize,
    outputs: usize,
}

unsafe impl Send for Shared {}
unsafe impl Sync for Shared {}

/// Ends this process, with no word to the plugin in it, which has crashed.
pub fn end_at_once() -> ! {
    unsafe { libc::_exit(1) }
}

/// Takes over what the program gave to this process as its input and its output, and puts
/// something harmless in their place: a plugin may write there.
pub fn taken_over(about: &About) -> std::io::Result<(UnixStream, Shared)> {
    unsafe {
        // It ends with the thread that started it.
        libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
        let (socket, memory) =
            (std::io::stdin().as_fd().try_clone_to_owned()?, std::io::stdout().as_fd().try_clone_to_owned()?);
        let nothing = File::open("/dev/null")?;
        libc::dup2(nothing.as_raw_fd(), 0);
        libc::dup2(2, 1);
        Ok((UnixStream::from(socket), Shared::of(memory, about)?))
    }
}

fn wait(on: &AtomicU32, while_it_is: u32, longest: Duration) {
    let time = libc::timespec { tv_sec: longest.as_secs() as _, tv_nsec: longest.subsec_nanos() as _ };
    unsafe { libc::syscall(libc::SYS_futex, on.as_ptr(), libc::FUTEX_WAIT, while_it_is, &time) };
}

fn wake(those_on: &AtomicU32) {
    unsafe { libc::syscall(libc::SYS_futex, those_on.as_ptr(), libc::FUTEX_WAKE, i32::MAX) };
}

impl Shared {
    pub fn new(about: &About) -> std::io::Result<Self> {
        let fd = unsafe { libc::memfd_create(c"noot plugin".as_ptr(), libc::MFD_CLOEXEC) };
        if fd < 0 {
            return Err(std::io::Error::last_os_error());
        }
        Self::of(unsafe { OwnedFd::from_raw_fd(fd) }, about)
    }

    fn of(fd: OwnedFd, about: &About) -> std::io::Result<Self> {
        let (params, inputs, outputs) = (about.settings.len(), about.inputs.len(), about.outputs.len());
        let mut shared = Self { fd, start: null_mut(), params, inputs, outputs };
        // A new file of this length is all zeros, and one that has it stays as it is.
        let length = shared.length();
        if unsafe { libc::ftruncate(shared.fd.as_raw_fd(), length as _) } != 0 {
            return Err(std::io::Error::last_os_error());
        }
        let access = libc::PROT_READ | libc::PROT_WRITE;
        let start = unsafe { libc::mmap(null_mut(), length, access, libc::MAP_SHARED, shared.fd.as_raw_fd(), 0) };
        if start == libc::MAP_FAILED {
            return Err(std::io::Error::last_os_error());
        }
        shared.start = start.cast();
        Ok(shared)
    }

    /// Another handle of the same memory, for the other process.
    pub fn file(&self) -> std::io::Result<OwnedFd> {
        self.fd.try_clone()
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
    pub fn give_up(&self) {
        let room = self.room();
        unsafe {
            (*room).went = CRASHED;
            (*room).done.store((*room).asked.load(Acquire), Release);
            wake(&(*room).done);
        }
    }

    /// Has the other process play a chunk, for the audio thread of the program. None if it
    /// crashed or took too long, and otherwise whether the plugin says that it went well.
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
                self.moves(false).add(at).write((*param as u32, *value));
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
            wake(asked);
            let start = Instant::now();
            loop {
                let last = done.load(Acquire);
                if last == chunk {
                    break;
                }
                let left = PATIENCE.checked_sub(start.elapsed())?;
                wait(done, last, left);
            }
            if (*room).went == CRASHED {
                return None;
            }
            for port in 0..self.outputs {
                (*raw.outputs.add(port)).copy_from_nonoverlapping(self.sound(self.inputs + port), sound);
            }
            for at in 0..((*room).told as usize).min(self.params) {
                let (param, value) = self.moves(true).add(at).read();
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
        std::thread::spawn(move || {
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
                    wait(asked, last, Duration::from_secs(1));
                    continue;
                }
                let went_well = guarded(|| unsafe { self.play(plugin, &inputs, &outputs, &mut set) });
                let went = went_well.map_or(CRASHED, |well| if well { WELL } else { BADLY });
                unsafe { (*room).went = went };
                done.store(chunk, Release);
                wake(done);
                if went == CRASHED {
                    end_at_once();
                }
            }
        });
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
                let (param, value) = self.moves(false).add(at).read();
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
                self.moves(true).add(at).write((param as u32, value));
                moved = moved.max(at + 1);
            };
            let went_well = plugin.process(&raw, set, &mut told);
            (*room).told = moved as u32;
            (*room).sent = sent.count;
            went_well
        }
    }
}

impl Drop for Shared {
    fn drop(&mut self) {
        unsafe { libc::munmap(self.start.cast(), self.length()) };
    }
}
