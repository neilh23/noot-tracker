//! The sample loader: the file list for a sample. A file is chosen and heard before it is
//! loaded. At the left are the files that were loaded last, the bookmarks and the places.

use crate::keys::{NOTE_KEYS, note_key};
use crate::sample::{Lane, seconds};
use crate::theme::{self, Theme};
use egui::{
    Align, Button, Context, Event, Id, Key, Label, Layout, Modal, Rect, RichText, ScrollArea, Sense, Stroke, Ui,
    UiBuilder, vec2,
};
use noot_app::{Action, App, Audition, Picker, Purpose, counted};
use std::path::{Path, PathBuf};

/// How wide the places at the left and the chosen file at the right are, and how high the
/// three parts are.
const PLACES: f32 = 190.0;
const ABOUT: f32 = 270.0;
const HIGH: f32 = 360.0;
/// The note at which a sample plays as it was recorded.
const OWN_PITCH: i32 = 60;

pub fn show(ctx: &Context, app: &mut App, theme: &Theme) {
    let stepped = keys(ctx, app);
    let Some(picker) = app.picker.clone() else { return };
    let mut actions = Vec::new();
    let wide = (ctx.content_rect().width() - 60.0).clamp(640.0, 920.0);
    let modal = Modal::new(Id::unique("sample loader")).show(ctx, |ui| {
        ui.set_width(wide);
        ui.label(RichText::new(title(app, &picker)).strong().size(14.0));
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if let Some(above) = picker.folder.parent()
                && ui.button("Up").on_hover_text("Go up one folder (Backspace)").clicked()
            {
                actions.push(Action::PickerGo(above.into()));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let kept = app.settings().bookmarks.contains(&picker.folder);
                let says = if kept { "Take this folder out of the bookmarks" } else { "Keep this folder at the left" };
                if ui.add(Button::selectable(kept, "Bookmark")).on_hover_text(says).clicked() {
                    actions.push(Action::ToggleBookmark);
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    let path = RichText::new(picker.folder.display().to_string()).color(theme.ink[1]);
                    ui.add(Label::new(path).truncate());
                });
            });
        });
        ui.add_space(6.0);
        // Three parts side by side, with a line between them.
        let (all, _) = ui.allocate_exact_size(vec2(wide, HIGH), Sense::hover());
        let (left, right) = (all.left() + PLACES, all.right() - ABOUT);
        for x in [left, right] {
            ui.painter().vline(x, all.y_range(), Stroke::new(1.0, theme.m[4]));
        }
        let gap = 8.0;
        part(ui, all.with_max_x(left - gap), |ui| places(ui, app, theme, &picker, &mut actions));
        part(ui, all.with_min_x(left + gap).with_max_x(right - gap), |ui| list(ui, &picker, stepped, &mut actions));
        part(ui, all.with_min_x(right + gap), |ui| about(ui, app, theme, &picker, &mut actions));
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("Cancel").clicked() {
                    actions.push(Action::ClosePicker);
                }
                let file = picker.chosen.as_ref().filter(|chosen| !is_folder(&picker, chosen));
                if ui.add_enabled(file.is_some(), Button::new("Load")).clicked() {
                    actions.push(Action::LoaderEnter);
                }
                // A voice bank is a zip file, or a folder: the one that is shown can be chosen.
                if is_for_a_bank(app, &picker) && ui.button("Use this folder").clicked() {
                    actions.push(Action::PickerChoose(picker.folder.clone()));
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.add(Label::new(RichText::new(&picker.problem).color(theme.ink[1])).truncate());
                });
            });
        });
    });
    if modal.should_close() {
        actions.push(Action::ClosePicker);
    }
    // While a file is read or plays, the loader is drawn again and again.
    if app.loading() || app.auditioning().is_some() {
        ctx.request_repaint();
    }
    actions.into_iter().for_each(|action| app.run(action));
}

/// One of the three parts of the loader, in its place.
fn part(ui: &mut Ui, place: Rect, inside: impl FnOnce(&mut Ui)) {
    // A part takes no room of its own: the three of them lie in a place that is set aside.
    let mut ui = ui.new_child(UiBuilder::new().max_rect(place).layout(Layout::top_down(Align::Min)));
    ui.set_clip_rect(place.intersect(ui.clip_rect()));
    inside(&mut ui);
}

fn is_for_a_bank(app: &App, picker: &Picker) -> bool {
    matches!(picker.purpose, Purpose::Sample { module, .. } if app.sings_with_a_bank(module))
}

fn is_folder(picker: &Picker, path: &Path) -> bool {
    picker.entries.iter().any(|entry| entry.folder && picker.folder.join(&entry.name) == path)
}

fn title(app: &App, picker: &Picker) -> String {
    match picker.purpose {
        Purpose::Sample { .. } if is_for_a_bank(app, picker) => "Load a voice bank: its zip file, or its folder".into(),
        Purpose::Sample { module, slot } => {
            let named = app.doc().module(module).map(|m| (m.name.clone(), m.samples.len()));
            match named {
                Some((name, 1)) => format!("Load a file into {name}"),
                Some((name, _)) => format!("Load a sample into slot {} of {name}", slot + 1),
                None => "Load a sample".into(),
            }
        }
        Purpose::Bench => "Load a sample to the bench".into(),
        _ => "Load a stem file: a file as long as the sample".into(),
    }
}

/// The keys of the loader. True when a key has moved the choice: the list then shows it.
fn keys(ctx: &Context, app: &mut App) -> bool {
    let held = Id::unique("loader note key");
    let mut stepped = false;
    for event in ctx.input(|i| i.events.clone()) {
        let Event::Key { key, physical_key, pressed, repeat, modifiers } = event else { continue };
        let place = physical_key.unwrap_or(key);
        if !pressed {
            // A sample that goes round its loop stops when the key that plays it goes up.
            if ctx.data(|d| d.get_temp::<Option<Key>>(held)) == Some(Some(place)) {
                ctx.data_mut(|d| d.insert_temp(held, None::<Key>));
                app.run(Action::LoaderNoteOff);
            }
            continue;
        }
        match key {
            Key::ArrowDown | Key::ArrowUp => {
                app.run(Action::LoaderStep(if key == Key::ArrowDown { 1 } else { -1 }));
                stepped = true;
            }
            _ if repeat || modifiers.command || modifiers.ctrl || modifiers.alt => {}
            Key::Enter => app.run(Action::LoaderEnter),
            Key::Space => app.run(Action::LoaderPlay),
            Key::Backspace => {
                let above = app.picker.as_ref().and_then(|picker| picker.folder.parent().map(PathBuf::from));
                above.into_iter().for_each(|above| app.run(Action::PickerGo(above)));
            }
            _ => {
                if let Some(note) = note_key(place) {
                    ctx.data_mut(|d| d.insert_temp(held, Some(place)));
                    app.run(Action::LoaderNote(note));
                }
            }
        }
    }
    stepped
}

fn heading(ui: &mut Ui, theme: &Theme, words: &str) {
    ui.add_space(4.0);
    theme::menu_heading(ui, theme, words);
}

/// A row of a list that can be chosen. A name that is too long for it is cut off.
fn row(ui: &mut Ui, chosen: bool, name: &str) -> egui::Response {
    ui.add(Button::selectable(chosen, name).truncate())
}

/// The left: the files that were loaded last, the bookmarks, and the places to start from.
fn places(ui: &mut Ui, app: &App, theme: &Theme, picker: &Picker, actions: &mut Vec<Action>) {
    let name = |path: &Path| path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned();
    ScrollArea::vertical().id_salt("loader places").max_height(HIGH).auto_shrink(false).show(ui, |ui| {
        ui.with_layout(Layout::top_down_justified(Align::Min), |ui| {
            if !picker.recent.is_empty() {
                heading(ui, theme, "LOADED LATELY");
            }
            for file in &picker.recent {
                let shown = row(ui, picker.chosen.as_ref() == Some(file), &name(file));
                let shown = shown.on_hover_text(file.display().to_string());
                if shown.double_clicked() {
                    actions.push(Action::PickerChoose(file.clone()));
                } else if shown.clicked() {
                    actions.push(Action::LoaderChoose(file.clone()));
                }
            }
            let bookmarks = &app.settings().bookmarks;
            heading(ui, theme, "BOOKMARKS");
            if bookmarks.is_empty() {
                ui.label(RichText::new("\"Bookmark\" keeps a folder here.").size(9.5).color(theme.ink[2]));
            }
            for folder in bookmarks {
                let shown = row(ui, *folder == picker.folder, &name(folder));
                if shown.on_hover_text(folder.display().to_string()).clicked() {
                    actions.push(Action::PickerGo(folder.clone()));
                }
            }
            heading(ui, theme, "PLACES");
            let home = std::env::var_os("HOME").map(PathBuf::from);
            let project = app.file().and_then(Path::parent).map(PathBuf::from);
            for (place, folder) in [("Home", home), ("Folder of the project", project)] {
                if let Some(folder) = folder
                    && row(ui, folder == picker.folder, place).on_hover_text(folder.display().to_string()).clicked()
                {
                    actions.push(Action::PickerGo(folder));
                }
            }
        });
    });
}

/// The middle: the folder that is shown. Its folders come first, and then its files.
fn list(ui: &mut Ui, picker: &Picker, stepped: bool, actions: &mut Vec<Action>) {
    ScrollArea::vertical().id_salt("loader list").max_height(HIGH).auto_shrink(false).show(ui, |ui| {
        ui.with_layout(Layout::top_down_justified(Align::Min), |ui| {
            for entry in &picker.entries {
                let path = picker.folder.join(&entry.name);
                let chosen = picker.chosen.as_ref() == Some(&path);
                let label = if entry.folder { format!("{}/", entry.name) } else { entry.name.clone() };
                let shown = row(ui, chosen, &label);
                if chosen && stepped {
                    shown.scroll_to_me(None);
                }
                match (entry.folder, shown.double_clicked(), shown.clicked()) {
                    (true, _, true) => actions.push(Action::PickerGo(path)),
                    (false, true, _) => actions.push(Action::PickerChoose(path)),
                    (false, false, true) => actions.push(Action::LoaderChoose(path)),
                    _ => {}
                }
            }
        });
    });
}

/// The right: the chosen file, with its wave and its loop, and the ways to hear it.
fn about(ui: &mut Ui, app: &App, theme: &Theme, picker: &Picker, actions: &mut Vec<Action>) {
    let quiet = |words: &str| RichText::new(words).color(theme.ink[1]);
    let Some(chosen) = picker.chosen.as_ref().filter(|chosen| !is_folder(picker, chosen)) else {
        ui.label(quiet("Click a file to choose it. Double-click to load it."));
        ui.label(quiet("The arrow keys go through the list. Enter loads."));
        return;
    };
    let name = chosen.file_name().unwrap_or_default().to_string_lossy().into_owned();
    ui.add(Label::new(RichText::new(name).strong()).truncate());
    let heard = app.heard_in_loader();
    if let Some(heard) = heard {
        let sound = &heard.sound;
        let channels = counted(sound.channels as usize, "channel");
        let facts = format!("{}   {} Hz   {channels}", seconds(sound.frames(), sound.rate), sound.rate.round());
        ui.label(quiet(&facts));
    }
    let (wave, _) = ui.allocate_exact_size(vec2(ui.available_width(), 84.0), Sense::hover());
    theme::well(ui.painter(), wave, 4.0, theme.well, theme);
    let Some(heard) = heard else { return };
    let sound = &heard.sound;
    let lane = Lane { rect: wave.shrink(2.0), frames: (0, sound.frames()) };
    let painter = ui.painter().with_clip_rect(wave);
    (0..sound.channels as usize).for_each(|side| lane.wave(&painter, sound, &heard.peaks, side, theme.sel));
    if let Some((start, end, _)) = heard.round {
        for frame in [start, end] {
            painter.vline(lane.x(frame), wave.y_range(), Stroke::new(1.5, theme.volume));
        }
    }
    let playing = app.auditioning().filter(|(of, _)| **of == Audition::File(chosen.clone()));
    if let Some((_, at)) = playing {
        painter.vline(lane.x(at), wave.y_range(), Stroke::new(1.5, theme.accent));
    }
    ui.label(quiet(&match heard.round {
        Some((start, end, back)) => {
            let how = if back { ", back and forth" } else { "" };
            format!("Loop: {} to {}{how}", seconds(start, sound.rate), seconds(end, sound.rate))
        }
        None => "No loop".into(),
    }));
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        if ui.button(if playing.is_some() { "Stop" } else { "Play" }).on_hover_text("Space").clicked() {
            actions.push(Action::LoaderPlay);
        }
        let mut on = !app.settings().no_play_when_chosen;
        if ui.checkbox(&mut on, "Play when chosen").clicked() {
            actions.push(Action::SetPlayWhenChosen(on));
        }
    });
    let mut in_time = app.settings().preview_in_time;
    if ui.checkbox(&mut in_time, "In time with the song").clicked() {
        actions.push(Action::SetPreviewInTime(in_time));
    }
    ui.add_space(6.0);
    // The key that plays the sample as it was recorded, in the octave of the pattern editor.
    let own = usize::try_from(OWN_PITCH - 12 * (app.view.octave + 1)).ok().and_then(|key| NOTE_KEYS.get(key));
    ui.label(quiet(&match own {
        Some(key) => format!("The note keys play it. {} is its own pitch.", key.name()),
        None => "The note keys play it. Its own pitch is in octave 4.".into(),
    }));
    if heard.round.is_some() {
        ui.label(quiet("It goes round its loop while the key is down."));
    }
}
