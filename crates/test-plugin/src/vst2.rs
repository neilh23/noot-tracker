//! A VST2 plugin for the tests: an effect that takes notes. What it puts out is what comes in
//! times its gain, plus a steady level while a note is held, plus a level for the key it
//! heard last, which is what it keeps in its chunk. A note also moves its second setting, and
//! its third one with no word of which, as a preset of its own does.

use std::ffi::{c_char, c_void};
use std::path::{Path, PathBuf};

type Call = unsafe extern "C" fn(*mut Effect, i32, i32, isize, *mut c_void, f32) -> isize;
type Process = unsafe extern "C" fn(*mut Effect, *const *mut f32, *const *mut f32, i32);

/// The plugin as a host of VST2 reads it, and after that what it keeps for itself.
#[repr(C)]
struct Effect {
    magic: i32,
    dispatcher: Call,
    process_adding: Option<Process>,
    set_parameter: unsafe extern "C" fn(*mut Effect, i32, f32),
    get_parameter: unsafe extern "C" fn(*mut Effect, i32) -> f32,
    programs: i32,
    params: i32,
    inputs: i32,
    outputs: i32,
    flags: i32,
    host: usize,
    reserved: usize,
    initial_delay: i32,
    unused: [i32; 2],
    ratio: f32,
    object: *mut c_void,
    user: *mut c_void,
    id: i32,
    version: i32,
    process: Option<Process>,
    process_double: *const c_void,
    future: [u8; 56],
    call_host: Call,
    values: [f32; 3],
    held: bool,
    key: [u8; 1],
}

/// The level while a note is held, and the level for each step of the key that is kept.
pub const HELD: f32 = 0.25;
pub const PER_KEY: f32 = 0.001;
/// Where a note moves the second setting to.
pub const MOVED: f32 = 0.75;

/// Puts the plugin into a folder, for a test: `test.dll`, or `test.so` on Linux.
pub fn copy_to(folder: &Path) -> PathBuf {
    std::fs::create_dir_all(folder).unwrap();
    let mut library = std::fs::read(crate::built()).unwrap();
    let name = if cfg!(windows) { "test.dll" } else { "test.so" };
    // All the test plugins are in one library. On Linux a `.so` that has a LADSPA plugin is
    // taken for one, so this copy is made to have none.
    if !cfg!(windows) {
        let asked: &[u8] = b"ladspa_descriptor";
        for at in 0..library.len() - asked.len() {
            if library[at..].starts_with(asked) {
                library[at] = b'x';
            }
        }
    }
    std::fs::write(folder.join(name), library).unwrap();
    folder.join(name)
}

unsafe fn say(to: *mut c_void, words: &str) {
    let to = to.cast::<c_char>();
    unsafe {
        to.copy_from_nonoverlapping(words.as_ptr().cast(), words.len());
        to.add(words.len()).write(0);
    }
}

unsafe extern "C" fn dispatcher(
    effect: *mut Effect,
    opcode: i32,
    index: i32,
    value: isize,
    data: *mut c_void,
    _: f32,
) -> isize {
    let plugin = unsafe { &mut *effect };
    match opcode {
        // Close.
        1 => drop(unsafe { Box::from_raw(effect) }),
        // The label, the value and the name of a setting.
        6 => unsafe { say(data, "dB") },
        7 => unsafe { say(data, &format!("{:.2}", plugin.values[index as usize])) },
        8 => unsafe { say(data, ["Gain", "Moved by notes", "Preset"][index as usize]) },
        // The chunk.
        23 => {
            unsafe { data.cast::<*const u8>().write(plugin.key.as_ptr()) };
            return 1;
        }
        24 if value == 1 => plugin.key[0] = unsafe { data.cast::<u8>().read() },
        // Events: the type, size, place, flags, length and offset of each, then its bytes.
        // The list of them comes after a count and a spare number, each as wide as a pointer.
        25 => {
            let count = unsafe { data.cast::<i32>().read() } as usize;
            let events = unsafe { data.cast::<u8>().add(2 * size_of::<usize>()) }.cast::<*const u8>();
            for at in 0..count {
                let midi = unsafe { (*events.add(at)).add(24).cast::<[u8; 3]>().read() };
                match midi[0] & 0xf0 {
                    0x90 => {
                        (plugin.held, plugin.key[0]) = (true, midi[1]);
                        plugin.values[1] = MOVED;
                        unsafe { (plugin.call_host)(effect, 0, 1, 0, std::ptr::null_mut(), MOVED) };
                        plugin.values[2] = MOVED;
                        unsafe { (plugin.call_host)(effect, 42, 0, 0, std::ptr::null_mut(), 0.0) };
                    }
                    0x80 => plugin.held = false,
                    _ => {}
                }
            }
        }
        45 => unsafe { say(data, "Test old gain") },
        47 => unsafe { say(data, "Noot tests") },
        _ => {}
    }
    0
}

unsafe extern "C" fn set_parameter(effect: *mut Effect, index: i32, value: f32) {
    unsafe { (&mut (*effect).values)[index as usize] = value };
}

unsafe extern "C" fn get_parameter(effect: *mut Effect, index: i32) -> f32 {
    unsafe { (&(*effect).values)[index as usize] }
}

unsafe extern "C" fn process(effect: *mut Effect, inputs: *const *mut f32, outputs: *const *mut f32, frames: i32) {
    let plugin = unsafe { &*effect };
    let level = if plugin.held { HELD } else { 0.0 } + plugin.key[0] as f32 * PER_KEY;
    for side in 0..2 {
        for at in 0..frames as usize {
            unsafe { *(*outputs.add(side)).add(at) = *(*inputs.add(side)).add(at) * plugin.values[0] + level };
        }
    }
}

#[unsafe(no_mangle)]
#[allow(non_snake_case)]
extern "C" fn VSTPluginMain(call_host: *const c_void) -> *mut c_void {
    let effect = Effect {
        magic: i32::from_be_bytes(*b"VstP"),
        dispatcher,
        process_adding: None,
        set_parameter,
        get_parameter,
        programs: 1,
        params: 3,
        inputs: 2,
        outputs: 2,
        // It processes in place of what is there, and keeps a chunk.
        flags: 1 << 4 | 1 << 5,
        host: 0,
        reserved: 0,
        initial_delay: 0,
        unused: [0; 2],
        ratio: 1.0,
        object: std::ptr::null_mut(),
        user: std::ptr::null_mut(),
        id: i32::from_be_bytes(*b"Noot"),
        version: 1,
        process: Some(process),
        process_double: std::ptr::null(),
        future: [0; 56],
        call_host: unsafe { std::mem::transmute::<*const c_void, Call>(call_host) },
        values: [0.5, 0.0, 0.0],
        held: false,
        key: [0],
    };
    Box::into_raw(Box::new(effect)).cast()
}
