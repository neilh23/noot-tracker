//! The ready-made parts that the full view of a module is made of: an envelope whose corners
//! are dragged, the bands of an equaliser as sliders, the output of a modulator as it moves,
//! a meter, boxes joined by arrows, the lines of words of a module that sings, a square for
//! two settings at once, the overtones of a note, a row of sliders, a table of wave shapes,
//! the wave of a long file, the place in a sample that is played from, the slots of a looper,
//! a grid of levels, and slots of saved settings. Every setting a part shows has its knob as
//! well, under the parts, but for those of a looper and of a grid.

use crate::sample::Lane;
use crate::theme::{self, BODY, CAPS, MONO, SMALL, STRONG, Theme, mix, text};
use egui::{
    Align2, Color32, Id, Modal, Painter, Pos2, Rect, RichText, ScrollArea, Sense, Stroke, TextEdit, Ui, pos2, vec2,
};
use noot_app::{Action, App, Line, LongFile, WAVE_KEPT, from_knob, note_name, show_value, to_knob};
use noot_doc::Module;
use noot_dsp::wavetable::{NAMES, SHAPE, built_in, cut};
use noot_module_api::looper::{self, EMPTY, OVERDUBBING, PLAYING, RECORDING};
use noot_module_api::{Param, Part, map, part, rates, sung, tones};
use noot_sung::Reading;
use noot_sung::bank::Kind;

/// How tall the name above a part is, and the gap under a part.
const NAME: f32 = 18.0;
const GAP: f32 = 12.0;
/// How tall a slot of a looper is, and a row of a grid, and the names over the grid.
const LOOP: f32 = 54.0;
const ROW: f32 = 22.0;
const NAMES_OVER: f32 = 18.0;
/// How tall the notes of a recording of a voice are drawn, and the button under them.
const VOICE: f32 = 196.0;
const UNDER_VOICE: f32 = 30.0;

/// How tall a map, the tones that sound and a ruler of rates are drawn.
const MAP: f32 = 250.0;
const TONES: f32 = 120.0;
const RATES: f32 = 112.0;
/// The lowest level of a tone that is drawn, in dB under a full one.
const FAINTEST_DB: f32 = 48.0;
/// What the ear takes a rate as, each from so many Hz up.
const TAKEN_AS: [(&str, f32); 4] = [("TIDE", rates::SLOWEST), ("SWELL", 0.05), ("TREMOR", 2.0), ("ROUGH", 15.0)];
/// The lengths of a turn that are written under a ruler of rates, in beats.
const TURNS: [(&str, f32); 7] =
    [("1024", 1024.0), ("256", 256.0), ("64", 64.0), ("16", 16.0), ("4", 4.0), ("1", 1.0), ("1/4", 0.25)];

/// The part is the only place where this setting is shown: it has no knob under the parts.
pub fn alone(part: &Part, param: usize) -> bool {
    let shown = part.params.as_slice();
    match part.kind {
        // The volume, the speed, the direction and the length of each slot.
        part::LOOPS => shown.first().is_some_and(|first| (*first as usize..).take(4 * shown.len()).any(|p| p == param)),
        part::GRID => shown.contains(&(param as u32)),
        // The switch that selects a slot.
        part::SLOTS => shown.first() == Some(&(param as u32)),
        // The language of the words.
        part::BANK => shown.get(1) == Some(&(param as u32)),
        part::RECORDER | part::HOLD | part::GROUP => shown.contains(&(param as u32)),
        _ => false,
    }
}

/// How tall a part is in the panel, with its name and the gap under it.
pub fn height(ui: &Ui, module: &Module, part: &Part) -> f32 {
    let drawn = match part.kind {
        part::ENVELOPE => 96.0,
        part::BANDS => 170.0,
        part::WAVE => 64.0,
        part::PICTURE => 230.0,
        part::ARRANGEMENT => 150.0,
        // As tall as its lines of words and their reading needed when it was last drawn.
        part::TEXT => ui.data(|d| d.get_temp(words_height(module))).unwrap_or(260.0),
        part::PAD => 150.0,
        part::OVERTONES => 84.0,
        part::SLIDERS => 150.0,
        part::TABLE => 150.0,
        part::FILE | part::PLACE => 84.0,
        part::BANK => BANK,
        part::VOICE => VOICE,
        part::RECORDER | part::HOLD => 30.0,
        part::MAP => MAP,
        part::TONES => TONES,
        part::RATES => RATES,
        part::LOOPS => part.params.as_slice().len() as f32 * LOOP,
        part::GRID => NAMES_OVER + (part.params.as_slice().len() as f32 / part.full.max(1.0)) * ROW,
        part::SLOTS => crate::graph::CELL.y,
        _ => 12.0,
    };
    NAME + drawn + GAP
}

/// Draws a part of the full view of a module in its `place`, and does what is done to it.
/// `meter` is which of the meters of the module it is, for a part that is one. `editing` is
/// the text field that is being typed in.
#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &mut Ui,
    app: &mut App,
    theme: &Theme,
    module: &Module,
    part: &Part,
    meter: usize,
    place: Rect,
    editing: &mut Option<(Id, String)>,
) {
    let (from, wide) = (place.min, place.width());
    let Some(params) = app.descriptor(&module.kind).map(|d| d.params.as_slice()) else { return };
    let name = part.name.as_str().to_uppercase();
    text(ui.painter(), from + vec2(0.0, 7.0), Align2::LEFT_CENTER, &name, CAPS, theme.ink[2]);
    let drawn = Rect::from_min_size(from + vec2(0.0, NAME), vec2(wide, place.height() - NAME - GAP));
    let colour = theme::colour(module.colour);
    match part.kind {
        part::ENVELOPE => envelope(ui, app, theme, module, params, part, drawn, colour),
        part::BANDS => bands(ui, app, theme, module, params, part, drawn, colour),
        part::ARRANGEMENT => arrangement(ui, theme, module, params, part, drawn, colour),
        part::TEXT => words(ui, app, theme, module, part, drawn, colour, editing),
        part::PAD => pad(ui, app, theme, module, params, part, drawn, colour),
        part::OVERTONES => overtones(ui, app, theme, module, params, part, drawn, colour),
        part::SLIDERS => sliders(ui, app, theme, module, params, part, drawn, colour),
        part::TABLE => {
            let reads = table(ui, app, theme, module, params, part, meter, drawn, colour);
            let right = pos2(drawn.right(), from.y + 7.0);
            text(ui.painter(), right, Align2::RIGHT_CENTER, &reads, MONO.size(10.0), theme.ink[1]);
        }
        part::FILE => {
            let reads = file(ui, app, theme, module, drawn, colour);
            let right = pos2(drawn.right(), from.y + 7.0);
            text(ui.painter(), right, Align2::RIGHT_CENTER, &reads, MONO.size(10.0), theme.ink[1]);
        }
        part::BANK => {
            let reads = bank(ui, app, theme, module, params, drawn, editing);
            let right = pos2(drawn.right(), from.y + 7.0);
            text(ui.painter(), right, Align2::RIGHT_CENTER, &reads, MONO.size(10.0), theme.ink[1]);
        }
        part::PLACE => {
            let reads = place_in_sample(ui, app, theme, module, params, part, meter, drawn, colour);
            let right = pos2(drawn.right(), from.y + 7.0);
            text(ui.painter(), right, Align2::RIGHT_CENTER, &reads, MONO.size(10.0), theme.ink[1]);
        }
        part::VOICE => {
            let reads = voice(ui, app, theme, module, meter, drawn, colour);
            let right = pos2(drawn.right(), from.y + 7.0);
            text(ui.painter(), right, Align2::RIGHT_CENTER, &reads, MONO.size(10.0), theme.ink[1]);
        }
        part::HOLD => hold(ui, app, theme, module, params, part, drawn),
        part::RECORDER => {
            let reads = recorder(ui, app, theme, module, part, drawn);
            let right = pos2(drawn.right(), from.y + 7.0);
            text(ui.painter(), right, Align2::RIGHT_CENTER, &reads, MONO.size(10.0), theme.ink[1]);
        }
        part::MAP | part::TONES | part::RATES => {
            let reads = match part.kind {
                part::MAP => the_map(ui, app, theme, module, params, part, meter, drawn, colour),
                part::TONES => tones_now(ui, app, theme, module, meter, drawn, colour),
                _ => ruler(ui, app, theme, module, params, part, meter, drawn, colour),
            };
            let right = pos2(drawn.right(), from.y + 7.0);
            text(ui.painter(), right, Align2::RIGHT_CENTER, &reads, MONO.size(10.0), theme.ink[1]);
        }
        part::LOOPS => loops(ui, app, theme, module, params, part, drawn, colour),
        part::GRID => {
            let done = squares(ui, app, theme, module, params, part, drawn, colour);
            done.into_iter().for_each(|action| app.run(action));
        }
        part::SLOTS => slots(ui, app, theme, module, params, part, drawn),
        part::PICTURE => crate::visual::show(ui, app, theme, module, drawn),
        part::WAVE => {
            theme::well(ui.painter(), drawn, 6.0, theme.well, theme);
            wave(ui.painter(), app.wave(module.id), WAVE_KEPT, drawn.shrink(5.0), colour, theme);
        }
        part::METER => {
            let reads = app.reading(module.id, meter);
            theme::bar(ui.painter(), drawn, reads / part.full, theme.accent, theme);
            let says = format!("{reads:.1} {}", part.unit.as_str());
            let right = pos2(drawn.right(), from.y + 7.0);
            text(ui.painter(), right, Align2::RIGHT_CENTER, &says, MONO.size(10.0), theme.ink[1]);
        }
        _ => {}
    }
}

/// The output of a module over the last moments, the newest at the right: a line through
/// the middle of where it was in each moment, and as tall as it swung in that moment, so
/// that a wave too fast to follow shows as a band. `room` of them fill the width.
pub fn wave(painter: &Painter, kept: &[[f32; 2]], room: usize, rect: Rect, colour: Color32, theme: &Theme) {
    painter.hline(rect.x_range(), rect.center().y, Stroke::new(1.0, theme.line2));
    let x = |i: usize| rect.right() - (kept.len() - 1 - i) as f32 * rect.width() / (room - 1) as f32;
    let y = |value: f32| rect.center().y - value.clamp(-1.0, 1.0) * rect.height() / 2.0;
    for (i, [low, high]) in kept.iter().enumerate() {
        painter.vline(x(i), y(*high)..=y(*low), Stroke::new(1.0, mix(colour, 0.6, theme.well)));
    }
    let middle = kept.iter().enumerate().map(|(i, [low, high])| pos2(x(i), y((low + high) / 2.0)));
    painter.line(middle.collect(), Stroke::new(1.5, colour));
}

/// Where the boxes of an arrangement stand, from what feeds each of them: for each box its
/// row, and its place along the row from 0 to 1. A box that is heard is in the bottom row,
/// which is row 0, and a box that feeds another is in a row above it.
fn stands(feeds: &[u32]) -> Vec<(usize, f32)> {
    let boxes = feeds.len();
    let mut rows = vec![0; boxes];
    // A box is one row above the highest box it feeds. Going over them once for each box
    // is enough for the longest chain there can be.
    for _ in 0..boxes {
        for from in 0..boxes {
            for to in (0..boxes).filter(|to| *to != from && feeds[*to] & (1 << from) != 0) {
                rows[from] = rows[from].max(rows[to] + 1).min(boxes - 1);
            }
        }
    }
    let stands = |at: usize| {
        let in_row: Vec<usize> = (0..boxes).filter(|other| rows[*other] == rows[at]).collect();
        let place = in_row.iter().position(|other| *other == at).unwrap_or(0);
        (rows[at], (place as f32 + 0.5) / in_row.len() as f32)
    };
    (0..boxes).map(stands).collect()
}

/// A line with a head at its far end.
fn arrow(painter: &Painter, from: Pos2, to: Pos2, colour: Color32) {
    painter.line_segment([from, to], Stroke::new(1.5, colour));
    let along = (to - from).normalized();
    let (back, across) = (to - along * 6.0, vec2(-along.y, along.x) * 3.5);
    painter.add(egui::Shape::convex_polygon(vec![to, back + across, back - across], colour, Stroke::NONE));
}

/// The boxes of an arrangement in the position its switch is in, with an arrow from each
/// box to the boxes it feeds. The boxes that are heard stand on a line at the bottom, are
/// filled, and have an arrow down to the line.
fn arrangement(ui: &Ui, theme: &Theme, module: &Module, params: &[Param], part: &Part, drawn: Rect, colour: Color32) {
    let [switch, boxes, numbers @ ..] = part.params.as_slice() else { return };
    let (switch, boxes) = (*switch as usize, *boxes as usize);
    let Some(about) = params.get(switch) else { return };
    let position = module.params.get(switch).copied().unwrap_or(about.default).round() as usize;
    let Some(feeds) = numbers.chunks_exact(boxes.max(1)).nth(position) else { return };
    let painter = ui.painter();
    theme::well(painter, drawn, 6.0, theme.well, theme);
    let inside = drawn.shrink2(vec2(12.0, 8.0));
    let stands = stands(feeds);
    let rows = stands.iter().map(|(row, _)| row + 1).max().unwrap_or(1);
    // The line that the boxes that are heard put their sound on.
    let out = inside.bottom() - 4.0;
    let (tall, size) = ((out - inside.top()) / rows as f32, vec2(40.0, 18.0));
    let centre = |at: usize| {
        let (row, along) = stands[at];
        pos2(inside.left() + along * inside.width(), out - (row as f32 + 0.5) * tall)
    };
    painter.hline(inside.x_range(), out, Stroke::new(1.5, theme.ink[2]));
    text(painter, pos2(inside.right(), out - 8.0), Align2::RIGHT_CENTER, "OUT", CAPS.size(8.5), theme.ink[2]);
    let (half, line) = (vec2(0.0, size.y / 2.0), theme.ink[1]);
    for (to, fed) in feeds.iter().enumerate() {
        for from in (0..boxes).filter(|from| fed & (1 << from) != 0) {
            if from == to {
                // It feeds itself: out of its side, round, and back in at its top.
                let (side, top) = (centre(to) + vec2(size.x / 2.0, 0.0), centre(to) - half + vec2(10.0, 0.0));
                let corners = [side, side + vec2(8.0, 0.0), pos2(side.x + 8.0, top.y - 7.0), top - vec2(0.0, 7.0)];
                painter.line(corners.to_vec(), Stroke::new(1.5, line));
                arrow(painter, corners[3], top, line);
            } else {
                arrow(painter, centre(from) + half, centre(to) - half, line);
            }
        }
        if fed & part::HEARD != 0 {
            arrow(painter, centre(to) + half, pos2(centre(to).x, out), line);
        }
    }
    for (at, fed) in feeds.iter().enumerate() {
        let rect = Rect::from_center_size(centre(at), size);
        let heard = fed & part::HEARD != 0;
        let (fill, ink) = if heard { (colour, theme.well) } else { (theme.well, theme.ink[0]) };
        painter.rect(rect, 4.0, fill, Stroke::new(1.0, theme.ink[1]), egui::StrokeKind::Inside);
        text(painter, rect.center(), Align2::CENTER_CENTER, &format!("OP {}", at + 1), CAPS.size(8.5), ink);
    }
}

/// A corner of a part that is dragged with the mouse: where it is dragged to, and true once
/// the button is let go. A value is kept from one frame to the next, so that it is still
/// there in the frame the button is let go.
fn dragged(ui: &Ui, id: Id, handle: Rect, value_at: impl FnOnce(Pos2) -> [f32; 2]) -> Option<([f32; 2], bool)> {
    dragged_by(ui, id, &ui.interact(handle, id, Sense::drag()), value_at)
}

/// As `dragged`, for a handle that takes clicks as well.
fn dragged_by(
    ui: &Ui,
    id: Id,
    response: &egui::Response,
    value_at: impl FnOnce(Pos2) -> [f32; 2],
) -> Option<([f32; 2], bool)> {
    if let Some(at) = response.interact_pointer_pos().filter(|_| response.dragged()) {
        let value = value_at(at);
        ui.data_mut(|d| d.insert_temp(id, value));
        return Some((value, false));
    }
    let last = ui.data(|d| d.get_temp(id)).filter(|_| response.drag_stopped())?;
    Some((last, true))
}

/// An envelope as a shape: up to the top over the attack, down to the sustain level over the
/// decay, level while the key is held, and down to nothing over the release. Each time takes
/// up to a quarter of the width, as far along it as its knob is turned.
#[allow(clippy::too_many_arguments)]
fn envelope(
    ui: &Ui,
    app: &mut App,
    theme: &Theme,
    module: &Module,
    params: &[Param],
    part: &Part,
    drawn: Rect,
    colour: Color32,
) {
    let &[attack, decay, sustain, release] = part.params.as_slice() else { return };
    let [attack, decay, sustain, release] = [attack, decay, sustain, release].map(|param| param as usize);
    theme::well(ui.painter(), drawn, 6.0, theme.well, theme);
    let inside = drawn.shrink2(vec2(12.0, 10.0));
    let quarter = inside.width() / 4.0;
    let value = |param: usize| module.params.get(param).copied().unwrap_or(params[param].default);
    // A time that is held in beats lasts as long as that many beats do at the tempo of the song.
    let held = |param: usize| module.beats.get(&param).map(|beats| beats * 60_000.0 / app.doc().tempo as f32);
    let along = |param: usize| to_knob(&params[param], held(param).unwrap_or(value(param))) * quarter;
    let level = |share: f32| inside.bottom() - share * inside.height();

    let start = inside.left_bottom();
    let top = pos2(start.x + along(attack), inside.top());
    let settled = pos2(top.x + along(decay), level(to_knob(&params[sustain], value(sustain))));
    let let_go = pos2(settled.x + quarter, settled.y);
    let end = pos2(let_go.x + along(release), inside.bottom());

    let painter = ui.painter();
    let fill = mix(colour, 0.25, theme.well);
    let under = |x: f32| pos2(x, inside.bottom());
    for piece in [
        vec![start, top, under(top.x)],
        vec![top, settled, under(settled.x), under(top.x)],
        vec![settled, let_go, under(let_go.x), under(settled.x)],
        vec![let_go, end, under(let_go.x)],
    ] {
        painter.add(egui::Shape::convex_polygon(piece, fill, Stroke::NONE));
    }
    painter.line(vec![start, top, settled, let_go, end], Stroke::new(2.0, colour));

    let id = Id::unique(("envelope", module.id, attack));
    let handle = |at: Pos2| Rect::from_center_size(at, vec2(18.0, 18.0));
    let share = |x: f32, from: f32| ((x - from) / quarter).clamp(0.0, 1.0);
    let rise = |y: f32| ((inside.bottom() - y) / inside.height()).clamp(0.0, 1.0);
    let time = |param: usize, share: f32| (param, from_knob(&params[param], share));
    // A time that is held in beats is not dragged: its knob has the lengths of notes.
    let free = |param: usize| !module.beats.contains_key(&param);
    let mut actions = Vec::new();
    if let Some(([x, _], done)) = dragged(ui, id.with("top"), handle(top), |at| [share(at.x, start.x), 0.0])
        && free(attack)
    {
        let (param, value) = time(attack, x);
        actions.push(Action::SetParam { module: module.id, param, value, done });
    }
    if let Some(([x, y], done)) =
        dragged(ui, id.with("settled"), handle(settled), |at| [share(at.x, top.x), rise(at.y)])
    {
        let level = (sustain, from_knob(&params[sustain], y));
        actions.push(match free(decay) {
            true => Action::SetParams { module: module.id, sets: [time(decay, x), level], done },
            false => Action::SetParam { module: module.id, param: level.0, value: level.1, done },
        });
    }
    if let Some(([x, _], done)) = dragged(ui, id.with("end"), handle(end), |at| [share(at.x, let_go.x), 0.0])
        && free(release)
    {
        let (param, value) = time(release, x);
        actions.push(Action::SetParam { module: module.id, param, value, done });
    }
    for corner in [top, settled, end] {
        ui.painter().circle(corner, 4.5, theme.m[0], Stroke::new(2.0, colour));
    }
    actions.into_iter().for_each(|action| app.run(action));
}

/// How many places the curve of an equaliser is worked out at, and the frequencies at its
/// two ends, in Hz.
const CURVE: usize = 64;
const CURVE_FROM_HZ: f32 = 20.0;
const CURVE_TO_HZ: f32 = 20_000.0;

/// The curve that the bands of an equaliser add up to, in dB, from the low end of what can
/// be heard at the left to the high end at the right. A band with no width is a shelf: the
/// first one lifts what is below its frequency, and any other what is above.
pub fn curve(params: &[Param], bands: &[[u32; 3]], value: impl Fn(usize) -> f32) -> Vec<f32> {
    const RATE: f32 = 48_000.0;
    let set = |(n, [level, hz, width]): (usize, &[u32; 3])| {
        let (mut band, level, hz) = (noot_dsp::Band::default(), value(*level as usize), value(*hz as usize));
        match (*width == part::NONE, n) {
            (true, 0) => band.low_shelf(hz, level, RATE),
            (true, _) => band.high_shelf(hz, level, RATE),
            (false, _) => band.bell(hz, level, value(*width as usize).clamp(0.05, 8.0), RATE),
        }
        band
    };
    let bands: Vec<noot_dsp::Band> =
        bands.iter().enumerate().filter(|(_, band)| (band[0] as usize) < params.len()).map(set).collect();
    let hz = |i: usize| CURVE_FROM_HZ * (CURVE_TO_HZ / CURVE_FROM_HZ).powf(i as f32 / CURVE as f32);
    (0..=CURVE).map(|i| bands.iter().map(|band| band.lifts(hz(i), RATE)).sum()).collect()
}

/// The bands of an equaliser, side by side in order of frequency: an upright slider for how
/// much each is turned up or down, and under it its frequency and, where it has one, its
/// width. Those two are numbers that are dragged up and down. The curve that the bands add
/// up to is drawn behind the sliders. Twelve bands side by side leave little room: the
/// numbers are then written short, with no unit ("2.5k" for 2.50 kHz).
#[allow(clippy::too_many_arguments)]
fn bands(
    ui: &Ui,
    app: &mut App,
    theme: &Theme,
    module: &Module,
    params: &[Param],
    part: &Part,
    drawn: Rect,
    colour: Color32,
) {
    theme::well(ui.painter(), drawn, 6.0, theme.well, theme);
    let bands: &[[u32; 3]] = part.params.as_slice().as_chunks().0;
    let each = drawn.width() / bands.len().max(1) as f32;
    let short = each < SHORT_UNDER;
    let value = |param: usize| module.params.get(param).copied().unwrap_or(params[param].default);
    let tracks = drawn.top() + 12.0..=drawn.bottom() - 46.0;
    if let Some(about) = bands.first().and_then(|band| params.get(band[0] as usize)) {
        // As high as the sliders go: a lift of as much as a slider can give is at the top.
        let tall = tracks.end() - tracks.start();
        let place = |(i, db): (usize, f32)| {
            let x = drawn.left() + 6.0 + (drawn.width() - 12.0) * i as f32 / CURVE as f32;
            pos2(x, tracks.end() - to_knob(about, db.clamp(about.min, about.max)) * tall)
        };
        let line: Vec<Pos2> = curve(params, bands, value).into_iter().enumerate().map(place).collect();
        ui.painter().line(line, Stroke::new(1.5, mix(colour, 0.55, theme.well)));
    }
    let mut actions = Vec::new();
    for (n, band) in bands.iter().enumerate() {
        let (level, middle) = (band[0] as usize, drawn.left() + each * (n as f32 + 0.5));
        let track = Rect::from_x_y_ranges(middle - 2.0..=middle + 2.0, tracks.clone());
        let y = |knob: f32| track.bottom() - knob * track.height();
        let (at, flat) = (to_knob(&params[level], value(level)), to_knob(&params[level], 0.0));
        let painter = ui.painter();
        painter.rect_filled(track, 2.0, theme.line2);
        let reach = (each / 2.0).min(14.0);
        painter.hline(middle - reach + 2.0..=middle + reach - 2.0, y(flat), Stroke::new(1.0, theme.ink[3]));
        let moved = Rect::from_x_y_ranges(track.x_range(), y(at.max(flat))..=y(at.min(flat)));
        painter.rect_filled(moved, 2.0, colour);
        theme::cap(
            painter,
            Rect::from_center_size(pos2(middle, y(at)), vec2((each - 4.0).min(24.0), 10.0)),
            3.0,
            theme,
        );

        let id = Id::unique(("band", module.id, level));
        let slider = Rect::from_x_y_ranges(middle - reach..=middle + reach, track.y_range()).expand2(vec2(0.0, 6.0));
        let response = ui.interact(slider, id, Sense::click_and_drag());
        let to = |at: Pos2| [((track.bottom() - at.y) / track.height()).clamp(0.0, 1.0), 0.0];
        // A double click puts the band back to flat.
        if response.double_clicked() {
            actions.push(Action::SetParam { module: module.id, param: level, value: 0.0, done: true });
        } else if let Some(([knob, _], done)) = dragged_by(ui, id, &response, to) {
            let value = from_knob(&params[level], knob);
            actions.push(Action::SetParam { module: module.id, param: level, value, done });
        }
        let said = show_value(&params[level], value(level));
        let said = if short { said.replace(" dB", "") } else { said };
        text(ui.painter(), pos2(middle, drawn.top() + 6.0), Align2::CENTER_CENTER, &said, MONO.size(9.0), theme.ink[2]);
        for (line, param) in band[1..].iter().enumerate().filter(|(_, param)| **param != part::NONE) {
            let (param, centre) = (*param as usize, pos2(middle, drawn.bottom() - 32.0 + line as f32 * 16.0));
            actions.extend(number(ui, theme, module, &params[param], param, value(param), centre, short));
        }
    }
    actions.into_iter().for_each(|action| app.run(action));
}

/// Upright sliders side by side, one for each setting, as the drawbars of an organ are. Over
/// each is its value, as a bare number, and under it its name.
#[allow(clippy::too_many_arguments)]
fn sliders(
    ui: &Ui,
    app: &mut App,
    theme: &Theme,
    module: &Module,
    params: &[Param],
    part: &Part,
    drawn: Rect,
    colour: Color32,
) {
    theme::well(ui.painter(), drawn, 6.0, theme.well, theme);
    let shown = part.params.as_slice();
    let each = drawn.width() / shown.len().max(1) as f32;
    let mut actions = Vec::new();
    for (n, param) in shown.iter().map(|param| *param as usize).enumerate() {
        let about = &params[param];
        let value = module.params.get(param).copied().unwrap_or(about.default);
        let middle = drawn.left() + each * (n as f32 + 0.5);
        let track = Rect::from_x_y_ranges(middle - 2.0..=middle + 2.0, drawn.top() + 22.0..=drawn.bottom() - 24.0);
        let y = track.bottom() - to_knob(about, value) * track.height();
        let painter = ui.painter();
        painter.rect_filled(track, 2.0, theme.line2);
        // From the bottom, or from nothing where the value can go below it.
        let nothing = track.bottom() - to_knob(about, 0f32.clamp(about.min, about.max)) * track.height();
        painter.rect_filled(Rect::from_x_y_ranges(track.x_range(), y.min(nothing)..=y.max(nothing)), 2.0, colour);
        theme::cap(painter, Rect::from_center_size(pos2(middle, y), vec2((each - 4.0).min(24.0), 10.0)), 3.0, theme);

        let id = Id::unique(("slider", module.id, param));
        let reach = (each / 2.0).min(14.0);
        let slider = Rect::from_x_y_ranges(middle - reach..=middle + reach, track.y_range()).expand2(vec2(0.0, 6.0));
        let response = ui.interact(slider, id, Sense::click_and_drag());
        let to = |at: Pos2| [((track.bottom() - at.y) / track.height()).clamp(0.0, 1.0), 0.0];
        // A double click puts the slider back where it starts.
        if response.double_clicked() {
            actions.push(Action::SetParam { module: module.id, param, value: about.default, done: true });
        } else if let Some(([knob, _], done)) = dragged_by(ui, id, &response, to) {
            actions.push(Action::SetParam { module: module.id, param, value: from_knob(about, knob), done });
        }
        let (over, under) = (pos2(middle, drawn.top() + 10.0), pos2(middle, drawn.bottom() - 10.0));
        text(ui.painter(), over, Align2::CENTER_CENTER, &format!("{value:.1}"), MONO.size(9.0), theme.ink[2]);
        text(ui.painter(), under, Align2::CENTER_CENTER, about.name.as_str(), MONO.size(9.0), theme.ink[1]);
    }
    actions.into_iter().for_each(|action| app.run(action));
}

/// How many places along a shape of a table are drawn, and the most shapes that are drawn.
const ALONG: usize = 48;
const SHAPES_DRAWN: usize = 24;

/// What is drawn of a table: how many shapes it has, and some of them, each at a few places
/// along its turn.
type Thinned = std::sync::Arc<(usize, Vec<Vec<f32>>)>;

fn thinned(shapes: &[f32]) -> (usize, Vec<Vec<f32>>) {
    let count = shapes.len() / SHAPE;
    let drawn = count.min(SHAPES_DRAWN);
    let shape = |nth: usize| {
        let wave = &shapes[nth * (count - 1) / (drawn - 1).max(1) * SHAPE..][..SHAPE];
        (0..=ALONG).map(|place| wave[place * SHAPE / ALONG % SHAPE]).collect()
    };
    (count, (0..drawn).map(shape).collect())
}

/// A table of wave shapes: its shapes one behind another, the first at the front, and the
/// one that is playing lit. What comes back is written beside the name of the part: which
/// shape is playing, of how many.
#[allow(clippy::too_many_arguments)]
fn table(
    ui: &Ui,
    app: &App,
    theme: &Theme,
    module: &Module,
    params: &[Param],
    part: &Part,
    meter: usize,
    drawn: Rect,
    colour: Color32,
) -> String {
    theme::well(ui.painter(), drawn, 6.0, theme.well, theme);
    let switch = part.params.as_slice()[0] as usize;
    let chosen = module.params.get(switch).copied().unwrap_or(params[switch].default).round() as usize;
    // One of the tables that come with the program, or the one cut from the sample. What
    // is drawn of a table is worked out once and kept.
    let slot = module.samples.first().and_then(Option::as_ref);
    let sample = app.sample(module.id, 0).zip(slot).filter(|_| chosen >= NAMES.len());
    let kept = match sample {
        Some((_, slot)) => Id::unique(("table cut from", &slot.hash)),
        None if chosen < NAMES.len() => Id::unique(("table", chosen)),
        None => {
            let says = "Load a sound file into the sample slot below";
            text(ui.painter(), drawn.center(), Align2::CENTER_CENTER, says, BODY, theme.ink[2]);
            return String::new();
        }
    };
    let make = || match sample {
        Some((sample, _)) => std::sync::Arc::new(thinned(&cut(&sample.data[..sample.frames()]))),
        None => std::sync::Arc::new(thinned(&built_in(chosen))),
    };
    let table: Thinned = ui.data_mut(|d| d.get_temp_mut_or_insert_with(kept, make).clone());
    let (count, shapes) = (table.0, &table.1);
    if shapes.is_empty() {
        return String::new();
    }
    // Where the module says it is in the table.
    let position = app.reading(module.id, meter).clamp(0.0, 1.0);
    let lit = (position * (shapes.len() - 1) as f32).round() as usize;
    // Each shape is a little higher and further right than the one in front of it.
    let inner = drawn.shrink(8.0);
    let (wide, tall) = (inner.width() * 0.72, 34.0);
    let step = vec2(inner.width() - wide, -(inner.height() - tall)) / (shapes.len() - 1).max(1) as f32;
    let line = |nth: usize| -> Vec<Pos2> {
        let from = inner.left_bottom() + vec2(0.0, -tall / 2.0) + step * nth as f32;
        let place = |(at, value): (usize, &f32)| from + vec2(wide * at as f32 / ALONG as f32, -value * tall / 2.0);
        shapes[nth].iter().enumerate().map(place).collect()
    };
    // From the back to the front, and the one that is lit last, over the others.
    for nth in (0..shapes.len()).rev() {
        ui.painter().line(line(nth), Stroke::new(1.0, mix(colour, 0.3, theme.well)));
    }
    ui.painter().line(line(lit), Stroke::new(2.0, colour));
    format!("shape {} of {count}", (position * (count - 1) as f32).round() as usize + 1)
}

/// The wave of a long file across a rectangle: at each point across, a line from the lowest
/// to the highest the wave is there. `at` gives the time in the file, in seconds, at a
/// place across. Nothing is drawn before the file starts or after it ends.
pub fn long_wave(painter: &Painter, file: &LongFile, at: impl Fn(f32) -> f64, rect: Rect, ink: Color32) {
    let y = |value: f32| rect.center().y - value.clamp(-1.0, 1.0) * rect.height() / 2.0;
    let mut x = rect.left();
    while x < rect.right() {
        let (from, to) = (at(x), at(x + 1.0));
        if to > 0.0 && from < file.seconds() {
            // Half a point each way at the least, so that silence in the file is a thin line.
            let (low, high) = file.range(from..to);
            let tall = y(high).min(rect.center().y - 0.5)..=y(low).max(rect.center().y + 0.5);
            painter.vline(x + 0.5, tall, Stroke::new(1.0, ink));
        }
        x += 1.0;
    }
}

/// The long file that a module plays from the disk: its wave from end to end. What comes
/// back is written beside the name of the part: the name of the file, and how long it is.
fn file(ui: &Ui, app: &App, theme: &Theme, module: &Module, drawn: Rect, colour: Color32) -> String {
    theme::well(ui.painter(), drawn, 6.0, theme.well, theme);
    let says = |says: &str, ink: Color32| {
        text(&ui.painter().with_clip_rect(drawn), drawn.center(), Align2::CENTER_CENTER, says, BODY, ink);
        String::new()
    };
    let Some(slot) = module.samples.first().and_then(Option::as_ref) else {
        return says("Load a wav file into the slot below", theme.ink[2]);
    };
    let Some(file) = app.long_file(module.id) else {
        return match app.long_file_problem(module.id) {
            Some(_) => says(&format!("{} was not found", slot.name), theme.rec),
            None => says("Reading the file", theme.ink[2]),
        };
    };
    let inner = drawn.shrink(5.0);
    let at = |x: f32| ((x - inner.left()) / inner.width()) as f64 * file.seconds();
    long_wave(ui.painter(), file, at, inner, colour);
    let seconds = file.seconds().round() as u64;
    format!("{}, {}:{:02}", slot.name, seconds / 60, seconds % 60)
}

/// The row of a bank part that has the language of the words.
const LANGUAGE: f32 = 28.0;
/// How tall the voice bank of a module is drawn.
const BANK: f32 = 148.0 + LANGUAGE;

/// The voice bank of a module that sings with one: how its lines are typed, its voices, and
/// its pieces by name. Typing in the field finds the pieces with those letters in their
/// names, and a click on a piece puts it at the end of the slot that is chosen. What comes
/// back is written beside the name of the part: the name of the bank.
fn bank(
    ui: &mut Ui,
    app: &mut App,
    theme: &Theme,
    module: &Module,
    params: &[Param],
    drawn: Rect,
    editing: &mut Option<(Id, String)>,
) -> String {
    theme::well(ui.painter(), drawn, 6.0, theme.well, theme);
    let says = |ui: &Ui, says: &str, ink: Color32| {
        text(&ui.painter().with_clip_rect(drawn), drawn.center(), Align2::CENTER_CENTER, says, BODY, ink);
        String::new()
    };
    let Some(slot) = module.samples.first().and_then(Option::as_ref) else {
        return says(ui, "Load a voice bank into the slot below: its folder, or its zip file", theme.ink[2]);
    };
    let bank = match app.bank(module) {
        Some(Ok(bank)) => bank,
        Some(Err(why)) => return says(ui, &format!("{} {why}. The module is silent.", slot.file), theme.rec),
        None => return String::new(),
    };
    let (voice, param) = app.voice_of_bank(module, &bank);
    let inner = drawn.shrink(8.0);
    let (language, switch) = app.language_of_bank(module);
    let reads = bank.names.reads(language);
    let typed_as = match (bank.names.kind(), reads) {
        (Kind::Japanese, Kind::English) => "English words, sung with the nearest Japanese syllables",
        (Kind::English, Kind::Japanese) => "Japanese syllables, sung with the nearest English sounds",
        (Kind::Japanese, _) => "Japanese syllables: type kana or Latin letters (ka ze ga)",
        (Kind::English, _) => "English sounds: type English words",
        (Kind::Other, _) => "Type the names of its pieces, with a space between them",
    };
    let mut y = inner.top();
    // What the words are written in. A bank whose names are not read has no language.
    if let Some(switch) = switch.filter(|_| reads != Kind::Other) {
        let at = pos2(inner.left(), y + 11.0);
        let label = text(ui.painter(), at, Align2::LEFT_CENTER, "Words in", BODY, theme.ink[2]);
        let chosen = (reads == Kind::Japanese) as usize;
        let to = theme::segmented(ui, pos2(label.right() + 8.0, y - 2.0), &["English", "Japanese"], chosen, theme);
        if let Some(to) = to.filter(|to| *to != chosen) {
            app.run(Action::SetParam { module: module.id, param: switch, value: to as f32 + 1.0, done: true });
        }
        y += LANGUAGE;
    }
    text(ui.painter(), pos2(inner.left(), y + 7.0), Align2::LEFT_CENTER, typed_as, BODY, theme.ink[1]);
    y += 20.0;

    // The switch of the module chooses between as many voices as it has places.
    let places = params.get(param).map_or(1, |param| param.max as usize + 1);
    let voices: Vec<&str> = bank.bank.voices.iter().map(String::as_str).take(places).collect();
    if voices.len() > 1 {
        let to = theme::segmented(ui, pos2(inner.left(), y), &voices, voice, theme);
        if let Some(to) = to.filter(|to| *to != voice) {
            app.run(Action::SetParam { module: module.id, param, value: to as f32, done: true });
        }
        y += 32.0;
    }

    // The pieces of the voice by name: those with what is typed in the field in their names.
    let field = Id::unique(("find a piece", module.id));
    let looked_for: String = ui.data(|d| d.get_temp(field)).unwrap_or_default();
    let typed = match editing {
        Some((id, typed)) if *id == field => typed.clone(),
        _ => looked_for.clone(),
    };
    let label =
        text(ui.painter(), pos2(inner.left(), y + 12.0), Align2::LEFT_CENTER, "Find a piece", BODY, theme.ink[2]);
    let place = Rect::from_min_size(pos2(label.right() + 8.0, y), vec2(110.0, 24.0));
    if let Some(text) = theme::text_field(ui, field, place, &looked_for, editing) {
        ui.data_mut(|d| d.insert_temp(field, text));
    }
    let wanted = typed.trim().to_lowercase();
    let names = bank.names.of_voice(voice);
    let found: Vec<&str> = names.into_iter().filter(|name| name.to_lowercase().contains(&wanted)).collect();
    let chosen = app.view.slot.min(app.text_slots(module).saturating_sub(1));
    let (mut x, mut shown) = (place.right() + 10.0, 0);
    for name in &found {
        let wide = theme::width(ui.painter(), name, MONO.size(10.0)) + 14.0;
        if x + wide > inner.right() {
            (x, y) = (inner.left(), y + 26.0);
        }
        // The last row keeps room for how many more there are.
        let last_row = y + 52.0 > inner.bottom();
        if y + 24.0 > inner.bottom() || (last_row && x + wide > inner.right() - 70.0) {
            break;
        }
        let chip = Rect::from_min_size(pos2(x, y + 1.0), vec2(wide, 22.0));
        let response = ui.interact(chip, Id::unique(("piece", module.id, shown)), Sense::click());
        let fill = if response.hovered() { theme.m[2] } else { theme.m[3] };
        ui.painter().rect(chip, 11.0, fill, Stroke::new(1.0, theme.line2), egui::StrokeKind::Inside);
        text(ui.painter(), chip.center(), Align2::CENTER_CENTER, name, MONO.size(10.0), theme.ink[0]);
        if response.on_hover_text(format!("Click to put it at the end of slot {}", chosen + 1)).clicked() {
            // What is being typed in the slot is kept.
            let words = Id::unique(("words", module.id, chosen));
            let before = match editing.take() {
                Some((id, typed)) if id == words => typed,
                _ => module.text.get(chosen).cloned().unwrap_or_default(),
            };
            let text = format!("{before} /{name}/").trim_start().to_owned();
            app.run(Action::SetWords { module: module.id, slot: chosen, text, done: true });
        }
        (x, shown) = (x + wide + 5.0, shown + 1);
    }
    if shown < found.len() {
        let more = format!("and {} more", found.len() - shown);
        text(
            ui.painter(),
            inner.right_bottom() - vec2(0.0, 12.0),
            Align2::RIGHT_CENTER,
            &more,
            BODY.size(10.0),
            theme.ink[2],
        );
    }
    slot.name.clone()
}

/// The sample in the first slot, with the place that it is played from: a band for how far
/// around the place the sound is taken from, a line for the setting, which is dragged, and a
/// line for where the newest note is now. What comes back is written beside the name of the
/// part: the place, in seconds.
#[allow(clippy::too_many_arguments)]
fn place_in_sample(
    ui: &Ui,
    app: &mut App,
    theme: &Theme,
    module: &Module,
    params: &[Param],
    part: &Part,
    meter: usize,
    drawn: Rect,
    colour: Color32,
) -> String {
    theme::well(ui.painter(), drawn, 6.0, theme.well, theme);
    let slot = module.samples.first().and_then(Option::as_ref);
    let Some((sound, slot)) = app.sample(module.id, 0).cloned().zip(slot) else {
        let says = "Load a sound file into the sample slot below";
        text(ui.painter(), drawn.center(), Align2::CENTER_CENTER, says, BODY, theme.ink[2]);
        return String::new();
    };
    let inner = drawn.shrink(5.0);
    let painter = ui.painter().with_clip_rect(inner);
    let lane = Lane { rect: inner, frames: (0, sound.frames()) };
    // The place is in the part between the loop points, if there are any.
    let (start, end) = slot.loop_points.map_or((0, sound.frames()), |(start, end)| (start as usize, end as usize));
    let x = |place: f32| lane.x(start) + place * (lane.x(end) - lane.x(start));
    let [position, around] = [0, 1].map(|n| part.params.as_slice()[n] as usize);
    let value = |param: usize| module.params.get(param).copied().unwrap_or(params[param].default);
    let now = app.reading(module.id, meter).clamp(0.0, 1.0);
    let wide = value(around) * 0.001 * sound.rate as f32 / sound.frames().max(1) as f32 * inner.width();
    let band = Rect::from_x_y_ranges(x(now) - wide..=x(now) + wide, inner.y_range());
    painter.rect_filled(band, 0.0, mix(colour, 0.25, theme.well));
    if let Some(peaks) = app.peaks(&slot.hash) {
        lane.wave(&painter, &sound, &peaks, 0, mix(colour, 0.7, theme.well));
    }
    painter.vline(x(now), inner.y_range(), Stroke::new(1.0, theme.ink[0]));
    painter.vline(x(value(position)), inner.y_range(), Stroke::new(2.0, theme.accent));

    let id = Id::unique(("place", module.id, position));
    let response = ui.interact(drawn, id, Sense::click_and_drag());
    let to = |at: Pos2| [((at.x - x(0.0)) / (x(1.0) - x(0.0)).max(1.0)).clamp(0.0, 1.0); 2];
    let clicked = response.interact_pointer_pos().filter(|_| response.clicked()).map(|at| (to(at), true));
    if let Some(([place, _], done)) = dragged_by(ui, id, &response, to).or(clicked) {
        app.run(Action::SetParam { module: module.id, param: position, value: place, done });
    }
    format!("{:.2} s", (start as f32 + now * (end - start) as f32) / sound.rate as f32)
}

/// The recording that a module sings again: its wave, and over it the notes that were found,
/// with the pitch as it was sung and as it is heard. The notes of the key are light. A line is
/// where it plays.
/// Gives how many notes there are.
fn voice(ui: &Ui, app: &mut App, theme: &Theme, module: &Module, meter: usize, drawn: Rect, colour: Color32) -> String {
    let well = drawn.with_max_y(drawn.bottom() - UNDER_VOICE);
    let Some((sound, voice)) = app.sample(module.id, 0).cloned().zip(app.voice(module)) else {
        theme::well(ui.painter(), well, 6.0, theme.well, theme);
        let says = "Load a recording of one voice into the sample slot below";
        text(ui.painter(), well.center(), Align2::CENTER_CENTER, says, BODY, theme.ink[2]);
        return String::new();
    };
    theme::well(ui.painter(), well, 6.0, theme.well, theme);
    let inner = well.shrink(5.0);
    let painter = ui.painter().with_clip_rect(inner);
    let (found, notes) = (&voice.sung.found, &voice.notes().notes);
    let (low, high) = pitches(notes.iter().map(|note| note.pitch));
    let tall = inner.height() / (high - low + 1) as f32;
    let y = |pitch: f32| inner.bottom() - (pitch - low as f32 + 0.5) * tall;
    let x = |hop: f32| inner.left() + hop / found.pitch.len().max(1) as f32 * inner.width();
    let of_key = app.keys_for_voice(module.id)(0.0).notes;
    for step in (low..=high).filter(|step| of_key >> step.rem_euclid(12) & 1 == 1) {
        let line = Rect::from_x_y_ranges(inner.x_range(), y(step as f32 + 0.5)..=y(step as f32 - 0.5));
        painter.rect_filled(line.shrink2(vec2(0.0, 0.5)), 0.0, theme.well2);
    }
    let lane = Lane { rect: inner, frames: (0, sound.frames()) };
    let hash = module.samples.first().and_then(Option::as_ref).map(|slot| slot.hash.clone()).unwrap_or_default();
    if let Some(peaks) = app.peaks(&hash) {
        lane.wave(&painter, &sound, &peaks, 0, mix(colour, 0.2, theme.well));
    }
    // Tuned by its notes, it has a second line: the pitch that is heard.
    let tuned = if voice.by_pattern { Vec::new() } else { app.tuned(module, &voice, &[], noot_app::ALL_BEATS) };
    for note in notes {
        let across = x(note.start as f32)..=x(note.end as f32);
        let shape = Rect::from_x_y_ranges(across, y(note.pitch) - 5.0..=y(note.pitch) + 5.0);
        painter.rect(shape, 3.0, mix(colour, 0.45, theme.well), Stroke::new(1.0, colour), egui::StrokeKind::Inside);
        // As many points as there are to see.
        let points = (note.start..note.end).step_by((found.pitch.len() / inner.width() as usize).max(1));
        let line = |pitch: &[f32]| {
            let points = points.clone().filter(|hop| pitch[*hop] > 0.0);
            points.map(|hop| pos2(x(hop as f32), y(pitch[hop]))).collect::<Vec<_>>()
        };
        painter.line(line(&found.pitch), Stroke::new(1.2, theme.ink[2]));
        if !tuned.is_empty() {
            painter.line(line(&tuned), Stroke::new(1.5, theme.accent));
        }
    }
    for step in (low..=high).filter(|step| step.rem_euclid(12) == 0) {
        let at = pos2(inner.left() + 2.0, y(step as f32));
        text(&painter, at, Align2::LEFT_CENTER, &note_name(step), MONO.size(9.0), theme.ink[2]);
    }
    let now = app.reading(module.id, meter);
    if app.playing() && now >= 0.0 {
        let sung = voice.sung_there(now as f64 * found.pitch.len() as f64);
        painter.vline(x(sung as f32), inner.y_range(), Stroke::new(1.5, theme.accent));
    }
    let row = drawn.with_min_y(drawn.bottom() - UNDER_VOICE + 6.0);
    let make = Rect::from_min_size(row.min, vec2(190.0, 22.0));
    let make =
        theme::button(ui, Id::unique(("voice pattern", module.id)), make, "Make a pattern of its notes", false, theme);
    let place = make.rect;
    if make.on_hover_text("Each note on the nearest note of the key. The pattern then says what is sung").clicked() {
        app.run(Action::PatternOfVoice(module.id));
        app.run(Action::ShowTab(noot_app::Tab::Pattern));
    }
    let edit = Rect::from_min_size(place.right_top() + vec2(8.0, 0.0), vec2(100.0, 22.0));
    let open = app.view.voice.as_ref().is_some_and(|view| view.module == module.id);
    let edit = theme::button(ui, Id::unique(("voice notes", module.id)), edit, "Edit notes", open, theme);
    if edit.on_hover_text("Shows the notes in the place of the graph, to move them by hand").clicked() {
        app.run(if open { Action::CloseVoice } else { Action::EditVoice(module.id) });
    }
    match notes.len() {
        1 => "1 note".into(),
        many => format!("{many} notes"),
    }
}

/// The steps to draw, so that all these pitches are in view: at least an octave.
pub fn pitches(all: impl Iterator<Item = f32>) -> (i32, i32) {
    let (low, high) = all.fold((f32::MAX, f32::MIN), |(low, high), pitch| (low.min(pitch), high.max(pitch)));
    if low > high {
        return (54, 66);
    }
    let (low, high) = (low.round() as i32 - 2, high.round() as i32 + 2);
    let more = (12 - (high - low)).max(0);
    (low - more / 2, high + (more + 1) / 2)
}

/// What a slot of a looper does, in a word, and its colour.
fn in_a_word(does: u32, theme: &Theme) -> (&'static str, Color32) {
    match does {
        EMPTY => ("Empty", theme.ink[2]),
        RECORDING => ("Recording", theme.rec),
        PLAYING => ("Playing", theme.volume),
        OVERDUBBING => ("Adding", theme.accent),
        _ => ("Stopped", theme.ink[1]),
    }
}

/// The slots of a looper: for each, the wave of its loop and how far it has got, what it
/// does, its buttons, its volume, speed and direction, and the takes that are kept of it.
#[allow(clippy::too_many_arguments)]
fn loops(
    ui: &Ui,
    app: &mut App,
    theme: &Theme,
    module: &Module,
    params: &[Param],
    part: &Part,
    drawn: Rect,
    colour: Color32,
) {
    let mut actions = Vec::new();
    let volumes = part.params.as_slice();
    let press = |slot: usize, button: i32| Action::PressLoop { module: module.id, slot, button };
    let all = Rect::from_min_size(pos2(drawn.right() - 58.0, drawn.top() - NAME - 3.0), vec2(58.0, 18.0));
    if theme::button(ui, Id::unique("stop all loops"), all, "Stop all", false, theme).clicked() {
        actions.extend((0..volumes.len()).map(|slot| press(slot, looper::STOP)));
    }
    for (slot, volume) in volumes.iter().map(|volume| *volume as usize).enumerate() {
        let Some(now) = app.loop_now(module.id, slot) else { break };
        let top = drawn.left_top() + vec2(0.0, slot as f32 * LOOP);
        let painter = ui.painter();
        let (word, shade) = in_a_word(now.does, theme);
        text(painter, top + vec2(0.0, 13.0), Align2::LEFT_CENTER, &format!("{}", slot + 1), MONO, theme.ink[1]);

        // The loop, with a line where it is. A recording fills the place of it, bar by bar.
        let wave = Rect::from_min_size(top + vec2(16.0, 2.0), vec2(drawn.width() - 16.0 - 112.0, 22.0));
        theme::well(painter, wave, 4.0, theme.well, theme);
        let inner = wave.shrink(2.0);
        if now.does == RECORDING {
            let share = (now.beats / 16.0).fract();
            painter.rect_filled(
                inner.with_max_x(inner.left() + share * inner.width()),
                2.0,
                mix(theme.rec, 0.5, theme.well),
            );
        } else if let Some(hash) = module.samples[slot].as_ref().map(|sample| sample.hash.clone())
            && let Some((peaks, sound)) = app.peaks(&hash).zip(app.sample(module.id, slot).cloned())
        {
            let frame = |x: f32| ((x / inner.width()) as f64 * sound.frames() as f64) as usize;
            for x in 0..inner.width() as usize {
                let (low, high) =
                    peaks.range(&sound, 0, frame(x as f32)..frame(x as f32 + 1.0).max(frame(x as f32) + 1));
                let y = |value: f32| inner.center().y - value.clamp(-1.0, 1.0) * inner.height() / 2.0;
                let tall = y(high).min(inner.center().y - 0.5)..=y(low).max(inner.center().y + 0.5);
                painter.vline(inner.left() + x as f32 + 0.5, tall, Stroke::new(1.0, colour));
            }
        }
        if matches!(now.does, PLAYING | OVERDUBBING) {
            painter.vline(inner.left() + now.along * inner.width(), inner.y_range(), Stroke::new(2.0, shade));
        }

        // Its speed and its direction: a click goes to the next one.
        let value = |param: usize| module.params.get(param).copied().unwrap_or(params[param].default);
        let (speed, backwards) = (volume + volumes.len(), volume + 2 * volumes.len());
        let speeds = ["1/2", "x1", "x2"];
        let speed_now = (value(speed).round() as usize).min(2);
        let chips = [
            (speed, speeds[speed_now], speed_now != 1, ((speed_now + 1) % 3) as f32),
            (backwards, "REV", value(backwards) == 1.0, 1.0 - value(backwards)),
        ];
        for (n, (param, label, lit, next)) in chips.into_iter().enumerate() {
            let chip = Rect::from_min_size(wave.right_top() + vec2(4.0, n as f32 * 11.5), vec2(26.0, 10.5));
            let (fill, ink) = if lit { (theme.accent, Color32::WHITE) } else { (theme.m[2], theme.ink[2]) };
            painter.rect(chip, 3.0, fill, Stroke::new(1.0, theme.line2), egui::StrokeKind::Inside);
            text(painter, chip.center(), Align2::CENTER_CENTER, label, CAPS.size(7.5), ink);
            let response = ui.interact(chip, Id::unique(("loop chip", slot, n)), Sense::click());
            if response.clicked() {
                actions.push(Action::SetParam { module: module.id, param, value: next, done: true });
            }
            actions.extend(crate::graph::knob_menu(&response, app, theme, module.id, param, &params[param]));
        }

        let right = pos2(drawn.right(), top.y);
        text(painter, right + vec2(0.0, 8.0), Align2::RIGHT_CENTER, word, STRONG.size(11.0), shade);
        let beats = (now.beats * 100.0).round() / 100.0;
        let length = match now.does {
            _ if now.waits => "waits".to_string(),
            EMPTY => String::new(),
            _ => format!("{beats} {}", if beats == 1.0 { "beat" } else { "beats" }),
        };
        let written = right + vec2(0.0, 20.0);
        let written = text(painter, written, Align2::RIGHT_CENTER, &length, MONO.size(9.5), theme.ink[1]);
        if module.samples[slot].is_some() {
            let lasts = volume + 3 * volumes.len();
            let response = ui.interact(written.expand(3.0), Id::unique(("loop length", slot)), Sense::click());
            egui::Popup::menu(&response).show(|ui| {
                ui.set_min_width(170.0);
                theme::menu_heading(ui, theme, "THE LOOP LASTS");
                for beats in [0, 1, 2, 4, 8, 16, 32] {
                    let label = match beats {
                        0 => "As near as a whole beat".to_string(),
                        _ => noot_app::counted(beats, "beat"),
                    };
                    if theme::menu_row(ui, theme, &label, "", value(lasts) == beats as f32) {
                        let (value, done) = (beats as f32, true);
                        actions.push(Action::SetParam { module: module.id, param: lasts, value, done });
                    }
                }
            });
            response.on_hover_text("How many beats the loop lasts");
        }

        // The buttons. Record, play and stop have the signs they have everywhere.
        let mut x = top.x + 16.0;
        let buttons = [
            (looper::RECORD, "", 26.0, now.does == RECORDING, "Record: again to end it"),
            (looper::PLAY, "", 26.0, now.does == PLAYING, "Play"),
            (looper::STOP, "", 26.0, false, "Stop"),
            (looper::OVERDUB, "Add", 34.0, now.does == OVERDUBBING, "Add a layer to the loop: again to end it"),
            (looper::UNDO, "Undo", 42.0, false, "Undo the last layer or recording"),
            (looper::CLEAR, "Clear", 44.0, false, "Empty the slot: its takes are kept"),
        ];
        for (button, label, wide, lit, help) in buttons {
            let rect = Rect::from_min_size(pos2(x, top.y + 28.0), vec2(wide, 20.0));
            let response = theme::button(ui, Id::unique(("loop button", slot, button)), rect, label, lit, theme);
            let middle = rect.center();
            match button {
                looper::RECORD => _ = painter.circle_filled(middle, 4.5, theme.rec),
                looper::PLAY => {
                    let corners = [vec2(-3.5, -4.5), vec2(5.0, 0.0), vec2(-3.5, 4.5)].map(|corner| middle + corner);
                    painter.add(egui::Shape::convex_polygon(corners.to_vec(), theme.volume, Stroke::NONE));
                }
                looper::STOP => {
                    _ = painter.rect_filled(Rect::from_center_size(middle, vec2(8.0, 8.0)), 1.0, theme.ink[1]);
                }
                _ => {}
            }
            if response.clicked() {
                actions.push(press(slot, button));
            }
            response.on_hover_text(help);
            x = rect.right() + 3.0;
        }

        let about = &params[volume];
        let track = Rect::from_min_max(pos2(x + 8.0, top.y + 36.0), pos2(drawn.right() - 56.0, top.y + 40.0));
        let at = track.left() + to_knob(about, value(volume)) * track.width();
        painter.rect_filled(track, 2.0, theme.line2);
        painter.rect_filled(track.with_max_x(at), 2.0, colour);
        theme::cap(painter, Rect::from_center_size(pos2(at, track.center().y), vec2(9.0, 15.0)), 3.0, theme);
        let id = Id::unique(("loop volume", module.id, slot));
        let response = ui.interact(track.expand2(vec2(5.0, 8.0)), id, Sense::click_and_drag());
        let to = |at: Pos2| [((at.x - track.left()) / track.width()).clamp(0.0, 1.0), 0.0];
        if response.double_clicked() {
            actions.push(Action::SetParam { module: module.id, param: volume, value: about.default, done: true });
        } else if let Some(([knob, _], done)) = dragged_by(ui, id, &response, to) {
            actions.push(Action::SetParam { module: module.id, param: volume, value: from_knob(about, knob), done });
        }
        actions.extend(crate::graph::knob_menu(&response, app, theme, module.id, volume, about));
        response.on_hover_text(format!("Volume of slot {}: {}", slot + 1, show_value(about, value(volume))));

        let takes = Rect::from_min_size(pos2(drawn.right() - 46.0, top.y + 28.0), vec2(46.0, 20.0));
        let takes = theme::button(ui, Id::unique(("loop takes", slot)), takes, "Takes", false, theme);
        egui::Popup::menu(&takes).show(|ui| {
            ui.set_min_width(220.0);
            let listed = app.takes(module.id, slot);
            if listed.is_empty() {
                theme::menu_heading(ui, theme, "NOTHING RECORDED YET");
                return;
            }
            theme::menu_heading(ui, theme, &format!("TAKES OF SLOT {}", slot + 1));
            for take in listed {
                let there = module.samples[slot].as_ref().is_some_and(|sample| sample.hash == take.sample.hash);
                let about = if there { "in the slot".into() } else { format!("{} beats", take.beats) };
                if theme::menu_row(ui, theme, &format!("Take {}", take.number), &about, there) {
                    actions.push(Action::UseTake { module: module.id, slot, number: take.number });
                }
            }
            ui.separator();
            for (player, clips) in [("clip", true), ("sample", false)] {
                if theme::menu_row(ui, theme, &format!("Put the loop in a new {player} player"), "", false) {
                    actions.push(Action::TakeToPlayer { module: module.id, slot, clips });
                }
            }
        });
    }
    actions.into_iter().for_each(|action| app.run(action));
}

/// What is linked to a port of a module, to name a row or a column of a grid by.
fn linked_to(app: &App, module: &Module, port: usize, output: bool) -> Option<String> {
    let doc = app.doc();
    let link = doc.links.iter().filter(|link| link.kind == noot_doc::LinkKind::Audio).find(|link| match output {
        true => (link.from, link.from_port) == (module.id, port),
        false => (link.to, link.to_port) == (module.id, port),
    })?;
    let other = if output { link.to } else { link.from };
    // What is in a group is known by the name of the group.
    let name = app.name_of(doc.module(other)?.group.unwrap_or(other));
    let several =
        doc.module(other).and_then(|m| app.descriptor(&m.kind)).is_some_and(|d| d.outputs.as_slice().len() > 1);
    Some(if several && !output { format!("{name} {}", link.from_port + 1) } else { name })
}

/// The slots of a looper as pads for the stage: a click is the button of the slot, and under
/// each are stop, undo and clear.
pub fn loop_buttons(
    ui: &Ui,
    app: &App,
    theme: &Theme,
    module: &Module,
    part: &Part,
    area: Rect,
    live: bool,
) -> Option<Action> {
    let (slots, painter) = (part.params.as_slice().len(), ui.painter());
    let sense = if live { Sense::click() } else { Sense::hover() };
    // As many in a row as makes them nearest to square.
    let rows = (1..=slots).min_by_key(|rows| {
        let (wide, tall) = (area.width() / slots.div_ceil(*rows) as f32, area.height() / *rows as f32);
        (wide - tall).abs() as i32
    })?;
    let columns = slots.div_ceil(rows);
    let each = vec2(area.width() / columns as f32, area.height() / rows as f32);
    let mut action = None;
    for slot in 0..slots {
        let now = app.loop_now(module.id, slot)?;
        let (word, shade) = in_a_word(now.does, theme);
        let corner = area.min + vec2((slot % columns) as f32 * each.x, (slot / columns) as f32 * each.y);
        let pad = Rect::from_min_size(corner, each).shrink(3.0);
        let face = pad.with_max_y(pad.bottom() - 22.0);
        let mut press = |id: &str, rect: Rect, button: i32| {
            let response = ui.interact(rect, Id::unique(("pad", module.id, slot, id.to_string())), sense);
            if response.clicked() {
                action = Some(Action::PressLoop { module: module.id, slot, button });
            }
            response
        };
        theme::cap(painter, face, 6.0, theme);
        if now.does != EMPTY {
            painter.rect_filled(face.shrink(1.0), 5.0, mix(shade, 0.25, theme.m[1]));
            let got_to = face.shrink(1.0).with_max_x(face.left() + 1.0 + now.along * (face.width() - 2.0));
            painter.rect_filled(got_to, 5.0, mix(shade, 0.6, theme.m[1]));
        }
        let middle = face.center();
        text(painter, middle - vec2(0.0, 9.0), Align2::CENTER_CENTER, &format!("{}", slot + 1), STRONG, theme.ink[0]);
        let says = if now.waits { "waits" } else { word };
        text(painter, middle + vec2(0.0, 8.0), Align2::CENTER_CENTER, says, BODY.size(11.0), theme.ink[0]);
        press("button", face, looper::BUTTON).on_hover_text("Records, plays and adds a layer");
        let small = [("Stop", looper::STOP), ("Undo", looper::UNDO), ("Clear", looper::CLEAR)];
        for (n, (label, button)) in small.into_iter().enumerate() {
            let wide = pad.width() / 3.0;
            let left = pad.left() + n as f32 * wide;
            let rect = Rect::from_x_y_ranges(left..=left + wide - 2.0, pad.bottom() - 18.0..=pad.bottom());
            let over = press(label, rect, button).hovered();
            painter.rect_filled(rect, 4.0, if over { theme.m[3] } else { theme.m[2] });
            text(painter, rect.center(), Align2::CENTER_CENTER, label, CAPS.size(8.0), theme.ink[1]);
        }
    }
    action
}

/// A grid of levels: a click switches a square fully on or off, and a drag along it sets its
/// level.
#[allow(clippy::too_many_arguments)]
pub fn squares(
    ui: &Ui,
    app: &App,
    theme: &Theme,
    module: &Module,
    params: &[Param],
    part: &Part,
    drawn: Rect,
    colour: Color32,
) -> Vec<Action> {
    const NAMES: f32 = 92.0;
    // On a desk the squares fill the room there is.
    let rows = part.params.as_slice().len() / part.full.max(1.0) as usize;
    let row_tall = (drawn.height() - NAMES_OVER) / rows.max(1) as f32;
    let mut actions = Vec::new();
    let columns = part.full.max(1.0) as usize;
    let wide = (drawn.width() - NAMES) / columns as f32;
    let painter = ui.painter();
    let short = |name: String, wide: f32| {
        let fits = |name: &str| theme::width(painter, name, CAPS.size(9.0)) <= wide;
        let letters = name.chars().count();
        (0..=letters).rev().map(|n| name.chars().take(n).collect::<String>()).find(|name| fits(name)).unwrap_or(name)
    };
    for column in 0..columns {
        let letter = char::from(b'A' + column as u8).to_string();
        let name = short(linked_to(app, module, column, true).unwrap_or(letter).to_uppercase(), wide - 4.0);
        let at = drawn.left_top() + vec2(NAMES + (column as f32 + 0.5) * wide, 8.0);
        text(painter, at, Align2::CENTER_CENTER, &name, CAPS.size(9.0), theme.ink[1]);
    }
    for (n, param) in part.params.as_slice().iter().map(|param| *param as usize).enumerate() {
        let (row, column) = (n / columns, n % columns);
        let top = drawn.left_top() + vec2(0.0, NAMES_OVER + row as f32 * row_tall);
        if column == 0 {
            let name = linked_to(app, module, row, false).unwrap_or(format!("in {}", row + 1));
            let name = short(name.to_uppercase(), NAMES - 8.0);
            text(painter, top + vec2(0.0, row_tall / 2.0), Align2::LEFT_CENTER, &name, CAPS.size(9.0), theme.ink[1]);
        }
        let square =
            Rect::from_min_size(top + vec2(NAMES + column as f32 * wide, 1.0), vec2(wide - 4.0, row_tall - 3.0));
        let about = &params[param];
        // While a saved slot plays, the grid shows what the slot holds.
        let set = module.params.get(param).copied().unwrap_or(about.default);
        let value = app.saved_at(module.id, param).unwrap_or(set);
        let id = Id::unique(("square", module.id, param));
        let response = ui.interact(square, id, Sense::click_and_drag());
        theme::well(painter, square, 4.0, theme.well, theme);
        let share = to_knob(about, value);
        painter.rect_filled(
            square.shrink(1.0).with_max_x(square.left() + 1.0 + share * (square.width() - 2.0)),
            3.0,
            colour,
        );
        if share > 0.0 && share < 1.0 {
            let shown = format!("{value:.0}%");
            text(painter, square.center(), Align2::CENTER_CENTER, &shown, MONO.size(9.0), theme.ink[0]);
        }
        let to = |at: Pos2| [((at.x - square.left()) / square.width()).clamp(0.0, 1.0), 0.0];
        if response.clicked() {
            let value = if value > 0.0 { about.min } else { about.max };
            actions.push(Action::SetParam { module: module.id, param, value, done: true });
        } else if let Some(([knob, _], done)) = dragged_by(ui, id, &response, to) {
            actions.push(Action::SetParam { module: module.id, param, value: from_knob(about, knob), done });
        }
        actions.extend(crate::graph::knob_menu(&response, app, theme, module.id, param, about));
    }
    actions
}

/// Numbered slots of saved settings: a button for each, and the knob of the switch that
/// selects the one that plays. A click on a slot with something in it selects it. A click on
/// an empty slot, or a click with Shift on any slot, saves the settings as they stand into it.
fn slots(ui: &mut Ui, app: &mut App, theme: &Theme, module: &Module, params: &[Param], part: &Part, drawn: Rect) {
    let switch = part.params.as_slice()[0] as usize;
    let Some(about) = params.get(switch) else { return };
    let count = about.labels.as_slice().len().saturating_sub(1);
    let knob = crate::graph::CELL.x;
    let plays = app.slot_now(module.id).map(|(slot, _)| slot);
    let each = (drawn.width() - knob - 4.0) / count.max(1) as f32;
    for slot in 0..count {
        let rect = Rect::from_min_size(drawn.left_top() + vec2(slot as f32 * each, 10.0), vec2(each - 4.0, 26.0));
        let saved = module.saved.get(slot).is_some_and(Option::is_some);
        let (id, number) = (Id::unique(("slot", module.id, slot)), (slot + 1).to_string());
        let mut button = if saved {
            theme::button(ui, id, rect, &number, plays == Some(slot), theme)
        } else {
            // An empty slot has no face.
            let button = ui.interact(rect, id, Sense::click());
            let edge = if button.hovered() { theme.ink[2] } else { theme.m[4] };
            ui.painter().rect_stroke(rect, 5.0, Stroke::new(1.0, edge), egui::StrokeKind::Inside);
            text(ui.painter(), rect.center(), Align2::CENTER_CENTER, &number, BODY, theme.ink[2]);
            button
        };
        let save = Action::SaveSlot { module: module.id, slot };
        if button.clicked() {
            let select = Action::SetParam { module: module.id, param: switch, value: (slot + 1) as f32, done: true };
            let shift = ui.input(|i| i.modifiers.shift);
            app.run(if saved && !shift { select } else { save.clone() });
        }
        let mut chosen = None;
        button.context_menu(|ui| {
            ui.set_min_width(220.0);
            if theme::menu_row(ui, theme, &format!("Save to slot {number}"), "", false) {
                chosen = Some(save.clone());
            }
            if saved && theme::menu_row(ui, theme, &format!("Clear slot {number}"), "", false) {
                chosen = Some(Action::ClearSlot { module: module.id, slot });
            }
        });
        chosen.into_iter().for_each(|action| app.run(action));
        if !app.settings().no_tooltips {
            let hint = match saved {
                true => "A click plays this slot. Shift and a click saves over it.",
                false => "Empty. A click saves here.",
            };
            button = button.on_hover_text(hint);
        }
        let _ = button;
    }
    let hint = drawn.left_top() + vec2(0.0, 52.0);
    text(
        ui.painter(),
        hint,
        Align2::LEFT_CENTER,
        "A click plays a slot. Shift and a click saves to it.",
        SMALL,
        theme.ink[2],
    );
    // The switch is a knob here, with all that a knob of the panel has.
    let from = pos2(drawn.right() - knob, drawn.top());
    crate::graph::settings_rows(ui, app, theme, module, params, from, 4.0 * knob, &[], &[switch], "");
}

/// A switch as a button that is held: the setting is on for as long as the button is pressed.
/// A press with Shift keeps it on (`theme::held`).
fn hold(ui: &mut Ui, app: &mut App, theme: &Theme, module: &Module, params: &[Param], part: &Part, drawn: Rect) {
    let switch = part.params.as_slice()[0] as usize;
    let Some(param) = params.get(switch) else { return };
    let set = module.params.get(switch).copied().unwrap_or(0.0);
    let on = app.moved(module.id, switch).unwrap_or(set) >= 0.5;
    let name = param.name.as_str();
    let label = name[..1].to_uppercase() + &name[1..];
    let rect = Rect::from_min_size(drawn.left_top() + vec2(0.0, 1.0), vec2(drawn.width(), 24.0));
    let id = Id::unique(("hold", module.id, switch));
    let mut button = theme::button(ui, id, rect, &label, on, theme);
    if !app.settings().no_tooltips {
        button =
            button.on_hover_text("On while it is held. Shift and a click keeps it down: the next click lets it go.");
    }
    // The left button of the mouse holds it. The right one opens the menu a knob has.
    // A press of a button that is kept down changes nothing until the mouse lets go.
    if let Some((to, done)) = theme::held(ui, &button).filter(|(to, done)| *to != on || *done) {
        app.run(Action::SetParam { module: module.id, param: switch, value: to as u8 as f32, done });
    }
    let chosen = crate::graph::knob_menu(&button, app, theme, module.id, switch, param);
    chosen.into_iter().for_each(|action| app.run(action));
}

/// The switch of a module that records into a sample slot, and the slot, as a button that
/// opens the choices: every slot of the modules that keep samples. Gives what it does now.
fn recorder(ui: &mut Ui, app: &mut App, theme: &Theme, module: &Module, part: &Part, drawn: Rect) -> String {
    let switch = part.params.as_slice()[0] as usize;
    let set = module.params.get(switch).copied().unwrap_or(0.0);
    let on = (app.moved(module.id, switch).unwrap_or(set) >= 0.5) as usize;
    let choices = ["off", "on"];
    if let Some(to) = theme::segmented(ui, drawn.left_top(), &choices, on, theme).filter(|to| *to != on) {
        app.run(Action::SetParam { module: module.id, param: switch, value: to as f32, done: true });
    }
    // A module with one slot is named alone.
    let named = |app: &App, into: noot_doc::Id, slot: usize, slots: usize| match slots {
        1 => app.name_of(into),
        _ => format!("{}, slot {}", app.name_of(into), slot + 1),
    };
    let takes = app.takes_recordings();
    let slots_of = |into: noot_doc::Id| takes.iter().find(|(id, _)| *id == into).map_or(1, |(_, slots)| *slots);
    let now = match module.records_into {
        Some((into, slot)) => named(app, into, slot, slots_of(into)),
        None => "Choose a sample slot".into(),
    };
    let left = drawn.left() + theme::segmented_width(ui.painter(), &choices) + 8.0;
    let rect = Rect::from_min_max(pos2(left, drawn.top() + 1.0), pos2(drawn.right(), drawn.top() + 25.0));
    let button = theme::button(ui, Id::unique(("records into", module.id)), rect, "", false, theme);
    let ink = if module.records_into.is_some() { theme.ink[0] } else { theme.ink[2] };
    theme::text_within(ui.painter(), rect.center(), Align2::CENTER_CENTER, &now, BODY, ink, rect.width() - 12.0, 1);
    let mut chosen = None;
    egui::Popup::menu(&button).show(|ui| {
        ui.set_min_width(300.0);
        theme::menu_heading(ui, theme, &format!("{} RECORDS INTO", module.name.to_uppercase()));
        ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
            if theme::menu_row(ui, theme, "No slot", "a recording is not kept", module.records_into.is_none()) {
                chosen = Some(None);
            }
            for &(into, slots) in &takes {
                let samples = app.doc().module(into).map(|m| m.samples.clone()).unwrap_or_default();
                for slot in 0..slots {
                    let holds = samples.get(slot).and_then(Option::as_ref).map_or("empty", |sample| &sample.name);
                    let to = Some((into, slot));
                    if theme::menu_row(ui, theme, &named(app, into, slot, slots), holds, module.records_into == to) {
                        chosen = Some(to);
                    }
                }
            }
        });
    });
    if let Some(into) = chosen.filter(|into| *into != module.records_into) {
        app.run(Action::RecordInto { module: module.id, into });
    }
    button.on_hover_text("The sample slot that is overwritten with the recording when the switch goes off");
    app.recording_into(module.id).map_or(String::new(), |seconds| format!("recording {seconds:.1} s"))
}

/// What the box of a looper, of a routing matrix and of a sample recorder show on the floor in
/// the place of knobs: the slots, each beside its output, as buttons that record, play and
/// add; the squares of the grid, which a click switches on and off; and the switch.
pub fn on_the_box(ui: &Ui, app: &App, theme: &Theme, module: &Module, body: Rect, actions: &mut Vec<Action>) {
    let (painter, colour) = (ui.painter(), theme::colour(module.colour));
    // As the ports beside them.
    let middle = |row: usize| body.top() + 8.0 + row as f32 * 13.0;
    for part in app.view_parts(&module.kind) {
        match part.kind {
            part::LOOPS => {
                for slot in 0..part.params.as_slice().len() {
                    let Some(now) = app.loop_now(module.id, slot) else { break };
                    let (word, shade) = in_a_word(now.does, theme);
                    let rect = Rect::from_x_y_ranges(
                        body.left() + 26.0..=body.right() - 14.0,
                        middle(slot) - 5.0..=middle(slot) + 5.0,
                    );
                    painter.rect_filled(rect, 3.0, theme.m[2]);
                    if now.does != EMPTY {
                        painter.rect_filled(rect, 3.0, mix(shade, 0.3, theme.m[1]));
                        painter.rect_filled(rect.with_max_x(rect.left() + now.along * rect.width()), 3.0, shade);
                    }
                    let says = if now.waits { "waits" } else { word };
                    text(painter, rect.center(), Align2::CENTER_CENTER, says, CAPS.size(7.5), theme.ink[0]);
                    let number = pos2(body.left() + 18.0, middle(slot));
                    text(
                        painter,
                        number,
                        Align2::CENTER_CENTER,
                        &format!("{}", slot + 1),
                        MONO.size(9.0),
                        theme.ink[1],
                    );
                    let response = ui.interact(rect, Id::unique(("box loop", module.id, slot)), Sense::click());
                    if response.clicked() {
                        actions.push(Action::PressLoop { module: module.id, slot, button: looper::BUTTON });
                    }
                    response.on_hover_text("The button of this slot: record, play, add a layer");
                }
            }
            part::RECORDER => {
                let switch = part.params.as_slice()[0] as usize;
                let set = module.params.get(switch).copied().unwrap_or(0.0);
                let on = app.moved(module.id, switch).unwrap_or(set) >= 0.5;
                let rect = Rect::from_center_size(body.center() - vec2(0.0, 6.0), vec2(body.width() - 40.0, 22.0));
                let says = if on { "Recording" } else { "Record" };
                if theme::button(ui, Id::unique(("box record", module.id)), rect, says, on, theme).clicked() {
                    let value = if on { 0.0 } else { 1.0 };
                    actions.push(Action::SetParam { module: module.id, param: switch, value, done: true });
                }
            }
            part::GRID => {
                let columns = part.full.max(1.0) as usize;
                let wide = (body.width() - 36.0) / columns as f32;
                for (n, param) in part.params.as_slice().iter().map(|param| *param as usize).enumerate() {
                    let left = body.left() + 18.0 + (n % columns) as f32 * wide;
                    let row = middle(n / columns);
                    let square = Rect::from_x_y_ranges(left + 1.5..=left + wide - 1.5, row - 5.0..=row + 5.0);
                    let set = module.params.get(param).copied().unwrap_or(0.0);
                    let value = app.saved_at(module.id, param).unwrap_or(set);
                    painter.rect_filled(square, 3.0, mix(colour, value / 100.0, theme.m[3]));
                    if ui.interact(square, Id::unique(("box square", module.id, param)), Sense::click()).clicked() {
                        let value = if value > 0.0 { 0.0 } else { 100.0 };
                        actions.push(Action::SetParam { module: module.id, param, value, done: true });
                    }
                }
            }
            _ => {}
        }
    }
}

/// A band of an equaliser that is narrower than this has its numbers written short.
const SHORT_UNDER: f32 = 48.0;

/// A frequency or a width with no unit, for a narrow band: "400", "2.5k", "1.5".
fn short_number(about: &Param, value: f32) -> String {
    match about.unit.as_str() {
        "Hz" if value >= 999.5 => format!("{:.1}k", value / 1000.0).replace(".0k", "k"),
        "Hz" => format!("{value:.0}"),
        _ => format!("{value:.1}"),
    }
}

/// A setting as a number that is dragged up and down, as a dial is.
#[allow(clippy::too_many_arguments)]
fn number(
    ui: &Ui,
    theme: &Theme,
    module: &Module,
    about: &Param,
    param: usize,
    value: f32,
    centre: Pos2,
    short: bool,
) -> Option<Action> {
    let said = match short {
        true => short_number(about, value),
        false => show_value(about, value).replace(" octaves", " oct"),
    };
    let written = text(ui.painter(), centre, Align2::CENTER_CENTER, &said, MONO.size(10.0), theme.ink[0]);
    let id = Id::unique(("band number", module.id, param));
    let response = ui.interact(written.expand2(vec2(6.0, 2.0)), id, Sense::click_and_drag());
    match theme::dragged_to(ui, id, &response, to_knob(about, value))? {
        theme::Turn::To(at, done) => {
            Some(Action::SetParam { module: module.id, param, value: from_knob(about, at), done })
        }
        theme::Turn::Reset => Some(Action::SetParam { module: module.id, param, value: about.default, done: true }),
    }
}

/// Where the height that the lines of words of a module needed is kept between frames.
fn words_height(module: &Module) -> Id {
    Id::unique(("words height", module.id))
}

/// How long a line lasts, as it is written beside its slot.
fn length_of(line: &Reading) -> String {
    match line.length() {
        _ if line.notes.is_empty() => String::new(),
        (0.0, true) => "held".into(),
        (steps, true) => format!("{steps} + held"),
        (steps, false) => format!("{steps} steps"),
    }
}

/// How tall a row of the list of slots is, the picture of a line, and a row of its words.
const SLOT_ROW: f32 = 24.0;
const ROLL: f32 = 120.0;
const WORD_ROW: f32 = 26.0;

/// The lines of words of a module that sings. The slots that are in use are listed, with
/// one more to type in. The slot that is chosen has a field for its words, and under the
/// list is how it will be sung: each word with its sounds, and a picture of the syllables
/// with the pitch and the length of each. A click on a word opens a field to put it right.
#[allow(clippy::too_many_arguments)]
fn words(
    ui: &mut Ui,
    app: &mut App,
    theme: &Theme,
    module: &Module,
    part: &Part,
    drawn: Rect,
    colour: Color32,
    editing: &mut Option<(Id, String)>,
) {
    let slots = part.params.as_slice().first().map_or(0, |slots| *slots as usize);
    let chosen = app.view.slot.min(slots.saturating_sub(1));
    let in_use = module.text.iter().filter(|text| !text.is_empty()).count();
    let rows = (module.text.len() + 1).max(chosen + 1).min(slots);
    let used = format!("{in_use} of {slots} in use");
    let right = pos2(drawn.right(), drawn.top() - NAME + 7.0);
    let count = text(ui.painter(), right, Align2::RIGHT_CENTER, &used, MONO.size(10.0), theme.ink[1]);
    let open = Rect::from_center_size(pos2(count.left() - 40.0, right.y), vec2(56.0, 18.0));
    let notepad = Id::unique(("lyrics", module.id));
    let button = theme::button(ui, Id::unique(("open lyrics", module.id)), open, "Lyrics", false, theme);
    if button.on_hover_text("All the slots as the lines of a notepad, to type or paste lyrics into").clicked() {
        ui.data_mut(|d| d.insert_temp(notepad, module.text.join("\n")));
    }
    lyrics(ui, app, theme, module, slots, notepad);

    let list = Rect::from_min_size(drawn.min, vec2(drawn.width(), rows as f32 * SLOT_ROW + 8.0));
    theme::well(ui.painter(), list, 6.0, theme.well, theme);
    let field = Id::unique(("words", module.id, chosen));
    // The words of the chosen slot as they are being typed: its reading follows the typing.
    let typed = match editing {
        Some((id, typed)) if *id == field => typed.clone(),
        _ => module.text.get(chosen).cloned().unwrap_or_default(),
    };
    let said = app.doc().said.clone();
    // A slot can be sung one syllable for each note of its track, where a track has a slot.
    let tracks_have_slots = app.track_slot(module, 0).is_some();
    let by_note = |slot: usize| tracks_have_slots && module.by_note.contains(&slot);
    for slot in 0..rows {
        let row =
            Rect::from_min_size(list.min + vec2(4.0, 4.0 + slot as f32 * SLOT_ROW), vec2(list.width() - 8.0, SLOT_ROW));
        let written = module.text.get(slot).map_or("", String::as_str);
        let words =
            Rect::from_min_max(pos2(row.left() + 24.0, row.top() + 1.0), pos2(row.right() - 76.0, row.bottom() - 1.0));
        if slot == chosen {
            ui.painter().rect_filled(row, 5.0, theme.sel2);
            if let Some(text) = theme::text_field(ui, field, words, written, editing) {
                app.run(Action::SetWords { module: module.id, slot, text, done: true });
            }
        } else {
            let response = ui.interact(row, Id::unique(("slot", module.id, slot)), Sense::click());
            if response.hovered() {
                ui.painter().rect_filled(row, 5.0, theme.m[2]);
            }
            if response.clicked() {
                app.run(Action::SelectSlot(slot));
            }
            let (shown, ink) = if written.is_empty() { ("empty", theme.ink[3]) } else { (written, theme.ink[0]) };
            let clipped = ui.painter().with_clip_rect(words);
            text(&clipped, words.left_center() + vec2(6.0, 0.0), Align2::LEFT_CENTER, shown, BODY, ink);
        }
        let number = (slot + 1).to_string();
        text(ui.painter(), row.left_center() + vec2(6.0, 0.0), Align2::LEFT_CENTER, &number, MONO, theme.ink[2]);
        let line = app.read_line(module, slot, if slot == chosen { &typed } else { written }).reading;
        let length = if by_note(slot) && !line.notes.is_empty() { "by note".into() } else { length_of(&line) };
        text(
            ui.painter(),
            row.right_center() - vec2(6.0, 0.0),
            Align2::RIGHT_CENTER,
            &length,
            MONO.size(10.0),
            theme.ink[1],
        );
    }

    // What the marks in a line mean.
    let mut y = list.bottom() + 12.0;
    let bank = app.bank(module).and_then(Result::ok);
    let marks = [
        "[C4:3] a pitch and a length in steps    [E4-F4:3] a slide",
        match bank {
            Some(_) => "(Aah) sung when the key is let go    /- ka/ a piece of the bank by its name",
            None => "(Aah) sung when the key is let go    /m ee/ sounds",
        },
        ", a pause with a breath    . a silent pause    ,[:3] three steps long",
    ];
    for line in marks {
        text(ui.painter(), pos2(drawn.left(), y), Align2::LEFT_CENTER, line, BODY.size(10.0), theme.ink[2]);
        y += 14.0;
    }

    let sung = app.read_line(module, chosen, &typed);
    let line = &sung.reading;
    y += 12.0;
    let heading = format!("HOW SLOT {} WILL BE SUNG", chosen + 1);
    text(ui.painter(), pos2(drawn.left(), y), Align2::LEFT_CENTER, &heading, CAPS, theme.ink[2]);
    let breaths = app.takes_breaths(module);
    let syllables = line.notes.iter().filter(|note| !note.sounds.is_empty() || (breaths && note.breath)).count();
    let length = match by_note(chosen) {
        _ if line.notes.is_empty() => {
            let language = app.language_of_bank(module).0;
            format!("no words: it sings \"{}\"", bank.map_or("ah", |bank| bank.names.with_no_words(language)))
        }
        true => format!("{syllables} syllables"),
        false => length_of(line),
    };
    text(ui.painter(), pos2(drawn.right(), y), Align2::RIGHT_CENTER, &length, MONO.size(10.0), theme.ink[1]);
    y += 12.0;
    // Where the tune comes from: the marks in the line, or the notes of the track.
    if tracks_have_slots {
        let ways = ["Marks in the text", "A note for each syllable"];
        let way = theme::segmented(ui, pos2(drawn.left(), y), &ways, by_note(chosen) as usize, theme);
        if let Some(way) = way.filter(|way| *way != by_note(chosen) as usize) {
            app.run(Action::SingByNote { module: module.id, slot: chosen, on: way == 1 });
        }
        // The way of this slot for every slot: an effect W goes to a slot that is sung its own way.
        let all = Rect::from_min_max(pos2(drawn.right() - 62.0, y + 1.0), pos2(drawn.right(), y + 25.0));
        let button = theme::button(ui, Id::unique(("all slots", module.id)), all, "All slots", false, theme);
        if button.on_hover_text("Sets every slot to be sung the way this slot is").clicked() {
            app.run(Action::SingAllByNote { module: module.id, on: by_note(chosen) });
        }
        y += 34.0;
    }

    // Each word with the sounds it was read as. A word the dictionary did not have is a
    // guess, and has a question mark. A word that was put right is outlined.
    let saying = Id::unique(("say as", module.id));
    let mut put_right = ui.data(|d| d.get_temp::<Option<String>>(saying)).flatten();
    let (mut x, mut any) = (drawn.left(), false);
    // The words of a bank that is not sung with the sounds of English are not put right.
    for (n, word) in line.words.iter().enumerate().filter(|_| sung.put_right) {
        let sounds = noot_sung::spelled_out(&word.syllables);
        let small = word.letters.to_lowercase();
        // Sounds that were typed between slashes are what they say, and are not put right.
        let was_typed = word.letters.contains([' ', '-']) || word.letters == sounds;
        let fixed = said.contains_key(&small);
        let label = format!("{}{}", word.letters, if word.by_rule { " ?" } else { "" });
        let wide = theme::width(ui.painter(), &label, STRONG.size(11.0))
            + if was_typed { 0.0 } else { theme::width(ui.painter(), &sounds, MONO.size(10.0)) + 6.0 }
            + 16.0;
        if x + wide > drawn.right() && x > drawn.left() {
            (x, y) = (drawn.left(), y + WORD_ROW);
        }
        let chip = Rect::from_min_size(pos2(x, y), vec2(wide, WORD_ROW - 4.0));
        let response = ui.interact(chip, Id::unique(("word", module.id, n)), Sense::click());
        let open = put_right.as_deref() == Some(&small);
        let (fill, line_colour) = match (open || fixed, word.by_rule) {
            (true, _) => (theme.sel2, theme.sel),
            (_, true) => (theme.accent2, theme.accent),
            _ => (if response.hovered() { theme.m[2] } else { theme.well }, theme.line2),
        };
        ui.painter().rect(chip, 11.0, fill, Stroke::new(1.0, line_colour), egui::StrokeKind::Inside);
        let end = text(
            ui.painter(),
            chip.left_center() + vec2(8.0, 0.0),
            Align2::LEFT_CENTER,
            &label,
            STRONG.size(11.0),
            theme.ink[0],
        );
        if !was_typed {
            text(
                ui.painter(),
                pos2(end.right() + 6.0, chip.center().y),
                Align2::LEFT_CENTER,
                &sounds,
                MONO.size(10.0),
                theme.ink[1],
            );
            if response.on_hover_text("Click to type how this word is said").clicked() {
                put_right = (!open).then_some(small);
                ui.data_mut(|d| d.insert_temp(saying, put_right.clone()));
            }
        }
        (x, any) = (x + wide + 6.0, true);
    }
    if any {
        y += WORD_ROW;
    }

    // The field that puts a word right, for every module of the project that sings.
    let word = put_right.and_then(|small| line.words.iter().find(|word| word.letters.to_lowercase() == small));
    if let Some(word) = word {
        let small = word.letters.to_lowercase();
        let label = format!("Say \"{small}\" as");
        let end = text(ui.painter(), pos2(drawn.left(), y + 13.0), Align2::LEFT_CENTER, &label, BODY, theme.ink[1]);
        let fixed = said.contains_key(&small);
        let own = Rect::from_min_size(pos2(drawn.right() - 86.0, y + 1.0), vec2(86.0, 24.0));
        let field = Rect::from_min_max(
            pos2(end.right() + 8.0, y),
            pos2(if fixed { own.left() - 6.0 } else { drawn.right() }, y + 26.0),
        );
        let now = noot_sung::spelled_out(&word.syllables);
        if let Some(sounds) =
            theme::text_field(ui, Id::unique(("said", module.id, small.clone())), field, &now, editing)
        {
            app.run(Action::SayAs { word: small.clone(), sounds });
        }
        if fixed && theme::button(ui, Id::unique(("as read", module.id)), own, "As it was", false, theme).clicked() {
            app.run(Action::SayAs { word: small, sounds: String::new() });
        }
        y += 32.0;
    }

    if by_note(chosen) {
        let hint = "Each note of the track sings the next syllable, at its own pitch.";
        text(ui.painter(), pos2(drawn.left(), y + 5.0), Align2::LEFT_CENTER, hint, BODY.size(10.0), theme.ink[2]);
        y = numbered(ui.painter(), theme, &sung, breaths, pos2(drawn.left(), y + 18.0), drawn.width(), colour) + 6.0;
    } else {
        let roll = Rect::from_min_size(pos2(drawn.left(), y), vec2(drawn.width(), ROLL));
        picture(ui.painter(), theme, &sung, breaths, app.root_note(module), roll, colour);
        y = roll.bottom() + 18.0;
    }
    ui.data_mut(|d| d.insert_temp(words_height(module), y - drawn.top()));
}

/// The notepad for the lyrics of a module that sings: each line of it is one of the slots.
/// It is open while its text is kept under `notepad`.
fn lyrics(ui: &Ui, app: &mut App, theme: &Theme, module: &Module, slots: usize, notepad: Id) {
    let Some(mut typed) = ui.data(|d| d.get_temp::<String>(notepad)) else { return };
    let (mut done, mut given_up) = (false, false);
    let modal = Modal::new(notepad).show(ui.ctx(), |ui| {
        ui.set_width(560.0);
        ui.label(RichText::new(format!("Lyrics of {}", module.name)).strong().size(14.0));
        ui.add_space(4.0);
        let how = format!(
            "Each line is a slot: the first line is slot 1, and so on to slot {slots}. An empty line is an empty slot."
        );
        ui.label(RichText::new(how).color(theme.ink[1]));
        ui.add_space(8.0);
        ScrollArea::vertical().max_height(400.0).show(ui, |ui| {
            let field = TextEdit::multiline(&mut typed).desired_rows(slots).desired_width(f32::INFINITY);
            let field = ui.add(field.hint_text("Type or paste the lyrics here"));
            // The keys are for the notepad for as long as it is open, and not for the program.
            if !field.has_focus() {
                field.request_focus();
            }
        });
        let lines = typed.trim_end().lines().count();
        if lines > slots {
            let over = format!("{lines} lines: the last {} are left out", lines - slots);
            ui.label(RichText::new(over).color(theme.accent));
        }
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            done = ui.button("Done").clicked();
            given_up = ui.button("Cancel").clicked();
        });
    });
    if done {
        app.run(Action::SetLyrics { module: module.id, text: typed.clone() });
    }
    if done || given_up || modal.should_close() {
        ui.data_mut(|d| d.remove::<String>(notepad));
    } else {
        ui.data_mut(|d| d.insert_temp(notepad, typed));
    }
}

/// The syllables of a line that is sung one for each note: a block for each, eight to a
/// row, with its number over it and its sounds, or its pieces of a bank, under it. The number
/// is what the effect that goes to a syllable is given. A breath is a syllable, if `breaths`
/// are taken. Gives back where the last row ends.
fn numbered(painter: &Painter, theme: &Theme, sung: &Line, breaths: bool, at: Pos2, wide: f32, colour: Color32) -> f32 {
    const IN_A_ROW: usize = 8;
    const TALL: f32 = 54.0;
    let each = wide / IN_A_ROW as f32;
    let notes = sung.reading.notes.iter().enumerate();
    let notes = notes.filter(|(_, note)| !note.sounds.is_empty() || (breaths && note.breath));
    let mut bottom = at.y;
    for (n, (place, note)) in notes.enumerate() {
        let top = at.y + (n / IN_A_ROW) as f32 * TALL;
        let block = Rect::from_min_size(pos2(at.x + (n % IN_A_ROW) as f32 * each, top + 13.0), vec2(each - 3.0, 22.0));
        let number = (n + 1).to_string();
        text(painter, pos2(block.center().x, top + 6.0), Align2::CENTER_CENTER, &number, MONO.size(9.0), theme.ink[2]);
        let fill = mix(colour, 0.45, theme.well);
        painter.rect(block, 4.0, fill, Stroke::new(1.2, colour), egui::StrokeKind::Inside);
        let inside = painter.with_clip_rect(block.expand2(vec2(0.0, 16.0)));
        let letters = if note.breath { noot_sung::BREATH } else { &note.letters };
        text(&inside, block.center(), Align2::CENTER_CENTER, letters, STRONG.size(10.0), theme.ink[0]);
        let sounds = sung.under(place);
        let under = pos2(block.center().x, block.bottom() + 8.0);
        text(&inside, under, Align2::CENTER_CENTER, &sounds, MONO.size(9.5), theme.ink[1]);
        bottom = top + TALL;
    }
    bottom
}

/// A line as it will be sung: a block for each syllable, as long as its steps and as high
/// as its pitch, with its letters in it and its sounds under it. A slanted block is a
/// slide. A silence is a grey band, and says so if a breath is taken in it. The note that is
/// held is drawn two steps long, and what is sung once the key is let go comes after a broken
/// line.
fn picture(painter: &Painter, theme: &Theme, sung: &Line, breaths: bool, root: f32, roll: Rect, colour: Color32) {
    let line = &sung.reading;
    theme::well(painter, roll, 6.0, theme.well, theme);
    let pitch = |note: &noot_sung::Note| note.pitch.unwrap_or((root, root));
    let sounding = || line.notes.iter().filter(|note| !note.sounds.is_empty());
    let Some(first) = sounding().next().map(pitch) else { return };
    let (mut low, mut high) =
        sounding().map(pitch).fold(first, |(low, high), (from, to)| (low.min(from).min(to), high.max(from).max(to)));
    (low, high) = (low.floor(), high.ceil());
    // At least five notes high, so that one note is not a wall.
    while high - low < 4.0 {
        (low, high) = if (high - low) % 2.0 == 0.0 { (low, high + 1.0) } else { (low - 1.0, high) };
    }
    // How long each note is drawn, in steps: one that is held, or dies away, is two.
    let drawn_for = |note: &noot_sung::Note| note.steps.filter(|steps| *steps > 0.0).unwrap_or(2.0);
    let all: f32 = line.notes.iter().map(drawn_for).sum();
    let inside = roll.shrink2(vec2(30.0, 0.0)).with_max_x(roll.right() - 4.0);
    let (step, tall) = (inside.width() / all.max(8.0), roll.height() / (high - low + 1.0));
    let top_of = |at: f32| roll.top() + (high - at) * tall;
    for at in [low, high] {
        let name = note_name(at as i32);
        text(
            painter,
            pos2(roll.left() + 4.0, top_of(at) + tall / 2.0),
            Align2::LEFT_CENTER,
            &name,
            MONO.size(9.0),
            theme.ink[2],
        );
    }
    let (mut x, fill) = (inside.left(), mix(colour, 0.45, theme.well));
    for (n, note) in line.notes.iter().enumerate() {
        let wide = drawn_for(note) * step;
        if n == line.before && n > 0 {
            for y in (0..(roll.height() / 6.0) as usize).map(|dash| roll.top() + dash as f32 * 6.0) {
                painter.vline(x, y..=y + 3.0, Stroke::new(1.0, theme.ink[2]));
            }
        }
        if note.sounds.is_empty() {
            let silence = Rect::from_min_max(pos2(x + 1.0, roll.top()), pos2(x + wide - 1.0, roll.bottom()));
            painter.rect_filled(silence, 0.0, mix(theme.m[3], 0.55, theme.well));
            if breaths && note.breath {
                // On its side, so that it fits in a pause of one step.
                let clipped = painter.with_clip_rect(silence);
                theme::text_upwards(&clipped, silence.center(), noot_sung::BREATH, BODY.size(9.0), theme.ink[1]);
            }
        } else {
            let (from, to) = pitch(note);
            let corners = vec![
                pos2(x + 1.0, top_of(from) + 2.0),
                pos2(x + wide - 1.0, top_of(to) + 2.0),
                pos2(x + wide - 1.0, top_of(to) + tall - 2.0),
                pos2(x + 1.0, top_of(from) + tall - 2.0),
            ];
            let middle = pos2(x + wide / 2.0, (top_of(from) + top_of(to) + tall) / 2.0);
            painter.add(egui::Shape::convex_polygon(corners, fill, Stroke::new(1.2, colour)));
            let clipped = painter.with_clip_rect(Rect::from_x_y_ranges(x..=x + wide, roll.y_range()));
            text(&clipped, middle, Align2::CENTER_CENTER, &note.letters, STRONG.size(10.0), theme.ink[0]);
            let under =
                painter.with_clip_rect(Rect::from_x_y_ranges(x..=x + wide, roll.bottom()..=roll.bottom() + 16.0));
            let sounds = sung.under(n);
            text(
                &under,
                pos2(x + wide / 2.0, roll.bottom() + 8.0),
                Align2::CENTER_CENTER,
                &sounds,
                MONO.size(9.5),
                theme.ink[1],
            );
        }
        x += wide;
    }
}

/// Two settings as one dot in a square: across is the first, up is the second. The dot is
/// dragged, and a click moves it. The sounds marked in the square say where the dot is
/// heading.
#[allow(clippy::too_many_arguments)]
fn pad(
    ui: &Ui,
    app: &mut App,
    theme: &Theme,
    module: &Module,
    params: &[Param],
    part: &Part,
    drawn: Rect,
    colour: Color32,
) {
    let [across, up, marks @ ..] = part.params.as_slice() else { return };
    let (across, up) = (*across as usize, *up as usize);
    if across >= params.len() || up >= params.len() {
        return;
    }
    theme::well(ui.painter(), drawn, 6.0, theme.well, theme);
    let inside = drawn.shrink2(vec2(22.0, 16.0));
    let at = |x: f32, y: f32| pos2(inside.left() + x * inside.width(), inside.bottom() - y * inside.height());
    let painter = ui.painter();
    for [sound, x, y] in marks.as_chunks::<3>().0 {
        let name = sung::NAMES.get(*sound as usize).copied().unwrap_or("");
        let place = at(*x as f32 / 100.0, *y as f32 / 100.0);
        text(painter, place, Align2::CENTER_CENTER, name, MONO.size(11.0), theme.ink[2]);
    }
    let side = params[up].name.as_str().to_uppercase();
    text(painter, drawn.left_top() + vec2(6.0, 8.0), Align2::LEFT_CENTER, &side, CAPS.size(8.5), theme.ink[2]);
    let along = params[across].name.as_str().to_uppercase();
    text(painter, drawn.right_bottom() - vec2(6.0, 8.0), Align2::RIGHT_CENTER, &along, CAPS.size(8.5), theme.ink[2]);
    let value = |param: usize| module.params.get(param).copied().unwrap_or(params[param].default);
    let dot = at(to_knob(&params[across], value(across)), to_knob(&params[up], value(up)));
    painter.circle(dot, 6.0, colour, Stroke::new(2.0, theme.m[0]));

    let id = Id::unique(("pad", module.id, across));
    let response = ui.interact(drawn, id, Sense::click_and_drag());
    let to = |at: Pos2| {
        [
            ((at.x - inside.left()) / inside.width()).clamp(0.0, 1.0),
            ((inside.bottom() - at.y) / inside.height()).clamp(0.0, 1.0),
        ]
    };
    let clicked = response.interact_pointer_pos().filter(|_| response.clicked()).map(|at| (to(at), true));
    if let Some(([x, y], done)) = dragged_by(ui, id, &response, to).or(clicked) {
        let sets = [(across, from_knob(&params[across], x)), (up, from_knob(&params[up], y))];
        app.run(Action::SetParams { module: module.id, sets, done });
    }
}

/// A square that the sound of a module moves about in. Home is a ring and the far place is
/// a diamond: both are dragged, and a click moves home. The dot is where the sound is now,
/// with the way it came behind it. See `part::MAP`.
#[allow(clippy::too_many_arguments)]
fn the_map(
    ui: &Ui,
    app: &mut App,
    theme: &Theme,
    module: &Module,
    params: &[Param],
    part: &Part,
    meter: usize,
    drawn: Rect,
    colour: Color32,
) -> String {
    let Ok(shown) = <[u32; 7]>::try_from(part.params.as_slice()) else { return String::new() };
    let shown = shown.map(|param| param as usize);
    if shown.iter().any(|param| *param >= params.len()) {
        return String::new();
    }
    let [across, up, far_across, far_up, reach, path, ring] = shown;
    theme::well(ui.painter(), drawn, 6.0, theme.well, theme);
    // Room for the names up the side and along the bottom.
    let inside = Rect::from_min_max(drawn.min + vec2(42.0, 10.0), drawn.max - vec2(14.0, 30.0));
    let at = |[x, y]: [f32; 2]| pos2(inside.left() + x * inside.width(), inside.bottom() - y * inside.height());
    let painter = ui.painter().with_clip_rect(drawn);
    for (nth, name) in map::UP.iter().enumerate() {
        // Dark at the bottom and light at the top.
        let band = Rect::from_two_pos(at([0.0, nth as f32 / 4.0]), at([1.0, (nth + 1) as f32 / 4.0]));
        let lit = mix(Color32::WHITE, 0.05 * nth as f32, theme.well);
        painter.rect_filled(band, 0.0, mix(Color32::BLACK, 0.04 * (3 - nth) as f32, lit));
        let name = name.to_uppercase();
        text(
            &painter,
            pos2(drawn.left() + 6.0, band.center().y),
            Align2::LEFT_CENTER,
            &name,
            CAPS.size(8.0),
            theme.ink[2],
        );
    }
    for (nth, name) in map::ACROSS.iter().enumerate() {
        let x = at([nth as f32 / (map::ACROSS.len() - 1) as f32, 0.0]).x;
        painter.line_segment([pos2(x, inside.top()), pos2(x, inside.bottom())], Stroke::new(1.0, theme.line));
        // On two lines in turn, so that two long names have room beside each other.
        let y = inside.bottom() + 9.0 + 10.0 * (nth % 2) as f32;
        text(&painter, pos2(x, y), Align2::CENTER_CENTER, name, SMALL.size(9.0), theme.ink[1]);
    }
    let value = |param: usize| module.params.get(param).copied().unwrap_or(params[param].default);
    let (home, far) = ([value(across), value(up)], [value(far_across), value(far_up)]);
    let (reach, path) = (value(reach), value(path).round());
    let now = [app.reading(module.id, meter), app.reading(module.id, meter + 1)];
    let goes_far = path == map::BETWEEN;

    // The way the sound came. A jump, as when the song starts again, starts it anew.
    let kept = Id::unique(("the way on the map", module.id));
    let trail: Vec<[f32; 2]> = ui.data_mut(|d| {
        let trail: &mut Vec<[f32; 2]> = d.get_temp_mut_or_default(kept);
        let moved = trail.last().map_or(1.0, |last| (last[0] - now[0]).hypot(last[1] - now[1]));
        if moved > 0.15 {
            trail.clear();
        }
        if moved > 0.003 {
            trail.push(now);
        }
        if trail.len() > 240 {
            trail.remove(0);
        }
        trail.clone()
    });
    painter.line(trail.iter().map(|place| at(*place)).collect(), Stroke::new(1.0, mix(colour, 0.45, theme.well)));

    let faint = mix(colour, 0.5, theme.well);
    let far_ink = if goes_far { colour } else { mix(colour, 0.25, theme.well) };
    let round = vec2(reach * inside.width(), reach * inside.height());
    if path != map::STILL && reach > 0.0 {
        painter.add(egui::Shape::ellipse_stroke(at(home), round, Stroke::new(1.0, faint)));
    }
    if goes_far {
        painter.line_segment([at(home), at(far)], Stroke::new(1.0, faint));
        painter.add(egui::Shape::ellipse_stroke(at(far), round, Stroke::new(1.0, faint)));
    }
    let corners = [vec2(0.0, -7.0), vec2(7.0, 0.0), vec2(0.0, 7.0), vec2(-7.0, 0.0)].map(|corner| at(far) + corner);
    painter.add(egui::Shape::closed_line(corners.to_vec(), Stroke::new(1.5, far_ink)));
    text(&painter, at(far) + vec2(0.0, -14.0), Align2::CENTER_CENTER, "FAR", CAPS.size(7.5), far_ink);
    painter.circle_stroke(at(home), 7.0, Stroke::new(2.0, colour));
    text(&painter, at(home) + vec2(0.0, 15.0), Align2::CENTER_CENTER, "HOME", CAPS.size(7.5), colour);
    // The ring round the sound is as wide as its last setting is high.
    painter.circle_stroke(at(now), 4.0 + 14.0 * value(ring), Stroke::new(1.0, faint));
    painter.circle(at(now), 4.0, colour, Stroke::new(1.5, theme.m[0]));

    let id = Id::unique(("map", module.id, across));
    let response = ui.interact(drawn, id, Sense::click_and_drag());
    let to = |at: Pos2| {
        [
            ((at.x - inside.left()) / inside.width()).clamp(0.0, 1.0),
            ((inside.bottom() - at.y) / inside.height()).clamp(0.0, 1.0),
        ]
    };
    // A drag that starts nearer to the far place than to home moves the far place.
    let held = id.with("held");
    if let Some(pointer) = response.interact_pointer_pos().filter(|_| response.drag_started()) {
        let far_is_held = goes_far && pointer.distance(at(far)) < pointer.distance(at(home));
        ui.data_mut(|d| d.insert_temp(held, far_is_held));
    }
    let far_is_held = !response.clicked() && ui.data(|d| d.get_temp(held)).unwrap_or(false);
    let clicked = response.interact_pointer_pos().filter(|_| response.clicked()).map(|at| (to(at), true));
    if let Some(([x, y], done)) = dragged_by(ui, id, &response, to).or(clicked) {
        let (first, second) = if far_is_held { (far_across, far_up) } else { (across, up) };
        let sets = [(first, from_knob(&params[first], x)), (second, from_knob(&params[second], y))];
        app.run(Action::SetParams { module: module.id, sets, done });
    }
    let (name, name_up) = (params[across].name.as_str(), params[up].name.as_str());
    format!("now: {name} {:.0} %, {name_up} {:.0} %", now[0] * 100.0, now[1] * 100.0)
}

/// The tones of a module that sound now, each as a dot on a stem: its pitch across and its
/// level up. The low tone under a note is a square, the ring round a dot is the noise at its
/// pitch, and a line down the picture is where the filter of a note is. See `part::TONES`.
fn tones_now(ui: &Ui, app: &App, theme: &Theme, module: &Module, meter: usize, drawn: Rect, colour: Color32) -> String {
    theme::well(ui.painter(), drawn, 6.0, theme.well, theme);
    let read: Vec<f32> = (0..tones::READINGS).map(|at| app.reading(module.id, meter + at)).collect();
    let sounds = |note: &&[f32]| note[..2 * tones::TONES].as_chunks::<2>().0.iter().any(|tone| tone[1] > 0.0);
    let notes: Vec<&[f32]> = read.chunks(tones::FOR_A_NOTE).filter(sounds).collect();
    if notes.is_empty() {
        let says = "Play a note to see its tones";
        text(ui.painter(), drawn.center(), Align2::CENTER_CENTER, says, BODY, theme.ink[2]);
        return "no note".into();
    }
    // The pitches that are shown, in octaves over the lowest C: from the C under the lowest
    // tone to the C over the highest.
    let octave = |hz: f32| (hz / 16.3516).log2();
    let heard =
        || notes.iter().flat_map(|note| note[..2 * tones::TONES].as_chunks::<2>().0).filter(|tone| tone[1] > 0.0);
    let lowest = heard().map(|tone| octave(tone[0])).fold(f32::INFINITY, f32::min);
    let highest = heard().map(|tone| octave(tone[0])).fold(f32::NEG_INFINITY, f32::max);
    let (from, to) = ((lowest - 0.2).floor(), (highest + 0.2).ceil());
    let inside = Rect::from_min_max(drawn.min + vec2(12.0, 14.0), drawn.max - vec2(12.0, 16.0));
    let across = |hz: f32| inside.left() + (octave(hz) - from) / (to - from) * inside.width();
    let up = |level: f32| {
        let db = 20.0 * level.max(1e-6).log10();
        inside.bottom() - ((db + FAINTEST_DB) / FAINTEST_DB).clamp(0.0, 1.0) * inside.height()
    };
    let painter = ui.painter().with_clip_rect(drawn);
    for c in from as i32..=to as i32 {
        let x = inside.left() + (c as f32 - from) / (to - from) * inside.width();
        painter.line_segment([pos2(x, inside.top()), pos2(x, inside.bottom())], Stroke::new(1.0, theme.line));
        let name = note_name(12 * (c + 1));
        text(&painter, pos2(x, drawn.bottom() - 8.0), Align2::CENTER_CENTER, &name, MONO.size(9.0), theme.ink[2]);
    }
    let faint = mix(colour, 0.45, theme.well);
    for (nth, note) in notes.iter().enumerate() {
        let (tones, [cutoff, air]) = note.split_last_chunk::<2>().unwrap();
        // The filter of the note takes away what is to the right of its line.
        let x = across(*cutoff);
        if x < inside.right() {
            painter.line_segment([pos2(x, inside.top()), pos2(x, inside.bottom())], Stroke::new(1.0, faint));
            if nth == 0 {
                text(
                    &painter,
                    pos2(x - 3.0, inside.top() - 6.0),
                    Align2::RIGHT_CENTER,
                    "FILTER",
                    CAPS.size(7.5),
                    theme.ink[2],
                );
            }
        }
        for (which, tone) in tones.as_chunks::<2>().0.iter().enumerate().filter(|(_, tone)| tone[1] > 0.0) {
            let dot = pos2(across(tone[0]), up(tone[1]));
            painter.line_segment([pos2(dot.x, inside.bottom()), dot], Stroke::new(1.0, faint));
            if which == tones::TONES - 1 {
                painter.rect_filled(Rect::from_center_size(dot, vec2(7.0, 7.0)), 1.0, colour);
                continue;
            }
            if *air > 0.0 {
                painter.circle_stroke(dot, 3.5 + 24.0 * air, Stroke::new(1.0, faint));
            }
            painter.circle_filled(dot, 3.5, colour);
        }
    }
    if notes.len() == 1 { "1 note".into() } else { format!("{} notes", notes.len()) }
}

/// A ruler of rates, with Hz over it and the beats of one turn under it. Each setting is a
/// flag that is dragged along it. The marks beside the first two flags are the rates that
/// the module makes from that setting. See `part::RATES`.
#[allow(clippy::too_many_arguments)]
fn ruler(
    ui: &Ui,
    app: &mut App,
    theme: &Theme,
    module: &Module,
    params: &[Param],
    part: &Part,
    meter: usize,
    drawn: Rect,
    colour: Color32,
) -> String {
    theme::well(ui.painter(), drawn, 6.0, theme.well, theme);
    let tempo = app.clock_tempo().unwrap_or(app.doc().tempo as f32);
    let inside = Rect::from_min_max(drawn.min + vec2(16.0, 16.0), drawn.max - vec2(16.0, 16.0));
    let decades = (rates::FASTEST / rates::SLOWEST).log10();
    let across = |hz: f32| {
        let along = (hz.clamp(rates::SLOWEST, rates::FASTEST) / rates::SLOWEST).log10() / decades;
        inside.left() + along * inside.width()
    };
    let hz_at = |x: f32| rates::SLOWEST * 10f32.powf(((x - inside.left()) / inside.width()).clamp(0.0, 1.0) * decades);
    let painter = ui.painter().with_clip_rect(drawn);
    for (nth, (name, from)) in TAKEN_AS.iter().enumerate() {
        let to = TAKEN_AS.get(nth + 1).map_or(rates::FASTEST, |next| next.1);
        let band = Rect::from_x_y_ranges(across(*from)..=across(to), inside.y_range());
        painter.rect_filled(band, 0.0, mix(theme.ink[0], 0.02 + 0.03 * nth as f32, theme.well));
        text(&painter, band.left_bottom() + vec2(4.0, -7.0), Align2::LEFT_CENTER, name, CAPS.size(7.5), theme.ink[2]);
    }
    for (says, hz) in [("0.001", 0.001), ("0.01", 0.01), ("0.1", 0.1), ("1", 1.0), ("10", 10.0), ("100", 100.0)] {
        let x = across(hz);
        painter.line_segment([pos2(x, inside.top() - 3.0), pos2(x, inside.top())], Stroke::new(1.0, theme.ink[2]));
        text(&painter, pos2(x, drawn.top() + 7.0), Align2::CENTER_CENTER, says, MONO.size(9.0), theme.ink[2]);
    }
    text(&painter, pos2(across(31.6), drawn.top() + 7.0), Align2::CENTER_CENTER, "Hz", MONO.size(9.0), theme.ink[2]);
    for (says, beats) in TURNS {
        let x = across(tempo / 60.0 / beats);
        painter
            .line_segment([pos2(x, inside.bottom()), pos2(x, inside.bottom() + 3.0)], Stroke::new(1.0, theme.ink[2]));
        text(&painter, pos2(x, drawn.bottom() - 7.0), Align2::CENTER_CENTER, says, MONO.size(9.0), theme.ink[2]);
    }
    let beats_at = pos2(across(tempo / 60.0 / 0.25) + 16.0, drawn.bottom() - 7.0);
    text(&painter, beats_at, Align2::LEFT_CENTER, "beats", MONO.size(9.0), theme.ink[2]);

    let value = |param: usize| module.params.get(param).copied().unwrap_or(params[param].default);
    let faint = mix(colour, 0.5, theme.well);
    let mut set = None;
    for (nth, param) in part.params.as_slice().iter().map(|param| *param as usize).enumerate() {
        let Some(about) = params.get(param) else { continue };
        let in_beats = about.unit.as_str() == "beats";
        let hz = if in_beats { tempo / 60.0 / value(param).max(0.001) } else { value(param) };
        let (x, y) = (across(hz), inside.top() + 8.0 + 20.0 * nth as f32);
        // The rates that the module spreads round this setting, on a line under its name.
        if nth < 2 {
            let spread: Vec<f32> =
                (0..rates::SPREAD).map(|at| app.reading(module.id, meter + nth * rates::SPREAD + at)).collect();
            let (slowest, fastest) =
                (spread.iter().copied().fold(f32::INFINITY, f32::min), spread.iter().copied().fold(0.0, f32::max));
            if slowest > 0.0 {
                let under = y + 9.0;
                painter.line_segment(
                    [pos2(across(slowest), under), pos2(across(fastest), under)],
                    Stroke::new(1.0, colour),
                );
                for rate in spread {
                    let x = across(rate);
                    painter.line_segment([pos2(x, under - 3.0), pos2(x, under + 3.0)], Stroke::new(1.0, colour));
                }
            }
        }
        painter.line_segment([pos2(x, inside.top()), pos2(x, inside.bottom())], Stroke::new(1.0, faint));
        // The name is at the side of the flag that has more room.
        let turn =
            if in_beats { format!("{:.3} Hz", hz) } else { format!("1 turn in {} beats", beats(tempo / 60.0 / hz)) };
        let says = format!("{} {} - {turn}", about.name.as_str().to_uppercase(), show_value(about, value(param)));
        let left = x > inside.center().x;
        let (anchor, from) =
            if left { (Align2::RIGHT_CENTER, pos2(x - 6.0, y)) } else { (Align2::LEFT_CENTER, pos2(x + 6.0, y)) };
        let label = text(&painter, from, anchor, &says, CAPS.size(8.0), theme.ink[0]);
        painter.circle_filled(pos2(x, y), 3.5, colour);
        let handle = label.union(Rect::from_center_size(pos2(x, y), vec2(12.0, 14.0)));
        let id = Id::unique(("rate", module.id, param));
        // The flag keeps its distance from the pointer, so that a grab of its name does not move it.
        let grab = ui.interact(handle, id, Sense::drag());
        if grab.drag_started() {
            let off = grab.interact_pointer_pos().map_or(0.0, |pointer| x - pointer.x);
            ui.data_mut(|d| d.insert_temp(id.with("off"), off));
        }
        let off: f32 = ui.data(|d| d.get_temp(id.with("off"))).unwrap_or(0.0);
        if let Some(([hz, _], done)) = dragged_by(ui, id, &grab, |at| [hz_at(at.x + off), 0.0]) {
            let wanted = if in_beats { tempo / 60.0 / hz } else { hz };
            set = Some(Action::SetParam { module: module.id, param, value: wanted.clamp(about.min, about.max), done });
        }
    }
    set.into_iter().for_each(|action| app.run(action));
    format!("at {tempo:.0} beats a minute")
}

/// A number of beats as it is written beside a rate: whole from ten up.
fn beats(count: f32) -> String {
    if count >= 10.0 { format!("{count:.0}") } else { format!("{count:.1}") }
}

/// The overtones of a note as bars, the first at the left. One of them is picked out by a
/// setting, and how strongly by another: it is drawn in the colour of the module, as tall
/// as it is strong, and its note is named. A click on a bar picks that overtone.
#[allow(clippy::too_many_arguments)]
fn overtones(
    ui: &Ui,
    app: &mut App,
    theme: &Theme,
    module: &Module,
    params: &[Param],
    part: &Part,
    drawn: Rect,
    colour: Color32,
) {
    let &[which, strength, root] = part.params.as_slice() else { return };
    let [which, strength, root] = [which, strength, root].map(|param| param as usize);
    if which.max(strength).max(root) >= params.len() {
        return;
    }
    theme::well(ui.painter(), drawn, 6.0, theme.well, theme);
    let value = |param: usize| module.params.get(param).copied().unwrap_or(params[param].default);
    let (picked, strong) = (value(which).round() as usize, to_knob(&params[strength], value(strength)));
    let (first, last) = (params[which].min.round() as usize, params[which].max.round() as usize);
    let inside = drawn.shrink2(vec2(8.0, 6.0)).with_min_y(drawn.top() + 20.0).with_max_y(drawn.bottom() - 16.0);
    let each = inside.width() / last.max(1) as f32;
    let mut chosen = None;
    for overtone in 1..=last {
        let middle = inside.left() + (overtone as f32 - 0.5) * each;
        // A voice has less of each overtone the higher it is.
        let plain = 0.2 + 0.5 / (overtone as f32).sqrt();
        let (share, fill) = match overtone == picked {
            true => (plain + (1.0 - plain) * strong, colour),
            false => (plain, mix(colour, 0.3, theme.well)),
        };
        let bar = Rect::from_x_y_ranges(
            middle - each * 0.3..=middle + each * 0.3,
            inside.bottom() - share * inside.height()..=inside.bottom(),
        );
        ui.painter().rect_filled(bar, 2.0, fill);
        let ink = if overtone == picked { theme.ink[0] } else { theme.ink[2] };
        let number = pos2(middle, drawn.bottom() - 8.0);
        text(ui.painter(), number, Align2::CENTER_CENTER, &overtone.to_string(), MONO.size(9.0), ink);
        let column = Rect::from_x_y_ranges(middle - each / 2.0..=middle + each / 2.0, drawn.y_range());
        let response = ui.interact(column, Id::unique(("overtone", module.id, overtone)), Sense::click());
        if response.clicked() && (first..=last).contains(&overtone) {
            chosen = Some(overtone);
        }
    }
    // The note of the overtone that is picked out, over the root note.
    let note = value(root) + 12.0 * (picked.max(1) as f32).log2();
    let says =
        format!("overtone {picked} of {} is {}", note_name(value(root).round() as i32), note_name(note.round() as i32));
    text(
        ui.painter(),
        drawn.right_top() + vec2(-8.0, 10.0),
        Align2::RIGHT_CENTER,
        &says,
        MONO.size(10.0),
        theme.ink[1],
    );
    if let Some(overtone) = chosen {
        app.run(Action::SetParam { module: module.id, param: which, value: overtone as f32, done: true });
    }
}
