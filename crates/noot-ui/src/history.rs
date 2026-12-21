//! The project history: every step and snapshot, what they take up, and what can be let go.

use crate::theme::{self, BODY, SMALL, STRONG, Theme, text};
use egui::{Align, Align2, Context, Id, Key, Layout, Modal, RichText, ScrollArea, Sense, Stroke, StrokeKind, TextEdit};
use egui::{Ui, vec2};
use noot_app::{Action, App, Purpose, Sizes, Snapshot, age, counted, now, size_text};

/// What is being typed on the history screen.
#[derive(Default)]
pub struct State {
    /// The name for a new snapshot.
    name: String,
    /// The snapshot whose name is in the field on the right, and the name as it is typed.
    renaming: Option<u64>,
    renamed: String,
}

/// A line of the list.
enum Row {
    /// A step of the history, counted from the oldest.
    Step(usize),
    /// A snapshot, by its place in `App::snapshots`.
    Snapshot(usize),
    /// Under the chosen snapshot: what is below this line would be dropped.
    Dropped,
    Start,
}

const ROW: f32 = 22.0;
/// How far in the name of a step starts, after how long ago it was.
const NAME: f32 = 84.0;

fn quiet(theme: &Theme, text: &str) -> RichText {
    RichText::new(text).color(theme.ink[2])
}

fn heading(theme: &Theme, text: &str) -> RichText {
    RichText::new(text).size(9.5).color(theme.ink[2])
}

pub fn show(ctx: &Context, app: &mut App, theme: &Theme, state: &mut State) {
    if !app.view.history.open {
        *state = State::default();
        return;
    }
    // A question or the file list is in front of it.
    let in_front = app.dialog.is_some() || app.picker.is_some();
    let sizes = app.history_sizes().cloned().unwrap_or_default();
    let mut actions = Vec::new();
    let modal = Modal::new(Id::unique("history")).show(ctx, |ui| {
        ui.set_width(900.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Project history").strong().size(16.0));
            ui.label(quiet(theme, &format!("{} - undo steps and snapshots are saved in the project", app.name())));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("Close").clicked() {
                    actions.push(Action::ShowHistory(false));
                }
                let (history, project) = (size_text(sizes.history), size_text(sizes.project));
                ui.label(format!("History: {history} of a {project} project"));
            });
        });
        ui.label(quiet(theme, "History is never dropped automatically. Autosave and crash recovery keep it too."));
        ui.separator();
        // Nothing goes under the columns: the line between them takes all the height there is.
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(430.0);
                list(ui, app, theme, state, &sizes, &mut actions);
            });
            ui.separator();
            ui.vertical(|ui| details(ui, app, theme, state, &sizes, &mut actions));
        });
    });
    if modal.should_close() && !in_front && actions.is_empty() {
        actions.push(Action::ShowHistory(false));
    }
    for action in actions {
        app.run(action);
    }
}

fn list(ui: &mut Ui, app: &App, theme: &Theme, state: &mut State, sizes: &Sizes, actions: &mut Vec<Action>) {
    ui.label(heading(theme, "EVERY STEP, NEWEST FIRST"));
    ui.horizontal(|ui| {
        let name = TextEdit::singleline(&mut state.name).hint_text("Name of a new snapshot").desired_width(250.0);
        let typed = ui.add(name).lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        if ui.button("Snapshot here").clicked() || typed {
            actions.push(Action::TakeSnapshot(std::mem::take(&mut state.name)));
        }
    });
    ui.add_space(4.0);

    let ((total, done), snapshots, chosen) = (app.steps(), app.snapshots(), app.view.history.selected);
    // Newest first. A snapshot taken when n steps were done goes above the nth step.
    let mut oldest_first: Vec<usize> = (0..snapshots.len()).collect();
    oldest_first.sort_by_key(|&i| (snapshots[i].step, snapshots[i].id));
    let mut rows = Vec::new();
    for n in (0..=total).rev() {
        while let Some(&i) = oldest_first.last().filter(|&&i| snapshots[i].step >= n) {
            oldest_first.pop();
            rows.push(Row::Snapshot(i));
            if Some(snapshots[i].id) == chosen && n > 0 {
                rows.push(Row::Dropped);
            }
        }
        rows.push(if n == 0 { Row::Start } else { Row::Step(n - 1) });
    }

    let now = now();
    ScrollArea::vertical().max_height(400.0).auto_shrink(false).show_rows(ui, ROW, rows.len(), |ui, range| {
        for row in &rows[range] {
            let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
            let painter = ui.painter();
            let (left, right) = (rect.left_center() + vec2(8.0, 0.0), rect.right_center() - vec2(8.0, 0.0));
            let name = rect.left_center() + vec2(NAME, 0.0);
            let lit = |here: bool| {
                if here {
                    painter.rect_filled(rect, 4.0, theme.accent2);
                } else if response.hovered() {
                    painter.rect_filled(rect, 4.0, theme.hi);
                }
            };
            // A step: how many are done once it is gone to, what it is called and when it was made.
            let step = |steps: usize, label: &str, at: u64| {
                lit(steps == done);
                let ink = if steps > done { theme.ink[2] } else { theme.ink[0] };
                text(painter, left, Align2::LEFT_CENTER, &age(now, at), SMALL, theme.ink[2]);
                let note = if steps == done { "you are here" } else { "redo" };
                let mut end = right.x;
                if steps >= done {
                    end = text(painter, right, Align2::RIGHT_CENTER, note, SMALL, theme.ink[1]).left() - 8.0;
                }
                // What the step is called ends before the note at the right.
                theme::text_within(painter, name, Align2::LEFT_CENTER, label, BODY, ink, end - name.x, 1);
                response.clicked().then_some(Action::GoToStep(steps))
            };
            let action = match row {
                Row::Step(n) => app.step(*n).and_then(|s| step(n + 1, &s.label, s.at)),
                Row::Start => step(0, "Where the history starts", 0),
                Row::Snapshot(i) => {
                    let snapshot = &snapshots[*i];
                    lit(false);
                    if Some(snapshot.id) == chosen {
                        // An outline, so that it is told apart from the step the project is at.
                        painter.rect_stroke(rect, 4.0, Stroke::new(1.0, theme.accent), StrokeKind::Inside);
                    }
                    text(painter, left, Align2::LEFT_CENTER, "SNAPSHOT", SMALL, theme.accent);
                    let about = format!("{} - {}", age(now, snapshot.at), size_text(held(sizes, snapshot)));
                    let about = text(painter, right, Align2::RIGHT_CENTER, &about, SMALL, theme.ink[1]);
                    let (left, room) = (Align2::LEFT_CENTER, about.left() - 8.0 - name.x);
                    theme::text_within(painter, name, left, &snapshot.name, STRONG, theme.ink[0], room, 1);
                    response.clicked().then_some(Action::SelectSnapshot(Some(snapshot.id)))
                }
                Row::Dropped => {
                    let note = "history before this point would be dropped";
                    text(painter, name, Align2::LEFT_CENTER, note, SMALL, theme.rec);
                    None
                }
            };
            actions.extend(action);
        }
    });
    ui.add_space(4.0);
    ui.label(quiet(
        theme,
        "Click a step to go to it. Going back to a snapshot is a step too: it can be undone, and nothing made \
         after the snapshot is lost.",
    ));
}

/// What a snapshot holds, in bytes.
fn held(sizes: &Sizes, snapshot: &Snapshot) -> usize {
    sizes.snapshots.iter().find(|(id, _)| *id == snapshot.id).map_or(0, |(_, size)| *size)
}

/// What there is of something, with what it takes up at the right.
fn line(ui: &mut Ui, theme: &Theme, what: &str, size: usize) {
    ui.horizontal(|ui| {
        ui.label(what);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.label(quiet(theme, &size_text(size))));
    });
}

fn figure(ui: &mut Ui, theme: &Theme, name: &str, size: usize, was: Option<usize>) {
    ui.vertical(|ui| {
        ui.set_width(130.0);
        ui.label(heading(theme, name));
        ui.label(RichText::new(size_text(size)).strong().size(15.0));
        if let Some(was) = was {
            ui.label(quiet(theme, &format!("was {}", size_text(was))));
        }
    });
}

fn details(ui: &mut Ui, app: &App, theme: &Theme, state: &mut State, sizes: &Sizes, actions: &mut Vec<Action>) {
    let snapshots = app.snapshots();
    let chosen = app.view.history.selected.and_then(|id| snapshots.iter().find(|s| s.id == id));
    ui.label(heading(theme, "SNAPSHOT"));
    match chosen {
        None => {
            let how = "Choose a snapshot in the list to rename it, go back to it or drop the history before it.";
            ui.label(quiet(theme, how));
        }
        Some(snapshot) => {
            let id = snapshot.id;
            if state.renaming != Some(id) {
                (state.renaming, state.renamed) = (Some(id), snapshot.name.clone());
            }
            ui.horizontal(|ui| {
                let name = ui.add(TextEdit::singleline(&mut state.renamed).desired_width(230.0));
                if name.lost_focus() && state.renamed.trim() != snapshot.name {
                    actions.push(Action::RenameSnapshot { id, name: state.renamed.clone() });
                    // The field shows the name the snapshot then has.
                    state.renaming = None;
                }
                ui.label(quiet(theme, &format!("{} - {}", age(now(), snapshot.at), size_text(held(sizes, snapshot)))));
            });
            ui.horizontal(|ui| {
                if ui.button("Go back to this snapshot").clicked() {
                    actions.push(Action::GoToSnapshot(id));
                }
                if ui.button("Delete snapshot...").clicked() {
                    actions.push(Action::DeleteSnapshot { id, sure: false });
                }
            });
            ui.add_space(10.0);
            ui.separator();
            drop_card(ui, app, theme, sizes, snapshot, actions);
        }
    }
    ui.add_space(10.0);
    ui.separator();

    ui.label(RichText::new("Save a copy without history").strong());
    ui.label(quiet(
        theme,
        "For sharing. The history holds things that were deleted, so leave it out of a copy you give away. \
         This project is left alone.",
    ));
    let mut with = !app.view.history.copy_without_snapshots && !snapshots.is_empty();
    let include = format!("Include the {}", counted(snapshots.len(), "snapshot"));
    if !snapshots.is_empty() && ui.checkbox(&mut with, include).changed() {
        actions.push(Action::SetCopySnapshots(with));
    }
    ui.horizontal(|ui| {
        if ui.button("Save a copy...").clicked() {
            actions.push(Action::Browse(Purpose::Copy));
        }
        ui.label(quiet(theme, &format!("The copy: {}", size_text(sizes.copy[if with { 0 } else { 1 }]))));
    });
}

/// What dropping the history before a snapshot would do, shown before it is done.
fn drop_card(ui: &mut Ui, app: &App, theme: &Theme, sizes: &Sizes, snapshot: &Snapshot, actions: &mut Vec<Action>) {
    let Some(dropping) = &sizes.dropping else { return };
    let name = &snapshot.name;
    ui.label(RichText::new(format!("Drop all history before {name}")).strong());
    if dropping.steps == 0 {
        ui.label(quiet(theme, "There is no history before this snapshot."));
        return;
    }
    ui.label(quiet(theme, &format!("Undo will then step back only as far as {name}. This cannot be undone.")));
    ui.add_space(4.0);
    ui.label(heading(theme, "WHAT GOES"));
    line(ui, theme, &counted(dropping.steps, "undo step"), dropping.steps_size);
    line(ui, theme, "Samples kept only so that those steps could be undone", dropping.samples);
    ui.add_space(4.0);
    ui.label(heading(theme, "WHAT STAYS"));
    let (steps, kept) = (counted(dropping.stays_steps, "step"), counted(dropping.stays_snapshots, "snapshot"));
    ui.label(format!("Everything from {name} onwards: {steps}, {kept}"));
    let older: Vec<&Snapshot> = app.snapshots().iter().filter(|s| s.step < snapshot.step).collect();
    for old in &older {
        let mut keep = !app.view.history.letting_go.contains(&old.id);
        ui.horizontal(|ui| {
            if ui.checkbox(&mut keep, format!("Keep snapshot {}", old.name)).changed() {
                actions.push(Action::KeepSnapshot { id: old.id, keep });
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(quiet(theme, &size_text(held(sizes, old))));
            });
        });
    }
    if !older.is_empty() {
        ui.label(quiet(
            theme,
            "Older snapshots are kept unless you untick them. Each can still be gone back to as a whole, but the \
             steps between them are gone.",
        ));
    }
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        figure(ui, theme, "FREES", dropping.frees, None);
        figure(ui, theme, "HISTORY AFTER", dropping.history_after, Some(sizes.history));
        figure(ui, theme, "PROJECT AFTER", dropping.project_after, Some(sizes.project));
    });
    ui.add_space(4.0);
    if ui.button(format!("Drop {}...", counted(dropping.steps, "step"))).clicked() {
        actions.push(Action::DropHistory { before: snapshot.id, sure: false });
    }
}
