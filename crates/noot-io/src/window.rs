//! The window that a plugin draws itself in. It is an X11 window, also where the rest of the
//! program is not one: on Wayland, Xwayland shows it. That is what plugins on Linux ask for.

use x11rb::connection::Connection;
use x11rb::errors::{ConnectError, ConnectionError, ReplyError};
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{
    AtomEnum, ConfigureWindowAux, ConnectionExt, CreateWindowAux, EventMask, PropMode, WindowClass,
};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

/// The name and the class that every plugin window has, and no other window of the program:
/// a rule of a window manager can match it.
const CLASS: &[u8] = b"noot-plugin\0noot-plugin\0";

pub struct PluginWindow {
    connection: RustConnection,
    id: u32,
    close: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WindowEvent {
    /// The user closed it. It is still there, until it is dropped.
    Closed,
    Resized(u32, u32),
}

impl PluginWindow {
    /// A window that is not shown yet.
    pub fn new(title: &str, (wide, tall): (u32, u32)) -> Result<Self, String> {
        let no_display = |e: ConnectError| format!("there is no X11 display to open a window on ({e})");
        let (connection, screen) = x11rb::connect(None).map_err(no_display)?;
        let made = make(&connection, screen, title, (wide as u16, tall as u16));
        let (id, close) = made.map_err(|e| format!("the window did not open ({e})"))?;
        Ok(Self { connection, id, close })
    }

    /// The number that X11 knows it by.
    pub fn id(&self) -> u32 {
        self.id
    }

    /// That number, as a plugin is handed it where it asks for a pointer.
    pub fn handle(&self) -> *mut std::ffi::c_void {
        self.id as usize as *mut std::ffi::c_void
    }

    pub fn show(&self) {
        let _ = self.connection.map_window(self.id);
        let _ = self.connection.flush();
    }

    pub fn resize(&self, (wide, tall): (u32, u32)) {
        let _ = self.connection.configure_window(self.id, &ConfigureWindowAux::new().width(wide).height(tall));
        let _ = self.connection.flush();
    }

    /// Whether it is inside the window of the program. An X11 window cannot be inside a window
    /// that is none, so here it never is, and there is nothing to choose.
    pub fn docked(&self) -> Option<bool> {
        None
    }

    pub fn dock(&self, _inside: bool) {}

    /// How big a window is that was put inside this one.
    pub fn size_of(&self, inside: u32) -> Option<(u32, u32)> {
        let its = self.connection.get_geometry(inside).ok()?.reply().ok()?;
        Some((its.width as u32, its.height as u32))
    }

    /// Gives a window that was put inside this one another size.
    pub fn resize_inside(&self, inside: u32, (wide, tall): (u32, u32)) {
        let _ = self.connection.configure_window(inside, &ConfigureWindowAux::new().width(wide).height(tall));
        let _ = self.connection.flush();
    }

    /// What happened to it since this was last asked.
    pub fn events(&self) -> Vec<WindowEvent> {
        std::iter::from_fn(|| self.connection.poll_for_event().ok().flatten())
            .filter_map(|event| match event {
                Event::ClientMessage(message) if message.data.as_data32()[0] == self.close => Some(WindowEvent::Closed),
                Event::ConfigureNotify(now) if now.window == self.id => {
                    Some(WindowEvent::Resized(now.width as u32, now.height as u32))
                }
                _ => None,
            })
            .collect()
    }
}

/// The window, and what the window manager sends when the user closes it.
fn make(
    connection: &RustConnection,
    screen: usize,
    title: &str,
    (wide, tall): (u16, u16),
) -> Result<(u32, u32), ReplyError> {
    let screen = &connection.setup().roots[screen];
    let id = connection.generate_id().map_err(|_| ConnectionError::UnknownError)?;
    let wants = CreateWindowAux::new().event_mask(EventMask::STRUCTURE_NOTIFY).background_pixel(screen.black_pixel);
    let class = WindowClass::INPUT_OUTPUT;
    connection.create_window(0, id, screen.root, 0, 0, wide, tall, 0, class, screen.root_visual, &wants)?.check()?;
    let atom = |name: &str| Ok::<u32, ReplyError>(connection.intern_atom(false, name.as_bytes())?.reply()?.atom);
    let (protocols, close, name, utf8) =
        (atom("WM_PROTOCOLS")?, atom("WM_DELETE_WINDOW")?, atom("_NET_WM_NAME")?, atom("UTF8_STRING")?);
    connection.change_property32(PropMode::REPLACE, id, protocols, AtomEnum::ATOM, &[close])?;
    connection.change_property8(PropMode::REPLACE, id, name, utf8, title.as_bytes())?;
    connection.change_property8(PropMode::REPLACE, id, AtomEnum::WM_NAME, AtomEnum::STRING, title.as_bytes())?;
    connection.change_property8(PropMode::REPLACE, id, AtomEnum::WM_CLASS, AtomEnum::STRING, CLASS)?;
    // A window manager that tiles lets a dialog float at the size it asks for.
    let kinds = [atom("_NET_WM_WINDOW_TYPE_DIALOG")?, atom("_NET_WM_WINDOW_TYPE_NORMAL")?];
    connection.change_property32(PropMode::REPLACE, id, atom("_NET_WM_WINDOW_TYPE")?, AtomEnum::ATOM, &kinds)?;
    connection.flush()?;
    Ok((id, close))
}

impl Drop for PluginWindow {
    fn drop(&mut self) {
        let _ = self.connection.destroy_window(self.id);
        let _ = self.connection.flush();
    }
}
