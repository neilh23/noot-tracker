//! A 32-bit VST2 plugin, which this 64-bit program cannot load: `bridge32/bridge32.c` loads
//! it in a process of its own, on Linux with Wine. Here is a stand-in for the plugin, which
//! hands on what it is asked over two local connections, one for the audio thread and one for
//! the rest. So the rest of the adapter sees a plugin like any other. If the other process
//! dies, the stand-in is silent and the program plays on.

use crate::vst2::{Callback, Effect, Events, Midi};
use std::cell::UnsafeCell;
use std::ffi::c_void;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::ptr::{null, null_mut};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const BRIDGE: &str = "vst2-bridge32.exe";
/// Names the bridge when it is not beside the program.
pub const BRIDGE_AT: &str = "NOOT_VST2_BRIDGE";

/// How long it may take to load, and to answer on each connection. After that it counts as
/// crashed.
const TO_LOAD: Duration = Duration::from_secs(30);
const TO_ANSWER: Duration = Duration::from_secs(10);
const TO_PLAY: Duration = Duration::from_secs(2);

const DISPATCH: u32 = 0;
const GET: u32 = 1;
const SET: u32 = 2;
const PROCESS: u32 = 3;

const CLOSE: i32 = 1;
const EDIT_OPEN: i32 = 14;
const GET_CHUNK: i32 = 23;
const SET_CHUNK: i32 = 24;
const EVENTS: i32 = 25;
const TIME: i32 = 7;
const PLUGIN_EVENTS: i32 = 8;

/// One connection, with its room for what comes back.
struct Line {
    stream: Option<TcpStream>,
    out: Vec<u8>,
    back: Vec<u8>,
    calls: Vec<u8>,
}

struct Bridge {
    host: Callback,
    main: Mutex<Line>,
    audio: Mutex<Line>,
    chunk: UnsafeCell<Vec<u8>>,
    child: Child,
}

/// True for a library for a 32-bit processor of Windows.
pub fn is_32_bit(file: &[u8]) -> bool {
    let number = |at: usize| file.get(at..at + 2).map(|two| u16::from_le_bytes([two[0], two[1]]));
    file.starts_with(b"MZ") && number(0x3c).and_then(|header| number(header as usize + 4)) == Some(0x14c)
}

fn bridge() -> Result<PathBuf, String> {
    let beside = || std::env::current_exe().ok().map(|program| program.with_file_name(BRIDGE));
    let at = std::env::var_os(BRIDGE_AT).map(PathBuf::from).or_else(beside);
    at.filter(|at| at.is_file()).ok_or(format!("it is a 32-bit plugin, and {BRIDGE} is not beside the program"))
}

#[cfg(windows)]
fn command(bridge: &Path, plugin: &Path, port: u16) -> Command {
    use std::os::windows::process::CommandExt;
    const NO_CONSOLE: u32 = 0x0800_0000;
    let mut command = Command::new(bridge);
    command.arg(port.to_string()).arg(plugin).creation_flags(NO_CONSOLE);
    command
}

#[cfg(not(windows))]
fn command(bridge: &Path, plugin: &Path, port: u16) -> Command {
    let mut command = Command::new("wine");
    // Wine has the whole file system as its drive Z.
    let full = std::path::absolute(plugin).unwrap_or_else(|_| plugin.into());
    command.arg(bridge).arg(port.to_string()).arg(format!("Z:{}", full.display()));
    command.env("WINEDEBUG", "-all").stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    command
}

fn connect(listener: &TcpListener, child: &mut Child, until: Instant) -> Result<TcpStream, String> {
    loop {
        match listener.accept() {
            Ok((stream, _)) => {
                stream.set_nonblocking(false).and_then(|()| stream.set_nodelay(true)).map_err(|e| e.to_string())?;
                return Ok(stream);
            }
            Err(error) if error.kind() != std::io::ErrorKind::WouldBlock => return Err(error.to_string()),
            Err(_) if child.try_wait().is_ok_and(|ended| ended.is_some()) || Instant::now() > until => {
                return Err("the 32-bit bridge did not load it".into());
            }
            Err(_) => std::thread::sleep(Duration::from_millis(2)),
        }
    }
}

/// Starts a bridge for a plugin, and gives the stand-in for the plugin. It is given back with
/// its `CLOSE`, like a plugin.
pub fn open(path: &Path, host: Callback) -> Result<*mut Effect, String> {
    let bridge = bridge()?;
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).map_err(|e| e.to_string())?;
    listener.set_nonblocking(true).map_err(|e| e.to_string())?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let mut child = command(&bridge, path, port).spawn().map_err(|e| format!("the 32-bit bridge: {e}"))?;
    let hello = (|| {
        let until = Instant::now() + TO_LOAD;
        let mut main = connect(&listener, &mut child, until)?;
        let audio = connect(&listener, &mut child, until)?;
        let mut hello = [0u8; 28];
        main.set_read_timeout(Some(TO_LOAD)).map_err(|e| e.to_string())?;
        main.read_exact(&mut hello).map_err(|_| "the 32-bit bridge did not load it")?;
        main.set_read_timeout(Some(TO_ANSWER)).map_err(|e| e.to_string())?;
        audio.set_read_timeout(Some(TO_PLAY)).map_err(|e| e.to_string())?;
        Ok::<_, String>((main, audio, hello))
    })();
    let (main, audio, hello) = match hello {
        Ok(hello) => hello,
        Err(error) => {
            let _ = child.kill();
            let _ = child.wait();
            return Err(error);
        }
    };
    let [magic, params, inputs, outputs, flags, id, delay]: [i32; 7] =
        std::array::from_fn(|at| i32::from_le_bytes(hello[at * 4..][..4].try_into().unwrap()));
    let line = |stream| Mutex::new(Line { stream: Some(stream), out: Vec::new(), back: Vec::new(), calls: Vec::new() });
    let object = Box::new(Bridge { host, main: line(main), audio: line(audio), chunk: Default::default(), child });
    Ok(Box::into_raw(Box::new(Effect {
        magic,
        dispatcher,
        process_adding: None,
        set_parameter,
        get_parameter,
        programs: 0,
        params,
        inputs,
        outputs,
        flags,
        host: 0,
        reserved: 0,
        initial_delay: delay,
        unused: [0; 2],
        ratio: 1.0,
        object: Box::into_raw(object).cast(),
        user: null_mut(),
        id,
        version: 0,
        process: Some(process),
        process_double: null(),
        future: [0; 56],
    })))
}

struct Said {
    result: i32,
    value: f32,
}

/// Sends a request, which `fill` adds the bytes of, and hands the answer to `take`. What the
/// plugin asked of the host meanwhile is asked of it then.
fn ask(
    effect: *mut Effect,
    line: &Mutex<Line>,
    what: u32,
    [opcode, index, value]: [i32; 3],
    opt: f32,
    fill: &dyn Fn(&mut Vec<u8>),
    take: &mut dyn FnMut(&[u8]),
) -> Option<Said> {
    let host = unsafe { (*(*effect).object.cast::<Bridge>()).host };
    let mut line = line.lock().unwrap_or_else(|gone| gone.into_inner());
    let Line { stream, out, back, calls } = &mut *line;
    let said = (|| {
        let stream = stream.as_mut()?;
        out.clear();
        [what, opcode as u32, index as u32, value as u32, opt.to_bits(), 0]
            .iter()
            .for_each(|word| out.extend(word.to_le_bytes()));
        fill(out);
        let size = (out.len() - 24) as u32;
        out[20..24].copy_from_slice(&size.to_le_bytes());
        stream.write_all(out).ok()?;
        let [result, value, delay, size, count] = words(stream)?;
        unsafe { (*effect).initial_delay = delay as i32 };
        back.resize(size as usize, 0);
        stream.read_exact(back).ok()?;
        calls.clear();
        for _ in 0..count {
            let call: [u32; 5] = words(stream)?;
            call.iter().for_each(|word| calls.extend(word.to_le_bytes()));
            let at = calls.len();
            calls.resize(at + call[4] as usize, 0);
            stream.read_exact(&mut calls[at..]).ok()?;
        }
        Some(Said { result: result as i32, value: f32::from_bits(value) })
    })();
    if said.is_none() {
        *stream = None;
        return None;
    }
    take(back);
    let mut rest = &calls[..];
    while let Some(call) = words::<5>(&mut rest) {
        let [opcode, index, value, opt, size] = call;
        let (data, after) = rest.split_at(size as usize);
        rest = after;
        tell(effect, host, [opcode as i32, index as i32, value as i32], f32::from_bits(opt), data);
    }
    said
}

fn words<const N: usize>(from: &mut impl Read) -> Option<[u32; N]> {
    let mut words = [0; N];
    for word in &mut words {
        let mut bytes = [0; 4];
        from.read_exact(&mut bytes).ok()?;
        *word = u32::from_le_bytes(bytes);
    }
    Some(words)
}

fn tell(effect: *mut Effect, host: Callback, [opcode, index, value]: [i32; 3], opt: f32, data: &[u8]) {
    if opcode == PLUGIN_EVENTS && data.len() == size_of::<Midi>() {
        let midi = unsafe { data.as_ptr().cast::<Midi>().read_unaligned() };
        let mut events = Events::none();
        events.count = 1;
        events.events[0] = &midi;
        unsafe { host(effect, opcode, 0, 0, (&raw mut events).cast(), 0.0) };
    } else {
        unsafe { host(effect, opcode, index, value as isize, null_mut(), opt) };
    }
}

fn of<'a>(effect: *mut Effect) -> &'a Bridge {
    unsafe { &*(*effect).object.cast::<Bridge>() }
}

unsafe extern "C" fn dispatcher(
    effect: *mut Effect,
    opcode: i32,
    index: i32,
    value: isize,
    data: *mut c_void,
    opt: f32,
) -> isize {
    let bridge = of(effect);
    let line = if opcode == EVENTS { &bridge.audio } else { &bridge.main };
    let send = |out: &mut Vec<u8>| match opcode {
        SET_CHUNK => out.extend(unsafe { std::slice::from_raw_parts(data.cast::<u8>(), value as usize) }),
        // The title of the window, which the bridge makes itself.
        EDIT_OPEN => out.extend(unsafe { std::ffi::CStr::from_ptr(data.cast()) }.to_bytes()),
        EVENTS => {
            let events = unsafe { &*data.cast::<Events>() };
            for event in &events.events[..events.count as usize] {
                out.extend(unsafe { std::slice::from_raw_parts(event.cast::<u8>(), size_of::<Midi>()) });
            }
        }
        _ => {}
    };
    let mut take = |back: &[u8]| {
        if opcode == GET_CHUNK {
            let chunk = unsafe { &mut *bridge.chunk.get() };
            chunk.clear();
            chunk.extend(back);
            unsafe { data.cast::<*const u8>().write(chunk.as_ptr()) };
        } else if !back.is_empty() {
            // A text, which has the room of the caller.
            unsafe { data.cast::<u8>().copy_from_nonoverlapping(back.as_ptr(), back.len()) };
        }
    };
    let said = ask(effect, line, DISPATCH, [opcode, index, value as i32], opt, &send, &mut take);
    let result = said.map_or(0, |said| said.result as isize);
    if opcode == CLOSE {
        let effect = unsafe { Box::from_raw(effect) };
        let mut bridge = unsafe { Box::from_raw(effect.object.cast::<Bridge>()) };
        // Its connection goes, and it with it. One that hangs is ended.
        let _ = bridge.child.kill();
        let _ = bridge.child.wait();
    }
    result
}

unsafe extern "C" fn set_parameter(effect: *mut Effect, index: i32, value: f32) {
    ask(effect, &of(effect).audio, SET, [0, index, 0], value, &|_| {}, &mut |_| {});
}

unsafe extern "C" fn get_parameter(effect: *mut Effect, index: i32) -> f32 {
    let said = ask(effect, &of(effect).main, GET, [0, index, 0], 0.0, &|_| {}, &mut |_| {});
    said.map_or(0.0, |said| said.value)
}

unsafe extern "C" fn process(effect: *mut Effect, inputs: *const *mut f32, outputs: *const *mut f32, frames: i32) {
    let bridge = of(effect);
    let (ins, outs) = unsafe { ((*effect).inputs as usize, (*effect).outputs as usize) };
    let frames = frames as usize;
    let send = |out: &mut Vec<u8>| {
        let time = unsafe { (bridge.host)(effect, TIME, 0, 0, null_mut(), 0.0) } as *const u8;
        out.extend(unsafe { std::slice::from_raw_parts(time, 88) });
        for at in 0..ins {
            let channel = unsafe { std::slice::from_raw_parts((*inputs.add(at)).cast::<u8>(), frames * 4) };
            out.extend(channel);
        }
    };
    let mut given = false;
    let mut take = |back: &[u8]| {
        given = back.len() == outs * frames * 4;
        if given {
            for (at, channel) in back.chunks_exact((frames * 4).max(1)).enumerate() {
                unsafe { (*outputs.add(at)).cast::<u8>().copy_from_nonoverlapping(channel.as_ptr(), channel.len()) };
            }
        }
    };
    ask(effect, &bridge.audio, PROCESS, [0, 0, frames as i32], 0.0, &send, &mut take);
    if !given {
        for at in 0..outs {
            unsafe { (*outputs.add(at)).write_bytes(0, frames) };
        }
    }
}
