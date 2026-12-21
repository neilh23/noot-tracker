//! The help page of a kind of module: what it is for, and what each of its settings does.

use crate::theme::Theme;
use egui::{Align, Context, Id, Layout, Modal, RichText, ScrollArea};
use noot_app::{Action, App};

pub fn show(ctx: &Context, app: &mut App, theme: &Theme) {
    let Some(page) = app.help_page() else { return };
    let quiet = |text: &str| RichText::new(text).color(theme.ink[2]);
    let mut close = false;
    let modal = Modal::new(Id::unique("help page")).show(ctx, |ui| {
        ui.set_width(640.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new(&page.name).strong().size(16.0));
            ui.label(quiet("Module help"));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| close = ui.button("Close").clicked());
        });
        if page.about.is_empty() {
            ui.label(quiet("This module says nothing about itself."));
        } else {
            ui.label(&page.about);
        }
        ui.add_space(10.0);
        let heading = if page.settings.is_empty() { "IT HAS NO SETTINGS" } else { "SETTINGS" };
        ui.label(RichText::new(heading).size(9.5).color(theme.ink[2]));
        ScrollArea::vertical().max_height(560.0).min_scrolled_height(560.0).show(ui, |ui| {
            for setting in &page.settings {
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&setting.name).strong());
                    ui.label(RichText::new(&setting.range).monospace().color(theme.ink[1]));
                });
                if !setting.does.is_empty() {
                    ui.label(RichText::new(&setting.does).color(theme.ink[1]));
                }
            }
        });
    });
    if close || modal.should_close() {
        app.run(Action::ShowHelpPage(None));
    }
}
