//! The LV2 plugins of the file. The structs are written out here once more, as the C headers
//! of LV2 have them, and not taken from the adapter that they are to try.
//!
//! - `urn:noot-test:sine` is an instrument. Its button puts it an octave up, which its worker
//!   thread works out, and which it keeps as its state.
//!   Its window is one that shows nothing. It turns the level down to a quarter and plays the E
//!   above middle C as soon as it opens, and it closes when the level is at 0.75.
//! - `urn:noot-test:gain` is an effect with one channel that is 32 frames late. Its gain can
//!   follow the tempo, which it is told in two ways.

use crate::LATE;
use std::ffi::{CStr, c_char, c_int, c_void};
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};

/// Writes a bundle with both plugins into a folder, for a test: `test.lv2`.
pub fn copy_to(folder: &Path) -> PathBuf {
    let bundle = folder.join("test.lv2");
    std::fs::create_dir_all(&bundle).unwrap();
    std::fs::copy(crate::built(), bundle.join("test.so")).unwrap();
    std::fs::write(bundle.join("manifest.ttl"), MANIFEST).unwrap();
    std::fs::write(bundle.join("test.ttl"), ABOUT).unwrap();
    std::fs::write(bundle.join("window.ttl"), WINDOW).unwrap();
    bundle
}

const MANIFEST: &str = r#"
@prefix lv2:  <http://lv2plug.in/ns/lv2core#> .
@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .

<urn:noot-test:sine> a lv2:Plugin ; lv2:binary <test.so> ; rdfs:seeAlso <test.ttl> .
<urn:noot-test:gain> a lv2:Plugin ; lv2:binary <test.so> ; rdfs:seeAlso <test.ttl> .
<urn:noot-test:window> a <http://lv2plug.in/ns/extensions/ui#UI> ;
    <http://lv2plug.in/ns/extensions/ui#binary> <test.so> ; rdfs:seeAlso <window.ttl> .
"#;

const WINDOW: &str = r#"
@prefix lv2: <http://lv2plug.in/ns/lv2core#> .
@prefix ui:  <http://lv2plug.in/ns/extensions/ui#> .

<urn:noot-test:window> lv2:extensionData ui:idleInterface , ui:showInterface ;
    lv2:requiredFeature ui:idleInterface , <http://lv2plug.in/ns/ext/urid#map> .
"#;

const ABOUT: &str = r#"
@prefix atom:  <http://lv2plug.in/ns/ext/atom#> .
@prefix doap:  <http://usefulinc.com/ns/doap#> .
@prefix foaf:  <http://xmlns.com/foaf/0.1/> .
@prefix lv2:   <http://lv2plug.in/ns/lv2core#> .
@prefix midi:  <http://lv2plug.in/ns/ext/midi#> .
@prefix props: <http://lv2plug.in/ns/ext/port-props#> .
@prefix rdf:   <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
@prefix rdfs:  <http://www.w3.org/2000/01/rdf-schema#> .
@prefix state: <http://lv2plug.in/ns/ext/state#> .
@prefix time:  <http://lv2plug.in/ns/ext/time#> .
@prefix units: <http://lv2plug.in/ns/extensions/units#> .
@prefix urid:  <http://lv2plug.in/ns/ext/urid#> .
@prefix work:  <http://lv2plug.in/ns/ext/worker#> .

<urn:noot-test:maker> foaf:name "Noot tests" .

<urn:noot-test:sine> a lv2:InstrumentPlugin , lv2:Plugin ;
    doap:name "Testsinus"@de , "Test sine" ;
    doap:maintainer <urn:noot-test:maker> ;
    lv2:requiredFeature urid:map , work:schedule ;
    lv2:extensionData state:interface , work:interface ;
    <http://lv2plug.in/ns/extensions/ui#ui> <urn:noot-test:window> ;
    lv2:port [
        a lv2:InputPort , atom:AtomPort ; lv2:index 0 ; lv2:symbol "notes" ; lv2:name "Notes" ;
        atom:bufferType atom:Sequence ; atom:supports midi:MidiEvent
    ] , [
        a lv2:OutputPort , atom:AtomPort ; lv2:index 1 ; lv2:symbol "news" ; lv2:name "News" ;
        atom:bufferType atom:Sequence
    ] , [
        a lv2:OutputPort , lv2:AudioPort ; lv2:index 2 ; lv2:symbol "left" ; lv2:name "Sound 1"
    ] , [
        a lv2:OutputPort , lv2:AudioPort ; lv2:index 3 ; lv2:symbol "right" ; lv2:name "Sound 2"
    ] , [
        a lv2:InputPort , lv2:ControlPort ; lv2:index 4 ; lv2:symbol "level" ; lv2:name "Level" ;
        lv2:minimum 0.0 ; lv2:maximum 1.0 ; lv2:default 0.5 ; units:unit units:pc
    ] , [
        a lv2:InputPort , lv2:ControlPort ; lv2:index 5 ; lv2:symbol "shape" ; lv2:name "Shape" ;
        lv2:minimum 1 ; lv2:maximum 2 ; lv2:default 1 ;
        lv2:portProperty lv2:integer , lv2:enumeration ;
        lv2:scalePoint [ rdfs:label "Square" ; rdf:value 2 ] , [ rdfs:label "Sine" ; rdf:value 1 ]
    ] , [
        a lv2:InputPort , lv2:ControlPort ; lv2:index 6 ; lv2:symbol "up" ; lv2:name "Octave up" ;
        lv2:minimum 0 ; lv2:maximum 1 ; lv2:default 0 ;
        lv2:portProperty lv2:toggled , props:trigger
    ] .

<urn:noot-test:gain> a lv2:DistortionPlugin , lv2:Plugin ;
    doap:name "Test gain" ;
    doap:maintainer <urn:noot-test:maker> ;
    lv2:requiredFeature urid:map ;
    lv2:port [
        a lv2:InputPort , lv2:AudioPort ; lv2:index 0 ; lv2:symbol "in" ; lv2:name "Sound in"
    ] , [
        a lv2:OutputPort , lv2:AudioPort ; lv2:index 1 ; lv2:symbol "out" ; lv2:name "Sound out"
    ] , [
        a lv2:InputPort , lv2:ControlPort ; lv2:index 2 ; lv2:symbol "gain" ; lv2:name "Gain" ;
        lv2:minimum 0.0 ; lv2:maximum 2.0 ; lv2:default 1.0
    ] , [
        a lv2:OutputPort , lv2:ControlPort ; lv2:index 3 ; lv2:symbol "late" ; lv2:name "Late" ;
        lv2:portProperty lv2:reportsLatency , lv2:integer
    ] , [
        a lv2:InputPort , lv2:ControlPort ; lv2:index 4 ; lv2:symbol "tempo" ; lv2:name "Tempo" ;
        lv2:minimum 1 ; lv2:maximum 999 ; lv2:default 120 ; lv2:designation time:beatsPerMinute
    ] , [
        a lv2:InputPort , atom:AtomPort ; lv2:index 5 ; lv2:symbol "song" ; lv2:name "Song" ;
        atom:bufferType atom:Sequence ; atom:supports time:Position
    ] , [
        a lv2:InputPort , lv2:ControlPort ; lv2:index 6 ; lv2:symbol "follows" ; lv2:name "Follows" ;
        lv2:minimum 0 ; lv2:maximum 2 ; lv2:default 0 ; lv2:portProperty lv2:integer ;
        lv2:scalePoint [ rdfs:label "Nothing" ; rdf:value 0 ] , [ rdfs:label "Tempo port" ; rdf:value 1 ] ,
                       [ rdfs:label "Song" ; rdf:value 2 ]
    ] , [
        a lv2:InputPort , lv2:ControlPort ; lv2:index 7 ; lv2:symbol "secret" ; lv2:name "Secret" ;
        lv2:minimum 0 ; lv2:maximum 1 ; lv2:default 0 ; lv2:portProperty props:notOnGUI
    ] .
"#;

#[repr(C)]
pub struct Feature {
    uri: *const c_char,
    data: *mut c_void,
}

#[repr(C)]
pub struct Descriptor {
    uri: *const c_char,
    instantiate: unsafe extern "C" fn(*const Descriptor, f64, *const c_char, *const *const Feature) -> *mut c_void,
    connect_port: unsafe extern "C" fn(*mut c_void, u32, *mut c_void),
    activate: Option<unsafe extern "C" fn(*mut c_void)>,
    run: unsafe extern "C" fn(*mut c_void, u32),
    deactivate: Option<unsafe extern "C" fn(*mut c_void)>,
    cleanup: unsafe extern "C" fn(*mut c_void),
    extension_data: unsafe extern "C" fn(*const c_char) -> *const c_void,
}

unsafe impl Sync for Descriptor {}

#[repr(C)]
struct Map {
    handle: *mut c_void,
    map: unsafe extern "C" fn(*mut c_void, *const c_char) -> u32,
}

#[repr(C)]
struct Schedule {
    handle: *mut c_void,
    schedule_work: unsafe extern "C" fn(*mut c_void, u32, *const c_void) -> c_int,
}

type Respond = unsafe extern "C" fn(*mut c_void, u32, *const c_void) -> c_int;

#[repr(C)]
struct Worker {
    work: unsafe extern "C" fn(*mut c_void, Respond, *mut c_void, u32, *const c_void) -> c_int,
    work_response: unsafe extern "C" fn(*mut c_void, u32, *const c_void) -> c_int,
    end_run: Option<unsafe extern "C" fn(*mut c_void) -> c_int>,
}

type Store = unsafe extern "C" fn(*mut c_void, u32, *const c_void, usize, u32, u32) -> c_int;
type Retrieve = unsafe extern "C" fn(*mut c_void, u32, *mut usize, *mut u32, *mut u32) -> *const c_void;

#[repr(C)]
struct State {
    save: unsafe extern "C" fn(*mut c_void, Store, *mut c_void, u32, *const *const Feature) -> c_int,
    restore: unsafe extern "C" fn(*mut c_void, Retrieve, *mut c_void, u32, *const *const Feature) -> c_int,
}

struct Plugin {
    ports: [*mut c_void; 8],
    map: *const Map,
    schedule: *const Schedule,
    rate: f64,
    /// The note that sounds, if one does, and how far its wave has got.
    key: Option<u8>,
    /// How far its channel is bent, in semitones.
    bent: f64,
    phase: f64,
    octaves: i32,
    /// The octave has changed, and nobody has been told.
    news: bool,
    tempo: f32,
    held: Vec<f32>,
}

/// The size of an atom, its kind, and then its body.
#[repr(C)]
struct Atom {
    size: u32,
    kind: u32,
}

impl Plugin {
    fn id(&self, name: &CStr) -> u32 {
        unsafe { ((*self.map).map)((*self.map).handle, name.as_ptr()) }
    }

    fn control(&self, port: usize) -> f32 {
        unsafe { *self.ports[port].cast::<f32>() }
    }

    /// The events at a port: the frame, the kind and the body of each.
    fn events(&self, port: usize) -> Vec<(i64, u32, Vec<u8>)> {
        let start = self.ports[port].cast::<u8>();
        let list = unsafe { &*start.cast::<Atom>() };
        assert_eq!(list.kind, self.id(c"http://lv2plug.in/ns/ext/atom#Sequence"));
        let (mut at, end) = (16, 8 + list.size as usize);
        let mut events = Vec::new();
        while at < end {
            unsafe {
                let frame = start.add(at).cast::<i64>().read();
                let atom = &*start.add(at + 8).cast::<Atom>();
                let body = std::slice::from_raw_parts(start.add(at + 16), atom.size as usize);
                events.push((frame, atom.kind, body.to_vec()));
                at += 16 + atom.size.next_multiple_of(8) as usize;
            }
        }
        events
    }

    /// Writes one object without a word in it: that the state has changed.
    fn tell(&mut self, port: usize) {
        let start = self.ports[port].cast::<u8>();
        let (sequence, object) =
            (self.id(c"http://lv2plug.in/ns/ext/atom#Sequence"), self.id(c"http://lv2plug.in/ns/ext/atom#Object"));
        let changed = self.id(c"http://lv2plug.in/ns/ext/state#StateChanged");
        unsafe {
            let room = (*start.cast::<Atom>()).size;
            assert!(room >= 1024, "an output has the room that there is in its size: {room}");
            let size = if std::mem::take(&mut self.news) { 8 + 24 } else { 8 };
            start.cast::<Atom>().write(Atom { size, kind: sequence });
            start.add(8).cast::<u64>().write(0);
            start.add(16).cast::<i64>().write(0);
            start.add(24).cast::<Atom>().write(Atom { size: 8, kind: object });
            start.add(32).cast::<[u32; 2]>().write([0, changed]);
        }
    }
}

unsafe fn of<'a>(plugin: *mut c_void) -> &'a mut Plugin {
    unsafe { &mut *plugin.cast::<Plugin>() }
}

/// What the program gives under a name, or null.
fn feature(features: *const *const Feature, name: &CStr) -> *mut c_void {
    let mut next = features;
    while let Some(feature) = unsafe { (*next).as_ref() } {
        if unsafe { CStr::from_ptr(feature.uri) } == name {
            return feature.data;
        }
        next = unsafe { next.add(1) };
    }
    null_mut()
}

unsafe extern "C" fn instantiate(
    _: *const Descriptor,
    rate: f64,
    bundle: *const c_char,
    features: *const *const Feature,
) -> *mut c_void {
    let bundle = unsafe { CStr::from_ptr(bundle) }.to_str().unwrap();
    assert!(bundle.ends_with('/') && Path::new(bundle).join("manifest.ttl").exists(), "{bundle}");
    let plugin = Plugin {
        ports: [null_mut(); 8],
        map: feature(features, c"http://lv2plug.in/ns/ext/urid#map").cast(),
        schedule: feature(features, c"http://lv2plug.in/ns/ext/worker#schedule").cast(),
        rate,
        key: None,
        bent: 0.0,
        phase: 0.0,
        octaves: 0,
        news: false,
        tempo: 0.0,
        held: vec![0.0; LATE],
    };
    Box::into_raw(Box::new(plugin)).cast()
}

unsafe extern "C" fn connect_port(plugin: *mut c_void, port: u32, to: *mut c_void) {
    unsafe { of(plugin) }.ports[port as usize] = to;
}

unsafe extern "C" fn cleanup(plugin: *mut c_void) {
    drop(unsafe { Box::from_raw(plugin.cast::<Plugin>()) });
}

unsafe extern "C" fn run_sine(plugin: *mut c_void, frames: u32) {
    let plugin = unsafe { of(plugin) };
    let midi = plugin.id(c"http://lv2plug.in/ns/ext/midi#MidiEvent");
    if plugin.control(6) > 0.5 {
        let octaves = plugin.octaves;
        let schedule = unsafe { &*plugin.schedule };
        unsafe { (schedule.schedule_work)(schedule.handle, 4, (&raw const octaves).cast()) };
    }
    let (level, square) = (plugin.control(4), plugin.control(5) > 1.5);
    let mut events = plugin.events(0).into_iter().filter(|(_, kind, _)| *kind == midi).peekable();
    for frame in 0..frames as usize {
        while let Some((_, _, data)) = events.next_if(|(at, ..)| *at <= frame as i64) {
            match data[0] & 0xf0 {
                0xe0 => plugin.bent = (data[1] as f64 + data[2] as f64 * 128.0 - 8192.0) / 4096.0,
                0x90 => (plugin.key, plugin.phase) = (Some(data[1]), 0.0),
                0x80 if plugin.key == Some(data[1]) => plugin.key = None,
                0xb0 if data[1] == 123 => plugin.key = None,
                _ => {}
            }
        }
        let mut sound = 0.0;
        if let Some(key) = plugin.key {
            let wave = (plugin.phase * std::f64::consts::TAU).sin();
            sound = if square { wave.signum() } else { wave } as f32 * level;
            let step = key as f64 + plugin.bent - 69.0;
            plugin.phase += 440.0 * 2f64.powf(step / 12.0 + plugin.octaves as f64) / plugin.rate;
        }
        for side in [2, 3] {
            unsafe { *plugin.ports[side].cast::<f32>().add(frame) = sound };
        }
    }
    plugin.tell(1);
}

/// Works out the octave above, on the thread for that.
unsafe extern "C" fn work(_: *mut c_void, respond: Respond, to: *mut c_void, size: u32, data: *const c_void) -> c_int {
    assert_eq!(size, 4);
    let above = unsafe { *data.cast::<i32>() } + 1;
    unsafe { respond(to, 4, (&raw const above).cast()) }
}

unsafe extern "C" fn work_response(plugin: *mut c_void, size: u32, data: *const c_void) -> c_int {
    assert_eq!(size, 4);
    let plugin = unsafe { of(plugin) };
    (plugin.octaves, plugin.news) = (unsafe { *data.cast::<i32>() }, true);
    0
}

unsafe extern "C" fn save(
    plugin: *mut c_void,
    store: Store,
    to: *mut c_void,
    _: u32,
    _: *const *const Feature,
) -> c_int {
    let plugin = unsafe { of(plugin) };
    let (key, kind) = (plugin.id(c"urn:noot-test:octaves"), plugin.id(c"http://lv2plug.in/ns/ext/atom#Int"));
    unsafe { store(to, key, (&raw const plugin.octaves).cast(), 4, kind, 3) }
}

unsafe extern "C" fn restore(
    plugin: *mut c_void,
    retrieve: Retrieve,
    from: *mut c_void,
    _: u32,
    _: *const *const Feature,
) -> c_int {
    let plugin = unsafe { of(plugin) };
    let (mut size, mut kind, mut flags) = (0, 0, 0);
    let kept = unsafe { retrieve(from, plugin.id(c"urn:noot-test:octaves"), &mut size, &mut kind, &mut flags) };
    let int = plugin.id(c"http://lv2plug.in/ns/ext/atom#Int");
    if kept.is_null() || (size, kind, flags) != (4, int, 3) {
        return 5;
    }
    plugin.octaves = unsafe { *kept.cast::<i32>() };
    0
}

unsafe extern "C" fn run_gain(plugin: *mut c_void, frames: u32) {
    let plugin = unsafe { of(plugin) };
    let (object, tempo) = (
        plugin.id(c"http://lv2plug.in/ns/ext/atom#Object"),
        plugin.id(c"http://lv2plug.in/ns/ext/time#beatsPerMinute"),
    );
    for (_, _, body) in plugin.events(5).into_iter().filter(|(_, kind, _)| *kind == object) {
        // After the id and the kind of the object come its properties: each a key, a context,
        // the size and kind of the value, and the value.
        let word = |at: usize| u32::from_ne_bytes(body[at..at + 4].try_into().unwrap());
        assert_eq!(word(4), plugin.id(c"http://lv2plug.in/ns/ext/time#Position"));
        let mut at = 8;
        while at < body.len() {
            if word(at) == tempo {
                plugin.tempo = f32::from_bits(word(at + 16));
            }
            at += 16 + word(at + 8).next_multiple_of(8) as usize;
        }
    }
    let follows = match plugin.control(6) as i32 {
        1 => plugin.control(4) / 120.0,
        2 => plugin.tempo / 120.0,
        _ => 1.0,
    };
    let gain = plugin.control(2) * follows;
    for frame in 0..frames as usize {
        unsafe {
            plugin.held.push(*plugin.ports[0].cast::<f32>().add(frame));
            *plugin.ports[1].cast::<f32>().add(frame) = plugin.held.remove(0) * gain;
        }
    }
    unsafe { *plugin.ports[3].cast::<f32>() = LATE as f32 };
}

unsafe extern "C" fn extension_of_sine(uri: *const c_char) -> *const c_void {
    static WORKER: Worker = Worker { work, work_response, end_run: None };
    static STATE: State = State { save, restore };
    match unsafe { CStr::from_ptr(uri) }.to_bytes() {
        b"http://lv2plug.in/ns/ext/worker#interface" => (&raw const WORKER).cast(),
        b"http://lv2plug.in/ns/ext/state#interface" => (&raw const STATE).cast(),
        _ => null(),
    }
}

unsafe extern "C" fn no_extension(_: *const c_char) -> *const c_void {
    null()
}

static SINE: Descriptor = Descriptor {
    uri: c"urn:noot-test:sine".as_ptr(),
    instantiate,
    connect_port,
    activate: None,
    run: run_sine,
    deactivate: None,
    cleanup,
    extension_data: extension_of_sine,
};
static GAIN: Descriptor =
    Descriptor { uri: c"urn:noot-test:gain".as_ptr(), run: run_gain, extension_data: no_extension, ..SINE };

#[unsafe(no_mangle)]
pub extern "C" fn lv2_descriptor(index: u32) -> *const Descriptor {
    match index {
        0 => &SINE,
        1 => &GAIN,
        _ => null(),
    }
}

#[repr(C)]
struct PortMap {
    handle: *mut c_void,
    port_index: unsafe extern "C" fn(*mut c_void, *const c_char) -> u32,
}

type Write = unsafe extern "C" fn(*mut c_void, u32, u32, u32, *const c_void);

#[repr(C)]
pub struct WindowDescriptor {
    uri: *const c_char,
    instantiate: unsafe extern "C" fn(
        *const WindowDescriptor,
        *const c_char,
        *const c_char,
        Write,
        *mut c_void,
        *mut *mut c_void,
        *const *const Feature,
    ) -> *mut c_void,
    cleanup: unsafe extern "C" fn(*mut c_void),
    port_event: unsafe extern "C" fn(*mut c_void, u32, u32, u32, *const c_void),
    extension_data: unsafe extern "C" fn(*const c_char) -> *const c_void,
}

unsafe impl Sync for WindowDescriptor {}

struct Window {
    write: Write,
    to: *mut c_void,
    midi: u32,
    transfer: u32,
    level: f32,
    shown: bool,
    /// Kept as it was given, and looked at again later, as many windows do.
    port_map: *const PortMap,
}

unsafe extern "C" fn open(
    _: *const WindowDescriptor,
    _: *const c_char,
    _: *const c_char,
    write: Write,
    to: *mut c_void,
    _: *mut *mut c_void,
    features: *const *const Feature,
) -> *mut c_void {
    let map = unsafe { &*feature(features, c"http://lv2plug.in/ns/ext/urid#map").cast::<Map>() };
    let id = |name: &CStr| unsafe { (map.map)(map.handle, name.as_ptr()) };
    let window = Window {
        write,
        to,
        midi: id(c"http://lv2plug.in/ns/ext/midi#MidiEvent"),
        transfer: id(c"http://lv2plug.in/ns/ext/atom#eventTransfer"),
        level: f32::NAN,
        shown: false,
        port_map: feature(features, c"http://lv2plug.in/ns/extensions/ui#portMap").cast(),
    };
    Box::into_raw(Box::new(window)).cast()
}

unsafe extern "C" fn shut(window: *mut c_void) {
    let window = unsafe { Box::from_raw(window.cast::<Window>()) };
    assert!(!window.shown, "it is hidden before it goes");
}

unsafe extern "C" fn port_event(window: *mut c_void, port: u32, size: u32, protocol: u32, value: *const c_void) {
    if (port, size, protocol) == (4, 4, 0) {
        unsafe { (*window.cast::<Window>()).level = *value.cast::<f32>() };
    }
}

unsafe extern "C" fn show(window: *mut c_void) -> c_int {
    let window = unsafe { &mut *window.cast::<Window>() };
    window.shown = true;
    let level = 0.25f32;
    unsafe { (window.write)(window.to, 4, 4, 0, (&raw const level).cast()) };
    let note = [3, window.midi, u32::from_ne_bytes([0x90, 64, 100, 0])];
    unsafe { (window.write)(window.to, 0, 11, window.transfer, note.as_ptr().cast()) };
    0
}

unsafe extern "C" fn hide(window: *mut c_void) -> c_int {
    unsafe { (*window.cast::<Window>()).shown = false };
    0
}

unsafe extern "C" fn idle(window: *mut c_void) -> c_int {
    let window = unsafe { &*window.cast::<Window>() };
    let level = unsafe { ((*window.port_map).port_index)((*window.port_map).handle, c"level".as_ptr()) };
    assert_eq!(level, 4);
    (window.level == 0.75) as c_int
}

unsafe extern "C" fn extension_of_window(uri: *const c_char) -> *const c_void {
    type Call = unsafe extern "C" fn(*mut c_void) -> c_int;
    static IDLE: [Call; 1] = [idle];
    static SHOW: [Call; 2] = [show, hide];
    match unsafe { CStr::from_ptr(uri) }.to_bytes() {
        b"http://lv2plug.in/ns/extensions/ui#idleInterface" => (&raw const IDLE).cast(),
        b"http://lv2plug.in/ns/extensions/ui#showInterface" => (&raw const SHOW).cast(),
        _ => null(),
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn lv2ui_descriptor(index: u32) -> *const WindowDescriptor {
    static WINDOW: WindowDescriptor = WindowDescriptor {
        uri: c"urn:noot-test:window".as_ptr(),
        instantiate: open,
        cleanup: shut,
        port_event,
        extension_data: extension_of_window,
    };
    if index == 0 { &WINDOW } else { null() }
}
