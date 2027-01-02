//! The whole program on a screen that is not there: a 1920 x 1080 display that is told what
//! the mouse and keys did, and gives back every piece of text that was drawn and where,
//! and every line that was drawn with a corner in it.
//! No window, no graphics card and no sound card are needed.
#![allow(dead_code)]

pub mod fit;

use egui::{Event, Key, Modifiers, MouseWheelUnit, PointerButton, Pos2, RawInput, Rect, Shape, Vec2, pos2, vec2};
use noot_app::{Action, App, Audio, LiveInput, Offline, Selected};
use noot_doc::Id;
use noot_ui::{Screen, theme};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

pub const SCREEN: Vec2 = vec2(1920.0, 1080.0);
pub const CTRL: Modifiers = Modifiers::COMMAND;

pub struct Display {
    pub app: App,
    pub screen: Screen,
    /// How big the window is. It starts as `SCREEN`.
    pub size: Vec2,
    ctx: egui::Context,
    audio: Offline,
    /// The time of the last frame, in seconds. Each frame is a 60th of a second after the last.
    time: f64,
    /// The text of the last frame, each piece with the middle of where it was drawn.
    drawn: Vec<(String, Pos2)>,
    /// The lines of the last frame that have a corner in them: each from its start, corner by
    /// corner, to its end.
    pub curves: Vec<Vec<Pos2>>,
    /// The lines of the last frame that go straight up or down: where each is across the
    /// screen, and where it starts and ends down the screen.
    pub uprights: Vec<(f32, f32, f32)>,
    /// The lines of the last frame that go straight across: how far down the screen each
    /// is, and where it starts and ends across it.
    pub levels: Vec<(f32, f32, f32)>,
    /// The filled shapes of the last frame that have corners, each corner by corner.
    pub filled: Vec<Vec<Pos2>>,
    /// The curved lines of the last frame, as a link between two modules is: where each
    /// starts, the point that it sets off towards, the point that it comes in from, and where
    /// it ends.
    pub bends: Vec<[Pos2; 4]>,
    /// A folder of its own for settings and files.
    pub folder: PathBuf,
}

static COUNT: AtomicU32 = AtomicU32::new(0);

impl Display {
    /// The program as it starts: a new project, shown in the module editor.
    pub fn new() -> Self {
        let audio = Offline::default();
        Self::with(Box::new(audio.clone()), audio)
    }

    /// The program on a sound card of the test's own. `play_on` needs `Display::new`.
    pub fn on(card: Box<dyn Audio>) -> Self {
        Self::with(card, Offline::default())
    }

    fn with(card: Box<dyn Audio>, audio: Offline) -> Self {
        let name = format!("display-{}-{}", std::process::id(), COUNT.fetch_add(1, Relaxed));
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let live = Arc::new(LiveInput::default());
        let mut app = App::new(noot_modules::MODULES.to_vec(), card, folder.join("config"), live);
        app.keep_bench_files_in(folder.join("bench"));
        // A test does not find the Demucs that this computer can have, nor its Stem Fission
        // and the models that Stem Fission has fetched.
        app.demucs_program = folder.join("no-demucs");
        app.fission_program = folder.join("no-stem-fission");
        app.fission_models = folder.join("no-models");
        let ctx = egui::Context::default();
        theme::install_fonts(&ctx);
        let (drawn, curves, uprights, filled, levels) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let screen = Screen::default();
        let size = SCREEN;
        let mut display = Self {
            app,
            screen,
            size,
            ctx,
            audio,
            time: 0.0,
            drawn,
            curves,
            uprights,
            levels,
            filled,
            bends: Vec::new(),
            folder,
        };
        display.settle();
        display
    }

    /// Draws one frame in which these things happened, with these of Ctrl, Shift and Alt held.
    pub fn frame(&mut self, events: Vec<Event>, modifiers: Modifiers) {
        let shapes = self.draw(events, modifiers);
        self.drawn.clear();
        self.curves.clear();
        self.uprights.clear();
        self.levels.clear();
        self.filled.clear();
        self.bends.clear();
        for clipped in &shapes {
            collect_text(&clipped.shape, &mut self.drawn);
            if let Shape::CubicBezier(curve) = &clipped.shape {
                self.bends.push(curve.points);
            }
            if let Shape::Path(path) = &clipped.shape
                && path.closed
                && path.fill != egui::Color32::TRANSPARENT
            {
                self.filled.push(path.points.clone());
            }
            if let Shape::LineSegment { points: [from, to], .. } = &clipped.shape
                && from.x == to.x
            {
                self.uprights.push((from.x, from.y.min(to.y), from.y.max(to.y)));
            }
            if let Shape::LineSegment { points: [from, to], .. } = &clipped.shape
                && from.y == to.y
            {
                self.levels.push((from.y, from.x.min(to.x), from.x.max(to.x)));
            }
            if let Shape::Path(path) = &clipped.shape
                && !path.closed
                && path.points.len() > 2
            {
                self.curves.push(path.points.clone());
            }
        }
    }

    /// Draws one frame, and gives all that was drawn in it.
    fn draw(&mut self, mut events: Vec<Event>, modifiers: Modifiers) -> Vec<egui::epaint::ClippedShape> {
        events.insert(0, Event::ModifiersChanged(modifiers));
        let screen_rect = Some(Rect::from_min_size(Pos2::ZERO, self.size));
        self.time += 1.0 / 60.0;
        let input = RawInput { screen_rect, events, time: Some(self.time), ..Default::default() };
        let input = self.screen.take(input);
        self.app.tick();
        let (screen, app) = (&mut self.screen, &mut self.app);
        let mut output = self.ctx.run_ui(input, |ui| screen.draw(ui, app));
        // Nothing is painted here, so the fonts and textures the frame asked for are let go.
        output.textures_delta.clear();
        output.shapes
    }

    /// The text of the screen that does not fit, a line for each: "over each other", "partly
    /// covered", "cut off at a side" and "shortened", each with the text and where it is.
    pub fn misfits(&mut self) -> Vec<String> {
        let shapes = self.draw(Vec::new(), Modifiers::NONE);
        fit::misfits(&shapes, Rect::from_min_size(Pos2::ZERO, self.size))
    }

    /// The pairs of texts on the screen that lie over each other.
    pub fn over_each_other(&mut self) -> Vec<String> {
        self.misfits().into_iter().filter(|line| line.starts_with("over each other")).collect()
    }

    /// Writes a wav file of two seconds into the folder of the session: a second of silence,
    /// and then a second of a loud wave.
    pub fn quiet_then_loud(&self, name: &str) -> PathBuf {
        let path = self.folder.join(name);
        let spec = hound::WavSpec {
            channels: 1,
            sample_rate: 48_000,
            bits_per_sample: 32,
            sample_format: hound::SampleFormat::Float,
        };
        let mut wav = hound::WavWriter::create(&path, spec).unwrap();
        let loud = |frame: usize| if frame % 96 < 48 { 0.8 } else { -0.8 };
        (0..96_000).for_each(|frame| wav.write_sample(if frame < 48_000 { 0.0 } else { loud(frame) }).unwrap());
        wav.finalize().unwrap();
        path
    }

    /// The lines that are drawn straight up and down in a part of the screen, from left to
    /// right: the wave of a long file is one for each point across. Each is how far across
    /// it is, and how tall.
    pub fn uprights_in(&self, part: Rect) -> Vec<(f32, f32)> {
        let inside = |(x, top, bottom): &&(f32, f32, f32)| part.contains(pos2(*x, (top + bottom) / 2.0));
        let mut lines: Vec<(f32, f32)> =
            self.uprights.iter().filter(inside).map(|(x, top, bottom)| (*x, bottom - top)).collect();
        lines.sort_by(|a, b| a.0.total_cmp(&b.0));
        lines
    }

    /// Draws until what the last thing changed is on the screen.
    pub fn settle(&mut self) {
        (0..3).for_each(|_| self.frame(Vec::new(), Modifiers::NONE));
    }

    /// Does something to the program directly, and shows the result.
    pub fn run(&mut self, action: Action) {
        self.app.run(action);
        self.settle();
    }

    /// Lets the song play on for this many frames of sound.
    pub fn play_on(&mut self, frames: usize) {
        self.app.tick();
        self.audio.render(frames);
        self.settle();
    }

    /// Lets this sound come in from the sound card, on both sides, while the song plays on.
    pub fn hear(&mut self, sound_in: &[f32]) {
        for part in sound_in.chunks(1024) {
            self.app.tick();
            let both: Vec<f32> = part.iter().flat_map(|x| [*x; 2]).collect();
            self.audio.with(&both);
        }
        self.settle();
    }

    /// How big the whole program is drawn: 1.25 for 125 %.
    pub fn zoom(&self) -> f32 {
        self.ctx.zoom_factor()
    }

    /// Rests the pointer at a place for a second, as long as a tooltip takes to come up.
    pub fn rest_on(&mut self, at: Pos2) {
        self.frame(vec![Event::PointerMoved(at)], Modifiers::NONE);
        (0..60).for_each(|_| self.frame(Vec::new(), Modifiers::NONE));
    }

    pub fn shows(&self, text: &str) -> bool {
        self.drawn.iter().any(|(drawn, _)| drawn == text)
    }

    pub fn count(&self, text: &str) -> usize {
        self.drawn.iter().filter(|(drawn, _)| drawn == text).count()
    }

    /// Where each copy of this text was drawn, from left to right.
    pub fn all(&self, text: &str) -> Vec<Pos2> {
        let mut places: Vec<Pos2> = self.drawn.iter().filter(|(drawn, _)| drawn == text).map(|(_, at)| *at).collect();
        places.sort_by(|a, b| a.x.total_cmp(&b.x));
        places
    }

    /// The middle of this text on the screen: of the copy nearest the top, if there are several.
    pub fn find(&self, text: &str) -> Pos2 {
        let topmost = self.all(text).into_iter().min_by(|a, b| a.y.total_cmp(&b.y));
        topmost.unwrap_or_else(|| panic!("\"{text}\" is not on the screen"))
    }

    /// The text on the screen that starts with this, and the middle of where it is.
    pub fn starting(&self, start: &str) -> (String, Pos2) {
        let found = self.drawn.iter().find(|(drawn, _)| drawn.starts_with(start));
        found.cloned().unwrap_or_else(|| panic!("nothing on the screen starts with \"{start}\""))
    }

    /// Every text on the screen that has this in it.
    pub fn containing(&self, part: &str) -> Vec<String> {
        self.drawn.iter().filter(|(drawn, _)| drawn.contains(part)).map(|(drawn, _)| drawn.clone()).collect()
    }

    /// The copy of `text` that is on the same line as `label` and nearest to its right:
    /// the "+" of a setting, found by the setting's name.
    pub fn beside(&self, label: &str, text: &str) -> Pos2 {
        let label_at = self.find(label);
        let on_the_line = self.all(text).into_iter().filter(|at| (at.y - label_at.y).abs() < 10.0 && at.x > label_at.x);
        on_the_line.min_by(|a, b| a.x.total_cmp(&b.x)).unwrap_or_else(|| panic!("no \"{text}\" beside \"{label}\""))
    }

    pub fn press(&mut self, key: Key) {
        self.press_with(Modifiers::NONE, key);
    }

    pub fn press_with(&mut self, modifiers: Modifiers, key: Key) {
        let event = |pressed| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers };
        self.frame(vec![event(true)], modifiers);
        self.frame(vec![event(false)], Modifiers::NONE);
        self.settle();
    }

    /// Pastes this text from the clipboard.
    pub fn paste(&mut self, text: &str) {
        self.frame(vec![Event::Paste(text.into())], Modifiers::NONE);
        self.settle();
    }

    /// Types this text on the keyboard.
    pub fn type_text(&mut self, text: &str) {
        self.frame(vec![Event::Text(text.into())], Modifiers::NONE);
    }

    fn button(at: Pos2, pressed: bool) -> Event {
        Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }
    }

    /// One click, and then a pause, so that the next click is not taken with it for a double click.
    pub fn click(&mut self, at: Pos2) {
        self.frame(vec![Event::PointerMoved(at)], Modifiers::NONE);
        self.frame(vec![Self::button(at, true)], Modifiers::NONE);
        self.frame(vec![Self::button(at, false)], Modifiers::NONE);
        self.settle();
        self.time += 1.0;
    }

    /// A click with a key held: Shift, to pick one more.
    pub fn click_with(&mut self, modifiers: Modifiers, at: Pos2) {
        let button = |pressed| Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers };
        self.frame(vec![Event::PointerMoved(at)], modifiers);
        self.frame(vec![button(true)], modifiers);
        self.frame(vec![button(false)], modifiers);
        self.settle();
        self.time += 1.0;
    }

    /// Turns the mouse wheel over a place, to bring what is `down` points further down a
    /// page into view.
    pub fn scroll(&mut self, at: Pos2, down: f32) {
        let wheel = Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: vec2(0.0, -down),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: Modifiers::NONE,
        };
        self.frame(vec![Event::PointerMoved(at), wheel], Modifiers::NONE);
        (0..30).for_each(|_| self.settle());
    }

    /// Turns the settings page until this heading is near the top of it.
    pub fn turn_to(&mut self, heading: &str) {
        let below = self.find(heading).y - 120.0;
        self.scroll(pos2(900.0, 500.0), below);
    }

    /// A click of the other mouse button: the one that opens a menu.
    pub fn right_click(&mut self, at: Pos2) {
        let button = |pressed| Event::PointerButton {
            pos: at,
            button: PointerButton::Secondary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        self.frame(vec![Event::PointerMoved(at)], Modifiers::NONE);
        self.frame(vec![button(true)], Modifiers::NONE);
        self.frame(vec![button(false)], Modifiers::NONE);
        self.settle();
        self.time += 1.0;
    }

    /// Two clicks, as a hand makes them: a few frames go by between the first and the second.
    pub fn double_click(&mut self, at: Pos2) {
        self.frame(vec![Event::PointerMoved(at)], Modifiers::NONE);
        for _ in 0..2 {
            self.frame(vec![Self::button(at, true)], Modifiers::NONE);
            self.frame(vec![Self::button(at, false)], Modifiers::NONE);
            self.settle();
        }
        self.time += 1.0;
    }

    /// Clicks the middle of this text.
    pub fn click_on(&mut self, text: &str) {
        self.click(self.find(text));
    }

    /// Presses the mouse button at one place, moves in two steps to another and lets go.
    pub fn drag(&mut self, from: Pos2, to: Pos2) {
        self.frame(vec![Event::PointerMoved(from)], Modifiers::NONE);
        self.frame(vec![Self::button(from, true)], Modifiers::NONE);
        self.frame(vec![Event::PointerMoved(from + (to - from) / 2.0)], Modifiers::NONE);
        self.frame(vec![Event::PointerMoved(to)], Modifiers::NONE);
        self.frame(vec![Self::button(to, false)], Modifiers::NONE);
        self.settle();
    }

    /// Presses the mouse button at one place, moves to another and holds it there, still
    /// pressed, for this many frames: 60 are a second.
    pub fn drag_and_hold(&mut self, from: Pos2, to: Pos2, frames: usize) {
        self.frame(vec![Event::PointerMoved(from)], Modifiers::NONE);
        self.frame(vec![Self::button(from, true)], Modifiers::NONE);
        self.frame(vec![Event::PointerMoved(from + (to - from) / 2.0)], Modifiers::NONE);
        self.frame(vec![Event::PointerMoved(to)], Modifiers::NONE);
        (0..frames).for_each(|_| self.frame(Vec::new(), Modifiers::NONE));
    }

    /// Lets go of the mouse button at a place.
    pub fn let_go(&mut self, at: Pos2) {
        self.frame(vec![Self::button(at, false)], Modifiers::NONE);
        self.settle();
    }

    /// Adds a module of this kind at a place on the floor, and returns it. It is left selected.
    pub fn add(&mut self, kind: &str, at: [f32; 2]) -> Id {
        self.run(Action::AddModule { kind: kind.into(), pos: at });
        match self.app.view.selected {
            Selected::Module(id) => id,
            _ => panic!("no {kind} was added: {}", self.app.status),
        }
    }

    /// The module the project starts with.
    pub fn main_out(&self) -> Id {
        self.app.doc().modules.iter().find(|m| m.kind == noot_app::OUT).unwrap().id
    }

    /// Where a module's box is on the floor.
    pub fn place_of(&self, module: Id) -> Pos2 {
        let [x, y] = self.app.doc().module(module).unwrap().pos;
        pos2(x, y)
    }
}

/// Writes a shell script that can be run at once. A shell writes it, so that the test never
/// has the file open to write. With the file open here, a test that starts a program at the
/// same moment takes the open file along for a moment, and the script is then "busy".
#[cfg(unix)]
pub fn script(path: &Path, text: &str) {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let write = "cat > \"$0\" && chmod 755 \"$0\"";
    let mut shell = Command::new("sh").args(["-c", write]).arg(path).stdin(Stdio::piped()).spawn().unwrap();
    shell.stdin.take().unwrap().write_all(text.as_bytes()).unwrap();
    assert!(shell.wait().unwrap().success());
}

/// Adds a module with its settings as its descriptor starts them, and a knob for the first
/// three on its box.
pub fn module(edit: &mut noot_doc::Edit, kind: &str, name: &str, at: [f32; 2]) -> Id {
    let d = noot_modules::MODULES.iter().map(|m| m.descriptor).find(|d| d.id.as_str() == kind).unwrap();
    let params = d.params.as_slice().iter().map(|p| p.default).collect();
    let id = edit.add_module(kind, name, params, d.sample_slots as usize, at);
    edit.change_module(id, |m| m.small = vec![0, 1, 2]).unwrap();
    id
}

fn collect_text(shape: &Shape, texts: &mut Vec<(String, Pos2)>) {
    match shape {
        Shape::Text(text) => texts.push((text.galley.text().to_owned(), text.visual_bounding_rect().center())),
        Shape::Vec(shapes) => shapes.iter().for_each(|s| collect_text(s, texts)),
        _ => {}
    }
}
