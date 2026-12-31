//! A plugin file for the tests of the program: small plugins that do what real ones do, so
//! that the adapters have something to be tried on. Those for LV2 are in `lv2`, those for
//! VST3 in `vst3` and those for LADSPA in `ladspa`. These are for CLAP:
//!
//! - `test.sine` is an instrument. Each note is a sine at its own pitch. Beside its parameters
//!   it keeps a number of octaves, which only its "Octave up" button changes.
//! - `test.gain` is an effect that is 32 frames late. It can move its own gain, fail with a
//!   crash, and ask to be started again. It keeps the number of octaves too, and is that many
//!   times 32 frames later, by the number that it has when it is started: like many real
//!   plugins, it cannot change how late it is while it runs.

pub mod ladspa;
pub mod lv2;
pub mod vst2;
pub mod vst3;

use clap_sys::entry::clap_plugin_entry;
use clap_sys::events::*;
use clap_sys::ext::audio_ports::*;
use clap_sys::ext::latency::{CLAP_EXT_LATENCY, clap_plugin_latency};
use clap_sys::ext::note_ports::*;
use clap_sys::ext::params::*;
use clap_sys::ext::state::{CLAP_EXT_STATE, clap_host_state, clap_plugin_state};
use clap_sys::ext::thread_check::{CLAP_EXT_THREAD_CHECK, clap_host_thread_check};
use clap_sys::factory::plugin_factory::{CLAP_PLUGIN_FACTORY_ID, clap_plugin_factory};
use clap_sys::host::clap_host;
use clap_sys::plugin::{clap_plugin, clap_plugin_descriptor};
use clap_sys::process::{CLAP_PROCESS_CONTINUE, clap_process, clap_process_status};
use clap_sys::stream::{clap_istream, clap_ostream};
use clap_sys::version::CLAP_VERSION;
use std::ffi::{CStr, c_char, c_void};
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};

/// How many frames late the gain is.
pub const LATE: usize = 32;

/// The plugin file. Cargo has built it before a test runs. It is the newest of those in the
/// folders that it has built this crate in.
fn built() -> PathBuf {
    let test_program = std::env::current_exe().unwrap();
    let builds = test_program.ancestors().nth(4).unwrap().join("noot-test-plugin");
    let name = if cfg!(windows) { "out/noot_test_plugin.dll" } else { "out/libnoot_test_plugin.so" };
    let file = |build: std::io::Result<std::fs::DirEntry>| build.unwrap().path().join(name);
    let built = std::fs::read_dir(builds).unwrap().map(file).filter(|file| file.exists());
    built.max_by_key(|file| file.metadata().unwrap().modified().unwrap()).unwrap()
}

/// Puts the plugin file into a folder, for a test: `test.clap`.
pub fn copy_to(folder: &Path) -> PathBuf {
    std::fs::create_dir_all(folder).unwrap();
    std::fs::copy(built(), folder.join("test.clap")).unwrap();
    folder.join("test.clap")
}

struct Param {
    id: u32,
    name: &'static str,
    min: f64,
    max: f64,
    default: f64,
    positions: &'static [&'static str],
}

const LEVEL: u32 = 10;
const SHAPE: u32 = 20;
const OCTAVE_UP: u32 = 30;
const GAIN: u32 = 5;
const MOVES: u32 = 6;
const CRASH: u32 = 7;
const RESTART: u32 = 8;

const SINE: &[Param] = &[
    Param { id: LEVEL, name: "Level", min: 0.0, max: 1.0, default: 0.5, positions: &[] },
    // Its first position is 1, not 0.
    Param { id: SHAPE, name: "Shape", min: 1.0, max: 2.0, default: 1.0, positions: &["Sine", "Square"] },
    Param { id: OCTAVE_UP, name: "Octave up", min: 0.0, max: 1.0, default: 0.0, positions: &["Off", "On"] },
];
const EFFECT: &[Param] = &[
    Param { id: GAIN, name: "Gain", min: 0.0, max: 2.0, default: 1.0, positions: &[] },
    Param { id: MOVES, name: "Moves its gain", min: 0.0, max: 1.0, default: 0.0, positions: &["Off", "On"] },
    Param { id: CRASH, name: "Crash", min: 0.0, max: 1.0, default: 0.0, positions: &["Off", "On"] },
    Param { id: RESTART, name: "Starts again", min: 0.0, max: 1.0, default: 0.0, positions: &["Off", "On"] },
];

struct Voice {
    id: i32,
    key: i16,
    tuning: f64,
    velocity: f64,
    phase: f64,
}

struct Plugin {
    host: *const clap_host,
    params: &'static [Param],
    /// As the bits of an f64 each: the main thread and the audio thread both look at them.
    values: [AtomicU64; 4],
    octaves: AtomicU64,
    pressed: AtomicBool,
    rate: f64,
    late: u32,
    voices: Vec<Voice>,
    held: [Vec<f32>; 2],
}

unsafe fn of<'a>(plugin: *const clap_plugin) -> &'a mut Plugin {
    unsafe { &mut *(*plugin).plugin_data.cast::<Plugin>() }
}

impl Plugin {
    fn value(&self, id: u32) -> f64 {
        let at = self.params.iter().position(|param| param.id == id).unwrap();
        f64::from_bits(self.values[at].load(SeqCst))
    }

    fn set(&self, id: u32, value: f64) -> f64 {
        let at = self.params.iter().position(|param| param.id == id).unwrap();
        f64::from_bits(self.values[at].swap(value.to_bits(), SeqCst))
    }

    unsafe fn host_extension<T>(&self, name: &CStr) -> Option<&'static T> {
        unsafe { ((*self.host).get_extension?)(self.host, name.as_ptr()).cast::<T>().as_ref() }
    }

    /// The program must call each thing from the right thread.
    fn must_be_on(&self, audio_thread: bool) {
        let check = unsafe { self.host_extension::<clap_host_thread_check>(CLAP_EXT_THREAD_CHECK) }.unwrap();
        let is = if audio_thread { check.is_audio_thread } else { check.is_main_thread };
        assert!(unsafe { is.unwrap()(self.host) }, "called from the wrong thread");
    }
}

const STEREO: &CStr = c"stereo";
const FEATURES: [&[&CStr]; 2] = [&[c"instrument", c"synthesizer", STEREO], &[c"audio-effect", c"distortion", STEREO]];

struct Shared<T>(T);
unsafe impl<T> Sync for Shared<T> {}

const fn descriptor(id: &'static CStr, name: &'static CStr, features: *const *const c_char) -> clap_plugin_descriptor {
    let none = c"".as_ptr();
    clap_plugin_descriptor {
        clap_version: CLAP_VERSION,
        id: id.as_ptr(),
        name: name.as_ptr(),
        vendor: c"Noot tests".as_ptr(),
        url: none,
        manual_url: none,
        support_url: none,
        version: c"1.0".as_ptr(),
        description: none,
        features,
    }
}

static SINE_FEATURES: Shared<[*const c_char; 4]> =
    Shared([FEATURES[0][0].as_ptr(), FEATURES[0][1].as_ptr(), FEATURES[0][2].as_ptr(), null()]);
static GAIN_FEATURES: Shared<[*const c_char; 4]> =
    Shared([FEATURES[1][0].as_ptr(), FEATURES[1][1].as_ptr(), FEATURES[1][2].as_ptr(), null()]);
static PLUGINS: [clap_plugin_descriptor; 2] = [
    descriptor(c"test.sine", c"Test sine", SINE_FEATURES.0.as_ptr()),
    descriptor(c"test.gain", c"Test gain", GAIN_FEATURES.0.as_ptr()),
];

#[unsafe(no_mangle)]
pub static clap_entry: clap_plugin_entry = clap_plugin_entry {
    clap_version: CLAP_VERSION,
    init: Some(entry_init),
    deinit: Some(entry_deinit),
    get_factory: Some(get_factory),
};

unsafe extern "C" fn entry_init(_: *const c_char) -> bool {
    true
}

unsafe extern "C" fn entry_deinit() {}

unsafe extern "C" fn get_factory(id: *const c_char) -> *const c_void {
    static FACTORY: clap_plugin_factory = clap_plugin_factory {
        get_plugin_count: Some(plugin_count),
        get_plugin_descriptor: Some(plugin_descriptor),
        create_plugin: Some(create_plugin),
    };
    if unsafe { CStr::from_ptr(id) } == CLAP_PLUGIN_FACTORY_ID { (&raw const FACTORY).cast() } else { null() }
}

unsafe extern "C" fn plugin_count(_: *const clap_plugin_factory) -> u32 {
    PLUGINS.len() as u32
}

unsafe extern "C" fn plugin_descriptor(_: *const clap_plugin_factory, index: u32) -> *const clap_plugin_descriptor {
    PLUGINS.get(index as usize).map_or(null(), |plugin| plugin)
}

unsafe extern "C" fn create_plugin(
    _: *const clap_plugin_factory,
    host: *const clap_host,
    id: *const c_char,
) -> *const clap_plugin {
    let id = unsafe { CStr::from_ptr(id) };
    let Some(desc) = PLUGINS.iter().find(|plugin| unsafe { CStr::from_ptr(plugin.id) } == id) else { return null() };
    let params = if id == c"test.sine" { SINE } else { EFFECT };
    let value = |at: usize| AtomicU64::new(params.get(at).map_or(0.0, |param: &Param| param.default).to_bits());
    let data = Plugin {
        host,
        params,
        values: [0, 1, 2, 3].map(value),
        octaves: AtomicU64::new(0),
        pressed: AtomicBool::new(false),
        rate: 0.0,
        late: LATE as u32,
        voices: Vec::with_capacity(64),
        held: [vec![0.0; LATE], vec![0.0; LATE]],
    };
    Box::into_raw(Box::new(clap_plugin {
        desc,
        plugin_data: Box::into_raw(Box::new(data)).cast(),
        init: Some(init),
        destroy: Some(destroy),
        activate: Some(activate),
        deactivate: Some(deactivate),
        start_processing: Some(start_processing),
        stop_processing: Some(stop_processing),
        reset: Some(reset),
        process: Some(process),
        get_extension: Some(get_extension),
        on_main_thread: Some(on_main_thread),
    }))
}

unsafe extern "C" fn init(plugin: *const clap_plugin) -> bool {
    unsafe { of(plugin) }.must_be_on(false);
    true
}

unsafe extern "C" fn destroy(plugin: *const clap_plugin) {
    unsafe {
        of(plugin).must_be_on(false);
        drop(Box::from_raw((*plugin).plugin_data.cast::<Plugin>()));
        drop(Box::from_raw(plugin.cast_mut()));
    }
}

unsafe extern "C" fn activate(plugin: *const clap_plugin, rate: f64, _: u32, _: u32) -> bool {
    let plugin = unsafe { of(plugin) };
    plugin.must_be_on(false);
    plugin.rate = rate;
    plugin.late = LATE as u32 * (1 + plugin.octaves.load(SeqCst) as u32);
    true
}

unsafe extern "C" fn deactivate(plugin: *const clap_plugin) {
    unsafe { of(plugin) }.must_be_on(false);
}

unsafe extern "C" fn start_processing(plugin: *const clap_plugin) -> bool {
    unsafe { of(plugin) }.must_be_on(true);
    true
}

unsafe extern "C" fn stop_processing(plugin: *const clap_plugin) {
    unsafe { of(plugin) }.must_be_on(true);
}

unsafe extern "C" fn reset(_: *const clap_plugin) {}

/// The button was pressed: everything is an octave higher from now on, and the button is up
/// again.
unsafe extern "C" fn on_main_thread(plugin: *const clap_plugin) {
    let plugin = unsafe { of(plugin) };
    plugin.must_be_on(false);
    if plugin.pressed.swap(false, SeqCst) {
        plugin.octaves.fetch_add(1, SeqCst);
        plugin.set(OCTAVE_UP, 0.0);
        unsafe {
            let state = plugin.host_extension::<clap_host_state>(CLAP_EXT_STATE).unwrap();
            state.mark_dirty.unwrap()(plugin.host);
            let params = plugin.host_extension::<clap_host_params>(CLAP_EXT_PARAMS).unwrap();
            params.rescan.unwrap()(plugin.host, CLAP_PARAM_RESCAN_VALUES);
        }
    }
}

unsafe extern "C" fn process(plugin: *const clap_plugin, process: *const clap_process) -> clap_process_status {
    let (plugin, process) = unsafe { (of(plugin), &*process) };
    plugin.must_be_on(true);
    let frames = process.frames_count as usize;
    let events = unsafe { &*process.in_events };
    let count = unsafe { events.size.unwrap()(events) };
    let mut events = (0..count).map(|at| unsafe { &*events.get.unwrap()(events, at) }).peekable();
    let out = unsafe { &*(*process.audio_outputs).data32.cast::<[*mut f32; 2]>() };
    for frame in 0..frames {
        while let Some(event) = events.next_if(|event| event.time as usize <= frame) {
            unsafe { take(plugin, event, process) };
        }
        if plugin.params.len() == SINE.len() {
            let up = plugin.octaves.load(SeqCst) as f64;
            let (level, square) = (plugin.value(LEVEL), plugin.value(SHAPE) > 1.5);
            let rate = plugin.rate;
            let sound: f64 = plugin
                .voices
                .iter_mut()
                .map(|voice| {
                    let pitch = 440.0 * 2f64.powf((voice.key as f64 + voice.tuning - 69.0) / 12.0 + up);
                    voice.phase = (voice.phase + pitch / rate).fract();
                    let wave = (voice.phase * std::f64::consts::TAU).sin();
                    voice.velocity * if square { wave.signum() } else { wave }
                })
                .sum();
            out.iter().for_each(|side| unsafe { *side.add(frame) = (sound * level) as f32 });
        } else {
            let input = unsafe { &*(*process.audio_inputs).data32.cast::<[*mut f32; 2]>() };
            let gain = plugin.value(GAIN) as f32;
            for side in 0..2 {
                let held = &mut plugin.held[side];
                held.push(unsafe { *input[side].add(frame) });
                unsafe { *out[side].add(frame) = held.remove(0) * gain };
            }
        }
    }
    CLAP_PROCESS_CONTINUE
}

unsafe fn take(plugin: &mut Plugin, event: &clap_event_header, process: &clap_process) {
    let event: *const clap_event_header = event;
    match unsafe { (*event).type_ } {
        CLAP_EVENT_NOTE_ON => {
            let note = unsafe { &*event.cast::<clap_event_note>() };
            let (id, key, velocity) = (note.note_id, note.key, note.velocity);
            plugin.voices.push(Voice { id, key, tuning: 0.0, velocity, phase: 0.0 });
        }
        CLAP_EVENT_NOTE_OFF | CLAP_EVENT_NOTE_CHOKE => {
            let id = unsafe { (*event.cast::<clap_event_note>()).note_id };
            plugin.voices.retain(|voice| id >= 0 && voice.id != id);
        }
        CLAP_EVENT_NOTE_EXPRESSION => {
            let change = unsafe { &*event.cast::<clap_event_note_expression>() };
            if change.expression_id == CLAP_NOTE_EXPRESSION_TUNING {
                let voices = plugin.voices.iter_mut().filter(|voice| voice.id == change.note_id);
                voices.for_each(|voice| voice.tuning = change.value);
            }
        }
        CLAP_EVENT_PARAM_VALUE => {
            let change = unsafe { &*event.cast::<clap_event_param_value>() };
            let was = plugin.set(change.param_id, change.value);
            if was < 0.5 && change.value > 0.5 {
                unsafe { switched_on(plugin, change.param_id, change, process) };
            }
        }
        _ => {}
    }
}

unsafe fn switched_on(plugin: &mut Plugin, param: u32, change: &clap_event_param_value, process: &clap_process) {
    let host = unsafe { &*plugin.host };
    match param {
        OCTAVE_UP if plugin.params.len() == SINE.len() => {
            plugin.pressed.store(true, SeqCst);
            unsafe { host.request_callback.unwrap()(host) };
        }
        MOVES if plugin.params.len() == EFFECT.len() => {
            plugin.set(GAIN, 0.25);
            let moved = clap_event_param_value { param_id: GAIN, value: 0.25, cookie: null_mut(), ..*change };
            let out = unsafe { &*process.out_events };
            unsafe { out.try_push.unwrap()(out, (&raw const moved).cast()) };
        }
        CRASH => unsafe { null_mut::<u32>().write_volatile(1) },
        RESTART => unsafe { host.request_restart.unwrap()(host) },
        _ => {}
    }
}

unsafe extern "C" fn get_extension(plugin: *const clap_plugin, name: *const c_char) -> *const c_void {
    static PARAMS: clap_plugin_params = clap_plugin_params {
        count: Some(param_count),
        get_info: Some(param_info),
        get_value: Some(param_value),
        value_to_text: Some(value_to_text),
        text_to_value: None,
        flush: None,
    };
    static STATE: clap_plugin_state = clap_plugin_state { save: Some(save), load: Some(load) };
    static PORTS: clap_plugin_audio_ports = clap_plugin_audio_ports { count: Some(port_count), get: Some(port) };
    static NOTES: clap_plugin_note_ports = clap_plugin_note_ports { count: Some(note_count), get: Some(note_port) };
    static LATENCY: clap_plugin_latency = clap_plugin_latency { get: Some(latency) };
    let instrument = unsafe { of(plugin) }.params.len() == SINE.len();
    match unsafe { CStr::from_ptr(name) } {
        name if name == CLAP_EXT_PARAMS => (&raw const PARAMS).cast(),
        name if name == CLAP_EXT_STATE => (&raw const STATE).cast(),
        name if name == CLAP_EXT_AUDIO_PORTS => (&raw const PORTS).cast(),
        name if name == CLAP_EXT_NOTE_PORTS && instrument => (&raw const NOTES).cast(),
        name if name == CLAP_EXT_LATENCY && !instrument => (&raw const LATENCY).cast(),
        _ => null(),
    }
}

unsafe extern "C" fn latency(plugin: *const clap_plugin) -> u32 {
    unsafe { of(plugin) }.late
}

fn write(to: &mut [c_char], text: &str) {
    to.iter_mut().zip(text.bytes().chain([0])).for_each(|(to, byte)| *to = byte as c_char);
}

unsafe extern "C" fn port_count(plugin: *const clap_plugin, input: bool) -> u32 {
    (!input || unsafe { of(plugin) }.params.len() == EFFECT.len()) as u32
}

unsafe extern "C" fn port(_: *const clap_plugin, _: u32, input: bool, info: *mut clap_audio_port_info) -> bool {
    let info = unsafe { &mut *info };
    info.channel_count = 2;
    info.port_type = STEREO.as_ptr();
    write(&mut info.name, if input { "Sound in" } else { "Sound out" });
    true
}

unsafe extern "C" fn note_count(_: *const clap_plugin, input: bool) -> u32 {
    input as u32
}

unsafe extern "C" fn note_port(_: *const clap_plugin, _: u32, input: bool, info: *mut clap_note_port_info) -> bool {
    unsafe { (*info).supported_dialects = CLAP_NOTE_DIALECT_CLAP };
    input
}

unsafe extern "C" fn param_count(plugin: *const clap_plugin) -> u32 {
    unsafe { of(plugin) }.params.len() as u32
}

unsafe extern "C" fn param_info(plugin: *const clap_plugin, index: u32, info: *mut clap_param_info) -> bool {
    let (Some(param), info) = (unsafe { of(plugin) }.params.get(index as usize), unsafe { &mut *info }) else {
        return false;
    };
    info.id = param.id;
    info.flags = CLAP_PARAM_IS_AUTOMATABLE | if param.positions.is_empty() { 0 } else { CLAP_PARAM_IS_STEPPED };
    // Some real plugins give 0 as the default of every parameter. The gain does that.
    let default = if param.id == GAIN { 0.0 } else { param.default };
    (info.min_value, info.max_value, info.default_value) = (param.min, param.max, default);
    write(&mut info.name, param.name);
    true
}

unsafe extern "C" fn param_value(plugin: *const clap_plugin, id: u32, value: *mut f64) -> bool {
    unsafe { *value = of(plugin).value(id) };
    true
}

unsafe extern "C" fn value_to_text(
    plugin: *const clap_plugin,
    id: u32,
    value: f64,
    to: *mut c_char,
    room: u32,
) -> bool {
    let param = unsafe { of(plugin) }.params.iter().find(|param| param.id == id).unwrap();
    let text = match param.positions.get((value - param.min) as usize) {
        Some(position) => position.to_string(),
        None => format!("{:.0} of 100", value * 100.0),
    };
    write(unsafe { std::slice::from_raw_parts_mut(to, room as usize) }, &text);
    true
}

/// The octaves, and then the parameters.
unsafe extern "C" fn save(plugin: *const clap_plugin, stream: *const clap_ostream) -> bool {
    let plugin = unsafe { of(plugin) };
    plugin.must_be_on(false);
    let numbers = std::iter::once(&plugin.octaves).chain(&plugin.values);
    let bytes: Vec<u8> = numbers.flat_map(|number| number.load(SeqCst).to_le_bytes()).collect();
    let stream = unsafe { &*stream };
    unsafe { stream.write.unwrap()(stream, bytes.as_ptr().cast(), bytes.len() as u64) == bytes.len() as i64 }
}

unsafe extern "C" fn load(plugin: *const clap_plugin, stream: *const clap_istream) -> bool {
    let plugin = unsafe { of(plugin) };
    plugin.must_be_on(false);
    let stream = unsafe { &*stream };
    for number in std::iter::once(&plugin.octaves).chain(&plugin.values) {
        let mut bytes = [0; 8];
        if unsafe { stream.read.unwrap()(stream, bytes.as_mut_ptr().cast(), 8) } != 8 {
            return false;
        }
        number.store(u64::from_le_bytes(bytes), SeqCst);
    }
    true
}
