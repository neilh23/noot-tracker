//! The windows. The thread that receives keys and mouse events never draws: it sends a note key
//! straight to whoever plays it, and passes everything on to a second thread that draws.

use crate::{Screen, offscreen, theme};
use egui::ViewportId;
use egui_wgpu::winit::Painter;
use egui_wgpu::{
    RendererOptions, SurfaceConfig, WgpuConfiguration, WgpuSetup, WgpuSetupCreateNew, WgpuSetupExisting, wgpu,
};
use noot_app::{Action, App, LiveInput};
use std::num::NonZeroU32;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy, OwnedDisplayHandle};
use winit::keyboard::{KeyCode, ModifiersState, PhysicalKey};
#[cfg(windows)]
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::{Fullscreen, Window, WindowId};

#[derive(Default)]
pub struct WindowSpec {
    /// Fill this monitor (counted from 0) instead of opening as an ordinary window.
    pub fill_monitor: Option<usize>,
}

pub struct Report {
    pub adapter: String,
    pub windows: Vec<WindowReport>,
}

pub struct WindowReport {
    pub monitor: String,
    pub size: [u32; 2],
    pub frames: u32,
    /// How long a frame took to lay out, draw and hand to the graphics card, in milliseconds.
    pub mean_ms: f32,
    pub worst_ms: f32,
}

/// The note keys by where they are on the keyboard, in the order of `keys::NOTE_KEYS`.
const NOTE_KEYS: [KeyCode; 25] = {
    use KeyCode::*;
    [
        KeyZ, KeyS, KeyX, KeyD, KeyC, KeyV, KeyG, KeyB, KeyH, KeyN, KeyJ, KeyM, KeyQ, Digit2, KeyW, Digit3, KeyE, KeyR,
        Digit5, KeyT, Digit6, KeyY, Digit7, KeyU, KeyI,
    ]
};

fn note_key(code: KeyCode) -> Option<u32> {
    // The comma is the C above the bottom row, as the Q key is.
    let code = if code == KeyCode::Comma { KeyCode::KeyQ } else { code };
    NOTE_KEYS.iter().position(|k| *k == code).map(|i| i as u32)
}

/// Opens the windows and runs until the user leaves, or for `seconds`. Must be called on the
/// main thread. `start` makes the application on the thread that draws, where it then lives.
/// A note key reaches `live` the moment it moves, on the thread that receives it.
pub fn run(
    windows: Vec<WindowSpec>,
    start: impl FnOnce() -> App + Send + 'static,
    live: Arc<LiveInput>,
    seconds: Option<f64>,
) -> Result<Report, String> {
    let event_loop = EventLoop::new().map_err(|e| e.to_string())?;
    let drawing = Drawing { seconds, display: event_loop.owned_display_handle(), done: event_loop.create_proxy() };
    let start: Start = Box::new(start);
    let mut events = Events {
        waiting: Some((windows, drawing, start)),
        live,
        held: ModifiersState::empty(),
        to_drawing: None,
        thread: None,
    };
    event_loop.run_app(&mut events).map_err(|e| e.to_string())?;
    drop(events.to_drawing.take());
    events.thread.take().ok_or("no window was opened")?.join().map_err(|_| "the drawing thread failed")?
}

/// Makes the application, on the thread that draws.
type Start = Box<dyn FnOnce() -> App + Send>;

/// The thread that receives events.
struct Events {
    waiting: Option<(Vec<WindowSpec>, Drawing, Start)>,
    live: Arc<LiveInput>,
    /// Ctrl, Shift and the like, as they are held now.
    held: ModifiersState,
    to_drawing: Option<Sender<(WindowId, WindowEvent)>>,
    thread: Option<JoinHandle<Result<Report, String>>>,
}

impl ApplicationHandler for Events {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let Some((specs, drawing, start)) = self.waiting.take() else { return };
        let monitors: Vec<_> = event_loop.available_monitors().collect();
        let windows = specs.into_iter().map(|spec| {
            let fill = spec.fill_monitor.and_then(|i| monitors.get(i).cloned());
            let attributes = Window::default_attributes()
                .with_title("noot")
                .with_inner_size(winit::dpi::LogicalSize::new(1440.0, 900.0))
                .with_fullscreen(fill.map(|monitor| Fullscreen::Borderless(Some(monitor))));
            event_loop.create_window(attributes).map(Arc::new)
        });
        let windows = windows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string());
        // The window of a plugin can be inside the first of them.
        #[cfg(windows)]
        if let Some(RawWindowHandle::Win32(first)) =
            windows.as_ref().ok().and_then(|all| all.first()?.window_handle().ok()).map(|handle| handle.as_raw())
        {
            noot_io::set_main_window(first.hwnd.get() as _);
        }
        match windows.and_then(|windows| drawing.painters(windows)) {
            Ok(painted) => {
                let (send, receive) = mpsc::channel();
                self.to_drawing = Some(send);
                self.thread = Some(std::thread::spawn(move || drawing.run(painted, receive, start())));
            }
            Err(e) => {
                self.thread = Some(std::thread::spawn(move || Err(e)));
                event_loop.exit();
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, window: WindowId, event: WindowEvent) {
        match &event {
            WindowEvent::ModifiersChanged(held) => self.held = held.state(),
            // A window that is left while a note key is down is not told when the key goes
            // up: every note key is let go now. One that was not down is not changed by it.
            WindowEvent::Focused(false) => (0..NOTE_KEYS.len() as u32).for_each(|note| self.live.key(note, false)),
            WindowEvent::KeyboardInput { event: key, .. } => {
                // A key going up always gets through, so that no note is left sounding.
                let plain = self.held.is_empty() || !key.state.is_pressed();
                if let PhysicalKey::Code(code) = key.physical_key
                    && let Some(note) = note_key(code)
                    && !key.repeat
                    && plain
                {
                    self.live.key(note, key.state.is_pressed());
                }
            }
            // A plugin whose window is inside this one keeps the keys once it is clicked.
            #[cfg(windows)]
            WindowEvent::MouseInput { state: winit::event::ElementState::Pressed, .. } => {
                noot_io::keys_to_main_window()
            }
            _ => {}
        }
        // The thread that draws has gone without saying so, as after a fault in it: a window
        // that nothing draws and nothing can close is not left behind.
        if let Some(drawing) = &self.to_drawing
            && drawing.send((window, event)).is_err()
        {
            event_loop.exit();
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, _: ()) {
        event_loop.exit();
    }
}

/// The thread that draws.
struct Drawing {
    seconds: Option<f64>,
    display: OwnedDisplayHandle,
    done: EventLoopProxy<()>,
}

struct View {
    window: Arc<Window>,
    ctx: egui::Context,
    painter: Painter,
    input: egui_winit::State,
    screen: Screen,
    frames: u32,
    total: Duration,
    worst: Duration,
}

/// Frames before this one are left out of the timings: they build fonts and textures.
const SETTLED: u32 = 10;
const FRAME: Duration = Duration::from_micros(16_667);

/// A window with what draws into it.
type Painted = (Arc<Window>, egui::Context, Painter);

impl Drawing {
    /// Makes what draws into each window. It is called on the thread that made the windows:
    /// on Windows a window gives its handle to no other thread.
    fn painters(&self, windows: Vec<Arc<Window>>) -> Result<Vec<Painted>, String> {
        // Each window has its own egui context, so that one window's frame does not throw away
        // the text another has laid out. They share one graphics device.
        let mut painted: Vec<Painted> = Vec::new();
        for window in windows {
            let ctx = egui::Context::default();
            theme::install_fonts(&ctx);
            let mut config = match painted.first().and_then(|(_, _, first)| first.render_state()) {
                None => offscreen::graphics(WgpuSetupCreateNew::from_display_handle(self.display.clone())),
                Some(first) => WgpuConfiguration {
                    wgpu_setup: WgpuSetup::Existing(WgpuSetupExisting {
                        instance: first.instance,
                        adapter: first.adapter,
                        device: first.device,
                        queue: first.queue,
                    }),
                    ..Default::default()
                },
            };
            // Frames are paced by a timer here, so that one window never waits on another's monitor.
            config.surface =
                SurfaceConfig { present_mode: wgpu::PresentMode::AutoNoVsync, ..SurfaceConfig::LOW_LATENCY };
            let mut painter = pollster::block_on(Painter::new(ctx.clone(), config, false, RendererOptions::default()));
            pollster::block_on(painter.set_window(ViewportId::ROOT, Some(window.clone())))
                .map_err(|e| e.to_string())?;
            painted.push((window, ctx, painter));
        }
        Ok(painted)
    }

    fn run(self, painted: Vec<Painted>, events: Receiver<(WindowId, WindowEvent)>, app: App) -> Result<Report, String> {
        let report = self.draw_until_closed(painted, events, app);
        let _ = self.done.send_event(());
        report
    }

    fn draw_until_closed(
        &self,
        painted: Vec<Painted>,
        events: Receiver<(WindowId, WindowEvent)>,
        mut app: App,
    ) -> Result<Report, String> {
        let mut views: Vec<View> = Vec::new();
        for (window, ctx, painter) in painted {
            let scale = Some(window.scale_factor() as f32);
            let input =
                egui_winit::State::new(ctx.clone(), ViewportId::ROOT, &window, scale, None, painter.max_texture_side());
            let (frames, total, worst) = (0, Duration::ZERO, Duration::ZERO);
            views.push(View { window, ctx, painter, input, screen: Screen::default(), frames, total, worst });
        }
        let adapter = views[0].painter.render_state().map(|s| s.adapter.get_info()).ok_or("no graphics adapter")?;

        let started = Instant::now();
        let mut next_frame = started;
        let mut title = String::new();
        'open: while !app.quit {
            loop {
                let (window, event) = match events.recv_timeout(next_frame.saturating_duration_since(Instant::now())) {
                    Ok(event) => event,
                    Err(RecvTimeoutError::Timeout) => break,
                    Err(RecvTimeoutError::Disconnected) => break 'open,
                };
                let Some(view) = views.iter_mut().find(|v| v.window.id() == window) else { continue };
                match &event {
                    // Leaving is a command like any other: it may have a question to ask first.
                    WindowEvent::CloseRequested => app.run(Action::Quit),
                    WindowEvent::Resized(size) => {
                        if let (Some(width), Some(height)) = (NonZeroU32::new(size.width), NonZeroU32::new(size.height))
                        {
                            view.painter.on_window_resized(ViewportId::ROOT, width, height);
                        }
                    }
                    _ => {}
                }
                // The toolkit keeps copy, cut and paste for the text field that is typed in.
                // With none, they are keys like any other, and reach the commands of the editors.
                view.input.set_clipboard_shortcuts(view.ctx.text_edit_focused());
                let _ = view.input.on_window_event(&view.window, &event);
            }
            if self.seconds.is_some_and(|s| started.elapsed().as_secs_f64() >= s) {
                break;
            }
            next_frame = Instant::now() + FRAME;

            app.tick();
            for view in &mut views {
                let start = Instant::now();
                let input = view.screen.take(view.input.take_egui_input(&view.window));
                let mut output = view.ctx.run_ui(input, |ui| view.screen.draw(ui, &mut app));
                view.input.handle_platform_output(&view.window, output.platform_output);
                let shapes = view.ctx.tessellate(output.shapes, output.pixels_per_point);
                let scale = output.pixels_per_point;
                let waited = view.painter.paint_and_update_textures(
                    ViewportId::ROOT,
                    scale,
                    [0.0; 4],
                    &shapes,
                    &mut output.textures_delta,
                    vec![],
                    &view.window,
                );

                // What the frame cost, without the wait for the monitor to be ready for it.
                let took = start.elapsed().saturating_sub(Duration::from_secs_f32(waited));
                view.screen.frame_ms = took.as_secs_f32() * 1000.0;
                view.frames += 1;
                if view.frames > SETTLED {
                    view.total += took;
                    view.worst = view.worst.max(took);
                }
            }
            let wanted = format!("{} - noot", app.name());
            if wanted != title {
                views.iter().for_each(|view| view.window.set_title(&wanted));
                title = wanted;
            }
        }
        // The windows of plugins go before the window that they can be inside.
        drop(app);

        let windows = views
            .iter()
            .map(|view| WindowReport {
                monitor: view.window.current_monitor().and_then(|m| m.name()).unwrap_or_default(),
                size: view.window.inner_size().into(),
                frames: view.frames,
                mean_ms: view.total.as_secs_f32() * 1000.0 / view.frames.saturating_sub(SETTLED).max(1) as f32,
                worst_ms: view.worst.as_secs_f32() * 1000.0,
            })
            .collect();
        Ok(Report { adapter: format!("{} ({:?})", adapter.name, adapter.backend), windows })
    }
}

#[cfg(test)]
mod tests {
    use super::{NOTE_KEYS, note_key};
    use crate::keys;
    use winit::keyboard::KeyCode::*;

    #[test]
    fn the_bottom_row_of_letters_plays_one_octave_and_the_top_row_the_next() {
        assert_eq!([KeyZ, KeyS, KeyX, KeyD, KeyC].map(note_key), [Some(0), Some(1), Some(2), Some(3), Some(4)]);
        assert_eq!(note_key(KeyM), Some(11), "B");
        assert_eq!(note_key(Comma), note_key(KeyQ), "both are the C above");
        assert_eq!(note_key(KeyU), Some(23));
    }

    #[test]
    fn other_keys_play_nothing() {
        assert_eq!([ArrowDown, Space, KeyA, Digit1, F5].map(note_key), [None; 5]);
    }

    #[test]
    fn a_key_plays_the_note_that_it_writes_into_a_pattern() {
        // The key that sounds is found by its place on the keyboard, the key that is typed
        // by the toolkit's name for it. The two lists must be the same keys in the same order.
        for (code, key) in NOTE_KEYS.iter().zip(keys::NOTE_KEYS) {
            let name = format!("{code:?}");
            assert_eq!(name.trim_start_matches("Key").trim_start_matches("Digit"), key.name());
        }
    }
}
