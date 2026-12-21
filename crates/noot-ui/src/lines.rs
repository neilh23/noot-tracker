//! The lines of a modulator's pattern: drawn by hand, and followed by its settings while the
//! pattern plays.

use crate::theme::{BODY, CAPS, MONO, Theme, text};
use egui::{Align2, Id, Pos2, Rect, Sense, Shape, Stroke, Ui, pos2, vec2};
use noot_app::{Action, App, play_row, show_value};
use noot_core::Tick;
use noot_doc::{Line, Pattern};

const RULER: f32 = 22.0;
/// The room on the left of a line for the name of its setting and the ends of its range.
pub const NAMES: f32 = 120.0;
/// The room on the right of a line.
pub const MARGIN: f32 = 18.0;
/// How near the pointer has to be to a corner to take hold of it.
const REACH: f32 = 9.0;

/// Where a line runs across `area`, which is as wide as the pattern is long and as high as
/// the knob goes: from the left edge to each corner inside the pattern, and on to the right edge.
pub fn outline(line: &Line, length: Tick, area: Rect) -> Vec<Pos2> {
    let at = |tick: Tick, knob: f32| {
        pos2(area.left() + tick as f32 / length.max(1) as f32 * area.width(), area.bottom() - knob * area.height())
    };
    let (Some(start), Some(end)) = (line.at(0), line.at(length)) else { return Vec::new() };
    let corners = line.points.iter().filter(|corner| corner.0 <= length).map(|(tick, knob)| at(*tick, *knob));
    [at(0, start)].into_iter().chain(corners).chain([at(length, end)]).collect()
}

pub fn show(ui: &mut Ui, app: &mut App, theme: &Theme, pattern: &Pattern) {
    let area = ui.max_rect();
    ui.set_clip_rect(area);
    let painter = ui.painter_at(area);
    painter.rect_filled(area, 0.0, theme.well);
    let length = pattern.length().max(1);
    let (left, wide) = (area.left() + NAMES, area.width() - NAMES - MARGIN);
    let x = |tick: Tick| left + tick as f32 / length as f32 * wide;

    // The ruler: a number at the start of each bar, and a line down the lanes at each beat.
    let (beats, unit) = pattern.time_signature;
    let beat = (pattern.beat() * 4 / unit.max(1) as Tick).max(1);
    painter.rect_filled(area.with_max_y(area.top() + RULER), 0.0, theme.m[1]);
    for count in 0..=length / beat {
        let bar = count % beats.max(1) as Tick == 0;
        let down = if bar { area.top() + RULER..=area.bottom() } else { area.top() + RULER - 5.0..=area.bottom() };
        painter.vline(x(count * beat), down, Stroke::new(1.0, if bar { theme.line } else { theme.line2 }));
        if bar && count * beat < length {
            let number = (count / beats.max(1) as Tick + 1).to_string();
            let at = pos2(x(count * beat) + 5.0, area.top() + RULER / 2.0);
            text(&painter, at, Align2::LEFT_CENTER, &number, MONO.size(11.0), theme.ink[1]);
        }
    }
    painter.hline(area.x_range(), area.top() + RULER - 0.5, Stroke::new(1.0, theme.line2));

    if pattern.lines.is_empty() {
        let module = app.doc().module(pattern.module).map_or(String::new(), |m| m.name.clone());
        let how = format!("No lines yet. The + beside LINES on the right draws one for a setting of {module}.");
        text(&painter, area.center(), Align2::CENTER_CENTER, &how, BODY.size(13.0), theme.ink[2]);
        return;
    }
    let each = ((area.height() - RULER) / pattern.lines.len() as f32).clamp(70.0, 180.0);
    let playing = app.playing().then(|| play_row(pattern, app.position()));
    let row = noot_app::row_ticks(pattern);
    for (l, line) in pattern.lines.iter().enumerate() {
        let Some(about) = app.setting(pattern.module, line.param) else { continue };
        let lane =
            Rect::from_min_size(pos2(area.left(), area.top() + RULER + l as f32 * each), vec2(area.width(), each));
        let plot = Rect::from_x_y_ranges(left..=left + wide, lane.top() + 12.0..=lane.bottom() - 12.0);
        painter.hline(area.x_range(), lane.bottom() - 0.5, Stroke::new(1.0, theme.line2));
        painter.hline(plot.x_range(), plot.top(), Stroke::new(1.0, theme.line2));
        painter.hline(plot.x_range(), plot.bottom(), Stroke::new(1.0, theme.line2));
        // The name of the setting, and what the top and the bottom of the lane stand for.
        let name = about.name.as_str().to_uppercase();
        let names = lane.left() + 12.0;
        text(&painter, pos2(names, lane.center().y), Align2::LEFT_CENTER, &name, CAPS, theme.control);
        let (top, bottom) = (show_value(about, about.max), show_value(about, about.min));
        text(&painter, pos2(left - 8.0, plot.top()), Align2::RIGHT_CENTER, &top, MONO.size(10.0), theme.ink[2]);
        text(&painter, pos2(left - 8.0, plot.bottom()), Align2::RIGHT_CENTER, &bottom, MONO.size(10.0), theme.ink[2]);

        let id = Id::unique(("line", pattern.id, line.param));
        let response = ui.interact(plot.expand(REACH), id, Sense::click_and_drag());
        let run = outline(line, length, plot);
        let corners = run.get(1..run.len().saturating_sub(1)).unwrap_or(&[]);
        let near = |at: Pos2| corners.iter().position(|corner| corner.distance(at) <= REACH);
        let pointed = response.hover_pos().and_then(near);
        let drawn = painter.with_clip_rect(plot.expand(REACH).intersect(area));
        drawn.add(Shape::line(run.clone(), Stroke::new(1.8, theme.control)));
        for (c, corner) in corners.iter().enumerate() {
            let size = if pointed == Some(c) { 5.5 } else { 4.0 };
            drawn.circle(*corner, size, theme.control, Stroke::new(1.5, theme.well));
        }
        if let Some(row_now) = playing {
            let now = x(row_now as Tick * row);
            painter.vline(now, lane.y_range(), Stroke::new(1.0, theme.accent));
        }

        // Where the pointer is in the pattern, to the nearest row unless Shift is held, and on the knob.
        let fine = ui.input(|i| i.modifiers.shift);
        let place = |at: Pos2| {
            let tick = ((at.x - plot.left()) / plot.width() * length as f32).round() as Tick;
            let tick = if fine { tick } else { (tick + row / 2).div_euclid(row) * row };
            (tick.clamp(0, length), ((plot.bottom() - at.y) / plot.height()).clamp(0.0, 1.0))
        };
        let param = line.param;
        let pointer = response.interact_pointer_pos().or(ui.input(|i| i.pointer.latest_pos()));
        if response.drag_started()
            && let Some(from) = ui.input(|i| i.pointer.press_origin())
        {
            // A drag takes hold of the corner it starts on, or makes one there.
            let held = near(from).or_else(|| {
                let (tick, knob) = place(from);
                app.run(Action::SetLinePoint { param, point: None, tick, knob, done: false });
                let line = app.pattern()?.lines.iter().find(|line| line.param == param)?;
                line.points.iter().position(|corner| corner.0 == tick)
            });
            ui.data_mut(|data| match held {
                Some(corner) => drop(data.insert_temp(id, corner)),
                None => data.remove::<usize>(id),
            });
        }
        let held = ui.data(|data| data.get_temp::<usize>(id));
        if let (Some(point), Some(at)) = (held, pointer)
            && (response.dragged() || response.drag_stopped())
        {
            let (tick, knob) = place(at);
            app.run(Action::SetLinePoint { param, point: Some(point), tick, knob, done: response.drag_stopped() });
        }
        if response.drag_stopped() {
            ui.data_mut(|data| data.remove::<usize>(id));
        }
        if let Some(at) = pointer.filter(|_| response.clicked())
            && near(at).is_none()
        {
            let (tick, knob) = place(at);
            app.run(Action::SetLinePoint { param, point: None, tick, knob, done: true });
        }
        if let Some(point) = pointer.filter(|_| response.secondary_clicked()).and_then(near) {
            app.run(Action::RemoveLinePoint { param, point });
        }
    }
}
