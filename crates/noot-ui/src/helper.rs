//! The chord helper of the pattern editor: the chord and the key that are written against,
//! the note keys with the notes of each marked, and what the note at the cursor is and
//! what it becomes under the chords of the song.

use crate::theme::{self, BODY, CAPS, MONO, SMALL, STRONG, Theme, mix, text};
use egui::{Align2, Color32, Id, Painter, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use noot_app::{Action, App, Helper, Tone, note_name};
use noot_doc::{Note, Pattern};
use noot_music::Key;

pub const WIDTH: f32 = 380.0;

/// The most places in the song that are listed with the notes heard there.
const PLACES: usize = 8;

fn card(painter: &Painter, theme: &Theme, rect: Rect) {
    painter.rect(rect, 6.0, theme.m[0], Stroke::new(1.0, theme.m[4]), StrokeKind::Inside);
}

/// What a note of the chord, and a note of the key, are filled with.
fn fills(theme: &Theme) -> [Color32; 2] {
    [theme.accent, mix(theme.accent, 0.28, theme.m[0])]
}

/// The names of notes in a row of small boxes that ends at `right`.
fn tones(painter: &Painter, theme: &Theme, right: Pos2, names: &[String], strong: bool) {
    let mut x = right.x - names.len() as f32 * 30.0 + 4.0;
    for name in names {
        let tone = Rect::from_min_size(pos2(x, right.y - 10.0), vec2(26.0, 20.0));
        let (fill, ink) = if strong { (fills(theme)[0], Color32::WHITE) } else { (fills(theme)[1], theme.ink[0]) };
        painter.rect(tone, 5.0, fill, Stroke::new(1.0, mix(theme.accent, 0.6, theme.m[0])), StrokeKind::Inside);
        text(painter, tone.center(), Align2::CENTER_CENTER, name, STRONG.size(11.0), ink);
        x += 30.0;
    }
}

/// An octave of note keys as the keys of a piano, each with its note and the key that types
/// it. `first` is the first of its twelve keys among the note keys, and `step` its note.
fn piano(painter: &Painter, theme: &Theme, keys: Rect, helper: &Helper, first: usize, step: i32) {
    let names = helper.key.unwrap_or(Key::C_MAJOR);
    let wide = keys.width() / 7.0;
    let typed = |semitone: usize| crate::keys::NOTE_KEYS[first + semitone].name();
    for (n, semitone) in [0, 2, 4, 5, 7, 9, 11].into_iter().enumerate() {
        let key = Rect::from_min_size(keys.left_top() + vec2(n as f32 * wide, 0.0), vec2(wide - 3.0, keys.height()));
        let (fill, ink) = match helper.tone(step + semitone as i32) {
            Tone::InChord => (fills(theme)[0], Color32::WHITE),
            Tone::InKey => (fills(theme)[1], theme.ink[0]),
            Tone::Outside => (theme.m[1], theme.ink[2]),
        };
        painter.rect(key, 4.0, fill, Stroke::new(1.0, theme.m[4]), StrokeKind::Inside);
        let name = names.note_name(step + semitone as i32);
        text(painter, key.center_bottom() - vec2(0.0, 26.0), Align2::CENTER_CENTER, &name, STRONG.size(11.0), ink);
        text(painter, key.center_bottom() - vec2(0.0, 11.0), Align2::CENTER_CENTER, typed(semitone), SMALL, ink);
    }
    for (after, semitone) in [(0, 1), (1, 3), (3, 6), (4, 8), (5, 10)] {
        let centre = keys.left() + (after + 1) as f32 * wide - 1.5;
        let key = Rect::from_min_size(pos2(centre - 15.0, keys.top()), vec2(30.0, keys.height() * 0.58));
        let dark = Color32::from_rgb(0x24, 0x26, 0x2b);
        let fill = match helper.tone(step + semitone as i32) {
            Tone::InChord => fills(theme)[0],
            Tone::InKey => mix(theme.accent, 0.45, dark),
            Tone::Outside => dark,
        };
        painter.rect(key, 3.0, fill, Stroke::new(1.0, Color32::BLACK), StrokeKind::Inside);
        let name = names.note_name(step + semitone as i32);
        text(painter, key.center() - vec2(0.0, 6.0), Align2::CENTER_CENTER, &name, STRONG.size(10.0), Color32::WHITE);
        let white = Color32::from_white_alpha(170);
        text(painter, key.center() + vec2(0.0, 8.0), Align2::CENTER_CENTER, typed(semitone), SMALL, white);
    }
}

pub fn show(ui: &mut Ui, app: &mut App, theme: &Theme, pattern: &Pattern, panel: Rect) {
    let painter = ui.painter_at(panel);
    painter.rect_filled(panel, 0.0, theme.m[1]);
    painter.vline(panel.left() + 0.5, panel.y_range(), Stroke::new(1.0, theme.m[4]));
    let helper = app.helper();
    let at = |x: f32, y: f32| panel.min + vec2(x, y);
    let (left, right) = (16.0, panel.width() - 16.0);
    let inside = |top: f32, height: f32| Rect::from_min_size(at(left, top), vec2(right - left, height));

    text(&painter, at(left, 22.0), Align2::LEFT_CENTER, "Chord helper", STRONG.size(13.0), theme.ink[0]);
    let close = Rect::from_min_size(at(right - 22.0, 11.0), vec2(22.0, 22.0));
    if theme::flat_button(ui, Id::unique("close chord helper"), close, "x", theme).clicked() {
        app.run(Action::ToggleChordHelper);
    }
    let in_song = app.cursor_in_song();
    let about = match (helper.reference, in_song) {
        (true, _) => "The chord and the key the pattern was written against",
        (false, Some(_)) => "The chord and the key where this row plays in the song",
        (false, None) => "The chord and the key at the cursor of the song editor",
    };
    text(&painter, at(left, 42.0), Align2::LEFT_CENTER, about, SMALL, theme.ink[2]);

    // The chord and the key, each with its notes.
    card(&painter, theme, inside(56.0, 70.0));
    let (chord_label, key_label) =
        if helper.reference { ("REFERENCE CHORD", "REFERENCE KEY") } else { ("CHORD", "KEY") };
    let label = text(&painter, at(left + 12.0, 76.0), Align2::LEFT_CENTER, chord_label, CAPS, theme.ink[2]);
    let chord = helper.chord.map_or("none here".into(), |chord| chord.name(helper.key));
    text(
        &painter,
        pos2(label.right() + 8.0, label.center().y),
        Align2::LEFT_CENTER,
        &chord,
        STRONG.size(15.0),
        theme.ink[0],
    );
    let chord_notes = helper.chord.map_or(Vec::new(), |chord| chord.note_names(helper.key));
    tones(&painter, theme, at(right - 12.0, 76.0), &chord_notes, true);
    let label = text(&painter, at(left + 12.0, 106.0), Align2::LEFT_CENTER, key_label, CAPS, theme.ink[2]);
    let key = helper.key.map_or("No key yet".into(), |key| key.name());
    text(&painter, pos2(label.right() + 8.0, label.center().y), Align2::LEFT_CENTER, &key, STRONG, theme.ink[0]);
    // The notes of the key that the chord has not.
    let others = helper.key.map_or(Vec::new(), |key| {
        let notes = key.notes().into_iter().zip(key.note_names());
        notes.filter(|(note, _)| helper.tone(*note as i32) == Tone::InKey).map(|(_, name)| name).collect()
    });
    tones(&painter, theme, at(right - 12.0, 106.0), &others, false);

    // The note keys: the row above, an octave up, and the row below.
    card(&painter, theme, inside(136.0, 248.0));
    let octave = app.view.octave;
    for (n, (row, first, up)) in [("upper row", 12, 1), ("lower row", 0, 0)].into_iter().enumerate() {
        let top = 156.0 + n as f32 * 100.0;
        let heading = format!("TYPING KEYS - OCTAVE {}", octave + up);
        text(&painter, at(left + 12.0, top), Align2::LEFT_CENTER, &heading, CAPS, theme.ink[2]);
        text(&painter, at(right - 12.0, top), Align2::RIGHT_CENTER, row, SMALL, theme.ink[2]);
        let keys = Rect::from_min_size(at(left + 12.0, top + 12.0), vec2(right - left - 24.0, 72.0));
        piano(&painter, theme, keys, &helper, first, 12 * (octave + 1 + up));
    }
    let legend = 364.0;
    let mut x = left + 12.0;
    for (fill, words) in fills(theme).into_iter().zip(["in the chord", "in the key"]) {
        let sample = Rect::from_min_size(at(x, legend - 7.0), vec2(16.0, 14.0));
        painter.rect(sample, 4.0, fill, Stroke::new(1.0, mix(theme.accent, 0.6, theme.m[0])), StrokeKind::Inside);
        x = text(&painter, at(x + 22.0, legend), Align2::LEFT_CENTER, words, BODY, theme.ink[1]).right() - panel.left()
            + 14.0;
    }
    let lock = Rect::from_min_size(at(right - 12.0 - 44.0, legend - 12.0), vec2(44.0, 24.0));
    let label = if app.view.scale_lock { "On" } else { "Off" };
    text(&painter, lock.left_center() - vec2(8.0, 0.0), Align2::RIGHT_CENTER, "Scale lock", BODY, theme.ink[1]);
    if theme::button(ui, Id::unique("scale lock"), lock, label, app.view.scale_lock, theme).clicked() {
        app.run(Action::ToggleScaleLock);
    }

    // The note at the cursor: what it is in the chord, and what it becomes in the song.
    let cursor = app.view.cursor;
    let Some(track) = pattern.tracks.get(cursor.track) else { return };
    let cell = track.cells.get(&cursor.row).copied().unwrap_or_default();
    let mut lines: Vec<(String, String)> = Vec::new();
    match cell.note {
        Note::On(step) => {
            lines.push(("You typed".into(), note_name(step)));
            if let Some(chord) = helper.chord {
                let job = match (chord.job_of(step), helper.tone(step)) {
                    (Some(job), _) => format!("the {}", job.name()),
                    (None, Tone::Outside) if helper.key.is_some() => "outside the key".into(),
                    (None, _) => "a passing note".into(),
                };
                lines.push((format!("Its job in {}", chord.name(helper.key)), job));
            }
            if let Some(from) = app.heard_from().filter(|_| pattern.follow.mode.changes_pitch()) {
                let starts = from + pattern.note_tick(cursor.row, &cell, app.doc().swing);
                let heard = pattern.follow.heard(step, cell.pin, app.doc().harmony_at(starts));
                let bar = crate::timeline::place(app.doc(), starts);
                lines.push(match app.doc().harmony_at(starts) {
                    Some((under, key)) => {
                        let job = match under.job_of(heard) {
                            Some(job) => format!(" ({} of {})", job.name(), under.name(Some(key))),
                            None => String::new(),
                        };
                        (format!("Heard at bar {bar}, under {}", under.name(Some(key))), note_name(heard) + &job)
                    }
                    None => (format!("Heard at bar {bar}, under no chord"), note_name(heard) + " (as written)"),
                });
            }
        }
        _ => lines.push(("You typed".into(), "no note here".into())),
    }
    let top = 394.0;
    card(&painter, theme, inside(top, 34.0 + lines.len() as f32 * 22.0));
    let heading = format!("AT THE CURSOR - ROW {}, TRACK {}", cursor.row, cursor.track + 1);
    text(&painter, at(left + 12.0, top + 18.0), Align2::LEFT_CENTER, &heading, CAPS, theme.ink[2]);
    for (n, (label, value)) in lines.iter().enumerate() {
        let y = top + 40.0 + n as f32 * 22.0;
        text(&painter, at(left + 12.0, y), Align2::LEFT_CENTER, label, BODY, theme.ink[1]);
        text(&painter, at(right - 12.0, y), Align2::RIGHT_CENTER, value, MONO, theme.ink[0]);
    }

    // The track at the cursor as it is heard in each place the song plays the pattern. A
    // click on a place makes it the one that the pattern is heard under.
    let passes = app.passes(pattern);
    if !pattern.follow.mode.changes_pitch() || passes.is_empty() {
        return;
    }
    let top = top + 44.0 + lines.len() as f32 * 22.0;
    let more = passes.len().saturating_sub(PLACES);
    let listed = passes.len().min(PLACES) + (more > 0) as usize;
    card(&painter, theme, inside(top, 34.0 + listed as f32 * 22.0));
    let heading = format!("TRACK {} AS HEARD IN THE SONG", cursor.track + 1);
    text(&painter, at(left + 12.0, top + 18.0), Align2::LEFT_CENTER, &heading, CAPS, theme.ink[2]);
    let chosen = app.heard_from();
    let mut choose = None;
    for (n, pass) in passes.iter().take(PLACES).enumerate() {
        let row = Rect::from_min_size(at(left + 4.0, top + 29.0 + n as f32 * 22.0), vec2(right - left - 8.0, 22.0));
        let response = ui.interact(row, Id::unique(("helper place", n)), Sense::click());
        if chosen == Some(*pass) {
            painter.rect_filled(row, 4.0, theme.sel2);
        } else if response.hovered() {
            painter.rect_filled(row, 4.0, theme.m[2]);
        }
        let bar = format!("bar {}", crate::timeline::place(app.doc(), *pass));
        text(&painter, row.left_center() + vec2(8.0, 0.0), Align2::LEFT_CENTER, &bar, MONO, theme.ink[2]);
        let chords = app.chords_under(*pass, pattern.length());
        text(&painter, row.left_center() + vec2(78.0, 0.0), Align2::LEFT_CENTER, &chords, STRONG, theme.ink[0]);
        let heard = track.cells.iter().filter_map(|(row, cell)| app.heard_step(pattern, *pass, *row, cell));
        let notes = heard.map(note_name).collect::<Vec<_>>().join(" ");
        let notes_at = painter.with_clip_rect(row.with_min_x(row.left() + 150.0).intersect(panel));
        text(&notes_at, row.left_center() + vec2(154.0, 0.0), Align2::LEFT_CENTER, &notes, MONO, theme.ink[0]);
        if response.clicked() {
            choose = Some(Action::HearUnder(*pass));
        }
    }
    if more > 0 {
        let words = format!("and {more} more places");
        let y = top + 40.0 + PLACES as f32 * 22.0;
        text(&painter, at(left + 12.0, y), Align2::LEFT_CENTER, &words, BODY, theme.ink[2]);
    }
    if let Some(action) = choose {
        app.run(action);
    }
}
