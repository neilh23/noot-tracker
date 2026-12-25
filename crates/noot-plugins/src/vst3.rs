//! VST3: https://steinbergmedia.github.io/vst3_dev_portal
//!
//! A plugin has two parts: the processor, which makes the sound, and the controller, which
//! has the parameters and the window. They can be one object or two. The program carries each
//! change of a parameter from one to the other.

// The numbers that name kinds, sides and flags are signed on Windows, and not on Linux.
#![allow(clippy::unnecessary_cast)]

mod host;

use crate::notes::{Notes, Voice, send};
use crate::sound::Sides;
use crate::{About, Asks, Format, Plugin, Setting, library};
use host::{Changes, Dial, Dials, Events, Host, NOTHING, Stream, taken};
use noot_io::{PluginWindow, WindowEvent};
use noot_module_api::{
    ALL_NOTES_OFF, Event, NOTE_CUT, NOTE_OFF, NOTE_ON, NOTE_PAN, NOTE_VOLUME, RawProcess, Song, group,
};
use std::cell::{Cell, OnceCell, RefCell, UnsafeCell};
use std::ffi::{CString, c_char, c_void};
use std::path::{Path, PathBuf};
use std::ptr::null_mut;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::*};
use vst3::Steinberg::Vst::BusDirections_::{kInput, kOutput};
use vst3::Steinberg::Vst::ControllerNumbers_::kPitchBend;
use vst3::Steinberg::Vst::Event_::EventTypes_::{kNoteExpressionValueEvent, kNoteOffEvent, kNoteOnEvent};
use vst3::Steinberg::Vst::MediaTypes_::{kAudio, kEvent};
use vst3::Steinberg::Vst::NoteExpressionTypeIDs_::{kPanTypeID, kTuningTypeID, kVolumeTypeID};
use vst3::Steinberg::Vst::ParameterInfo_::ParameterFlags_::{kCanAutomate, kIsHidden, kIsReadOnly};
use vst3::Steinberg::Vst::ProcessContext_::StatesAndFlags_ as flags;
use vst3::Steinberg::Vst::RestartFlags_::*;
use vst3::Steinberg::Vst::{Event as TheirEvent, Event_, *};
use vst3::Steinberg::*;
use vst3::{ComPtr, ComWrapper, Interface};

/// Room in a chunk for the notes that the engine sends, and for those that a plugin sends.
const MOST_EVENTS: usize = 1024;
/// A switch has no more positions than this. With more it is a knob.
const MOST_POSITIONS: i32 = 32;

/// The folder of a plugin with its library for a computer like this one.
pub fn inside(path: &Path) -> PathBuf {
    let system = if cfg!(windows) { "win" } else { "linux" };
    path.join("Contents").join(format!("{}-{system}", std::env::consts::ARCH))
}

/// The library of a plugin. On Windows it has the name of the folder, and a plugin can also
/// be that one file with no folder.
fn library_of(path: &Path) -> Option<PathBuf> {
    if cfg!(windows) {
        return Some(if path.is_file() { path.into() } else { inside(path).join(path.file_name()?) });
    }
    Some(inside(path).join(path.file_stem()?).with_added_extension("so"))
}

/// Tells a library that it is loaded, if it wants to know. False if it then refuses to go on.
#[cfg(not(windows))]
fn enter(library: &libloading::Library, file: &Path) -> Result<bool, String> {
    let file = CString::new(file.as_os_str().as_encoded_bytes()).map_err(|e| e.to_string())?;
    // It wants the handle that the system has for it, which is the same each time it is asked.
    let handle = unsafe { libc::dlopen(file.as_ptr(), libc::RTLD_NOW | libc::RTLD_NOLOAD) };
    let enter = unsafe { library.get::<unsafe extern "C" fn(*mut c_void) -> bool>(b"ModuleEntry\0") };
    Ok(enter.map_or(true, |enter| unsafe { enter(handle) }))
}

/// Tells a library that it is loaded, if it wants to know. False if it then refuses to go on.
#[cfg(windows)]
fn enter(library: &libloading::Library, _: &Path) -> Result<bool, String> {
    let enter = unsafe { library.get::<unsafe extern "system" fn() -> bool>(b"InitDll\0") };
    Ok(enter.map_or(true, |enter| unsafe { enter() }))
}

/// The 16 bytes that name a class, in the order that every system but Windows has them in.
/// Windows keeps the first eight the other way round, in three groups. With this, a plugin
/// has the same name in a project on every system. Done twice, it gives the bytes back.
fn in_one_order(mut class: [u8; 16]) -> [u8; 16] {
    if cfg!(windows) {
        class[..4].reverse();
        class[4..6].reverse();
        class[6..8].reverse();
    }
    class
}

/// What a plugin is told that the window is which it is handed.
#[cfg(not(windows))]
const WINDOW_KIND: FIDString = kPlatformTypeX11EmbedWindowID;
#[cfg(windows)]
const WINDOW_KIND: FIDString = kPlatformTypeHWND;

/// The way into a plugin file, and what the file as a whole can ask of the program: some have
/// one event loop there for all their plugins.
type Loaded = (ComPtr<IPluginFactory>, ComWrapper<Host>);

/// Loads a plugin file. That is done once, and it stays for the life of the program.
fn loaded(path: &Path) -> Result<Loaded, String> {
    static LOADED: Mutex<Vec<(PathBuf, Loaded)>> = Mutex::new(Vec::new());
    if let Some((_, loaded)) = LOADED.lock().unwrap().iter().find(|(known, _)| known == path) {
        return Ok(loaded.clone());
    }
    let none = "there is no VST3 plugin in it";
    let file = library_of(path).ok_or(none)?;
    let library = library(&file)?;
    if !enter(library, &file)? {
        return Err("it does not start".into());
    }
    let get = unsafe { library.get::<unsafe extern "system" fn() -> *mut IPluginFactory>(b"GetPluginFactory\0") };
    let factory = unsafe { ComPtr::from_raw(get.map_err(|_| none)?()) }.ok_or(none)?;
    let host = ComWrapper::new(Host::new());
    if let Some(newer) = factory.cast::<IPluginFactory3>() {
        unsafe { newer.setHostContext(host.as_com_ref::<IHostApplication>().unwrap().as_ptr().cast()) };
    }
    let loaded = (factory, host);
    LOADED.lock().unwrap().push((path.into(), loaded.clone()));
    Ok(loaded)
}

/// What each plugin of a file is like.
pub fn describe(path: &Path) -> Result<Vec<About>, String> {
    let (factory, _) = loaded(path)?;
    let mut from: PFactoryInfo = unsafe { std::mem::zeroed() };
    unsafe { factory.getFactoryInfo(&mut from) };
    let mut found = Vec::new();
    for index in 0..unsafe { factory.countClasses() } {
        let mut class: PClassInfo2 = unsafe { std::mem::zeroed() };
        match factory.cast::<IPluginFactory2>() {
            Some(factory) => unsafe { factory.getClassInfo2(index, &mut class) },
            None => {
                let mut older: PClassInfo = unsafe { std::mem::zeroed() };
                let result = unsafe { factory.getClassInfo(index, &mut older) };
                (class.cid, class.category, class.name) = (older.cid, older.category, older.name);
                result
            }
        };
        if text(&class.category) != "Audio Module Class" {
            continue;
        }
        let id: String =
            in_one_order(class.cid.map(|byte| byte as u8)).iter().map(|byte| format!("{byte:02X}")).collect();
        let mut about = Vst3::new(path, &id)?.about(&text(&class.subCategories));
        let maker = if class.vendor[0] == 0 { text(&from.vendor) } else { text(&class.vendor) };
        (about.id, about.name, about.maker) = (id, text(&class.name), maker);
        found.push(about);
    }
    Ok(found)
}

fn text(from: &[c_char]) -> String {
    let bytes: Vec<u8> = from.iter().map(|c| *c as u8).take_while(|c| *c != 0).collect();
    String::from_utf8_lossy(&bytes).into_owned()
}

fn wide_text(from: &[TChar]) -> String {
    let end = from.iter().position(|c| *c == 0).unwrap_or(from.len());
    String::from_utf16_lossy(&from[..end])
}

/// From the words that a plugin has for what it is: `Fx|Delay`.
fn group_of(kinds: &str, plays_notes: bool) -> u32 {
    let is = |names: &[&str]| kinds.split('|').any(|kind| names.contains(&kind));
    match () {
        _ if is(&["Instrument"]) || plays_notes => group::SOURCE,
        _ if is(&["Dynamics"]) => group::DYNAMICS,
        _ if is(&["EQ", "Filter"]) => group::EQ_AND_FILTER,
        _ if is(&["Delay", "Reverb"]) => group::DELAY_AND_REVERB,
        _ if is(&["Distortion"]) => group::DRIVE,
        _ if is(&["Modulation", "Pitch Shift"]) => group::MODULATION,
        _ => group::UTILITY,
    }
}

/// The object of a class, which is asked for by its 16 bytes.
fn make<I: Interface>(factory: &ComPtr<IPluginFactory>, class: &TUID) -> Option<ComPtr<I>> {
    let mut object = null_mut();
    unsafe { factory.createInstance(class.as_ptr(), I::IID.as_ptr().cast(), &mut object) };
    unsafe { ComPtr::from_raw(object.cast::<I>()) }
}

/// VST3 has each parameter from 0 to 1. A switch has its positions at even steps of that.
struct Knob {
    id: ParamID,
    name: String,
    unit: String,
    /// Where it is in a plugin that was just made.
    default: f64,
    positions: Vec<String>,
}

impl Knob {
    /// The number of the module for a value from 0 to 1.
    fn value(&self, normal: f64) -> f32 {
        match self.positions.len() {
            0 => normal as f32,
            count => (normal * (count - 1) as f64).round() as f32,
        }
    }

    fn normal(&self, value: f32) -> f64 {
        let most = self.positions.len().saturating_sub(1).max(1);
        (value as f64 / most as f64).clamp(0.0, 1.0)
    }
}

/// How a plugin takes a note between two keys.
enum Bends {
    /// As an expression of that note.
    Expression,
    /// With the pitch wheel of a channel. The parameter that it is, for each channel.
    Wheel([ParamID; 16]),
    /// With what the note itself says of its tuning, if at all.
    Tuning,
}

struct Controller {
    object: ComPtr<IEditController>,
    /// It is an object of its own, so it is started and ended by itself.
    apart: bool,
}

type Bus = (u32, String);

pub struct Vst3 {
    component: ComPtr<IComponent>,
    processor: ComPtr<IAudioProcessor>,
    controller: Option<Controller>,
    host: ComWrapper<Host>,
    of_file: ComWrapper<Host>,
    knobs: Vec<Knob>,
    inputs: Vec<Bus>,
    outputs: Vec<Bus>,
    takes_notes: bool,
    bends: Bends,
    /// Which expressions of a note it takes, by their number: volume, pan, tuning.
    expressions: [bool; 3],
    window: RefCell<Option<(ComPtr<IPlugView>, PluginWindow)>>,
    /// It was asked for a window, and had none.
    windowless: OnceCell<()>,
    active: Cell<bool>,
    late: Cell<u32>,
    run: UnsafeCell<Run>,
}

/// What belongs to the audio thread.
struct Run {
    rate: f64,
    frame: i64,
    notes: Notes,
    changes: ComWrapper<Changes>,
    told: ComWrapper<Changes>,
    events: ComWrapper<Events>,
    sent: ComWrapper<Events>,
    inputs: Sides,
    outputs: Sides,
    in_buses: Vec<AudioBusBuffers>,
    out_buses: Vec<AudioBusBuffers>,
}

impl Vst3 {
    /// How many audio ports it has in and out, and how many parameters.
    pub fn shape(&self) -> [usize; 3] {
        [self.inputs.len(), self.outputs.len(), self.knobs.len()]
    }

    pub fn new(path: &Path, id: &str) -> Result<Self, String> {
        let (factory, of_file) = loaded(path)?;
        let gone = || format!("there is no plugin {id} in it any more");
        let class = in_one_order(u128::from_str_radix(id, 16).map_err(|_| gone())?.to_be_bytes());
        let class = class.map(|byte| byte as c_char);
        let component = make::<IComponent>(&factory, &class).ok_or_else(gone)?;
        let processor = component.cast::<IAudioProcessor>().ok_or("it makes no sound")?;
        let host = ComWrapper::new(Host::new());
        let context = host.as_com_ref::<IHostApplication>().unwrap().as_ptr().cast();
        if unsafe { component.initialize(context) } != kResultOk {
            return Err("it did not start".into());
        }
        let controller = match component.cast::<IEditController>() {
            Some(object) => Some(Controller { object, apart: false }),
            None => {
                let mut class = [0; 16];
                unsafe { component.getControllerClassId(&mut class) };
                let object = make::<IEditController>(&factory, &class);
                let object = object.filter(|object| unsafe { object.initialize(context) } == kResultOk);
                object.map(|object| Controller { object, apart: true })
            }
        };
        let mut plugin = Self {
            component,
            processor,
            controller,
            host,
            of_file,
            knobs: Vec::new(),
            inputs: Vec::new(),
            outputs: Vec::new(),
            takes_notes: false,
            bends: Bends::Tuning,
            expressions: [false; 3],
            window: RefCell::new(None),
            windowless: OnceCell::new(),
            active: Cell::new(false),
            late: Cell::new(0),
            run: UnsafeCell::new(Run {
                rate: 0.0,
                frame: 0,
                notes: Notes::new(),
                changes: Changes::with_room(0),
                told: Changes::with_room(0),
                events: Events::with_room(0),
                sent: Events::with_room(0),
                inputs: Sides::new(Vec::new(), 0),
                outputs: Sides::new(Vec::new(), 0),
                in_buses: Vec::new(),
                out_buses: Vec::new(),
            }),
        };
        if unsafe { plugin.processor.canProcessSampleSize(SymbolicSampleSizes_::kSample32 as i32) } != kResultOk {
            return Err("it does not take sound as this program has it".into());
        }
        plugin.link_the_parts();
        plugin.read_buses();
        plugin.read_knobs();
        Ok(plugin)
    }

    fn controller(&self) -> Option<&ComPtr<IEditController>> {
        self.controller.as_ref().map(|controller| &controller.object)
    }

    /// The two parts may have more to say to each other than the program knows of.
    fn points(&self) -> Option<[ComPtr<IConnectionPoint>; 2]> {
        let controller = self.controller.as_ref().filter(|controller| controller.apart)?;
        Some([self.component.cast()?, controller.object.cast()?])
    }

    fn link_the_parts(&self) {
        let Some(controller) = self.controller() else { return };
        let handler = self.host.as_com_ref::<IComponentHandler>().unwrap();
        unsafe { controller.setComponentHandler(handler.as_ptr()) };
        if let Some([one, other]) = self.points() {
            unsafe { one.connect(other.as_ptr()) };
            unsafe { other.connect(one.as_ptr()) };
        }
        let state = Stream::new(Vec::new());
        if unsafe { self.component.getState(state.as_com_ref().unwrap().as_ptr()) } == kResultOk {
            state.go_to_the_start();
            unsafe { controller.setComponentState(state.as_com_ref().unwrap().as_ptr()) };
        }
    }

    /// Each audio port is stereo if the plugin agrees.
    fn read_buses(&mut self) {
        let count = |kind, side| unsafe { self.component.getBusCount(kind as i32, side as i32) }.max(0);
        let stereo = |side| vec![SpeakerArr::kStereo; count(kAudio, side) as usize];
        let (mut ins, mut outs) = (stereo(kInput), stereo(kOutput));
        let (in_count, out_count) = (ins.len() as i32, outs.len() as i32);
        unsafe { self.processor.setBusArrangements(ins.as_mut_ptr(), in_count, outs.as_mut_ptr(), out_count) };
        let buses = |side| -> Vec<Bus> {
            let bus = |index| {
                let mut about: BusInfo = unsafe { std::mem::zeroed() };
                unsafe { self.component.getBusInfo(kAudio as i32, side as i32, index, &mut about) };
                (about.channelCount.max(0) as u32, wide_text(&about.name))
            };
            (0..count(kAudio, side)).map(bus).collect()
        };
        (self.inputs, self.outputs, self.takes_notes) = (buses(kInput), buses(kOutput), count(kEvent, kInput) > 0);
    }

    fn read_knobs(&mut self) {
        let mut dials = Vec::new();
        let count = self.controller().map_or(0, |controller| unsafe { controller.getParameterCount() });
        for index in 0..count {
            let mut about: ParameterInfo = unsafe { std::mem::zeroed() };
            if unsafe { self.controller().unwrap().getParameterInfo(index, &mut about) } != kResultOk {
                continue;
            }
            // The others can be set in the window of the plugin, or not at all.
            let shown = about.flags & (kCanAutomate | kIsHidden | kIsReadOnly) == kCanAutomate;
            let mut dial =
                Dial { id: about.id, knob: None, to_processor: NOTHING.into(), to_controller: NOTHING.into() };
            if shown {
                // Not the default that it gives: some give 0 for every parameter. A new module
                // gets its defaults as its settings, and it must sound as a new plugin does.
                let now = unsafe { self.controller().unwrap().getParamNormalized(about.id) };
                let mut knob = Knob {
                    id: about.id,
                    name: wide_text(&about.title),
                    unit: wide_text(&about.units),
                    default: if (0.0..=1.0).contains(&now) { now } else { about.defaultNormalizedValue },
                    positions: Vec::new(),
                };
                if (1..MOST_POSITIONS).contains(&about.stepCount) {
                    let name = |step| self.in_words(&knob, step as f64 / about.stepCount as f64);
                    let names: Option<Vec<String>> = (0..=about.stepCount).map(name).collect();
                    knob.positions = names.unwrap_or_default();
                }
                dial.knob = Some(self.knobs.len());
                self.knobs.push(knob);
            }
            dials.push(dial);
        }
        let places = dials.iter().enumerate().map(|(place, dial)| (dial.id, place)).collect();
        let _ = self.host.dials.set(Dials { list: dials, places, touched: AtomicBool::new(false) });

        let Some(controller) = self.controller() else { return };
        let mut expressions = [false; 3];
        if let Some(notes) = controller.cast::<INoteExpressionController>() {
            for index in 0..unsafe { notes.getNoteExpressionCount(0, 0) } {
                let mut about: NoteExpressionTypeInfo = unsafe { std::mem::zeroed() };
                let there = unsafe { notes.getNoteExpressionInfo(0, 0, index, &mut about) } == kResultOk;
                if let Some(takes) = expressions.get_mut(about.typeId as usize).filter(|_| there) {
                    *takes = true;
                }
            }
        }
        let wheels = || {
            let mapping = controller.cast::<IMidiMapping>()?;
            let mut wheels = [0; 16];
            for (channel, wheel) in wheels.iter_mut().enumerate() {
                let found = unsafe { mapping.getMidiControllerAssignment(0, channel as i16, kPitchBend as i16, wheel) };
                if found != kResultOk {
                    return None;
                }
            }
            Some(wheels)
        };
        self.bends = match expressions[kTuningTypeID as usize] {
            true => Bends::Expression,
            false => wheels().map_or(Bends::Tuning, Bends::Wheel),
        };
        self.expressions = expressions;
    }

    fn dials(&self) -> &Dials {
        self.host.dials.get().expect("they are read as the plugin is made")
    }

    fn in_words(&self, knob: &Knob, normal: f64) -> Option<String> {
        let mut room: String128 = [0; 128];
        let done = unsafe { self.controller()?.getParamStringByValue(knob.id, normal, &mut room) } == kResultOk;
        let words = wide_text(&room);
        let unit = Some(&knob.unit).filter(|unit| !unit.is_empty() && !words.ends_with(unit.as_str()));
        let words = unit.map_or(words.clone(), |unit| format!("{words} {unit}"));
        (done && !words.is_empty()).then_some(words)
    }

    fn about(&self, kinds: &str) -> About {
        let names = |buses: &[Bus]| buses.iter().map(|(_, name)| name.clone()).collect::<Vec<_>>();
        let setting = |knob: &Knob| Setting {
            name: knob.name.clone(),
            min: 0.0,
            max: knob.positions.len().saturating_sub(1).max(1) as f32,
            default: knob.value(knob.default),
            positions: knob.positions.clone(),
        };
        About {
            format: Format::Vst3,
            id: String::new(),
            name: String::new(),
            maker: String::new(),
            group: group_of(kinds, self.takes_notes && self.inputs.is_empty()),
            inputs: names(&self.inputs),
            outputs: names(&self.outputs),
            settings: self.knobs.iter().map(setting).collect(),
        }
    }

    fn look_after_the_window(&self) {
        let resize = self.host.resize.swap(0, Relaxed);
        let mut closed = false;
        if let Some((view, window)) = &*self.window.borrow() {
            if resize != 0 {
                window.resize(((resize >> 32) as u32, resize as u32));
            }
            for event in window.events() {
                match event {
                    WindowEvent::Closed => closed = true,
                    WindowEvent::Resized(wide, tall) => resized(view, (wide, tall)),
                }
            }
        }
        if closed {
            self.close_window();
        }
    }
}

fn view_size(view: &ComPtr<IPlugView>) -> Option<(u32, u32)> {
    let mut size = ViewRect { left: 0, top: 0, right: 0, bottom: 0 };
    let there = unsafe { view.getSize(&mut size) } == kResultOk;
    let (wide, tall) = (size.right - size.left, size.bottom - size.top);
    (there && wide > 0 && tall > 0).then_some((wide as u32, tall as u32))
}

/// The user has made the window another size. The plugin takes the nearest it can.
fn resized(view: &ComPtr<IPlugView>, (wide, tall): (u32, u32)) {
    if view_size(view) == Some((wide, tall)) || unsafe { view.canResize() } != kResultOk {
        return;
    }
    let mut size = ViewRect { left: 0, top: 0, right: wide as i32, bottom: tall as i32 };
    unsafe { view.checkSizeConstraint(&mut size) };
    unsafe { view.onSize(&mut size) };
}

impl Plugin for Vst3 {
    fn loads_before_start(&self) -> bool {
        true
    }

    fn start(&self, rate: f64, max_frames: u32) -> Result<(), String> {
        let run = unsafe { &mut *self.run.get() };
        let sides = |buses: &[Bus]| Sides::new(buses.iter().map(|(count, _)| *count).collect(), max_frames);
        let bus = |(count, channels)| AudioBusBuffers {
            numChannels: count as i32,
            silenceFlags: 0,
            __field0: AudioBusBuffers__type0 { channelBuffers32: channels },
        };
        (run.inputs, run.outputs) = (sides(&self.inputs), sides(&self.outputs));
        run.in_buses = run.inputs.ports().map(bus).collect();
        run.out_buses = run.outputs.ports().map(bus).collect();
        let dials = self.dials().list.len();
        (run.changes, run.told) = (Changes::with_room(dials), Changes::with_room(dials));
        (run.events, run.sent) = (Events::with_room(MOST_EVENTS), Events::with_room(MOST_EVENTS));
        run.rate = rate;

        let mut setup = ProcessSetup {
            processMode: ProcessModes_::kRealtime as i32,
            symbolicSampleSize: SymbolicSampleSizes_::kSample32 as i32,
            maxSamplesPerBlock: max_frames as i32,
            sampleRate: rate,
        };
        // Some do not say that they have nothing to do here, but that they have not done it.
        let fine = |result: tresult| [kResultOk, kNotImplemented].contains(&result);
        if !fine(unsafe { self.processor.setupProcessing(&mut setup) }) {
            return Err(format!("it does not work at {rate} Hz"));
        }
        for (kind, side) in [(kAudio, kInput), (kAudio, kOutput), (kEvent, kInput), (kEvent, kOutput)] {
            let (kind, side) = (kind as i32, side as i32);
            for index in 0..unsafe { self.component.getBusCount(kind, side) } {
                unsafe { self.component.activateBus(kind, side, index, 1) };
            }
        }
        if !fine(unsafe { self.component.setActive(1) }) {
            return Err("it did not start".into());
        }
        unsafe { self.processor.setProcessing(1) };
        self.active.set(true);
        self.host.restart.store(0, Relaxed);
        self.late.set(self.latency());
        Ok(())
    }

    fn latency(&self) -> u32 {
        unsafe { self.processor.getLatencySamples() }
    }

    fn value(&self, param: usize) -> f32 {
        let (Some(knob), Some(controller)) = (self.knobs.get(param), self.controller()) else { return f32::NAN };
        knob.value(unsafe { controller.getParamNormalized(knob.id) })
    }

    fn text(&self, param: usize, value: f32) -> Option<String> {
        let knob = self.knobs.get(param)?;
        self.in_words(knob, knob.normal(value))
    }

    /// The state of the processor with its length before it, and then that of the controller.
    fn save(&self) -> Option<Vec<u8>> {
        let (one, other) = (Stream::new(Vec::new()), Stream::new(Vec::new()));
        if unsafe { self.component.getState(one.as_com_ref().unwrap().as_ptr()) } != kResultOk {
            return None;
        }
        if let Some(controller) = self.controller() {
            unsafe { controller.getState(other.as_com_ref().unwrap().as_ptr()) };
        }
        let (one, other) = (one.bytes(), other.bytes());
        Some([&(one.len() as u64).to_le_bytes(), &one[..], &other[..]].concat())
    }

    fn load(&self, kept: &[u8]) -> bool {
        let Some((length, rest)) = kept.split_first_chunk::<8>() else { return false };
        let Some((one, other)) = rest.split_at_checked(u64::from_le_bytes(*length) as usize) else { return false };
        let (one, other) = (Stream::new(one.to_vec()), Stream::new(other.to_vec()));
        let done = unsafe { self.component.setState(one.as_com_ref().unwrap().as_ptr()) } == kResultOk;
        if let Some(controller) = self.controller() {
            one.go_to_the_start();
            unsafe { controller.setComponentState(one.as_com_ref().unwrap().as_ptr()) };
            unsafe { controller.setState(other.as_com_ref().unwrap().as_ptr()) };
        }
        done
    }

    fn keeps_without_saying(&self) -> bool {
        true
    }

    /// To make a window only to see whether there is one takes too long. So there is one until
    /// it turns out that there is none.
    fn has_window(&self) -> bool {
        self.controller.is_some() && self.windowless.get().is_none()
    }

    fn open_window(&self, title: &str) -> Result<(), String> {
        if self.window_is_open() {
            return Ok(());
        }
        let view = self.controller().map(|controller| unsafe { controller.createView(ViewType::kEditor) });
        let view = view.and_then(|view| unsafe { ComPtr::from_raw(view) });
        let Some(view) = view.filter(|view| unsafe { view.isPlatformTypeSupported(WINDOW_KIND) } == kResultOk) else {
            let _ = self.windowless.set(());
            return Err("it has no window".into());
        };
        let window = PluginWindow::new(title, view_size(&view).unwrap_or((640, 480)))?;
        unsafe { view.setFrame(self.host.as_com_ref::<IPlugFrame>().unwrap().as_ptr()) };
        if unsafe { view.attached(window.handle(), WINDOW_KIND) } != kResultOk {
            unsafe { view.setFrame(null_mut()) };
            return Err("it does not draw in the window it is given".into());
        }
        // Some know how big they are only now.
        if let Some(size) = view_size(&view) {
            window.resize(size);
        }
        window.show();
        self.window.replace(Some((view, window)));
        Ok(())
    }

    fn close_window(&self) {
        // The plugin lets go of the window before it goes.
        let Some((view, window)) = self.window.take() else { return };
        unsafe { view.removed() };
        unsafe { view.setFrame(null_mut()) };
        drop(view);
        drop(window);
    }

    fn take_window_away(&self) {
        // The call that crashed may have left it borrowed, and is never coming back.
        if let Some((view, window)) = unsafe { (*self.window.as_ptr()).take() } {
            std::mem::forget(view);
            drop(window);
        }
    }

    fn window_is_open(&self) -> bool {
        self.window.borrow().is_some()
    }

    fn window_is_docked(&self) -> Option<bool> {
        self.window.borrow().as_ref().and_then(|(_, window)| window.docked())
    }

    fn dock_window(&self, inside: bool) {
        if let Some((_, window)) = &*self.window.borrow() {
            window.dock(inside);
        }
    }

    fn idle(&self) -> Asks {
        if let Some(controller) = self.controller() {
            for dial in &self.dials().list {
                if let Some(value) = taken(&dial.to_controller) {
                    unsafe { controller.setParamNormalized(dial.id, value) };
                }
            }
        }
        self.of_file.do_what_is_due();
        self.host.do_what_is_due();
        self.look_after_the_window();
        let asked = self.host.restart.swap(0, Relaxed);
        let is = |flags| asked & flags != 0;
        Asks {
            look_at_values: is(kParamValuesChanged),
            keep: self.host.dirty.swap(false, Relaxed),
            restart: is(kReloadComponent | kIoChanged) || is(kLatencyChanged) && self.latency() != self.late.get(),
            crashed: false,
        }
    }

    unsafe fn process(&self, raw: &RawProcess, set: &[(usize, f32)], told: &mut dyn FnMut(usize, f32)) -> bool {
        let run = unsafe { &mut *self.run.get() };
        if !self.active.get() {
            return false;
        }
        run.changes.clear();
        run.told.clear();
        run.events.clear();
        run.sent.clear();
        let dials = self.dials();
        for (param, value) in set {
            let knob = &self.knobs[*param];
            let normal = knob.normal(*value);
            run.changes.set(knob.id, 0, normal);
            if let Some(dial) = dials.of(knob.id) {
                dial.to_controller.store(normal.to_bits(), Relaxed);
            }
        }
        // What was moved in the window of the plugin.
        if dials.touched.swap(false, Acquire) {
            for dial in &dials.list {
                let Some(normal) = taken(&dial.to_processor) else { continue };
                run.changes.set(dial.id, 0, normal);
                if let Some(knob) = dial.knob {
                    told(knob, self.knobs[knob].value(normal));
                }
            }
        }
        if self.takes_notes && raw.n_events > 0 {
            let events = unsafe { std::slice::from_raw_parts(raw.events, raw.n_events as usize) };
            events.iter().for_each(|event| self.play(run, event));
        }
        let frames = raw.frames as usize;
        unsafe { run.inputs.take(raw.inputs, frames) };
        unsafe { run.outputs.lead_to(raw.outputs, frames) };
        let song = unsafe { raw.song.as_ref() };
        let mut context = song.map(|song| context(song, run.frame, run.rate));
        let mut data = ProcessData {
            processMode: ProcessModes_::kRealtime as i32,
            symbolicSampleSize: SymbolicSampleSizes_::kSample32 as i32,
            numSamples: raw.frames as i32,
            numInputs: run.in_buses.len() as i32,
            numOutputs: run.out_buses.len() as i32,
            inputs: run.in_buses.as_mut_ptr(),
            outputs: run.out_buses.as_mut_ptr(),
            inputParameterChanges: run.changes.as_com_ref().unwrap().as_ptr(),
            outputParameterChanges: run.told.as_com_ref().unwrap().as_ptr(),
            inputEvents: run.events.as_com_ref().unwrap().as_ptr(),
            outputEvents: run.sent.as_com_ref().unwrap().as_ptr(),
            processContext: context.as_mut().map_or(null_mut(), |context| context),
        };
        let result = unsafe { self.processor.process(&mut data) };
        run.frame += raw.frames as i64;
        unsafe { run.outputs.give(raw.outputs, frames, result != kResultOk) };
        for (id, normal) in run.told.latest() {
            let Some(dial) = dials.of(id) else { continue };
            dial.to_controller.store(normal.to_bits(), Relaxed);
            if let Some(knob) = dial.knob {
                told(knob, self.knobs[knob].value(normal));
            }
        }
        for event in run.sent.all() {
            let offset = event.sampleOffset.max(0) as u32;
            if event.r#type == kNoteOnEvent as u16 {
                let note = unsafe { event.__field0.noteOn };
                send(raw, offset, NOTE_ON, note.channel as u8, note.pitch as u8, note.velocity);
            } else if event.r#type == kNoteOffEvent as u16 {
                let note = unsafe { event.__field0.noteOff };
                send(raw, offset, NOTE_OFF, note.channel as u8, note.pitch as u8, note.velocity);
            }
        }
        true
    }
}

impl Vst3 {
    /// Hands a note event of the engine on.
    fn play(&self, run: &mut Run, event: &Event) {
        let at = event.offset as i32;
        let channel = |voice: &Voice| if matches!(self.bends, Bends::Wheel(_)) { voice.channel as i16 } else { 0 };
        let off = |events: &Events, voice: &Voice| {
            let note = NoteOffEvent {
                channel: channel(voice),
                pitch: voice.key,
                velocity: 0.0,
                noteId: voice.serial,
                tuning: 0.0,
            };
            events.push(their_event(at, kNoteOffEvent, Event__type0 { noteOff: note }));
        };
        let express = |events: &Events, voice: &Voice, what: NoteExpressionTypeID, value: f64| {
            if self.expressions[what as usize] {
                let expression = NoteExpressionValueEvent { typeId: what, noteId: voice.serial, value };
                let expression = Event__type0 { noteExpressionValue: expression };
                events.push(their_event(at, kNoteExpressionValueEvent, expression));
            }
        };
        match event.kind {
            NOTE_ON => {
                let Some(voice) = run.notes.on(event) else { return };
                if let Bends::Wheel(wheels) = &self.bends
                    && voice.channel != 0
                {
                    // A wheel goes two semitones either way, if nobody has told it otherwise.
                    let bend = 8192.0 * (1.0 + voice.above / 2.0) / 16383.0;
                    run.changes.set(wheels[voice.channel as usize], at, bend.clamp(0.0, 1.0));
                }
                let note = NoteOnEvent {
                    channel: channel(&voice),
                    pitch: voice.key,
                    tuning: if matches!(self.bends, Bends::Tuning) { voice.above as f32 * 100.0 } else { 0.0 },
                    velocity: voice.velocity,
                    length: 0,
                    noteId: voice.serial,
                };
                run.events.push(their_event(at, kNoteOnEvent, Event__type0 { noteOn: note }));
                if voice.above != 0.0 {
                    // 0 to 1 stands for ten octaves down to ten up.
                    express(&run.events, &voice, kTuningTypeID, 0.5 + voice.above / 240.0);
                }
            }
            NOTE_OFF | NOTE_CUT => {
                if let Some(voice) = run.notes.off(event.note) {
                    off(&run.events, &voice);
                }
            }
            ALL_NOTES_OFF => {
                while let Some(voice) = run.notes.take_one() {
                    off(&run.events, &voice);
                }
            }
            NOTE_VOLUME => {
                let Some(voice) = run.notes.get(event.note) else { return };
                // 1 is four times as loud as the note is by itself.
                let gain = (event.velocity / voice.velocity.max(0.001)).clamp(0.0, 4.0);
                express(&run.events, &voice, kVolumeTypeID, gain as f64 / 4.0);
            }
            NOTE_PAN => {
                let Some(voice) = run.notes.get(event.note) else { return };
                express(&run.events, &voice, kPanTypeID, (event.velocity as f64 + 1.0) / 2.0);
            }
            _ => {}
        }
    }
}

impl Drop for Vst3 {
    fn drop(&mut self) {
        self.close_window();
        unsafe {
            if self.active.get() {
                self.processor.setProcessing(0);
                self.component.setActive(0);
            }
            if let Some([one, other]) = self.points() {
                one.disconnect(other.as_ptr());
                other.disconnect(one.as_ptr());
            }
            if let Some(controller) = &self.controller {
                controller.object.setComponentHandler(null_mut());
                if controller.apart {
                    controller.object.terminate();
                }
            }
            self.component.terminate();
        }
    }
}

fn their_event(at: i32, kind: Event_::EventTypes, what: Event__type0) -> TheirEvent {
    TheirEvent { busIndex: 0, sampleOffset: at, ppqPosition: 0.0, flags: 0, r#type: kind as u16, __field0: what }
}

fn context(song: &Song, frame: i64, rate: f64) -> ProcessContext {
    let playing = if song.playing != 0 { flags::kPlaying } else { 0 };
    let known = flags::kProjectTimeMusicValid
        | flags::kBarPositionValid
        | flags::kTempoValid
        | flags::kTimeSigValid
        | flags::kContTimeValid;
    ProcessContext {
        state: (playing | known) as u32,
        sampleRate: rate,
        projectTimeSamples: (song.beat * 60.0 / song.tempo * rate) as i64,
        continousTimeSamples: frame,
        projectTimeMusic: song.beat,
        barPositionMusic: song.bar,
        tempo: song.tempo,
        timeSigNumerator: (song.bar_length.round() as i32).max(1),
        timeSigDenominator: 4,
        ..unsafe { std::mem::zeroed() }
    }
}
