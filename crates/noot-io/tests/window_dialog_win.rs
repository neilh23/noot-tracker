//! Where Wine runs the host of a plugin on Linux, the window of the plugin is a dialog, so
//! that a window manager that tiles its windows lets it float. These tests need a screen.
//! They are in a file of their own: `open_as_dialogs` holds for every window made after it.

#![cfg(windows)]

use noot_io::{PluginWindow, WindowEvent};
use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GW_OWNER, GWL_STYLE, GetClientRect, GetWindow, GetWindowLongPtrW, IsWindowVisible, WS_MINIMIZEBOX, WS_THICKFRAME,
};

#[test]
fn a_dialog_has_an_owner_that_is_not_shown_and_a_frame_to_change_its_size_by() {
    let alone = PluginWindow::new("Alone", (400, 300)).unwrap();
    assert_eq!(unsafe { GetWindow(alone.handle() as _, GW_OWNER) }, 0, "no window owns a window that is no dialog");

    noot_io::open_as_dialogs();
    let window = PluginWindow::new("Dialog", (400, 300)).unwrap();
    let owner = unsafe { GetWindow(window.handle() as _, GW_OWNER) };
    assert_ne!(owner, 0, "Wine calls a window a dialog when another window owns it");
    window.show();
    assert_eq!(unsafe { IsWindowVisible(owner) }, 0);
    assert_ne!(unsafe { IsWindowVisible(window.handle() as _) }, 0);

    let style = unsafe { GetWindowLongPtrW(window.handle() as _, GWL_STYLE) } as u32;
    assert_ne!(style & WS_THICKFRAME, 0, "the user can change its size");
    assert_eq!(style & WS_MINIMIZEBOX, 0, "with a button to put it away, Wine does not call it a dialog");

    let mut inside = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    unsafe { GetClientRect(window.handle() as _, &mut inside) };
    assert_eq!((inside.right, inside.bottom), (400, 300), "the inside has the size that was asked for");
    window.resize((500, 200));
    assert_eq!(window.events().last(), Some(&WindowEvent::Resized(500, 200)));
}
