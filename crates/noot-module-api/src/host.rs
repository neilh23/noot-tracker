//! The program's side of the interface: making instances, and loading module files.

use crate::{
    ABI_MAJOR, ABI_MINOR, Descriptor, Effect, Entry, Event, Help, Listing, ModuleTable, Part, Preset, RawProcess,
    RawSample, Slice,
};
use std::collections::BTreeMap;
use std::ffi::c_void;
use std::fmt;
use std::ptr::NonNull;
use std::sync::Mutex;

pub struct Instance {
    table: &'static ModuleTable,
    ptr: NonNull<c_void>,
}

unsafe impl Send for Instance {}

impl Instance {
    /// None if the module failed while being made or activated.
    pub fn new(table: &'static ModuleTable, sample_rate: f64, max_frames: usize) -> Option<Self> {
        Self::with(table, sample_rate, max_frames, None)
    }

    /// As `new`, for a plugin that kept something the last time: it is handed that before it
    /// is started, because how late it is, and more, can depend on it.
    pub fn with(table: &'static ModuleTable, sample_rate: f64, max_frames: usize, kept: Option<&[u8]>) -> Option<Self> {
        let made = match table.hosted {
            Some(hosted) => unsafe { (hosted.create)(table) },
            None => unsafe { (table.create)() },
        };
        let instance = Self { table, ptr: NonNull::new(made)? };
        if let Some(kept) = kept {
            unsafe { instance.handle().load(kept) };
        }
        let status = unsafe { (table.activate)(instance.ptr.as_ptr(), sample_rate, max_frames as u32) };
        (status == 0).then_some(instance)
    }

    pub fn descriptor(&self) -> &'static Descriptor {
        self.table.descriptor
    }

    /// What stands for the instance on the main thread while another thread runs it.
    pub fn handle(&self) -> Handle {
        Handle { table: self.table, ptr: self.ptr }
    }

    /// How many frames late the output is.
    pub fn latency(&self) -> usize {
        unsafe { (self.table.latency)(self.ptr.as_ptr()) as usize }
    }

    /// False if the module failed. It must not be called again.
    pub fn process(&mut self, raw: &RawProcess) -> bool {
        unsafe { (self.table.process)(self.ptr.as_ptr(), raw) == 0 }
    }
}

impl Drop for Instance {
    fn drop(&mut self) {
        unsafe { (self.table.destroy)(self.ptr.as_ptr()) }
    }
}

/// Plays a module by itself, as a test does. The module has its settings at `params`, is sent
/// each event at its frame, and is given `input` at both sides of its first input. The events
/// are in the order of their frames. The rest is as for a module with nothing linked to it in a
/// song that is stopped: its other inputs are silent and its sample slots are empty. This gives
/// the left and the right side of its first output over `frames`, made in chunks of 64. A first
/// output with one channel is the left side.
pub fn play(
    table: &'static ModuleTable,
    sample_rate: f64,
    params: &[f32],
    events: &[(usize, Event)],
    input: &[f32],
    frames: usize,
) -> (Vec<f32>, Vec<f32>) {
    const CHUNK: usize = 64;
    assert_eq!(params.len(), table.descriptor.params.as_slice().len(), "a value for each setting");
    let mut module = Instance::new(table, sample_rate, CHUNK).expect("the module starts");
    let samples = vec![RawSample::EMPTY; table.descriptor.sample_slots as usize];
    let mut meters = vec![0.0; table.parts.as_slice().iter().map(Part::readings).sum::<usize>().max(1)];
    let (mut left, mut right) = (Vec::new(), Vec::new());
    for start in (0..frames).step_by(CHUNK) {
        let n = CHUNK.min(frames - start);
        let in_this_chunk = events.iter().filter(|(frame, _)| (start..start + n).contains(frame));
        let events: Vec<Event> =
            in_this_chunk.map(|(frame, event)| Event { offset: (frame - start) as u32, ..*event }).collect();
        let (mut sound, silence) = (vec![0.0; 2 * n], vec![0.0; 2 * n]);
        for (i, x) in input.iter().skip(start).take(n).enumerate() {
            (sound[i], sound[n + i]) = (*x, *x);
        }
        let mut inputs = vec![silence.as_ptr(); table.descriptor.inputs.as_slice().len()];
        inputs.iter_mut().take(1).for_each(|first| *first = sound.as_ptr());
        // What leaves every other output is not kept.
        let (mut output, mut unheard) = (vec![0.0; 2 * n], vec![0.0; 2 * n]);
        let mut outputs = vec![unheard.as_mut_ptr(); table.descriptor.outputs.as_slice().len()];
        outputs.iter_mut().take(1).for_each(|first| *first = output.as_mut_ptr());
        let chunk = RawProcess {
            frames: n as u32,
            n_events: events.len() as u32,
            inputs: inputs.as_ptr(),
            outputs: outputs.as_ptr(),
            events: events.as_ptr(),
            params: params.as_ptr(),
            samples: samples.as_ptr(),
            loops: std::ptr::null(),
            slices: std::ptr::null(),
            meters: meters.as_mut_ptr(),
            zones: std::ptr::null(),
            sent: std::ptr::null_mut(),
            text: std::ptr::null(),
            sound_in: std::ptr::null(),
            late: 0,
            asked: std::ptr::null_mut(),
            song: std::ptr::null(),
            voice: std::ptr::null(),
            scale: std::ptr::null(),
            pieces: std::ptr::null(),
            behind: 0,
            linked: 0,
        };
        assert!(module.process(&chunk), "the module failed");
        left.extend_from_slice(&output[..n]);
        right.extend_from_slice(&output[n..]);
    }
    (left, right)
}

/// An instance as the main thread sees it: see `Hosted`. It is no good once the instance is
/// dropped.
#[derive(Clone, Copy)]
pub struct Handle {
    pub table: &'static ModuleTable,
    pub ptr: NonNull<c_void>,
}

impl Handle {
    /// What the module has to keep beside the values of its parameters.
    ///
    /// # Safety
    /// The instance is still there, and this is the main thread.
    pub unsafe fn save(self) -> Option<Vec<u8>> {
        unsafe extern "C" fn take(to: *mut c_void, bytes: *const u8, len: usize) {
            unsafe { (*(to as *mut Vec<u8>)).extend_from_slice(std::slice::from_raw_parts(bytes, len)) }
        }
        let mut kept = Vec::new();
        let status = unsafe { (self.table.hosted?.save)(self.ptr.as_ptr(), (&raw mut kept).cast(), take) };
        (status == 0).then_some(kept)
    }

    /// False if the module could not take it up.
    ///
    /// # Safety
    /// As for `save`.
    pub unsafe fn load(self, kept: &[u8]) -> bool {
        let Some(hosted) = self.table.hosted else { return false };
        unsafe { (hosted.load)(self.ptr.as_ptr(), kept.as_ptr(), kept.len()) == 0 }
    }
}

#[derive(Debug)]
pub enum LoadError {
    Open(String),
    Version {
        major: u32,
        minor: u32,
    },
    /// A module lists effects that do not fit the ones that are written down once.
    Effects(String),
    /// A module says of a setting what cannot be worked with.
    Settings(String),
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Open(e) => write!(f, "not a module file: {e}"),
            Self::Version { major, minor } => {
                write!(f, "made for module interface {major}.{minor}, and this program has {ABI_MAJOR}.{ABI_MINOR}")
            }
            Self::Effects(why) | Self::Settings(why) => write!(f, "{why}"),
        }
    }
}

pub fn check(entry: &Entry) -> Result<&'static [&'static ModuleTable], LoadError> {
    settings_fit(tables(entry)?)
}

/// The tables, if the program can work with what each module says of its settings. It keeps
/// a value between the least and the greatest of its setting, and it takes the logarithm of
/// the least value of an exponential one.
fn settings_fit(tables: &'static [&'static ModuleTable]) -> Result<&'static [&'static ModuleTable], LoadError> {
    for table in tables {
        for param in table.descriptor.params.as_slice() {
            let (min, max) = (param.min, param.max);
            let in_order = min.is_finite() && max.is_finite() && min <= max;
            let wrong = match in_order {
                false => format!("goes from {min} to {max}"),
                true if param.curve == crate::EXPONENTIAL && min <= 0.0 => {
                    format!("is exponential from {min}: it must start above 0")
                }
                true => continue,
            };
            let (module, name) = (table.descriptor.name.as_str(), param.name.as_str());
            return Err(LoadError::Settings(format!("{module}: the setting {name} {wrong}")));
        }
    }
    Ok(tables)
}

fn tables(entry: &Entry) -> Result<&'static [&'static ModuleTable], LoadError> {
    // A module made for a later minor version may read what this program does not give it.
    if entry.abi_major != ABI_MAJOR || entry.abi_minor > ABI_MINOR {
        return Err(LoadError::Version { major: entry.abi_major, minor: entry.abi_minor });
    }
    // A file that is read again has the tables it had: each is copied once.
    static COPIES: Mutex<BTreeMap<usize, &'static ModuleTable>> = Mutex::new(BTreeMap::new());
    let mut copies = COPIES.lock().unwrap();
    if entry.abi_minor >= 25 {
        let tables = entry.modules.as_slice();
        if entry.abi_minor >= 40 {
            return effects_fit(tables);
        }
        // A listing from before 0.40 ends before it says whether the module has a use for
        // patterns. Each table is copied with a listing of today.
        let copied = tables.iter().map(|&table| {
            *copies.entry(table as *const ModuleTable as usize).or_insert_with(|| {
                Box::leak(Box::new(ModuleTable {
                    listing: listing_of_today((&raw const table.listing).cast()),
                    parts: unsafe { (&raw const table.parts).read() },
                    presets: unsafe { (&raw const table.presets).read() },
                    ..*table
                }))
            })
        });
        let tables = Vec::leak(copied.collect());
        // A module from before the effects were written down once is not held to them.
        return if entry.abi_minor >= 31 { effects_fit(tables) } else { Ok(tables) };
    }
    // An older table ends before what has been added since, so nothing is read from there.
    // Each is copied into a table of today: a module from before 0.3 is never late, one from
    // before 0.5 says nothing about itself, one from before 0.8 does not say how it is
    // listed, and one from before 0.9 names no parts for its full view and has no presets.
    unsafe extern "C" fn never_late(_: *mut c_void) -> u32 {
        0
    }
    let older = unsafe { std::slice::from_raw_parts(entry.modules.ptr as *const *const Before25, entry.modules.len) };
    let tables = older.iter().map(|&table| {
        *copies.entry(table as usize).or_insert_with(|| {
            let minor = entry.abi_minor;
            let Before3 { descriptor, create, activate, process, destroy } =
                unsafe { (table as *const Before3).read() };
            let before9 = unsafe { &raw const (*table).before };
            let before5 = unsafe { &raw const (*before9).before.before };
            let latency = if minor >= 3 { unsafe { (&raw const (*before5).latency).read() } } else { never_late };
            let help = if minor >= 5 { unsafe { (&raw const (*before9).before.help).read() } } else { &Help::NONE };
            let listing = match minor >= 8 {
                true => listing_of_today(unsafe { &raw const (*before9).listing }.cast()),
                false => &Listing::NONE,
            };
            let (parts, presets) = match minor >= 9 {
                true => unsafe { ((&raw const (*table).parts).read(), (&raw const (*table).presets).read()) },
                false => (Slice::new(&[]), Slice::new(&[])),
            };
            let hosted = None;
            Box::leak(Box::new(ModuleTable {
                descriptor,
                create,
                activate,
                process,
                destroy,
                latency,
                help,
                listing,
                parts,
                presets,
                hosted,
            }))
        })
    });
    Ok(Vec::leak(tables.collect()))
}

/// The tables, if the effects that each module lists fit the ones that are written down once.
fn effects_fit(tables: &'static [&'static ModuleTable]) -> Result<&'static [&'static ModuleTable], LoadError> {
    for table in tables {
        let (name, plays_samples) = (table.descriptor.name.as_str(), table.descriptor.sample_slots > 0);
        crate::effect::check(table.listing.effects.as_slice(), plays_samples)
            .map_err(|why| LoadError::Effects(format!("{name}: {why}")))?;
    }
    Ok(tables)
}

/// `Listing` as it was before interface 0.40.
#[repr(C)]
struct ListingBefore40 {
    group: u32,
    effects: Slice<Effect>,
}

/// A listing of today for the one that a table from before 0.40 names: `at` is where the
/// table keeps its address. Such a module does not say that it has no use for patterns.
fn listing_of_today(at: *const *const ListingBefore40) -> &'static Listing {
    let ListingBefore40 { group, effects } = unsafe { at.read().read() };
    Box::leak(Box::new(Listing { group, effects, no_patterns: 0 }))
}

/// `ModuleTable` as it was before interface 0.3.
#[repr(C)]
struct Before3 {
    descriptor: &'static Descriptor,
    create: unsafe extern "C" fn() -> *mut c_void,
    activate: unsafe extern "C" fn(*mut c_void, sample_rate: f64, max_frames: u32) -> i32,
    process: unsafe extern "C" fn(*mut c_void, *const RawProcess) -> i32,
    destroy: unsafe extern "C" fn(*mut c_void),
}

/// `ModuleTable` as it was in interfaces 0.3 and 0.4.
#[repr(C)]
struct Before5 {
    before: Before3,
    latency: unsafe extern "C" fn(*mut c_void) -> u32,
}

/// `ModuleTable` as it was in interfaces 0.5 to 0.7.
#[repr(C)]
struct Before8 {
    before: Before5,
    help: &'static Help,
}

/// `ModuleTable` as it was in interface 0.8.
#[repr(C)]
struct Before9 {
    before: Before8,
    listing: &'static Listing,
}

/// `ModuleTable` as it was in interfaces 0.9 to 0.24.
#[repr(C)]
struct Before25 {
    before: Before9,
    parts: Slice<Part>,
    presets: Slice<Preset>,
}

/// Loads a module file. A file that is accepted stays loaded for the life of the program.
#[cfg(feature = "loader")]
pub fn load(path: &std::path::Path) -> Result<&'static [&'static ModuleTable], LoadError> {
    let open = |e: libloading::Error| {
        let reason = std::error::Error::source(&e).map(|s| format!(": {s}")).unwrap_or_default();
        LoadError::Open(format!("{e}{reason}"))
    };
    unsafe {
        let library = libloading::Library::new(path).map_err(open)?;
        let entry = *library.get::<unsafe extern "C" fn() -> *const Entry>(b"noot_entry\0").map_err(open)?;
        let modules = check(&*entry())?;
        std::mem::forget(library);
        Ok(modules)
    }
}
