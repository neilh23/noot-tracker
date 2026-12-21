//! What LV2 and its extensions hand from one side to the other: the structs of its C headers.

use std::ffi::{c_char, c_int, c_void};

macro_rules! uris {
    ($($name:ident = $uri:literal;)*) => {
        $(pub const $name: &str = $uri;)*
    };
}

uris! {
    ATOM_CHUNK = "http://lv2plug.in/ns/ext/atom#Chunk";
    ATOM_EVENT_TRANSFER = "http://lv2plug.in/ns/ext/atom#eventTransfer";
    ATOM_FLOAT = "http://lv2plug.in/ns/ext/atom#Float";
    ATOM_INT = "http://lv2plug.in/ns/ext/atom#Int";
    ATOM_LONG = "http://lv2plug.in/ns/ext/atom#Long";
    ATOM_OBJECT = "http://lv2plug.in/ns/ext/atom#Object";
    ATOM_SEQUENCE = "http://lv2plug.in/ns/ext/atom#Sequence";
    BOUNDED = "http://lv2plug.in/ns/ext/buf-size#boundedBlockLength";
    DATA_ACCESS = "http://lv2plug.in/ns/ext/data-access";
    IDLE = "http://lv2plug.in/ns/extensions/ui#idleInterface";
    INSTANCE_ACCESS = "http://lv2plug.in/ns/ext/instance-access";
    LONGEST = "http://lv2plug.in/ns/ext/buf-size#maxBlockLength";
    MAP = "http://lv2plug.in/ns/ext/urid#map";
    MIDI_EVENT = "http://lv2plug.in/ns/ext/midi#MidiEvent";
    OPTIONS = "http://lv2plug.in/ns/ext/options#options";
    PARENT = "http://lv2plug.in/ns/extensions/ui#parent";
    PORT_MAP = "http://lv2plug.in/ns/extensions/ui#portMap";
    RESIZE = "http://lv2plug.in/ns/extensions/ui#resize";
    SAMPLE_RATE = "http://lv2plug.in/ns/ext/parameters#sampleRate";
    SCHEDULE = "http://lv2plug.in/ns/ext/worker#schedule";
    SEQUENCE_SIZE = "http://lv2plug.in/ns/ext/buf-size#sequenceSize";
    SHORTEST = "http://lv2plug.in/ns/ext/buf-size#minBlockLength";
    SHOW = "http://lv2plug.in/ns/extensions/ui#showInterface";
    STATE = "http://lv2plug.in/ns/ext/state#interface";
    STATE_CHANGED = "http://lv2plug.in/ns/ext/state#StateChanged";
    TIME_BAR = "http://lv2plug.in/ns/ext/time#bar";
    TIME_BAR_BEAT = "http://lv2plug.in/ns/ext/time#barBeat";
    TIME_BEATS_PER_BAR = "http://lv2plug.in/ns/ext/time#beatsPerBar";
    TIME_BEAT_UNIT = "http://lv2plug.in/ns/ext/time#beatUnit";
    TIME_FRAME = "http://lv2plug.in/ns/ext/time#frame";
    TIME_POSITION = "http://lv2plug.in/ns/ext/time#Position";
    TIME_SPEED = "http://lv2plug.in/ns/ext/time#speed";
    TIME_TEMPO = "http://lv2plug.in/ns/ext/time#beatsPerMinute";
    UNMAP = "http://lv2plug.in/ns/ext/urid#unmap";
    WORKER = "http://lv2plug.in/ns/ext/worker#interface";
}

#[repr(C)]
pub struct Feature {
    pub uri: *const c_char,
    pub data: *mut c_void,
}

#[repr(C)]
pub struct Descriptor {
    pub uri: *const c_char,
    pub instantiate:
        Option<unsafe extern "C" fn(*const Descriptor, f64, *const c_char, *const *const Feature) -> *mut c_void>,
    pub connect_port: Option<unsafe extern "C" fn(*mut c_void, u32, *mut c_void)>,
    pub activate: Option<unsafe extern "C" fn(*mut c_void)>,
    pub run: Option<unsafe extern "C" fn(*mut c_void, u32)>,
    pub deactivate: Option<unsafe extern "C" fn(*mut c_void)>,
    pub cleanup: Option<unsafe extern "C" fn(*mut c_void)>,
    pub extension_data: Option<unsafe extern "C" fn(*const c_char) -> *const c_void>,
}

#[repr(C)]
pub struct Map {
    pub handle: *mut c_void,
    pub map: unsafe extern "C" fn(*mut c_void, *const c_char) -> u32,
}

#[repr(C)]
pub struct Unmap {
    pub handle: *mut c_void,
    pub unmap: unsafe extern "C" fn(*mut c_void, u32) -> *const c_char,
}

#[repr(C)]
pub struct Choice {
    pub context: u32,
    pub subject: u32,
    pub key: u32,
    pub size: u32,
    pub kind: u32,
    pub value: *const c_void,
}

#[repr(C)]
pub struct Schedule {
    pub handle: *mut c_void,
    pub schedule_work: unsafe extern "C" fn(*mut c_void, u32, *const c_void) -> c_int,
}

pub type Respond = unsafe extern "C" fn(*mut c_void, u32, *const c_void) -> c_int;

#[repr(C)]
pub struct WorkerInterface {
    pub work: Option<unsafe extern "C" fn(*mut c_void, Respond, *mut c_void, u32, *const c_void) -> c_int>,
    pub work_response: Option<unsafe extern "C" fn(*mut c_void, u32, *const c_void) -> c_int>,
    pub end_run: Option<unsafe extern "C" fn(*mut c_void) -> c_int>,
}

pub type Store = unsafe extern "C" fn(*mut c_void, u32, *const c_void, usize, u32, u32) -> c_int;
pub type Retrieve = unsafe extern "C" fn(*mut c_void, u32, *mut usize, *mut u32, *mut u32) -> *const c_void;

#[repr(C)]
pub struct StateInterface {
    pub save: Option<unsafe extern "C" fn(*mut c_void, Store, *mut c_void, u32, *const *const Feature) -> c_int>,
    pub restore: Option<unsafe extern "C" fn(*mut c_void, Retrieve, *mut c_void, u32, *const *const Feature) -> c_int>,
}

pub type Write = unsafe extern "C" fn(*mut c_void, u32, u32, u32, *const c_void);

#[repr(C)]
pub struct UiDescriptor {
    pub uri: *const c_char,
    pub instantiate: Option<
        unsafe extern "C" fn(
            *const UiDescriptor,
            *const c_char,
            *const c_char,
            Write,
            *mut c_void,
            *mut *mut c_void,
            *const *const Feature,
        ) -> *mut c_void,
    >,
    pub cleanup: Option<unsafe extern "C" fn(*mut c_void)>,
    pub port_event: Option<unsafe extern "C" fn(*mut c_void, u32, u32, u32, *const c_void)>,
    pub extension_data: Option<unsafe extern "C" fn(*const c_char) -> *const c_void>,
}

#[repr(C)]
pub struct Idle {
    pub idle: Option<unsafe extern "C" fn(*mut c_void) -> c_int>,
}

#[repr(C)]
pub struct Show {
    pub show: Option<unsafe extern "C" fn(*mut c_void) -> c_int>,
    pub hide: Option<unsafe extern "C" fn(*mut c_void) -> c_int>,
}

#[repr(C)]
pub struct Resize {
    pub handle: *mut c_void,
    pub resize: Option<unsafe extern "C" fn(*mut c_void, c_int, c_int) -> c_int>,
}

#[repr(C)]
pub struct PortMap {
    pub handle: *mut c_void,
    pub port_index: unsafe extern "C" fn(*mut c_void, *const c_char) -> u32,
}

#[repr(C)]
pub struct DataAccess {
    pub data_access: Option<unsafe extern "C" fn(*const c_char) -> *const c_void>,
}
