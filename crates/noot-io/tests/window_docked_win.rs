//! On Windows the window of a plugin is inside the window of the program, until the user
//! takes it out. These tests need a screen.

#![cfg(windows)]

use noot_io::{PluginWindow, WindowEvent};
use std::sync::{Mutex, OnceLock, mpsc};
use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetClientRect, GetMessageW, GetParent, GetWindowRect, MSG,
    PostMessageW, RegisterClassW, WM_KEYDOWN, WM_KEYUP, WNDCLASSW, WS_CLIPCHILDREN, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
};

/// The tests share the window of the program and the last choice of the user.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

/// The keys that the window of the program was given, by their scan codes.
static KEYS: Mutex<Vec<(u32, isize)>> = Mutex::new(Vec::new());

unsafe extern "system" fn told_the_program(window: isize, message: u32, w: usize, l: isize) -> isize {
    if message == WM_KEYDOWN || message == WM_KEYUP {
        KEYS.lock().unwrap().push((message, (l >> 16) & 0x1ff));
    }
    unsafe { DefWindowProcW(window, message, w, l) }
}

/// A window that stands for that of the program. As in the program, the thread that made it
/// is another than the one of the plugins, and fetches what Windows has for it.
fn the_window_of_the_program() -> isize {
    static MAIN: OnceLock<isize> = OnceLock::new();
    *MAIN.get_or_init(|| {
        let (made, wait) = mpsc::channel();
        std::thread::spawn(move || unsafe {
            let class: Vec<u16> = "stands for the program\0".encode_utf16().collect();
            let program = GetModuleHandleW(std::ptr::null());
            let about = WNDCLASSW {
                lpfnWndProc: Some(told_the_program),
                hInstance: program,
                lpszClassName: class.as_ptr(),
                ..std::mem::zeroed()
            };
            RegisterClassW(&about);
            let style = WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN | WS_VISIBLE;
            let (name, nothing) = (class.as_ptr(), std::ptr::null());
            let window = CreateWindowExW(0, name, name, style, 50, 50, 1000, 700, 0, 0, program, nothing);
            made.send(window).unwrap();
            let mut message: MSG = std::mem::zeroed();
            while GetMessageW(&mut message, 0, 0, 0) > 0 {
                DispatchMessageW(&message);
            }
        });
        let window = wait.recv().unwrap();
        noot_io::set_main_window(window as _);
        window
    })
}

fn parent(window: &PluginWindow) -> isize {
    unsafe { GetParent(window.handle() as isize) }
}

fn inside(window: isize) -> (i32, i32) {
    let mut inside: RECT = unsafe { std::mem::zeroed() };
    unsafe { GetClientRect(window, &mut inside) };
    (inside.right, inside.bottom)
}

fn on_the_screen(window: isize) -> RECT {
    let mut all: RECT = unsafe { std::mem::zeroed() };
    unsafe { GetWindowRect(window, &mut all) };
    all
}

fn shown(title: &str) -> PluginWindow {
    let window = PluginWindow::new(title, (400, 300)).unwrap();
    window.show();
    window
}

#[test]
fn the_window_of_a_plugin_opens_in_the_middle_of_the_window_of_the_program() {
    let _one = ONE_AT_A_TIME.lock().unwrap();
    let program = the_window_of_the_program();
    let window = shown("Inside");
    assert_eq!(window.docked(), Some(true));
    assert_eq!(parent(&window), program);
    assert_eq!(inside(window.handle() as isize), (400, 300));

    let (around, its) = (on_the_screen(program), on_the_screen(window.handle() as isize));
    assert!(around.left < its.left && its.right < around.right && around.top < its.top && its.bottom < around.bottom);
    let (left, right) = (its.left - around.left, around.right - its.right);
    assert!((left - right).abs() <= 1, "{left} to the left of it, {right} to the right");
}

#[test]
fn the_user_takes_it_out_and_puts_it_back_and_a_new_window_opens_as_the_last_one_was_left() {
    let _one = ONE_AT_A_TIME.lock().unwrap();
    let program = the_window_of_the_program();
    let window = shown("Taken out");
    let before = on_the_screen(window.handle() as isize);
    window.events();

    window.dock(false);
    assert_eq!(window.docked(), Some(false));
    assert_eq!(parent(&window), 0, "a window of its own");
    assert_eq!(inside(window.handle() as isize), (400, 300), "the plugin draws at the size it had");
    let after = on_the_screen(window.handle() as isize);
    assert_eq!((after.left, after.top), (before.left, before.top), "it comes out where it was");
    // The plugin is told of no other size on the way.
    assert!(window.events().iter().all(|event| *event == WindowEvent::Resized(400, 300)));

    let next = shown("The next one");
    assert_eq!(next.docked(), Some(false));

    window.dock(true);
    assert_eq!(window.docked(), Some(true));
    assert_eq!(parent(&window), program);
    assert_eq!(inside(window.handle() as isize), (400, 300));
    assert_eq!(shown("One more").docked(), Some(true));
}

#[test]
fn while_the_program_asks_something_the_window_inside_it_is_out_of_sight() {
    let _one = ONE_AT_A_TIME.lock().unwrap();
    let program = the_window_of_the_program();
    let window = shown("Out of sight");
    let place = || on_the_screen(window.handle() as isize);
    let seen = || {
        let (around, its) = (on_the_screen(program), place());
        its.left < around.right && around.left < its.right && its.top < around.bottom && around.top < its.bottom
    };
    let before = place();
    // The window follows the next time it is asked what happened to it, which is every frame.
    noot_io::hide_docked_windows(true);
    window.events();
    assert!(!seen(), "the program could not draw its question over it");
    noot_io::hide_docked_windows(false);
    window.events();
    assert_eq!((place().left, place().top), (before.left, before.top), "it is back where it was");

    // A window of its own is in the way of nothing.
    window.dock(false);
    noot_io::hide_docked_windows(true);
    window.events();
    assert_eq!((place().left, place().top), (before.left, before.top));
    noot_io::hide_docked_windows(false);
    window.dock(true);
}

/// Presses and lets go a key in a window, and gives the keys that reached the program.
fn pressed_in(plugin: &PluginWindow, window: isize, scan: isize) -> Vec<(u32, isize)> {
    KEYS.lock().unwrap().clear();
    for message in [WM_KEYDOWN, WM_KEYUP] {
        unsafe { PostMessageW(window, message, 0, scan << 16) };
    }
    for _ in 0..20 {
        plugin.events();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    KEYS.lock().unwrap().clone()
}

#[test]
fn a_note_key_in_the_window_of_a_plugin_is_handed_to_the_program() {
    let _one = ONE_AT_A_TIME.lock().unwrap();
    the_window_of_the_program();
    let window = shown("Keys");
    let own = window.handle() as isize;
    let (z, f1) = (0x2c, 0x3b);
    assert_eq!(pressed_in(&window, own, z), [(WM_KEYDOWN, z), (WM_KEYUP, z)]);
    assert_eq!(pressed_in(&window, own, f1), [], "other keys are the plugin's");

    // Where the plugin has a field for words, it keeps what is typed.
    let class: Vec<u16> = "EDIT\0".encode_utf16().collect();
    let style = windows_sys::Win32::UI::WindowsAndMessaging::WS_CHILD;
    let nothing = std::ptr::null();
    let field = unsafe { CreateWindowExW(0, class.as_ptr(), nothing, style, 0, 0, 100, 20, own, 0, 0, nothing.cast()) };
    assert!(field != 0);
    assert_eq!(pressed_in(&window, field, z), []);
}
