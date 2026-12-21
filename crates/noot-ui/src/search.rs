//! Command search: type what is wanted, and everything that can be done is listed with its key.

use crate::theme::{BODY, MONO, SMALL, Theme, text, width};
use egui::{
    Align2, Context, Id, Key, Modal, Rect, RichText, ScrollArea, Sense, Stroke, StrokeKind, TextEdit, pos2, vec2,
};
use noot_app::{Action, App};

#[derive(Default)]
pub struct State {
    words: String,
    /// The line of the list that Enter runs.
    chosen: usize,
    /// The field was given the keyboard when the search opened.
    focused: bool,
}

const ROW: f32 = 26.0;

/// `free` is where a module that is added from here goes on the floor.
pub fn show(ctx: &Context, app: &mut App, theme: &Theme, state: &mut State, free: [f32; 2]) {
    if !app.view.searching {
        *state = State::default();
        return;
    }
    let found = app.search(&state.words);
    let last = found.len().saturating_sub(1);
    let mut run = None;
    let modal = Modal::new(Id::unique("search")).show(ctx, |ui| {
        ui.set_width(620.0);
        let field = TextEdit::singleline(&mut state.words).hint_text("Type what you want to do");
        let words = ui.add(field.desired_width(f32::INFINITY));
        if !state.focused {
            words.request_focus();
            state.focused = true;
        }
        if words.changed() {
            state.chosen = 0;
        }
        let (up, down, enter) =
            ui.input(|i| (i.key_pressed(Key::ArrowUp), i.key_pressed(Key::ArrowDown), i.key_pressed(Key::Enter)));
        state.chosen = match (up, down) {
            (true, _) => state.chosen.saturating_sub(1),
            (_, true) => state.chosen + 1,
            _ => state.chosen,
        }
        .min(last);
        let count = format!("{} of {} actions", found.len(), app.searchable());
        ui.label(RichText::new(count).color(theme.ink[2]));

        ScrollArea::vertical().max_height(12.0 * ROW).auto_shrink(false).show(ui, |ui| {
            for (i, found) in found.iter().enumerate() {
                let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
                let painter = ui.painter();
                if i == state.chosen {
                    painter.rect_filled(rect, 4.0, theme.accent2);
                    if up || down {
                        response.scroll_to_me(None);
                    }
                } else if response.hovered() {
                    painter.rect_filled(rect, 4.0, theme.hi);
                }
                // What does not work where the user is now is fainter.
                let ink = if found.here { theme.ink[0] } else { theme.ink[2] };
                let name =
                    text(painter, rect.left_center() + vec2(8.0, 0.0), Align2::LEFT_CENTER, &found.name, BODY, ink);
                let mut right = rect.right() - 8.0;
                if !found.key.is_empty() {
                    let cap = Rect::from_min_max(
                        rect.right_center() - vec2(8.0 + width(painter, &found.key, MONO) + 10.0, 9.0),
                        rect.right_center() + vec2(-8.0, 9.0),
                    );
                    painter.rect(cap, 4.0, theme.m[0], Stroke::new(1.0, theme.m[4]), StrokeKind::Inside);
                    text(painter, cap.center(), Align2::CENTER_CENTER, &found.key, MONO, theme.ink[0]);
                    right = cap.left() - 8.0;
                }
                let place = text(painter, pos2(right, rect.center().y), Align2::RIGHT_CENTER, found.place, SMALL, ink);
                // What it does, in the room that is left between its name and where it works.
                let room = place.left() - name.right() - 24.0;
                if !found.help.is_empty() && width(painter, &found.help, SMALL) < room {
                    let at = name.right_center() + vec2(12.0, 0.0);
                    text(painter, at, Align2::LEFT_CENTER, &found.help, SMALL, theme.ink[2]);
                }
                if response.clicked() {
                    run = Some(i);
                }
            }
        });
        if enter && !found.is_empty() {
            run = Some(state.chosen);
        }
        ui.label(RichText::new("Enter runs it. Up and Down choose. Esc closes.").color(theme.ink[2]));
    });
    if let Some(mut found) = run.and_then(|i| found.into_iter().nth(i)) {
        if let Action::AddModule { pos, .. } = &mut found.action {
            *pos = free;
        }
        app.run_found(found);
    } else if modal.should_close() {
        app.run(Action::ShowSearch(false));
    }
}
