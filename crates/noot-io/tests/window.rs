//! The window of a plugin on X11 says what it is. A window manager that tiles its windows then
//! lets it float at its own size, and a rule of the user can match it by its name.

#![cfg(not(windows))]

use noot_io::PluginWindow;
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt};

#[test]
fn the_window_says_that_it_is_a_dialog_and_has_a_name_of_its_own() {
    // The window is made and never shown. With no X11 display there is no window to ask.
    let Ok(window) = PluginWindow::new("Test", (400, 300)) else { return };
    let (x11, _) = x11rb::connect(None).unwrap();
    let atom = |name: &str| x11.intern_atom(false, name.as_bytes()).unwrap().reply().unwrap().atom;
    let read = |property: u32| x11.get_property(false, window.id(), property, AtomEnum::ANY, 0, 64).unwrap().reply();

    let kinds = read(atom("_NET_WM_WINDOW_TYPE")).unwrap();
    assert_eq!(kinds.value32().unwrap().next(), Some(atom("_NET_WM_WINDOW_TYPE_DIALOG")));

    let class = read(AtomEnum::WM_CLASS.into()).unwrap();
    assert_eq!(class.value, b"noot-plugin\0noot-plugin\0");
}
