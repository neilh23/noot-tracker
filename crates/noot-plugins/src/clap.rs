//! CLAP: https://github.com/free-audio/clap

use crate::notes::{Notes, Voice, send, send_midi};
use crate::sound::Sides;
use crate::{About, Asks, Format, Plugin, Setting, library};
use clap_sys::audio_buffer::clap_audio_buffer;
use clap_sys::entry::clap_plugin_entry;
use clap_sys::events::*;
use clap_sys::ext::audio_ports::{CLAP_EXT_AUDIO_PORTS, clap_audio_port_info, clap_plugin_audio_ports};
use clap_sys::ext::gui::*;
use clap_sys::ext::latency::{CLAP_EXT_LATENCY, clap_host_latency, clap_plugin_latency};
use clap_sys::ext::note_ports::*;
use clap_sys::ext::params::*;
use clap_sys::ext::posix_fd_support::*;
use clap_sys::ext::state::{CLAP_EXT_STATE, clap_host_state, clap_plugin_state};
use clap_sys::ext::thread_check::{CLAP_EXT_THREAD_CHECK, clap_host_thread_check};
use clap_sys::ext::timer_support::{CLAP_EXT_TIMER_SUPPORT, clap_host_timer_support, clap_plugin_timer_support};
use clap_sys::factory::plugin_factory::{CLAP_PLUGIN_FACTORY_ID, clap_plugin_factory};
use clap_sys::fixedpoint::CLAP_BEATTIME_FACTOR;
use clap_sys::host::clap_host;
use clap_sys::plugin::{clap_plugin, clap_plugin_descriptor};
use clap_sys::process::{CLAP_PROCESS_ERROR, clap_process};
use clap_sys::stream::{clap_istream, clap_ostream};
use clap_sys::version::{CLAP_VERSION, clap_version_is_compatible};
use noot_io::{PluginWindow, WindowEvent};
use noot_module_api::{
    ALL_NOTES_OFF, Event, NOTE_CUT, NOTE_OFF, NOTE_ON, NOTE_PAN, NOTE_VOLUME, RawProcess, Song, group,
};
use std::cell::{Cell, RefCell, UnsafeCell};
use std::collections::HashMap;
use std::ffi::{CStr, CString, c_char, c_void};
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::thread::{ThreadId, current};
use std::time::{Duration, Instant};

/// Room in a chunk for what the engine sends, beside one change of each parameter: a note can
/// take three events.
const MOST_EVENTS: usize = 1024;
/// A switch has no more positions than this. With more it is a knob.
const MOST_POSITIONS: f64 = 32.0;

/// The way into a plugin file. A file is loaded once, and stays for the life of the program.
fn entry(path: &Path) -> Result<&'static clap_plugin_entry, String> {
    static LOADED: Mutex<Vec<(PathBuf, &'static clap_plugin_entry)>> = Mutex::new(Vec::new());
    if let Some((_, entry)) = LOADED.lock().unwrap().iter().find(|(known, _)| known == path) {
        return Ok(entry);
    }
    let name = CString::new(path.as_os_str().as_encoded_bytes()).map_err(|e| e.to_string())?;
    let entry = unsafe { library(path)?.get::<*const clap_plugin_entry>(b"clap_entry\0") };
    let entry = unsafe { &**entry.map_err(|_| "there is no CLAP plugin in it")? };
    if !clap_version_is_compatible(entry.clap_version) {
        return Err("it is for another version of CLAP".into());
    }
    match entry.init {
        Some(init) if unsafe { init(name.as_ptr()) } => {}
        _ => return Err("it does not start".into()),
    }
    LOADED.lock().unwrap().push((path.into(), entry));
    Ok(entry)
}

fn factory(path: &Path) -> Result<&'static clap_plugin_factory, String> {
    let get = entry(path)?.get_factory.ok_or("there is no CLAP plugin in it")?;
    let factory = unsafe { get(CLAP_PLUGIN_FACTORY_ID.as_ptr()).cast::<clap_plugin_factory>().as_ref() };
    factory.ok_or("there is no CLAP plugin in it".into())
}

/// What each plugin of a file is like.
pub fn describe(path: &Path) -> Result<Vec<About>, String> {
    let factory = factory(path)?;
    let count = factory.get_plugin_count.map_or(0, |count| unsafe { count(factory) });
    let mut found = Vec::new();
    for index in 0..count {
        let descriptor = factory.get_plugin_descriptor.map_or(null(), |get| unsafe { get(factory, index) });
        let Some(descriptor) = (unsafe { descriptor.as_ref() }) else { continue };
        found.push(Clap::new(path, &text(descriptor.id))?.about(descriptor));
    }
    Ok(found)
}

fn text(from: *const c_char) -> String {
    if from.is_null() { String::new() } else { unsafe { CStr::from_ptr(from) }.to_string_lossy().into_owned() }
}

/// Text in an array of a fixed length.
fn text_in(from: &[c_char]) -> String {
    let bytes: Vec<u8> = from.iter().map(|c| *c as u8).take_while(|c| *c != 0).collect();
    String::from_utf8_lossy(&bytes).into_owned()
}

fn group_of(features: &[String], plays_notes: bool) -> u32 {
    let is = |names: &[&str]| features.iter().any(|feature| names.contains(&feature.as_str()));
    match () {
        _ if is(&["note-effect"]) => group::NOTES,
        _ if is(&["instrument", "synthesizer", "sampler", "drum", "drum-machine"]) || plays_notes => group::SOURCE,
        _ if is(&["compressor", "expander", "gate", "limiter", "transient-shaper", "de-esser"]) => group::DYNAMICS,
        _ if is(&["equalizer", "filter"]) => group::EQ_AND_FILTER,
        _ if is(&["delay", "reverb"]) => group::DELAY_AND_REVERB,
        _ if is(&["distortion"]) => group::DRIVE,
        _ if is(&["chorus", "flanger", "phaser", "tremolo", "pitch-shifter", "frequency-shifter"]) => group::MODULATION,
        _ => group::UTILITY,
    }
}

struct Knob {
    id: u32,
    cookie: *mut c_void,
    name: String,
    /// What the module calls 0, for a switch. 0 for a knob.
    low: f64,
    min: f64,
    max: f64,
    default: f64,
    positions: Vec<String>,
    /// It takes whole numbers only.
    stepped: bool,
}

pub struct Clap {
    plugin: *const clap_plugin,
    host: Box<Host>,
    params: *const clap_plugin_params,
    state: *const clap_plugin_state,
    gui: *const clap_plugin_gui,
    knobs: Vec<Knob>,
    /// Which knob has an id.
    places: HashMap<u32, usize>,
    /// How many channels each audio port of the plugin has, and its name.
    inputs: Vec<(u32, String)>,
    outputs: Vec<(u32, String)>,
    /// What the plugin takes notes as: 0 for none.
    dialect: clap_note_dialect,
    active: Cell<bool>,
    window: RefCell<Option<Option<PluginWindow>>>,
    run: UnsafeCell<Run>,
}

/// What belongs to the audio thread.
struct Run {
    /// It has been told that sound is about to be made.
    started: bool,
    frame: i64,
    notes: Notes,
    events: Vec<AnyEvent>,
    inputs: Sides,
    outputs: Sides,
    /// The same ports as CLAP has them.
    in_ports: Vec<clap_audio_buffer>,
    out_ports: Vec<clap_audio_buffer>,
}

#[repr(C)]
#[derive(Clone, Copy)]
union AnyEvent {
    header: clap_event_header,
    note: clap_event_note,
    expression: clap_event_note_expression,
    param: clap_event_param_value,
    midi: clap_event_midi,
}

thread_local! {
    /// This thread is the audio thread of a plugin just now.
    pub static MAKES_SOUND: Cell<bool> = const { Cell::new(false) };
}

fn extension<T>(plugin: *const clap_plugin, name: &CStr) -> *const T {
    unsafe { (*plugin).get_extension.map_or(null(), |get| get(plugin, name.as_ptr()).cast()) }
}

impl Clap {
    /// How many audio ports it has in and out, and how many parameters.
    pub fn shape(&self) -> [usize; 3] {
        [self.inputs.len(), self.outputs.len(), self.knobs.len()]
    }

    pub fn new(path: &Path, id: &str) -> Result<Self, String> {
        let factory = factory(path)?;
        let host = Host::new();
        let id = CString::new(id).map_err(|e| e.to_string())?;
        let create = factory.create_plugin.ok_or("it makes no plugins")?;
        let plugin = unsafe { create(factory, &host.raw, id.as_ptr()) };
        let gone = || format!("there is no plugin {} in it any more", id.to_string_lossy());
        let table = unsafe { plugin.as_ref() }.ok_or_else(gone)?;
        let (Some(init), Some(destroy), Some(_), Some(_), Some(_)) =
            (table.init, table.destroy, table.activate, table.deactivate, table.process)
        else {
            return Err("it has not all that a CLAP plugin must have".into());
        };
        if !unsafe { init(plugin) } {
            unsafe { destroy(plugin) };
            return Err("it did not start".into());
        }
        let mut clap = Self {
            plugin,
            host,
            params: extension(plugin, CLAP_EXT_PARAMS),
            state: extension(plugin, CLAP_EXT_STATE),
            gui: extension(plugin, CLAP_EXT_GUI),
            knobs: Vec::new(),
            places: HashMap::new(),
            inputs: ports(plugin, true),
            outputs: ports(plugin, false),
            dialect: dialect(plugin),
            active: Cell::new(false),
            window: RefCell::new(None),
            run: UnsafeCell::new(Run {
                started: false,
                frame: 0,
                notes: Notes::new(),
                events: Vec::new(),
                inputs: Sides::new(Vec::new(), 0),
                outputs: Sides::new(Vec::new(), 0),
                in_ports: Vec::new(),
                out_ports: Vec::new(),
            }),
        };
        clap.knobs = clap.read_knobs();
        clap.places = clap.knobs.iter().enumerate().map(|(place, knob)| (knob.id, place)).collect();
        Ok(clap)
    }

    /// The parameters that the user is meant to see and may set.
    fn read_knobs(&self) -> Vec<Knob> {
        let Some(clap_plugin_params { count: Some(count), get_info: Some(info), .. }) =
            (unsafe { self.params.as_ref() })
        else {
            return Vec::new();
        };
        let knob = |index| {
            let mut about: clap_param_info = unsafe { std::mem::zeroed() };
            let there = unsafe { info(self.plugin, index, &mut about) };
            let kept_from_the_user = about.flags & (CLAP_PARAM_IS_HIDDEN | CLAP_PARAM_IS_READONLY) != 0;
            if !there || kept_from_the_user {
                return None;
            }
            let stepped = about.flags & CLAP_PARAM_IS_STEPPED != 0;
            let (min, max) = (about.min_value, about.max_value);
            let steps = max - min;
            let positions: Option<Vec<String>> = (stepped && (1.0..MOST_POSITIONS).contains(&steps))
                .then(|| (0..=steps as u32).map(|step| self.in_words(about.id, min + step as f64)).collect())
                .flatten();
            // Not the default that it gives: some give 0 for every parameter. A new module gets
            // its defaults as its settings, and it must sound as a new plugin does.
            let mut now = about.default_value;
            if let Some(get) = unsafe { self.params.as_ref() }.and_then(|params| params.get_value) {
                unsafe { get(self.plugin, about.id, &mut now) };
            }
            Some(Knob {
                id: about.id,
                cookie: about.cookie,
                name: text_in(&about.name),
                low: if positions.is_some() { min } else { 0.0 },
                min,
                max,
                default: if (min..=max).contains(&now) { now } else { about.default_value },
                positions: positions.unwrap_or_default(),
                stepped,
            })
        };
        unsafe { (0..count(self.plugin)).filter_map(knob).collect() }
    }

    fn in_words(&self, id: u32, value: f64) -> Option<String> {
        let words = unsafe { self.params.as_ref() }?.value_to_text?;
        let mut room = [0 as c_char; 256];
        let done = unsafe { words(self.plugin, id, value, room.as_mut_ptr(), room.len() as u32) };
        done.then(|| text_in(&room)).filter(|text| !text.is_empty())
    }

    fn about(&self, descriptor: &clap_plugin_descriptor) -> About {
        let mut features = Vec::new();
        let mut next = descriptor.features;
        while let Some(feature) = unsafe { next.as_ref() }.filter(|feature| !feature.is_null()) {
            features.push(text(*feature));
            next = unsafe { next.add(1) };
        }
        let names = |ports: &[(u32, String)]| ports.iter().map(|(_, name)| name.clone()).collect::<Vec<_>>();
        let setting = |knob: &Knob| Setting {
            name: knob.name.clone(),
            min: (knob.min - knob.low) as f32,
            max: (knob.max - knob.low) as f32,
            default: (knob.default - knob.low) as f32,
            positions: knob.positions.clone(),
        };
        About {
            format: Format::Clap,
            id: text(descriptor.id),
            name: text(descriptor.name),
            maker: text(descriptor.vendor),
            group: group_of(&features, self.dialect != 0 && self.inputs.is_empty()),
            inputs: names(&self.inputs),
            outputs: names(&self.outputs),
            settings: self.knobs.iter().map(setting).collect(),
        }
    }

    fn gui(&self) -> Option<&clap_plugin_gui> {
        unsafe { self.gui.as_ref() }
    }

    /// Whether the plugin can draw itself in a window of ours, or else in one of its own.
    fn draws(&self, in_its_own: bool) -> bool {
        let supported = self.gui().and_then(|gui| gui.is_api_supported);
        supported.is_some_and(|supported| unsafe { supported(self.plugin, CLAP_WINDOW_API_X11.as_ptr(), in_its_own) })
    }

    /// Puts what the plugin draws into a window of ours.
    fn embed(&self, gui: &clap_plugin_gui, title: &str) -> Result<PluginWindow, String> {
        let (mut wide, mut tall) = (640, 480);
        if let Some(size) = gui.get_size {
            unsafe { size(self.plugin, &mut wide, &mut tall) };
        }
        let window = PluginWindow::new(title, (wide, tall))?;
        let specific = clap_window_handle { x11: window.id() as _ };
        let parent = clap_window { api: CLAP_WINDOW_API_X11.as_ptr(), specific };
        match gui.set_parent {
            Some(put) if unsafe { put(self.plugin, &parent) } => Ok(window),
            _ => Err("it does not draw in the window it is given".into()),
        }
    }

    fn look_after_the_window(&self) {
        let resize = self.host.resize.swap(0, Relaxed);
        let mut closed = self.host.closed.swap(false, Relaxed);
        if let Some(Some(window)) = &*self.window.borrow() {
            if resize != 0 {
                window.resize(((resize >> 32) as u32, resize as u32));
            }
            for event in window.events() {
                match event {
                    WindowEvent::Closed => closed = true,
                    WindowEvent::Resized(wide, tall) => self.resized(wide, tall),
                }
            }
        }
        if closed {
            self.close_window();
        }
    }

    /// The user has made the window another size. The plugin takes the nearest it can.
    fn resized(&self, mut wide: u32, mut tall: u32) {
        let Some(gui) = self.gui() else { return };
        let (mut was_wide, mut was_tall) = (0, 0);
        let size = gui.get_size.is_some_and(|size| unsafe { size(self.plugin, &mut was_wide, &mut was_tall) });
        if size && (was_wide, was_tall) == (wide, tall) {
            return;
        }
        if gui.can_resize.is_some_and(|can| unsafe { can(self.plugin) }) {
            if let Some(adjust) = gui.adjust_size {
                unsafe { adjust(self.plugin, &mut wide, &mut tall) };
            }
            if let Some(set) = gui.set_size {
                unsafe { set(self.plugin, wide, tall) };
            }
        }
    }
}

fn ports(plugin: *const clap_plugin, input: bool) -> Vec<(u32, String)> {
    let ports: *const clap_plugin_audio_ports = extension(plugin, CLAP_EXT_AUDIO_PORTS);
    let Some(clap_plugin_audio_ports { count: Some(count), get: Some(get) }) = (unsafe { ports.as_ref() }) else {
        return Vec::new();
    };
    let port = |index| {
        let mut about: clap_audio_port_info = unsafe { std::mem::zeroed() };
        unsafe { get(plugin, index, input, &mut about) }.then(|| (about.channel_count, text_in(&about.name)))
    };
    unsafe { (0..count(plugin, input)).filter_map(port).collect() }
}

/// What the first note port of the plugin takes.
fn dialect(plugin: *const clap_plugin) -> clap_note_dialect {
    let ports: *const clap_plugin_note_ports = extension(plugin, CLAP_EXT_NOTE_PORTS);
    let Some(clap_plugin_note_ports { get: Some(get), .. }) = (unsafe { ports.as_ref() }) else { return 0 };
    let mut about: clap_note_port_info = unsafe { std::mem::zeroed() };
    match unsafe { get(plugin, 0, true, &mut about) } {
        true if about.supported_dialects & CLAP_NOTE_DIALECT_CLAP != 0 => CLAP_NOTE_DIALECT_CLAP,
        true => CLAP_NOTE_DIALECT_MIDI,
        false => 0,
    }
}

impl Plugin for Clap {
    fn loads_before_start(&self) -> bool {
        true
    }

    fn start(&self, rate: f64, max_frames: u32) -> Result<(), String> {
        let run = unsafe { &mut *self.run.get() };
        run.events = Vec::with_capacity(MOST_EVENTS + self.knobs.len());
        let sides = |ports: &[(u32, String)]| Sides::new(ports.iter().map(|(count, _)| *count).collect(), max_frames);
        let port = |(channel_count, data32)| clap_audio_buffer {
            data32,
            data64: null_mut(),
            channel_count,
            latency: 0,
            constant_mask: 0,
        };
        (run.inputs, run.outputs) = (sides(&self.inputs), sides(&self.outputs));
        run.in_ports = run.inputs.ports().map(port).collect();
        run.out_ports = run.outputs.ports().map(port).collect();
        let activate = unsafe { (*self.plugin).activate.unwrap() };
        match unsafe { activate(self.plugin, rate, 1, max_frames) } {
            true => {
                self.active.set(true);
                self.host.restart.store(false, Relaxed);
                Ok(())
            }
            false => Err(format!("it does not work at {rate} Hz")),
        }
    }

    fn latency(&self) -> u32 {
        let latency: *const clap_plugin_latency = extension(self.plugin, CLAP_EXT_LATENCY);
        let get = unsafe { latency.as_ref() }.and_then(|latency| latency.get);
        get.map_or(0, |get| unsafe { get(self.plugin) })
    }

    fn value(&self, param: usize) -> f32 {
        let Some(knob) = self.knobs.get(param) else { return f32::NAN };
        let mut value = knob.default;
        if let Some(get) = unsafe { self.params.as_ref() }.and_then(|params| params.get_value) {
            unsafe { get(self.plugin, knob.id, &mut value) };
        }
        (value - knob.low) as f32
    }

    fn text(&self, param: usize, value: f32) -> Option<String> {
        let knob = self.knobs.get(param)?;
        self.in_words(knob.id, knob.low + value as f64)
    }

    fn save(&self) -> Option<Vec<u8>> {
        unsafe extern "C" fn write(stream: *const clap_ostream, from: *const c_void, size: u64) -> i64 {
            unsafe {
                let kept = &mut *(*stream).ctx.cast::<Vec<u8>>();
                kept.extend_from_slice(std::slice::from_raw_parts(from.cast(), size as usize));
            }
            size as i64
        }
        let mut kept = Vec::new();
        let stream = clap_ostream { ctx: (&raw mut kept).cast(), write: Some(write) };
        let save = unsafe { self.state.as_ref() }?.save?;
        unsafe { save(self.plugin, &stream) }.then_some(kept)
    }

    fn load(&self, kept: &[u8]) -> bool {
        unsafe extern "C" fn read(stream: *const clap_istream, to: *mut c_void, size: u64) -> i64 {
            unsafe {
                let left = &mut *(*stream).ctx.cast::<&[u8]>();
                let count = left.len().min(size as usize);
                to.copy_from_nonoverlapping(left.as_ptr().cast(), count);
                *left = &left[count..];
                count as i64
            }
        }
        let mut left = kept;
        let stream = clap_istream { ctx: (&raw mut left).cast(), read: Some(read) };
        let load = unsafe { self.state.as_ref() }.and_then(|state| state.load);
        load.is_some_and(|load| unsafe { load(self.plugin, &stream) })
    }

    fn has_window(&self) -> bool {
        self.draws(false) || self.draws(true)
    }

    fn open_window(&self, title: &str) -> Result<(), String> {
        if self.window_is_open() {
            return Ok(());
        }
        let gui = self.gui().ok_or("it has no window")?;
        let in_its_own = !self.draws(false);
        let create = gui.create.ok_or("it has no window")?;
        if !unsafe { create(self.plugin, CLAP_WINDOW_API_X11.as_ptr(), in_its_own) } {
            return Err("it did not open its window".into());
        }
        let window = match in_its_own {
            true => {
                if let (Some(suggest), Ok(title)) = (gui.suggest_title, CString::new(title)) {
                    unsafe { suggest(self.plugin, title.as_ptr()) };
                }
                Ok(None)
            }
            false => self.embed(gui, title).map(Some),
        };
        let (window, went_well) = match window {
            Ok(window) => (window, Ok(())),
            Err(why) => (None, Err(why)),
        };
        if let Some(window) = &window {
            window.show();
        }
        self.window.replace(Some(window));
        match (&went_well, gui.show) {
            (Err(_), _) => self.close_window(),
            // Some plugins say no here, and show themselves all the same.
            (Ok(()), Some(show)) => _ = unsafe { show(self.plugin) },
            _ => {}
        }
        went_well
    }

    fn close_window(&self) {
        // The plugin lets go of the window before it goes.
        let Some(window) = self.window.take() else { return };
        if let Some(gui) = self.gui() {
            unsafe {
                _ = gui.hide.map(|hide| hide(self.plugin));
                if let Some(destroy) = gui.destroy {
                    destroy(self.plugin);
                }
            }
        }
        drop(window);
    }

    fn take_window_away(&self) {
        // The call that crashed may have left it borrowed, and is never coming back.
        drop(unsafe { (*self.window.as_ptr()).take() });
    }

    fn window_is_open(&self) -> bool {
        self.window.borrow().is_some()
    }

    fn idle(&self) -> Asks {
        let host = &*self.host;
        if host.callback.swap(false, Relaxed)
            && let Some(call) = unsafe { (*self.plugin).on_main_thread }
        {
            unsafe { call(self.plugin) };
        }
        let now = Instant::now();
        let due = |timer: &mut Timer| (timer.next <= now).then(|| (timer.next = now + timer.every, timer.id).1);
        let due: Vec<u32> = host.timers.borrow_mut().iter_mut().filter_map(due).collect();
        let timer: *const clap_plugin_timer_support = extension(self.plugin, CLAP_EXT_TIMER_SUPPORT);
        if let Some(on_timer) = unsafe { timer.as_ref() }.and_then(|timer| timer.on_timer) {
            due.into_iter().for_each(|id| unsafe { on_timer(self.plugin, id) });
        }
        self.look_at_files();
        self.look_after_the_window();
        Asks {
            look_at_values: host.rescan.swap(false, Relaxed),
            keep: host.dirty.swap(false, Relaxed),
            restart: host.restart.swap(false, Relaxed),
            crashed: false,
        }
    }

    unsafe fn process(&self, raw: &RawProcess, set: &[(usize, f32)], told: &mut dyn FnMut(usize, f32)) -> bool {
        let run = unsafe { &mut *self.run.get() };
        if !self.active.get() {
            return false;
        }
        MAKES_SOUND.set(true);
        let went_well = unsafe { self.make_sound(run, raw, set, told) };
        MAKES_SOUND.set(false);
        went_well
    }
}

impl Clap {
    unsafe fn make_sound(
        &self,
        run: &mut Run,
        raw: &RawProcess,
        set: &[(usize, f32)],
        told: &mut dyn FnMut(usize, f32),
    ) -> bool {
        if !run.started {
            run.started = unsafe { (*self.plugin).start_processing.is_none_or(|start| start(self.plugin)) };
            if !run.started {
                return false;
            }
        }
        run.events.clear();
        for (param, value) in set {
            run.set(&self.knobs[*param], *value);
        }
        if self.dialect != 0 && raw.n_events > 0 {
            let events = unsafe { std::slice::from_raw_parts(raw.events, raw.n_events as usize) };
            events.iter().for_each(|event| run.play(event, self.dialect == CLAP_NOTE_DIALECT_CLAP));
        }
        let frames = raw.frames as usize;
        unsafe { run.inputs.take(raw.inputs, frames) };
        unsafe { run.outputs.lead_to(raw.outputs, frames) };
        let transport = unsafe { raw.song.as_ref() }.map(transport);
        let in_events =
            clap_input_events { ctx: (&raw const run.events).cast_mut().cast(), size: Some(size), get: Some(get) };
        let mut outlet = Outlet { clap: self, raw, told };
        let out_events = clap_output_events { ctx: (&raw mut outlet).cast(), try_push: Some(try_push) };
        let process = clap_process {
            steady_time: run.frame,
            frames_count: raw.frames,
            transport: transport.as_ref().map_or(null(), |transport| transport),
            audio_inputs: run.in_ports.as_ptr(),
            audio_outputs: run.out_ports.as_mut_ptr(),
            audio_inputs_count: run.in_ports.len() as u32,
            audio_outputs_count: run.out_ports.len() as u32,
            in_events: &in_events,
            out_events: &out_events,
        };
        let status = unsafe { ((*self.plugin).process.unwrap())(self.plugin, &process) };
        run.frame += raw.frames as i64;
        unsafe { run.outputs.give(raw.outputs, frames, status == CLAP_PROCESS_ERROR) };
        true
    }

    /// The files and sockets the plugin waits for: its connection to the display, most often.
    fn look_at_files(&self) {
        let mut wanted: Vec<libc::pollfd> = self.host.files.borrow().clone();
        if wanted.is_empty() || unsafe { libc::poll(wanted.as_mut_ptr(), wanted.len() as _, 0) } <= 0 {
            return;
        }
        let files: *const clap_plugin_posix_fd_support = extension(self.plugin, CLAP_EXT_POSIX_FD_SUPPORT);
        let Some(on_fd) = unsafe { files.as_ref() }.and_then(|files| files.on_fd) else { return };
        for file in wanted.into_iter().filter(|file| file.revents != 0) {
            let is = |what: i16, flag| if file.revents & what != 0 { flag } else { 0 };
            let flags = is(libc::POLLIN, CLAP_POSIX_FD_READ)
                | is(libc::POLLOUT, CLAP_POSIX_FD_WRITE)
                | is(libc::POLLERR | libc::POLLHUP, CLAP_POSIX_FD_ERROR);
            unsafe { on_fd(self.plugin, file.fd, flags) };
        }
    }
}

impl Drop for Clap {
    fn drop(&mut self) {
        self.close_window();
        unsafe {
            let plugin = &*self.plugin;
            if self.run.get_mut().started {
                // No other thread is at work on it any more, so this one is the audio thread.
                MAKES_SOUND.set(true);
                if let Some(stop) = plugin.stop_processing {
                    stop(self.plugin);
                }
                MAKES_SOUND.set(false);
            }
            if self.active.get() {
                (plugin.deactivate.unwrap())(self.plugin);
            }
            (plugin.destroy.unwrap())(self.plugin);
        }
    }
}

fn header<T>(time: u32, kind: clap_event_type) -> clap_event_header {
    clap_event_header { size: size_of::<T>() as u32, time, space_id: CLAP_CORE_EVENT_SPACE_ID, type_: kind, flags: 0 }
}

fn push(events: &mut Vec<AnyEvent>, event: AnyEvent) {
    // There is no room to be made here.
    if events.len() < events.capacity() {
        events.push(event);
    }
}

impl Run {
    fn push(&mut self, event: AnyEvent) {
        push(&mut self.events, event);
    }

    fn set(&mut self, knob: &Knob, value: f32) {
        let value = (knob.low + value as f64).clamp(knob.min, knob.max);
        self.push(AnyEvent {
            param: clap_event_param_value {
                header: header::<clap_event_param_value>(0, CLAP_EVENT_PARAM_VALUE),
                param_id: knob.id,
                cookie: knob.cookie,
                note_id: -1,
                port_index: -1,
                channel: -1,
                key: -1,
                value: if knob.stepped { value.round() } else { value },
            },
        });
    }

    /// Hands a note event of the engine on, as CLAP has it or else as MIDI.
    fn play(&mut self, event: &Event, as_clap: bool) {
        if !as_clap {
            let Self { notes, events, .. } = self;
            return notes.as_midi(event, &mut |data| {
                let header = header::<clap_event_midi>(event.offset, CLAP_EVENT_MIDI);
                push(events, AnyEvent { midi: clap_event_midi { header, port_index: 0, data } });
            });
        }
        match event.kind {
            NOTE_ON => {
                let Some(voice) = self.notes.on(event) else { return };
                self.note(event.offset, CLAP_EVENT_NOTE_ON, &voice);
                if voice.above != 0.0 {
                    self.express(event.offset, CLAP_NOTE_EXPRESSION_TUNING, &voice, voice.above);
                }
            }
            NOTE_OFF | NOTE_CUT => {
                let Some(voice) = self.notes.off(event.note) else { return };
                let kind = if event.kind == NOTE_CUT { CLAP_EVENT_NOTE_CHOKE } else { CLAP_EVENT_NOTE_OFF };
                self.note(event.offset, kind, &voice);
            }
            ALL_NOTES_OFF => {
                self.notes.forget_all();
                self.note(event.offset, CLAP_EVENT_NOTE_OFF, &Voice::NONE);
            }
            NOTE_VOLUME => {
                let Some(voice) = self.notes.get(event.note) else { return };
                let gain = (event.velocity / voice.velocity.max(0.001)).clamp(0.0, 4.0);
                self.express(event.offset, CLAP_NOTE_EXPRESSION_VOLUME, &voice, gain as f64);
            }
            NOTE_PAN => {
                let Some(voice) = self.notes.get(event.note) else { return };
                self.express(event.offset, CLAP_NOTE_EXPRESSION_PAN, &voice, (event.velocity as f64 + 1.0) / 2.0);
            }
            _ => {}
        }
    }

    fn note(&mut self, time: u32, kind: clap_event_type, voice: &Voice) {
        // -1 stands for every note there is.
        let every = voice.serial < 0;
        self.push(AnyEvent {
            note: clap_event_note {
                header: header::<clap_event_note>(time, kind),
                note_id: voice.serial,
                port_index: if every { -1 } else { 0 },
                channel: if every { -1 } else { 0 },
                key: voice.key,
                velocity: voice.velocity as f64,
            },
        });
    }

    fn express(&mut self, time: u32, what: clap_note_expression, voice: &Voice, value: f64) {
        self.push(AnyEvent {
            expression: clap_event_note_expression {
                header: header::<clap_event_note_expression>(time, CLAP_EVENT_NOTE_EXPRESSION),
                expression_id: what,
                note_id: voice.serial,
                port_index: 0,
                channel: 0,
                key: voice.key,
                value,
            },
        });
    }
}

fn transport(song: &Song) -> clap_event_transport {
    let beats = |beats: f64| (beats * CLAP_BEATTIME_FACTOR as f64).round() as i64;
    clap_event_transport {
        header: header::<clap_event_transport>(0, CLAP_EVENT_TRANSPORT),
        flags: CLAP_TRANSPORT_HAS_TEMPO
            | CLAP_TRANSPORT_HAS_BEATS_TIMELINE
            | CLAP_TRANSPORT_HAS_TIME_SIGNATURE
            | if song.playing != 0 { CLAP_TRANSPORT_IS_PLAYING } else { 0 },
        song_pos_beats: beats(song.beat),
        song_pos_seconds: 0,
        tempo: song.tempo,
        tempo_inc: 0.0,
        loop_start_beats: 0,
        loop_end_beats: 0,
        loop_start_seconds: 0,
        loop_end_seconds: 0,
        bar_start: beats(song.bar),
        bar_number: (song.bar / song.bar_length.max(1.0)) as i32,
        tsig_num: (song.bar_length.round() as u16).max(1),
        tsig_denom: 4,
    }
}

unsafe extern "C" fn size(list: *const clap_input_events) -> u32 {
    unsafe { (*(*list).ctx.cast::<Vec<AnyEvent>>()).len() as u32 }
}

unsafe extern "C" fn get(list: *const clap_input_events, index: u32) -> *const clap_event_header {
    let events = unsafe { &*(*list).ctx.cast::<Vec<AnyEvent>>() };
    events.get(index as usize).map_or(null(), |event| (&raw const *event).cast())
}

/// Where the events that a plugin sends out go.
struct Outlet<'a> {
    clap: &'a Clap,
    raw: &'a RawProcess,
    told: &'a mut dyn FnMut(usize, f32),
}

unsafe extern "C" fn try_push(list: *const clap_output_events, event: *const clap_event_header) -> bool {
    let outlet = unsafe { &mut *(*list).ctx.cast::<Outlet>() };
    let header = unsafe { &*event };
    if header.space_id != CLAP_CORE_EVENT_SPACE_ID {
        return true;
    }
    match header.type_ {
        CLAP_EVENT_PARAM_VALUE => {
            let moved = unsafe { &*event.cast::<clap_event_param_value>() };
            // A value for one note is the plugin's own business.
            if let Some(param) = outlet.clap.places.get(&moved.param_id).filter(|_| moved.note_id < 0 && moved.key < 0)
            {
                (outlet.told)(*param, (moved.value - outlet.clap.knobs[*param].low) as f32);
            }
            true
        }
        CLAP_EVENT_NOTE_ON | CLAP_EVENT_NOTE_OFF | CLAP_EVENT_NOTE_CHOKE => {
            let note = unsafe { &*event.cast::<clap_event_note>() };
            let kind = match header.type_ {
                CLAP_EVENT_NOTE_ON => NOTE_ON,
                CLAP_EVENT_NOTE_OFF => NOTE_OFF,
                _ => NOTE_CUT,
            };
            send(outlet.raw, header.time, kind, note.channel as u8, note.key as u8, note.velocity as f32)
        }
        CLAP_EVENT_MIDI => send_midi(outlet.raw, header.time, unsafe { (*event.cast::<clap_event_midi>()).data }),
        _ => true,
    }
}

/// What a plugin can ask of the program.
struct Host {
    raw: clap_host,
    main: ThreadId,
    callback: AtomicBool,
    restart: AtomicBool,
    dirty: AtomicBool,
    rescan: AtomicBool,
    /// The size that the plugin wants its window to have: the width in the upper half.
    resize: AtomicU64,
    closed: AtomicBool,
    timers: RefCell<Vec<Timer>>,
    last_timer: Cell<u32>,
    files: RefCell<Vec<libc::pollfd>>,
}

struct Timer {
    id: u32,
    every: Duration,
    next: Instant,
}

impl Host {
    fn new() -> Box<Self> {
        let mut host = Box::new(Self {
            raw: clap_host {
                clap_version: CLAP_VERSION,
                host_data: null_mut(),
                name: c"NootTracker".as_ptr(),
                vendor: c"NootTracker".as_ptr(),
                url: c"".as_ptr(),
                version: concat!(env!("CARGO_PKG_VERSION"), "\0").as_ptr().cast(),
                get_extension: Some(host_extension),
                request_restart: Some(request_restart),
                request_process: Some(nothing),
                request_callback: Some(request_callback),
            },
            main: current().id(),
            callback: AtomicBool::new(false),
            restart: AtomicBool::new(false),
            dirty: AtomicBool::new(false),
            rescan: AtomicBool::new(false),
            resize: AtomicU64::new(0),
            closed: AtomicBool::new(false),
            timers: RefCell::default(),
            last_timer: Cell::new(0),
            files: RefCell::default(),
        });
        host.raw.host_data = (&raw mut *host).cast();
        host
    }
}

fn of<'a>(host: *const clap_host) -> &'a Host {
    unsafe { &*(*host).host_data.cast::<Host>() }
}

unsafe extern "C" fn nothing(_: *const clap_host) {}

unsafe extern "C" fn request_restart(host: *const clap_host) {
    of(host).restart.store(true, Relaxed);
}

unsafe extern "C" fn request_callback(host: *const clap_host) {
    of(host).callback.store(true, Relaxed);
}

unsafe extern "C" fn is_main_thread(host: *const clap_host) -> bool {
    current().id() == of(host).main && !MAKES_SOUND.get()
}

unsafe extern "C" fn is_audio_thread(_: *const clap_host) -> bool {
    MAKES_SOUND.get()
}

unsafe extern "C" fn mark_dirty(host: *const clap_host) {
    of(host).dirty.store(true, Relaxed);
}

unsafe extern "C" fn rescan(host: *const clap_host, _: clap_param_rescan_flags) {
    of(host).rescan.store(true, Relaxed);
}

unsafe extern "C" fn clear(_: *const clap_host, _: u32, _: clap_param_clear_flags) {}

unsafe extern "C" fn dialects(_: *const clap_host) -> clap_note_dialect {
    CLAP_NOTE_DIALECT_CLAP | CLAP_NOTE_DIALECT_MIDI
}

unsafe extern "C" fn note_ports_changed(_: *const clap_host, _: u32) {}

unsafe extern "C" fn request_resize(host: *const clap_host, wide: u32, tall: u32) -> bool {
    of(host).resize.store((wide as u64) << 32 | tall as u64, Relaxed);
    true
}

unsafe extern "C" fn cannot(_: *const clap_host) -> bool {
    false
}

unsafe extern "C" fn closed(host: *const clap_host, _: bool) {
    of(host).closed.store(true, Relaxed);
}

unsafe extern "C" fn register_timer(host: *const clap_host, every: u32, id: *mut u32) -> bool {
    let host = of(host);
    let every = Duration::from_millis(every as u64);
    host.last_timer.set(host.last_timer.get() + 1);
    host.timers.borrow_mut().push(Timer { id: host.last_timer.get(), every, next: Instant::now() + every });
    unsafe { *id = host.last_timer.get() };
    true
}

unsafe extern "C" fn unregister_timer(host: *const clap_host, id: u32) -> bool {
    of(host).timers.borrow_mut().retain(|timer| timer.id != id);
    true
}

fn events_of(flags: clap_posix_fd_flags) -> i16 {
    let is = |flag, what| if flags & flag != 0 { what } else { 0 };
    is(CLAP_POSIX_FD_READ, libc::POLLIN) | is(CLAP_POSIX_FD_WRITE, libc::POLLOUT)
}

unsafe extern "C" fn register_fd(host: *const clap_host, fd: i32, flags: clap_posix_fd_flags) -> bool {
    of(host).files.borrow_mut().push(libc::pollfd { fd, events: events_of(flags), revents: 0 });
    true
}

unsafe extern "C" fn modify_fd(host: *const clap_host, fd: i32, flags: clap_posix_fd_flags) -> bool {
    let mut files = of(host).files.borrow_mut();
    files.iter_mut().filter(|file| file.fd == fd).for_each(|file| file.events = events_of(flags));
    true
}

unsafe extern "C" fn unregister_fd(host: *const clap_host, fd: i32) -> bool {
    of(host).files.borrow_mut().retain(|file| file.fd != fd);
    true
}

unsafe extern "C" fn host_extension(_: *const clap_host, name: *const c_char) -> *const c_void {
    static PARAMS: clap_host_params =
        clap_host_params { rescan: Some(rescan), clear: Some(clear), request_flush: Some(nothing) };
    static STATE: clap_host_state = clap_host_state { mark_dirty: Some(mark_dirty) };
    // It can only change while the plugin starts, and it is asked right after that.
    static LATENCY: clap_host_latency = clap_host_latency { changed: Some(nothing) };
    static THREADS: clap_host_thread_check =
        clap_host_thread_check { is_main_thread: Some(is_main_thread), is_audio_thread: Some(is_audio_thread) };
    static NOTES: clap_host_note_ports =
        clap_host_note_ports { supported_dialects: Some(dialects), rescan: Some(note_ports_changed) };
    static GUI: clap_host_gui = clap_host_gui {
        resize_hints_changed: Some(nothing),
        request_resize: Some(request_resize),
        request_show: Some(cannot),
        request_hide: Some(cannot),
        closed: Some(closed),
    };
    static TIMERS: clap_host_timer_support =
        clap_host_timer_support { register_timer: Some(register_timer), unregister_timer: Some(unregister_timer) };
    static FILES: clap_host_posix_fd_support = clap_host_posix_fd_support {
        register_fd: Some(register_fd),
        modify_fd: Some(modify_fd),
        unregister_fd: Some(unregister_fd),
    };
    let extensions: [(&CStr, *const c_void); 8] = [
        (CLAP_EXT_PARAMS, (&raw const PARAMS).cast()),
        (CLAP_EXT_STATE, (&raw const STATE).cast()),
        (CLAP_EXT_LATENCY, (&raw const LATENCY).cast()),
        (CLAP_EXT_THREAD_CHECK, (&raw const THREADS).cast()),
        (CLAP_EXT_NOTE_PORTS, (&raw const NOTES).cast()),
        (CLAP_EXT_GUI, (&raw const GUI).cast()),
        (CLAP_EXT_TIMER_SUPPORT, (&raw const TIMERS).cast()),
        (CLAP_EXT_POSIX_FD_SUPPORT, (&raw const FILES).cast()),
    ];
    let name = unsafe { CStr::from_ptr(name) };
    extensions.iter().find(|(known, _)| *known == name).map_or(null(), |(_, extension)| *extension)
}
