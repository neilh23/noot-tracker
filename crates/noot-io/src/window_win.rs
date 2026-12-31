//! The window that a plugin draws itself in, on Windows. It is inside the window of the
//! program, where the program has said which window that is, until the user takes it out.
//!
//! Windows sends what happens to a window to the thread that made it. That thread has to
//! fetch it: `pump` does, and has to be called every now and then. A plugin counts on it too,
//! for its timers and for what it sends to itself.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering::Relaxed};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::ScreenToClient;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, SetFocus, VK_CONTROL, VK_MENU};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AdjustWindowRect, CW_USEDEFAULT, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GWL_STYLE,
    GetClassNameW, GetClientRect, GetParent, GetWindowLongPtrW, GetWindowRect, HWND_TOP, MSG, PM_REMOVE, PeekMessageW,
    PostMessageW, RegisterClassW, SW_SHOW, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
    SetParent, SetWindowLongPtrW, SetWindowPos, ShowWindow, TranslateMessage, WM_CLOSE, WM_KEYDOWN, WM_KEYUP,
    WM_MOUSEACTIVATE, WM_SIZE, WNDCLASSW, WS_CAPTION, WS_CHILD, WS_CLIPCHILDREN, WS_CLIPSIBLINGS, WS_EX_NOPARENTNOTIFY,
    WS_OVERLAPPEDWINDOW, WS_POPUP, WS_SYSMENU, WS_THICKFRAME, WS_VISIBLE,
};

pub struct PluginWindow {
    window: HWND,
    /// Where it was inside the window of the program before it was moved out of sight.
    put_away_from: Cell<Option<(i32, i32)>>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WindowEvent {
    /// The user closed it. It is still there, until it is dropped.
    Closed,
    Resized(u32, u32),
}

thread_local! {
    /// What happened to the windows of this thread since each was last asked.
    static HAPPENED: RefCell<Vec<(HWND, WindowEvent)>> = const { RefCell::new(Vec::new()) };
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

const CLASS: &str = "noot plugin window";

/// The window of the program, once it has said which it is.
static MAIN: AtomicIsize = AtomicIsize::new(0);
/// Whether a new window opens inside the window of the program: as the user last chose.
static OPENS_INSIDE: AtomicBool = AtomicBool::new(true);

/// Whether the windows inside the window of the program are out of sight for now.
static OUT_OF_SIGHT: AtomicBool = AtomicBool::new(false);

/// Where a window inside the window of the program is out of sight.
const FAR_AWAY: i32 = -32000;

/// A window of its own.
const APART: u32 = WS_OVERLAPPEDWINDOW;
/// A window of its own that another window owns. Wine tells the window manager of Linux that
/// such a window is a dialog. The user can still change its size.
const DIALOG: u32 = WS_POPUP | WS_CAPTION | WS_SYSMENU | WS_THICKFRAME;
/// Inside the window of the program it has a title to move it by and a cross to close it.
const INSIDE: u32 = WS_CHILD | WS_CAPTION | WS_SYSMENU | WS_THICKFRAME | WS_CLIPCHILDREN | WS_CLIPSIBLINGS;

/// The window that owns the windows of plugins, where they are dialogs. Else 0.
static OWNER: AtomicIsize = AtomicIsize::new(0);

/// The class of the windows of plugins, made known to Windows, and the program it is of.
fn class() -> (Vec<u16>, isize) {
    let (class, program) = (wide(CLASS), unsafe { GetModuleHandleW(std::ptr::null()) });
    let about: WNDCLASSW = WNDCLASSW {
        lpfnWndProc: Some(told),
        hInstance: program,
        lpszClassName: class.as_ptr(),
        ..unsafe { std::mem::zeroed() }
    };
    // The second caller finds the class there already, which is no fault.
    unsafe { RegisterClassW(&about) };
    (class, program)
}

/// For a program that Wine runs on Linux, with no window of its own. The windows of plugins
/// are dialogs from now on: a window manager that tiles its windows lets a dialog float at
/// the size it asks for. Wine calls a window a dialog when another window owns it. So this
/// makes an owner, which is never shown.
pub fn open_as_dialogs() {
    let (class, program) = class();
    let (no_title, nothing) = (std::ptr::null(), std::ptr::null());
    let owner = unsafe { CreateWindowExW(0, class.as_ptr(), no_title, WS_POPUP, 0, 0, 0, 0, 0, 0, program, nothing) };
    OWNER.store(owner, Relaxed);
}

/// Says which window is that of the program. The windows of plugins are made inside it from
/// now on. It belongs to the thread that made it, which has to go on fetching what Windows
/// has for it for as long as a window of a plugin is inside it.
pub fn set_main_window(handle: *mut c_void) {
    MAIN.store(handle as isize, Relaxed);
}

/// Takes the windows that are inside the window of the program out of sight, or shows them
/// again. The program cannot draw over such a window: what it asks the user would be behind it.
/// A window follows when it is next asked what happened to it.
pub fn hide_docked_windows(hide: bool) {
    OUT_OF_SIGHT.store(hide, Relaxed);
}

/// Gives the keys back to the window of the program. A plugin inside it that was clicked
/// keeps them otherwise. To be called on the thread that made that window.
pub fn keys_to_main_window() {
    let main = MAIN.load(Relaxed);
    if main != 0 {
        unsafe { SetFocus(main) };
    }
}

unsafe extern "system" fn told(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let event = match message {
        // Of the windows inside the window of the program, the one that is clicked is on top.
        WM_MOUSEACTIVATE if style_of(window) & WS_CHILD != 0 => {
            unsafe { SetWindowPos(window, HWND_TOP, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
            return unsafe { DefWindowProcW(window, message, w, l) };
        }
        WM_CLOSE => WindowEvent::Closed,
        WM_SIZE => WindowEvent::Resized(l as u32 & 0xffff, (l as u32 >> 16) & 0xffff),
        _ => return unsafe { DefWindowProcW(window, message, w, l) },
    };
    HAPPENED.with_borrow_mut(|happened| happened.push((window, event)));
    0
}

fn style_of(window: HWND) -> u32 {
    unsafe { GetWindowLongPtrW(window, GWL_STYLE) as u32 }
}

/// The size of a window of this style whose inside has this size.
fn with_its_frame((wide, tall): (u32, u32), style: u32) -> (i32, i32) {
    let mut all = RECT { left: 0, top: 0, right: wide as i32, bottom: tall as i32 };
    unsafe { AdjustWindowRect(&mut all, style, 0) };
    (all.right - all.left, all.bottom - all.top)
}

/// Where a window of this size is in the middle of the inside of the window of the program.
fn in_the_middle_of(main: HWND, (wide, tall): (i32, i32)) -> (i32, i32) {
    let mut inside: RECT = unsafe { std::mem::zeroed() };
    unsafe { GetClientRect(main, &mut inside) };
    (((inside.right - wide) / 2).max(0), ((inside.bottom - tall) / 2).max(0))
}

/// The window of the program, or 0.
pub fn main_window() -> isize {
    MAIN.load(Relaxed)
}

/// Where the keys that play notes are on the keyboard, by their scan codes: the two rows of the
/// tracker with the keys between them, and the comma.
const NOTE_KEYS: [isize; 26] = [
    0x2c, 0x1f, 0x2d, 0x20, 0x2e, 0x2f, 0x22, 0x30, 0x23, 0x31, 0x24, 0x32, 0x33, 0x10, 0x03, 0x11, 0x04, 0x12, 0x13,
    0x06, 0x14, 0x07, 0x15, 0x08, 0x16, 0x17,
];

fn class_of(window: HWND) -> String {
    let mut name = [0u16; 64];
    let length = unsafe { GetClassNameW(window, name.as_mut_ptr(), name.len() as i32) };
    String::from_utf16_lossy(&name[..length.max(0) as usize])
}

/// A plugin that has the keys keeps them from the program, which then plays no notes. A note
/// key for a window of a plugin, or one inside it, goes to the program instead, unless the
/// plugin takes words there or Ctrl or Alt is held. True when it did.
fn hand_on_note_key(message: &MSG) -> bool {
    let main = MAIN.load(Relaxed);
    let down = message.message == WM_KEYDOWN;
    if main == 0 || !(down || message.message == WM_KEYUP) || !NOTE_KEYS.contains(&((message.lParam >> 16) & 0x1ff)) {
        return false;
    }
    // A key going up always gets through, so that no note is left sounding.
    let held = |key: u16| unsafe { GetKeyState(key.into()) } < 0;
    if down && (held(VK_CONTROL) || held(VK_MENU)) || class_of(message.hwnd).to_ascii_lowercase().contains("edit") {
        return false;
    }
    let mut window = message.hwnd;
    while window != 0 && class_of(window) != CLASS {
        window = unsafe { GetParent(window) };
    }
    window != 0 && unsafe { PostMessageW(main, message.message, message.wParam, message.lParam) } != 0
}

/// For how long at a time what Windows has is fetched. A plugin that draws slower than its
/// timer rings has something more each time it is asked.
const PATIENCE: Duration = Duration::from_millis(8);

/// Fetches what Windows has for the windows of this thread, those of plugins too.
pub fn pump() {
    let until = Instant::now() + PATIENCE;
    let mut message: MSG = unsafe { std::mem::zeroed() };
    while Instant::now() < until && unsafe { PeekMessageW(&mut message, 0, 0, 0, PM_REMOVE) } != 0 {
        if hand_on_note_key(&message) {
            continue;
        }
        unsafe { TranslateMessage(&message) };
        unsafe { DispatchMessageW(&message) };
    }
}

impl PluginWindow {
    /// A window that is not shown yet.
    pub fn new(title: &str, size: (u32, u32)) -> Result<Self, String> {
        let ((class, program), title) = (class(), wide(title));
        let main = if OPENS_INSIDE.load(Relaxed) { MAIN.load(Relaxed) } else { 0 };
        let owner = OWNER.load(Relaxed);
        // `over` is the window it is inside, or the window that owns it.
        let (style, more, over) = match (main, owner) {
            (0, 0) => (APART, 0, 0),
            (0, _) => (DIALOG, 0, owner),
            _ => (INSIDE, WS_EX_NOPARENTNOTIFY, main),
        };
        let (wide, tall) = with_its_frame(size, style);
        let (x, y) = if main != 0 { in_the_middle_of(main, (wide, tall)) } else { (CW_USEDEFAULT, CW_USEDEFAULT) };
        let (class, title, nothing) = (class.as_ptr(), title.as_ptr(), std::ptr::null());
        let window = unsafe { CreateWindowExW(more, class, title, style, x, y, wide, tall, over, 0, program, nothing) };
        if window == 0 {
            return Err(format!("the window did not open ({})", std::io::Error::last_os_error()));
        }
        Ok(Self { window, put_away_from: Cell::new(None) })
    }

    /// What Windows knows it by, as a plugin is handed it.
    pub fn handle(&self) -> *mut c_void {
        self.window as *mut c_void
    }

    pub fn show(&self) {
        // Not SW_SHOWNORMAL: the first window that a program shows with that is shown as
        // whoever started the program asked, which can be as large as the screen.
        unsafe { ShowWindow(self.window, SW_SHOW) };
    }

    pub fn resize(&self, size: (u32, u32)) {
        let (wide, tall) = with_its_frame(size, style_of(self.window));
        unsafe { SetWindowPos(self.window, 0, 0, 0, wide, tall, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE) };
    }

    /// Moves it to where nothing of it is seen, or back to where it was.
    fn put_away(&self, away: bool) {
        let to = match (away, self.put_away_from.get()) {
            (true, None) => {
                let mut all: RECT = unsafe { std::mem::zeroed() };
                unsafe { GetWindowRect(self.window, &mut all) };
                let mut corner = POINT { x: all.left, y: all.top };
                unsafe { ScreenToClient(MAIN.load(Relaxed), &mut corner) };
                self.put_away_from.set(Some((corner.x, corner.y)));
                (FAR_AWAY, FAR_AWAY)
            }
            (false, Some(back)) => {
                self.put_away_from.set(None);
                back
            }
            _ => return,
        };
        unsafe { SetWindowPos(self.window, 0, to.0, to.1, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) };
    }

    /// Whether it is inside the window of the program. `None`: the program has no window
    /// that it could be inside.
    pub fn docked(&self) -> Option<bool> {
        (MAIN.load(Relaxed) != 0).then(|| style_of(self.window) & WS_CHILD != 0)
    }

    /// Puts it into the window of the program, in the middle, or takes it out to where it is
    /// on the screen. Its inside keeps its size. The next new window opens the same way.
    pub fn dock(&self, inside: bool) {
        let main = MAIN.load(Relaxed);
        if self.docked().is_none_or(|is| is == inside) {
            return;
        }
        self.put_away(false);
        OPENS_INSIDE.store(inside, Relaxed);
        let (mut all, mut within): (RECT, RECT) = unsafe { std::mem::zeroed() };
        unsafe { GetWindowRect(self.window, &mut all) };
        unsafe { GetClientRect(self.window, &mut within) };
        let shown = style_of(self.window) & WS_VISIBLE;
        let style = if inside { INSIDE } else { APART };
        let (wide, tall) = with_its_frame((within.right as u32, within.bottom as u32), style);
        // The style of a child is set before it gets a parent, and taken away after it has none.
        let (x, y) = if inside {
            unsafe { SetWindowLongPtrW(self.window, GWL_STYLE, (style | shown) as _) };
            unsafe { SetParent(self.window, main) };
            in_the_middle_of(main, (wide, tall))
        } else {
            unsafe { SetParent(self.window, 0) };
            unsafe { SetWindowLongPtrW(self.window, GWL_STYLE, (style | shown) as _) };
            (all.left, all.top)
        };
        unsafe { SetWindowPos(self.window, HWND_TOP, x, y, wide, tall, SWP_FRAMECHANGED | SWP_NOACTIVATE) };
    }

    /// What happened to it since this was last asked.
    pub fn events(&self) -> Vec<WindowEvent> {
        self.put_away(self.docked() == Some(true) && OUT_OF_SIGHT.load(Relaxed));
        pump();
        HAPPENED.with_borrow_mut(|happened| {
            happened.extract_if(.., |(window, _)| *window == self.window).map(|(_, event)| event).collect()
        })
    }
}

impl Drop for PluginWindow {
    fn drop(&mut self) {
        unsafe { DestroyWindow(self.window) };
        HAPPENED.with_borrow_mut(|happened| happened.retain(|(window, _)| *window != self.window));
    }
}
