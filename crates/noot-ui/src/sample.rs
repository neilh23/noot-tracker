//! The sample editor: the wave of one sample, its selection and loop, and the edits.

use crate::theme::{self, BODY, CAPS, MONO, SMALL, STRONG, Theme, mix, text};
use egui::{
    Align2, Color32, Id, LayerId, Order, Pos2, Rect, ScrollArea, Sense, Stroke, StrokeKind, Ui, UiBuilder, pos2, vec2,
};
use noot_app::{
    Action, App, Audition, LaneSwitch, LaneView, Pick, Place, Purpose, SAMPLE_BITS, SAMPLE_RATES, SNAPS, SampleEdit,
    SampleView, counted,
};
use noot_core::Sample;
use noot_doc::{Grid, SampleRef};

const BAR: f32 = 38.0;
const OVERVIEW: f32 = 34.0;
const RULER: f32 = 22.0;
const INFO: f32 = 30.0;
const PAD: f32 = 12.0;
/// How wide the list of samples at the left is, and the list of slices at the right.
const LIST: f32 = 250.0;
const SLICES: f32 = 230.0;
/// How tall a row of those lists is.
const ROW: f32 = 24.0;
/// How many notches of the mouse wheel show half as much of the sample, or twice as much.
const NOTCHES: f32 = 2.0;
/// How wide the heads of the lanes are, at the left of the wave of a sample with stems.
const HEAD: f32 = 124.0;
/// How many slices of the same length a sample can be cut into.
const EVEN_SLICES: [u32; 6] = [2, 4, 8, 16, 32, 64];
/// How far apart "Slice by grid" puts its markers: how many, whether they are bars, and the name.
const GRID_SLICES: [(u32, bool, &str); 7] = [
    (1, false, "1 beat"),
    (2, false, "2 beats"),
    (1, true, "1 bar"),
    (2, true, "2 bars"),
    (4, true, "4 bars"),
    (8, true, "8 bars"),
    (16, true, "16 bars"),
];
/// The lengths a fade can have, in milliseconds. 0 is all of what is faded.
const FADES: [u32; 10] = [0, 2, 5, 10, 20, 50, 100, 200, 500, 1000];
/// How wide the slider for the sensitivity is.
const SLIDER: f32 = 110.0;

/// Where a sample is, in words: "slot 2 of Sampler", or "on the bench".
pub fn place_name(app: &App, place: Place) -> String {
    match place {
        Place::Slot { module, slot } => {
            format!("slot {} of {}", slot + 1, app.doc().module(module).map_or("", |m| m.name.as_str()))
        }
        Place::Bench(_) => "on the bench".into(),
    }
}

/// The name of the sample and where it is, in the tools row.
pub fn tools(ui: &Ui, app: &mut App, theme: &Theme, tools: Rect) {
    let x = crate::heading(ui, theme, tools, "Sample editor");
    let Some((view, name)) = app.view.sample.clone().zip(app.sample_in_editor().map(|(slot, _)| slot.name.clone()))
    else {
        return;
    };
    let of = format!("{name} - {}", place_name(app, view.place));
    let x = text(ui.painter(), pos2(x + 16.0, tools.center().y), Align2::LEFT_CENTER, &of, BODY, theme.ink[1]).right();
    // The sample as it is, past the module and its links.
    let playing = matches!(app.auditioning(), Some((Audition::Editor(_), _)));
    let play = Rect::from_min_size(pos2(x + 16.0, tools.center().y - 12.0), vec2(52.0, 24.0));
    if theme::button(ui, Id::unique("play sample"), play, if playing { "Stop" } else { "Play" }, playing, theme)
        .clicked()
    {
        app.run(if playing { Action::StopPreview } else { Action::PlaySample });
    }
    let copy = Rect::from_min_size(play.right_top() + vec2(8.0, 0.0), vec2(104.0, 24.0));
    if theme::button(ui, Id::unique("copy of sample"), copy, "Save a copy", false, theme).clicked() {
        app.run(Action::Browse(Purpose::SampleCopy));
    }
    let mut end = copy.right();
    // A sample on the bench is saved with the project only when the user says so.
    if let Place::Bench(id) = view.place {
        let kept = app.doc().bench.iter().any(|one| one.id == id && one.keep);
        let keep = Rect::from_min_size(copy.right_top() + vec2(8.0, 0.0), vec2(144.0, 24.0));
        if theme::button(ui, Id::unique("keep on bench"), keep, "Keep in the project", kept, theme).clicked() {
            app.run(Action::KeepOnBench { id, keep: !kept });
        }
        let off = Rect::from_min_size(keep.right_top() + vec2(8.0, 0.0), vec2(140.0, 24.0));
        if theme::button(ui, Id::unique("take off bench"), off, "Take off the bench", false, theme).clicked() {
            app.run(Action::TakeOffBench(id));
        }
        end = off.right();
    }
    let note = "The file it was loaded from is never changed. Every edit can be undone.";
    let room = tools.right() - 12.0 - end - 16.0;
    if theme::width(ui.painter(), note, BODY) <= room {
        text(ui.painter(), tools.right_center() - vec2(12.0, 0.0), Align2::RIGHT_CENTER, note, BODY, theme.ink[2]);
    }
}

/// Where the next tool of the rows above the wave goes. A tool that does not fit in its
/// row starts the next one, so that the tools are whole in a window of any width.
struct Flow {
    at: Pos2,
    left: f32,
    right: f32,
}

impl Flow {
    /// The place of a tool this wide. The next tool goes after it.
    fn place(&mut self, wide: f32) -> Pos2 {
        if self.at.x + wide > self.right && self.at.x > self.left {
            self.next_row();
        }
        let at = self.at;
        self.at.x += wide;
        at
    }

    fn next_row(&mut self) {
        if self.at.x > self.left {
            self.at = pos2(self.left, self.at.y + BAR);
        }
    }
}

/// A group of buttons, each running its action.
fn buttons(ui: &Ui, app: &mut App, theme: &Theme, flow: &mut Flow, row: &[(&str, bool, Action)]) {
    // A group that has no room in this row starts the next one whole.
    let all: f32 = row.iter().map(|(label, ..)| theme::width(ui.painter(), label, BODY) + 26.0).sum();
    if flow.at.x + all > flow.right && flow.left + all <= flow.right {
        flow.next_row();
    }
    for (label, lit, action) in row {
        let wide = theme::width(ui.painter(), label, BODY) + 22.0;
        let button = Rect::from_min_size(flow.place(wide + 4.0), vec2(wide, 24.0));
        let pressed = theme::button(ui, Id::unique(("sample", *label)), button, label, *lit, theme);
        if crate::tip(app, pressed, action).clicked() {
            app.run(action.clone());
        }
    }
    flow.at.x += 10.0;
}

/// A label and a stepper after it. Returns the step that was clicked.
fn stepper(ui: &Ui, theme: &Theme, flow: &mut Flow, label: &str, value: &str) -> i32 {
    let named = theme::width(ui.painter(), label, BODY) + 8.0;
    let at = flow.place(named + theme::STEPPER + 16.0);
    text(ui.painter(), pos2(at.x, at.y + 12.0), Align2::LEFT_CENTER, label, BODY, theme.ink[1]);
    theme::stepper(ui, Id::unique(("sample", label)), pos2(at.x + named, at.y), value, theme)
}

/// A label and a field after it, to type a value in. Returns what was typed, once.
fn typed(
    ui: &mut Ui,
    theme: &Theme,
    flow: &mut Flow,
    editing: &mut Option<(Id, String)>,
    label: &str,
    value: &str,
    wide: f32,
) -> Option<String> {
    let named = theme::width(ui.painter(), label, BODY) + 8.0;
    let at = flow.place(named + wide + 12.0);
    text(ui.painter(), pos2(at.x, at.y + 12.0), Align2::LEFT_CENTER, label, BODY, theme.ink[1]);
    let field = Rect::from_min_size(pos2(at.x + named, at.y), vec2(wide, 24.0));
    theme::text_field(ui, Id::unique(("sample", label)), field, value, editing)
}

/// How long a sound is, as the lists say it: "0.68 s", or "3:42" from ten seconds on.
fn length_text(sound: &Sample) -> String {
    match sound.frames() as f64 / sound.rate.max(1.0) {
        seconds if seconds < 10.0 => format!("{seconds:.2} s"),
        seconds => noot_app::clock(seconds),
    }
}

/// The next entry of a list above or below a value.
fn next_of(list: &[u32], now: u32, by: i32) -> Option<u32> {
    match by {
        1 => list.iter().copied().find(|entry| *entry > now),
        _ => list.iter().copied().rev().find(|entry| *entry < now),
    }
}

pub(crate) fn seconds(frames: usize, rate: f64) -> String {
    format!("{:.3} s", frames as f64 / rate)
}

pub fn show(ui: &mut Ui, app: &mut App, theme: &Theme, editing: &mut Option<(Id, String)>) {
    let body = ui.max_rect();
    ui.painter().rect_filled(body, 0.0, theme.m[1]);
    let side = body.with_max_x(body.left() + LIST);
    let targets = list(ui, app, theme, side);
    let Some((view, (slot, sound))) =
        app.view.sample.clone().zip(app.sample_in_editor().map(|(slot, sound)| (slot.clone(), sound.clone())))
    else {
        let hint = "Click a sample in the list, or load a file to the bench.";
        let middle = body.with_min_x(side.right()).center();
        text(ui.painter(), middle, Align2::CENTER_CENTER, hint, BODY, theme.ink[2]);
        return;
    };
    let Some(peaks) = app.peaks(&slot.hash) else { return };
    // The stems of a sample on the bench: each is a lane under the sample.
    let stems = app.stem_lanes();
    // Alt turns the snap off for as long as it is held.
    let alt = ui.input(|i| i.modifiers.alt);
    if alt != view.snap_held {
        app.run(Action::HoldSampleSnap(alt));
    }
    let right = body.with_min_x(body.right() - SLICES);
    slice_list(ui, app, theme, right, &view, &slot, &sound);
    // The tools and the wave are between the two lists.
    let body = Rect::from_min_max(side.right_top(), right.left_bottom());
    let frames = sound.frames();

    // The edits.
    let mut flow = Flow { at: body.left_top() + vec2(PAD, 7.0), left: body.left() + PAD, right: body.right() - PAD };
    let flow = &mut flow;
    let edit = |edit: SampleEdit| Action::Sample(edit);
    let row = [
        ("Trim", false, edit(SampleEdit::Trim)),
        ("Cut", false, edit(SampleEdit::Cut)),
        ("Copy", false, edit(SampleEdit::Copy)),
        ("Paste", false, edit(SampleEdit::Paste)),
    ];
    buttons(ui, app, theme, flow, &row);
    let row = [("Fade in", false, edit(SampleEdit::FadeIn)), ("Fade out", false, edit(SampleEdit::FadeOut))];
    buttons(ui, app, theme, flow, &row);
    flow.at.x -= 8.0;
    let fade = view.fade as u32;
    let length = if fade == 0 { "all".to_string() } else { fade.to_string() };
    let step = stepper(ui, theme, flow, "Fade, ms", &length);
    if let Some(ms) = next_of(&FADES, fade, step).filter(|_| step != 0) {
        app.run(Action::SetSampleFade(ms as f32));
    }
    let row = [
        ("Silence", false, edit(SampleEdit::Silence)),
        ("Reverse", false, edit(SampleEdit::Reverse)),
        ("Normalise", false, edit(SampleEdit::Normalise)),
    ];
    buttons(ui, app, theme, flow, &row);
    let step = stepper(ui, theme, flow, "Gain", "1 dB");
    if step != 0 {
        app.run(edit(SampleEdit::Gain(step as f32)));
    }
    let step = stepper(ui, theme, flow, "Rate", &format!("{}", sound.rate / 1000.0));
    if let Some(rate) = next_of(&SAMPLE_RATES, sound.rate as u32, step).filter(|_| step != 0) {
        app.run(edit(SampleEdit::Rate(rate)));
    }
    let step = stepper(ui, theme, flow, "Bits", &sound.bits.to_string());
    if let Some(bits) = next_of(&SAMPLE_BITS, sound.bits, step).filter(|_| step != 0) {
        app.run(edit(SampleEdit::Bits(bits)));
    }
    buttons(ui, app, theme, flow, &[("Reset", false, Action::ResetSample)]);

    // Selecting, the loop, and how much is in view.
    flow.next_row();
    let names = SNAPS.map(|(_, name)| name);
    let named = theme::width(ui.painter(), "Snap", BODY) + 8.0;
    let at = flow.place(named + theme::segmented_width(ui.painter(), &names) + 14.0);
    text(ui.painter(), pos2(at.x, at.y + 12.0), Align2::LEFT_CENTER, "Snap", BODY, theme.ink[1]);
    let chosen = SNAPS.iter().position(|(snap, _)| *snap == view.snap).unwrap_or(0);
    if let Some(snap) = theme::segmented(ui, pos2(at.x + named, at.y - 1.0), &names, chosen, theme) {
        app.run(Action::SetSampleSnap(SNAPS[snap].0));
    }
    let row = [("Set loop", false, Action::SetSampleLoop(true)), ("Clear loop", false, Action::SetSampleLoop(false))];
    buttons(ui, app, theme, flow, &row);
    // A group of its own: in a narrow window it goes to the next row, and the two before it stay.
    flow.at.x -= 6.0;
    let back = slot.back_and_forth;
    buttons(ui, app, theme, flow, &[("Back and forth", back, Action::SetLoopBackAndForth(!back))]);
    let step = stepper(ui, theme, flow, "Crossfade, ms", &format!("{}", view.crossfade));
    if step != 0 {
        // 1 ms, then 5, 10, 15 and so on.
        let ms = if view.crossfade < 5.0 && step > 0 { 5.0 } else { view.crossfade + 5.0 * step as f32 };
        app.run(Action::SetSampleCrossfade(ms));
    }
    flow.at.x -= 8.0;
    buttons(ui, app, theme, flow, &[("Crossfade loop", false, edit(SampleEdit::Crossfade))]);
    let (from, to) = view.shown;
    let zoom = [
        ("-", false, Action::ZoomSample { closer: false }),
        ("Fit", false, Action::ShowInSample { from: 0, to: usize::MAX }),
        ("+", false, Action::ZoomSample { closer: true }),
    ];
    buttons(ui, app, theme, flow, &zoom);

    // The slices, for a module that plays them as notes.
    flow.next_row();
    let row = [("Add slice", false, Action::AddSlice), ("Find slices", false, Action::FindSlices)];
    buttons(ui, app, theme, flow, &row);
    // How many hits are found: the markers move as the slider is dragged.
    let named = theme::width(ui.painter(), "Sensitivity", BODY) + 8.0;
    let at = flow.place(named + SLIDER + 22.0);
    text(ui.painter(), at + vec2(-6.0, 12.0), Align2::LEFT_CENTER, "Sensitivity", BODY, theme.ink[1]);
    let slider = Rect::from_min_size(at + vec2(named - 6.0, 7.0), vec2(SLIDER, 10.0));
    theme::bar(ui.painter(), slider, view.sensitivity, theme.accent, theme);
    let held = ui.interact(slider.expand2(vec2(0.0, 7.0)), Id::unique("slice sensitivity"), Sense::click_and_drag());
    if held.clicked() || held.dragged() || held.drag_stopped() {
        let along = held.interact_pointer_pos().map(|at| (at.x - slider.left()) / slider.width());
        let sensitivity = along.unwrap_or(view.sensitivity);
        app.run(Action::SetSliceSensitivity { sensitivity, done: !held.dragged() });
    }
    held.on_hover_text("How many hits Find slices finds: from only the loudest to every small one.");
    let slices = slot.slices.len() as u32 + 1;
    let step = stepper(ui, theme, flow, "Slice evenly", &slices.to_string());
    // The next number of slices up or down from how many there are now.
    let evenly = match step {
        0 => None,
        1.. => EVEN_SLICES.into_iter().find(|n| *n > slices),
        _ => EVEN_SLICES.into_iter().rfind(|n| *n < slices),
    };
    if let Some(evenly) = evenly {
        app.run(Action::SliceEvenly(evenly));
    }
    flow.at.x -= 8.0;
    // Markers at the beats or the bars of a sample that has a tempo. A step of the stepper
    // puts them in too.
    let every_id = Id::unique("sample grid slices");
    let every = ui.data(|data| data.get_temp::<usize>(every_id)).unwrap_or(2);
    let by_grid = |every: usize| Action::SliceByGrid { every: GRID_SLICES[every].0, bars: GRID_SLICES[every].1 };
    buttons(ui, app, theme, flow, &[("Slice by grid", false, by_grid(every))]);
    flow.at.x -= 6.0;
    // The value is words: its place is wider than that of a number.
    let named = theme::width(ui.painter(), "every", BODY) + 8.0;
    let at = flow.place(named + theme::STEPPER + 24.0 + 16.0);
    text(ui.painter(), pos2(at.x, at.y + 12.0), Align2::LEFT_CENTER, "every", BODY, theme.ink[1]);
    let value = GRID_SLICES[every].2;
    let step = theme::stepper_of(ui, Id::unique("sample slice every"), pos2(at.x + named, at.y), value, 64.0, theme);
    if step != 0 {
        let every = (every as i32 + step).clamp(0, GRID_SLICES.len() as i32 - 1) as usize;
        ui.data_mut(|data| data.insert_temp(every_id, every));
        app.run(by_grid(every));
    }
    flow.at.x -= 8.0;
    let row = [("Clear slices", false, Action::ClearSlices), ("Send", false, Action::ShowSend(true))];
    buttons(ui, app, theme, flow, &row);

    // The tempo of the sample, and where its bars are.
    flow.next_row();
    let tempo = slot.grid.as_ref().map_or(String::new(), |grid| format!("{:.2}", grid.tempo));
    if let Some(typed) = typed(ui, theme, flow, editing, "Tempo", &tempo, 64.0) {
        // An empty field takes the tempo off. What is no number changes nothing.
        let tempo = if typed.trim().is_empty() { Some(0.0) } else { typed.trim().replace(',', ".").parse().ok() };
        if let Some(tempo) = tempo {
            app.run(Action::SetSampleTempo { tempo, done: true });
        }
    }
    flow.at.x -= 6.0;
    let row = [
        ("/2", false, Action::ScaleSampleTempo { double: false }),
        ("x2", false, Action::ScaleSampleTempo { double: true }),
        ("Tap", false, Action::TapSampleTempo),
        // While the beats are looked for, the button stops that.
        if app.detecting() { ("Stop", true, Action::StopDetect) } else { ("Detect", false, Action::DetectBeats) },
    ];
    buttons(ui, app, theme, flow, &row);
    let bars_id = Id::unique("sample selection bars");
    let bars = ui.data(|data| data.get_temp::<u32>(bars_id)).unwrap_or(4);
    let step = stepper(ui, theme, flow, "The selection is", &bars.to_string());
    if step != 0 {
        ui.data_mut(|data| data.insert_temp(bars_id, (bars as i32 + step).clamp(1, 999) as u32));
    }
    flow.at.x -= 8.0;
    let at = flow.place(theme::width(ui.painter(), "bars", BODY) + 8.0);
    text(ui.painter(), pos2(at.x, at.y + 12.0), Align2::LEFT_CENTER, "bars", BODY, theme.ink[1]);
    let row =
        [("Set the tempo", false, Action::SampleTempoFromBars(bars)), ("Bar 1 here", false, Action::SetSampleBarOne)];
    buttons(ui, app, theme, flow, &row);
    let beats = slot.grid.as_ref().map_or(app.doc().time_signature.0, |grid| grid.beats);
    let step = stepper(ui, theme, flow, "Beats in a bar", &beats.to_string());
    if step != 0 {
        app.run(Action::SetSampleBeats((beats as i32 + step).max(1) as u32));
    }
    // A steady grid, or one that has a line at each beat that was found.
    let kinds = ["Steady", "Follows the beats"];
    let named = theme::width(ui.painter(), "Grid", BODY) + 8.0;
    let at = flow.place(named + theme::segmented_width(ui.painter(), &kinds) + 14.0);
    text(ui.painter(), pos2(at.x, at.y + 12.0), Align2::LEFT_CENTER, "Grid", BODY, theme.ink[1]);
    let follows = slot.grid.as_ref().is_some_and(|grid| !grid.found.is_empty());
    if let Some(kind) = theme::segmented(ui, pos2(at.x + named, at.y - 1.0), &kinds, follows as usize, theme) {
        app.run(Action::SetSampleGridSteady(kind == 0));
    }
    buttons(ui, app, theme, flow, &[("Song to this tempo", false, Action::SongToSampleTempo)]);
    let tools_end = flow.at.y - 7.0 + BAR;

    let area = Rect::from_min_max(pos2(body.left() + PAD, tools_end), body.right_bottom() - vec2(PAD, INFO));
    let overview = area.with_max_y(area.top() + OVERVIEW);
    let ruler =
        Rect::from_min_max(overview.left_bottom() + vec2(0.0, 4.0), pos2(area.right(), overview.bottom() + RULER));
    // The lanes of a sample with stems have their heads at the left of the wave.
    let heads = if stems.is_empty() { 0.0 } else { HEAD };
    let waves = area.with_min_y(ruler.bottom()).with_min_x(area.left() + heads);

    // All of the sample, small, with what is in view marked on it.
    let painter = ui.painter_at(area);
    theme::well(&painter, overview, 5.0, theme.well, theme);
    let module = view.place.module().and_then(|id| app.doc().module(id));
    let colour = module.map_or(theme.audio, |m| theme::colour(m.colour));
    let whole = Lane { rect: overview.shrink(2.0), frames: (0, frames) };
    let in_view = Rect::from_x_y_ranges(whole.x(from)..=whole.x(to), overview.y_range());
    painter.rect_filled(in_view, 3.0, mix(theme.sel, 0.25, theme.well));
    for channel in 0..sound.channels as usize {
        whole.wave(&painter, &sound, &peaks, channel, theme.ink[2]);
    }
    painter.rect_stroke(in_view, 3.0, Stroke::new(1.0, theme.sel), egui::StrokeKind::Inside);
    let moved = ui.interact(overview, Id::unique("sample overview"), Sense::click_and_drag());
    if let Some(at) = moved.interact_pointer_pos().filter(|_| moved.clicked() || moved.dragged()) {
        // What is in view is centred on the pointer.
        let wide = to - from;
        let from = whole.frame(at.x).saturating_sub(wide / 2).min(frames - wide);
        app.run(Action::ShowInSample { from, to: from + wide });
    }

    // Along the top of the wave: the time, or the bars of a sample that has a tempo.
    let lane = Lane { rect: waves, frames: (from, to) };
    let across = (to - from) as f64 / sound.rate;
    let lines = slot.grid.as_ref().map(|grid| (grid, grid.lines(sound.rate, frames)));
    // How many points a beat is wide.
    let beat = |grid: &Grid| 60.0 / grid.tempo / across * waves.width() as f64;
    match &lines {
        Some((grid, lines)) => {
            let beats = grid.beats.max(1) as i64;
            // A number at every bar, or at every second or fourth, so that each has room.
            let every =
                (0..16).map(|n| 1i64 << n).find(|every| beat(grid) * (beats * every) as f64 >= 44.0).unwrap_or(1 << 16);
            for (number, at) in
                lines.iter().filter(|(number, at)| (from..=to).contains(at) && number % (beats * every) == 0)
            {
                let x = lane.x(*at);
                painter.vline(x, ruler.y_range(), Stroke::new(1.0, theme.line2));
                let bar = grid.bar_and_beat(*number).0.to_string();
                text(&painter, pos2(x + 4.0, ruler.center().y), Align2::LEFT_CENTER, &bar, MONO, theme.ink[2]);
            }
        }
        None => {
            let steps = [0.001, 0.002, 0.005, 0.01, 0.02, 0.05, 0.1, 0.2, 0.5, 1.0, 2.0, 5.0, 10.0, 30.0, 60.0];
            let step = steps.into_iter().find(|step| step / across * waves.width() as f64 >= 90.0).unwrap_or(60.0);
            let first = (from as f64 / sound.rate / step).ceil() as usize;
            for tick in (first..).take_while(|tick| *tick as f64 * step <= to as f64 / sound.rate) {
                let time = tick as f64 * step;
                let x = lane.x((time * sound.rate).round() as usize);
                painter.vline(x, ruler.y_range(), Stroke::new(1.0, theme.line2));
                let label = if step < 0.01 { format!("{time:.3}") } else { format!("{time:.2}") };
                text(&painter, pos2(x + 4.0, ruler.center().y), Align2::LEFT_CENTER, &label, MONO, theme.ink[2]);
            }
        }
    }

    // In a grid that follows its beats, each beat that was found has a grip on the ruler. A
    // drag moves the beat.
    if let Some(grid) = slot.grid.as_ref().filter(|grid| beat(grid) >= 12.0) {
        let found = grid.found.iter().map(|at| *at as usize).enumerate();
        for (beat, at) in found.filter(|(_, at)| (from..=to).contains(at)) {
            let grip = Rect::from_center_size(pos2(lane.x(at), ruler.bottom() - 4.0), vec2(7.0, 8.0));
            let held = ui.interact(grip.expand(3.0), Id::unique(("sample beat", beat)), Sense::drag());
            let lit = held.hovered() || held.dragged();
            painter.rect_filled(grip, 2.0, if lit { theme.sel } else { theme.ink[2] });
            if held.dragged() || held.drag_stopped() {
                let to = held.interact_pointer_pos().map_or(at, |at| lane.frame(at.x));
                app.run(Action::MoveSampleBeat { beat, to, done: held.drag_stopped() });
            }
            held.on_hover_cursor(egui::CursorIcon::ResizeHorizontal).on_hover_text("Drag to move the beat.");
        }
    }

    // The wave, a lane for each channel.
    theme::well(&painter, waves, 5.0, theme.well, theme);
    let (a, b) = view.selection;
    if a < b {
        let chosen = Rect::from_x_y_ranges(lane.x(a)..=lane.x(b), waves.y_range());
        painter.rect_filled(chosen, 0.0, mix(theme.sel, 0.3, theme.well));
    }
    // The grid: a faint line at each beat and a stronger one at each bar. Lines that would be
    // too close together are left out.
    if let Some((grid, lines)) = &lines {
        let beats = grid.beats.max(1) as i64;
        let (faint, strong) = (mix(theme.ink[1], 0.22, theme.well), mix(theme.ink[1], 0.5, theme.well));
        for (number, at) in lines.iter().filter(|(_, at)| (from..=to).contains(at)) {
            let bar = number.rem_euclid(beats) == 0;
            if bar && beat(grid) * beats as f64 >= 4.0 {
                painter.vline(lane.x(*at), waves.y_range(), Stroke::new(1.0, strong));
            } else if !bar && beat(grid) >= 6.0 {
                painter.vline(lane.x(*at), waves.y_range(), Stroke::new(1.0, faint));
            }
        }
    }
    // The slices that are selected and, brighter, the ones the keys held down are playing.
    let stretch = |slice: &usize| {
        let start = if *slice == 0 { 0 } else { slot.slices[slice - 1] as usize };
        (start, slot.slices.get(*slice).map_or(frames, |at| *at as usize))
    };
    let playing = app.slices_played();
    for (slices, share) in [(&view.slices, 0.16), (&playing, 0.4)] {
        for (start, end) in slices.iter().filter(|slice| **slice <= slot.slices.len()).map(stretch) {
            if start < to && end > from {
                let lit = Rect::from_x_y_ranges(lane.x(start.max(from))..=lane.x(end.min(to)), waves.y_range());
                painter.rect_filled(lit, 0.0, mix(theme.accent, share, theme.well));
            }
        }
    }
    let channels = sound.channels as usize;
    let names: &[&str] = if channels == 2 { &["L", "R"] } else { &["Mono"] };
    // A sample with stems: a lane for the sample itself and one for each stem, each with
    // all of its channels. A lane that is not heard is faint.
    let lanes = std::iter::once(("Mix", &sound, &peaks))
        .chain(stems.iter().map(|(name, sound, peaks)| (name.as_str(), sound, peaks)));
    for (n, (name, sound, peaks)) in lanes.enumerate().filter(|_| !stems.is_empty()) {
        let high = waves.height() / (1 + stems.len()) as f32;
        let rect = Rect::from_min_size(waves.left_top() + vec2(0.0, n as f32 * high), vec2(waves.width(), high));
        let tint = if n == 0 { colour } else { theme::colour(theme::PALETTE[n % theme::PALETTE.len()]) };
        let drawn = if app.lane_heard(n) { tint } else { mix(tint, 0.3, theme.well) };
        painter.hline(rect.x_range(), rect.center().y, Stroke::new(1.0, theme.line2));
        if n > 0 {
            painter.hline(rect.x_range(), rect.top(), Stroke::new(1.0, theme.line));
        }
        let wave = Lane { rect: rect.shrink2(vec2(0.0, 4.0)), frames: (from, to) };
        (0..channels).for_each(|channel| wave.wave(&painter, sound, peaks, channel, drawn));
        let head = Rect::from_min_max(pos2(area.left(), rect.top()), pos2(waves.left() - 6.0, rect.bottom()));
        let set = view.lanes.get(n).copied().unwrap_or_default();
        lane_head(ui, app, theme, head, (n, name, tint), set);
    }
    for channel in (0..channels).filter(|_| stems.is_empty()) {
        let high = waves.height() / channels as f32;
        let rect = Rect::from_min_size(waves.left_top() + vec2(0.0, channel as f32 * high), vec2(waves.width(), high));
        painter.hline(rect.x_range(), rect.center().y, Stroke::new(1.0, theme.line2));
        Lane { rect: rect.shrink2(vec2(0.0, 6.0)), frames: (from, to) }.wave(&painter, &sound, &peaks, channel, colour);
        if channel > 0 {
            painter.hline(rect.x_range(), rect.top(), Stroke::new(1.0, theme.line));
        }
        let name = names.get(channel).map_or(format!("{}", channel + 1), |name| name.to_string());
        text(&painter, rect.left_top() + vec2(8.0, 12.0), Align2::LEFT_CENTER, &name, CAPS, theme.ink[2]);
    }
    // The hits that were found: a short tick at the top edge, longer and brighter for a
    // stronger hit.
    if let Some(hits) = app.sample_hits() {
        let (first, last) =
            (hits.partition_point(|(at, _)| (*at as usize) < from), hits.partition_point(|(at, _)| *at as usize <= to));
        for (at, strength) in &hits[first..last] {
            let tick = waves.top()..=waves.top() + 4.0 + 9.0 * strength;
            painter.vline(
                lane.x(*at as usize),
                tick,
                Stroke::new(2.0, mix(theme.control, 0.35 + 0.65 * strength, theme.well)),
            );
        }
    }
    if a == b {
        painter.vline(lane.x(a), waves.y_range(), Stroke::new(1.0, theme.sel));
    }
    if let Some((start, end)) = slot.loop_points {
        for (frame, name, anchor) in
            [(start as usize, "LOOP START", Align2::LEFT_TOP), (end as usize, "LOOP END", Align2::RIGHT_TOP)]
        {
            let x = lane.x(frame);
            painter.vline(x, waves.y_range(), Stroke::new(1.5, theme.volume));
            let flag =
                text(&painter, pos2(x, waves.top() + 2.0), anchor, name, CAPS, theme.well).expand2(vec2(4.0, 1.0));
            painter.rect_filled(flag, 2.0, theme.volume);
            text(&painter, pos2(x, waves.top() + 2.0), anchor, name, CAPS, theme.well);
        }
    }

    // Where each slice after the first starts: a line down the wave, with the number of the
    // slice on a flag at the foot of it. In a beat slicer the flag also has the note that
    // plays the slice.
    let first_note = app.first_slice_note();
    let name = |slice: usize| match first_note {
        Some(first) => format!("{} {}", slice + 1, noot_app::note_name(first + slice as i32)),
        None => (slice + 1).to_string(),
    };
    if !slot.slices.is_empty() && from == 0 {
        let at = pos2(waves.left() + 4.0, waves.bottom() - 3.0);
        let flag = text(&painter, at, Align2::LEFT_BOTTOM, &name(0), CAPS, theme.well).expand2(vec2(4.0, 1.0));
        painter.rect_filled(flag, 2.0, theme.accent);
        text(&painter, at, Align2::LEFT_BOTTOM, &name(0), CAPS, theme.well);
    }
    let flags: Vec<(usize, Rect)> = slot
        .slices
        .iter()
        .enumerate()
        .filter(|(_, at)| (from..=to).contains(&(**at as usize)))
        .map(|(slice, at)| {
            let x = lane.x(*at as usize);
            painter.vline(x, waves.y_range(), Stroke::new(1.0, theme.accent));
            let number = name(slice + 1);
            let at = pos2(x + 4.0, waves.bottom() - 3.0);
            let flag = text(&painter, at, Align2::LEFT_BOTTOM, &number, CAPS, theme.well).expand2(vec2(4.0, 1.0));
            painter.rect_filled(flag, 2.0, theme.accent);
            text(&painter, at, Align2::LEFT_BOTTOM, &number, CAPS, theme.well);
            (slice, flag)
        })
        .collect();

    // How far the sample has played, while it is being heard.
    if let Some((Audition::Editor(hash), at)) = app.auditioning()
        && *hash == slot.hash
        && (from..to).contains(&at)
    {
        painter.vline(lane.x(at), waves.y_range(), Stroke::new(1.5, theme.accent));
    }

    // A click puts the place for a paste there, and a drag selects from where it began.
    let id = Id::unique("sample wave");
    let drawn = ui.interact(waves, id, Sense::click_and_drag());
    // The wheel zooms: what is under the pointer stays under it. A touch pad gives points,
    // and 40 of them are a notch.
    let wheel = |event: &egui::Event| match event {
        egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta, .. } => delta.y / 40.0,
        egui::Event::MouseWheel { delta, .. } => delta.y,
        _ => 0.0,
    };
    let turned: f32 = ui.input(|i| i.events.iter().map(wheel).sum());
    if let Some(at) = drawn.hover_pos().filter(|_| turned != 0.0) {
        let by = (-turned / NOTCHES).exp2().clamp(0.25, 4.0) as f64;
        let along = ((at.x - waves.left()) / waves.width()).clamp(0.0, 1.0) as f64;
        let (was, all) = ((to - from) as f64, frames as f64);
        let wide = (was * by).round().clamp(all.min(16.0), all);
        let first = (from as f64 + along * (was - wide)).round().clamp(0.0, all - wide) as usize;
        app.run(Action::ShowInSample { from: first, to: first + wide as usize });
    }
    if let Some(at) = drawn.interact_pointer_pos() {
        let frame = lane.frame(at.x);
        let carry = Id::unique("sample carried");
        if drawn.drag_started() || drawn.clicked() {
            // A drag is only known to be one a few pixels on from where the button went down.
            let pressed = ui.input(|i| i.pointer.press_origin()).map_or(frame, |origin| lane.frame(origin.x));
            let began = if drawn.clicked() { frame } else { pressed };
            ui.data_mut(|data| data.insert_temp(id, began));
            // A drag that starts inside the selection can carry it to the list of samples.
            let (a, b) = view.selection;
            let carried = (drawn.drag_started() && (a..b).contains(&pressed)).then_some((a, b));
            ui.data_mut(|data| data.insert_temp(carry, carried));
        }
        let carried = ui.data(|data| data.get_temp::<Option<(usize, usize)>>(carry)).flatten();
        let began = ui.data(|data| data.get_temp::<usize>(id)).unwrap_or(frame);
        let keys = ui.input(|i| i.modifiers);
        let how = match (keys.shift, keys.command || keys.ctrl) {
            (true, _) => Pick::Through,
            (false, true) => Pick::Toggle,
            (false, false) => Pick::Only,
        };
        if let Some((from, to)) = carried.filter(|_| at.x < body.left() && (drawn.dragged() || drawn.drag_stopped())) {
            // Over the list the selection is as it was, and a row of the list takes it.
            app.run(Action::SelectInSample { from, to });
            let target = targets.iter().find(|(row, ..)| row.contains(at)).copied();
            let over = ui.ctx().layer_painter(LayerId::new(Order::Tooltip, Id::unique("sample carried")));
            let says = match target {
                Some((row, module, slot)) => {
                    over.rect_stroke(row, 4.0, Stroke::new(1.5, theme.accent), StrokeKind::Inside);
                    let name = app.doc().module(module).map_or("", |m| m.name.as_str());
                    match slot {
                        Some(slot) => format!("The selection replaces slot {} of {name}", slot + 1),
                        None => format!("The selection goes to the first free slot of {name}"),
                    }
                }
                None => "Let the selection go on a module or on a slot".to_string(),
            };
            let label = text(&over, at + vec2(14.0, 18.0), Align2::LEFT_TOP, &says, BODY, theme.ink[0]);
            over.rect_filled(label.expand2(vec2(6.0, 4.0)), 4.0, theme.m[4]);
            text(&over, at + vec2(14.0, 18.0), Align2::LEFT_TOP, &says, BODY, theme.ink[0]);
            if let (Some((_, module, slot)), true) = (target, drawn.drag_stopped()) {
                app.run(Action::DropSelection { module, slot });
            }
        } else if drawn.dragged() || (drawn.clicked() && how == Pick::Only) {
            // With Shift or Ctrl a click only picks slices, and the place for a paste stays.
            app.run(Action::SelectInSample { from: began, to: frame });
        }
        if drawn.clicked() && !slot.slices.is_empty() {
            let slice = slot.slices.iter().filter(|at| **at as usize <= frame).count();
            app.run(Action::SelectSlice { slice, how });
        }
    }

    // The flag of a slice marker is dragged to move the marker, and a double click takes it away.
    for (slice, flag) in flags {
        let held = ui.interact(flag.expand(3.0), Id::unique(("slice marker", slice)), Sense::click_and_drag());
        if held.double_clicked() {
            app.run(Action::RemoveSlice(slice));
        } else if held.dragged() || held.drag_stopped() {
            let to = held.interact_pointer_pos().map_or(slot.slices[slice] as usize, |at| lane.frame(at.x));
            app.run(Action::MoveSlice { slice, to, done: held.drag_stopped() });
        }
        held.on_hover_text("Drag to move the slice marker. A double click takes it away.");
    }

    // What the sample is.
    let mut facts = vec![
        format!("{} kHz", sound.rate / 1000.0),
        if sound.bits == 32 { "32 bit float".into() } else { format!("{} bit", sound.bits) },
        match channels {
            1 => "mono".into(),
            2 => "stereo".into(),
            more => format!("{more} channels"),
        },
        seconds(frames, sound.rate),
    ];
    if let Some((grid, lines)) = &lines {
        let beats = lines.iter().filter(|(number, at)| *number >= 0 && *at < frames).count();
        let bars = beats / grid.beats.max(1) as usize;
        facts.push(format!("{} at {:.2} BPM", counted(bars, "bar"), grid.tempo));
    }
    facts.push(selection_text(&view, sound.rate, lines.as_ref()));
    facts.push(match slot.loop_points {
        Some((start, end)) => {
            let how = if slot.back_and_forth { ", back and forth" } else { "" };
            format!("Loop: {} to {}{how}", seconds(start as usize, sound.rate), seconds(end as usize, sound.rate))
        }
        None => "No loop: all of it goes round".into(),
    });
    if !slot.slices.is_empty() {
        facts.push(format!("{} slices", slot.slices.len() + 1));
    }
    match view.slices[..] {
        [] => {}
        [one] => facts.push(format!("Slice {} selected", one + 1)),
        _ => facts.push(format!("{} slices selected", view.slices.len())),
    }
    if !stems.is_empty() {
        facts.push(format!("{} ticked", counted(view.lanes.iter().filter(|lane| lane.tick).count(), "lane")));
    }
    // As many of the facts as there is room for between the lists.
    let mut x = body.left() + PAD;
    for fact in facts {
        if x + theme::width(ui.painter(), &fact, MONO) > body.right() - PAD {
            break;
        }
        let at = pos2(x, body.bottom() - INFO / 2.0);
        x = text(ui.painter(), at, Align2::LEFT_CENTER, &fact, MONO, theme.ink[1]).right() + 22.0;
    }
}

/// The head of a lane of a sample with stems: its name, the switches S and M for listening,
/// and its tick.
fn lane_head(
    ui: &Ui,
    app: &mut App,
    theme: &Theme,
    head: Rect,
    (lane, name, tint): (usize, &str, egui::Color32),
    set: LaneView,
) {
    let painter = ui.painter();
    let stripe = Rect::from_min_max(head.left_top() + vec2(0.0, 6.0), head.left_bottom() + vec2(3.0, -6.0));
    painter.rect_filled(stripe, 1.5, tint);
    // In a low lane the switches are beside the name, and else under it.
    let low = head.height() < 56.0;
    let switches = if low { pos2(head.right() - 76.0, head.top() + 5.0) } else { head.left_top() + vec2(10.0, 30.0) };
    let wide = if low { head.width() - 92.0 } else { head.width() - 14.0 };
    theme::name_within(
        painter,
        head.left_top() + vec2(10.0, 15.0),
        Align2::LEFT_CENTER,
        name,
        STRONG,
        theme.ink[0],
        wide,
    );
    let listening = [
        ("S", LaneSwitch::Solo, set.solo, "Solo: only the lanes with S are heard. This is for listening only."),
        ("M", LaneSwitch::Mute, set.mute, "Mute: the lane is not heard. This is for listening only."),
    ];
    for (n, (label, switch, on, hint)) in listening.into_iter().enumerate() {
        let rect = Rect::from_min_size(switches + vec2(n as f32 * 26.0, 0.0), vec2(22.0, 20.0));
        let button = theme::button(ui, Id::unique(("lane switch", lane, n)), rect, label, on, theme);
        if button.clicked() {
            app.run(Action::SwitchLane { lane, switch });
        }
        button.on_hover_text(hint);
    }
    let tick = Rect::from_min_size(switches + vec2(56.0, 2.0), vec2(16.0, 16.0));
    let ticked = ui.interact(tick.expand(3.0), Id::unique(("lane tick", lane)), Sense::click());
    theme::cap(painter, tick, 3.0, theme);
    if set.tick {
        painter.rect_filled(tick.shrink(1.0), 2.0, theme.accent);
        let mark = [vec2(3.5, 8.5), vec2(6.5, 11.5), vec2(12.5, 4.5)].map(|at| tick.left_top() + at);
        painter.line(mark.to_vec(), Stroke::new(1.8, theme.well));
    }
    if ticked.clicked() {
        app.run(Action::SwitchLane { lane, switch: LaneSwitch::Tick });
    }
    ticked.on_hover_text(
        "Ticked: the fades, Silence, Reverse, Normalise and Gain work on this lane, and a send takes its pieces.",
    );
}

/// At the head of the right column: the way to the dialog "Stems", the stems of the sample,
/// and how far the making of stems is. Returns where what is under it starts.
fn stems_panel(ui: &Ui, app: &mut App, theme: &Theme, rect: Rect) -> f32 {
    /// The words on the button that opens the dialog.
    const SPLIT: &str = "Split into stems";
    let names: Vec<String> = app.stems_in_editor().iter().map(|stem| stem.name.clone()).collect();
    let work = app.stems_at_work().map(|(doing, done, seconds)| (doing.to_string(), done, seconds));
    let on_bench = matches!(app.view.sample.as_ref().map(|view| view.place), Some(Place::Bench(_)));
    let painter = ui.painter_at(rect);
    let (left, wide) = (rect.left() + PAD, rect.width() - 2.0 * PAD);
    let mut y = rect.top() + 19.0;
    text(&painter, pos2(left, y), Align2::LEFT_CENTER, "STEMS", CAPS, theme.ink[1]);
    if !on_bench {
        y += 12.0;
        let about = "To split a song into stems, load it to the bench with \"Load a file\".";
        theme::text_within(&painter, pos2(left, y), Align2::LEFT_TOP, about, SMALL, theme.ink[2], wide, 2);
        y += 2.0 * 14.0;
    }
    if names.is_empty() && work.is_none() && on_bench {
        // The one filled button of the editor: a sample on the bench is most often a mix
        // that the user came to take apart.
        y += 15.0;
        let split = Rect::from_min_size(pos2(left, y), vec2(wide, 28.0));
        let pressed = ui.interact(split, Id::unique("split into stems"), Sense::click());
        let fill = if pressed.hovered() { mix(theme.accent, 0.85, Color32::BLACK) } else { theme.accent };
        painter.rect_filled(split, 5.0, fill);
        text(&painter, split.center(), Align2::CENTER_CENTER, SPLIT, STRONG, Color32::WHITE);
        if pressed.clicked() {
            app.run(Action::ShowStems(true));
        }
        y += 28.0;
    }
    if !names.is_empty() {
        // A sample that has stems can be taken apart again, in another way.
        let again = theme::width(&painter, SPLIT, BODY) + 22.0;
        let split = Rect::from_min_size(pos2(rect.right() - PAD - again, y - 12.0), vec2(again, 24.0));
        if theme::button(ui, Id::unique("split into stems"), split, SPLIT, false, theme).clicked() {
            app.run(Action::ShowStems(true));
        }
        y += 24.0;
        theme::name_within(&painter, pos2(left, y), Align2::LEFT_CENTER, &names.join(", "), MONO, theme.ink[1], wide);
        y += 14.0;
        let note = "S: the lane is heard alone. M: it is not heard. Trim, cut, delete, paste, rate and bits work on \
                    all lanes. Each other edit works on the ticked lanes, and a send takes its pieces from them.";
        theme::text_within(&painter, pos2(left, y), Align2::LEFT_TOP, note, SMALL, theme.ink[2], wide, 5);
        y += 5.0 * 14.0;
    }
    if let Some((doing, done, seconds)) = work {
        y += 8.0;
        theme::text_within(&painter, pos2(left, y), Align2::LEFT_TOP, &doing, SMALL, theme.ink[0], wide, 2);
        y += 2.0 * 14.0 + 6.0;
        let stop = Rect::from_min_size(pos2(rect.right() - PAD - 46.0, y - 8.0), vec2(46.0, 24.0));
        theme::bar(&painter, Rect::from_min_size(pos2(left, y), vec2(wide - 56.0, 8.0)), done, theme.accent, theme);
        if theme::button(ui, Id::unique("stop stems"), stop, "Stop", true, theme).clicked() {
            app.run(Action::StopStems);
        }
        y += 20.0;
        text(&painter, pos2(left, y), Align2::LEFT_CENTER, &work_text(done, seconds), MONO, theme.ink[1]);
        y += 6.0;
        ui.ctx().request_repaint();
    }
    y += 12.0;
    painter.hline(rect.x_range(), y, Stroke::new(1.0, theme.m[4]));
    y
}

/// How far a piece of work is, and about how long it will still take.
pub fn work_text(done: f32, seconds: f32) -> String {
    let percent = format!("{:.0} %", done * 100.0);
    // The time is a guess from the time so far. At the start there is too little to go by.
    match done {
        done if done >= 0.05 => format!("{percent}, about {:.0} s left", (seconds * (1.0 - done) / done).ceil()),
        // Work that does not say how far it is: Stem Fission, and Demucs while it starts.
        done if done <= 0.0 => format!("{:.0} s so far", seconds.floor()),
        _ => percent,
    }
}

/// A row of the list of samples that takes the selection when it is dragged there: the row
/// of a module for its first free slot, or the row of a slot.
type Target = (Rect, noot_doc::Id, Option<usize>);

/// The list at the left: the bench, and every module that loads a sample with the slots
/// that have one. A click shows a sample in the editor. Returns the rows that the selection
/// can be dragged to.
fn list(ui: &mut Ui, app: &mut App, theme: &Theme, rect: Rect) -> Vec<Target> {
    enum Row {
        Heading(&'static str, &'static str),
        Module(noot_doc::Id, String, String),
        /// Where it is, the number of its slot, its name, and how long it is.
        Sample(Place, String, String, String),
        Hint(&'static str),
    }
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, theme.m[2]);
    painter.vline(rect.right() - 0.5, rect.y_range(), Stroke::new(1.0, theme.m[4]));
    text(&painter, rect.left_top() + vec2(PAD, 19.0), Align2::LEFT_CENTER, "SAMPLES", CAPS, theme.ink[1]);
    let load = Rect::from_min_size(pos2(rect.right() - PAD - 92.0, rect.top() + 7.0), vec2(92.0, 24.0));
    if theme::button(ui, Id::unique("load to bench"), load, "Load a file", false, theme).clicked() {
        app.run(Action::Browse(Purpose::Bench));
    }

    let length = |place: Place| app.sound_at(place).map_or(String::new(), |sound| length_text(sound));
    let mut rows = vec![Row::Heading("BENCH", "in no slot")];
    // A bench sample whose sound is gone is not shown: one that was not kept in the project,
    // when undo brings it back in a later session.
    for one in app.doc().bench.iter().filter(|one| app.sound_at(Place::Bench(one.id)).is_some()) {
        // A sample that is kept is saved with the project.
        let note =
            if one.keep { format!("kept  {}", length(Place::Bench(one.id))) } else { length(Place::Bench(one.id)) };
        rows.push(Row::Sample(Place::Bench(one.id), String::new(), one.sample.name.clone(), note));
    }
    if rows.len() == 1 {
        rows.push(Row::Hint("Load a file here: a song to split into stems, or a loop to cut up."));
    }
    rows.push(Row::Heading("IN MODULES", ""));
    let modules = app.sample_modules();
    for id in &modules {
        let Some(module) = app.doc().module(*id) else { continue };
        let free = module.samples.iter().filter(|slot| slot.is_none()).count();
        rows.push(Row::Module(*id, module.name.clone(), format!("{free} of {} free", module.samples.len())));
        for (slot, sample) in module.samples.iter().enumerate() {
            let place = Place::Slot { module: *id, slot };
            if let Some(sample) = sample {
                rows.push(Row::Sample(place, (slot + 1).to_string(), sample.name.clone(), length(place)));
            }
        }
    }
    if modules.is_empty() {
        rows.push(Row::Hint("No module of the project loads a sample."));
    }

    let shown = app.view.sample.as_ref().map(|view| view.place);
    let mut chosen = None;
    let mut targets = Vec::new();
    let inside = Rect::from_min_max(rect.left_top() + vec2(6.0, BAR), rect.right_bottom() - vec2(7.0, 6.0));
    ui.scope_builder(UiBuilder::new().max_rect(inside), |ui| {
        ScrollArea::vertical().id_salt("samples").auto_shrink(false).show_rows(ui, ROW, rows.len(), |ui, range| {
            for row in &rows[range] {
                let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
                let painter = ui.painter();
                let (left, right) = (rect.left_center() + vec2(6.0, 0.0), rect.right_center() - vec2(6.0, 0.0));
                match row {
                    Row::Heading(name, note) => {
                        text(painter, left, Align2::LEFT_CENTER, name, CAPS, theme.ink[2]);
                        text(painter, right, Align2::RIGHT_CENTER, note, SMALL, theme.ink[2]);
                    }
                    Row::Module(id, name, free) => {
                        targets.push((rect, *id, None));
                        let end = text(painter, right, Align2::RIGHT_CENTER, free, SMALL, theme.ink[2]).left() - 8.0;
                        theme::text_within(
                            painter,
                            left,
                            Align2::LEFT_CENTER,
                            name,
                            STRONG,
                            theme.ink[0],
                            end - left.x,
                            1,
                        );
                    }
                    Row::Sample(place, number, name, length) => {
                        if let Place::Slot { module, slot } = *place {
                            targets.push((rect, module, Some(slot)));
                        }
                        if Some(*place) == shown {
                            painter.rect_filled(rect, 4.0, theme.accent2);
                        } else if response.hovered() {
                            painter.rect_filled(rect, 4.0, theme.hi);
                        }
                        let end = text(painter, right, Align2::RIGHT_CENTER, length, MONO, theme.ink[2]).left() - 8.0;
                        text(painter, left + vec2(18.0, 0.0), Align2::RIGHT_CENTER, number, MONO, theme.ink[2]);
                        let at = left + vec2(26.0, 0.0);
                        theme::text_within(painter, at, Align2::LEFT_CENTER, name, BODY, theme.ink[0], end - at.x, 1);
                        if response.clicked() {
                            chosen = Some(match *place {
                                Place::Slot { module, slot } => Action::EditSample { module, slot },
                                bench => Action::ShowSample(bench),
                            });
                        }
                    }
                    Row::Hint(words) => {
                        let wide = rect.width() - 12.0;
                        theme::text_within(painter, left, Align2::LEFT_CENTER, words, SMALL, theme.ink[2], wide, 2);
                    }
                }
            }
        });
    });
    if let Some(action) = chosen {
        app.run(action);
    }
    targets
}

/// The list at the right: each slice with where it starts and how long it is. A click
/// picks a slice, as a click on the wave does.
fn slice_list(
    ui: &mut Ui,
    app: &mut App,
    theme: &Theme,
    rect: Rect,
    view: &SampleView,
    slot: &SampleRef,
    sound: &Sample,
) {
    /// How much of the foot of the list the button and the hint take.
    const FOOT: f32 = 116.0;
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, theme.m[2]);
    painter.vline(rect.left() + 0.5, rect.y_range(), Stroke::new(1.0, theme.m[4]));
    let (left, right) = (rect.left() + PAD, rect.right() - PAD);
    let rect = rect.with_min_y(stems_panel(ui, app, theme, rect));
    let rect = rect.with_min_y(found(ui, app, theme, rect, slot, sound));
    let count = slot.slices.len() + 1;
    let y = rect.top() + 19.0;
    let x = text(&painter, pos2(left, y), Align2::LEFT_CENTER, "SLICES", CAPS, theme.ink[1]).right() + 8.0;
    text(&painter, pos2(x, y), Align2::LEFT_CENTER, &count.to_string(), MONO, theme.ink[2]);
    if !view.slices.is_empty() {
        let picked = format!("{} picked", view.slices.len());
        text(&painter, pos2(right, y), Align2::RIGHT_CENTER, &picked, SMALL, theme.ink[2]);
    }
    // In a beat slicer each slice has the note that plays it.
    let first_note = app.first_slice_note();
    let y = rect.top() + BAR + 8.0;
    if first_note.is_some() {
        text(&painter, pos2(left + 30.0, y), Align2::LEFT_CENTER, "NOTE", SMALL, theme.ink[2]);
    }
    // A slice of a sample with a tempo is said in bars when it starts and ends on a beat.
    let lines = slot.grid.as_ref().map(|grid| (grid, grid.lines(sound.rate, sound.frames())));
    let (start, length) = if lines.is_some() { ("START, BAR", "LENGTH") } else { ("START, S", "LENGTH, S") };
    text(&painter, pos2(right - 64.0, y), Align2::RIGHT_CENTER, start, SMALL, theme.ink[2]);
    text(&painter, pos2(right, y), Align2::RIGHT_CENTER, length, SMALL, theme.ink[2]);

    let send = Rect::from_min_size(pos2(left, rect.bottom() - FOOT + 8.0), vec2(rect.width() - 2.0 * PAD, 26.0));
    // A sample with stems sends each piece once for each lane that is ticked.
    let stems = app.stems_in_editor().len();
    let ticked = view.lanes.iter().take(1 + stems).filter(|lane| lane.tick).count();
    let pieces = match (view.selection.0 < view.selection.1, view.slices.len()) {
        (true, _) | (false, 1) => 1,
        (false, 0) => count,
        (false, n) => n,
    };
    let label = match (view.selection.0 < view.selection.1, view.slices.len()) {
        _ if stems > 0 && ticked == 0 => "No lane is ticked to send".to_string(),
        // The pieces of a stem, or of several lanes, are counted as the samples they make.
        _ if stems > 0 && !(ticked == 1 && view.lanes[0].tick) => {
            format!("Send {} to slots", counted(pieces * ticked, "sample"))
        }
        (true, _) => "Send the selection to slots".to_string(),
        (false, 0) => "Send all to slots".to_string(),
        (false, 1) => "Send 1 slice to slots".to_string(),
        (false, n) => format!("Send {n} slices to slots"),
    };
    if theme::button(ui, Id::unique("send to slots"), send, &label, false, theme).clicked() {
        app.run(Action::ShowSend(true));
    }
    let hint = "A click picks a slice, Shift a run of them, Ctrl one more. The fades, Silence, Reverse, Normalise \
                and Gain then work on each picked slice by itself.";
    let at = send.left_bottom() + vec2(0.0, 8.0);
    theme::text_within(&painter, at, Align2::LEFT_TOP, hint, SMALL, theme.ink[2], send.width(), 5);

    let seconds = |frames: usize| format!("{:.3}", frames as f64 / sound.rate);
    let beat_at = |frame: usize| lines.as_ref().and_then(|(grid, lines)| Some((*grid, Grid::beat_at(lines, frame)?)));
    // "17" is the first beat of bar 17, and "17.3" its third beat.
    let start_text = |start: usize| match beat_at(start).map(|(grid, number)| grid.bar_and_beat(number)) {
        Some((bar, 1)) => bar.to_string(),
        Some((bar, beat)) => format!("{bar}.{beat}"),
        None if lines.is_some() => format!("{} s", seconds(start)),
        None => seconds(start),
    };
    let length_text = |start: usize, end: usize| match (beat_at(start), beat_at(end)) {
        (Some((grid, from)), Some((_, to))) if (to - from) % grid.beats.max(1) as i64 == 0 => {
            counted(((to - from) / grid.beats.max(1) as i64) as usize, "bar")
        }
        (Some((_, from)), Some((_, to))) => counted((to - from) as usize, "beat"),
        _ if lines.is_some() => format!("{} s", seconds(end - start)),
        _ => seconds(end - start),
    };
    let keys = ui.input(|i| i.modifiers);
    let how = match (keys.shift, keys.command || keys.ctrl) {
        (true, _) => Pick::Through,
        (false, true) => Pick::Toggle,
        (false, false) => Pick::Only,
    };
    let mut picked = None;
    let inside = Rect::from_min_max(pos2(rect.left() + 7.0, y + 10.0), pos2(rect.right() - 6.0, rect.bottom() - FOOT));
    ui.scope_builder(UiBuilder::new().max_rect(inside), |ui| {
        // The list is as low as its room, so that no row lies over the button under it.
        let list = ScrollArea::vertical().id_salt("slices").auto_shrink(false).min_scrolled_height(0.0);
        list.show_rows(ui, ROW, count, |ui, range| {
            for slice in range {
                let start = if slice == 0 { 0 } else { slot.slices[slice - 1] as usize };
                let end = slot.slices.get(slice).map_or(sound.frames(), |at| *at as usize);
                let (row, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
                let painter = ui.painter();
                let chosen = view.slices.contains(&slice);
                if chosen {
                    painter.rect_filled(row.shrink2(vec2(0.0, 1.0)), 4.0, mix(theme.sel, 0.3, theme.m[2]));
                } else if response.hovered() {
                    painter.rect_filled(row.shrink2(vec2(0.0, 1.0)), 4.0, theme.hi);
                }
                let badge = Rect::from_center_size(row.left_center() + vec2(16.0, 0.0), vec2(22.0, 15.0));
                painter.rect_filled(badge, 2.0, if chosen { theme.sel } else { theme.accent });
                text(painter, badge.center(), Align2::CENTER_CENTER, &(slice + 1).to_string(), CAPS, theme.well);
                if let Some(first) = first_note {
                    let note = noot_app::note_name(first + slice as i32);
                    text(painter, row.left_center() + vec2(35.0, 0.0), Align2::LEFT_CENTER, &note, MONO, theme.ink[1]);
                }
                let ends = row.right_center() - vec2(6.0, 0.0);
                text(painter, ends - vec2(64.0, 0.0), Align2::RIGHT_CENTER, &start_text(start), MONO, theme.ink[0]);
                text(painter, ends, Align2::RIGHT_CENTER, &length_text(start, end), MONO, theme.ink[1]);
                if response.clicked() {
                    picked = Some(Action::SelectSlice { slice, how });
                }
            }
        });
    });
    if let Some(action) = picked {
        app.run(action);
    }
}

/// At the head of the list of slices: the tempo of the sample, its beats and bars, and the
/// hits that were found in it. Returns where the list of slices starts.
fn found(ui: &Ui, app: &App, theme: &Theme, rect: Rect, slot: &SampleRef, sound: &Sample) -> f32 {
    let hits = app.sample_hits().map(|hits| hits.len());
    if slot.grid.is_none() && hits.is_none() {
        return rect.top();
    }
    let painter = ui.painter_at(rect);
    let (left, right) = (rect.left() + PAD, rect.right() - PAD);
    let mut y = rect.top() + 19.0;
    let mut facts = Vec::new();
    if let Some(grid) = &slot.grid {
        text(&painter, pos2(left, y), Align2::LEFT_CENTER, "TEMPO", CAPS, theme.ink[1]);
        let how = if grid.found.is_empty() { "steady" } else { "follows the beats" };
        text(&painter, pos2(right, y), Align2::RIGHT_CENTER, how, SMALL, theme.ink[2]);
        y += 26.0;
        let tempo =
            text(&painter, pos2(left, y), Align2::LEFT_CENTER, &format!("{:.2}", grid.tempo), STRONG, theme.ink[0]);
        text(&painter, pos2(tempo.right() + 6.0, y), Align2::LEFT_CENTER, "BPM", SMALL, theme.ink[2]);
        let lines = grid.lines(sound.rate, sound.frames());
        // A beat line at the very end of the sample starts no beat.
        let beats = lines.iter().filter(|(number, at)| *number >= 0 && *at < sound.frames()).count();
        facts.push(format!("{}, {}", counted(beats, "beat"), counted(beats / grid.beats.max(1) as usize, "bar")));
        facts.push(format!("Bar 1 is at {}", seconds(grid.first as usize, sound.rate)));
    } else {
        text(&painter, pos2(left, y), Align2::LEFT_CENTER, "HITS", CAPS, theme.ink[1]);
    }
    facts.extend(hits.map(|hits| format!("{} found", counted(hits, "hit"))));
    for fact in facts {
        y += 20.0;
        text(&painter, pos2(left, y), Align2::LEFT_CENTER, &fact, MONO, theme.ink[1]);
    }
    y += 14.0;
    if slot.grid.is_some() {
        let note = "A tempo that is found can be half or double the true one. If the grid has too many or too few \
                    beat lines, press /2 or x2.";
        let wide = rect.width() - 2.0 * PAD;
        theme::text_within(&painter, pos2(left, y), Align2::LEFT_TOP, note, SMALL, theme.ink[2], wide, 4);
        y += 4.0 * 14.0;
    }
    painter.hline(rect.x_range(), y, Stroke::new(1.0, theme.m[4]));
    y
}

/// What is selected. Its ends are named by their bar and beat when both are on a beat of
/// the grid, and else by their time.
fn selection_text(view: &SampleView, rate: f64, lines: Option<&(&Grid, Vec<(i64, usize)>)>) -> String {
    let on_a_beat = |frame: usize| {
        let (grid, lines) = lines?;
        Some(grid.name_of(Grid::beat_at(lines, frame)?))
    };
    match view.selection {
        (a, b) if a < b => match (on_a_beat(a), on_a_beat(b)) {
            (Some(from), Some(to)) => format!("Selection: {from} to {to}, {}", seconds(b - a, rate)),
            _ => format!("Selection: {} to {}, {}", seconds(a, rate), seconds(b, rate), seconds(b - a, rate)),
        },
        (at, _) => format!("Nothing selected, a paste goes in at {}", seconds(at, rate)),
    }
}

/// A stretch of a sample drawn across a rectangle.
pub(crate) struct Lane {
    pub rect: Rect,
    pub frames: (usize, usize),
}

impl Lane {
    pub fn x(&self, frame: usize) -> f32 {
        let (from, to) = self.frames;
        // A place in a sample of some minutes is a larger number than an f32 holds exactly.
        let along = (frame as f64 - from as f64) / (to - from).max(1) as f64;
        self.rect.left() + (along * self.rect.width() as f64) as f32
    }

    fn frame(&self, x: f32) -> usize {
        let (from, to) = self.frames;
        let along = ((x - self.rect.left()) / self.rect.width()).clamp(0.0, 1.0);
        from + (along * (to - from) as f32).round() as usize
    }

    /// One channel: a line from the lowest to the highest value under each pixel, or the
    /// wave itself from frame to frame when there are fewer frames than pixels.
    pub fn wave(
        &self,
        painter: &egui::Painter,
        sound: &Sample,
        peaks: &noot_app::Peaks,
        channel: usize,
        colour: egui::Color32,
    ) {
        let (from, to) = self.frames;
        let y = |value: f32| self.rect.center().y - value.clamp(-1.0, 1.0) * self.rect.height() / 2.0;
        let across = self.rect.width() as usize;
        if to - from <= across {
            let wave = &sound.data[channel * sound.frames()..][..sound.frames()];
            let points: Vec<Pos2> = (from..to).map(|frame| pos2(self.x(frame), y(wave[frame]))).collect();
            painter.line(points, Stroke::new(1.2, colour));
            return;
        }
        for pixel in 0..across {
            let under = |pixel: usize| from + (pixel as f64 / across as f64 * (to - from) as f64) as usize;
            let (low, high) = peaks.range(sound, channel, under(pixel)..under(pixel + 1).max(under(pixel) + 1));
            let x = self.rect.left() + pixel as f32 + 0.5;
            painter.vline(x, y(high) - 0.5..=y(low) + 0.5, Stroke::new(1.0, colour));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_far_into_a_long_sample_is_drawn_where_it_is() {
        // Ten frames, seven minutes into a sample at 48 kHz, on 100 points: 10 points a frame.
        let from = 20_000_001;
        let lane = Lane { rect: Rect::from_min_size(pos2(50.0, 0.0), vec2(100.0, 20.0)), frames: (from, from + 10) };
        for step in 0..=10 {
            let x = 50.0 + 10.0 * step as f32;
            assert!((lane.x(from + step) - x).abs() < 0.001, "frame {step} is at {}", lane.x(from + step));
            assert_eq!(lane.frame(x), from + step);
        }
    }
}
