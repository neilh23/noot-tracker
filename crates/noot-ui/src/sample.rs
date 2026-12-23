//! The sample editor: the wave of one sample, its selection and loop, and the edits.

use crate::theme::{self, BODY, CAPS, MONO, SMALL, Theme, mix, text};
use egui::{Align2, Id, Pos2, Rect, Sense, Stroke, Ui, pos2, vec2};
use noot_app::{Action, App, Audition, Pick, Purpose, SAMPLE_BITS, SAMPLE_RATES, SampleEdit, SampleView};
use noot_core::Sample;

const BAR: f32 = 38.0;
const OVERVIEW: f32 = 34.0;
const RULER: f32 = 22.0;
const INFO: f32 = 30.0;
const PAD: f32 = 12.0;
/// How far one click of a zoom button goes: to half as many frames, or twice as many.
const ZOOM: f32 = 2.0;
/// How many slices of the same length a sample can be cut into.
const EVEN_SLICES: [u32; 6] = [2, 4, 8, 16, 32, 64];
/// The lengths a fade can have, in milliseconds. 0 is all of what is faded.
const FADES: [u32; 10] = [0, 2, 5, 10, 20, 50, 100, 200, 500, 1000];
/// How wide the slider for the sensitivity is.
const SLIDER: f32 = 110.0;

/// The name of the sample and the way back, in the tools row of the module editor.
pub fn tools(ui: &Ui, app: &mut App, theme: &Theme, tools: Rect) {
    let x = crate::heading(ui, theme, tools, "Sample editor");
    let Some((view, name)) = app.view.sample.clone().zip(app.sample_in_editor().map(|(slot, _)| slot.name.clone()))
    else {
        return;
    };
    let module = app.doc().module(view.module).map_or(String::new(), |m| m.name.clone());
    let of = format!("{name} - slot {} of {module}", view.slot + 1);
    let x = text(ui.painter(), pos2(x + 16.0, tools.center().y), Align2::LEFT_CENTER, &of, BODY, theme.ink[1]).right();
    let close = Rect::from_min_size(pos2(x + 16.0, tools.center().y - 12.0), vec2(60.0, 24.0));
    if theme::button(ui, Id::unique("close sample"), close, "Close", false, theme).clicked() {
        app.run(Action::CloseSample);
    }
    // The sample as it is, past the module and its links.
    let playing = matches!(app.auditioning(), Some((Audition::Editor(_), _)));
    let play = Rect::from_min_size(close.right_top() + vec2(8.0, 0.0), vec2(52.0, 24.0));
    if theme::button(ui, Id::unique("play sample"), play, if playing { "Stop" } else { "Play" }, playing, theme)
        .clicked()
    {
        app.run(if playing { Action::StopPreview } else { Action::PlaySample });
    }
    let copy = Rect::from_min_size(play.right_top() + vec2(8.0, 0.0), vec2(104.0, 24.0));
    if theme::button(ui, Id::unique("copy of sample"), copy, "Save a copy", false, theme).clicked() {
        app.run(Action::Browse(Purpose::SampleCopy));
    }
    let note = "The file it was loaded from is never changed. Every edit can be undone.";
    text(ui.painter(), tools.right_center() - vec2(12.0, 0.0), Align2::RIGHT_CENTER, note, BODY, theme.ink[2]);
}

/// A row of buttons from `x` on, each running its action. Returns where the row ends.
fn buttons(ui: &Ui, app: &mut App, theme: &Theme, mut x: f32, y: f32, row: &[(&str, bool, Action)]) -> f32 {
    for (label, lit, action) in row {
        let wide = theme::width(ui.painter(), label, BODY) + 22.0;
        let button = Rect::from_min_size(pos2(x, y), vec2(wide, 24.0));
        let pressed = theme::button(ui, Id::unique(("sample", *label)), button, label, *lit, theme);
        if crate::tip(app, pressed, action).clicked() {
            app.run(action.clone());
        }
        x = button.right() + 4.0;
    }
    x + 10.0
}

/// A label and a stepper after it. Returns the step that was clicked, and where it ends.
fn stepper(ui: &Ui, theme: &Theme, x: f32, y: f32, label: &str, value: &str) -> (i32, f32) {
    let x = text(ui.painter(), pos2(x, y + 12.0), Align2::LEFT_CENTER, label, BODY, theme.ink[1]).right() + 8.0;
    (theme::stepper(ui, Id::unique(("sample", label)), pos2(x, y), value, theme), x + theme::STEPPER + 16.0)
}

/// The next entry of a list above or below a value.
fn next_of(list: &[u32], now: u32, by: i32) -> Option<u32> {
    match by {
        1 => list.iter().copied().find(|entry| *entry > now),
        _ => list.iter().copied().rev().find(|entry| *entry < now),
    }
}

fn seconds(frames: usize, rate: f64) -> String {
    format!("{:.3} s", frames as f64 / rate)
}

pub fn show(ui: &mut Ui, app: &mut App, theme: &Theme) {
    let body = ui.max_rect();
    ui.painter().rect_filled(body, 0.0, theme.m[1]);
    let Some((view, (slot, sound))) =
        app.view.sample.clone().zip(app.sample_in_editor().map(|(slot, sound)| (slot.clone(), sound.clone())))
    else {
        return;
    };
    let Some(peaks) = app.peaks(&slot.hash) else { return };
    let frames = sound.frames();

    // The edits.
    let y = body.top() + 7.0;
    let edit = |edit: SampleEdit| Action::Sample(edit);
    let x = buttons(
        ui,
        app,
        theme,
        body.left() + PAD,
        y,
        &[
            ("Trim", false, edit(SampleEdit::Trim)),
            ("Cut", false, edit(SampleEdit::Cut)),
            ("Copy", false, edit(SampleEdit::Copy)),
            ("Paste", false, edit(SampleEdit::Paste)),
        ],
    );
    let x = buttons(
        ui,
        app,
        theme,
        x,
        y,
        &[("Fade in", false, edit(SampleEdit::FadeIn)), ("Fade out", false, edit(SampleEdit::FadeOut))],
    );
    let fade = view.fade as u32;
    let length = if fade == 0 { "all".to_string() } else { fade.to_string() };
    let (step, x) = stepper(ui, theme, x - 8.0, y, "Fade, ms", &length);
    if let Some(ms) = next_of(&FADES, fade, step).filter(|_| step != 0) {
        app.run(Action::SetSampleFade(ms as f32));
    }
    let x = buttons(
        ui,
        app,
        theme,
        x,
        y,
        &[("Reverse", false, edit(SampleEdit::Reverse)), ("Normalise", false, edit(SampleEdit::Normalise))],
    );
    let (step, x) = stepper(ui, theme, x, y, "Gain", "1 dB");
    if step != 0 {
        app.run(edit(SampleEdit::Gain(step as f32)));
    }
    let (step, x) = stepper(ui, theme, x, y, "Rate", &format!("{}", sound.rate / 1000.0));
    if let Some(rate) = next_of(&SAMPLE_RATES, sound.rate as u32, step).filter(|_| step != 0) {
        app.run(edit(SampleEdit::Rate(rate)));
    }
    let (step, x) = stepper(ui, theme, x, y, "Bits", &sound.bits.to_string());
    if let Some(bits) = next_of(&SAMPLE_BITS, sound.bits, step).filter(|_| step != 0) {
        app.run(edit(SampleEdit::Bits(bits)));
    }
    buttons(ui, app, theme, x, y, &[("Reset", false, Action::ResetSample)]);

    // Selecting, the loop, and how much is in view.
    let y = body.top() + BAR + 7.0;
    let x = buttons(ui, app, theme, body.left() + PAD, y, &[("Snap", view.snap, Action::SetSampleSnap(!view.snap))]);
    let hint = "to zero crossings";
    let x = text(ui.painter(), pos2(x - 6.0, y + 12.0), Align2::LEFT_CENTER, hint, BODY, theme.ink[2]).right() + 18.0;
    let x = buttons(
        ui,
        app,
        theme,
        x,
        y,
        &[("Set loop", false, Action::SetSampleLoop(true)), ("Clear loop", false, Action::SetSampleLoop(false))],
    );
    let (step, x) = stepper(ui, theme, x, y, "Crossfade, ms", &format!("{}", view.crossfade));
    if step != 0 {
        // 1 ms, then 5, 10, 15 and so on.
        let ms = if view.crossfade < 5.0 && step > 0 { 5.0 } else { view.crossfade + 5.0 * step as f32 };
        app.run(Action::SetSampleCrossfade(ms));
    }
    buttons(ui, app, theme, x - 8.0, y, &[("Crossfade loop", false, edit(SampleEdit::Crossfade))]);
    let zoom_y = y;

    // The slices, for a module that plays them as notes.
    let y = body.top() + 2.0 * BAR + 7.0;
    let x = buttons(
        ui,
        app,
        theme,
        body.left() + PAD,
        y,
        &[("Add slice", false, Action::AddSlice), ("Find slices", false, Action::FindSlices)],
    );
    // How many hits are found: the markers move as the slider is dragged.
    let at = pos2(x - 6.0, y + 12.0);
    let x = text(ui.painter(), at, Align2::LEFT_CENTER, "Sensitivity", BODY, theme.ink[1]).right() + 8.0;
    let slider = Rect::from_min_size(pos2(x, y + 7.0), vec2(SLIDER, 10.0));
    theme::bar(ui.painter(), slider, view.sensitivity, theme.accent, theme);
    let held = ui.interact(slider.expand2(vec2(0.0, 7.0)), Id::unique("slice sensitivity"), Sense::click_and_drag());
    if held.clicked() || held.dragged() || held.drag_stopped() {
        let along = held.interact_pointer_pos().map(|at| (at.x - slider.left()) / slider.width());
        let sensitivity = along.unwrap_or(view.sensitivity);
        app.run(Action::SetSliceSensitivity { sensitivity, done: !held.dragged() });
    }
    held.on_hover_text("How many hits Find slices finds: from only the loudest to every small one.");
    let x = slider.right() + 16.0;
    let slices = slot.slices.len() as u32 + 1;
    let (step, x) = stepper(ui, theme, x, y, "Slice evenly", &slices.to_string());
    // The next number of slices up or down from how many there are now.
    let evenly = match step {
        0 => None,
        1.. => EVEN_SLICES.into_iter().find(|n| *n > slices),
        _ => EVEN_SLICES.into_iter().rfind(|n| *n < slices),
    };
    if let Some(evenly) = evenly {
        app.run(Action::SliceEvenly(evenly));
    }
    let x = buttons(ui, app, theme, x - 8.0, y, &[("Clear slices", false, Action::ClearSlices)]);
    let hint = "A click on a slice selects it, Shift a run of them, Ctrl one more. \
                Fades, reverse, normalise and gain then work on each by itself.";
    // In two lines where one is too short for it.
    let room = Rect::from_min_max(pos2(x, y), pos2(body.right() - PAD, y + 24.0));
    let kind = if theme::width(ui.painter(), hint, BODY) > room.width() { SMALL } else { BODY };
    theme::text_within(
        ui.painter(),
        room.left_center(),
        Align2::LEFT_CENTER,
        hint,
        kind,
        theme.ink[2],
        room.width(),
        2,
    );
    let y = zoom_y;

    let (from, to) = view.shown;
    let zoomed = |by: f32| {
        // Around the selection when there is one in view, and else around the middle.
        let middle = match view.selection {
            (a, b) if a >= from && b <= to && (a, b) != (0, 0) => (a + b) / 2,
            _ => (from + to) / 2,
        };
        let half = (((to - from) as f32 * by) as usize / 2).max(8);
        let from = middle.saturating_sub(half).min(frames.saturating_sub(2 * half));
        Action::ShowInSample { from, to: from + 2 * half }
    };
    let zoom = [("-", zoomed(ZOOM)), ("Fit", Action::ShowInSample { from: 0, to: frames }), ("+", zoomed(1.0 / ZOOM))];
    let mut x = body.right() - PAD - 116.0;
    for (label, action) in zoom {
        let wide = if label == "Fit" { 44.0 } else { 26.0 };
        let button = Rect::from_min_size(pos2(x, y), vec2(wide, 24.0));
        if theme::button(ui, Id::unique(("sample zoom", label)), button, label, false, theme).clicked() {
            app.run(action);
        }
        x = button.right() + 4.0;
    }

    let area =
        Rect::from_min_max(pos2(body.left() + PAD, body.top() + 3.0 * BAR), body.right_bottom() - vec2(PAD, INFO));
    let overview = area.with_max_y(area.top() + OVERVIEW);
    let ruler =
        Rect::from_min_max(overview.left_bottom() + vec2(0.0, 4.0), pos2(area.right(), overview.bottom() + RULER));
    let waves = area.with_min_y(ruler.bottom());

    // All of the sample, small, with what is in view marked on it.
    let painter = ui.painter_at(area);
    theme::well(&painter, overview, 5.0, theme.well, theme);
    let colour = app.doc().module(view.module).map_or(theme.audio, |m| theme::colour(m.colour));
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

    // The time along the top of the wave.
    let lane = Lane { rect: waves, frames: (from, to) };
    let across = (to - from) as f64 / sound.rate;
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

    // The wave, a lane for each channel.
    theme::well(&painter, waves, 5.0, theme.well, theme);
    let (a, b) = view.selection;
    if a < b {
        let chosen = Rect::from_x_y_ranges(lane.x(a)..=lane.x(b), waves.y_range());
        painter.rect_filled(chosen, 0.0, mix(theme.sel, 0.3, theme.well));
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
    for channel in 0..channels {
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
    if let Some(at) = drawn.interact_pointer_pos() {
        let frame = lane.frame(at.x);
        if drawn.drag_started() || drawn.clicked() {
            // A drag is only known to be one a few pixels on from where the button went down.
            let pressed = ui.input(|i| i.pointer.press_origin()).map_or(frame, |origin| lane.frame(origin.x));
            let began = if drawn.clicked() { frame } else { pressed };
            ui.data_mut(|data| data.insert_temp(id, began));
        }
        let began = ui.data(|data| data.get_temp::<usize>(id)).unwrap_or(frame);
        let keys = ui.input(|i| i.modifiers);
        let how = match (keys.shift, keys.command || keys.ctrl) {
            (true, _) => Pick::Through,
            (false, true) => Pick::Toggle,
            (false, false) => Pick::Only,
        };
        // With Shift or Ctrl a click only picks slices, and the place for a paste stays.
        if drawn.dragged() || (drawn.clicked() && how == Pick::Only) {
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
    facts.push(selection_text(&view, sound.rate));
    facts.push(match slot.loop_points {
        Some((start, end)) => {
            format!("Loop: {} to {}", seconds(start as usize, sound.rate), seconds(end as usize, sound.rate))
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
    let mut x = body.left() + PAD;
    for fact in facts {
        let at = pos2(x, body.bottom() - INFO / 2.0);
        x = text(ui.painter(), at, Align2::LEFT_CENTER, &fact, MONO, theme.ink[1]).right() + 22.0;
    }
}

fn selection_text(view: &SampleView, rate: f64) -> String {
    match view.selection {
        (a, b) if a < b => {
            format!("Selection: {} to {}, {}", seconds(a, rate), seconds(b, rate), seconds(b - a, rate))
        }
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
