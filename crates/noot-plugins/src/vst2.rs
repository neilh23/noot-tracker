//! VST2 plugins as modules. The format is older than VST3, and its kit is no longer given
//! out, so what a plugin and a host say to each other is written down here: only the part
//! that is used. A file is one plugin.
//!
//! A plugin has numbered parameters from 0 to 1, takes MIDI, and keeps what else it has in a
//! chunk of bytes that only it can read.

use crate::notes::{Notes, send_midi};
use crate::sound::Sides;
use crate::vst2_32::is_32_bit;
use crate::{About, Asks, Format, Plugin, Setting, library};
use noot_io::{PluginWindow, WindowEvent};
use noot_module_api::{Event, RawProcess, Song, group};
use std::cell::{Cell, OnceCell, RefCell, UnsafeCell};
use std::ffi::c_void;
use std::path::Path;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU32, AtomicU64, Ordering::*};

/// What an effect starts with: the letters `VstP`.
const MAGIC: i32 = i32::from_be_bytes(*b"VstP");
/// The function that a library makes its plugin with.
pub const ENTRY: &str = "VSTPluginMain";

// What the host asks of a plugin.
const OPEN: i32 = 0;
const CLOSE: i32 = 1;
const PARAM_LABEL: i32 = 6;
const PARAM_DISPLAY: i32 = 7;
const PARAM_NAME: i32 = 8;
const SAMPLE_RATE: i32 = 10;
const BLOCK_SIZE: i32 = 11;
const SWITCH: i32 = 12;
const EDIT_RECT: i32 = 13;
const EDIT_OPEN: i32 = 14;
const EDIT_CLOSE: i32 = 15;
const EDIT_IDLE: i32 = 19;
const GET_CHUNK: i32 = 23;
const SET_CHUNK: i32 = 24;
const EVENTS: i32 = 25;
const EFFECT_NAME: i32 = 45;
const VENDOR: i32 = 47;
const START: i32 = 71;
const STOP: i32 = 72;

// What a plugin asks of the host.
const AUTOMATE: i32 = 0;
const VERSION: i32 = 1;
const TIME: i32 = 7;
const PLUGIN_EVENTS: i32 = 8;
const IO_CHANGED: i32 = 13;
const SIZE_WINDOW: i32 = 15;
const GET_SAMPLE_RATE: i32 = 16;
const GET_BLOCK_SIZE: i32 = 17;
const PRODUCT: i32 = 33;
const UPDATE_DISPLAY: i32 = 42;
/// Of the bridge for 32-bit plugins: the user closed the window that it made.
const WINDOW_CLOSED: i32 = 1000;

const HAS_EDITOR: i32 = 1;
const CAN_REPLACING: i32 = 1 << 4;
const HAS_CHUNKS: i32 = 1 << 5;
const IS_SYNTH: i32 = 1 << 8;

// Which parts of the time are told.
const PLAYING: i32 = 1 << 1;
const BEAT_KNOWN: i32 = 1 << 9;
const TEMPO_KNOWN: i32 = 1 << 10;
const BAR_KNOWN: i32 = 1 << 11;
const SIGNATURE_KNOWN: i32 = 1 << 13;

/// The room for a text of a plugin. The format says 8 to 64, and many write more.
const TEXT: usize = 256;
const MOST_EVENTS: usize = 512;

pub type Dispatcher = unsafe extern "C" fn(*mut Effect, i32, i32, isize, *mut c_void, f32) -> isize;
pub type Callback = unsafe extern "C" fn(*mut Effect, i32, i32, isize, *mut c_void, f32) -> isize;
pub type Process = unsafe extern "C" fn(*mut Effect, *const *mut f32, *const *mut f32, i32);

/// A plugin, as the plugin lays it out.
#[repr(C)]
pub struct Effect {
    pub magic: i32,
    pub dispatcher: Dispatcher,
    pub process_adding: Option<Process>,
    pub set_parameter: unsafe extern "C" fn(*mut Effect, i32, f32),
    pub get_parameter: unsafe extern "C" fn(*mut Effect, i32) -> f32,
    pub programs: i32,
    pub params: i32,
    pub inputs: i32,
    pub outputs: i32,
    pub flags: i32,
    /// For the host: it has nothing else to know a plugin by when the plugin calls.
    pub host: usize,
    pub reserved: usize,
    pub initial_delay: i32,
    pub unused: [i32; 2],
    pub ratio: f32,
    pub object: *mut c_void,
    pub user: *mut c_void,
    pub id: i32,
    pub version: i32,
    pub process: Option<Process>,
    pub process_double: *const c_void,
    pub future: [u8; 56],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Midi {
    pub kind: i32,
    pub size: i32,
    pub offset: i32,
    pub flags: i32,
    pub note_length: i32,
    pub note_offset: i32,
    pub data: [u8; 4],
    pub detune: [u8; 4],
}

const NO_MIDI: Midi =
    Midi { kind: 1, size: 32, offset: 0, flags: 0, note_length: 0, note_offset: 0, data: [0; 4], detune: [0; 4] };

#[repr(C)]
pub struct Events {
    pub count: i32,
    pub reserved: isize,
    pub events: [*const Midi; MOST_EVENTS],
}

impl Events {
    pub fn none() -> Self {
        Self { count: 0, reserved: 0, events: [null(); MOST_EVENTS] }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Time {
    sample: f64,
    rate: f64,
    nanoseconds: f64,
    beat: f64,
    tempo: f64,
    bar: f64,
    cycle: [f64; 2],
    numerator: i32,
    denominator: i32,
    smpte: [i32; 2],
    to_clock: i32,
    flags: i32,
}

#[repr(C)]
struct Rect {
    top: i16,
    left: i16,
    bottom: i16,
    right: i16,
}

/// What a plugin can reach while it calls the host, from whichever thread it is on.
struct Calls {
    /// Where the plugin has moved a parameter to, as the bits of an `f32`.
    moved: Vec<AtomicU32>,
    touched: AtomicBool,
    time: UnsafeCell<Time>,
    rate: AtomicU64,
    block: AtomicI64,
    /// The size the window is to have, or 0.
    resize: AtomicU64,
    restart: AtomicBool,
    /// Any of its parameters may have moved, as when a preset of its own is picked.
    changed: AtomicBool,
    /// The window that a bridge made was closed by the user.
    closed: AtomicBool,
    /// What it plays itself.
    sent: UnsafeCell<Vec<(u32, [u8; 3])>>,
}

/// Stands for no move: the bits of a number that is none.
const NOT_MOVED: u32 = u32::MAX;

unsafe extern "C" fn host(
    effect: *mut Effect,
    opcode: i32,
    index: i32,
    value: isize,
    data: *mut c_void,
    opt: f32,
) -> isize {
    // It asks the version while it is still being made.
    if opcode == VERSION {
        return 2400;
    }
    if opcode == PRODUCT {
        unsafe { data.cast::<u8>().copy_from_nonoverlapping(c"noot".as_ptr().cast(), 5) };
        return 1;
    }
    let Some(calls) = (unsafe { effect.as_ref() }).and_then(|effect| unsafe { (effect.host as *const Calls).as_ref() })
    else {
        return 0;
    };
    match opcode {
        AUTOMATE => {
            if let Some(moved) = calls.moved.get(index as usize) {
                moved.store(opt.to_bits(), Relaxed);
                calls.touched.store(true, Release);
            }
            0
        }
        TIME => calls.time.get() as isize,
        PLUGIN_EVENTS => {
            let events = unsafe { &*data.cast::<Events>() };
            let sent = unsafe { &mut *calls.sent.get() };
            for at in 0..(events.count.max(0) as usize).min(MOST_EVENTS) {
                let event = unsafe { &**events.events.as_ptr().add(at) };
                if event.kind == 1 && sent.len() < sent.capacity() {
                    sent.push((event.offset.max(0) as u32, [event.data[0], event.data[1], event.data[2]]));
                }
            }
            1
        }
        UPDATE_DISPLAY => {
            calls.changed.store(true, Relaxed);
            1
        }
        WINDOW_CLOSED => {
            calls.closed.store(true, Relaxed);
            0
        }
        IO_CHANGED => {
            calls.restart.store(true, Relaxed);
            1
        }
        SIZE_WINDOW => {
            calls.resize.store((index as u64) << 32 | value as u32 as u64, Relaxed);
            1
        }
        GET_SAMPLE_RATE => f64::from_bits(calls.rate.load(Relaxed)) as isize,
        GET_BLOCK_SIZE => calls.block.load(Relaxed) as isize,
        _ => 0,
    }
}

/// What belongs to the audio thread.
struct Run {
    inputs: Sides,
    outputs: Sides,
    in_channels: *const *mut f32,
    out_channels: *const *mut f32,
    notes: Notes,
    midi: Vec<Midi>,
    events: Box<Events>,
    frame: u64,
}

pub struct Vst2 {
    effect: *mut Effect,
    calls: Box<Calls>,
    run: UnsafeCell<Run>,
    active: Cell<bool>,
    late: Cell<u32>,
    window: RefCell<Option<PluginWindow>>,
    windowless: OnceCell<()>,
    /// It is a 32-bit plugin in a bridge, which makes its window itself.
    bridged: bool,
    bridged_window: Cell<bool>,
}

/// Each port is stereo, but for a last channel that has no other.
fn ports(channels: i32) -> Vec<u32> {
    (0..channels.max(0)).step_by(2).map(|at| (channels - at).min(2) as u32).collect()
}

fn names(channels: i32, one: &str) -> Vec<String> {
    let count = ports(channels).len();
    (1..=count).map(|at| if count == 1 { one.to_string() } else { format!("{one} {at}") }).collect()
}

impl Vst2 {
    pub fn new(path: &Path) -> Result<Self, String> {
        type Main = unsafe extern "C" fn(Callback) -> *mut Effect;
        // A 64-bit program for Windows cannot load a 32-bit plugin, which goes into a bridge
        // there. A 32-bit program loads it. On Linux a plugin for Windows does not come here:
        // Wine runs a host of its size for it (`wine`).
        let small_in_large = cfg!(all(windows, target_pointer_width = "64"));
        let bridged = small_in_large && std::fs::read(path).is_ok_and(|file| is_32_bit(&file));
        let effect = if bridged {
            crate::vst2_32::open(path, host)?
        } else {
            let library = library(path)?;
            // Old plugins have the second name.
            let main = [ENTRY, "main"]
                .iter()
                .find_map(|name| unsafe { library.get::<Main>(format!("{name}\0").as_bytes()) }.ok());
            unsafe { main.ok_or("there is no VST2 plugin in it")?(host) }
        };
        if unsafe { effect.as_ref() }.is_none_or(|effect| effect.magic != MAGIC) {
            return Err("it made no plugin".into());
        }
        let (params, inputs, outputs) = unsafe { ((*effect).params, (*effect).inputs, (*effect).outputs) };
        let calls = Box::new(Calls {
            moved: (0..params.max(0)).map(|_| AtomicU32::new(NOT_MOVED)).collect(),
            touched: AtomicBool::new(false),
            time: UnsafeCell::default(),
            rate: AtomicU64::new(48_000f64.to_bits()),
            block: AtomicI64::new(512),
            resize: AtomicU64::new(0),
            restart: AtomicBool::new(false),
            changed: AtomicBool::new(false),
            closed: AtomicBool::new(false),
            sent: UnsafeCell::new(Vec::with_capacity(MOST_EVENTS)),
        });
        let run = Run {
            inputs: Sides::new(ports(inputs), 1),
            outputs: Sides::new(ports(outputs), 1),
            in_channels: null(),
            out_channels: null(),
            notes: Notes::new(),
            midi: Vec::with_capacity(MOST_EVENTS),
            events: Box::new(Events::none()),
            frame: 0,
        };
        unsafe { (*effect).host = &raw const *calls as usize };
        let made = Self {
            effect,
            calls,
            run: UnsafeCell::new(run),
            active: Cell::new(false),
            late: Cell::new(0),
            window: RefCell::new(None),
            windowless: OnceCell::new(),
            bridged,
            bridged_window: Cell::new(false),
        };
        made.ask(OPEN, 0, 0, null_mut(), 0.0);
        if made.effect().flags & CAN_REPLACING == 0 || made.effect().process.is_none() {
            return Err("it is of a kind from before VST 2.4".into());
        }
        Ok(made)
    }

    fn effect(&self) -> &Effect {
        unsafe { &*self.effect }
    }

    fn ask(&self, opcode: i32, index: i32, value: isize, data: *mut c_void, opt: f32) -> isize {
        unsafe { (self.effect().dispatcher)(self.effect, opcode, index, value, data, opt) }
    }

    fn words(&self, opcode: i32, index: i32) -> String {
        let mut room = [0u8; TEXT];
        self.ask(opcode, index, 0, room.as_mut_ptr().cast(), 0.0);
        let end = room.iter().position(|c| *c == 0).unwrap_or(TEXT);
        String::from_utf8_lossy(&room[..end]).trim().to_string()
    }

    fn get(&self, param: usize) -> f32 {
        unsafe { (self.effect().get_parameter)(self.effect, param as i32) }
    }

    /// How many ports each way, and how many parameters.
    pub fn shape(&self) -> [usize; 3] {
        let effect = self.effect();
        [ports(effect.inputs).len(), ports(effect.outputs).len(), effect.params.max(0) as usize]
    }

    fn about(&self, path: &Path) -> About {
        let effect = self.effect();
        let setting = |index: usize| {
            let name = self.words(PARAM_NAME, index as i32);
            let name = if name.is_empty() { format!("Parameter {}", index + 1) } else { name };
            Setting { name, min: 0.0, max: 1.0, default: self.get(index).clamp(0.0, 1.0), positions: Vec::new() }
        };
        let name = self.words(EFFECT_NAME, 0);
        let file = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let synth = effect.flags & IS_SYNTH != 0 || effect.inputs == 0;
        About {
            format: Format::Vst2,
            id: format!("{:08X}", effect.id),
            name: if name.is_empty() { file } else { name },
            maker: self.words(VENDOR, 0),
            group: if synth { group::SOURCE } else { group::UTILITY },
            inputs: names(effect.inputs, "Sound in"),
            outputs: names(effect.outputs, "Sound out"),
            settings: (0..effect.params.max(0) as usize).map(setting).collect(),
        }
    }

    fn look_after_the_window(&self) {
        let resize = self.calls.resize.swap(0, Relaxed);
        let mut closed = false;
        if let Some(window) = &*self.window.borrow() {
            if resize != 0 {
                window.resize(((resize >> 32) as u32, resize as u32));
            }
            closed = window.events().into_iter().any(|event| matches!(event, WindowEvent::Closed));
        }
        if closed || self.calls.closed.swap(false, Relaxed) {
            self.close_window();
        }
    }

    fn view_size(&self) -> Option<(u32, u32)> {
        let mut rect: *const Rect = null();
        self.ask(EDIT_RECT, 0, 0, (&raw mut rect).cast(), 0.0);
        let rect = unsafe { rect.as_ref() }?;
        let (wide, tall) = (rect.right - rect.left, rect.bottom - rect.top);
        (wide > 0 && tall > 0).then_some((wide as u32, tall as u32))
    }
}

/// What the plugin of a file is like.
pub fn describe(path: &Path) -> Result<Vec<About>, String> {
    Ok(vec![Vst2::new(path)?.about(path)])
}

impl Plugin for Vst2 {
    fn loads_before_start(&self) -> bool {
        true
    }

    fn start(&self, rate: f64, max_frames: u32) -> Result<(), String> {
        let run = unsafe { &mut *self.run.get() };
        let effect = self.effect();
        run.inputs = Sides::new(ports(effect.inputs), max_frames);
        run.outputs = Sides::new(ports(effect.outputs), max_frames);
        // The pointers of all channels are one row, which starts where the first port does.
        let row = |sides: &mut Sides| sides.ports().next().map_or(null_mut(), |(_, channels)| channels);
        (run.in_channels, run.out_channels) = (row(&mut run.inputs), row(&mut run.outputs));
        self.calls.rate.store(rate.to_bits(), Relaxed);
        self.calls.block.store(max_frames as i64, Relaxed);
        self.ask(SAMPLE_RATE, 0, 0, null_mut(), rate as f32);
        self.ask(BLOCK_SIZE, 0, max_frames as isize, null_mut(), 0.0);
        self.ask(SWITCH, 0, 1, null_mut(), 0.0);
        self.ask(START, 0, 0, null_mut(), 0.0);
        self.active.set(true);
        self.late.set(self.latency());
        Ok(())
    }

    fn latency(&self) -> u32 {
        self.effect().initial_delay.max(0) as u32
    }

    fn value(&self, param: usize) -> f32 {
        if param < self.effect().params as usize { self.get(param) } else { f32::NAN }
    }

    /// A plugin has words only for where a parameter stands.
    fn text(&self, param: usize, value: f32) -> Option<String> {
        if param >= self.effect().params as usize || (self.get(param) - value).abs() > 1e-6 {
            return None;
        }
        let words = self.words(PARAM_DISPLAY, param as i32);
        let unit = self.words(PARAM_LABEL, param as i32);
        (!words.is_empty()).then(|| format!("{words} {unit}").trim().to_string())
    }

    /// The chunk of all its programs. A plugin with none has nothing but its parameters.
    fn save(&self) -> Option<Vec<u8>> {
        if self.effect().flags & HAS_CHUNKS == 0 {
            return None;
        }
        let mut chunk: *const u8 = null();
        let length = self.ask(GET_CHUNK, 0, 0, (&raw mut chunk).cast(), 0.0);
        (length > 0 && !chunk.is_null()).then(|| unsafe { std::slice::from_raw_parts(chunk, length as usize) }.to_vec())
    }

    fn load(&self, kept: &[u8]) -> bool {
        if self.effect().flags & HAS_CHUNKS == 0 {
            return false;
        }
        self.ask(SET_CHUNK, 0, kept.len() as isize, kept.as_ptr().cast_mut().cast(), 0.0);
        true
    }

    fn keeps_without_saying(&self) -> bool {
        self.effect().flags & HAS_CHUNKS != 0
    }

    fn has_window(&self) -> bool {
        self.effect().flags & HAS_EDITOR != 0 && self.windowless.get().is_none()
    }

    fn open_window(&self, title: &str) -> Result<(), String> {
        if self.window_is_open() {
            return Ok(());
        }
        if !self.has_window() {
            return Err("it has no window".into());
        }
        if self.bridged {
            let title = std::ffi::CString::new(title.replace('\0', "")).expect("it has no nul");
            self.calls.closed.store(false, Relaxed);
            // The window that the note keys of its window go to.
            #[cfg(windows)]
            let program = noot_io::main_window();
            #[cfg(not(windows))]
            let program = 0;
            self.ask(EDIT_OPEN, 0, program, title.as_ptr().cast_mut().cast(), 0.0);
            self.bridged_window.set(true);
            return Ok(());
        }
        let window = PluginWindow::new(title, self.view_size().unwrap_or((640, 480)))?;
        self.ask(EDIT_OPEN, 0, 0, window.handle(), 0.0);
        // Many know how big they are only now.
        if let Some(size) = self.view_size() {
            window.resize(size);
        }
        window.show();
        self.window.replace(Some(window));
        Ok(())
    }

    fn close_window(&self) {
        // The plugin lets go of the window before it goes.
        if self.bridged_window.replace(false) {
            self.ask(EDIT_CLOSE, 0, 0, null_mut(), 0.0);
        }
        let Some(window) = self.window.take() else { return };
        self.ask(EDIT_CLOSE, 0, 0, null_mut(), 0.0);
        drop(window);
    }

    fn take_window_away(&self) {
        drop(unsafe { (*self.window.as_ptr()).take() });
    }

    fn window_is_open(&self) -> bool {
        self.window.borrow().is_some() || self.bridged_window.get()
    }

    fn window_is_docked(&self) -> Option<bool> {
        self.window.borrow().as_ref().and_then(PluginWindow::docked)
    }

    fn dock_window(&self, inside: bool) {
        if let Some(window) = &*self.window.borrow() {
            window.dock(inside);
        }
    }

    fn idle(&self) -> Asks {
        if self.window_is_open() {
            self.ask(EDIT_IDLE, 0, 0, null_mut(), 0.0);
        }
        self.look_after_the_window();
        Asks {
            look_at_values: self.calls.changed.swap(false, Relaxed),
            restart: self.calls.restart.swap(false, Relaxed),
            ..Asks::default()
        }
    }

    unsafe fn process(&self, raw: &RawProcess, set: &[(usize, f32)], told: &mut dyn FnMut(usize, f32)) -> bool {
        let run = unsafe { &mut *self.run.get() };
        let Some(process) = self.effect().process.filter(|_| self.active.get()) else { return false };
        for (param, value) in set {
            unsafe { (self.effect().set_parameter)(self.effect, *param as i32, *value) };
        }
        // What was moved in the window of the plugin.
        if self.calls.touched.swap(false, Acquire) {
            for (param, moved) in self.calls.moved.iter().enumerate() {
                let bits = moved.swap(NOT_MOVED, Relaxed);
                if bits != NOT_MOVED {
                    told(param, f32::from_bits(bits));
                }
            }
        }
        unsafe { *self.calls.time.get() = time(raw.song.as_ref(), run.frame, self.calls.rate.load(Relaxed)) };

        run.midi.clear();
        if raw.n_events > 0 {
            let events = unsafe { std::slice::from_raw_parts(raw.events, raw.n_events as usize) };
            events.iter().for_each(|event| hand_on(&mut run.notes, &mut run.midi, event));
        }
        if !run.midi.is_empty() {
            run.events.count = run.midi.len() as i32;
            for (to, midi) in run.events.events.iter_mut().zip(&run.midi) {
                *to = midi;
            }
            self.ask(EVENTS, 0, 0, (&raw mut *run.events).cast(), 0.0);
        }

        let frames = raw.frames as usize;
        unsafe { run.inputs.take(raw.inputs, frames) };
        unsafe { run.outputs.lead_to(raw.outputs, frames) };
        unsafe { process(self.effect, run.in_channels, run.out_channels, raw.frames as i32) };
        run.frame += raw.frames as u64;
        unsafe { run.outputs.give(raw.outputs, frames, false) };
        for (offset, message) in unsafe { &mut *self.calls.sent.get() }.drain(..) {
            send_midi(raw, offset, message);
        }
        true
    }
}

fn hand_on(notes: &mut Notes, midi: &mut Vec<Midi>, event: &Event) {
    notes.as_midi(event, &mut |[status, one, two]| {
        if midi.len() < MOST_EVENTS {
            midi.push(Midi { offset: event.offset as i32, data: [status, one, two, 0], ..NO_MIDI });
        }
    });
}

fn time(song: Option<&Song>, frame: u64, rate: u64) -> Time {
    let rate = f64::from_bits(rate);
    let mut time = Time { sample: frame as f64, rate, tempo: 120.0, numerator: 4, denominator: 4, ..Time::default() };
    if let Some(song) = song {
        time.beat = song.beat;
        time.bar = song.bar;
        time.tempo = song.tempo;
        time.numerator = (song.bar_length.round() as i32).max(1);
        time.sample = song.beat * 60.0 / song.tempo * rate;
        time.flags = BEAT_KNOWN | TEMPO_KNOWN | BAR_KNOWN | SIGNATURE_KNOWN;
        if song.playing != 0 {
            time.flags |= PLAYING;
        }
    }
    time
}

impl Drop for Vst2 {
    fn drop(&mut self) {
        self.close_window();
        if self.active.get() {
            self.ask(STOP, 0, 0, null_mut(), 0.0);
            self.ask(SWITCH, 0, 0, null_mut(), 0.0);
        }
        self.ask(CLOSE, 0, 0, null_mut(), 0.0);
    }
}
