//! What is shown over the window: a question to answer, the file list, the render dialog or
//! the key picker.

use crate::theme::Theme;
use crate::timeline::place;
use egui::{Checkbox, Context, DragValue, Id, Key, Modal, ProgressBar, RichText, ScrollArea, TextEdit, Ui};
use noot_app::{Action, App, Depth, Format, KeyFor, Purpose, RATES, Range, clock, counted};
use noot_music::{FAMILIES, SCALES};

pub fn show(ctx: &Context, app: &mut App, theme: &Theme, file_name: &mut String, scale_search: &mut String) {
    let mut chosen = None;
    if let Some(dialog) = app.dialog.clone() {
        let modal = Modal::new(Id::unique("dialog")).show(ctx, |ui| {
            ui.set_width(440.0);
            ui.label(RichText::new(&dialog.title).strong().size(14.0));
            ui.add_space(8.0);
            ui.label(RichText::new(&dialog.text).color(theme.ink[1]));
            ui.add_space(16.0);
            ui.horizontal(|ui| {
                for (label, action) in &dialog.choices {
                    if ui.button(label).clicked() {
                        chosen = Some(action.clone());
                    }
                }
            });
        });
        if modal.should_close() {
            chosen = chosen.or(Some(Action::CloseDialog));
        }
    } else if let Some(picker) = app.picker.clone() {
        let saving = !matches!(picker.purpose, Purpose::Open | Purpose::ImportMidi | Purpose::Sample { .. });
        // A voice bank is a zip file, or a folder: the one that is shown can be chosen.
        let bank = matches!(picker.purpose, Purpose::Sample { module, .. } if app.sings_with_a_bank(module));
        let (title, save) = match picker.purpose {
            Purpose::Open => ("Open a project", ""),
            Purpose::SaveAs => ("Save the project as", "Save"),
            Purpose::Sample { .. } if bank => ("Load a voice bank: its zip file, or its folder", ""),
            Purpose::Sample { .. } => ("Load a sample", ""),
            Purpose::Render => ("Render to", "Choose"),
            Purpose::SampleCopy => ("Save a copy of the sample as", "Save"),
            Purpose::Preset { .. } => ("Save the settings of the module as a preset", "Save"),
            Purpose::Copy => ("Save a copy without history as", "Save"),
            Purpose::ImportMidi => ("Import a MIDI file", ""),
            Purpose::ExportMidi => ("Export the notes of the song as a MIDI file", "Export"),
        };
        let recent = app.settings().recent.clone();
        let modal = Modal::new(Id::unique("files")).show(ctx, |ui| {
            ui.set_width(560.0);
            ui.label(RichText::new(title).strong().size(14.0));
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if let Some(above) = picker.folder.parent()
                    && ui.button("Up").clicked()
                {
                    chosen = Some(Action::PickerGo(above.into()));
                }
                ui.label(RichText::new(picker.folder.display().to_string()).color(theme.ink[1]));
            });
            ui.add_space(6.0);
            ScrollArea::vertical().max_height(340.0).auto_shrink(false).show(ui, |ui| {
                if picker.purpose == Purpose::Open && !recent.is_empty() {
                    ui.label(RichText::new("OPENED LATELY").size(9.5).color(theme.ink[2]));
                    for path in &recent {
                        if ui.selectable_label(false, path.display().to_string()).clicked() {
                            chosen = Some(Action::PickerChoose(path.clone()));
                        }
                    }
                    ui.separator();
                }
                for entry in &picker.entries {
                    let label = if entry.folder { format!("{}/", entry.name) } else { entry.name.clone() };
                    if ui.selectable_label(false, label).clicked() {
                        let path = picker.folder.join(&entry.name);
                        match (entry.folder, saving) {
                            (true, _) => chosen = Some(Action::PickerGo(path)),
                            // Clicking a file while saving takes its name, to save over it.
                            (false, true) => *file_name = entry.name.clone(),
                            (false, false) => chosen = Some(Action::PickerChoose(path)),
                        }
                    }
                }
            });
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if saving {
                    ui.label("Name");
                    ui.text_edit_singleline(file_name);
                    if ui.button(save).clicked() && !file_name.trim().is_empty() {
                        chosen = Some(Action::PickerChoose(picker.folder.join(file_name.trim())));
                    }
                }
                if bank && ui.button("Use this folder").clicked() {
                    chosen = Some(Action::PickerChoose(picker.folder.clone()));
                }
                if ui.button("Cancel").clicked() {
                    chosen = Some(Action::ClosePicker);
                }
            });
        });
        if modal.should_close() {
            chosen = chosen.or(Some(Action::ClosePicker));
        }
    } else if let Some(done) = app.render_progress() {
        Modal::new(Id::unique("rendering")).show(ctx, |ui| {
            ui.set_width(360.0);
            ui.label(RichText::new("Rendering").strong().size(14.0));
            ui.add_space(8.0);
            ui.add(ProgressBar::new(done).show_percentage());
            ui.add_space(12.0);
            if ui.button("Stop").clicked() {
                chosen = Some(Action::StopRender);
            }
        });
        ctx.request_repaint();
    } else if app.render.open {
        chosen = render(ctx, app, theme);
    } else if app.key_picker.is_some() {
        chosen = key_picker(ctx, app, theme, scale_search);
    } else {
        scale_search.clear();
    }
    if let Some(action) = chosen {
        app.run(action);
    }
}

/// The render dialog. Returns what the user asked for in it.
fn render(ctx: &Context, app: &App, theme: &Theme) -> Option<Action> {
    let mut chosen = None;
    let mut now = app.render.options.clone();
    let quiet = |text: String| RichText::new(text).color(theme.ink[2]);
    let heading = |ui: &mut Ui, text: &str| {
        ui.add_space(10.0);
        ui.label(RichText::new(text).size(9.5).color(theme.ink[2]));
    };
    let modal = Modal::new(Id::unique("render")).show(ctx, |ui| {
        ui.set_width(520.0);
        ui.label(RichText::new("Render song").strong().size(14.0));

        heading(ui, "RANGE");
        let ranges = [
            (Range::Song, "Whole song", "the song is empty"),
            (Range::Selection, "Selection", "no block or section is selected"),
            (Range::Loop, "Loop region", "the song has no loop"),
        ];
        for (range, name, nothing) in ranges {
            let span = app.render_range(range).zip(app.range_seconds(range));
            ui.horizontal(|ui| {
                ui.add_enabled_ui(span.is_some(), |ui| ui.radio_value(&mut now.range, range, name));
                ui.label(quiet(match span {
                    Some(((from, to), seconds)) => {
                        format!("{} to {}, {}", place(app.doc(), from), place(app.doc(), to), clock(seconds))
                    }
                    None => nothing.into(),
                }));
            });
        }

        heading(ui, "FORMAT");
        ui.horizontal(|ui| {
            ui.label("File type");
            for (format, name) in [(Format::Wav, ".wav"), (Format::Flac, ".flac"), (Format::Ogg, ".ogg")] {
                ui.selectable_value(&mut now.format, format, name);
            }
        });
        ui.horizontal(|ui| {
            ui.label("Sample rate");
            for rate in RATES {
                ui.selectable_value(&mut now.rate, rate, format!("{rate} Hz"));
            }
        });
        // An ogg file has no bit depth.
        if now.format != Format::Ogg {
            ui.horizontal(|ui| {
                ui.label("Bit depth");
                ui.selectable_value(&mut now.depth, Depth::Bits16, "16 bit");
                ui.selectable_value(&mut now.depth, Depth::Bits24, "24 bit");
                if now.format == Format::Wav {
                    ui.selectable_value(&mut now.depth, Depth::Float32, "32 bit float");
                }
            });
            let whole_numbers = now.depth != Depth::Float32;
            ui.add_enabled(whole_numbers, Checkbox::new(&mut now.dither, "Dither, for 16 and 24 bit"));
        }
        ui.checkbox(&mut now.normalise, "Normalise: as loud as it can be without clipping");

        heading(ui, "START AND END");
        ui.horizontal(|ui| {
            ui.checkbox(&mut now.tail, "Let effect tails ring out at the end, for up to");
            ui.add_enabled(now.tail, DragValue::new(&mut now.tail_seconds).range(0.0..=60.0).speed(0.1).suffix(" s"));
        });
        // A seamless loop keeps its exact length: it is not faded out or trimmed.
        let fade = format!("With fade-out, to silence over those {:.1} s", now.tail_seconds);
        ui.add_enabled(now.tail && !now.seamless, Checkbox::new(&mut now.fade, fade));
        ui.add_enabled(!now.seamless, Checkbox::new(&mut now.trim, "Trim silence from the end"));
        ui.checkbox(&mut now.seamless, "Seamless loop: mix the tail of the end into the start");

        heading(ui, "DESTINATION");
        ui.checkbox(&mut now.stems, "Stems: a file for each module that makes a sound, or for each group");
        let stems = if now.stems { app.stems() } else { Vec::new() };
        if now.stems {
            let names = if stems.is_empty() { "Nothing in the song is heard".into() } else { stems.join(", ") };
            ui.label(quiet(names));
        }
        ui.horizontal(|ui| {
            let to = if now.stems { app.stems_folder() } else { app.render_file() };
            ui.label(to.display().to_string());
            if ui.button("Browse").clicked() {
                chosen = Some(Action::Browse(Purpose::Render));
            }
        });
        if let Some((seconds, bytes)) = app.render_estimate() {
            let size = match now.format {
                Format::Wav => "up to",
                Format::Flac => "less than",
                Format::Ogg => "about",
            };
            let files = if now.stems { stems.len() } else { 1 };
            let megabytes = files as f64 * bytes as f64 / 1_000_000.0;
            let long = clock(seconds);
            // A stem that turns out to be silent has no file.
            let files = if now.stems { format!("Up to {}", counted(files, "file")) } else { "One file".into() };
            ui.label(quiet(format!("{files}, up to {long} long, {size} {megabytes:.1} MB")));
        }

        ui.add_space(14.0);
        ui.horizontal(|ui| {
            let something = app.render_range(now.range).is_some();
            if ui.add_enabled(something, egui::Button::new("Render")).clicked()
                || (something && ui.input(|i| i.key_pressed(Key::Enter)))
            {
                chosen = Some(Action::Render);
            }
            let one = something && !now.stems;
            if ui.add_enabled(one, egui::Button::new("Render into a sample slot")).clicked() {
                chosen = Some(Action::RenderToSlot);
            }
            if ui.button("Cancel").clicked() {
                chosen = Some(Action::CloseRender);
            }
        });
    });
    if modal.should_close() {
        chosen = chosen.or(Some(Action::CloseRender));
    }
    if chosen.is_none() && now != app.render.options {
        chosen = Some(Action::SetRender(Box::new(now)));
    }
    chosen
}

/// The key picker: a home note, a scale from the three families, the notes and the chords of
/// the key that makes, and whether the chords of the song go with it. Returns what the user
/// asked for in it.
fn key_picker(ctx: &Context, app: &App, theme: &Theme, search: &mut String) -> Option<Action> {
    let picker = app.key_picker?;
    let (mut chosen, mut now) = (None, picker);
    let doc = app.doc();
    let quiet = |text: String| RichText::new(text).color(theme.ink[2]);
    let heading = |ui: &mut Ui, text: &str| {
        ui.add_space(10.0);
        ui.label(RichText::new(text).size(9.5).color(theme.ink[2]));
    };
    let (title, done) = match (picker.target, app.key_place(picker.target)) {
        (KeyFor::Song, _) => ("The key the song starts in".to_string(), "Set key"),
        (KeyFor::New(_), Some(tick)) => (format!("Key change at bar {}", place(doc, tick)), "Add key change"),
        (_, tick) => (format!("Key change at bar {}", place(doc, tick.unwrap_or(0))), "Change key"),
    };
    let modal = Modal::new(Id::unique("key picker")).show(ctx, |ui| {
        ui.set_width(860.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new(title).strong().size(14.0));
            if let Some(before) = app.key_before(picker.target) {
                ui.label(quiet(format!("Now: {}", before.name())));
            }
        });
        // With nothing being typed, the arrows go through the home notes and the scales, and
        // M says whether the chords go too.
        if ui.memory(|memory| memory.focused().is_none()) {
            let pressed = |key| ui.input(|i| i.key_pressed(key)) as usize;
            now.key.home = (now.key.home + 12 + pressed(Key::ArrowRight) as u8 - pressed(Key::ArrowLeft) as u8) % 12;
            let scales = SCALES.len();
            now.key.scale = (now.key.scale + scales + pressed(Key::ArrowDown) - pressed(Key::ArrowUp)) % scales;
            now.chords ^= pressed(Key::M) == 1;
        }

        heading(ui, "HOME NOTE");
        ui.horizontal(|ui| {
            for home in 0..12 {
                // Each note as the key on it would name it: Db major, but C# minor.
                let name = noot_music::Key { home, ..now.key }.note_name(home as i32);
                ui.selectable_value(&mut now.key.home, home, name);
            }
        });

        heading(ui, "SCALE");
        ui.add(TextEdit::singleline(search).hint_text("Search scales, by any name").desired_width(240.0));
        ui.add_space(4.0);
        ui.columns(3, |columns| {
            for (family, column) in columns.iter_mut().enumerate() {
                column.label(RichText::new(FAMILIES[family].to_uppercase()).size(9.5).color(theme.ink[2]));
                let scales = SCALES.iter().enumerate().filter(|(_, scale)| scale.family == family);
                for (index, scale) in scales.filter(|(_, scale)| search.trim().is_empty() || scale.matches(search)) {
                    column.horizontal(|ui| {
                        ui.selectable_value(&mut now.key.scale, index, scale.name);
                        ui.label(quiet(scale.also.join(", ")));
                    });
                }
            }
        });

        heading(ui, &format!("NOTES OF {}", now.key.name().to_uppercase()));
        ui.label(RichText::new(now.key.note_names().join("  ")).monospace());
        heading(ui, "CHORDS IN THIS KEY");
        let chords = now.key.chords().map(|chord| format!("{} {}", chord.name(Some(now.key)), now.key.numeral(chord)));
        ui.label(chords.join("    "));
        ui.label(quiet(format!("Shown on the transport as \"{}\".", now.key.short_name())));

        ui.add_space(12.0);
        let moved = app.chords_moved_by(now);
        let names = |chords: Vec<String>| chords.join(" ");
        let what = match (moved.first(), moved.last()) {
            (Some((first, _)), Some((last, _))) => {
                let bars = format!("bars {} to {}", place(doc, first.start), place(doc, last.end() - 1));
                match moved.len() {
                    1..=6 => {
                        let was = names(moved.iter().map(|(was, _)| was.chord.name(None)).collect());
                        let to = names(moved.iter().map(|(_, to)| to.name(None)).collect());
                        format!("{bars}: {was} to {to}")
                    }
                    many => format!("{bars}: {many} chords"),
                }
            }
            _ => "no chord would move".to_string(),
        };
        ui.horizontal(|ui| {
            ui.checkbox(&mut now.chords, "Move the chords too");
            ui.label(quiet(what));
        });

        ui.add_space(14.0);
        ui.horizontal(|ui| {
            if ui.button(done).clicked() || ui.input(|i| i.key_pressed(Key::Enter)) {
                chosen = Some(Action::ChooseKey);
            }
            if ui.button("Cancel").clicked() {
                chosen = Some(Action::CloseKeyPicker);
            }
        });
    });
    if modal.should_close() {
        chosen = chosen.or(Some(Action::CloseKeyPicker));
    }
    if chosen.is_none() && now != picker {
        chosen = Some(Action::SetKeyPicker(now));
    }
    chosen
}
