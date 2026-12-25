//! What a VST3 plugin can ask of the program, and the objects in which it is handed things.

#![allow(non_snake_case, non_upper_case_globals)]

use super::*;
use std::collections::HashMap;
use std::ffi::{CStr, c_int};
use std::sync::OnceLock;
use std::sync::atomic::AtomicI32;
use std::time::{Duration, Instant};
use vst3::Steinberg::IBStream_::IStreamSeekMode_::{kIBSeekCur, kIBSeekEnd};
use vst3::Steinberg::Linux::*;
use vst3::{Class, ComRef};

/// A parameter on its way from one part of the plugin to the other. Only the latest value is
/// kept, so no change is lost while nobody listens.
pub struct Dial {
    pub id: ParamID,
    /// Which setting of the module it is, if it is one.
    pub knob: Option<usize>,
    pub to_processor: AtomicU64,
    pub to_controller: AtomicU64,
}

/// No number from 0 to 1 looks like this.
pub const NOTHING: u64 = u64::MAX;

pub fn taken(value: &AtomicU64) -> Option<f64> {
    Some(value.swap(NOTHING, Relaxed)).filter(|bits| *bits != NOTHING).map(f64::from_bits)
}

pub struct Dials {
    pub list: Vec<Dial>,
    pub places: HashMap<ParamID, usize>,
    /// There is something for the processor.
    pub touched: AtomicBool,
}

impl Dials {
    pub fn of(&self, id: ParamID) -> Option<&Dial> {
        self.places.get(&id).map(|place| &self.list[*place])
    }
}

pub struct Host {
    /// Known once the plugin has been asked for its parameters.
    pub dials: OnceLock<Dials>,
    /// `RestartFlags` of what has changed.
    pub restart: AtomicI32,
    pub dirty: AtomicBool,
    /// The size that the plugin wants its window to have: the width in the upper half.
    pub resize: AtomicU64,
    timers: Mutex<Vec<Timer>>,
    files: Mutex<Vec<(ComPtr<IEventHandler>, c_int)>>,
}

struct Timer {
    handler: ComPtr<ITimerHandler>,
    every: Duration,
    next: Instant,
}

impl Class for Host {
    type Interfaces = (IHostApplication, IComponentHandler, IComponentHandler2, IPlugFrame, IRunLoop);
}

impl Host {
    pub fn new() -> Self {
        Self {
            dials: OnceLock::new(),
            restart: AtomicI32::new(0),
            dirty: AtomicBool::new(false),
            resize: AtomicU64::new(0),
            timers: Mutex::default(),
            files: Mutex::default(),
        }
    }

    /// Calls the timers that have run out, and those who wait for a file or a socket with
    /// something in it. Any of these calls can end another one.
    pub fn do_what_is_due(&self) {
        let now = Instant::now();
        let due =
            |timer: &mut Timer| (timer.next <= now).then(|| (timer.next = now + timer.every, timer.handler.clone()).1);
        let due: Vec<_> = self.timers.lock().unwrap().iter_mut().filter_map(due).collect();
        for handler in due {
            let still_there =
                self.timers.lock().unwrap().iter().any(|timer| timer.handler.as_ptr() == handler.as_ptr());
            if still_there {
                unsafe { handler.onTimer() };
            }
        }
        #[cfg(unix)]
        self.look_at_the_files();
    }

    /// Calls those who wait for a file or a socket that has something in it now.
    #[cfg(unix)]
    fn look_at_the_files(&self) {
        let files = self.files.lock().unwrap().clone();
        if files.is_empty() {
            return;
        }
        let wait = |(_, fd): &(_, c_int)| libc::pollfd { fd: *fd, events: libc::POLLIN, revents: 0 };
        let mut wanted: Vec<libc::pollfd> = files.iter().map(wait).collect();
        if unsafe { libc::poll(wanted.as_mut_ptr(), wanted.len() as _, 0) } <= 0 {
            return;
        }
        for ((handler, fd), _) in files.iter().zip(&wanted).filter(|(_, file)| file.revents != 0) {
            let still_there =
                |(other, its): &(ComPtr<IEventHandler>, c_int)| (other.as_ptr(), its) == (handler.as_ptr(), fd);
            if self.files.lock().unwrap().iter().any(still_there) {
                unsafe { handler.onFDIsSet(*fd) };
            }
        }
    }
}

impl IHostApplicationTrait for Host {
    unsafe fn getName(&self, name: *mut String128) -> tresult {
        let mut room = [0; 128];
        room.iter_mut().zip("NootTracker".encode_utf16()).for_each(|(to, c)| *to = c);
        unsafe { *name = room };
        kResultOk
    }

    unsafe fn createInstance(&self, _: *mut TUID, iid: *mut TUID, object: *mut *mut c_void) -> tresult {
        let wanted = unsafe { *iid }.map(|byte| byte as u8);
        let made = if wanted == IMessage::IID {
            ComWrapper::new(Message::default()).to_com_ptr::<IMessage>().unwrap().into_raw().cast()
        } else if wanted == IAttributeList::IID {
            ComWrapper::new(Attributes::default()).to_com_ptr::<IAttributeList>().unwrap().into_raw().cast()
        } else {
            return kNoInterface;
        };
        unsafe { *object = made };
        kResultOk
    }
}

impl IComponentHandlerTrait for Host {
    unsafe fn beginEdit(&self, _: ParamID) -> tresult {
        kResultOk
    }

    unsafe fn performEdit(&self, id: ParamID, value: ParamValue) -> tresult {
        if let Some(dials) = self.dials.get()
            && let Some(dial) = dials.of(id)
        {
            dial.to_processor.store(value.to_bits(), Relaxed);
            dials.touched.store(true, Release);
        }
        kResultOk
    }

    unsafe fn endEdit(&self, _: ParamID) -> tresult {
        kResultOk
    }

    unsafe fn restartComponent(&self, flags: int32) -> tresult {
        self.restart.fetch_or(flags, Relaxed);
        kResultOk
    }
}

impl IComponentHandler2Trait for Host {
    unsafe fn setDirty(&self, state: TBool) -> tresult {
        self.dirty.fetch_or(state != 0, Relaxed);
        kResultOk
    }

    unsafe fn requestOpenEditor(&self, _: FIDString) -> tresult {
        kNotImplemented
    }

    unsafe fn startGroupEdit(&self) -> tresult {
        kResultOk
    }

    unsafe fn finishGroupEdit(&self) -> tresult {
        kResultOk
    }
}

impl IPlugFrameTrait for Host {
    unsafe fn resizeView(&self, view: *mut IPlugView, size: *mut ViewRect) -> tresult {
        let Some(view) = (unsafe { ComRef::from_raw(view) }) else { return kInvalidArgument };
        let its = unsafe { *size };
        let (wide, tall) = ((its.right - its.left).max(1) as u64, (its.bottom - its.top).max(1) as u64);
        self.resize.store(wide << 32 | tall, Relaxed);
        unsafe { view.onSize(size) }
    }
}

impl IRunLoopTrait for Host {
    unsafe fn registerEventHandler(&self, handler: *mut IEventHandler, fd: FileDescriptor) -> tresult {
        let Some(handler) = (unsafe { ComRef::from_raw(handler) }) else { return kInvalidArgument };
        self.files.lock().unwrap().push((handler.to_com_ptr(), fd));
        kResultOk
    }

    unsafe fn unregisterEventHandler(&self, handler: *mut IEventHandler) -> tresult {
        let gone: Vec<_> = self.files.lock().unwrap().extract_if(.., |(known, _)| known.as_ptr() == handler).collect();
        if gone.is_empty() { kResultFalse } else { kResultOk }
    }

    unsafe fn registerTimer(&self, handler: *mut ITimerHandler, every: TimerInterval) -> tresult {
        let Some(handler) = (unsafe { ComRef::from_raw(handler) }) else { return kInvalidArgument };
        let every = Duration::from_millis(every);
        self.timers.lock().unwrap().push(Timer { handler: handler.to_com_ptr(), every, next: Instant::now() + every });
        kResultOk
    }

    unsafe fn unregisterTimer(&self, handler: *mut ITimerHandler) -> tresult {
        let gone: Vec<_> =
            self.timers.lock().unwrap().extract_if(.., |known| known.handler.as_ptr() == handler).collect();
        if gone.is_empty() { kResultFalse } else { kResultOk }
    }
}

/// What one part of a plugin sends to the other.
struct Message {
    name: RefCell<CString>,
    attributes: ComWrapper<Attributes>,
}

impl Default for Message {
    fn default() -> Self {
        Self { name: RefCell::default(), attributes: ComWrapper::new(Attributes::default()) }
    }
}

impl Class for Message {
    type Interfaces = (IMessage,);
}

impl IMessageTrait for Message {
    unsafe fn getMessageID(&self) -> FIDString {
        self.name.borrow().as_ptr()
    }

    unsafe fn setMessageID(&self, name: FIDString) {
        self.name.replace(if name.is_null() { CString::default() } else { unsafe { CStr::from_ptr(name) }.into() });
    }

    unsafe fn getAttributes(&self) -> *mut IAttributeList {
        self.attributes.as_com_ref().unwrap().as_ptr()
    }
}

enum Attribute {
    Int(i64),
    Float(f64),
    /// With the zero at its end.
    Text(Vec<TChar>),
    Bytes(Vec<u8>),
}

#[derive(Default)]
struct Attributes(RefCell<HashMap<CString, Attribute>>);

impl Class for Attributes {
    type Interfaces = (IAttributeList,);
}

impl Attributes {
    unsafe fn set(&self, name: IAttributeList_::AttrID, to: Attribute) -> tresult {
        self.0.borrow_mut().insert(unsafe { CStr::from_ptr(name) }.into(), to);
        kResultOk
    }

    /// Runs `give` on what is there under a name. It says whether it is of the right kind.
    unsafe fn get(&self, name: IAttributeList_::AttrID, give: impl FnOnce(&Attribute) -> bool) -> tresult {
        match self.0.borrow().get(unsafe { CStr::from_ptr(name) }).is_some_and(give) {
            true => kResultOk,
            false => kResultFalse,
        }
    }
}

impl IAttributeListTrait for Attributes {
    unsafe fn setInt(&self, name: IAttributeList_::AttrID, value: int64) -> tresult {
        unsafe { self.set(name, Attribute::Int(value)) }
    }

    unsafe fn getInt(&self, name: IAttributeList_::AttrID, value: *mut int64) -> tresult {
        unsafe { self.get(name, |its| matches!(its, Attribute::Int(its) if { *value = *its; true })) }
    }

    unsafe fn setFloat(&self, name: IAttributeList_::AttrID, value: f64) -> tresult {
        unsafe { self.set(name, Attribute::Float(value)) }
    }

    unsafe fn getFloat(&self, name: IAttributeList_::AttrID, value: *mut f64) -> tresult {
        unsafe { self.get(name, |its| matches!(its, Attribute::Float(its) if { *value = *its; true })) }
    }

    unsafe fn setString(&self, name: IAttributeList_::AttrID, string: *const TChar) -> tresult {
        let length = (0..).take_while(|at| unsafe { *string.add(*at) } != 0).count();
        unsafe { self.set(name, Attribute::Text(std::slice::from_raw_parts(string, length + 1).to_vec())) }
    }

    unsafe fn getString(&self, name: IAttributeList_::AttrID, string: *mut TChar, room: uint32) -> tresult {
        let room = room as usize / size_of::<TChar>();
        let give = |its: &Attribute| {
            let Attribute::Text(its) = its else { return false };
            let count = its.len().min(room);
            unsafe { string.copy_from_nonoverlapping(its.as_ptr(), count) };
            if count > 0 {
                unsafe { *string.add(count - 1) = 0 };
            }
            true
        };
        unsafe { self.get(name, give) }
    }

    unsafe fn setBinary(&self, name: IAttributeList_::AttrID, data: *const c_void, size: uint32) -> tresult {
        let bytes = if size == 0 { &[][..] } else { unsafe { std::slice::from_raw_parts(data.cast(), size as usize) } };
        unsafe { self.set(name, Attribute::Bytes(bytes.to_vec())) }
    }

    unsafe fn getBinary(&self, name: IAttributeList_::AttrID, data: *mut *const c_void, size: *mut uint32) -> tresult {
        let give = |its: &Attribute| {
            let Attribute::Bytes(its) = its else { return false };
            unsafe { (*data, *size) = (its.as_ptr().cast(), its.len() as u32) };
            true
        };
        unsafe { self.get(name, give) }
    }
}

/// What a plugin writes its state into and reads it from.
pub struct Stream {
    bytes: RefCell<Vec<u8>>,
    at: Cell<usize>,
}

impl Class for Stream {
    type Interfaces = (IBStream,);
}

impl Stream {
    pub fn new(bytes: Vec<u8>) -> ComWrapper<Self> {
        ComWrapper::new(Self { bytes: RefCell::new(bytes), at: Cell::new(0) })
    }

    pub fn go_to_the_start(&self) {
        self.at.set(0);
    }

    pub fn bytes(&self) -> Vec<u8> {
        self.bytes.borrow().clone()
    }
}

impl IBStreamTrait for Stream {
    unsafe fn read(&self, to: *mut c_void, wanted: int32, done: *mut int32) -> tresult {
        let bytes = self.bytes.borrow();
        let left = bytes.get(self.at.get()..).unwrap_or_default();
        let count = left.len().min(wanted.max(0) as usize);
        unsafe { to.cast::<u8>().copy_from_nonoverlapping(left.as_ptr(), count) };
        self.at.set(self.at.get() + count);
        if let Some(done) = unsafe { done.as_mut() } {
            *done = count as i32;
        }
        kResultOk
    }

    unsafe fn write(&self, from: *mut c_void, size: int32, done: *mut int32) -> tresult {
        let mut bytes = self.bytes.borrow_mut();
        let (start, size) = (self.at.get(), size.max(0) as usize);
        if bytes.len() < start + size {
            bytes.resize(start + size, 0);
        }
        unsafe { bytes[start..].as_mut_ptr().copy_from_nonoverlapping(from.cast(), size) };
        self.at.set(start + size);
        if let Some(done) = unsafe { done.as_mut() } {
            *done = size as i32;
        }
        kResultOk
    }

    unsafe fn seek(&self, by: int64, from: int32, now: *mut int64) -> tresult {
        let start = match from as IBStream_::IStreamSeekMode {
            kIBSeekCur => self.at.get(),
            kIBSeekEnd => self.bytes.borrow().len(),
            _ => 0,
        };
        self.at.set((start as i64 + by).max(0) as usize);
        unsafe { self.tell(now) };
        kResultOk
    }

    unsafe fn tell(&self, now: *mut int64) -> tresult {
        if let Some(now) = unsafe { now.as_mut() } {
            *now = self.at.get() as i64;
        }
        kResultOk
    }
}

/// A list of notes for one chunk. There is room for so many, as none can be made while sound is.
pub struct Events(UnsafeCell<Vec<TheirEvent>>);

impl Class for Events {
    type Interfaces = (IEventList,);
}

impl Events {
    pub fn with_room(most: usize) -> ComWrapper<Self> {
        ComWrapper::new(Self(UnsafeCell::new(Vec::with_capacity(most))))
    }

    pub fn clear(&self) {
        unsafe { (*self.0.get()).clear() };
    }

    pub fn push(&self, event: TheirEvent) -> bool {
        let events = unsafe { &mut *self.0.get() };
        let room = events.len() < events.capacity();
        if room {
            events.push(event);
        }
        room
    }

    pub fn all(&self) -> &[TheirEvent] {
        unsafe { &*self.0.get() }
    }
}

impl IEventListTrait for Events {
    unsafe fn getEventCount(&self) -> int32 {
        self.all().len() as i32
    }

    unsafe fn getEvent(&self, index: int32, event: *mut TheirEvent) -> tresult {
        let Some(its) = self.all().get(index as usize) else { return kInvalidArgument };
        unsafe { *event = *its };
        kResultOk
    }

    unsafe fn addEvent(&self, event: *mut TheirEvent) -> tresult {
        if self.push(unsafe { *event }) { kResultOk } else { kOutOfMemory }
    }
}

/// Where a parameter is at some moments of a chunk.
pub struct Queue {
    id: Cell<ParamID>,
    points: UnsafeCell<Vec<(int32, ParamValue)>>,
}

/// How many moments there is room for. The last one gives way to any more.
const MOST_POINTS: usize = 4;

impl Class for Queue {
    type Interfaces = (IParamValueQueue,);
}

impl Queue {
    fn points(&self) -> &[(int32, ParamValue)] {
        unsafe { &*self.points.get() }
    }

    fn add(&self, at: int32, value: ParamValue) {
        let points = unsafe { &mut *self.points.get() };
        let full = points.len() == MOST_POINTS;
        match points.last_mut() {
            Some(last) if full || last.0 == at => *last = (at, value),
            _ => points.push((at, value)),
        }
    }
}

impl IParamValueQueueTrait for Queue {
    unsafe fn getParameterId(&self) -> ParamID {
        self.id.get()
    }

    unsafe fn getPointCount(&self) -> int32 {
        self.points().len() as i32
    }

    unsafe fn getPoint(&self, index: int32, at: *mut int32, value: *mut ParamValue) -> tresult {
        let Some(point) = self.points().get(index as usize) else { return kInvalidArgument };
        unsafe { (*at, *value) = *point };
        kResultOk
    }

    unsafe fn addPoint(&self, at: int32, value: ParamValue, index: *mut int32) -> tresult {
        self.add(at, value);
        if let Some(index) = unsafe { index.as_mut() } {
            *index = self.points().len() as i32 - 1;
        }
        kResultOk
    }
}

/// The parameters that change in a chunk, with room for each that there is.
pub struct Changes {
    queues: Vec<ComWrapper<Queue>>,
    used: Cell<usize>,
}

impl Class for Changes {
    type Interfaces = (IParameterChanges,);
}

impl Changes {
    pub fn with_room(most: usize) -> ComWrapper<Self> {
        let queue = || Queue { id: Cell::new(0), points: UnsafeCell::new(Vec::with_capacity(MOST_POINTS)) };
        let queues = (0..most).map(|_| ComWrapper::new(queue())).collect();
        ComWrapper::new(Self { queues, used: Cell::new(0) })
    }

    pub fn clear(&self) {
        self.used.set(0);
    }

    /// Where the queue of a parameter is. It gets one if it has none.
    fn place(&self, id: ParamID) -> Option<usize> {
        let used = self.used.get();
        if let Some(place) = self.queues[..used].iter().position(|queue| queue.id.get() == id) {
            return Some(place);
        }
        let queue = self.queues.get(used)?;
        queue.id.set(id);
        unsafe { (*queue.points.get()).clear() };
        self.used.set(used + 1);
        Some(used)
    }

    pub fn set(&self, id: ParamID, at: int32, value: ParamValue) {
        if let Some(place) = self.place(id) {
            self.queues[place].add(at, value);
        }
    }

    /// Where each parameter is at the end of the chunk.
    pub fn latest(&self) -> impl Iterator<Item = (ParamID, ParamValue)> {
        self.queues[..self.used.get()].iter().filter_map(|queue| Some((queue.id.get(), queue.points().last()?.1)))
    }
}

impl IParameterChangesTrait for Changes {
    unsafe fn getParameterCount(&self) -> int32 {
        self.used.get() as i32
    }

    unsafe fn getParameterData(&self, index: int32) -> *mut IParamValueQueue {
        let queue = self.queues[..self.used.get()].get(index as usize);
        queue.map_or(null_mut(), |queue| queue.as_com_ref().unwrap().as_ptr())
    }

    unsafe fn addParameterData(&self, id: *const ParamID, index: *mut int32) -> *mut IParamValueQueue {
        let Some(place) = self.place(unsafe { *id }) else { return null_mut() };
        if let Some(index) = unsafe { index.as_mut() } {
            *index = place as i32;
        }
        unsafe { self.getParameterData(place as i32) }
    }
}
