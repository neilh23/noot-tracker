//! The chord progression editor, along the bottom of the song editor: the progressions that
//! are kept with the project and the common ones, the chords of the one being written, and
//! the chords of the key with the circle of fifths.

use crate::theme::{self, BODY, CAPS, MONO, SMALL, STRONG, Theme, mix, text};
use egui::{Align2, Id, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};
use noot_app::{Action, App, COMMON, numerals};
use noot_doc::{Progression, bar_ticks};
use noot_music::{Chord, Key};
use std::f32::consts::TAU;

pub const HEIGHT: f32 = 340.0;
/// How wide the list of progressions is, and the part for the key.
const LIST: f32 = 270.0;
const KEY: f32 = 400.0;
/// The card of a chord, and the gap to the next.
const CARD: Vec2 = vec2(132.0, 124.0);
const GAP: f32 = 8.0;
/// The circle of fifths from its middle out: the hole, where the minor chords end, and the rim.
const RINGS: [f32; 3] = [34.0, 66.0, 98.0];

/// Draws the editor. Gives the place of the pointer while the progression is dragged to the
/// song, and whether it was let go in this frame.
pub fn show(
    ui: &mut Ui,
    app: &mut App,
    theme: &Theme,
    editing: &mut Option<(Id, String)>,
    area: Rect,
) -> Option<(Pos2, bool)> {
    let painter = ui.painter_at(area);
    painter.rect_filled(area, 0.0, theme.m[1]);
    painter.hline(area.x_range(), area.top() + 0.5, Stroke::new(1.0, theme.m[4]));
    let list = area.with_max_x(area.left() + LIST);
    let key = area.with_min_x(area.right() - KEY);
    for edge in [list.right(), key.left()] {
        painter.vline(edge, area.y_range(), Stroke::new(1.0, theme.m[4]));
    }
    show_list(ui, app, theme, list);
    show_key(ui, app, theme, key);
    show_chords(ui, app, theme, editing, Rect::from_min_max(list.right_top(), key.left_bottom()))
}

/// The progressions that can be taken up: the ones kept with the project, and the common ones.
fn show_list(ui: &Ui, app: &mut App, theme: &Theme, area: Rect) {
    let painter = ui.painter_at(area);
    let doc = app.doc().clone();
    let key = app.key_at_cursor();
    text(
        &painter,
        area.left_top() + vec2(14.0, 24.0),
        Align2::LEFT_CENTER,
        "Progressions",
        STRONG.size(13.0),
        theme.ink[0],
    );
    let mut y = area.top() + 50.0;
    let heading = |y: &mut f32, words: &str| {
        text(&painter, pos2(area.left() + 14.0, *y), Align2::LEFT_CENTER, words, CAPS, theme.ink[2]);
        *y += 18.0;
    };
    let row = |y: &mut f32, id: Id, name: &str, about: &str, chosen: bool| {
        let rect = Rect::from_min_size(pos2(area.left() + 8.0, *y - 11.0), vec2(area.width() - 16.0, 22.0));
        let response = ui.interact(rect, id, Sense::click());
        if chosen || response.hovered() {
            painter.rect_filled(rect, 4.0, if chosen { theme.sel2 } else { theme.hi });
        }
        text(&painter, rect.left_center() + vec2(8.0, 0.0), Align2::LEFT_CENTER, name, BODY, theme.ink[0]);
        text(&painter, rect.right_center() - vec2(8.0, 0.0), Align2::RIGHT_CENTER, about, SMALL, theme.ink[2]);
        *y += 23.0;
        response.clicked()
    };
    heading(&mut y, "SAVED IN THIS PROJECT");
    if doc.progressions.is_empty() {
        text(&painter, pos2(area.left() + 16.0, y), Align2::LEFT_CENTER, "None yet", BODY, theme.ink[2]);
        y += 23.0;
    }
    for saved in &doc.progressions {
        let chords: Vec<String> = saved.chords.iter().map(|step| step.chord.name(key)).collect();
        let id = Id::unique(("saved progression", &saved.name));
        if row(&mut y, id, &saved.name, &chords.join(" "), app.view.progression == *saved) {
            app.run(Action::SetProgression(saved.clone()));
        }
    }
    y += 8.0;
    heading(&mut y, "COMMON PROGRESSIONS");
    for (which, common) in COMMON.iter().enumerate() {
        if row(&mut y, Id::unique(("common progression", which)), common.name, &common.numerals(), false) {
            app.run(Action::LoadCommon(which));
        }
    }
}

/// The progression that is being written: its name, what can be done with it, and a card
/// for each of its chords.
fn show_chords(
    ui: &mut Ui,
    app: &mut App,
    theme: &Theme,
    editing: &mut Option<(Id, String)>,
    area: Rect,
) -> Option<(Pos2, bool)> {
    let doc = app.doc().clone();
    let progression = app.view.progression.clone();
    let key = app.key_at_cursor();
    let bar = bar_ticks(doc.time_signature);
    let painter = ui.painter_at(area);
    let centre = area.top() + 24.0;

    let bars = progression.length() as f64 / bar as f64;
    let length = format!("{bars} {}", if bars == 1.0 { "bar" } else { "bars" });
    let playing = app.progression_playing();
    let saved = doc.progressions.iter().any(|saved| saved.name == progression.name);
    let buttons = [
        (if playing.is_some() { "Stop" } else { "Play progression" }, true, Action::PlayProgression),
        ("Save", true, Action::SaveProgression),
        ("Delete", saved, Action::DeleteProgression(progression.name.clone())),
    ];
    let put = format!("Put in the song at bar {}", crate::timeline::place(&doc, app.view.song_cursor));
    // The title is left out where there is not the room for it beside the buttons.
    let (title, kind) = ("Chord progression editor", STRONG.size(13.0));
    let strong = |label: &str| theme::width(&painter, label, STRONG) + 30.0;
    let of_buttons: f32 = buttons.iter().filter(|(_, there, _)| *there).map(|(label, ..)| strong(label)).sum();
    let rest = 170.0 + 10.0 + theme::width(&painter, &length, BODY) + 14.0 + of_buttons + strong(&put) + 12.0;
    let mut x = area.left() + 14.0;
    if x + theme::width(&painter, title, kind) + 14.0 + rest <= area.right() {
        x = text(&painter, pos2(x, centre), Align2::LEFT_CENTER, title, kind, theme.ink[0]).right() + 14.0;
    }
    let field = Rect::from_min_size(pos2(x, centre - 13.0), vec2(170.0, 26.0));
    if let Some(name) = theme::text_field(ui, Id::unique("progression name"), field, &progression.name, editing) {
        app.run(Action::SetProgression(Progression { name, ..progression.clone() }));
    }
    let length = text(&painter, pos2(field.right() + 10.0, centre), Align2::LEFT_CENTER, &length, BODY, theme.ink[2]);
    let mut x = length.right() + 14.0;
    for (label, there, action) in buttons {
        if !there {
            continue;
        }
        let rect =
            Rect::from_min_size(pos2(x, centre - 12.0), vec2(theme::width(&painter, label, STRONG) + 22.0, 24.0));
        let lit = playing.is_some() && action == Action::PlayProgression;
        if theme::button(ui, Id::unique(("progression", label)), rect, label, lit, theme).clicked() {
            app.run(action);
        }
        x = rect.right() + 8.0;
    }

    // Clicked, it goes to the cursor of the song. Dragged, it goes where it is let go.
    // It is at the right, or after the other buttons where there is not the room for that.
    let label = put;
    let wide = theme::width(&painter, &label, STRONG) + 22.0;
    let rect = Rect::from_min_size(pos2((area.right() - wide - 12.0).max(x), centre - 12.0), vec2(wide, 24.0));
    let put = ui.interact(rect, Id::unique("progression to song"), Sense::click_and_drag());
    theme::cap(&painter, rect, 5.0, theme);
    text(&painter, rect.center(), Align2::CENTER_CENTER, &label, STRONG, theme.sel);
    if put.clicked() {
        app.run(Action::DropProgressionHere);
    }
    let dragged = ui.input(|i| i.pointer.latest_pos()).filter(|_| put.dragged() || put.drag_stopped());

    let top = area.top() + 50.0;
    let in_a_row = ((area.width() - 20.0) / (CARD.x + GAP)).floor().max(1.0) as usize;
    let card_at = |n: usize| {
        let (across, down) = ((n % in_a_row) as f32, (n / in_a_row) as f32);
        Rect::from_min_size(pos2(area.left() + 14.0 + across * (CARD.x + GAP), top + down * (CARD.y + GAP)), CARD)
    };
    let mut changed = None;
    for (n, step) in progression.chords.iter().enumerate() {
        let card = card_at(n);
        let at = |x: f32, y: f32| card.left_top() + vec2(x, y);
        let outside = key.is_some_and(|key| !key.holds_chord(step.chord));
        let (fill, edge) = match outside {
            true => (mix(theme.accent, 0.16, theme.m[0]), theme.accent),
            false => (theme.m[0], theme.m[4]),
        };
        painter.rect(card, 6.0, fill, Stroke::new(1.0, edge), StrokeKind::Inside);
        if playing == Some(n) {
            painter.rect_stroke(card, 6.0, Stroke::new(2.5, theme.accent), StrokeKind::Inside);
        }
        let name = step.chord.name(key);
        let name = text(&painter, at(10.0, 20.0), Align2::LEFT_CENTER, &name, STRONG.size(18.0), theme.ink[0]);
        if let Some(key) = key {
            let numeral = pos2(name.right() + 6.0, name.center().y + 3.0);
            text(&painter, numeral, Align2::LEFT_CENTER, &key.numeral(step.chord), SMALL, theme.ink[2]);
        }
        let remove = Rect::from_min_size(at(CARD.x - 24.0, 4.0), vec2(20.0, 20.0));
        if theme::flat_button(ui, Id::unique(("progression remove", n)), remove, "x", theme).clicked() {
            let mut now = progression.clone();
            now.chords.remove(n);
            changed = Some(now);
        }
        // Longer or shorter, half a bar at a time.
        let bars = step.length as f64 / bar as f64;
        let turned =
            theme::stepper(ui, Id::unique(("progression length", n)), at(10.0, 40.0), &bars.to_string(), theme);
        let unit = if bars == 1.0 { "bar" } else { "bars" };
        text(&painter, at(14.0 + theme::STEPPER, 52.0), Align2::LEFT_CENTER, unit, SMALL, theme.ink[2]);
        if turned != 0 {
            let mut now = progression.clone();
            now.chords[n].length = (step.length + turned as i64 * bar / 2).max(bar / 2);
            changed = Some(now);
        }
        text(&painter, at(10.0, 80.0), Align2::LEFT_CENTER, step.chord.kind().words, SMALL, theme.ink[1]);
        let notes = step.chord.note_names(key).join(" ");
        text(&painter, at(10.0, 97.0), Align2::LEFT_CENTER, &notes, MONO, theme.ink[0]);
        if outside {
            text(&painter, at(10.0, 113.0), Align2::LEFT_CENTER, "outside the key", SMALL, theme.accent);
        }
    }
    if let Some(now) = changed {
        app.run(Action::SetProgression(now));
    }

    // After the last chord, the place to type the next one. It keeps the keyboard after
    // Enter, so that a series of chords is typed one after the other.
    let card = card_at(progression.chords.len());
    painter.rect_stroke(card, 6.0, Stroke::new(1.0, theme.m[4]), StrokeKind::Inside);
    text(&painter, card.left_top() + vec2(10.0, 18.0), Align2::LEFT_CENTER, "ADD A CHORD", CAPS, theme.ink[2]);
    let field = Rect::from_min_size(card.left_top() + vec2(10.0, 32.0), vec2(CARD.x - 20.0, 26.0));
    let id = Id::unique("progression chord");
    if let Some(name) = theme::text_field(ui, id, field, "", editing) {
        app.run(Action::TypeChord(name));
        if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            ui.memory_mut(|memory| memory.request_focus(id));
        }
    }
    for (n, words) in
        ["Type its name: E major,", "C minor 7, Cm7, F add6", "or G/B, then Enter"].into_iter().enumerate()
    {
        let at = card.left_top() + vec2(10.0, 76.0 + n as f32 * 14.0);
        text(&painter, at, Align2::LEFT_CENTER, words, SMALL, theme.ink[2]);
    }
    if let Some(key) = key.filter(|_| !progression.chords.is_empty()) {
        let line = format!("As numerals: {}", numerals(key, progression.chords.iter().map(|step| step.chord)));
        text(&painter, area.left_bottom() + vec2(14.0, -12.0), Align2::LEFT_CENTER, &line, MONO, theme.ink[1]);
    }
    dragged.map(|at| (at, put.drag_stopped()))
}

/// The key that is written in, its chords, and the circle of fifths. A click on a chord
/// puts it on the end of the progression.
fn show_key(ui: &Ui, app: &mut App, theme: &Theme, area: Rect) {
    let painter = ui.painter_at(area);
    let key = app.key_at_cursor();
    // A song with no key has C at the top of the wheel, and the chords of C major.
    let shown = key.unwrap_or(Key::C_MAJOR);
    let at = |x: f32, y: f32| area.left_top() + vec2(x, y);
    text(&painter, at(14.0, 24.0), Align2::LEFT_CENTER, "Key and scale", STRONG.size(13.0), theme.ink[0]);
    let label = key.map_or("No key yet".to_string(), |key| key.name());
    let button = Rect::from_min_max(at(area.width() - 170.0, 12.0), at(area.width() - 12.0, 36.0));
    if theme::button(ui, Id::unique("progression key"), button, &label, false, theme).clicked() {
        app.run(Action::SetSongKey);
    }

    let heading = format!("CHORDS IN {} - CLICK TO ADD", shown.name().to_uppercase());
    text(&painter, at(14.0, 56.0), Align2::LEFT_CENTER, &heading, CAPS, theme.ink[2]);
    let wide = (area.width() - 28.0 - 6.0 * 4.0) / 7.0;
    for (n, chord) in shown.chords().into_iter().enumerate() {
        let rect = Rect::from_min_size(at(14.0 + n as f32 * (wide + 4.0), 68.0), vec2(wide, 40.0));
        let response = ui.interact(rect, Id::unique(("chord of the key", n)), Sense::click());
        theme::cap(&painter, rect, 5.0, theme);
        if response.hovered() {
            painter.rect_filled(rect.shrink(1.0), 4.0, theme.hi);
        }
        let numeral = shown.numeral(chord);
        text(&painter, rect.center_top() + vec2(0.0, 11.0), Align2::CENTER_CENTER, &numeral, SMALL, theme.ink[2]);
        let name = chord.name(Some(shown));
        text(&painter, rect.center_bottom() - vec2(0.0, 13.0), Align2::CENTER_CENTER, &name, STRONG, theme.ink[0]);
        if response.clicked() {
            app.run(Action::AddToProgression(chord));
        }
    }

    text(&painter, at(14.0, 126.0), Align2::LEFT_CENTER, "CIRCLE OF FIFTHS - CLICK TO ADD", CAPS, theme.ink[2]);
    show_wheel(ui, app, theme, shown, at(14.0 + RINGS[2], 138.0 + RINGS[2]));
    let home = format!("{} is at the top.", shown.chords()[0].name(Some(shown)));
    let about = [home.as_str(), "Outside: major chords.", "Inside: minor chords.", "Filled: in the key."];
    for (n, words) in about.into_iter().enumerate() {
        let at = at(28.0 + 2.0 * RINGS[2], 160.0 + n as f32 * 18.0);
        text(&painter, at, Align2::LEFT_CENTER, words, BODY, theme.ink[if n == 0 { 0 } else { 2 }]);
    }
}

/// The circle of fifths: twelve major chords round the outside, each a fifth above the one
/// before, and inside each the minor chord with the same notes. It is turned so that the
/// home chord of the key is at the top.
fn show_wheel(ui: &Ui, app: &mut App, theme: &Theme, key: Key, centre: Pos2) {
    let painter = ui.painter();
    // The home chord of a key with a minor third is one of the minor chords.
    let minor = key.scale().notes[2] == 3;
    let top = key.home + if minor { 3 } else { 0 };
    let chord = |wedge: usize, inner: bool| Chord::triad(top + 7 * wedge as u8 + if inner { 9 } else { 0 }, inner);
    // A place on the wheel: how far round from the top, as a share of a whole turn, and
    // how far out.
    let place = |round: f32, out: f32| centre + out * vec2((round * TAU).sin(), -(round * TAU).cos());

    painter.circle_filled(centre, RINGS[2], theme.m[0]);
    for wedge in 0..12 {
        for inner in [false, true] {
            let chord = chord(wedge, inner);
            let (near, far) = if inner { (RINGS[0], RINGS[1]) } else { (RINGS[1], RINGS[2]) };
            if key.holds_chord(chord) {
                let share = if chord == key.chords()[0] { 0.45 } else { 0.18 };
                // In three parts, to be round enough.
                for part in 0..3 {
                    let edge = |part: i32| (wedge as f32 - 0.5 + part as f32 / 3.0) / 12.0;
                    let (a, b) = (edge(part), edge(part + 1));
                    let corners = vec![place(a, near), place(a, far), place(b, far), place(b, near)];
                    painter.add(Shape::convex_polygon(corners, mix(theme.sel, share, theme.m[0]), Stroke::NONE));
                }
            }
            let (kind, ink) = if inner { (SMALL, theme.ink[1]) } else { (STRONG, theme.ink[0]) };
            let name = chord.name(Some(key));
            text(painter, place(wedge as f32 / 12.0, (near + far) / 2.0), Align2::CENTER_CENTER, &name, kind, ink);
        }
        let edge = (wedge as f32 + 0.5) / 12.0;
        painter.line_segment([place(edge, RINGS[0]), place(edge, RINGS[2])], Stroke::new(1.0, theme.m[4]));
    }
    for ring in RINGS {
        painter.circle_stroke(centre, ring, Stroke::new(1.0, theme.m[4]));
    }

    let all = Rect::from_center_size(centre, Vec2::splat(2.0 * RINGS[2]));
    let response = ui.interact(all, Id::unique("circle of fifths"), Sense::click());
    if let Some(at) = response.interact_pointer_pos().filter(|_| response.clicked()) {
        let away = at - centre;
        let wedge = (away.x.atan2(-away.y) / TAU * 12.0).round().rem_euclid(12.0) as usize;
        if (RINGS[0]..RINGS[2]).contains(&away.length()) {
            app.run(Action::AddToProgression(chord(wedge, away.length() < RINGS[1])));
        }
    }
}
