//! The menu under "Keys play": the module that is selected, or a split of the keys.

use crate::theme::{Theme, menu_heading, menu_row};
use egui::{Align, DragValue, Layout, Popup, PopupCloseBehavior, Response, RichText};
use noot_app::{Action, App, LAST_NOTE, NewController, note_name};
use noot_doc::KeyZone;

/// A note that is dragged up and down.
fn note(value: &mut i32) -> DragValue<'_> {
    DragValue::new(value).range(0..=LAST_NOTE).speed(0.2).custom_formatter(|n, _| note_name(n as i32))
}

pub fn menu(app: &mut App, theme: &Theme, response: &Response) {
    let mut action = None;
    // The notes are dragged in the menu, so it stays until there is a click beside it.
    let menu = Popup::menu(response).close_behavior(PopupCloseBehavior::CloseOnClickOutside);
    menu.show(|ui| {
        ui.set_width(380.0);
        let split = app.plays_split();
        menu_heading(ui, theme, "WHAT THE KEYS PLAY");
        if menu_row(ui, theme, "The module that is selected", "", !split) {
            action = Some(Action::PlaySplit(false));
        }
        if menu_row(ui, theme, "A split, or layers", "several modules at once", split) {
            action = Some(Action::PlaySplit(true));
        }
        if split {
            ui.add_space(6.0);
            for (at, zone) in app.doc().keyboard.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.add_sized(
                        [120.0, 20.0],
                        egui::Label::new(RichText::new(app.name_of(zone.plays)).strong()).truncate(),
                    );
                    let mut now = *zone;
                    let low = ui.add(note(&mut now.low)).on_hover_text("The first key it plays. Drag to change it");
                    ui.label("to");
                    let high = ui.add(note(&mut now.high)).on_hover_text("The last key it plays. Drag to change it");
                    let up = DragValue::new(&mut now.up).range(-48..=48).speed(0.1).prefix("up ");
                    let up = ui.add(up).on_hover_text("It is played this many semitones higher");
                    let done = [&low, &high, &up].iter().any(|field| field.drag_stopped() || field.lost_focus());
                    if now != *zone || done {
                        // The end that is dragged takes the other with it.
                        let high = if high.changed() { now.high } else { now.high.max(now.low) };
                        let low = now.low.min(high);
                        action = Some(Action::SetZone { at, zone: KeyZone { low, high, ..now }, done });
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("x").clicked() {
                            action = Some(Action::RemoveZone(at));
                        }
                    });
                });
            }
        }
        ui.add_space(6.0);
        menu_heading(ui, theme, "ADD TO THE SPLIT");
        let played = |id: &noot_doc::Id| app.doc().keyboard.iter().any(|zone| zone.plays == *id);
        for module in app.doc().modules.iter().filter(|module| app.takes_notes(module.id) && !played(&module.id)) {
            if menu_row(ui, theme, &module.name, "", false) {
                action = Some(Action::AddZone(module.id));
            }
        }
        ui.add_space(6.0);
        if menu_row(ui, theme, "Put a button for this on the controller view", "for a pedal", false) {
            let plays = app.keys_play().filter(|_| !split);
            if split || plays.is_some() {
                action = Some(Action::AddController { new: NewController::Play(plays), pos: None });
            }
        }
    });
    if let Some(action) = action {
        app.run(action);
    }
}
