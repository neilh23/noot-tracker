//! Plugins for LADSPA, for the tests of the host. All are in the one file, as `ladspa_descriptor`
//! gives them:
//!
//! - `gain` has one channel. It has a gain, a switch that mutes it, and a reading of its level.
//! - `swap` has two channels in and two out, and puts each side out on the other.
//! - `says` makes sound from nothing: its left side is its "Cutoff", as a share of the frames
//!   a second, and its right side is an eighth of its "Steps".
//! - `sum` has two inputs of one channel, which are not a left and a right, and one channel
//!   out: the two added.
//! - `split` has one channel in and a left and a right out: the sound, and the sound upside
//!   down. It says that it is 12 frames late.
//! - `both` has a left and a right in and one channel out: the two added.
//! - `listens` has a channel in and none out, so there is nothing to hear of it.

use std::ffi::{CString, c_char, c_int, c_ulong, c_void};
use std::path::{Path, PathBuf};
use std::ptr::null_mut;
use std::sync::OnceLock;

/// Puts the plugin file into a folder for LADSPA plugins, for a test: `ladspa/noot_test.so`.
pub fn copy_to(folder: &Path) -> PathBuf {
    let file = folder.join("ladspa").join("noot_test.so");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::copy(crate::built(), &file).unwrap();
    file
}

const INPUT: c_int = 0x1;
const OUTPUT: c_int = 0x2;
const CONTROL: c_int = 0x4;
const AUDIO: c_int = 0x8;

const BELOW: c_int = 0x1;
const ABOVE: c_int = 0x2;
const TOGGLED: c_int = 0x4;
const SAMPLE_RATE: c_int = 0x8;
const LOGARITHMIC: c_int = 0x10;
const INTEGER: c_int = 0x20;
const DEFAULT_LOW: c_int = 0x80;
const DEFAULT_MIDDLE: c_int = 0xC0;
const DEFAULT_1: c_int = 0x240;

#[repr(C)]
struct RangeHint {
    hint: c_int,
    lower: f32,
    upper: f32,
}

#[repr(C)]
pub struct Descriptor {
    unique_id: c_ulong,
    label: *const c_char,
    properties: c_int,
    name: *const c_char,
    maker: *const c_char,
    copyright: *const c_char,
    port_count: c_ulong,
    port_descriptors: *const c_int,
    port_names: *const *const c_char,
    port_range_hints: *const RangeHint,
    implementation_data: *mut c_void,
    instantiate: Option<unsafe extern "C" fn(*const Descriptor, c_ulong) -> *mut c_void>,
    connect_port: Option<unsafe extern "C" fn(*mut c_void, c_ulong, *mut f32)>,
    activate: Option<unsafe extern "C" fn(*mut c_void)>,
    run: Option<unsafe extern "C" fn(*mut c_void, c_ulong)>,
    run_adding: Option<unsafe extern "C" fn(*mut c_void, c_ulong)>,
    set_run_adding_gain: Option<unsafe extern "C" fn(*mut c_void, f32)>,
    deactivate: Option<unsafe extern "C" fn(*mut c_void)>,
    cleanup: Option<unsafe extern "C" fn(*mut c_void)>,
}

/// A plugin that runs: where each of its ports is, and whether the host has switched it on.
struct Running {
    rate: f32,
    ports: [*mut f32; 6],
    active: bool,
}

type Port = (&'static str, c_int, c_int, f32, f32);
type Run = unsafe extern "C" fn(*mut c_void, c_ulong);

/// How many frames late `split` says it is.
pub const LATE: usize = 12;

const PLUGINS: [(&str, &str, &[Port], Run); 7] = [
    (
        "gain",
        "Test gain",
        &[
            ("Input", AUDIO | INPUT, 0, 0.0, 0.0),
            ("Output", AUDIO | OUTPUT, 0, 0.0, 0.0),
            ("Gain", CONTROL | INPUT, BELOW | ABOVE | DEFAULT_1, 0.0, 2.0),
            ("Mute", CONTROL | INPUT, TOGGLED, 0.0, 0.0),
            ("Level", CONTROL | OUTPUT, 0, 0.0, 0.0),
        ],
        gain,
    ),
    (
        "swap",
        "Test swap",
        &[
            ("In left", AUDIO | INPUT, 0, 0.0, 0.0),
            ("In right", AUDIO | INPUT, 0, 0.0, 0.0),
            ("Out left", AUDIO | OUTPUT, 0, 0.0, 0.0),
            ("Out right", AUDIO | OUTPUT, 0, 0.0, 0.0),
        ],
        swap,
    ),
    (
        "says",
        "Test says",
        &[
            ("Out 1", AUDIO | OUTPUT, 0, 0.0, 0.0),
            ("Out 2", AUDIO | OUTPUT, 0, 0.0, 0.0),
            ("Cutoff", CONTROL | INPUT, BELOW | ABOVE | SAMPLE_RATE | LOGARITHMIC | DEFAULT_MIDDLE, 0.001, 0.4),
            ("Steps", CONTROL | INPUT, BELOW | ABOVE | INTEGER | DEFAULT_LOW, 1.0, 8.0),
        ],
        says,
    ),
    (
        "sum",
        "Test sum",
        &[("A", AUDIO | INPUT, 0, 0.0, 0.0), ("B", AUDIO | INPUT, 0, 0.0, 0.0), ("Sum", AUDIO | OUTPUT, 0, 0.0, 0.0)],
        sum,
    ),
    (
        "split",
        "Test split",
        &[
            ("Input", AUDIO | INPUT, 0, 0.0, 0.0),
            ("Out left", AUDIO | OUTPUT, 0, 0.0, 0.0),
            ("Out right", AUDIO | OUTPUT, 0, 0.0, 0.0),
            ("latency", CONTROL | OUTPUT, 0, 0.0, 0.0),
        ],
        split,
    ),
    (
        "both",
        "Test both",
        &[
            ("Left", AUDIO | INPUT, 0, 0.0, 0.0),
            ("Right", AUDIO | INPUT, 0, 0.0, 0.0),
            ("Both", AUDIO | OUTPUT, 0, 0.0, 0.0),
        ],
        sum,
    ),
    ("listens", "Test listens", &[("Input", AUDIO | INPUT, 0, 0.0, 0.0)], listens),
];

/// The frames of a port, and the number a control stands at.
unsafe fn sound<'a>(running: &Running, port: usize, frames: c_ulong) -> &'a mut [f32] {
    unsafe { std::slice::from_raw_parts_mut(running.ports[port], frames as usize) }
}

unsafe fn control(running: &Running, port: usize) -> f32 {
    unsafe { *running.ports[port] }
}

/// A plugin that the host has not switched on makes a sound that no test expects.
unsafe fn running<'a>(instance: *mut c_void) -> &'a Running {
    let running = unsafe { &*instance.cast::<Running>() };
    assert!(running.active, "run before activate");
    running
}

unsafe extern "C" fn gain(instance: *mut c_void, frames: c_ulong) {
    unsafe {
        let running = running(instance);
        let by = if control(running, 3) > 0.0 { 0.0 } else { control(running, 2) };
        let (input, output) = (sound(running, 0, frames), sound(running, 1, frames));
        input.iter().zip(output.iter_mut()).for_each(|(input, output)| *output = input * by);
        *running.ports[4] = output.iter().fold(0.0, |most, x| most.max(x.abs()));
    }
}

unsafe extern "C" fn swap(instance: *mut c_void, frames: c_ulong) {
    unsafe {
        let running = running(instance);
        sound(running, 2, frames).copy_from_slice(sound(running, 1, frames));
        sound(running, 3, frames).copy_from_slice(sound(running, 0, frames));
    }
}

unsafe extern "C" fn says(instance: *mut c_void, frames: c_ulong) {
    unsafe {
        let running = running(instance);
        sound(running, 0, frames).fill(control(running, 2) / running.rate);
        sound(running, 1, frames).fill(control(running, 3) / 8.0);
    }
}

unsafe extern "C" fn sum(instance: *mut c_void, frames: c_ulong) {
    unsafe {
        let running = running(instance);
        let (a, b) = (sound(running, 0, frames), sound(running, 1, frames));
        sound(running, 2, frames).iter_mut().enumerate().for_each(|(i, sum)| *sum = a[i] + b[i]);
    }
}

unsafe extern "C" fn split(instance: *mut c_void, frames: c_ulong) {
    unsafe {
        let running = running(instance);
        let input = sound(running, 0, frames);
        sound(running, 1, frames).copy_from_slice(input);
        sound(running, 2, frames).iter_mut().zip(input).for_each(|(down, input)| *down = -*input);
        *running.ports[3] = LATE as f32;
    }
}

unsafe extern "C" fn listens(_: *mut c_void, _: c_ulong) {}

unsafe extern "C" fn instantiate(_: *const Descriptor, rate: c_ulong) -> *mut c_void {
    Box::into_raw(Box::new(Running { rate: rate as f32, ports: [null_mut(); 6], active: false })).cast()
}

unsafe extern "C" fn connect_port(instance: *mut c_void, port: c_ulong, to: *mut f32) {
    unsafe { (*instance.cast::<Running>()).ports[port as usize] = to };
}

unsafe extern "C" fn activate(instance: *mut c_void) {
    unsafe { (*instance.cast::<Running>()).active = true };
}

unsafe extern "C" fn cleanup(instance: *mut c_void) {
    drop(unsafe { Box::from_raw(instance.cast::<Running>()) });
}

struct All(Vec<Descriptor>);

// What the descriptors point to is never changed.
unsafe impl Sync for All {}
unsafe impl Send for All {}

fn kept(text: &str) -> *const c_char {
    CString::new(text).unwrap().into_raw()
}

fn all() -> &'static All {
    static ALL: OnceLock<All> = OnceLock::new();
    ALL.get_or_init(|| {
        let descriptor = |(number, (label, name, ports, run)): (usize, &(&str, &str, &[Port], Run))| Descriptor {
            unique_id: 9000 + number as c_ulong,
            label: kept(label),
            properties: 0,
            name: kept(name),
            maker: kept("Noot tests"),
            copyright: kept("None"),
            port_count: ports.len() as c_ulong,
            port_descriptors: Vec::leak(ports.iter().map(|port| port.1).collect()).as_ptr(),
            port_names: Vec::leak(ports.iter().map(|port| kept(port.0)).collect()).as_ptr(),
            port_range_hints: Vec::leak(
                ports.iter().map(|port| RangeHint { hint: port.2, lower: port.3, upper: port.4 }).collect(),
            )
            .as_ptr(),
            implementation_data: null_mut(),
            instantiate: Some(instantiate),
            connect_port: Some(connect_port),
            activate: Some(activate),
            run: Some(*run),
            run_adding: None,
            set_run_adding_gain: None,
            deactivate: None,
            cleanup: Some(cleanup),
        };
        All(PLUGINS.iter().enumerate().map(descriptor).collect())
    })
}

/// What a LADSPA host asks a plugin file for: its plugins by number, and nothing after the last.
#[unsafe(no_mangle)]
pub extern "C" fn ladspa_descriptor(index: c_ulong) -> *const Descriptor {
    all().0.get(index as usize).map_or(std::ptr::null(), |descriptor| descriptor)
}
