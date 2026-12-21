//! LADSPA plugins as modules. A LADSPA plugin has sound in, sound out and numbers to set, and
//! nothing else: no notes, no window, and nothing to keep but its settings. A file has one
//! plugin or more, and says what each is like by itself.

use crate::{About, Asks, Format, Plugin, Setting, library};
use noot_module_api::{RawProcess, group};
use std::cell::Cell;
use std::ffi::{CStr, c_char, c_int, c_ulong, c_void};
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::{Mutex, TryLockError};

const INPUT: c_int = 0x1;
const CONTROL: c_int = 0x4;
const AUDIO: c_int = 0x8;

const BELOW: c_int = 0x1;
const ABOVE: c_int = 0x2;
const TOGGLED: c_int = 0x4;
const SAMPLE_RATE: c_int = 0x8;
const LOGARITHMIC: c_int = 0x10;
const INTEGER: c_int = 0x20;
const DEFAULT: c_int = 0x3C0;
const DEFAULT_MINIMUM: c_int = 0x40;
const DEFAULT_LOW: c_int = 0x80;
const DEFAULT_MIDDLE: c_int = 0xC0;
const DEFAULT_HIGH: c_int = 0x100;
const DEFAULT_MAXIMUM: c_int = 0x140;
const DEFAULT_0: c_int = 0x200;
const DEFAULT_1: c_int = 0x240;
const DEFAULT_100: c_int = 0x280;
const DEFAULT_440: c_int = 0x2C0;

/// A whole number with fewer values than this is a switch with a position for each.
const MOST_POSITIONS: f32 = 32.0;
/// The frames a second that a default in Hz is worked out for, where a plugin gives a
/// frequency as a share of the frames a second: what the plugin is like is written down
/// before it is known how fast it will run.
const USUAL_RATE: f32 = 48000.0;

#[repr(C)]
struct RangeHint {
    hint: c_int,
    lower: f32,
    upper: f32,
}

#[repr(C)]
struct Descriptor {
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

struct Port {
    name: String,
    kind: c_int,
    hint: c_int,
    lower: f32,
    upper: f32,
}

impl Port {
    fn is(&self, kind: c_int, input: bool) -> bool {
        self.kind & kind != 0 && (self.kind & INPUT != 0) == input
    }
}

struct Knob {
    port: usize,
    /// For a switch: the value of each position.
    values: Vec<f32>,
    /// The plugin takes it times the frames a second.
    by_rate: bool,
}

/// One or two channels of the plugin that are a port of the module.
struct Side {
    name: String,
    ports: Vec<usize>,
}

fn text(of: *const c_char) -> String {
    if of.is_null() { String::new() } else { unsafe { CStr::from_ptr(of) }.to_string_lossy().trim().to_string() }
}

/// The plugins of a file, each with the name it has in the file.
fn descriptors(path: &Path) -> Result<impl Iterator<Item = (String, &'static Descriptor)>, String> {
    type Find = unsafe extern "C" fn(c_ulong) -> *const Descriptor;
    let find = unsafe { library(path)?.get::<Find>(b"ladspa_descriptor\0") };
    let find = find.map_err(|_| "there is no LADSPA plugin in it")?;
    let all = (0..).map_while(move |index| unsafe { find(index).as_ref::<'static>() });
    Ok(all.map(|descriptor| (text(descriptor.label), descriptor)))
}

fn ports(descriptor: &Descriptor) -> Vec<Port> {
    let port = |index: usize| unsafe {
        let hint = &*descriptor.port_range_hints.add(index);
        Port {
            name: text(*descriptor.port_names.add(index)),
            kind: *descriptor.port_descriptors.add(index),
            hint: hint.hint,
            lower: hint.lower,
            upper: hint.upper,
        }
    };
    (0..descriptor.port_count as usize).map(port).collect()
}

/// The setting of the module for a number that the plugin takes.
fn knob(index: usize, port: &Port) -> (Knob, Setting) {
    let has = |hint: c_int| port.hint & hint != 0;
    let by_rate = has(SAMPLE_RATE);
    let lower = if has(BELOW) { port.lower } else { 0.0 };
    let upper = if has(ABOVE) { port.upper } else { lower + 1.0 };
    // A share of the way from the lower end to the upper one, along the curve of the plugin.
    let between = |share: f32| match has(LOGARITHMIC) && lower > 0.0 && upper > 0.0 {
        true => (lower.ln() * (1.0 - share) + upper.ln() * share).exp(),
        false => lower * (1.0 - share) + upper * share,
    };
    let said = if by_rate { USUAL_RATE } else { 1.0 };
    let default = match port.hint & DEFAULT {
        DEFAULT_MINIMUM => lower,
        DEFAULT_LOW => between(0.25),
        DEFAULT_MIDDLE => between(0.5),
        DEFAULT_HIGH => between(0.75),
        DEFAULT_MAXIMUM => upper,
        DEFAULT_0 => 0.0,
        DEFAULT_1 => 1.0 / said,
        DEFAULT_100 => 100.0 / said,
        DEFAULT_440 => 440.0 / said,
        _ if lower <= 0.0 && upper >= 0.0 => 0.0,
        _ => lower,
    };
    // The ends hold the default. Ends that are no range at all, as a file that is not well
    // made can have them, are made one.
    let (min, max) = (lower.min(default), upper.max(default));
    let (min, max, default) = if max > min { (min, max, default) } else { (0.0, 1.0, 0.0) };

    let values: Vec<f32> = match () {
        _ if has(TOGGLED) => vec![0.0, 1.0],
        _ if has(INTEGER) && !by_rate && (1.0..MOST_POSITIONS).contains(&(max - min)) => {
            (min.round() as i32..=max.round() as i32).map(|at| at as f32).collect()
        }
        _ => Vec::new(),
    };
    let positions: Vec<String> = match has(TOGGLED) {
        true => vec!["Off".into(), "On".into()],
        false => values.iter().map(|value| value.to_string()).collect(),
    };
    let (min, max, default) = match values.is_empty() {
        true => (min, max, default),
        false => (0.0, values.len() as f32 - 1.0, nearest(&values, default) as f32),
    };
    (Knob { port: index, values, by_rate }, Setting { name: port.name.clone(), min, max, default, positions })
}

fn nearest(values: &[f32], to: f32) -> usize {
    let far = |at: &usize| (values[*at] - to).abs();
    (0..values.len()).min_by(|a, b| far(a).total_cmp(&far(b))).unwrap_or(0)
}

fn knobs(ports: &[Port]) -> Vec<(Knob, Setting)> {
    let controls = ports.iter().enumerate().filter(|(_, port)| port.is(CONTROL, true));
    controls.map(|(index, port)| knob(index, port)).collect()
}

/// What two ports are called together, if they are the left and the right side of one sound:
/// their names differ by nothing but a word for the side. A number is such a word only where
/// the two are `alone`, with no third port after them: "Input 1" to "Input 8" are eight
/// sounds. The name is empty where nothing but the word for the side is left of it.
fn pair(left: &str, right: &str, alone: bool) -> Option<String> {
    let (lower_left, lower_right) = (left.to_ascii_lowercase(), right.to_ascii_lowercase());
    let same = lower_left.chars().zip(lower_right.chars()).take_while(|(a, b)| a == b);
    let start: usize = same.map(|(a, _)| a.len_utf8()).sum();
    let (rest_left, rest_right) = (&lower_left[start..], &lower_right[start..]);
    let sides = [("left", "right"), ("l", "r"), ("1", "2"), ("", "2")];
    let ends = |(l, r): &(&str, &str)| {
        let (after_left, after_right) = (rest_left.strip_prefix(l)?, rest_right.strip_prefix(r)?);
        (after_left == after_right).then_some(after_left)
    };
    let end = sides[..if alone { 4 } else { 2 }].iter().find_map(ends)?;
    // "Left in" and "Right in" are "In" together, "Out L" and "Out R" are "Out". The one
    // letter that is left of "Lt" and "Rt" is no name.
    let name = format!("{}{}", &left[..start], &left[left.len() - end.len()..]);
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    let name = name.trim_matches(|c: char| !c.is_alphanumeric());
    let mut letters = name.chars();
    Some(match letters.next() {
        Some(first) if name.len() > 1 => first.to_uppercase().chain(letters).collect(),
        _ => String::new(),
    })
}

/// The sound ports of one side. Two that are next to each other, and are the left and the
/// right of one sound, are one port of the module. Any other is a port by itself.
fn sides(ports: &[Port], input: bool) -> Vec<Side> {
    let sound: Vec<usize> = (0..ports.len()).filter(|index| ports[*index].is(AUDIO, input)).collect();
    let usual = if input { "In" } else { "Out" };
    let named = |name: String| if name.is_empty() { usual.to_string() } else { name };
    let mut sides = Vec::new();
    let mut at = 0;
    while at < sound.len() {
        let first = &ports[sound[at]].name;
        let both = sound.get(at + 1).and_then(|second| pair(first, &ports[*second].name, sound.len() == 2));
        let ports = &sound[at..at + if both.is_some() { 2 } else { 1 }];
        sides.push(Side { name: named(both.unwrap_or(first.clone())), ports: ports.to_vec() });
        at += ports.len();
    }
    sides
}

/// A plugin with no pair of a left and a right port anywhere has one channel. One that takes
/// sound in is then run twice, once for each side, so that what is on the left stays there.
fn runs_twice(inputs: &[Side], outputs: &[Side]) -> bool {
    !inputs.is_empty() && inputs.iter().chain(outputs).all(|side| side.ports.len() == 1)
}

/// The control output in which a plugin says how many frames late it is.
fn tells_latency(port: &Port) -> bool {
    port.is(CONTROL, false) && ["latency", "_latency"].contains(&port.name.to_lowercase().as_str())
}

/// What the plugin has in the project: the name of its file with the name it has in there. A
/// file can have many plugins, and two files can have one of the same name.
fn id(path: &Path, label: &str) -> String {
    format!("{}:{label}", path.file_stem().unwrap_or_default().to_string_lossy())
}

/// What the plugins of a file are like. One that gives no sound has nothing for the program.
pub fn describe(path: &Path) -> Result<Vec<About>, String> {
    let about = |(label, descriptor): (String, &Descriptor)| {
        let ports = ports(descriptor);
        let names = |input| sides(&ports, input).into_iter().map(|side| side.name).collect::<Vec<_>>();
        let (inputs, outputs) = (names(true), names(false));
        (!outputs.is_empty()).then(|| About {
            format: Format::Ladspa,
            id: id(path, &label),
            name: text(descriptor.name),
            maker: text(descriptor.maker),
            group: if inputs.is_empty() { group::SOURCE } else { group::UNSAID },
            inputs,
            outputs,
            settings: knobs(&ports).into_iter().map(|(_, setting)| setting).collect(),
        })
    };
    Ok(descriptors(path)?.filter_map(about).collect())
}

pub struct Ladspa {
    descriptor: &'static Descriptor,
    ports: Vec<Port>,
    knobs: Vec<Knob>,
    inputs: Vec<Side>,
    outputs: Vec<Side>,
    twice: bool,
    /// Where each setting is to be, in the numbers of the module.
    wanted: Vec<AtomicU32>,
    rate: Cell<f64>,
    late: Cell<u32>,
    run: Mutex<Option<Run>>,
}

/// What there is while the plugin is started.
struct Run {
    /// One, or one for each side.
    instances: Vec<*mut c_void>,
    /// The number of each port that is not sound. The plugin reads and writes them here.
    controls: Vec<f32>,
    /// Silence, then a place for sound that nobody hears, then what each input that is one
    /// channel takes.
    spare: Vec<f32>,
    max_frames: usize,
}

impl Ladspa {
    /// How many audio ports it has in and out, and how many parameters.
    pub fn shape(&self) -> [usize; 3] {
        [self.inputs.len(), self.outputs.len(), self.knobs.len()]
    }

    pub fn new(path: &Path, plugin: &str) -> Result<Self, String> {
        let found = descriptors(path)?.find(|(label, _)| id(path, label) == plugin);
        let (_, descriptor) = found.ok_or_else(|| format!("there is no plugin {plugin} in it any more"))?;
        if descriptor.instantiate.is_none() || descriptor.connect_port.is_none() || descriptor.run.is_none() {
            return Err("it has not all that a LADSPA plugin must have".into());
        }
        let ports = ports(descriptor);
        let (knobs, settings): (Vec<Knob>, Vec<Setting>) = knobs(&ports).into_iter().unzip();
        let (inputs, outputs) = (sides(&ports, true), sides(&ports, false));
        Ok(Self {
            descriptor,
            twice: runs_twice(&inputs, &outputs),
            wanted: settings.iter().map(|setting| AtomicU32::new(setting.default.to_bits())).collect(),
            ports,
            knobs,
            inputs,
            outputs,
            rate: Cell::new(0.0),
            late: Cell::new(0),
            run: Mutex::new(None),
        })
    }

    fn stop(&self) {
        let Some(run) = self.run.lock().unwrap_or_else(|e| e.into_inner()).take() else { return };
        for instance in run.instances {
            unsafe {
                if let Some(deactivate) = self.descriptor.deactivate {
                    deactivate(instance);
                }
                if let Some(cleanup) = self.descriptor.cleanup {
                    cleanup(instance);
                }
            }
        }
    }

    /// How late it is. A plugin says so in a port, which only a run of the plugin sets.
    fn measure(&self, run: &mut Run) -> u32 {
        let Some(port) = self.ports.iter().position(tells_latency) else { return 0 };
        for instance in &run.instances {
            unsafe {
                (self.descriptor.run.unwrap())(*instance, run.max_frames.min(64) as c_ulong);
                if let (Some(stop), Some(start)) = (self.descriptor.deactivate, self.descriptor.activate) {
                    stop(*instance);
                    start(*instance);
                }
            }
        }
        run.controls[port].clamp(0.0, 1e6) as u32
    }

    /// Hands the plugin the numbers as they are wanted now.
    fn set_controls(&self, run: &mut Run) {
        for (knob, wanted) in self.knobs.iter().zip(&self.wanted) {
            let wanted = f32::from_bits(wanted.load(Relaxed));
            let value = knob.values.get(wanted.round() as usize).copied().unwrap_or(wanted);
            run.controls[knob.port] = if knob.by_rate { value * self.rate.get() as f32 } else { value };
        }
    }

    unsafe fn make_sound(&self, run: &mut Run, raw: &RawProcess) {
        let frames = raw.frames as usize;
        let connect = self.descriptor.connect_port.unwrap();
        self.set_controls(run);
        for (at, side) in self.inputs.iter().enumerate() {
            let sound = unsafe { *raw.inputs.add(at) }.cast_mut();
            match (&side.ports[..], self.twice) {
                (&[left, right], _) => unsafe {
                    connect(run.instances[0], left as c_ulong, sound);
                    connect(run.instances[0], right as c_ulong, sound.add(frames));
                },
                (&[one], true) => unsafe {
                    connect(run.instances[0], one as c_ulong, sound);
                    connect(run.instances[1], one as c_ulong, sound.add(frames));
                },
                (&[one], false) => {
                    let both = &mut run.spare[(2 + at) * run.max_frames..][..frames];
                    for (frame, both) in both.iter_mut().enumerate() {
                        *both = unsafe { *sound.add(frame) + *sound.add(frames + frame) } / 2.0;
                    }
                    unsafe { connect(run.instances[0], one as c_ulong, both.as_mut_ptr()) };
                }
                _ => unreachable!("a side has one port or two"),
            }
        }
        for (at, side) in self.outputs.iter().enumerate() {
            let sound = unsafe { *raw.outputs.add(at) };
            for (channel, port) in side.ports.iter().enumerate() {
                unsafe { connect(run.instances[0], *port as c_ulong, sound.add(channel * frames)) };
            }
            if self.twice {
                unsafe { connect(run.instances[1], side.ports[0] as c_ulong, sound.add(frames)) };
            }
        }
        for instance in &run.instances {
            unsafe { (self.descriptor.run.unwrap())(*instance, raw.frames as c_ulong) };
        }
        // The one channel of a plugin that ran once is on both sides.
        let alone = |side: &Side| side.ports.len() == 1 && !self.twice;
        for at in (0..self.outputs.len()).filter(|at| alone(&self.outputs[*at])) {
            let sound = unsafe { *raw.outputs.add(at) };
            unsafe { sound.add(frames).copy_from_nonoverlapping(sound, frames) };
        }
    }
}

impl Plugin for Ladspa {
    fn start(&self, rate: f64, max_frames: u32) -> Result<(), String> {
        self.stop();
        self.rate.set(rate);
        let max_frames = max_frames as usize;
        let mut run = Run {
            instances: Vec::new(),
            controls: vec![0.0; self.ports.len()],
            spare: vec![0.0; (2 + self.inputs.len()) * max_frames],
            max_frames,
        };
        self.set_controls(&mut run);
        let connect = self.descriptor.connect_port.unwrap();
        for _ in 0..if self.twice { 2 } else { 1 } {
            let instance = unsafe { (self.descriptor.instantiate.unwrap())(self.descriptor, rate as c_ulong) };
            if instance.is_null() {
                *self.run.lock().unwrap_or_else(|e| e.into_inner()) = Some(run);
                self.stop();
                return Err("it did not start".into());
            }
            run.instances.push(instance);
            // Sound that is led nowhere yet: silence in, and what comes out is not heard.
            for (index, port) in self.ports.iter().enumerate() {
                let to = match port.kind & AUDIO != 0 {
                    true => unsafe { run.spare.as_mut_ptr().add(if port.is(AUDIO, true) { 0 } else { max_frames }) },
                    false => &raw mut run.controls[index],
                };
                unsafe { connect(instance, index as c_ulong, to) };
            }
            if let Some(activate) = self.descriptor.activate {
                unsafe { activate(instance) };
            }
        }
        self.late.set(self.measure(&mut run));
        *self.run.lock().unwrap_or_else(|e| e.into_inner()) = Some(run);
        Ok(())
    }

    fn latency(&self) -> u32 {
        self.late.get()
    }

    fn value(&self, param: usize) -> f32 {
        self.wanted.get(param).map_or(f32::NAN, |wanted| f32::from_bits(wanted.load(Relaxed)))
    }

    fn text(&self, param: usize, value: f32) -> Option<String> {
        let by_rate = self.knobs.get(param)?.by_rate && self.rate.get() > 0.0;
        by_rate.then(|| format!("{:.0} Hz", value as f64 * self.rate.get()))
    }

    fn save(&self) -> Option<Vec<u8>> {
        None
    }

    fn load(&self, _: &[u8]) -> bool {
        false
    }

    fn has_window(&self) -> bool {
        false
    }

    fn open_window(&self, _: &str) -> Result<(), String> {
        Err("it has no window".into())
    }

    fn close_window(&self) {}

    fn take_window_away(&self) {}

    fn window_is_open(&self) -> bool {
        false
    }

    fn idle(&self) -> Asks {
        Asks::default()
    }

    unsafe fn process(&self, raw: &RawProcess, set: &[(usize, f32)], _: &mut dyn FnMut(usize, f32)) -> bool {
        for (param, value) in set {
            self.wanted[*param].store(value.to_bits(), Relaxed);
        }
        let mut run = match self.run.try_lock() {
            Ok(run) => run,
            Err(TryLockError::Poisoned(run)) => run.into_inner(),
            // It is being started again.
            Err(TryLockError::WouldBlock) => {
                for port in 0..self.outputs.len() {
                    unsafe { (*raw.outputs.add(port)).write_bytes(0, raw.frames as usize * 2) };
                }
                return true;
            }
        };
        match &mut *run {
            Some(run) => {
                unsafe { self.make_sound(run, raw) };
                true
            }
            None => false,
        }
    }
}

impl Drop for Ladspa {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::pair;

    #[test]
    fn two_ports_are_one_when_their_names_differ_by_the_side_only() {
        let together = |left, right| pair(left, right, true);
        assert_eq!(together("Left input", "Right input").as_deref(), Some("Input"));
        assert_eq!(together("Output L", "Output R").as_deref(), Some("Output"));
        assert_eq!(together("In (L)", "In (R)").as_deref(), Some("In"));
        assert_eq!(together("Out 1", "Out 2").as_deref(), Some("Out"));
        assert_eq!(together("Output", "Output2").as_deref(), Some("Output"));
        assert_eq!(together("Input A left", "Input A right").as_deref(), Some("Input A"));
        assert_eq!(together("Lt", "Rt").as_deref(), Some(""), "the two are one, with no name of their own");

        assert_eq!(together("Side-chain", "Input"), None);
        assert_eq!(together("Formant-in", "Carrier-in"), None);
        assert_eq!(together("Input", "Modulator"), None);
        assert_eq!(together("A", "B"), None);
        assert_eq!(together("Input low", "Input rear"), None);
    }

    #[test]
    fn a_number_does_not_make_two_ports_one_where_more_ports_come_after_them() {
        assert_eq!(pair("Input 1", "Input 2", false), None);
        assert_eq!(pair("Left in 1", "Right in 1", false).as_deref(), Some("In 1"));
    }
}
