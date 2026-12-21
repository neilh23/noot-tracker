//! A recording of a voice on the screen. Beside the rows of its pattern is what is sung: time
//! goes down with the rows, and pitch goes from left to right. The notes of the pattern are the
//! steps that the voice is pulled to. On a page of its own, in the place of the graph, are the
//! notes that were found: time goes from left to right, and a note is dragged up or down.

use crate::sample::Lane;
use crate::theme::{self, BODY, CAPS, MONO, SMALL, STRONG, Theme, mix, text};
use crate::tracker::{GROUPS, HEADS, ROW};
use egui::{Align2, CursorIcon, Id, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use noot_app::{Action, App, Voice, note_name, play_row};
use noot_doc::{Module, Pattern};

/// With less room than this it is not drawn.
pub const NARROWEST: f32 = 260.0;

#[allow(clippy::too_many_arguments)]
pub fn beside(
    ui: &Ui,
    app: &mut App,
    theme: &Theme,
    pattern: &Pattern,
    module: &Module,
    voice: &Voice,
    area: Rect,
    first: u32,
) {
    let painter = ui.painter_at(area);
    let colour = theme::colour(module.colour);
    let top = area.top() + GROUPS + HEADS;
    let rows_per_beat = pattern.rows_per_beat.max(1);
    let y = |beat: f64| top + ((beat * rows_per_beat as f64) - first as f64) as f32 * ROW;
    let rows = first..pattern.rows.min(first + ((area.bottom() - top) / ROW).ceil() as u32);

    // The tracks that this module plays. The first is its main voice.
    let plays = |track: &usize| pattern.tracks[*track].player.is_none_or(|player| player == module.id);
    let held: Vec<_> = (0..pattern.tracks.len()).filter(plays).map(|track| app.held_in(pattern, track)).collect();
    let long = pattern.rows as f64 / rows_per_beat as f64;
    // Tuned by its own notes, its main voice does not go by the notes of the first track.
    let sings = |track: usize| track > 0 || voice.by_pattern;
    let stretches = app.stretches(pattern, module, voice);
    // What is heard of each note, in each stretch that the recording plays on in: a run of hops.
    let mut runs = Vec::new();
    for (n, (beats, voice)) in stretches.iter().enumerate() {
        for note in &voice.notes().notes {
            let here = |hop: &usize| beats.contains(&voice.beat_at(*hop as f64));
            let away = voice.beat_at(note.end as f64) < beats.start || voice.beat_at(note.start as f64) > beats.end;
            let hops = (note.start..note.end).filter(|hop| !away && here(hop));
            if let Some((first, last)) = hops.fold(None, |run, hop| Some((run.map_or(hop, |(first, _)| first), hop))) {
                runs.push((n, note.pitch, first..last + 1));
            }
        }
    }
    let steps = held.iter().enumerate().filter(|(track, _)| sings(*track)).flat_map(|(_, held)| held);
    let steps = steps.filter(|(from, ..)| *from < long).map(|(.., step)| *step as f32);
    let (low, high) = crate::parts::pitches(runs.iter().map(|(_, pitch, _)| *pitch).chain(steps));
    let wide = area.width() / (high - low + 1) as f32;
    let x = |pitch: f32| area.left() + (pitch - low as f32 + 0.5) * wide;

    // The notes of the key are light, and the beats are lines.
    painter.rect_filled(area, 0.0, theme.well);
    let of_key = app.keys_for_voice(module.id)(0.0).notes;
    for step in low..=high {
        let of_key = of_key >> step.rem_euclid(12) & 1 == 1;
        let column = Rect::from_x_y_ranges(x(step as f32 - 0.5)..=x(step as f32 + 0.5), area.y_range());
        if !of_key {
            painter.rect_filled(column, 0.0, theme.well2);
        }
        painter.vline(column.left(), area.y_range(), Stroke::new(1.0, theme.line));
    }
    for row in rows.clone().filter(|row| row % rows_per_beat == 0) {
        painter.hline(area.x_range(), top + (row - first) as f32 * ROW, Stroke::new(1.0, theme.line2));
    }

    let inside = painter.with_clip_rect(area.with_min_y(top));
    for (track, held) in held.iter().enumerate().filter(|(track, _)| sings(*track)).rev() {
        let colour = if track == 0 { colour } else { theme.sel };
        for (from, to, step) in held {
            let across = x(*step as f32 - 0.5) + 2.0..=x(*step as f32 + 0.5) - 2.0;
            let step = Rect::from_x_y_ranges(across, y(*from) + 1.0..=y(*to) - 1.0);
            inside.rect(step, 4.0, mix(colour, 0.2, theme.well), Stroke::new(1.0, colour), StrokeKind::Inside);
        }
    }
    let main = held.first().map_or(&[][..], Vec::as_slice);
    for (n, (beats, voice)) in stretches.iter().enumerate() {
        // The recording goes on from somewhere else.
        if n > 0 {
            inside.hline(area.x_range(), y(beats.start), Stroke::new(1.0, theme.sel));
        }
        let tuned = app.tuned(module, voice, main, beats.clone());
        let found = &voice.sung.found.pitch;
        for (pitch, stroke) in [(found, Stroke::new(1.2, theme.ink[2])), (&tuned, Stroke::new(2.5, colour))] {
            for (.., hops) in runs.iter().filter(|(stretch, ..)| *stretch == n) {
                let heard = hops.clone().filter(|hop| pitch[*hop] > 0.0);
                inside.line(heard.map(|hop| pos2(x(pitch[hop]), y(voice.beat_at(hop as f64)))).collect(), stroke);
            }
        }
    }
    if app.playing() {
        let row = play_row(pattern, app.position());
        let line = top + (row as f32 - first as f32 + 0.5) * ROW;
        inside.hline(area.x_range(), line, Stroke::new(1.5, theme.accent));
    }

    painter.rect_filled(area.with_max_y(top), 0.0, theme.m[1]);
    // Every note has its name if there is the room, and otherwise the notes C.
    for step in (low..=high).filter(|step| wide >= 26.0 || step.rem_euclid(12) == 0) {
        let at = pos2(x(step as f32), top - HEADS / 2.0);
        text(&painter, at, Align2::CENTER_CENTER, &note_name(step), MONO.size(10.0), theme.ink[2]);
    }
    let line = area.top() + GROUPS / 2.0;
    let head = text(&painter, pos2(area.left() + 10.0, line), Align2::LEFT_CENTER, "WHAT IS SUNG", CAPS, theme.ink[2]);
    let fill = Rect::from_min_size(pos2(area.right() - 136.0, area.top() + 2.0), vec2(130.0, 22.0));
    let mut key = head.right() + 12.0;
    for (word, ink) in [("recorded", theme.ink[2]), ("played", colour)] {
        if key + 70.0 > fill.left() {
            break;
        }
        painter.hline(key..=key + 14.0, line, Stroke::new(2.0, ink));
        key = text(&painter, pos2(key + 18.0, line), Align2::LEFT_CENTER, word, CAPS.size(9.0), theme.ink[1]).right()
            + 10.0;
    }
    let track = app.view.cursor.track;
    if track < pattern.tracks.len() {
        let name = format!("Fill track {}", track + 1);
        let fill = theme::button(ui, Id::unique("fill from voice"), fill, &name, false, theme);
        let about =
            "Writes the notes that were found into the track of the cursor, each on the nearest note of the key";
        if fill.on_hover_text(about).clicked() {
            app.run(Action::FillFromVoice);
        }
    }
    ui.painter().vline(area.left() + 0.5, area.y_range(), Stroke::new(1.0, theme.m[4]));
}

/// Where the recording of a module is marked.
fn marks_of(module: &Module) -> Vec<u32> {
    module.samples.iter().flatten().next().map_or(Vec::new(), |sample| sample.slices.clone())
}

/// How far the rest of the page is from its edges, and how wide the names of the notes are.
const PAD: f32 = 14.0;
const NAMES: f32 = 44.0;
/// How far one click of a zoom button goes, and one notch of the wheel at the most.
const ZOOM: f64 = 2.0;

/// The notes of the recording of a module. A drag moves a note, a click selects it, and two
/// clicks put it back as it was sung.
pub fn page(ui: &Ui, app: &mut App, theme: &Theme) {
    let area = ui.max_rect();
    let painter = ui.painter_at(area);
    painter.rect_filled(area, 0.0, theme.m[1]);
    let Some(view) = app.view.voice.clone() else { return };
    let Some(module) = app.doc().module(view.module).cloned() else { return };
    let top = area.top() + 10.0;
    let close = Rect::from_min_size(pos2(area.right() - PAD - 60.0, top), vec2(60.0, 24.0));
    if theme::button(ui, Id::unique("close voice"), close, "Close", false, theme).clicked() {
        return app.run(Action::CloseVoice);
    }
    let Some((sound, voice)) = app.sample(module.id, 0).cloned().zip(app.voice(&module)) else { return };
    let (found, notes) = (&voice.sung.found.pitch, &voice.notes().notes);
    let slot = module.samples.first().and_then(Option::as_ref);
    let (file, hash) = slot.map_or(Default::default(), |slot| (slot.name.clone(), slot.hash.clone()));

    let head = pos2(area.left() + PAD, top + 12.0);
    let head = text(&painter, head, Align2::LEFT_CENTER, "Notes in the recording", STRONG, theme.ink[0]);
    let of = format!("{file} - {}", module.name);
    let of = text(&painter, pos2(head.right() + 12.0, top + 12.0), Align2::LEFT_CENTER, &of, BODY, theme.ink[1]);

    // What can be done to the note that is selected, and to all of them.
    let chosen = view.note.map(|(note, _)| note).filter(|note| *note < notes.len());
    let hand = chosen.and_then(|note| voice.sung.by_hand[note]);
    let settings = app.voice_settings(&module.kind);
    let setting = |n: usize| settings.and_then(|all| module.params.get(all[n]).copied()).unwrap_or_default();
    if let Some(note) = chosen {
        let keeps = voice.keeps(note, [8, 9, 10].map(setting));
        let mut x = of.right() + 28.0;
        for (which, name) in ["Vibrato", "Drift", "Slides"].into_iter().enumerate() {
            let named = text(&painter, pos2(x, top + 12.0), Align2::LEFT_CENTER, name, BODY, theme.ink[1]);
            let (at, reads) = (pos2(named.right() + 8.0, top), format!("{:.0}%", keeps[which] * 100.0));
            let step = theme::stepper(ui, Id::unique(("note keeps", which)), at, &reads, theme);
            if step != 0 {
                app.run(Action::KeepOfNote { which, share: keeps[which] + step as f32 * 0.1 });
            }
            x = at.x + theme::STEPPER + 18.0;
        }
    }
    let mut x = area.left() + PAD;
    let y = top + 34.0;
    let mut button = |label: &str, lit: bool, action: Option<Action>| {
        let wide = theme::width(&painter, label, BODY) + 22.0;
        let pressed = Rect::from_min_size(pos2(x, y), vec2(wide, 24.0));
        x = pressed.right() + 6.0;
        let pressed = theme::button(ui, Id::unique(("voice", label)), pressed, label, lit, theme);
        if let Some(action) = action.filter(|_| pressed.clicked()) {
            app.run(action);
        }
    };
    let (from, to) = view.shown;
    let zoomed = |by: f64| {
        let (middle, half) = ((from + to) / 2.0, (to - from) / 2.0 * by);
        Some(Action::ShowInVoice { from: middle - half, to: middle + half })
    };
    button("Cut in two", false, chosen.map(|_| Action::CutNote));
    button("Join to the next", false, chosen.map(|_| Action::JoinNote));
    let slices = marks_of(&module);
    let marked = chosen.is_some_and(|note| voice.places_of(note, &slices).next().is_some());
    button("Mark a place", marked, chosen.map(|_| Action::MarkPlace));
    button("Silence", hand.is_some_and(|hand| hand.silent), chosen.map(Action::SilenceNote));
    button("As it was sung", false, chosen.map(Action::PutNoteBack));
    button("All as they were sung", false, Some(Action::PutAllBack));
    button("Make a pattern", false, Some(Action::PatternOfVoice(module.id)));
    button("-", false, zoomed(ZOOM));
    button("Fit", false, Some(Action::ShowInVoice { from: 0.0, to: found.len() as f64 }));
    button("+", false, zoomed(1.0 / ZOOM));
    let how = match voice.by_pattern {
        true => "It is tuned by a pattern now, which does not read the pitches that are set here",
        false => "Drag a note up or down (Alt: between the steps), or drag an end. Two clicks put it back",
    };
    // It is there if there is room for all of it after the buttons, in small type if need be.
    let room = area.right() - PAD - x - 8.0;
    if let Some(kind) = [BODY, SMALL].into_iter().find(|kind| theme::width(&painter, how, *kind) <= room) {
        text(&painter, pos2(area.right() - PAD, y + 12.0), Align2::RIGHT_CENTER, how, kind, theme.ink[2]);
    }

    // The whole recording, with a frame around what is in view. A drag moves the frame.
    let all = Rect::from_min_max(pos2(area.left() + PAD + NAMES, y + 34.0), pos2(area.right() - PAD, y + 68.0));
    theme::well(&painter, all, 4.0, theme.well, theme);
    let colour = theme::colour(module.colour);
    if let Some(peaks) = app.peaks(&hash) {
        Lane { rect: all, frames: (0, sound.frames()) }.wave(&painter, &sound, &peaks, 0, mix(colour, 0.6, theme.well));
    }
    let hops = found.len().max(1) as f64;
    let along = |hop: f64| all.left() + (hop / hops) as f32 * all.width();
    let frame = Rect::from_x_y_ranges(along(from)..=along(to), all.y_range());
    painter.rect_stroke(frame, 4.0, Stroke::new(1.5, theme.sel), StrokeKind::Inside);
    let moves = ui.interact(all, Id::unique("voice overview"), Sense::click_and_drag());
    if let Some(at) = moves.interact_pointer_pos() {
        let middle = ((at.x - all.left()) / all.width()) as f64 * hops;
        app.run(Action::ShowInVoice { from: middle - (to - from) / 2.0, to: middle + (to - from) / 2.0 });
    }

    // A row for each step, and a line for each beat. The bars are counted from the first of
    // the recording.
    let lane = Rect::from_min_max(pos2(all.left(), all.bottom() + 26.0), pos2(all.right(), area.bottom() - PAD));
    theme::well(&painter, lane, 4.0, theme.well, theme);
    let inside = painter.with_clip_rect(lane.shrink(1.0));
    let (low, high) = crate::parts::pitches(notes.iter().map(|note| note.pitch));
    let (low, high) = (low - 3, high + 3);
    let tall = lane.height() / (high - low + 1) as f32;
    let y = |pitch: f32| lane.bottom() - (pitch - low as f32 + 0.5) * tall;
    let x = |hop: f64| lane.left() + ((hop - from) / (to - from)) as f32 * lane.width();
    let keys = app.keys_for_voice(module.id);
    let scale = keys(from / voice.hops - voice.from);
    for step in low..=high {
        let of_key = scale.notes >> step.rem_euclid(12) & 1 == 1;
        let row = Rect::from_x_y_ranges(lane.x_range(), y(step as f32 + 0.5)..=y(step as f32 - 0.5));
        if !of_key {
            inside.rect_filled(row, 0.0, theme.well2);
        }
        inside.hline(lane.x_range(), row.top(), Stroke::new(1.0, theme.line));
        let ink = if of_key { theme.ink[0] } else { theme.ink[3] };
        let at = pos2(lane.left() - 8.0, row.center().y);
        text(&painter, at, Align2::RIGHT_CENTER, &note_name(step), MONO.size(11.0), ink);
    }
    let (beats, unit) = app.doc().time_signature;
    let bar = (beats as f64 * 4.0 / unit.max(1) as f64).max(1.0);
    let shown = (to - from) / voice.hops;
    // So many lines as can be told apart.
    let every = [1.0, bar, 4.0 * bar, 16.0 * bar].into_iter().find(|beats| shown / beats < 80.0).unwrap_or(64.0 * bar);
    for line in (from / voice.hops / every).ceil() as i64..=(to / voice.hops / every).floor() as i64 {
        let beat = line as f64 * every;
        let (across, is_bar) = (x(beat * voice.hops), beat.rem_euclid(bar) < 1e-6);
        inside.vline(across, lane.y_range(), Stroke::new(1.0, if is_bar { theme.m[5] } else { theme.line2 }));
        if is_bar {
            let at = pos2(across + 3.0, lane.top() - 10.0);
            let number = format!("{}", (beat / bar).round() as i64 + 1);
            text(&painter.with_clip_rect(area), at, Align2::LEFT_CENTER, &number, MONO.size(10.0), theme.ink[1]);
        }
    }

    // The notes: as they were sung in outline, where they are put, and their pitch from
    // moment to moment.
    let middles: Vec<f32> =
        (0..notes.len()).map(|n| voice.middle(n, &keys(voice.beat_at(notes[n].start as f64)), setting(6))).collect();
    let shape = |n: usize, pitch: f32| {
        let across = x(voice.heard(notes[n].start as f64))..=x(voice.heard(notes[n].end as f64));
        Rect::from_x_y_ranges(across, y(pitch + 0.4)..=y(pitch - 0.4))
    };
    let tuned = app.tuned(&module, &voice, &[], noot_app::ALL_BEATS);
    let points = ((to - from) / lane.width() as f64).ceil().max(1.0) as usize;
    for n in (0..notes.len()).filter(|n| shape(*n, 0.0).x_range().intersects(lane.x_range())) {
        let (silent, here) = (voice.sung.by_hand[n].is_some_and(|hand| hand.silent), shape(n, middles[n]));
        let sung = shape(n, notes[n].pitch);
        let sung = sung.with_min_x(x(notes[n].start as f64)).with_max_x(x(notes[n].end as f64));
        if (sung.min - here.min).abs().max_elem() > 0.5 || (sung.max.x - here.max.x).abs() > 0.5 {
            inside.rect_stroke(sung, 4.0, Stroke::new(1.0, theme.ink[3]), StrokeKind::Inside);
        }
        let fill = mix(colour, if silent { 0.08 } else { 0.4 }, theme.well);
        let edge = if chosen == Some(n) { Stroke::new(2.0, theme.sel) } else { Stroke::new(1.0, colour) };
        inside.rect(here, 4.0, fill, edge, StrokeKind::Inside);
        let line = (notes[n].start..notes[n].end).step_by(points).filter(|hop| tuned[*hop] > 0.0);
        let line = line.map(|hop| pos2(x(voice.heard(hop as f64)), y(tuned[hop])));
        inside.line(line.collect(), Stroke::new(1.5, theme.ink[0]));
        if here.width() > 34.0 {
            let name = note_name(middles[n].round() as i32);
            let name = if silent { format!("{name} silent") } else { name };
            // Clear of the outline, where that is close by.
            let top = if sung.intersects(here) { sung.top().min(here.top()) } else { here.top() };
            let at = pos2(here.left() + 5.0, top - 7.0);
            text(&inside, at, Align2::LEFT_CENTER, &name, MONO.size(10.0), theme.ink[1]);
        }
    }
    // Where the note that is selected would be cut.
    if let Some((note, at)) = view.note.filter(|(note, _)| *note < notes.len()) {
        let (rows, at) = (shape(note, middles[note]).expand(4.0).y_range(), voice.heard(at));
        inside.add(egui::Shape::dashed_line(
            &[pos2(x(at), rows.min), pos2(x(at), rows.max)],
            Stroke::new(1.0, theme.sel),
            3.0,
            2.0,
        ));
    }
    let meters = app.view_parts(&module.kind).iter().take_while(|part| part.kind != noot_module_api::part::VOICE);
    let now = app.reading(module.id, meters.map(|part| part.readings()).sum());
    if app.playing() && now >= 0.0 {
        inside.vline(x(now as f64 * hops), lane.y_range(), Stroke::new(1.5, theme.accent));
    }

    // The mouse in the lane.
    let id = Id::unique("voice lane");
    let response = ui.interact(lane, id, Sense::click_and_drag());
    let hop_at = |at: Pos2| from + ((at.x - lane.left()) / lane.width()) as f64 * (to - from);
    let under = |at: Pos2| (0..notes.len()).find(|n| shape(*n, middles[*n]).expand(3.0).contains(at));
    // The note whose start (0) or end (1) is there.
    let end_at = |at: Pos2| {
        let note = under(at)?;
        let across = shape(note, middles[note]).x_range();
        let near = [across.min, across.max].map(|end| (at.x - end).abs() < 6.0);
        near.iter().position(|near| *near).filter(|_| across.span() > 24.0).map(|which| (note, which))
    };
    // What is dragged is kept from the press on: the note, its pitch, and where it was held, or
    // the end of a note.
    let held: Option<(usize, f32, f32)> = ui.data(|d| d.get_temp(id));
    let end: Option<(usize, usize)> = ui.data(|d| d.get_temp(id.with("end")));
    if end.is_some() || response.hover_pos().is_some_and(|at| end_at(at).is_some()) {
        ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
    }
    if response.drag_started()
        && let Some(at) = ui.input(|i| i.pointer.press_origin())
        && let Some(note) = under(at)
    {
        ui.data_mut(|d| match end_at(at) {
            Some(end) => _ = d.insert_temp(id.with("end"), end),
            None => _ = d.insert_temp(id, (note, middles[note], at.y)),
        });
        app.run(Action::SelectVoiceNote(Some((note, voice.sung_there(hop_at(at))))));
    } else if let Some((note, which)) = end {
        if let Some(at) = response.interact_pointer_pos() {
            app.run(Action::MoveNoteEnd { note, which, to: hop_at(at), done: response.drag_stopped() });
        }
        if response.drag_stopped() {
            ui.data_mut(|d| d.remove::<(usize, usize)>(id.with("end")));
        }
    } else if let Some((note, pitch, from_y)) = held {
        let free = ui.input(|i| i.modifiers.alt);
        let last: Option<f32> = ui.data(|d| d.get_temp(id.with("to")));
        if let Some(at) = response.interact_pointer_pos().filter(|_| response.dragged()) {
            let to = pitch + (from_y - at.y) / tall;
            let to = if free { to } else { to.round() }.clamp(low as f32, high as f32);
            // A note that is held still is not moved to the nearest step.
            if last.is_some() || (at.y - from_y).abs() > 4.0 {
                ui.data_mut(|d| d.insert_temp(id.with("to"), to));
                app.run(Action::PutNoteOn { note, pitch: to, done: false });
            }
        }
        if response.drag_stopped() {
            ui.data_mut(|d| {
                d.remove::<(usize, f32, f32)>(id);
                d.remove::<f32>(id.with("to"));
            });
            if let Some(pitch) = last {
                app.run(Action::PutNoteOn { note, pitch, done: true });
            }
        }
    } else if response.dragged() {
        let by = -(response.drag_delta().x / lane.width()) as f64 * (to - from);
        app.run(Action::ShowInVoice { from: from + by, to: to + by });
    }
    if let Some(at) = response.interact_pointer_pos().filter(|_| response.clicked()) {
        app.run(Action::SelectVoiceNote(under(at).map(|note| (note, voice.sung_there(hop_at(at))))));
        if let Some(note) = under(at).filter(|_| response.double_clicked()) {
            app.run(Action::PutNoteBack(note));
        }
    }
    // The places that an effect of a pattern can go to: a line, and a flag that is dragged.
    // The start of the recording is the first of them.
    let hop = voice.sung.found.hop;
    for (n, at) in std::iter::once(0).chain(slices.iter().copied()).enumerate() {
        let across = x(voice.heard(at as f64 / hop));
        if !lane.x_range().contains(across) {
            continue;
        }
        let flag = Rect::from_min_size(pos2(across, lane.top() + 1.0), vec2(30.0, 15.0));
        inside.vline(across, lane.y_range(), Stroke::new(1.0, theme.sel));
        inside.rect_filled(flag, 2.0, theme.sel);
        let name = format!("{}{:02X}", noot_module_api::voice::PLACE, n + 1);
        text(&inside, flag.center(), Align2::CENTER_CENTER, &name, MONO.size(10.0), theme.well);
        let Some(place) = n.checked_sub(1) else { continue };
        let held = ui.interact(flag, Id::unique(("voice place", place)), Sense::click_and_drag());
        if held.double_clicked() {
            app.run(Action::RemovePlace(place));
        } else if let Some(to) = held.interact_pointer_pos().filter(|_| held.dragged() || held.drag_stopped()) {
            let to = voice.sung_there(hop_at(to));
            app.run(Action::MovePlace { place, to, done: held.drag_stopped() });
        }
        held.on_hover_text(format!(
            "{name} in the effect column of a pattern goes on from here. Drag to move it. Two clicks take it away"
        ));
    }
    // The wheel goes closer to what is under the pointer, or further away.
    let turned = ui.input(|i| i.smooth_scroll_delta.y) as f64;
    if let Some(at) = response.hover_pos().filter(|_| turned != 0.0) {
        let by = (-turned / 200.0).exp2().clamp(1.0 / ZOOM, ZOOM);
        let under = hop_at(at);
        app.run(Action::ShowInVoice { from: under - (under - from) * by, to: under + (to - under) * by });
    }
}
