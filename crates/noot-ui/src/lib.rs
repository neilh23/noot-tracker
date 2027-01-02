//! Windows, drawing and input. This crate decides nothing: it draws the project and the
//! session as `noot-app` holds them, and turns what the user does into its actions.

use egui::{Align2, Color32, Id, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, UiBuilder, pos2, vec2};
use noot_app::{Action, App, COMMANDS, HelpSize, Purpose, Tab};
use noot_core::{TICKS_PER_BEAT, Tick};
use theme::{BODY, CAPS, DARK, LIGHT, MONO, STRONG, Surfaces, Theme, text};

pub use egui;

pub mod browser;
pub mod desk;
mod dialogs;
pub mod graph;
mod help;
pub mod helper;
mod history;
pub mod keys;
pub mod launcher;
mod letters;
pub mod lines;
mod loader;
pub mod logo;
pub mod mixer;
pub mod offscreen;
mod parts;
pub mod progressions;
pub mod sample;
mod search;
mod settings;
mod split;
mod start;
pub mod theme;
pub mod timeline;
pub mod tracker;
mod visual;
mod voice;
pub mod window;

/// What one window keeps between frames. None of it belongs to the project or the session.
#[derive(Default)]
pub struct Screen {
    /// How long the last frame took to draw, for the status bar.
    pub frame_ms: f32,
    surfaces: Option<Surfaces>,
    /// The look the toolkit was last set up for: dark, heavier text, and the size in percent.
    styled: Option<(bool, bool, u32)>,
    /// The text field that is being typed into, and what is in it so far.
    editing: Option<(Id, String)>,
    /// What came in after a mouse button went down and up in one frame: for the next frame.
    later: Vec<egui::Event>,
    pub graph: graph::State,
    pub timeline: timeline::State,
    /// The project the views were fitted to, as `App::session` counts them.
    session: u64,
    /// The name typed into the file list.
    file_name: String,
    /// What is typed into the search of the key picker.
    scale_search: String,
    start: start::State,
    history: history::State,
    search: search::State,
    /// The command whose new key the settings page is waiting for.
    capture: Option<&'static str>,
    /// The status line as it last was, and when it came to be that.
    said: (String, f64),
    /// When full-screen editing was switched on.
    full_since: Option<f64>,
    /// A text field had the keyboard when the last frame was drawn.
    typed: bool,
}

const TOP: f32 = 40.0;
const TRANSPORT: f32 = 52.0;
const TOOLS: f32 = 44.0;
const HELP: f32 = 30.0;
/// The help area at its bigger size.
const HELP_PANEL: f32 = 190.0;
/// How wide a column of keys is in the help area at its bigger size, and how tall a row.
const HELP_COLUMN: f32 = 236.0;
const HELP_ROW: f32 = 22.0;
const STATUS: f32 = 26.0;
/// How long a message stays on the screen in full-screen editing, in seconds.
const SHOWN_FOR: f64 = 4.0;

impl Screen {
    /// Draws the whole window and acts on what the user did since the last frame.
    /// Takes what came in for a frame, before it is drawn. A mouse button that goes down and
    /// up in the same frame, as with a tap on a touchpad, goes up in the next one. A text
    /// field then gives what was typed in it before the click changes what is shown.
    pub fn take(&mut self, mut input: egui::RawInput) -> egui::RawInput {
        let mut events = std::mem::take(&mut self.later);
        events.append(&mut input.events);
        let button = |event: &egui::Event, down: bool| matches!(event, egui::Event::PointerButton { pressed, .. } if *pressed == down);
        if let Some(down) = events.iter().position(|event| button(event, true))
            && let Some(up) = events[down..].iter().position(|event| button(event, false))
        {
            self.later = events.split_off(down + up);
        }
        input.events = events;
        input
    }

    pub fn draw(&mut self, ui: &mut Ui, app: &mut App) {
        if !self.later.is_empty() {
            ui.ctx().request_repaint();
        }
        let ctx = ui.ctx().clone();
        let (dark, heavier) = (app.settings().dark, app.settings().heavier_text);
        let theme = if dark { &DARK } else { &LIGHT };
        let look = (dark, heavier, (app.scale() * 100.0).round() as u32);
        if self.styled != Some(look) {
            theme::apply(&ctx, theme, dark);
            if heavier != self.styled.is_some_and(|(_, heavier, _)| heavier) {
                theme::set_weight(&ctx, heavier);
            }
            ctx.set_zoom_factor(app.scale());
            // A text field is left when the mouse button goes down somewhere else, and gives
            // what was typed in it then. The click that follows may change what is shown.
            ctx.options_mut(|options| {
                options.input_options.surrender_focus_on = egui::SurrenderFocusOn::Presses;
            });
            self.styled = Some(look);
        }
        if self.session != app.session() {
            (self.session, self.graph, self.timeline) = (app.session(), Default::default(), Default::default());
        }
        let typing = ctx.text_edit_focused();
        // Esc gives up a text field, and the toolkit has taken the keyboard from the field
        // before this frame is drawn. That Esc is not a command as well.
        let gave_up = self.typed && !typing && ui.input(|i| i.key_pressed(egui::Key::Escape));
        let asking = app.dialog.is_some()
            || app.picker.is_some()
            || app.render.open
            || app.key_picker.is_some()
            || app.render_progress().is_some()
            || app.view.start.is_some()
            || app.view.history.open
            || app.view.searching
            || app.view.help_page.is_some();
        // Nothing can be drawn over the window of a plugin that is inside this one.
        #[cfg(windows)]
        noot_io::hide_docked_windows(asking || app.view.adding || egui::Popup::is_any_open(&ctx));
        // The settings page takes the next key for a command that is being given one.
        if app.view.tab != Tab::Settings {
            self.capture = None;
        }
        let capturing = self.capture.is_some();
        app.live().set_enabled(!typing && !asking && !capturing);
        if !typing && !asking && !capturing && !gave_up {
            hold_keyboard(ui);
            keys::handle(ui, app);
        }
        let now = ui.input(|i| i.time);
        if self.said.0 != app.status {
            self.said = (app.status.clone(), now);
        }
        // In performance mode the window has the transport and the controllers, and no more.
        let performing = app.view.performing && app.view.tab == Tab::Controllers;
        // In full-screen editing the editor has the whole window.
        let full = app.view.full_screen && !performing;
        self.full_since = if full { self.full_since.or(Some(now)) } else { None };
        let bar = |height: f32| if full || performing { 0.0 } else { height };
        let kept = |height: f32| if full { 0.0 } else { height };
        let help_size = app.settings().help;
        let help_height = bar(match help_size {
            HelpSize::Hidden => 0.0,
            HelpSize::Strip => HELP,
            HelpSize::Panel => help_panel_height(app, ui.max_rect().width()),
        });

        let all = ui.max_rect();
        let mut y = all.top();
        let mut band = |height: f32| {
            y += height;
            Rect::from_min_max(pos2(all.left(), y - height), pos2(all.right(), y))
        };
        let (top, transport, tools) = (band(bar(TOP)), band(kept(TRANSPORT)), band(kept(TOOLS)));
        let status = all.with_min_y(all.bottom() - bar(STATUS));
        let help = Rect::from_min_max(pos2(all.left(), status.top() - help_height), status.right_top());
        // The browser takes the left of every tab, from the transport down to the help.
        // Whether it is there is settled here: a click later in the frame shows it in the next.
        let browsing = app.browser.shown && !full && !performing;
        let beside = if browsing { browser::WIDTH } else { 0.0 };
        let side = Rect::from_min_max(tools.left_top(), pos2(tools.left() + beside, help.top()));
        let tools = tools.with_min_x(side.right());
        let body = Rect::from_min_max(tools.left_bottom(), help.right_top());
        let surfaces = self.surfaces.take().unwrap_or_else(|| Surfaces::new(&ctx));

        let free = graph::free_place(app, &self.graph, body);
        ui.add_enabled_ui(!asking, |ui| {
            if !full {
                if !performing {
                    top_bar(ui, app, theme, &surfaces, top);
                }
                transport_bar(ui, app, theme, &surfaces, transport);
                ui.painter().rect_filled(tools, 0.0, theme.m[1]);
                ui.painter().hline(tools.x_range(), tools.bottom() - 0.5, Stroke::new(1.0, theme.m[4]));
                match app.view.tab {
                    Tab::Controllers if performing => desk::performance_tools(ui, app, theme, tools),
                    Tab::Modules => graph::tools(ui, app, theme, tools),
                    Tab::Sample => sample::tools(ui, app, theme, tools),
                    Tab::Pattern => tracker::tools(ui, app, theme, tools),
                    Tab::Song => timeline::tools(ui, app, theme, tools, &mut self.timeline),
                    Tab::Letters => letters::tools(ui, app, theme, tools),
                    Tab::Controllers => desk::tools(ui, app, theme, tools),
                    Tab::Settings => {
                        heading(ui, theme, tools, "Settings");
                    }
                }
            }
            ui.scope_builder(UiBuilder::new().max_rect(body), |ui| {
                ui.set_clip_rect(body);
                match app.view.tab {
                    Tab::Sample => sample::show(ui, app, theme, &mut self.editing),
                    Tab::Modules if app.view.mixer => mixer::show(ui, app, theme),
                    Tab::Modules => graph::show(ui, app, theme, &surfaces, &mut self.graph, &mut self.editing),
                    Tab::Pattern => tracker::show(ui, app, theme, &mut self.editing),
                    Tab::Song => timeline::show(ui, app, theme, &mut self.timeline, &mut self.editing),
                    Tab::Letters => letters::show(ui, app, theme, &mut self.editing),
                    Tab::Controllers if performing => desk::perform(ui, app, theme),
                    Tab::Controllers => desk::show(ui, app, theme, &mut self.editing),
                    Tab::Settings => settings::show(ui, app, theme, &mut self.capture, &mut self.editing),
                }
            });
            if browsing {
                browser::show(ui, app, theme, side, &mut self.editing, [free.x, free.y]);
            }
            match help_size {
                _ if full => full_screen_notes(ui, app, theme, body, now, self.full_since, &self.said),
                _ if performing => {}
                HelpSize::Hidden => {}
                HelpSize::Strip => help_strip(ui, app, theme, help),
                HelpSize::Panel => help_panel(ui, app, theme, help),
            }
            if !full && !performing {
                status_bar(ui, app, theme, status, self.frame_ms);
            }
        });
        // A question or the file list goes in front of the start screen.
        start::show(&ctx, app, theme, &mut self.start);
        history::show(&ctx, app, theme, &mut self.history);
        search::show(&ctx, app, theme, &mut self.search, [free.x, free.y]);
        help::show(&ctx, app, theme);
        dialogs::show(&ctx, app, theme, &mut self.file_name, &mut self.scale_search);
        self.surfaces = Some(surfaces);
        self.typed = ctx.text_edit_focused();
    }
}

/// Tab, Space and the arrow keys are commands here. The toolkit would use them to move the
/// keyboard from one control to the next and to press the one that has it. So while no text
/// field has the keyboard, a control that is nowhere on the screen has it, and keeps those
/// keys from the toolkit.
fn hold_keyboard(ui: &Ui) {
    let id = Id::unique("keyboard");
    ui.interact(Rect::NOTHING, id, Sense::focusable_noninteractive());
    let keep = egui::EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: true };
    ui.memory_mut(|m| {
        if !m.has_focus(id) {
            m.request_focus(id);
        }
        m.set_focus_lock_filter(id, keep);
    });
}

/// A part of the window whose contents are `height` tall and scroll when they do not fit.
/// `draw` is given the top left corner the contents start at.
pub(crate) fn scrolled(ui: &mut Ui, rect: Rect, id: &str, height: f32, draw: impl FnOnce(&mut Ui, Pos2)) {
    ui.scope_builder(UiBuilder::new().max_rect(rect), |ui| {
        ui.set_clip_rect(rect);
        egui::ScrollArea::vertical().id_salt(id).auto_shrink(false).show(ui, |ui| {
            let (contents, _) = ui.allocate_exact_size(vec2(rect.width(), height), Sense::hover());
            draw(ui, contents.min);
        });
    });
}

/// The name of the editor at the left of the tools row. Returns where it ends.
pub(crate) fn heading(ui: &Ui, theme: &Theme, tools: Rect, name: &str) -> f32 {
    let at = tools.left_center() + vec2(10.0, 0.0);
    text(ui.painter(), at, Align2::LEFT_CENTER, name, STRONG.size(14.0), theme.ink[0]).right()
}

fn top_bar(ui: &Ui, app: &mut App, theme: &Theme, surfaces: &Surfaces, top: Rect) {
    let painter = ui.painter();
    let border = Stroke::new(1.0, theme.m[4]);
    surfaces.metal(painter, top, theme);
    painter.hline(top.x_range(), top.bottom() - 0.5, border);
    let mark = Rect::from_min_size(top.left_center() + vec2(10.0, -12.0), vec2(24.0, 24.0));
    logo::paint(painter, mark);
    let brand = theme::Type { weight: 600.0, ..BODY.size(14.0) };
    let title =
        text(painter, pos2(mark.right() + 8.0, top.center().y), Align2::LEFT_CENTER, "noot", brand, theme.ink[0]);
    // A click on the mark or the name says which version this is.
    let about = ui.interact(mark.union(title), Id::unique("about"), Sense::click());
    if tip(app, about, &Action::About).clicked() {
        app.run(Action::About);
    }
    painter.vline(title.right() + 14.0, top.y_range().shrink(9.0), border);
    let name = pos2(title.right() + 28.0, top.center().y);
    let name = text(painter, name, Align2::LEFT_CENTER, &app.name(), STRONG, theme.ink[0]);
    if app.dirty() {
        // A dot here, and "Not saved" in words in the status bar.
        painter.circle_filled(pos2(name.right() + 9.0, top.center().y), 3.5, theme.accent);
    }

    let mut x = name.right() + 28.0;
    let file = [
        ("New", Action::New),
        ("Open", Action::Browse(Purpose::Open)),
        ("Save", Action::Save),
        ("Save as", Action::Browse(Purpose::SaveAs)),
        ("Render", Action::ShowRender),
        ("Undo", Action::Undo),
        ("Redo", Action::Redo),
        ("History", Action::ShowHistory(true)),
        ("Browser", Action::ToggleBrowser),
    ];
    let tabs = [
        (Tab::Modules, "Modules"),
        (Tab::Pattern, "Pattern"),
        (Tab::Song, "Song"),
        (Tab::Sample, "Sample"),
        (Tab::Letters, "Letters"),
        (Tab::Controllers, "Controllers"),
        (Tab::Settings, "Settings"),
    ];
    let names = tabs.map(|(_, name)| name);
    let tabs_wide = theme::segmented_width(painter, &names);
    // A narrow window does not have room for the whole bar. The tabs are always whole. The
    // file buttons give way from the right: each has a key, and the search has them all.
    let wide = |label: &str| theme::width(painter, label, BODY) + 18.0;
    let mut shown = file.len();
    while shown > 0
        && x + file[..shown].iter().map(|(label, _)| wide(label)).sum::<f32>() + 20.0 + tabs_wide > top.right() - 8.0
    {
        shown -= 1;
    }
    for (label, action) in file.into_iter().take(shown) {
        let rect = Rect::from_min_size(pos2(x, top.top() + 8.0), vec2(wide(label) - 2.0, 24.0));
        if tip(app, theme::flat_button(ui, Id::unique(("top", label)), rect, label, theme), &action).clicked() {
            app.run(action);
        }
        x = rect.right() + 2.0;
    }

    let chosen = tabs.iter().position(|(tab, _)| *tab == app.view.tab).unwrap_or(0);
    let at = pos2((top.center().x - tabs_wide / 2.0).max(x + 20.0), top.top() + 7.0);
    if let Some(tab) = theme::segmented(ui, at, &names, chosen, theme) {
        app.run(Action::ShowTab(tabs[tab].0));
    }
    // The Settings tab has this choice too, so it is left out where the tabs need its place.
    let look = pos2(top.right() - 112.0, top.top() + 7.0);
    if at.x + tabs_wide + 8.0 <= look.x
        && let Some(look) = theme::segmented(ui, look, &["Light", "Dark"], app.settings().dark as usize, theme)
    {
        app.run(Action::SetDark(look == 1));
    }
}

/// The bar, beat and row the song is at, counted from 1, for a pattern of this shape.
pub fn place(position: Tick, rows_per_beat: u32, (beats, unit): (u32, u32)) -> String {
    let rows_per_beat = rows_per_beat.max(1) as Tick;
    let row = position.div_euclid(TICKS_PER_BEAT / rows_per_beat);
    let rows_per_bar = (rows_per_beat * beats as Tick * 4 / unit.max(1) as Tick).max(1);
    let in_bar = row.rem_euclid(rows_per_bar);
    format!("{}.{}.{}", row.div_euclid(rows_per_bar) + 1, in_bar / rows_per_beat + 1, in_bar % rows_per_beat + 1)
}

fn transport_bar(ui: &Ui, app: &mut App, theme: &Theme, surfaces: &Surfaces, bar: Rect) {
    let painter = ui.painter();
    surfaces.metal(painter, bar, theme);
    painter.hline(bar.x_range(), bar.bottom() - 0.5, Stroke::new(1.0, theme.m[4]));

    let play = Rect::from_min_size(bar.left_center() + vec2(12.0, -16.0), vec2(36.0, 32.0));
    let button = theme::button(ui, Id::unique("play"), play, "", app.playing(), theme);
    if tip(app, button, &Action::TogglePlay).clicked() {
        app.run(Action::Play);
    }
    let point = play.center() + vec2(5.0, 0.0);
    let green = Color32::from_rgb(0x2e, 0x9a, 0x57);
    let triangle = vec![point - vec2(9.0, 6.0), point, point - vec2(9.0, -6.0)];
    painter.add(egui::Shape::convex_polygon(triangle, green, Stroke::NONE));
    let stop = play.translate(vec2(40.0, 0.0));
    if theme::button(ui, Id::unique("stop"), stop, "", false, theme).clicked() {
        app.run(Action::Stop);
    }
    painter.rect_filled(Rect::from_center_size(stop.center(), vec2(11.0, 11.0)), 1.0, theme.ink[1]);
    // Record: its light is full while notes, or the moves of controllers, are being kept.
    let record = stop.translate(vec2(40.0, 0.0));
    let on = if app.view.song_mode { app.view.record } else { app.recording_notes() };
    let button = theme::button(ui, Id::unique("record"), record, "", on, theme);
    if tip(app, button, &Action::Record).clicked() {
        // With Shift the song starts at the start of the loop, or at its own start.
        let from_the_start = ui.input(|i| i.modifiers.shift);
        app.run(if from_the_start { Action::RecordFromStart } else { Action::Record });
    }
    match app.recording_notes() || app.recording() {
        true => painter.circle_filled(record.center(), 6.5, theme.rec),
        false => painter.circle_stroke(record.center(), 6.0, Stroke::new(2.0, theme.rec)),
    };

    // Play plays the song or the patterns: the display shows the one it would play.
    let modes = pos2(record.right() + 12.0, bar.center().y - 13.0);
    if let Some(mode) = theme::segmented(ui, modes, &["Pattern", "Song"], app.view.song_mode as usize, theme) {
        app.run(Action::SetSongMode(mode == 1));
    }
    let doc = app.doc();
    // The key and the chord where the song is, or where it would start from.
    let key = ("KEY", app.key_now().map_or("-".to_string(), |key| key.short_name()));
    let chord = ("CHORD NOW", app.chord_now().map_or("-".to_string(), |chord| chord.name(app.key_now())));
    // An outside clock that is followed sets the tempo in place of the project.
    let tempo = |own: f64| match app.clock_tempo() {
        Some(tempo) => ("CLOCK IN", format!("{tempo:.1}")),
        None => ("TEMPO", format!("{own:.2}")),
    };
    let fields = if app.view.song_mode {
        // Where the song is, or where it would start from.
        let at = app.song_position().unwrap_or(app.view.song_cursor);
        let (signature, seconds) = (doc.bar_at(at).time_signature, app.seconds_at(at));
        [
            ("BAR . BEAT", timeline::place(doc, at)),
            ("TIME", format!("{}:{:04.1}", (seconds / 60.0) as u32, seconds % 60.0)),
            tempo(doc.tempo_at(at)),
            ("SIG", format!("{}/{}", signature.0, signature.1)),
            key,
            chord,
        ]
    } else {
        let (rows_per_beat, signature) = app.pattern().map_or((4, (4, 4)), |p| (p.rows_per_beat, p.time_signature));
        // In a count-in, before the patterns start, the bar is bar 0.
        let seconds = app.position().max(0) as f64 / TICKS_PER_BEAT as f64 * 60.0 / doc.tempo;
        // The bars, beats and rows are those of the pattern: where it is fitted to the song,
        // one of its beats is not a beat of the song.
        let (own, song) = app.pattern().and_then(|p| p.fit).unwrap_or((1, 1));
        let in_the_pattern = app.position() * own.max(1) as Tick / song.max(1) as Tick;
        [
            ("BAR . BEAT . ROW", place(in_the_pattern, rows_per_beat, signature)),
            ("TIME", format!("{}:{:04.1}", (seconds / 60.0) as u32, seconds % 60.0)),
            tempo(doc.tempo),
            ("SIG", format!("{}/{}", signature.0, signature.1)),
            key,
            chord,
        ]
    };
    let tempo = doc.tempo;
    let left = modes.x + theme::segmented_width(painter, &["Pattern", "Song"]) + 12.0;
    let shown = lcd(painter, pos2(left, bar.center().y - 19.0), &fields, theme);
    // The tempo is dragged up and down, or stepped with the buttons beside the display.
    let drag = ui.interact(shown[2], Id::unique("tempo"), Sense::drag());
    if drag.dragged() || drag.drag_stopped() {
        app.run(Action::SetTempo { tempo: tempo - drag.drag_delta().y as f64 * 0.25, done: drag.drag_stopped() });
    }
    let at = pos2(shown[5].right() + 12.0, bar.center().y - 12.0);
    let step = theme::stepper(ui, Id::unique("tempo steps"), at, "BPM", theme);
    if step != 0 {
        app.run(Action::SetTempo { tempo: (tempo + step as f64).round(), done: true });
    }
    let tap = Rect::from_min_size(at + vec2(theme::STEPPER + 12.0, 0.0), vec2(44.0, 24.0));
    if tip(app, theme::button(ui, Id::unique("tap"), tap, "Tap", false, theme), &Action::TapTempo).clicked() {
        app.run(Action::TapTempo);
    }
    let click = Rect::from_min_size(tap.right_top() + vec2(4.0, 0.0), vec2(52.0, 24.0));
    let button = theme::button(ui, Id::unique("click"), click, "Click", app.metronome(), theme);
    if tip(app, button, &Action::ToggleMetronome).clicked() {
        app.run(Action::ToggleMetronome);
    }
    let capture = Rect::from_min_size(click.right_top() + vec2(4.0, 0.0), vec2(68.0, 24.0));
    let button = theme::button(ui, Id::unique("capture"), capture, "Capture", false, theme);
    if tip(app, button, &Action::Capture).clicked() {
        app.run(Action::Capture);
    }
    let click = capture;

    // For the stage: where there is no room for them, they have their keys.
    let panic = Rect::from_min_size(pos2(bar.right() - 290.0 - 58.0, click.top()), vec2(58.0, 24.0));
    let lock = panic.translate(vec2(-58.0, 0.0)).with_max_x(panic.left() - 4.0);
    let room = lock.left() > click.right() + 10.0;
    if room {
        if tip(app, theme::button(ui, Id::unique("panic"), panic, "Panic", false, theme), &Action::Panic).clicked() {
            app.run(Action::Panic);
        }
        let button = theme::button(ui, Id::unique("lock"), lock, "Lock", app.locked(), theme);
        if tip(app, button, &Action::ToggleLock).clicked() {
            app.run(Action::ToggleLock);
        }
    }

    // Which module the note keys play, and in which octave: as far as there is room.
    let right = if room { lock.left() - 10.0 } else { bar.right() - 290.0 };
    let keys = Rect::from_min_max(click.right_top() + vec2(14.0, -2.0), pos2(right, click.bottom() + 2.0));
    if keys.width() > 60.0 {
        let response = ui.interact(keys, Id::unique("keys play"), Sense::click());
        if response.hovered() {
            painter.rect_filled(keys.expand2(vec2(6.0, 3.0)), 4.0, theme.m[2]);
        }
        split::menu(app, theme, &response);
        let painter = painter.with_clip_rect(keys);
        let plays = app.keys_play_name().unwrap_or("nothing".into());
        text(&painter, keys.left_top(), Align2::LEFT_TOP, "KEYS PLAY", CAPS.size(9.0), theme.ink[1]);
        let octave = format!(", octave {}", app.view.octave);
        let (words, left) = (format!("{plays}{octave}"), Align2::LEFT_BOTTOM);
        if theme::width(&painter, &words, BODY) <= keys.width() {
            text(&painter, keys.left_bottom(), left, &words, BODY, theme.ink[0]);
        } else {
            // A long name ends before the octave, which is kept.
            let room = keys.width() - theme::width(&painter, &octave, BODY);
            theme::text_within(&painter, keys.left_bottom(), left, &plays, BODY, theme.ink[0], room, 1);
            text(&painter, keys.left_bottom() + vec2(room, 0.0), left, &octave, BODY, theme.ink[0]);
        }
    }

    let audio = app.audio_state();
    let out = app.doc().modules.iter().find(|m| m.kind == noot_app::OUT).map_or(0.0, |m| app.meter(m.id).peak);
    let meters = [("CPU", audio.load, format!("{:.0}%", audio.load * 100.0)), ("MAIN OUT", out, decibels(out))];
    let mut x = bar.right() - 12.0;
    for (label, share, value) in meters.into_iter().rev() {
        let rect = Rect::from_min_size(pos2(x - 120.0, bar.center().y - 14.0), vec2(120.0, 28.0));
        // In a narrow window a meter gives way to the buttons.
        if rect.left() < click.right() + 10.0 {
            break;
        }
        text(painter, rect.left_top(), Align2::LEFT_TOP, label, CAPS.size(9.0), theme.ink[1]);
        text(painter, rect.right_top(), Align2::RIGHT_TOP, &value, MONO.size(9.5), theme.ink[1]);
        let colour = if share > 0.9 { theme.rec } else { theme.volume };
        theme::bar(painter, rect.with_min_y(rect.bottom() - 8.0), share, colour, theme);
        x -= 134.0;
    }
}

/// A level as a musician reads it: full level is 0 dB.
pub(crate) fn decibels(level: f32) -> String {
    if level < 0.001 { "-inf dB".into() } else { format!("{:+.1} dB", 20.0 * level.log10()) }
}

/// The dark read-out in the transport: small labels over bright figures. Returns where each
/// field went.
fn lcd(painter: &egui::Painter, at: Pos2, fields: &[(&str, String)], theme: &Theme) -> Vec<Rect> {
    let widths: Vec<f32> =
        fields.iter().map(|(label, value)| (label.len().max(value.len() + 2)) as f32 * 7.0 + 24.0).collect();
    let rect = Rect::from_min_size(at, vec2(widths.iter().sum::<f32>() + 6.0, 38.0));
    theme::well(painter, rect, 8.0, theme.lcd, theme);
    painter.rect_stroke(rect, 8.0, Stroke::new(1.0, Color32::from_rgb(0x0e, 0x11, 0x14)), StrokeKind::Inside);
    let mut x = rect.left() + 3.0;
    let mut places = Vec::new();
    for ((label, value), width) in fields.iter().zip(widths) {
        text(painter, pos2(x + 12.0, rect.top() + 11.0), Align2::LEFT_CENTER, label, CAPS.size(8.0), theme.lcd_dim);
        text(painter, pos2(x + 12.0, rect.top() + 25.0), Align2::LEFT_CENTER, value, MONO.size(15.0), theme.lcd_ink);
        places.push(Rect::from_min_size(pos2(x, rect.top()), vec2(width, rect.height())));
        x += width;
        if x < rect.right() - 6.0 {
            painter.vline(x, rect.y_range().shrink(1.0), Stroke::new(1.0, Color32::from_white_alpha(23)));
        }
    }
    places
}

/// Shows what a control does when the pointer rests on it: the help of the command that
/// does `action`, and its key. Nothing where tooltips are switched off.
pub(crate) fn tip(app: &App, response: egui::Response, action: &Action) -> egui::Response {
    let command = COMMANDS.iter().find(|c| c.action == *action && !c.help.is_empty());
    match command.filter(|_| !app.settings().no_tooltips) {
        Some(command) => {
            let key = app.key_of(command);
            let key = if key.is_empty() { String::new() } else { format!(" ({key})") };
            response.on_hover_text(format!("{}{key}", command.help))
        }
        None => response,
    }
}

/// What the help area is about where the user is: the name of the place, then each key
/// that works there with what it does. A hint that is not a command comes first.
fn help_for(app: &App) -> (&'static str, Vec<(String, String)>) {
    let (place, hint) = match app.view.tab {
        Tab::Sample => ("Sample editor", Some(("Drag", "select a part of the sample"))),
        Tab::Modules if app.view.voice.is_some() && !app.view.mixer => {
            ("Notes in the recording", Some(("Drag", "move a note up or down")))
        }
        Tab::Modules => ("Module editor", Some(("Z - M, Q - I", "play the selected module"))),
        Tab::Pattern if app.draws_lines() => ("Pattern editor - lines", Some(("Drag", "move a corner, or make one"))),
        Tab::Pattern if app.view.cursor.part == 0 => {
            ("Pattern editor - note column", Some(("Z - M, Q - I", "play and enter notes")))
        }
        Tab::Pattern => ("Pattern editor", Some(("0 - 9, A - F", "type a value"))),
        Tab::Song if app.view.launcher => ("Launcher", Some(("Click", "start a slot"))),
        Tab::Song => ("Song editor", Some(("Drag", "move, Ctrl to copy, Alt to fit"))),
        Tab::Controllers if app.view.layout => {
            ("Controller editor - edit layout", Some(("Drag", "move a controller, or resize it by its corner")))
        }
        Tab::Controllers => ("Controller editor", Some(("Drag", "play a controller"))),
        Tab::Letters => ("Letters", Some(("Drag", "the slider Try moves the settings of the letter"))),
        Tab::Settings => ("Settings", None),
    };
    let mut keys: Vec<(String, String)> = hint.into_iter().map(|(key, does)| (key.into(), does.into())).collect();
    if app.view.tab == Tab::Sample {
        keys.push(("Wheel".into(), "zoom in or out".into()));
    }
    for command in app.commands().filter(|c| !c.help.is_empty()) {
        // A key belongs to the first command that has it here.
        let key = app.key_of(command);
        if !key.is_empty() && !keys.iter().any(|(taken, _)| taken == key) {
            keys.push((key.into(), command.name.into()));
        }
    }
    (place, keys)
}

/// The key a command has now, by its id.
fn key_of(app: &App, id: &str) -> String {
    COMMANDS.iter().find(|c| c.id == id).map(|c| app.key_of(c).to_string()).unwrap_or_default()
}

/// What the help area lists at its bigger size: the keys of `help_for`, and in the pattern
/// editor the effect commands before them.
fn help_panel_keys(app: &App) -> (&'static str, Vec<(String, String)>) {
    let (place, mut keys) = help_for(app);
    if app.view.tab == Tab::Pattern && !app.draws_lines() {
        let effects = [(noot_doc::DELAY, "late by xx/256 of a row"), (noot_doc::CUT, "cut xx/256 of a row in")];
        keys.splice(0..0, effects.map(|(letter, does)| (format!("{letter}xx"), does.to_string())));
    }
    (place, keys)
}

/// How tall the help area is at its bigger size, in a window this wide: as tall as it takes
/// for every key to have a place in the columns that fit, and no shorter than `HELP_PANEL`.
fn help_panel_height(app: &App, wide: f32) -> f32 {
    let columns = ((wide - 24.0) / HELP_COLUMN).floor().max(1.0) as usize;
    let rows = help_panel_keys(app).1.len().div_ceil(columns);
    (36.0 + rows as f32 * HELP_ROW).max(HELP_PANEL)
}

/// The help area at its bigger size: every key that works where the user is, in columns,
/// and in the pattern editor the effect commands.
fn help_panel(ui: &Ui, app: &App, theme: &Theme, panel: Rect) {
    let painter = ui.painter_at(panel);
    painter.rect_filled(panel, 0.0, theme.m[1]);
    painter.hline(panel.x_range(), panel.top() + 0.5, Stroke::new(1.0, theme.m[4]));
    let (place, keys) = help_panel_keys(app);
    let top = panel.top() + 16.0;
    text(&painter, pos2(panel.left() + 12.0, top), Align2::LEFT_CENTER, place, STRONG, theme.ink[0]);
    let tip = format!(
        "{} finds anything by its name. {} changes the size of this help.",
        key_of(app, "help.search"),
        key_of(app, "help.size")
    );
    text(&painter, pos2(panel.right() - 12.0, top), Align2::RIGHT_CENTER, &tip, BODY.size(11.0), theme.ink[1]);

    let (wide, tall, cap) = (HELP_COLUMN, HELP_ROW, 96.0);
    let rows = ((panel.height() - 36.0) / tall).floor().max(1.0) as usize;
    for (i, (key, does)) in keys.iter().enumerate() {
        let at = pos2(panel.left() + 12.0 + (i / rows) as f32 * wide, top + 22.0 + (i % rows) as f32 * tall);
        let key_cap = Rect::from_min_max(
            pos2(at.x + cap - theme::width(&painter, key, MONO) - 10.0, at.y - 9.0),
            pos2(at.x + cap, at.y + 9.0),
        );
        painter.rect(key_cap, 4.0, theme.m[0], Stroke::new(1.0, theme.m[4]), StrokeKind::Inside);
        text(&painter, key_cap.center(), Align2::CENTER_CENTER, key, MONO, theme.ink[0]);
        // A long name stops where the next column starts.
        let column = Rect::from_min_max(pos2(at.x, at.y - tall / 2.0), pos2(at.x + wide - 8.0, at.y + tall / 2.0));
        let painter = painter.with_clip_rect(column.intersect(panel));
        text(&painter, pos2(at.x + cap + 6.0, at.y), Align2::LEFT_CENTER, does, BODY.size(11.0), theme.ink[1]);
    }
}

/// In full-screen editing: how to get back, for a moment after it starts, and what the
/// status line would have said, for a moment after it is said.
fn full_screen_notes(
    ui: &Ui,
    app: &App,
    theme: &Theme,
    body: Rect,
    now: f64,
    since: Option<f64>,
    said: &(String, f64),
) {
    let note = |at: Pos2, anchor: Align2, words: &str| {
        let wide = theme::width(ui.painter(), words, BODY) + 28.0;
        let strip = anchor.anchor_size(at, vec2(wide, 28.0));
        ui.painter().rect(strip, 8.0, theme.m[0], Stroke::new(1.0, theme.m[4]), StrokeKind::Inside);
        text(ui.painter(), strip.center(), Align2::CENTER_CENTER, words, BODY, theme.ink[0]);
    };
    if since.is_some_and(|since| now - since < SHOWN_FOR) {
        let back = format!("Full-screen editing - {} or Esc to go back", key_of(app, "view.full_screen"));
        note(body.center_top() + vec2(0.0, 12.0), Align2::CENTER_TOP, &back);
    }
    if !said.0.is_empty() && now - said.1 < SHOWN_FOR {
        note(body.center_bottom() - vec2(0.0, 12.0), Align2::CENTER_BOTTOM, &said.0);
    }
}

/// The keys that are used most where the user is, read from the command list.
fn help_strip(ui: &Ui, app: &App, theme: &Theme, strip: Rect) {
    let painter = ui.painter();
    painter.rect_filled(strip, 0.0, theme.m[1]);
    painter.hline(strip.x_range(), strip.top() + 0.5, Stroke::new(1.0, theme.m[4]));
    let (place, keys) = help_for(app);
    let centre = strip.center().y;
    let mut x =
        text(painter, pos2(strip.left() + 12.0, centre), Align2::LEFT_CENTER, place, STRONG, theme.ink[0]).right();
    for (key, name) in &keys {
        let wide = theme::width(painter, key, MONO) + 10.0;
        let key_cap = Rect::from_min_size(pos2(x + 16.0, centre - 9.0), vec2(wide, 18.0));
        let named = theme::width(painter, name, BODY.size(11.0));
        if key_cap.right() + 6.0 + named > strip.right() - 12.0 {
            break;
        }
        painter.rect(key_cap, 4.0, theme.m[0], Stroke::new(1.0, theme.m[4]), StrokeKind::Inside);
        text(painter, key_cap.center(), Align2::CENTER_CENTER, key, MONO, theme.ink[0]);
        let at = pos2(key_cap.right() + 6.0, centre);
        x = text(painter, at, Align2::LEFT_CENTER, name, BODY.size(11.0), theme.ink[1]).right();
    }
}

fn status_bar(ui: &Ui, app: &App, theme: &Theme, status: Rect, frame_ms: f32) {
    let painter = ui.painter();
    painter.rect_filled(status, 0.0, theme.m[2]);
    painter.hline(status.x_range(), status.top() + 0.5, Stroke::new(1.0, theme.m[4]));
    let small = BODY.size(11.0);
    let said =
        text(painter, status.left_center() + vec2(12.0, 0.0), Align2::LEFT_CENTER, &app.status, small, theme.ink[0]);

    let (audio, wanted) = (app.audio_state(), &app.settings().audio);
    let sound = match app.audio_error() {
        Some(error) => format!("No sound: {error}"),
        None => format!(
            "{} - {} kHz - {} frames - {:.1} ms",
            audio.device,
            wanted.rate as f32 / 1000.0,
            wanted.frames,
            wanted.delay_ms()
        ),
    };
    let saved = if app.dirty() { "Not saved" } else { "Saved" };
    let parts = [
        app.undo_label().map(|label| format!("Undo: {label}")).unwrap_or_default(),
        saved.into(),
        sound,
        format!("Dropouts: {}", audio.dropouts),
        format!("frame {frame_ms:.1} ms"),
    ];
    // What the program says comes first: a part that has no room beside it is left out.
    let mut x = status.right() - 12.0;
    for part in parts.iter().rev().filter(|part| !part.is_empty()) {
        if x - theme::width(painter, part, small) < said.right() + 18.0 {
            break;
        }
        x = text(painter, pos2(x, status.center().y), Align2::RIGHT_CENTER, part, small, theme.ink[1]).left() - 18.0;
    }
    if let Some(seconds) = app.recorded_seconds() {
        let words = format!("Recording sound {}:{:02}", seconds as u32 / 60, seconds as u32 % 60);
        let words = text(painter, pos2(x, status.center().y), Align2::RIGHT_CENTER, &words, small, theme.ink[0]);
        painter.circle_filled(words.left_center() - vec2(9.0, 0.0), 4.0, theme.rec);
    }
}
