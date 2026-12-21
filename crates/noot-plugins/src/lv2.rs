//! LV2: https://lv2plug.in

mod atoms;
mod raw;
mod text;

use crate::notes::{Notes, send_midi};
use crate::{About, Asks, Format, Plugin, Setting, guard, library};
use atoms::{Ids, Sequence, ids, map, post, take, unmap, uri};
use noot_io::{PluginWindow, WindowEvent};
use noot_module_api::{RawProcess, Song, group};
use raw::*;
use std::cell::{Cell, RefCell, UnsafeCell};
use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::path::Path;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock, TryLockError};
use std::thread::{JoinHandle, Thread};
use text::{Kind, Port, Said};

/// A switch has no more positions than this. With more it is a knob.
const MOST_POSITIONS: f32 = 32.0;
/// How many bytes wait between the threads of a plugin at the most, each way.
const MAIL: usize = 1 << 16;
const LEAST_ROOM: usize = 1 << 14;
const ENABLED: &str = "http://lv2plug.in/ns/lv2core#enabled";
/// Things that a plugin may ask for and that are only a promise.
const PROMISED: [&str; 4] = [
    BOUNDED,
    "http://lv2plug.in/ns/lv2core#hardRTCapable",
    "http://lv2plug.in/ns/lv2core#inPlaceBroken",
    "http://lv2plug.in/ns/lv2core#isLive",
];

/// What each plugin of a bundle is like. One that does not start here is left out, unless none
/// does.
pub fn describe(bundle: &Path) -> Result<Vec<About>, String> {
    let (mut found, mut why) = (Vec::new(), None);
    for said in text::read(bundle)? {
        let about = about(&said);
        let tried = Lv2::with(bundle, said).and_then(|plugin| plugin.start(48_000.0, 256));
        match tried {
            Ok(()) => found.push(about),
            Err(reason) => why = Some(format!("{}: {reason}", about.name)),
        }
    }
    match why {
        Some(why) if found.is_empty() => Err(why),
        _ => Ok(found),
    }
}

/// A port that is a setting of the module.
struct Knob {
    port: usize,
    /// For a switch: the value of each position.
    values: Vec<f32>,
}

/// One or two channels of the plugin that are a port of the module.
struct Side {
    name: String,
    ports: Vec<usize>,
}

/// The program sets such a port by itself.
fn is_ours(port: &Port) -> bool {
    let ours = ["http://lv2plug.in/ns/lv2core#", "http://lv2plug.in/ns/ext/time#", "http://kxstudio.sf.net/ns/"];
    port.stands_for.as_ref().is_some_and(|what| ours.iter().any(|start| what.starts_with(start)))
}

fn knobs(ports: &[Port]) -> Vec<(Knob, Setting)> {
    let setting = |(index, port): (usize, &Port)| {
        if port.kind != Kind::Control || !port.input || port.hidden || is_ours(port) {
            return None;
        }
        let named = |value: f32| port.points.iter().find(|(at, _)| *at == value).map(|(_, name)| name.clone());
        let positions: Vec<(f32, String)> = match () {
            _ if port.points_only && port.points.len() > 1 => port.points.clone(),
            _ if port.on_or_off || port.button => {
                [(0.0, "Off"), (1.0, "On")].map(|(at, name)| (at, named(at).unwrap_or(name.into()))).to_vec()
            }
            _ if port.whole && (1.0..MOST_POSITIONS).contains(&(port.max - port.min)) => {
                let each = (port.min.round() as i32..=port.max.round() as i32).map(|at| at as f32);
                each.map(|at| (at, named(at).unwrap_or_else(|| at.to_string()))).collect()
            }
            _ => Vec::new(),
        };
        let (values, names): (Vec<f32>, Vec<String>) = positions.into_iter().unzip();
        let (min, max, default) = match values.is_empty() {
            true => (port.min, port.max, port.default),
            false => (0.0, values.len() as f32 - 1.0, nearest(&values, port.default) as f32),
        };
        let setting = Setting { name: port.name.clone(), min, max, default, positions: names };
        Some((Knob { port: index, values }, setting))
    };
    ports.iter().enumerate().filter_map(setting).collect()
}

fn nearest(values: &[f32], to: f32) -> usize {
    let far = |at: &usize| (values[*at] - to).abs();
    (0..values.len()).min_by(|a, b| far(a).total_cmp(&far(b))).unwrap_or(0)
}

/// The sound ports of one side, two by two: LV2 has a port for each channel.
fn sides(ports: &[Port], input: bool) -> Vec<Side> {
    let of = |side_chain: bool| -> Vec<usize> {
        let is = |port: &Port| port.kind == Kind::Audio && port.input == input && port.side_chain == side_chain;
        (0..ports.len()).filter(|index| is(&ports[*index])).collect()
    };
    let (main, keys) = (of(false), of(true));
    let side = |two: &[usize]| {
        let first = ports[two[0]].name.as_str();
        // "Left in" and "Right in" have no start in common, "Out 1" and "Out 2" have.
        let name = two.get(1).map_or(first, |second| {
            let same = first.chars().zip(ports[*second].name.chars()).take_while(|(a, b)| a == b);
            let common = &first[..same.map(|(a, _)| a.len_utf8()).sum()];
            common.trim_end_matches(|c: char| !c.is_alphanumeric())
        });
        let usual = if input { "In" } else { "Out" };
        Side { name: if name.is_empty() { usual.into() } else { name.into() }, ports: two.to_vec() }
    };
    main.chunks(2).chain(keys.chunks(2)).map(side).collect()
}

fn about(said: &Said) -> About {
    let names = |input| sides(&said.ports, input).into_iter().map(|side| side.name).collect::<Vec<_>>();
    let (inputs, outputs) = (names(true), names(false));
    let plays = said.ports.iter().any(|port| port.input && port.takes_notes);
    let group = match said.group {
        group::UTILITY if plays && outputs.is_empty() => group::NOTES,
        group::UTILITY if plays && inputs.is_empty() => group::SOURCE,
        group => group,
    };
    About {
        format: Format::Lv2,
        id: said.uri.clone(),
        name: said.name.clone(),
        maker: said.maker.clone(),
        group,
        inputs,
        outputs,
        settings: knobs(&said.ports).into_iter().map(|(_, setting)| setting).collect(),
    }
}

pub struct Lv2 {
    said: Said,
    descriptor: &'static Descriptor,
    /// The folder of the plugin, with a `/` at its end.
    bundle: CString,
    knobs: Vec<Knob>,
    inputs: Vec<Side>,
    outputs: Vec<Side>,
    /// Where each control port is to be, and where each that the plugin sets by itself was.
    wanted: Vec<AtomicU32>,
    shown: Vec<AtomicU32>,
    instance: Cell<*mut c_void>,
    given: RefCell<Option<Box<Given>>>,
    late: Cell<u32>,
    /// What the audio thread plays with. The main thread takes it away for as long as the
    /// plugin must not run, and nothing is heard from it then.
    run: Mutex<Option<Run>>,
    /// What it keeps has changed.
    dirty: AtomicBool,
    /// Its window has moved a parameter.
    moved: Cell<bool>,
    window: RefCell<Option<Window>>,
    window_is_open: AtomicBool,
    crashed: Crashed,
    /// How big the window is to be.
    size: Cell<Option<(u32, u32)>>,
    to_audio: RefCell<Option<rtrb::Producer<u8>>>,
    from_audio: RefCell<Option<rtrb::Consumer<u8>>>,
}

/// What belongs to the audio thread.
struct Run {
    /// What the control ports lead to.
    controls: Box<[f32]>,
    /// The event ports, each with its place among the ports.
    events: Vec<(usize, Sequence)>,
    /// Silence, a place for what nobody hears, and one for each input that is mono.
    spare: Vec<f32>,
    max_frames: usize,
    rate: f64,
    notes: Notes,
    /// The song as the plugin was told of it last, and the beat it would be at now.
    told: Option<(f64, bool, f64, f64)>,
    work: Option<Work>,
    from_window: rtrb::Consumer<u8>,
    to_window: rtrb::Producer<u8>,
    message: Vec<u64>,
}

/// What a plugin is given of the program for as long as it is there.
struct Given {
    map: Map,
    unmap: Unmap,
    rate: f32,
    longest: i32,
    shortest: i32,
    room: i32,
    choices: Vec<Choice>,
    desk: Desk,
    schedule: Schedule,
}

/// Where the audio thread leaves work that takes long.
struct Desk {
    mail: UnsafeCell<Option<rtrb::Producer<u8>>>,
    worker: OnceLock<Thread>,
}

/// The thread that does the work of a plugin.
struct Work {
    interface: &'static WorkerInterface,
    done: rtrb::Consumer<u8>,
    over: Arc<AtomicBool>,
    thread: JoinHandle<()>,
}

/// Set by the thread of a plugin when its work has crashed.
type Crashed = Arc<AtomicBool>;

struct Window {
    descriptor: &'static UiDescriptor,
    handle: *mut c_void,
    /// None if it shows a window of its own.
    ours: Option<PluginWindow>,
    inside: u32,
    /// What it was told of each control port.
    sent: Vec<f32>,
    message: Vec<u64>,
}

impl Given {
    fn new(rate: f64, max_frames: u32, mail: rtrb::Producer<u8>) -> Box<Self> {
        let mut given = Box::new(Self {
            map: Map { handle: null_mut(), map },
            unmap: Unmap { handle: null_mut(), unmap },
            rate: rate as f32,
            longest: max_frames as i32,
            shortest: 1,
            room: LEAST_ROOM as i32,
            choices: Vec::new(),
            desk: Desk { mail: UnsafeCell::new(Some(mail)), worker: OnceLock::new() },
            schedule: Schedule { handle: null_mut(), schedule_work },
        });
        given.schedule.handle = (&raw mut given.desk).cast();
        let ids = ids();
        let choice =
            |key: u32, kind: u32, value: *const c_void| Choice { context: 0, subject: 0, key, size: 4, kind, value };
        given.choices = vec![
            choice(uri(SAMPLE_RATE), ids.float, (&raw const given.rate).cast()),
            choice(uri(LONGEST), ids.int, (&raw const given.longest).cast()),
            choice(uri(SHORTEST), ids.int, (&raw const given.shortest).cast()),
            choice(uri(SEQUENCE_SIZE), ids.int, (&raw const given.room).cast()),
            Choice { context: 0, subject: 0, key: 0, size: 0, kind: 0, value: null() },
        ];
        given
    }

    /// What every part of the plugin is given.
    fn common(&self) -> Vec<(&'static str, *mut c_void)> {
        let mut common = vec![
            (MAP, (&raw const self.map).cast_mut().cast()),
            (UNMAP, (&raw const self.unmap).cast_mut().cast()),
            (OPTIONS, self.choices.as_ptr().cast_mut().cast()),
        ];
        common.extend(PROMISED.map(|promise| (promise, null_mut())));
        common
    }
}

/// Features, as a plugin is handed them.
struct Features {
    _names: Vec<CString>,
    _features: Vec<Feature>,
    list: Vec<*const Feature>,
}

impl Features {
    /// What the plugin must have and is not among these is an error.
    fn new(given: Vec<(&str, *mut c_void)>, needs: &[String]) -> Result<Self, String> {
        if let Some(missing) = needs.iter().find(|need| !given.iter().any(|(uri, _)| uri == need)) {
            return Err(format!("it needs {missing}, which this program does not have"));
        }
        let names: Vec<CString> = given.iter().map(|(uri, _)| CString::new(*uri).unwrap()).collect();
        let features: Vec<Feature> =
            names.iter().zip(&given).map(|(uri, (_, data))| Feature { uri: uri.as_ptr(), data: *data }).collect();
        let list = features.iter().map(|feature| &raw const *feature).chain([null()]).collect();
        Ok(Self { _names: names, _features: features, list })
    }
}

unsafe extern "C" fn schedule_work(desk: *mut c_void, size: u32, data: *const c_void) -> c_int {
    let desk = unsafe { &*desk.cast::<Desk>() };
    let body = unsafe { std::slice::from_raw_parts(data.cast::<u8>(), size as usize) };
    let Some(worker) = desk.worker.get() else { return 1 };
    let left = unsafe { &mut *desk.mail.get() }.as_mut().is_some_and(|mail| post(mail, 0, body));
    worker.unpark();
    !left as c_int
}

unsafe extern "C" fn respond(mail: *mut c_void, size: u32, data: *const c_void) -> c_int {
    let body = unsafe { std::slice::from_raw_parts(data.cast::<u8>(), size as usize) };
    !post(unsafe { &mut *mail.cast::<rtrb::Producer<u8>>() }, 0, body) as c_int
}

struct Handed(*mut c_void);
unsafe impl Send for Handed {}

impl Work {
    fn start(
        interface: &'static WorkerInterface,
        instance: *mut c_void,
        mut orders: rtrb::Consumer<u8>,
        crashed: Crashed,
    ) -> Self {
        let (mut answers, done) = rtrb::RingBuffer::new(MAIL);
        let (over, instance) = (Arc::new(AtomicBool::new(false)), Handed(instance));
        let ends = over.clone();
        let thread = std::thread::spawn(move || {
            let instance = &instance;
            let mut order = vec![0; MAIL / 8];
            while !ends.load(Relaxed) {
                while let Some((_, size)) = take(&mut orders, &mut order) {
                    if let Some(work) = interface.work {
                        let to = (&raw mut answers).cast();
                        let work = || unsafe { work(instance.0, respond, to, size as u32, order.as_ptr().cast()) };
                        if guard::run(work).is_none() {
                            crashed.store(true, Relaxed);
                            return;
                        }
                    }
                }
                std::thread::park();
            }
        });
        Self { interface, done, over, thread }
    }

    fn stop(self) {
        self.over.store(true, Relaxed);
        self.thread.thread().unpark();
        let _ = self.thread.join();
    }
}

impl Lv2 {
    /// How many audio ports it has in and out, and how many parameters.
    pub fn shape(&self) -> [usize; 3] {
        [self.inputs.len(), self.outputs.len(), self.knobs.len()]
    }

    pub fn new(bundle: &Path, uri: &str) -> Result<Self, String> {
        let said = text::read(bundle)?.into_iter().find(|said| said.uri == uri);
        Self::with(bundle, said.ok_or_else(|| format!("there is no plugin {uri} in it any more"))?)
    }

    fn with(bundle: &Path, said: Said) -> Result<Self, String> {
        type Find = unsafe extern "C" fn(u32) -> *const Descriptor;
        let find = unsafe { library(&said.binary)?.get::<Find>(b"lv2_descriptor\0") };
        let find = find.map_err(|_| "there is no LV2 plugin in it")?;
        let descriptors = (0..).map_while(|index| unsafe { find(index).as_ref::<'static>() });
        let is = |found: &&Descriptor| unsafe { CStr::from_ptr(found.uri) }.to_bytes() == said.uri.as_bytes();
        let descriptor = { descriptors }.find(is).ok_or("the plugin is not in its file")?;
        if descriptor.instantiate.is_none() || descriptor.connect_port.is_none() || descriptor.run.is_none() {
            return Err("it has not all that an LV2 plugin must have".into());
        }
        if said.ports.iter().any(|port| port.kind == Kind::Other && !port.may_be_left_open) {
            return Err("it has a port of a kind that this program does not know".into());
        }
        let start = |port: &Port| match port.stands_for.as_deref() {
            Some(ENABLED) => 1.0,
            _ => port.default,
        };
        let controls = || said.ports.iter().map(|port| AtomicU32::new(start(port).to_bits())).collect();
        let path = bundle.as_os_str().as_encoded_bytes().iter().copied().chain(*b"/").collect::<Vec<u8>>();
        Ok(Self {
            descriptor,
            bundle: CString::new(path).map_err(|e| e.to_string())?,
            knobs: knobs(&said.ports).into_iter().map(|(knob, _)| knob).collect(),
            inputs: sides(&said.ports, true),
            outputs: sides(&said.ports, false),
            wanted: controls(),
            shown: controls(),
            instance: Cell::new(null_mut()),
            given: RefCell::new(None),
            late: Cell::new(0),
            run: Mutex::new(None),
            dirty: AtomicBool::new(false),
            moved: Cell::new(false),
            window: RefCell::new(None),
            crashed: Crashed::default(),
            window_is_open: AtomicBool::new(false),
            size: Cell::new(None),
            to_audio: RefCell::new(None),
            from_audio: RefCell::new(None),
            said,
        })
    }

    fn extension<T>(&self, uri: &str) -> Option<&'static T> {
        let uri = CString::new(uri).unwrap();
        unsafe { (self.descriptor.extension_data?)(uri.as_ptr()).cast::<T>().as_ref() }
    }

    fn connect(&self, port: usize, to: *mut c_void) {
        unsafe { (self.descriptor.connect_port.unwrap())(self.instance.get(), port as u32, to) };
    }

    /// Takes down what `start` has set up.
    fn stop(&self) {
        self.close_window();
        let Some(run) = self.run.lock().unwrap_or_else(|e| e.into_inner()).take() else { return };
        if let Some(work) = run.work {
            work.stop();
        }
        let instance = self.instance.replace(null_mut());
        unsafe {
            if let Some(deactivate) = self.descriptor.deactivate {
                deactivate(instance);
            }
            if let Some(cleanup) = self.descriptor.cleanup {
                cleanup(instance);
            }
        }
        self.given.take();
    }

    /// Leads each port that is not sound to where it stays.
    fn connect_what_stays(&self, run: &mut Run) {
        for (index, port) in self.said.ports.iter().enumerate() {
            match port.kind {
                Kind::Control => self.connect(index, (&raw mut run.controls[index]).cast()),
                Kind::Cv | Kind::Audio => {
                    let at = if port.input { 0 } else { run.max_frames };
                    self.connect(index, unsafe { run.spare.as_mut_ptr().add(at) }.cast());
                }
                Kind::Events => {
                    let (_, sequence) = run.events.iter_mut().find(|(of, _)| *of == index).unwrap();
                    self.connect(index, sequence.start().cast());
                }
                Kind::Other => self.connect(index, null_mut()),
            }
        }
    }

    /// How late it is. LV2 plugins say so in a port, which only a run of the plugin sets.
    fn measure(&self, run: &mut Run) -> u32 {
        let Some(port) = self.said.ports.iter().position(|port| port.tells_latency) else { return 0 };
        let ids = ids();
        for (index, sequence) in &mut run.events {
            sequence.clear(ids, self.said.ports[*index].input);
        }
        let instance = self.instance.get();
        unsafe {
            (self.descriptor.run.unwrap())(instance, run.max_frames.min(64) as u32);
            if let (Some(stop), Some(start)) = (self.descriptor.deactivate, self.descriptor.activate) {
                stop(instance);
                start(instance);
            }
        }
        run.controls[port].clamp(0.0, 1e6) as u32
    }
}

impl Plugin for Lv2 {
    fn start(&self, rate: f64, max_frames: u32) -> Result<(), String> {
        self.stop();
        let (orders, desk) = rtrb::RingBuffer::new(MAIL);
        let given = Given::new(rate, max_frames, orders);
        let mut features = given.common();
        features.push((SCHEDULE, (&raw const given.schedule).cast_mut().cast()));
        let features = Features::new(features, &self.said.needs)?;
        let instantiate = self.descriptor.instantiate.unwrap();
        let instance = unsafe { instantiate(self.descriptor, rate, self.bundle.as_ptr(), features.list.as_ptr()) };
        if instance.is_null() {
            return Err("it did not start".into());
        }
        self.instance.set(instance);
        let work = self
            .extension::<WorkerInterface>(WORKER)
            .map(|interface| Work::start(interface, instance, desk, self.crashed.clone()));
        if let Some(work) = &work {
            let _ = given.desk.worker.set(work.thread.thread().clone());
        }
        let (to_audio, from_window) = rtrb::RingBuffer::new(MAIL);
        let (to_window, from_audio) = rtrb::RingBuffer::new(MAIL);
        (*self.to_audio.borrow_mut(), *self.from_audio.borrow_mut()) = (Some(to_audio), Some(from_audio));
        let events = self.said.ports.iter().enumerate().filter(|(_, port)| port.kind == Kind::Events);
        let max_frames = max_frames as usize;
        let mut run = Run {
            controls: self.wanted.iter().map(|value| f32::from_bits(value.load(Relaxed))).collect(),
            events: events.map(|(index, port)| (index, Sequence::new(port.room.max(LEAST_ROOM)))).collect(),
            spare: vec![0.0; (2 + self.inputs.len()) * max_frames],
            max_frames,
            rate,
            notes: Notes::new(),
            told: None,
            work,
            from_window,
            to_window,
            message: vec![0; MAIL / 8],
        };
        self.connect_what_stays(&mut run);
        if let Some(activate) = self.descriptor.activate {
            unsafe { activate(instance) };
        }
        self.late.set(self.measure(&mut run));
        self.given.replace(Some(given));
        *self.run.lock().unwrap_or_else(|e| e.into_inner()) = Some(run);
        Ok(())
    }

    fn latency(&self) -> u32 {
        self.late.get()
    }

    fn value(&self, param: usize) -> f32 {
        let Some(knob) = self.knobs.get(param) else { return f32::NAN };
        let value = f32::from_bits(self.wanted[knob.port].load(Relaxed));
        if knob.values.is_empty() { value } else { nearest(&knob.values, value) as f32 }
    }

    fn text(&self, param: usize, value: f32) -> Option<String> {
        let knob = self.knobs.get(param)?;
        let port = &self.said.ports[knob.port];
        if !knob.values.is_empty() {
            return None;
        }
        if let Some((_, name)) = port.points.iter().find(|(at, _)| *at == value) {
            return Some(name.clone());
        }
        let digits = if port.whole { 0 } else { 2 };
        let unit = port.unit.as_deref().unwrap_or_default();
        Some(format!("{value:.digits$} {unit}").trim_end().to_string())
    }

    fn save(&self) -> Option<Vec<u8>> {
        let save = self.extension::<StateInterface>(STATE)?.save?;
        let mut kept: Vec<atoms::Kept> = Vec::new();
        self.with_state_features(|features| unsafe {
            save(self.instance.get(), atoms::store, (&raw mut kept).cast(), 3, features)
        })?;
        Some(atoms::pack(kept))
    }

    fn load(&self, kept: &[u8]) -> bool {
        let Some(restore) = self.extension::<StateInterface>(STATE).and_then(|state| state.restore) else {
            return false;
        };
        let Some(kept) = atoms::unpack(kept) else { return false };
        // It must not run meanwhile.
        let _run = self.run.lock().unwrap_or_else(|e| e.into_inner());
        let done = self.with_state_features(|features| unsafe {
            restore(self.instance.get(), atoms::retrieve, (&raw const kept).cast_mut().cast(), 0, features)
        });
        done == Some(0)
    }

    fn keeps_without_saying(&self) -> bool {
        self.extension::<StateInterface>(STATE).is_some()
    }

    fn has_window(&self) -> bool {
        self.said.screen.is_some()
    }

    fn open_window(&self, title: &str) -> Result<(), String> {
        if self.window_is_open() {
            return Ok(());
        }
        let screen = self.said.screen.as_ref().ok_or("it has no window")?;
        type Find = unsafe extern "C" fn(u32) -> *const UiDescriptor;
        let find = unsafe { library(&screen.binary)?.get::<Find>(b"lv2ui_descriptor\0") };
        let find = find.map_err(|_| "there is no window in its file")?;
        let descriptors = (0..).map_while(|index| unsafe { find(index).as_ref::<'static>() });
        let is = |found: &&UiDescriptor| unsafe { CStr::from_ptr(found.uri) }.to_bytes() == screen.uri.as_bytes();
        let descriptor = { descriptors }.find(is).ok_or("its window is not in its file")?;
        let instantiate = descriptor.instantiate.ok_or("it has no window")?;

        let ours = if screen.in_its_own { None } else { Some(PluginWindow::new(title, (640, 480))?) };
        let this = (&raw const *self).cast_mut().cast::<c_void>();
        // These stay for the life of the program: some windows look at them again later.
        let resize = Box::leak(Box::new(Resize { handle: this, resize: Some(wants_size) }));
        let port_map = Box::leak(Box::new(PortMap { handle: this, port_index }));
        let data = Box::leak(Box::new(DataAccess { data_access: self.descriptor.extension_data }));
        let given = self.given.borrow();
        let given = given.as_ref().ok_or("it does not run")?;
        let mut features = given.common();
        features.extend([
            (RESIZE, (&raw mut *resize).cast()),
            (PORT_MAP, (&raw mut *port_map).cast()),
            (DATA_ACCESS, (&raw mut *data).cast()),
            (INSTANCE_ACCESS, self.instance.get()),
            (IDLE, null_mut()),
        ]);
        if let Some(ours) = &ours {
            features.push((PARENT, ours.id() as usize as *mut c_void));
        }
        let features = Features::new(features, &screen.needs)?;
        let uri = CString::new(self.said.uri.as_str()).unwrap();
        self.size.set(None);
        let mut widget = null_mut();
        let handle = unsafe {
            let features = features.list.as_ptr();
            instantiate(descriptor, uri.as_ptr(), self.bundle.as_ptr(), write, this, &mut widget, features)
        };
        if handle.is_null() {
            return Err("it did not open its window".into());
        }
        self.window_is_open.store(true, Relaxed);
        let window = Window {
            descriptor,
            handle,
            inside: widget as usize as u32,
            ours,
            sent: vec![f32::NAN; self.said.ports.len()],
            message: vec![0; MAIL / 8],
        };
        if let Some(ours) = &window.ours {
            if let Some(size) = self.size.take().or_else(|| ours.size_of(window.inside)) {
                ours.resize(size);
            }
            ours.show();
        }
        if let Some(show) = window.extension::<Show>(SHOW).filter(|_| window.ours.is_none()).and_then(|show| show.show)
        {
            unsafe { show(handle) };
        }
        self.window.replace(Some(window));
        self.tell_the_window();
        Ok(())
    }

    fn close_window(&self) {
        self.window_is_open.store(false, Relaxed);
        let Some(window) = self.window.take() else { return };
        unsafe {
            if let Some(hide) = window.extension::<Show>(SHOW).filter(|_| window.ours.is_none()).and_then(|s| s.hide) {
                hide(window.handle);
            }
            if let Some(cleanup) = window.descriptor.cleanup {
                cleanup(window.handle);
            }
        }
        self.dirty.store(self.keeps_without_saying(), Relaxed);
    }

    fn take_window_away(&self) {
        // The call that crashed may have left it borrowed, and is never coming back.
        drop(unsafe { (*self.window.as_ptr()).take() });
    }

    fn window_is_open(&self) -> bool {
        self.window.borrow().is_some()
    }

    fn idle(&self) -> Asks {
        self.tell_the_window();
        self.look_after_the_window();
        Asks {
            look_at_values: self.moved.take(),
            keep: self.dirty.swap(false, Relaxed) && self.keeps_without_saying(),
            restart: false,
            crashed: self.crashed.load(Relaxed),
        }
    }

    unsafe fn process(&self, raw: &RawProcess, set: &[(usize, f32)], told: &mut dyn FnMut(usize, f32)) -> bool {
        for (param, value) in set {
            let knob = &self.knobs[*param];
            let value = knob.values.get(value.round() as usize).copied().unwrap_or(*value);
            self.wanted[knob.port].store(value.to_bits(), Relaxed);
        }
        let mut run = match self.run.try_lock() {
            Ok(run) => run,
            Err(TryLockError::Poisoned(run)) => run.into_inner(),
            // Its state is being loaded.
            Err(TryLockError::WouldBlock) => {
                for port in 0..self.outputs.len() {
                    unsafe { (*raw.outputs.add(port)).write_bytes(0, raw.frames as usize * 2) };
                }
                return true;
            }
        };
        match &mut *run {
            Some(run) => {
                unsafe { self.make_sound(run, raw, told) };
                true
            }
            None => false,
        }
    }
}

impl Lv2 {
    unsafe fn make_sound(&self, run: &mut Run, raw: &RawProcess, told: &mut dyn FnMut(usize, f32)) {
        let (ids, frames) = (ids(), raw.frames as usize);
        let song = unsafe { raw.song.as_ref() };
        for (index, port) in self.said.ports.iter().enumerate() {
            if port.kind == Kind::Control && port.input {
                run.controls[index] = match (port.stands_for.as_deref(), song) {
                    (Some(TIME_TEMPO), Some(song)) => song.tempo as f32,
                    _ => f32::from_bits(self.wanted[index].load(Relaxed)),
                };
            }
        }
        for (at, side) in self.inputs.iter().enumerate() {
            let sound = unsafe { *raw.inputs.add(at) };
            match side.ports[..] {
                [left, right] => {
                    self.connect(left, sound.cast_mut().cast());
                    self.connect(right, unsafe { sound.add(frames) }.cast_mut().cast());
                }
                _ => {
                    let both = &mut run.spare[(2 + at) * run.max_frames..][..frames];
                    for (frame, both) in both.iter_mut().enumerate() {
                        *both = unsafe { *sound.add(frame) + *sound.add(frames + frame) } / 2.0;
                    }
                    self.connect(side.ports[0], both.as_mut_ptr().cast());
                }
            }
        }
        for (at, side) in self.outputs.iter().enumerate() {
            let sound = unsafe { *raw.outputs.add(at) };
            for (channel, port) in side.ports.iter().enumerate() {
                self.connect(*port, unsafe { sound.add(channel * frames) }.cast());
            }
        }
        self.write_events(run, raw, song, ids);

        let instance = self.instance.get();
        unsafe { (self.descriptor.run.unwrap())(instance, raw.frames) };
        if let Some(work) = &mut run.work {
            while let Some((_, size)) = take(&mut work.done, &mut run.message) {
                if let Some(answer) = work.interface.work_response {
                    unsafe { answer(instance, size as u32, run.message.as_ptr().cast()) };
                }
            }
            if let Some(end_run) = work.interface.end_run {
                unsafe { end_run(instance) };
            }
        }

        self.read_events(run, raw, ids);
        for (at, side) in self.outputs.iter().enumerate().filter(|(_, side)| side.ports.len() == 1) {
            let sound = unsafe { *raw.outputs.add(at) };
            debug_assert_eq!(side.ports.len(), 1);
            unsafe { sound.add(frames).copy_from_nonoverlapping(sound, frames) };
        }
        for (index, port) in self.said.ports.iter().enumerate() {
            if port.kind == Kind::Control && !port.input {
                self.shown[index].store(run.controls[index].to_bits(), Relaxed);
            }
        }
        // A button has been pressed for one chunk, and is let go.
        for (param, knob) in self.knobs.iter().enumerate() {
            let port = &self.said.ports[knob.port];
            if port.button && run.controls[knob.port] != port.default {
                self.wanted[knob.port].store(port.default.to_bits(), Relaxed);
                told(param, nearest(&knob.values, port.default) as f32);
            }
        }
    }

    fn write_events(&self, run: &mut Run, raw: &RawProcess, song: Option<&Song>, ids: &Ids) {
        for (index, sequence) in &mut run.events {
            sequence.clear(ids, self.said.ports[*index].input);
        }
        if let Some(song) = song {
            let (tempo, playing) = (song.tempo, song.playing != 0);
            let goes_on = run.told.is_some_and(|(was, played, bar, beat)| {
                (was, played, bar) == (tempo, playing, song.bar_length) && (beat - song.beat).abs() < 1e-3
            });
            if !goes_on {
                let position = atoms::position(ids, song, run.rate);
                let mut inputs = run.events.iter_mut().filter(|(index, _)| self.said.ports[*index].input);
                inputs.all(|(_, sequence)| sequence.push(0, ids.object, position.bytes()));
            }
            let on = if playing { raw.frames as f64 / run.rate * tempo / 60.0 } else { 0.0 };
            run.told = Some((tempo, playing, song.bar_length, song.beat + on));
        }
        while let Some((port, size)) = take(&mut run.from_window, &mut run.message) {
            let message = atoms::bytes(&run.message, size);
            if let (Some((_, to)), Some((kind, body))) =
                (run.events.iter_mut().find(|(index, _)| *index == port as usize), atoms::open(message))
            {
                to.push(0, kind, body);
            }
        }
        let played = |index: usize| self.said.ports[index].input && self.said.ports[index].takes_notes;
        let Some((_, to)) = run.events.iter_mut().find(|(index, _)| played(*index)) else { return };
        if raw.n_events > 0 {
            let events = unsafe { std::slice::from_raw_parts(raw.events, raw.n_events as usize) };
            for event in events {
                run.notes.as_midi(event, &mut |midi| _ = to.push(event.offset as i64, ids.midi, &midi));
            }
        }
    }

    fn read_events(&self, run: &mut Run, raw: &RawProcess, ids: &Ids) {
        let open = self.window_is_open.load(Relaxed);
        let Run { events, to_window, .. } = run;
        for (index, sequence) in events.iter().filter(|(index, _)| !self.said.ports[*index].input) {
            sequence.each(ids, |frame, kind, body, whole| {
                if let (true, &[status, ref rest @ ..]) = (kind == ids.midi, body) {
                    let data = [status, rest.first().copied().unwrap_or(0), rest.get(1).copied().unwrap_or(0)];
                    send_midi(raw, frame.max(0) as u32, data);
                }
                if kind == ids.object && body.get(4..8) == Some(&ids.state_changed.to_ne_bytes()) {
                    self.dirty.store(true, Relaxed);
                }
                if open {
                    post(to_window, *index as u32, whole);
                }
            });
        }
    }

    /// Calls this with what a plugin is given to save itself and to load what it has saved.
    fn with_state_features(&self, call: impl FnOnce(*const *const Feature) -> c_int) -> Option<c_int> {
        let given = self.given.borrow();
        let given = given.as_ref()?;
        let paths = atoms::MapPath::new();
        let free = atoms::FreePath::new();
        let mut features = given.common();
        features.push((SCHEDULE, (&raw const given.schedule).cast_mut().cast()));
        features.push((atoms::MAP_PATH, (&raw const paths).cast_mut().cast()));
        features.push((atoms::FREE_PATH, (&raw const free).cast_mut().cast()));
        Some(call(Features::new(features, &[]).ok()?.list.as_ptr()))
    }

    fn tell_the_window(&self) {
        let mut window = self.window.borrow_mut();
        let Some(Window { descriptor, handle, sent, message, .. }) = &mut *window else { return };
        let Some(tell) = descriptor.port_event else { return };
        for (index, port) in self.said.ports.iter().enumerate().filter(|(_, port)| port.kind == Kind::Control) {
            let from = if port.input { &self.wanted } else { &self.shown };
            let now = f32::from_bits(from[index].load(Relaxed));
            if sent[index].to_bits() != now.to_bits() {
                sent[index] = now;
                unsafe { tell(*handle, index as u32, 4, 0, (&raw const now).cast()) };
            }
        }
        if let Some(mail) = &mut *self.from_audio.borrow_mut() {
            while let Some((port, size)) = take(mail, message) {
                unsafe { tell(*handle, port, size as u32, ids().event_transfer, message.as_ptr().cast()) };
            }
        }
    }

    fn look_after_the_window(&self) {
        let mut closed = false;
        if let Some(window) = &*self.window.borrow() {
            if let Some(idle) = window.extension::<Idle>(IDLE).and_then(|idle| idle.idle) {
                closed = unsafe { idle(window.handle) } != 0;
            }
            if let Some(ours) = &window.ours {
                if let Some(size) = self.size.take() {
                    ours.resize(size);
                }
                for event in ours.events() {
                    match event {
                        WindowEvent::Closed => closed = true,
                        WindowEvent::Resized(wide, tall) => {
                            if ours.size_of(window.inside) != Some((wide, tall)) {
                                ours.resize_inside(window.inside, (wide, tall));
                            }
                        }
                    }
                }
            }
        }
        if closed {
            self.close_window();
        }
    }
}

impl Window {
    fn extension<T>(&self, uri: &str) -> Option<&'static T> {
        let uri = CString::new(uri).unwrap();
        unsafe { (self.descriptor.extension_data?)(uri.as_ptr()).cast::<T>().as_ref() }
    }
}

/// The window of a plugin has moved a control port, or has a message for an event port.
unsafe extern "C" fn write(plugin: *mut c_void, port: u32, size: u32, protocol: u32, data: *const c_void) {
    let plugin = unsafe { &*plugin.cast::<Lv2>() };
    if protocol == 0 && size == 4 && plugin.said.ports.get(port as usize).is_some_and(|port| port.input) {
        plugin.wanted[port as usize].store(unsafe { data.cast::<u32>().read_unaligned() }, Relaxed);
        plugin.moved.set(true);
    } else if protocol == ids().event_transfer {
        let message = unsafe { std::slice::from_raw_parts(data.cast::<u8>(), size as usize) };
        if let Some(mail) = &mut *plugin.to_audio.borrow_mut() {
            post(mail, port, message);
        }
        plugin.dirty.store(true, Relaxed);
    }
}

unsafe extern "C" fn wants_size(plugin: *mut c_void, wide: c_int, tall: c_int) -> c_int {
    unsafe { &*plugin.cast::<Lv2>() }.size.set(Some((wide.max(1) as u32, tall.max(1) as u32)));
    0
}

unsafe extern "C" fn port_index(plugin: *mut c_void, symbol: *const c_char) -> u32 {
    let (plugin, symbol) = unsafe { (&*plugin.cast::<Lv2>(), CStr::from_ptr(symbol)) };
    let at = plugin.said.ports.iter().position(|port| port.symbol.as_bytes() == symbol.to_bytes());
    at.map_or(u32::MAX, |at| at as u32)
}

impl Drop for Lv2 {
    fn drop(&mut self) {
        self.stop();
    }
}
