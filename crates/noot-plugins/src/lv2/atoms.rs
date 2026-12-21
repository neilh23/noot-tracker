//! The messages of LV2. A URI has a number for as long as the program runs, and a message (an
//! atom) is its size, the number of its kind, and its bytes. Each starts at a multiple of 8.

use super::raw::*;
use noot_module_api::Song;
use std::collections::HashMap;
use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::sync::{Mutex, OnceLock};

#[derive(Default)]
struct Uris {
    numbers: HashMap<&'static CStr, u32>,
    names: Vec<&'static CStr>,
}

static URIS: Mutex<Option<Uris>> = Mutex::new(None);

fn number_of(name: &CStr) -> u32 {
    let mut uris = URIS.lock().unwrap();
    let uris = uris.get_or_insert_default();
    if let Some(number) = uris.numbers.get(name) {
        return *number;
    }
    let name: &'static CStr = Box::leak(name.into());
    uris.names.push(name);
    let number = uris.names.len() as u32;
    uris.numbers.insert(name, number);
    number
}

/// The number of a URI.
pub fn uri(name: &str) -> u32 {
    number_of(&CString::new(name).unwrap())
}

fn name_of(number: u32) -> Option<&'static CStr> {
    let uris = URIS.lock().unwrap();
    uris.as_ref()?.names.get((number as usize).checked_sub(1)?).copied()
}

pub unsafe extern "C" fn map(_: *mut c_void, name: *const c_char) -> u32 {
    number_of(unsafe { CStr::from_ptr(name) })
}

pub unsafe extern "C" fn unmap(_: *mut c_void, number: u32) -> *const c_char {
    name_of(number).map_or(std::ptr::null(), CStr::as_ptr)
}

/// The numbers that the audio thread needs.
pub struct Ids {
    chunk: u32,
    sequence: u32,
    pub object: u32,
    pub float: u32,
    pub int: u32,
    long: u32,
    pub midi: u32,
    pub event_transfer: u32,
    pub state_changed: u32,
    position: u32,
    frame: u32,
    speed: u32,
    bar: u32,
    bar_beat: u32,
    beat_unit: u32,
    beats_per_bar: u32,
    tempo: u32,
}

pub fn ids() -> &'static Ids {
    static IDS: OnceLock<Ids> = OnceLock::new();
    IDS.get_or_init(|| Ids {
        chunk: uri(ATOM_CHUNK),
        sequence: uri(ATOM_SEQUENCE),
        object: uri(ATOM_OBJECT),
        float: uri(ATOM_FLOAT),
        int: uri(ATOM_INT),
        long: uri(ATOM_LONG),
        midi: uri(MIDI_EVENT),
        event_transfer: uri(ATOM_EVENT_TRANSFER),
        state_changed: uri(STATE_CHANGED),
        position: uri(TIME_POSITION),
        frame: uri(TIME_FRAME),
        speed: uri(TIME_SPEED),
        bar: uri(TIME_BAR),
        bar_beat: uri(TIME_BAR_BEAT),
        beat_unit: uri(TIME_BEAT_UNIT),
        beats_per_bar: uri(TIME_BEATS_PER_BAR),
        tempo: uri(TIME_TEMPO),
    })
}

/// Puts a message in a queue between two threads, if there is room for all of it.
pub fn post(queue: &mut rtrb::Producer<u8>, head: u32, body: &[u8]) -> bool {
    let Ok(chunk) = queue.write_chunk_uninit(8 + body.len()) else { return false };
    let size = (body.len() as u32).to_ne_bytes();
    chunk.fill_from_iter(head.to_ne_bytes().into_iter().chain(size).chain(body.iter().copied()));
    true
}

/// Takes the next message out of a queue: what it was headed, and its size. `room` takes as much
/// as the queue can hold.
pub fn take(queue: &mut rtrb::Consumer<u8>, room: &mut [u64]) -> Option<(u32, usize)> {
    let mut start = [0; 8];
    copy_out(queue, &mut start)?;
    let [head, size] = [&start[..4], &start[4..]].map(|four| u32::from_ne_bytes(four.try_into().unwrap()));
    copy_out(queue, &mut bytes_mut(room)[..size as usize])?;
    Some((head, size as usize))
}

fn copy_out(queue: &mut rtrb::Consumer<u8>, to: &mut [u8]) -> Option<()> {
    let chunk = queue.read_chunk(to.len()).ok()?;
    let (first, second) = chunk.as_slices();
    to[..first.len()].copy_from_slice(first);
    to[first.len()..].copy_from_slice(second);
    chunk.commit_all();
    Some(())
}

fn bytes_mut(room: &mut [u64]) -> &mut [u8] {
    unsafe { std::slice::from_raw_parts_mut(room.as_mut_ptr().cast(), room.len() * 8) }
}

pub fn bytes(room: &[u64], size: usize) -> &[u8] {
    let all = unsafe { std::slice::from_raw_parts(room.as_ptr().cast::<u8>(), room.len() * 8) };
    &all[..size]
}

fn word(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_ne_bytes(bytes.get(at..at + 4)?.try_into().unwrap()))
}

/// The kind of an atom and its body.
pub fn open(atom: &[u8]) -> Option<(u32, &[u8])> {
    let (size, kind) = (word(atom, 0)?, word(atom, 4)?);
    Some((kind, atom.get(8..8 + size as usize)?))
}

/// The room of an event port: a list of atoms, each with the frame that it is for.
pub struct Sequence {
    room: Box<[u64]>,
}

/// The size and kind of the list, and then the unit of its times.
const HEAD: usize = 16;

impl Sequence {
    pub fn new(size: usize) -> Self {
        Self { room: vec![0; size.div_ceil(8) + 2].into() }
    }

    pub fn start(&mut self) -> *mut u64 {
        self.room.as_mut_ptr()
    }

    fn put(&mut self, at: usize, words: &[u32]) {
        for (n, word) in words.iter().enumerate() {
            bytes_mut(&mut self.room)[at + n * 4..][..4].copy_from_slice(&word.to_ne_bytes());
        }
    }

    /// Empties it: for an input it is a list with nothing in it, and for an output it is room.
    pub fn clear(&mut self, ids: &Ids, input: bool) {
        let room = (self.room.len() * 8 - 8) as u32;
        let (size, kind) = if input { (8, ids.sequence) } else { (room, ids.chunk) };
        self.put(0, &[size, kind, 0, 0]);
    }

    /// Adds an atom, if there is room for it.
    pub fn push(&mut self, frame: i64, kind: u32, body: &[u8]) -> bool {
        let all = bytes(&self.room, self.room.len() * 8);
        let used = word(all, 0).unwrap() as usize + 8;
        let next = used + 16 + body.len().next_multiple_of(8);
        if next > all.len() {
            return false;
        }
        bytes_mut(&mut self.room)[used..used + 8].copy_from_slice(&frame.to_ne_bytes());
        self.put(used + 8, &[body.len() as u32, kind]);
        bytes_mut(&mut self.room)[used + 16..][..body.len()].copy_from_slice(body);
        self.put(0, &[(next - 8) as u32]);
        true
    }

    /// Hands over each atom that a plugin has written: its frame, its kind, its body, and all
    /// of it.
    pub fn each(&self, ids: &Ids, mut what: impl FnMut(i64, u32, &[u8], &[u8])) {
        let all = bytes(&self.room, self.room.len() * 8);
        if word(all, 4) != Some(ids.sequence) {
            return;
        }
        let end = (word(all, 0).unwrap() as usize + 8).min(all.len());
        let mut at = HEAD;
        while at + 16 <= end {
            let frame = i64::from_ne_bytes(all[at..at + 8].try_into().unwrap());
            let Some((kind, body)) = open(&all[at + 8..end]) else { return };
            what(frame, kind, body, &all[at + 8..at + 16 + body.len()]);
            at += 16 + body.len().next_multiple_of(8);
        }
    }
}

/// An object as it is put together, with room for the place in the song.
pub struct Object {
    bytes: [u8; 256],
    used: usize,
}

impl Object {
    fn new(kind: u32) -> Self {
        let mut object = Self { bytes: [0; 256], used: 0 };
        object.add(&0u32.to_ne_bytes());
        object.add(&kind.to_ne_bytes());
        object
    }

    fn add(&mut self, bytes: &[u8]) {
        self.bytes[self.used..][..bytes.len()].copy_from_slice(bytes);
        self.used += bytes.len();
    }

    fn set(&mut self, key: u32, kind: u32, value: &[u8]) {
        for word in [key, 0, value.len() as u32, kind] {
            self.add(&word.to_ne_bytes());
        }
        self.add(value);
        self.used = self.used.next_multiple_of(8);
    }

    pub fn bytes(&self) -> &[u8] {
        &self.bytes[..self.used]
    }
}

/// Where the song is, as plugins are told.
pub fn position(ids: &Ids, song: &Song, rate: f64) -> Object {
    let mut object = Object::new(ids.position);
    let per_bar = song.bar_length.max(1.0);
    let frame = song.beat * 60.0 / song.tempo.max(1.0) * rate;
    let speed = if song.playing != 0 { 1f32 } else { 0.0 };
    object.set(ids.frame, ids.long, &(frame.round() as i64).to_ne_bytes());
    object.set(ids.speed, ids.float, &speed.to_ne_bytes());
    object.set(ids.bar, ids.long, &((song.bar / per_bar).round() as i64).to_ne_bytes());
    object.set(ids.bar_beat, ids.float, &((song.beat - song.bar) as f32).to_ne_bytes());
    object.set(ids.beat_unit, ids.int, &4i32.to_ne_bytes());
    object.set(ids.beats_per_bar, ids.float, &(per_bar as f32).to_ne_bytes());
    object.set(ids.tempo, ids.float, &(song.tempo as f32).to_ne_bytes());
    object
}

/// One thing that a plugin keeps. Numbers of URIs are for this run of the program, so the URIs
/// themselves are kept.
#[derive(Clone, Debug, PartialEq)]
pub struct Kept {
    key: CString,
    kind: CString,
    flags: u32,
    bytes: Vec<u64>,
    size: usize,
}

pub unsafe extern "C" fn store(
    kept: *mut c_void,
    key: u32,
    value: *const c_void,
    size: usize,
    kind: u32,
    flags: u32,
) -> c_int {
    let (Some(key), Some(kind)) = (name_of(key), name_of(kind)) else { return 1 };
    let mut bytes = vec![0; size.div_ceil(8)];
    if size > 0 {
        bytes_mut(&mut bytes)[..size].copy_from_slice(unsafe { std::slice::from_raw_parts(value.cast(), size) });
    }
    let one = Kept { key: key.into(), kind: kind.into(), flags, bytes, size };
    unsafe { &mut *kept.cast::<Vec<Kept>>() }.push(one);
    0
}

pub unsafe extern "C" fn retrieve(
    kept: *mut c_void,
    key: u32,
    size: *mut usize,
    kind: *mut u32,
    flags: *mut u32,
) -> *const c_void {
    let kept = unsafe { &*kept.cast::<Vec<Kept>>() };
    let name = name_of(key);
    let Some(one) = kept.iter().find(|one| Some(one.key.as_c_str()) == name) else { return std::ptr::null() };
    unsafe {
        if !size.is_null() {
            *size = one.size;
        }
        if !kind.is_null() {
            *kind = number_of(&one.kind);
        }
        if !flags.is_null() {
            *flags = one.flags;
        }
    }
    one.bytes.as_ptr().cast()
}

/// All that a plugin keeps as bytes, in the order of the names: the same things give the same
/// bytes.
pub fn pack(mut kept: Vec<Kept>) -> Vec<u8> {
    kept.sort_by(|a, b| a.key.cmp(&b.key));
    let mut packed = Vec::new();
    let mut add = |bytes: &[u8]| {
        packed.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
        packed.extend_from_slice(bytes);
    };
    for one in &kept {
        add(one.key.to_bytes());
        add(one.kind.to_bytes());
        add(&one.flags.to_le_bytes());
        add(bytes(&one.bytes, one.size));
    }
    packed
}

pub fn unpack(mut packed: &[u8]) -> Option<Vec<Kept>> {
    fn next<'a>(packed: &mut &'a [u8]) -> Option<&'a [u8]> {
        let (size, rest) = packed.split_at_checked(4)?;
        let (bytes, rest) = rest.split_at_checked(u32::from_le_bytes(size.try_into().unwrap()) as usize)?;
        *packed = rest;
        Some(bytes)
    }
    let mut kept = Vec::new();
    while !packed.is_empty() {
        let (key, kind) = (CString::new(next(&mut packed)?).ok()?, CString::new(next(&mut packed)?).ok()?);
        let flags = u32::from_le_bytes(next(&mut packed)?.try_into().ok()?);
        let body = next(&mut packed)?;
        let mut bytes = vec![0; body.len().div_ceil(8)];
        bytes_mut(&mut bytes)[..body.len()].copy_from_slice(body);
        kept.push(Kept { key, kind, flags, bytes, size: body.len() });
    }
    Some(kept)
}

pub const MAP_PATH: &str = "http://lv2plug.in/ns/ext/state#mapPath";
pub const FREE_PATH: &str = "http://lv2plug.in/ns/ext/state#freePath";

/// The path of a file is kept as it is.
#[repr(C)]
pub struct MapPath {
    handle: *mut c_void,
    to_keep: unsafe extern "C" fn(*mut c_void, *const c_char) -> *mut c_char,
    to_use: unsafe extern "C" fn(*mut c_void, *const c_char) -> *mut c_char,
}

impl MapPath {
    pub fn new() -> Self {
        Self { handle: std::ptr::null_mut(), to_keep: same, to_use: same }
    }
}

#[repr(C)]
pub struct FreePath {
    handle: *mut c_void,
    free: unsafe extern "C" fn(*mut c_void, *mut c_char),
}

impl FreePath {
    pub fn new() -> Self {
        Self { handle: std::ptr::null_mut(), free }
    }
}

/// The plugin lets go of it with `free`, so it comes from `malloc`.
unsafe extern "C" fn same(_: *mut c_void, path: *const c_char) -> *mut c_char {
    unsafe { libc::strdup(path) }
}

unsafe extern "C" fn free(_: *mut c_void, path: *mut c_char) {
    unsafe { libc::free(path.cast()) };
}
