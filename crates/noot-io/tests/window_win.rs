//! The window of a plugin on Windows. These tests are built for Windows only. On Linux they
//! run under Wine: see "For Windows" in the README.
#![cfg(windows)]

use noot_io::{PluginWindow, WindowEvent};
use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::UI::WindowsAndMessaging::{GetClientRect, IsWindowVisible, PostMessageW, WM_CLOSE};

fn inside(window: &PluginWindow) -> (i32, i32) {
    let mut inside = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    unsafe { GetClientRect(window.handle() as _, &mut inside) };
    (inside.right, inside.bottom)
}

#[test]
fn the_inside_of_the_window_has_the_size_that_was_asked_for() {
    let window = PluginWindow::new("Test", (400, 300)).unwrap();
    assert_eq!(inside(&window), (400, 300));
    assert_eq!(unsafe { IsWindowVisible(window.handle() as _) }, 0, "it is not shown yet");
    window.show();
    assert_ne!(unsafe { IsWindowVisible(window.handle() as _) }, 0);
    assert_eq!((window.events(), inside(&window)), (vec![WindowEvent::Resized(400, 300)], (400, 300)));

    window.resize((500, 200));
    assert_eq!(inside(&window), (500, 200));
    assert_eq!(window.events(), [WindowEvent::Resized(500, 200)]);
    assert_eq!(window.events(), []);
}

#[test]
fn a_window_that_the_user_closes_says_so_and_stays_until_it_is_dropped() {
    let (window, other) =
        (PluginWindow::new("One", (200, 100)).unwrap(), PluginWindow::new("Two", (200, 100)).unwrap());
    window.events();
    other.events();
    unsafe { PostMessageW(window.handle() as _, WM_CLOSE, 0, 0) };
    assert_eq!(other.events(), [], "each window has its own events");
    assert_eq!(window.events(), [WindowEvent::Closed]);
    assert_eq!(inside(&window), (200, 100), "it is still there");
}
