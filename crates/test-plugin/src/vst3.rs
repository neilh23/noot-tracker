//! The VST3 plugins of the file.
//!
//! - "Test sine" is an instrument in two parts, the sound and the panel. A note between two
//!   keys is tuned by an expression of the note. Its button has the panel send the sound a
//!   message to go an octave up, which the sound keeps as its state. That is done by the event
//!   loop that the file as a whole has got from the program. On Windows it is done by a timer
//!   of the system, which rings when the program fetches what Windows has for its thread.
//! - "Test wheel" is the same, but a note between two keys is tuned by the wheel of its channel.
//! - "Test gain" is an effect in one part, with one channel, that is 32 frames late. Its gain
//!   can follow the tempo. It puts a gain that is too high back to 1 by itself, and it can be
//!   later than it was.

#![allow(non_snake_case, non_upper_case_globals)]
// The numbers that name kinds and sides are signed on Windows, and not on Linux.
#![allow(clippy::unnecessary_cast)]

use crate::LATE;
use std::cell::{Cell, RefCell};
use std::ffi::{CStr, c_char, c_void};
#[cfg(unix)]
use std::io::{Read, Write};
#[cfg(unix)]
use std::os::fd::AsRawFd;
#[cfg(unix)]
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::ptr::null_mut;
use std::sync::Mutex;
#[cfg(unix)]
use std::sync::OnceLock;
#[cfg(unix)]
use vst3::Steinberg::Linux::*;
use vst3::Steinberg::Vst::BusDirections_::{kInput, kOutput};
use vst3::Steinberg::Vst::ControllerNumbers_::kPitchBend;
use vst3::Steinberg::Vst::Event_::EventTypes_::{kNoteExpressionValueEvent, kNoteOffEvent, kNoteOnEvent};
use vst3::Steinberg::Vst::IAttributeList_::AttrID;
use vst3::Steinberg::Vst::MediaTypes_::kAudio;
use vst3::Steinberg::Vst::NoteExpressionTypeIDs_::kTuningTypeID;
use vst3::Steinberg::Vst::ParameterInfo_::ParameterFlags_::{kCanAutomate, kIsHidden};
use vst3::Steinberg::Vst::*;
use vst3::Steinberg::*;
use vst3::{Class, ComPtr, ComRef, ComWrapper, Interface, uid};

/// Writes a bundle with the plugins into a folder, for a test: `test.vst3`.
pub fn copy_to(folder: &Path) -> PathBuf {
    let bundle = folder.join("test.vst3");
    let library = library_in(&bundle);
    std::fs::create_dir_all(library.parent().unwrap()).unwrap();
    std::fs::copy(crate::built(), library).unwrap();
    bundle
}

/// Where the library for this computer is in the bundle.
pub fn library_in(bundle: &Path) -> PathBuf {
    let (system, library) = if cfg!(windows) { ("win", "test.vst3") } else { ("linux", "test.so") };
    bundle.join("Contents").join(format!("{}-{system}", std::env::consts::ARCH)).join(library)
}

const LEVEL: ParamID = 10;
const SHAPE: ParamID = 20;
const OCTAVE_UP: ParamID = 30;
/// The wheel of the first channel. Those of the others come after it.
const WHEEL: ParamID = 100;
const GAIN: ParamID = 5;
const FOLLOWS: ParamID = 6;
const LATER: ParamID = 7;
const LATER_ONCE_IT_RUNS: ParamID = 8;

struct Param {
    id: ParamID,
    name: &'static str,
    unit: &'static str,
    default: f64,
    positions: &'static [&'static str],
}

const SINE: &[Param] = &[
    Param { id: LEVEL, name: "Level", unit: "%", default: 0.5, positions: &[] },
    Param { id: SHAPE, name: "Shape", unit: "", default: 0.0, positions: &["Sine", "Triangle", "Square"] },
    Param { id: OCTAVE_UP, name: "Octave up", unit: "", default: 0.0, positions: &["Off", "On"] },
];
const EFFECT: &[Param] = &[
    Param { id: GAIN, name: "Gain", unit: "", default: 0.5, positions: &[] },
    Param { id: FOLLOWS, name: "Follows the tempo", unit: "", default: 0.0, positions: &["Off", "On"] },
    Param { id: LATER, name: "Later", unit: "", default: 0.0, positions: &["Off", "On"] },
    Param { id: LATER_ONCE_IT_RUNS, name: "Later once it runs", unit: "", default: 0.0, positions: &["Off", "On"] },
];

/// The values of some parameters, each from 0 to 1.
struct Values(&'static [Param], RefCell<Vec<f64>>);

impl Values {
    fn new(params: &'static [Param]) -> Self {
        Self(params, RefCell::new(params.iter().map(|param| param.default).collect()))
    }

    fn get(&self, id: ParamID) -> f64 {
        self.0.iter().position(|param| param.id == id).map_or(0.0, |at| self.1.borrow()[at])
    }

    fn set(&self, id: ParamID, value: f64) {
        if let Some(at) = self.0.iter().position(|param| param.id == id) {
            self.1.borrow_mut()[at] = value;
        }
    }

    unsafe fn describe(&self, index: i32, info: *mut ParameterInfo) -> tresult {
        let Some(param) = self.0.get(index as usize) else { return kInvalidArgument };
        let info = unsafe { &mut *info };
        info.id = param.id;
        write(param.name, &mut info.title);
        write(param.unit, &mut info.units);
        info.stepCount = param.positions.len().saturating_sub(1) as i32;
        // Some real plugins give 0 as the default of every parameter. The gain does that.
        info.defaultNormalizedValue = if param.id == GAIN { 0.0 } else { param.default };
        info.flags = kCanAutomate;
        kResultOk
    }

    unsafe fn in_words(&self, id: ParamID, value: f64, to: *mut String128) -> tresult {
        let Some(param) = self.0.iter().find(|param| param.id == id) else { return kInvalidArgument };
        let words = match param.positions {
            [] => format!("{:.0}", value * 100.0),
            positions => positions[(value * (positions.len() - 1) as f64).round() as usize].into(),
        };
        write(&words, unsafe { &mut *to });
        kResultOk
    }
}

fn write(text: &str, to: &mut [u16]) {
    to.fill(0);
    to.iter_mut().zip(text.encode_utf16()).for_each(|(to, c)| *to = c);
}

fn write_bytes(text: &str, to: &mut [c_char]) {
    to.fill(0);
    to.iter_mut().zip(text.bytes()).for_each(|(to, c)| *to = c as c_char);
}

unsafe fn send_numbers(to: *mut IBStream, numbers: &[f64]) -> tresult {
    let bytes: Vec<u8> = numbers.iter().flat_map(|number| number.to_le_bytes()).collect();
    let stream = unsafe { ComRef::from_raw(to) }.unwrap();
    let mut done = 0;
    unsafe { stream.write(bytes.as_ptr().cast_mut().cast(), bytes.len() as i32, &mut done) };
    if done == bytes.len() as i32 { kResultOk } else { kInternalError }
}

/// Reads numbers until there are no more.
unsafe fn read_numbers(from: *mut IBStream) -> Vec<f64> {
    let stream = unsafe { ComRef::from_raw(from) }.unwrap();
    let mut numbers = Vec::new();
    let (mut bytes, mut done) = ([0u8; 8], 0);
    while unsafe { stream.read(bytes.as_mut_ptr().cast(), 8, &mut done) } == kResultOk && done == 8 {
        numbers.push(f64::from_le_bytes(bytes));
    }
    numbers
}

/// Each change of a parameter in a chunk: which, at what frame, and to what.
unsafe fn changes(data: &ProcessData) -> Vec<(ParamID, i32, f64)> {
    let Some(list) = (unsafe { ComRef::from_raw(data.inputParameterChanges) }) else { return Vec::new() };
    let mut changes = Vec::new();
    unsafe {
        for index in 0..list.getParameterCount() {
            let queue = ComRef::from_raw(list.getParameterData(index)).unwrap();
            for point in 0..queue.getPointCount() {
                let (mut at, mut value) = (0, 0.0);
                assert_eq!(queue.getPoint(point, &mut at, &mut value), kResultOk);
                changes.push((queue.getParameterId(), at, value));
            }
        }
    }
    changes
}

unsafe fn channel<'a>(bus: &AudioBusBuffers, side: usize, frames: i32) -> &'a mut [f32] {
    unsafe { std::slice::from_raw_parts_mut(*bus.__field0.channelBuffers32.add(side), frames as usize) }
}

unsafe fn describe_bus(bus: *mut BusInfo, name: &str, channels: i32) -> tresult {
    let bus = unsafe { &mut *bus };
    write(name, &mut bus.name);
    bus.channelCount = channels;
    kResultOk
}

struct Note {
    id: i32,
    channel: i16,
    pitch: i16,
    tuning: f64,
    phase: f64,
}

struct Sound {
    values: Values,
    /// The class of the panel that goes with it.
    panel: TUID,
    other: RefCell<Option<ComPtr<IConnectionPoint>>>,
    octaves: Cell<f64>,
    rate: Cell<f64>,
    note: RefCell<Option<Note>>,
    wheels: Cell<[f64; 16]>,
}

impl Class for Sound {
    type Interfaces = (IComponent, IAudioProcessor, IConnectionPoint);
}

impl Sound {
    fn new(panel: TUID) -> Self {
        Self {
            values: Values::new(SINE),
            panel,
            other: RefCell::new(None),
            octaves: Cell::new(0.0),
            rate: Cell::new(0.0),
            note: RefCell::new(None),
            wheels: Cell::new([0.0; 16]),
        }
    }
}

impl IPluginBaseTrait for Sound {
    unsafe fn initialize(&self, context: *mut FUnknown) -> tresult {
        let host = unsafe { ComRef::from_raw(context) }.unwrap().cast::<IHostApplication>().unwrap();
        let mut name = [0; 128];
        unsafe { host.getName(&mut name) };
        assert!(String::from_utf16_lossy(&name).starts_with("NootTracker\0"));
        kResultOk
    }

    unsafe fn terminate(&self) -> tresult {
        assert!(self.other.borrow().is_none(), "the parts are taken apart before they end");
        kResultOk
    }
}

impl IComponentTrait for Sound {
    unsafe fn getControllerClassId(&self, class: *mut TUID) -> tresult {
        unsafe { *class = self.panel };
        kResultOk
    }

    unsafe fn setIoMode(&self, _: IoMode) -> tresult {
        kNotImplemented
    }

    /// Notes come in, and sound goes out.
    unsafe fn getBusCount(&self, kind: MediaType, side: BusDirection) -> i32 {
        ((kind == kAudio as i32) == (side == kOutput as i32)) as i32
    }

    unsafe fn getBusInfo(&self, kind: MediaType, side: BusDirection, index: i32, bus: *mut BusInfo) -> tresult {
        if (kind, side, index) != (kAudio as i32, kOutput as i32, 0) {
            return kInvalidArgument;
        }
        unsafe { describe_bus(bus, "Sound", 2) }
    }

    unsafe fn getRoutingInfo(&self, _: *mut RoutingInfo, _: *mut RoutingInfo) -> tresult {
        kNotImplemented
    }

    unsafe fn activateBus(&self, _: MediaType, _: BusDirection, _: i32, _: TBool) -> tresult {
        kResultOk
    }

    unsafe fn setActive(&self, _: TBool) -> tresult {
        kResultOk
    }

    unsafe fn setState(&self, state: *mut IBStream) -> tresult {
        let [octaves, level, shape] = unsafe { read_numbers(state) }[..] else { return kInvalidArgument };
        self.octaves.set(octaves);
        self.values.set(LEVEL, level);
        self.values.set(SHAPE, shape);
        kResultOk
    }

    unsafe fn getState(&self, state: *mut IBStream) -> tresult {
        unsafe { send_numbers(state, &[self.octaves.get(), self.values.get(LEVEL), self.values.get(SHAPE)]) }
    }
}

impl IAudioProcessorTrait for Sound {
    unsafe fn setBusArrangements(
        &self,
        _: *mut SpeakerArrangement,
        ins: i32,
        out: *mut SpeakerArrangement,
        outs: i32,
    ) -> tresult {
        if (ins, outs) == (0, 1) && unsafe { *out } == SpeakerArr::kStereo { kResultOk } else { kResultFalse }
    }

    unsafe fn getBusArrangement(&self, _: BusDirection, _: i32, speakers: *mut SpeakerArrangement) -> tresult {
        unsafe { *speakers = SpeakerArr::kStereo };
        kResultOk
    }

    unsafe fn canProcessSampleSize(&self, size: i32) -> tresult {
        if size == SymbolicSampleSizes_::kSample32 as i32 { kResultOk } else { kResultFalse }
    }

    unsafe fn getLatencySamples(&self) -> u32 {
        0
    }

    unsafe fn setupProcessing(&self, setup: *mut ProcessSetup) -> tresult {
        self.rate.set(unsafe { (*setup).sampleRate });
        kResultOk
    }

    unsafe fn setProcessing(&self, _: TBool) -> tresult {
        kNotImplemented
    }

    unsafe fn process(&self, data: *mut ProcessData) -> tresult {
        let data = unsafe { &*data };
        for (id, _, value) in unsafe { changes(data) } {
            self.values.set(id, value);
            if (WHEEL..WHEEL + 16).contains(&id) {
                let mut wheels = self.wheels.get();
                wheels[(id - WHEEL) as usize] = (value - 0.5) * 4.0;
                self.wheels.set(wheels);
            }
        }
        let mut events = Vec::new();
        let list = unsafe { ComRef::from_raw(data.inputEvents) }.unwrap();
        for index in 0..unsafe { list.getEventCount() } {
            let mut event = unsafe { std::mem::zeroed() };
            assert_eq!(unsafe { list.getEvent(index, &mut event) }, kResultOk);
            events.push(event);
        }
        let mut events = events.into_iter().peekable();
        let mut sounding = self.note.borrow_mut();
        let bus = unsafe { &*data.outputs };
        let (level, square) = (self.values.get(LEVEL) as f32, self.values.get(SHAPE) == 1.0);
        for frame in 0..data.numSamples as usize {
            while let Some(event) = events.next_if(|event| event.sampleOffset <= frame as i32) {
                let what = event.__field0;
                if event.r#type == kNoteOnEvent as u16 {
                    let on = unsafe { what.noteOn };
                    let (id, channel, pitch) = (on.noteId, on.channel, on.pitch);
                    *sounding = Some(Note { id, channel, pitch, tuning: 0.0, phase: 0.0 });
                } else if event.r#type == kNoteOffEvent as u16 {
                    sounding.take_if(|note| note.id == unsafe { what.noteOff }.noteId);
                } else if event.r#type == kNoteExpressionValueEvent as u16 {
                    let expression = unsafe { what.noteExpressionValue };
                    assert_eq!(expression.typeId, kTuningTypeID, "it takes no other");
                    if let Some(note) = sounding.as_mut().filter(|note| note.id == expression.noteId) {
                        note.tuning = (expression.value - 0.5) * 240.0;
                    }
                }
            }
            let mut sound = 0.0;
            if let Some(note) = &mut *sounding {
                let wave = (note.phase * std::f64::consts::TAU).sin();
                sound = if square { wave.signum() } else { wave } as f32 * level;
                let key = note.pitch as f64 + note.tuning + self.wheels.get()[note.channel as usize];
                note.phase += 440.0 * 2f64.powf((key - 69.0) / 12.0 + self.octaves.get()) / self.rate.get();
            }
            unsafe {
                (channel(bus, 0, data.numSamples)[frame], channel(bus, 1, data.numSamples)[frame]) = (sound, sound)
            };
        }
        kResultOk
    }

    unsafe fn getTailSamples(&self) -> u32 {
        0
    }
}

impl IConnectionPointTrait for Sound {
    unsafe fn connect(&self, other: *mut IConnectionPoint) -> tresult {
        self.other.replace(unsafe { ComRef::from_raw(other) }.map(|other| other.to_com_ptr()));
        kResultOk
    }

    unsafe fn disconnect(&self, _: *mut IConnectionPoint) -> tresult {
        self.other.replace(None);
        kResultOk
    }

    unsafe fn notify(&self, message: *mut IMessage) -> tresult {
        let message = unsafe { ComRef::from_raw(message) }.unwrap();
        assert_eq!(unsafe { CStr::from_ptr(message.getMessageID()) }, c"octaves up");
        let what = unsafe { ComRef::from_raw(message.getAttributes()) }.unwrap();
        let id = |name: &'static CStr| -> AttrID { name.as_ptr() };
        let (mut count, mut half, mut name) = (0, 0.0, [0; 3]);
        let (mut bytes, mut size) = (std::ptr::null(), 0);
        unsafe {
            assert_eq!(what.getInt(id(c"count"), &mut count), kResultOk);
            assert_eq!(what.getFloat(id(c"half"), &mut half), kResultOk);
            assert_eq!(what.getString(id(c"name"), name.as_mut_ptr(), 6), kResultOk);
            assert_eq!(what.getBinary(id(c"bytes"), &mut bytes, &mut size), kResultOk);
            assert_eq!(what.getInt(id(c"half"), &mut 0), kResultFalse, "it is no whole number");
            assert_eq!(*bytes.cast::<[u8; 2]>(), [7, 8]);
        }
        assert_eq!((half, name, size), (0.5, [b'u' as u16, b'p' as u16, 0], 2), "the name is cut to the room for it");
        self.octaves.set(self.octaves.get() + count as f64);
        kResultOk
    }
}

struct Panel {
    values: Values,
    /// It has wheels, and takes no expressions.
    wheels: bool,
    host: RefCell<Option<ComPtr<IHostApplication>>>,
    handler: RefCell<Option<ComPtr<IComponentHandler>>>,
    sound: RefCell<Option<ComPtr<IConnectionPoint>>>,
    /// The button is down, until the event loop gets to it.
    pressed: Cell<bool>,
}

/// Where the panels are, and how the event loop is told that a button is down.
static PANELS: Mutex<Vec<usize>> = Mutex::new(Vec::new());
#[cfg(unix)]
static TELL: OnceLock<UnixStream> = OnceLock::new();

/// Does what the button of each panel is for, if it is down.
fn do_the_buttons() {
    let panels = PANELS.lock().unwrap().clone();
    let panels = panels.into_iter().map(|panel| unsafe { &*(panel as *const Panel) });
    panels.filter(|panel| panel.pressed.take()).for_each(|panel| unsafe { panel.octave_up() });
}

/// What the file does in the event loop of the program: it hears that a button is down, and
/// does what the button is for when its timer rings next.
#[cfg(unix)]
struct Loop {
    hears: UnixStream,
    heard: Cell<bool>,
}

#[cfg(unix)]
impl Class for Loop {
    type Interfaces = (IEventHandler, ITimerHandler);
}

#[cfg(unix)]
impl IEventHandlerTrait for Loop {
    unsafe fn onFDIsSet(&self, fd: FileDescriptor) {
        assert_eq!(fd, self.hears.as_raw_fd());
        (&self.hears).read_exact(&mut [0]).unwrap();
        self.heard.set(true);
    }
}

#[cfg(unix)]
impl ITimerHandlerTrait for Loop {
    unsafe fn onTimer(&self) {
        if self.heard.take() {
            do_the_buttons();
        }
    }
}

/// The timer of the system rings, once. It does only when the program fetches what Windows
/// has for the thread that set it.
#[cfg(windows)]
unsafe extern "system" fn rings(_: windows_sys::Win32::Foundation::HWND, _: u32, timer: usize, _: u32) {
    unsafe { windows_sys::Win32::UI::WindowsAndMessaging::KillTimer(0, timer) };
    do_the_buttons();
}

impl Class for Panel {
    type Interfaces = (IEditController, IConnectionPoint, INoteExpressionController, IMidiMapping);
}

impl Panel {
    fn new(wheels: bool) -> Self {
        Self {
            values: Values::new(SINE),
            wheels,
            host: RefCell::default(),
            handler: RefCell::default(),
            sound: RefCell::default(),
            pressed: Cell::new(false),
        }
    }

    fn address(&self) -> usize {
        &raw const *self as usize
    }

    /// Tells the sound to go up, and lets go of the button.
    unsafe fn octave_up(&self) {
        unsafe {
            let (mut class, mut message) = (IMessage::IID.map(|byte| byte as c_char), null_mut());
            let host = self.host.borrow();
            let made = host.as_ref().unwrap().createInstance(&mut class.clone(), &mut class, &mut message);
            assert_eq!(made, kResultOk);
            let message = ComPtr::from_raw(message.cast::<IMessage>()).unwrap();
            message.setMessageID(c"octaves up".as_ptr());
            let what = ComRef::from_raw(message.getAttributes()).unwrap();
            what.setInt(c"count".as_ptr(), 1);
            what.setFloat(c"half".as_ptr(), 0.5);
            let name: Vec<u16> = "upwards\0".encode_utf16().collect();
            what.setString(c"name".as_ptr(), name.as_ptr());
            what.setBinary(c"bytes".as_ptr(), [7u8, 8].as_ptr().cast(), 2);
            self.sound.borrow().as_ref().unwrap().notify(message.as_ptr());

            self.values.set(OCTAVE_UP, 0.0);
            let handler = self.handler.borrow().clone().unwrap();
            handler.beginEdit(OCTAVE_UP);
            handler.performEdit(OCTAVE_UP, 0.0);
            handler.endEdit(OCTAVE_UP);
            handler.cast::<IComponentHandler2>().unwrap().setDirty(1);
        }
    }
}

impl IPluginBaseTrait for Panel {
    unsafe fn initialize(&self, context: *mut FUnknown) -> tresult {
        self.host.replace(unsafe { ComRef::from_raw(context) }.unwrap().cast());
        PANELS.lock().unwrap().push(self.address());
        kResultOk
    }

    unsafe fn terminate(&self) -> tresult {
        assert!(self.handler.borrow().is_none() && self.sound.borrow().is_none());
        self.host.replace(None);
        PANELS.lock().unwrap().retain(|panel| *panel != self.address());
        kResultOk
    }
}

impl IEditControllerTrait for Panel {
    unsafe fn setComponentState(&self, state: *mut IBStream) -> tresult {
        let [_, level, shape] = unsafe { read_numbers(state) }[..] else { return kInvalidArgument };
        self.values.set(LEVEL, level);
        self.values.set(SHAPE, shape);
        kResultOk
    }

    unsafe fn setState(&self, state: *mut IBStream) -> tresult {
        assert_eq!(unsafe { read_numbers(state) }, [42.0], "it gets its own state, not that of the sound");
        kResultOk
    }

    unsafe fn getState(&self, state: *mut IBStream) -> tresult {
        unsafe { send_numbers(state, &[42.0]) }
    }

    unsafe fn getParameterCount(&self) -> i32 {
        SINE.len() as i32 + if self.wheels { 16 } else { 0 }
    }

    unsafe fn getParameterInfo(&self, index: i32, info: *mut ParameterInfo) -> tresult {
        let wheel = index - SINE.len() as i32;
        if wheel < 0 {
            return unsafe { self.values.describe(index, info) };
        }
        let info = unsafe { &mut *info };
        (info.id, info.flags) = (WHEEL + wheel as u32, kCanAutomate | kIsHidden);
        kResultOk
    }

    unsafe fn getParamStringByValue(&self, id: ParamID, value: f64, to: *mut String128) -> tresult {
        unsafe { self.values.in_words(id, value, to) }
    }

    unsafe fn getParamValueByString(&self, _: ParamID, _: *mut TChar, _: *mut f64) -> tresult {
        kNotImplemented
    }

    unsafe fn normalizedParamToPlain(&self, _: ParamID, value: f64) -> f64 {
        value
    }

    unsafe fn plainParamToNormalized(&self, _: ParamID, value: f64) -> f64 {
        value
    }

    unsafe fn getParamNormalized(&self, id: ParamID) -> f64 {
        self.values.get(id)
    }

    unsafe fn setParamNormalized(&self, id: ParamID, value: f64) -> tresult {
        self.values.set(id, value);
        if id == OCTAVE_UP && value == 1.0 {
            self.pressed.set(true);
            #[cfg(unix)]
            TELL.get().unwrap().write_all(&[0]).unwrap();
            #[cfg(windows)]
            unsafe {
                windows_sys::Win32::UI::WindowsAndMessaging::SetTimer(0, 0, 1, Some(rings))
            };
        }
        kResultOk
    }

    unsafe fn setComponentHandler(&self, handler: *mut IComponentHandler) -> tresult {
        self.handler.replace(unsafe { ComRef::from_raw(handler) }.map(|handler| handler.to_com_ptr()));
        kResultOk
    }

    unsafe fn createView(&self, _: *const c_char) -> *mut IPlugView {
        null_mut()
    }
}

impl IConnectionPointTrait for Panel {
    unsafe fn connect(&self, other: *mut IConnectionPoint) -> tresult {
        self.sound.replace(unsafe { ComRef::from_raw(other) }.map(|other| other.to_com_ptr()));
        kResultOk
    }

    unsafe fn disconnect(&self, _: *mut IConnectionPoint) -> tresult {
        self.sound.replace(None);
        kResultOk
    }

    unsafe fn notify(&self, _: *mut IMessage) -> tresult {
        kResultFalse
    }
}

impl INoteExpressionControllerTrait for Panel {
    unsafe fn getNoteExpressionCount(&self, _: i32, _: i16) -> i32 {
        !self.wheels as i32
    }

    unsafe fn getNoteExpressionInfo(&self, _: i32, _: i16, _: i32, info: *mut NoteExpressionTypeInfo) -> tresult {
        unsafe { (*info).typeId = kTuningTypeID };
        kResultOk
    }

    unsafe fn getNoteExpressionStringByValue(
        &self,
        _: i32,
        _: i16,
        _: NoteExpressionTypeID,
        _: f64,
        _: *mut String128,
    ) -> tresult {
        kNotImplemented
    }

    unsafe fn getNoteExpressionValueByString(
        &self,
        _: i32,
        _: i16,
        _: NoteExpressionTypeID,
        _: *const TChar,
        _: *mut f64,
    ) -> tresult {
        kNotImplemented
    }
}

impl IMidiMappingTrait for Panel {
    unsafe fn getMidiControllerAssignment(
        &self,
        _: i32,
        channel: i16,
        number: CtrlNumber,
        id: *mut ParamID,
    ) -> tresult {
        if !self.wheels || number != kPitchBend as i16 {
            return kResultFalse;
        }
        unsafe { *id = WHEEL + channel as u32 };
        kResultOk
    }
}

struct Gain {
    /// As the sound has them, and as the panel has them.
    values: Values,
    shown: Values,
    handler: RefCell<Option<ComPtr<IComponentHandler>>>,
    held: RefCell<Vec<f32>>,
    /// It has made itself later while it ran. It does not keep that.
    runs_later: Cell<bool>,
}

impl Class for Gain {
    type Interfaces = (IComponent, IAudioProcessor, IEditController);
}

impl Gain {
    fn late(&self) -> usize {
        if self.shown.get(LATER) == 1.0 || self.runs_later.get() { LATE * 2 } else { LATE }
    }
}

impl IPluginBaseTrait for Gain {
    unsafe fn initialize(&self, _: *mut FUnknown) -> tresult {
        kResultOk
    }

    unsafe fn terminate(&self) -> tresult {
        kResultOk
    }
}

impl IComponentTrait for Gain {
    unsafe fn getControllerClassId(&self, _: *mut TUID) -> tresult {
        kNotImplemented
    }

    unsafe fn setIoMode(&self, _: IoMode) -> tresult {
        kNotImplemented
    }

    unsafe fn getBusCount(&self, kind: MediaType, _: BusDirection) -> i32 {
        (kind == kAudio as i32) as i32
    }

    unsafe fn getBusInfo(&self, _: MediaType, side: BusDirection, _: i32, bus: *mut BusInfo) -> tresult {
        unsafe { describe_bus(bus, if side == kInput as i32 { "Sound in" } else { "Sound out" }, 1) }
    }

    unsafe fn getRoutingInfo(&self, _: *mut RoutingInfo, _: *mut RoutingInfo) -> tresult {
        kNotImplemented
    }

    unsafe fn activateBus(&self, _: MediaType, _: BusDirection, _: i32, _: TBool) -> tresult {
        kResultOk
    }

    unsafe fn setActive(&self, _: TBool) -> tresult {
        self.held.replace(vec![0.0; self.late()]);
        kResultOk
    }

    /// It keeps whether it is later than it was made, and says so when that changes.
    unsafe fn setState(&self, state: *mut IBStream) -> tresult {
        let [later] = unsafe { read_numbers(state) }[..] else { return kInvalidArgument };
        let was = self.shown.get(LATER);
        self.shown.set(LATER, later);
        if let Some(handler) = self.handler.borrow().clone().filter(|_| later != was) {
            unsafe { handler.restartComponent(RestartFlags_::kLatencyChanged) };
        }
        kResultOk
    }

    unsafe fn getState(&self, state: *mut IBStream) -> tresult {
        unsafe { send_numbers(state, &[self.shown.get(LATER)]) }
    }
}

impl IAudioProcessorTrait for Gain {
    /// It has one channel, whatever it is asked for.
    unsafe fn setBusArrangements(
        &self,
        _: *mut SpeakerArrangement,
        _: i32,
        _: *mut SpeakerArrangement,
        _: i32,
    ) -> tresult {
        kResultFalse
    }

    unsafe fn getBusArrangement(&self, _: BusDirection, _: i32, speakers: *mut SpeakerArrangement) -> tresult {
        unsafe { *speakers = SpeakerArr::kMono };
        kResultOk
    }

    unsafe fn canProcessSampleSize(&self, size: i32) -> tresult {
        if size == SymbolicSampleSizes_::kSample32 as i32 { kResultOk } else { kResultFalse }
    }

    unsafe fn getLatencySamples(&self) -> u32 {
        self.late() as u32
    }

    unsafe fn setupProcessing(&self, _: *mut ProcessSetup) -> tresult {
        kResultOk
    }

    unsafe fn setProcessing(&self, _: TBool) -> tresult {
        kNotImplemented
    }

    unsafe fn process(&self, data: *mut ProcessData) -> tresult {
        let data = unsafe { &*data };
        for (id, _, value) in unsafe { changes(data) } {
            self.values.set(id, value);
        }
        if self.values.get(GAIN) > 0.9 {
            self.values.set(GAIN, 0.5);
            unsafe {
                let told = ComRef::from_raw(data.outputParameterChanges).unwrap();
                let queue = ComRef::from_raw(told.addParameterData(&GAIN, &mut 0)).unwrap();
                assert_eq!(queue.addPoint(0, 0.5, &mut 0), kResultOk);
            }
        }
        // As Surge XT Effects at a block that is not 32 frames long: a new one is not as late
        // as this, and becomes so again.
        if self.values.get(LATER_ONCE_IT_RUNS) == 1.0 && !self.runs_later.replace(true) {
            let handler = self.handler.borrow().clone().unwrap();
            unsafe { handler.restartComponent(RestartFlags_::kLatencyChanged) };
        }
        let mut gain = self.values.get(GAIN) * 2.0;
        if self.values.get(FOLLOWS) == 1.0 {
            gain *= unsafe { (*data.processContext).tempo } / 120.0;
        }
        let mut held = self.held.borrow_mut();
        unsafe {
            assert_eq!(((*data.inputs).numChannels, (*data.outputs).numChannels), (1, 1));
            let from = channel(&*data.inputs, 0, data.numSamples);
            for (to, from) in channel(&*data.outputs, 0, data.numSamples).iter_mut().zip(from) {
                held.push(*from);
                *to = held.remove(0) * gain as f32;
            }
        }
        kResultOk
    }

    unsafe fn getTailSamples(&self) -> u32 {
        0
    }
}

impl IEditControllerTrait for Gain {
    unsafe fn setComponentState(&self, _: *mut IBStream) -> tresult {
        kResultOk
    }

    unsafe fn setState(&self, _: *mut IBStream) -> tresult {
        kResultOk
    }

    unsafe fn getState(&self, _: *mut IBStream) -> tresult {
        kResultOk
    }

    unsafe fn getParameterCount(&self) -> i32 {
        EFFECT.len() as i32
    }

    unsafe fn getParameterInfo(&self, index: i32, info: *mut ParameterInfo) -> tresult {
        unsafe { self.shown.describe(index, info) }
    }

    unsafe fn getParamStringByValue(&self, id: ParamID, value: f64, to: *mut String128) -> tresult {
        unsafe { self.shown.in_words(id, value, to) }
    }

    unsafe fn getParamValueByString(&self, _: ParamID, _: *mut TChar, _: *mut f64) -> tresult {
        kNotImplemented
    }

    unsafe fn normalizedParamToPlain(&self, _: ParamID, value: f64) -> f64 {
        value
    }

    unsafe fn plainParamToNormalized(&self, _: ParamID, value: f64) -> f64 {
        value
    }

    unsafe fn getParamNormalized(&self, id: ParamID) -> f64 {
        self.shown.get(id)
    }

    unsafe fn setParamNormalized(&self, id: ParamID, value: f64) -> tresult {
        self.shown.set(id, value);
        if id == LATER {
            let handler = self.handler.borrow().clone().unwrap();
            unsafe { handler.restartComponent(RestartFlags_::kLatencyChanged) };
        }
        kResultOk
    }

    unsafe fn setComponentHandler(&self, handler: *mut IComponentHandler) -> tresult {
        self.handler.replace(unsafe { ComRef::from_raw(handler) }.map(|handler| handler.to_com_ptr()));
        kResultOk
    }

    unsafe fn createView(&self, _: *const c_char) -> *mut IPlugView {
        null_mut()
    }
}

const SINE_CLASS: TUID = uid(0x4E6F6F74, 0x54657374, 0x53696E65, 1);
const SINE_PANEL: TUID = uid(0x4E6F6F74, 0x54657374, 0x53696E65, 2);
const WHEEL_CLASS: TUID = uid(0x4E6F6F74, 0x54657374, 0x53696E65, 3);
const WHEEL_PANEL: TUID = uid(0x4E6F6F74, 0x54657374, 0x53696E65, 4);
const GAIN_CLASS: TUID = uid(0x4E6F6F74, 0x54657374, 0x53696E65, 5);

/// The id of the sine as the program has it.
pub const SINE_ID: &str = "vst3:4E6F6F745465737453696E6500000001";
/// The id of the gain as the program has it.
pub const GAIN_ID: &str = "vst3:4E6F6F745465737453696E6500000005";

const CLASSES: [(TUID, &str, &str, &str); 5] = [
    (SINE_CLASS, "Audio Module Class", "Test sine", "Instrument|Synth"),
    (SINE_PANEL, "Component Controller Class", "Test sine", ""),
    (WHEEL_CLASS, "Audio Module Class", "Test wheel", "Instrument|Synth"),
    (WHEEL_PANEL, "Component Controller Class", "Test wheel", ""),
    (GAIN_CLASS, "Audio Module Class", "Test gain", "Fx|Distortion"),
];

struct Factory;

impl Class for Factory {
    type Interfaces = (IPluginFactory3,);
}

impl IPluginFactoryTrait for Factory {
    unsafe fn getFactoryInfo(&self, info: *mut PFactoryInfo) -> tresult {
        write_bytes("Noot tests", unsafe { &mut (*info).vendor });
        kResultOk
    }

    unsafe fn countClasses(&self) -> i32 {
        CLASSES.len() as i32
    }

    unsafe fn getClassInfo(&self, _: i32, _: *mut PClassInfo) -> tresult {
        kNotImplemented
    }

    unsafe fn createInstance(&self, class: FIDString, wanted: FIDString, object: *mut *mut c_void) -> tresult {
        fn unknown<C: Class + 'static>(object: C) -> ComPtr<FUnknown>
        where
            C::Interfaces: vst3::com_scrape_types::MakeHeader<C, ComWrapper<C>>,
        {
            ComWrapper::new(object).to_com_ptr().unwrap()
        }
        let made = match unsafe { *class.cast::<TUID>() } {
            SINE_CLASS => unknown(Sound::new(SINE_PANEL)),
            SINE_PANEL => unknown(Panel::new(false)),
            WHEEL_CLASS => unknown(Sound::new(WHEEL_PANEL)),
            WHEEL_PANEL => unknown(Panel::new(true)),
            GAIN_CLASS => unknown(Gain {
                values: Values::new(EFFECT),
                shown: Values::new(EFFECT),
                handler: RefCell::default(),
                held: RefCell::default(),
                runs_later: Cell::new(false),
            }),
            _ => return kInvalidArgument,
        };
        let made = made.as_ptr();
        unsafe { ((*(*made).vtbl).queryInterface)(made, wanted.cast(), object) }
    }
}

impl IPluginFactory2Trait for Factory {
    unsafe fn getClassInfo2(&self, index: i32, info: *mut PClassInfo2) -> tresult {
        let (class, category, name, kinds) = CLASSES[index as usize];
        let info = unsafe { &mut *info };
        info.cid = class;
        write_bytes(category, &mut info.category);
        write_bytes(name, &mut info.name);
        write_bytes(kinds, &mut info.subCategories);
        kResultOk
    }
}

impl IPluginFactory3Trait for Factory {
    unsafe fn getClassInfoUnicode(&self, _: i32, _: *mut PClassInfoW) -> tresult {
        kNotImplemented
    }

    #[cfg(windows)]
    unsafe fn setHostContext(&self, _: *mut FUnknown) -> tresult {
        kResultOk
    }

    #[cfg(unix)]
    unsafe fn setHostContext(&self, context: *mut FUnknown) -> tresult {
        let program = unsafe { ComRef::from_raw(context) }.unwrap().cast::<IRunLoop>().unwrap();
        let (tell, hears) = UnixStream::pair().unwrap();
        let fd = hears.as_raw_fd();
        let handler = ComWrapper::new(Loop { hears, heard: Cell::new(false) });
        unsafe {
            program.registerEventHandler(handler.as_com_ref().unwrap().as_ptr(), fd);
            program.registerTimer(handler.as_com_ref().unwrap().as_ptr(), 1);
        }
        TELL.set(tell).unwrap();
        kResultOk
    }
}

#[cfg(unix)]
#[unsafe(no_mangle)]
pub extern "system" fn ModuleEntry(handle: *mut c_void) -> bool {
    !handle.is_null()
}

#[cfg(unix)]
#[unsafe(no_mangle)]
pub extern "system" fn ModuleExit() -> bool {
    true
}

#[cfg(windows)]
#[unsafe(no_mangle)]
pub extern "system" fn InitDll() -> bool {
    true
}

#[cfg(windows)]
#[unsafe(no_mangle)]
pub extern "system" fn ExitDll() -> bool {
    true
}

#[unsafe(no_mangle)]
pub extern "system" fn GetPluginFactory() -> *mut IPluginFactory {
    ComWrapper::new(Factory).to_com_ptr::<IPluginFactory>().unwrap().into_raw()
}
