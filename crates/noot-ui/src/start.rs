//! The start screen: the projects that were opened lately, and a new project from a template.

use crate::logo;
use crate::theme::{self, SMALL, Theme, text};
use egui::{Align, Align2, Color32, Context, Id, Key, Layout, Modal, Rect, RichText, ScrollArea, Sense, Stroke};
use egui::{TextEdit, Ui, pos2, vec2};
use noot_app::{Action, App, COLUMN, Purpose, TEMPLATES, Template};

/// What has been typed and chosen for the new project so far.
#[derive(Default)]
pub struct State {
    name: String,
    /// Its samples are to be kept in a folder beside the project file.
    beside: bool,
    /// The name was given the keyboard when the screen opened.
    named: bool,
}

pub fn show(ctx: &Context, app: &mut App, theme: &Theme, state: &mut State) {
    let Some(chosen) = app.view.start else {
        *state = State::default();
        return;
    };
    // A question or the file list is in front of it, and has the keys.
    let in_front = app.dialog.is_some() || app.picker.is_some();
    let mut action = None;
    let recent = app.settings().recent.clone();
    let quiet = |text: &str| RichText::new(text).color(theme.ink[2]);
    let heading = |text: &str| RichText::new(text).size(9.5).color(theme.ink[2]);
    let modal = Modal::new(Id::unique("start")).show(ctx, |ui| {
        ui.set_width(900.0);
        ui.horizontal(|ui| {
            let (mark, _) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::hover());
            logo::paint(ui.painter(), mark);
            ui.label(RichText::new("noot").strong().size(22.0));
            ui.label(quiet(&format!("Version {}", env!("CARGO_PKG_VERSION"))));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("Close").clicked() {
                    action = Some(Action::CloseStart);
                }
                if ui.button("Open project...").clicked() {
                    action = Some(Action::Browse(Purpose::Open));
                }
                let mut at_launch = !app.settings().skip_start;
                if ui.checkbox(&mut at_launch, "Show this screen at start").changed() {
                    action = Some(Action::SetStartAtLaunch(at_launch));
                }
            });
        });
        ui.separator();
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(260.0);
                ui.label(heading("RECENT PROJECTS"));
                ui.add_space(4.0);
                if recent.is_empty() {
                    ui.label(quiet("No project has been saved or opened yet."));
                }
                ScrollArea::vertical().max_height(440.0).auto_shrink(false).show(ui, |ui| {
                    for path in &recent {
                        let name = path.file_stem().unwrap_or_default().to_string_lossy();
                        if ui.selectable_label(false, RichText::new(name).strong()).clicked() {
                            action = Some(Action::Open(path.clone()));
                        }
                        let folder = path.parent().map(|folder| folder.display().to_string()).unwrap_or_default();
                        ui.label(quiet(&folder).size(10.0));
                        ui.add_space(4.0);
                    }
                });
            });
            ui.separator();
            ui.vertical(|ui| {
                ui.label(heading("NEW PROJECT"));
                ui.label(quiet("Start from a template, or from nothing. All of it can be changed afterwards."));
                ui.add_space(4.0);
                for (i, template) in TEMPLATES.iter().enumerate() {
                    ui.horizontal(|ui| {
                        if ui.selectable_label(i == chosen, RichText::new(template.name).strong()).clicked() {
                            action = Some(Action::ChooseTemplate(i));
                        }
                        ui.label(quiet(template.about));
                    });
                }
                ui.add_space(8.0);
                let template = &TEMPLATES[chosen];
                picture(ui, theme, template);
                ui.add_space(8.0);
                ui.label(heading("WHAT IS IN IT"));
                for line in template.contents {
                    ui.label(format!("- {line}"));
                }
                ui.label(quiet(&format!("Tempo {}, 4/4 time, 4 rows to the beat", template.tempo)));
                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    ui.label("Name");
                    let name = ui.add(TextEdit::singleline(&mut state.name).hint_text("Untitled").desired_width(200.0));
                    if !state.named {
                        name.request_focus();
                        state.named = true;
                    }
                    ui.add_space(12.0);
                    ui.label(quiet("Samples"));
                    ui.radio_value(&mut state.beside, false, "In the project file");
                    ui.radio_value(&mut state.beside, true, "In a folder beside it");
                });
                ui.add_space(8.0);
                let enter = !in_front && ui.input(|i| i.key_pressed(Key::Enter));
                if ui.button(RichText::new("Create project").strong()).clicked() || enter {
                    let name = state.name.clone();
                    action = Some(Action::CreateProject { template: chosen, name, beside: state.beside });
                }
            });
        });
    });
    if modal.should_close() && !in_front {
        action = action.or(Some(Action::CloseStart));
    }
    if let Some(action) = action {
        app.run(action);
    }
}

/// A picture of what a template puts on the floor: its modules, each wired to the output.
fn picture(ui: &mut Ui, theme: &Theme, template: &Template) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 150.0), Sense::hover());
    let painter = ui.painter_at(rect);
    theme::well(&painter, rect, 6.0, theme.well, theme);
    if !template.chain.is_empty() {
        // A chain: each step of it is wired to all of the next.
        let apart = (rect.width() - 110.0) / (template.chain.len() - 1) as f32;
        let place = |column: usize, row: usize| {
            let down = row as f32 - (template.chain[column].len() - 1) as f32 / 2.0;
            let middle = pos2(rect.left() + 55.0 + column as f32 * apart, rect.center().y + down * 36.0);
            Rect::from_center_size(middle, vec2(84.0, 24.0))
        };
        for (column, names) in template.chain.iter().enumerate() {
            for (row, name) in names.iter().enumerate() {
                let here = place(column, row);
                for next in 0..template.chain.get(column + 1).map_or(0, |next| next.len()) {
                    let line = [here.right_center(), place(column + 1, next).left_center()];
                    painter.line_segment(line, Stroke::new(1.5, theme.audio));
                }
                painter.rect_filled(here, 4.0, theme::colour(theme::PALETTE[(column + row) % theme::PALETTE.len()]));
                text(&painter, here.center(), Align2::CENTER_CENTER, name, SMALL, Color32::WHITE);
            }
        }
        return;
    }
    let out = Rect::from_center_size(pos2(rect.right() - 90.0, rect.center().y), vec2(104.0, 36.0));
    let rows = template.modules.len().min(COLUMN);
    let boxes: Vec<Rect> = (0..template.modules.len())
        .map(|i| {
            let (column, row) = ((i / COLUMN) as f32, (i % COLUMN) as f32 - (rows - 1) as f32 / 2.0);
            let middle = pos2(rect.left() + 80.0 + column * 124.0, rect.center().y + row * 32.0);
            Rect::from_center_size(middle, vec2(104.0, 24.0))
        })
        .collect();
    for module in &boxes {
        painter.line_segment([module.right_center(), out.left_center()], Stroke::new(1.5, theme.audio));
    }
    for (i, (module, (_, name, _))) in boxes.iter().zip(template.modules).enumerate() {
        painter.rect_filled(*module, 4.0, theme::colour(theme::PALETTE[i % theme::PALETTE.len()]));
        text(&painter, module.center(), Align2::CENTER_CENTER, name, SMALL, Color32::WHITE);
    }
    painter.rect_filled(out, 4.0, theme.m[4]);
    painter.rect_stroke(out, 4.0, Stroke::new(1.0, theme.ink[2]), egui::StrokeKind::Inside);
    text(&painter, out.center(), Align2::CENTER_CENTER, "Main out", SMALL, theme.ink[0]);
}
