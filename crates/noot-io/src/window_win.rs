//! The window that a plugin draws itself in, on Windows.
//!
//! Windows sends what happens to a window to the thread that made it. That thread has to
//! fetch it: `pump` does, and has to be called every now and then. A plugin counts on it too,
//! for its timers and for what it sends to itself.

use std::cell::RefCell;
use std::ffi::c_void;
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AdjustWindowRect, CW_USEDEFAULT, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, MSG, PM_REMOVE,
    PeekMessageW, RegisterClassW, SW_SHOW, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOZORDER, SetWindowPos, ShowWindow,
    TranslateMessage, WM_CLOSE, WM_SIZE, WNDCLASSW, WS_OVERLAPPEDWINDOW,
};

pub struct PluginWindow {
    window: HWND,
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

unsafe extern "system" fn told(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let event = match message {
        WM_CLOSE => WindowEvent::Closed,
        WM_SIZE => WindowEvent::Resized(l as u32 & 0xffff, (l as u32 >> 16) & 0xffff),
        _ => return unsafe { DefWindowProcW(window, message, w, l) },
    };
    HAPPENED.with_borrow_mut(|happened| happened.push((window, event)));
    0
}

/// The size of a window whose inside has this size.
fn with_its_frame((wide, tall): (u32, u32)) -> (i32, i32) {
    let mut all = RECT { left: 0, top: 0, right: wide as i32, bottom: tall as i32 };
    unsafe { AdjustWindowRect(&mut all, WS_OVERLAPPEDWINDOW, 0) };
    (all.right - all.left, all.bottom - all.top)
}

/// For how long at a time what Windows has is fetched. A plugin that draws slower than its
/// timer rings has something more each time it is asked.
const PATIENCE: Duration = Duration::from_millis(8);

/// Fetches what Windows has for the windows of this thread, those of plugins too.
pub fn pump() {
    let until = Instant::now() + PATIENCE;
    let mut message: MSG = unsafe { std::mem::zeroed() };
    while Instant::now() < until && unsafe { PeekMessageW(&mut message, 0, 0, 0, PM_REMOVE) } != 0 {
        unsafe { TranslateMessage(&message) };
        unsafe { DispatchMessageW(&message) };
    }
}

impl PluginWindow {
    /// A window that is not shown yet.
    pub fn new(title: &str, size: (u32, u32)) -> Result<Self, String> {
        let (class, title) = (wide(CLASS), wide(title));
        let program = unsafe { GetModuleHandleW(std::ptr::null()) };
        let about: WNDCLASSW = WNDCLASSW {
            lpfnWndProc: Some(told),
            hInstance: program,
            lpszClassName: class.as_ptr(),
            ..unsafe { std::mem::zeroed() }
        };
        // The second window finds the class there already, which is no fault.
        unsafe { RegisterClassW(&about) };
        let (wide, tall) = with_its_frame(size);
        let (x, y, style) = (CW_USEDEFAULT, CW_USEDEFAULT, WS_OVERLAPPEDWINDOW);
        let window = unsafe {
            CreateWindowExW(0, class.as_ptr(), title.as_ptr(), style, x, y, wide, tall, 0, 0, program, std::ptr::null())
        };
        if window == 0 {
            return Err(format!("the window did not open ({})", std::io::Error::last_os_error()));
        }
        Ok(Self { window })
    }

    /// What Windows knows it by, as a plugin is handed it.
    pub fn handle(&self) -> *mut c_void {
        self.window as *mut c_void
    }

    pub fn show(&self) {
        // Not SW_SHOW: the first window that a program shows with that is shown as
        // whoever started the program asked, which can be as large as the screen.
        unsafe { ShowWindow(self.window, SW_SHOW) };
    }

    pub fn resize(&self, size: (u32, u32)) {
        let (wide, tall) = with_its_frame(size);
        unsafe { SetWindowPos(self.window, 0, 0, 0, wide, tall, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE) };
    }

    /// What happened to it since this was last asked.
    pub fn events(&self) -> Vec<WindowEvent> {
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
