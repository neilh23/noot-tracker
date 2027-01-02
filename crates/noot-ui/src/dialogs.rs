//! What is shown over the window: a question to answer, the file list, the render dialog or
//! the key picker.

use crate::theme::{self, BODY, SMALL, Theme, mix};
use crate::timeline::place;
use egui::{
    Align2, Checkbox, Context, DragValue, Id, Key, Modal, ProgressBar, RichText, ScrollArea, Sense, Stroke, TextEdit,
    Ui, vec2,
};
use noot_app::{
    Action, App, Depth, FISSION_MODELS, FISSION_PAGE, Format, KeyFor, MODEL_LICENCE, MODEL_PAGE, MODEL_SERVED_BY,
    Place, Purpose, RATES, Range, SEND_KINDS, STEM_WAYS, SendPlan, SendTo, Sending, Sent, StemWay, clock, counted,
    size_text,
};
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
    } else if app.picker.as_ref().is_some_and(|picker| picker.loads_a_sample()) {
        crate::loader::show(ctx, app, theme);
    } else if let Some(picker) = app.picker.clone() {
        let loading = matches!(picker.purpose, Purpose::Open | Purpose::ImportMidi | Purpose::Model);
        let saving = !loading;
        let (title, save) = match picker.purpose {
            Purpose::Open => ("Open a project", ""),
            Purpose::SaveAs => ("Save the project as", "Save"),
            // The sample loader shows these.
            Purpose::Sample { .. } | Purpose::Bench | Purpose::Stem => ("", ""),
            Purpose::Model => ("Choose one file of the model: the others are taken from its folder", ""),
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
    } else if app.view.send.is_some() {
        chosen = send(ctx, app, theme);
    } else if app.view.stems.is_some() {
        chosen = stems(ctx, app, theme);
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

/// What the dialog "Send to slots" says will be done, or why nothing can be sent yet.
fn send_summary(app: &App, now: &Sending, plan: &SendPlan, to: &str) -> (bool, String) {
    if plan.lanes.is_empty() {
        return (false, "No lane is ticked. Tick the lanes that are to be sent first.".into());
    }
    // How many pieces each lane gives.
    let pieces = plan.pieces.len() / plan.lanes.len();
    if pieces == 0 {
        let why = match now.what {
            Sent::Selection => "Nothing is selected. Drag across the wave first.",
            _ => "No slice is picked. Click slices in the wave first.",
        };
        return (false, why.into());
    }
    if plan.left_over > 0 {
        let one = (now.what == Sent::Selection || now.one_slot) && plan.lanes.len() == 1;
        let no_slot = match (one, plan.left_over, plan.lanes.len()) {
            (true, ..) => "No slot is left for it".into(),
            (false, 1, 1) => "1 slice has no slot to go to".into(),
            (false, n, 1) => format!("{n} slices have no slot to go to"),
            (false, 1, _) => "1 sample has no slot to go to".into(),
            (false, n, _) => format!("{n} samples have no slot to go to"),
        };
        return (false, format!("{no_slot}. Choose another first slot, or another module."));
    }
    let taken: Vec<usize> = (0..plan.slots.len()).filter(|slot| plan.slots[*slot].1.is_some()).collect();
    let goes = match (now.what, pieces) {
        (Sent::Selection, _) => "The selection goes".into(),
        (_, 1) => "1 slice goes".into(),
        (_, n) => format!("{n} slices go"),
    };
    let slots = match taken[..] {
        [one] => format!("slot {}", one + 1),
        [first, .., last] => format!("the slots {} to {}", first + 1, last + 1),
        [] => String::new(),
    };
    let replaced: Vec<String> = taken
        .iter()
        .filter_map(|slot| plan.slots[*slot].0.as_ref().map(|old| format!("{old} in slot {}", slot + 1)))
        .collect();
    let replaces = match replaced.len() {
        0 => String::new(),
        n => format!(" It replaces {}: {}.", counted(n, "sample"), replaced.join(", ")),
    };
    let as_one = match (now.one_slot && pieces > 1 && app.sends_to_a_slicer(&now.to), plan.lanes.len()) {
        (false, _) => "",
        (true, 1) => ", as one sample",
        (true, _) => ", as one sample for each lane",
    };
    // From which lanes, when it is not from the sample itself alone.
    let from = match &plan.lanes[..] {
        [(0, _)] => String::new(),
        [(_, lane)] => format!(" from the lane {lane}"),
        lanes => format!(" from each of {} lanes", lanes.len()),
    };
    (true, format!("{goes}{from} to {slots} of {to}{as_one}.{replaces} One undo takes it back."))
}

/// The dialog "Stems" of the sample editor. Returns what the user asked for in it.
fn stems(ctx: &Context, app: &App, theme: &Theme) -> Option<Action> {
    let now = app.view.stems.clone()?;
    let (view, (sample, sound)) = (app.view.sample.as_ref()?, app.sample_in_editor()?);
    let mut chosen = None;
    let quiet = |text: &str| RichText::new(text).color(theme.ink[2]);
    let heading = |ui: &mut Ui, text: &str| {
        ui.add_space(10.0);
        ui.label(RichText::new(text).size(9.5).color(theme.ink[2]));
    };
    let seconds = |frames: usize| clock(frames as f64 / sound.rate);
    let (a, b) = view.selection;
    let work = app.stems_at_work();
    // The model of the way "Spleeter model": whether it is here, and how far a fetch of it is.
    let (here, fetching) = (app.model_is_here(), app.model_fetch_at_work());
    let model = &app.model_source;
    let model_size = size_text(model.bytes() as usize);
    // The model of Stem Fission: its small one, or its large one. Stem Fission fetches a
    // model itself the first time that it runs with it.
    let (size_name, _, size, _) = FISSION_MODELS[now.large as usize];
    let fission_fetches = now.way == StemWay::Fission && !app.fission_model_is_here(now.large);
    // While a question about a fetch is open, the rest waits: the dialog stays low.
    let asking = match now.way {
        StemWay::Model => !here && now.ask && fetching.is_none(),
        StemWay::Fission => fission_fetches && now.ask && work.is_none(),
        _ => false,
    };
    let has = app.stems_in_editor();
    // In a low window only the chosen way has its text, so that the buttons stay in reach.
    let low = ctx.content_rect().height() < 860.0;
    let modal = Modal::new(Id::unique("stems")).show(ctx, |ui| {
        ui.set_width(640.0);
        ui.label(RichText::new("Stems").strong().size(14.0));
        let about = "A stem is one part of a mix: the drums, the bass, the voice, or the rest. Each stem becomes a \
                     lane under the sample.";
        ui.label(quiet(about));

        heading(ui, "WHERE THE STEMS COME FROM");
        for (way, name, needs, about) in STEM_WAYS {
            // Demucs and Stem Fission are offered only when they were found on this computer.
            if way == StemWay::Demucs && now.demucs.is_none() || way == StemWay::Fission && now.fission.is_none() {
                continue;
            }
            let needs = match way {
                StemWay::Model if here => "the model is on this computer".to_string(),
                StemWay::Model => format!("needs the model: {model_size}"),
                _ => needs.to_string(),
            };
            ui.horizontal(|ui| {
                if ui.radio(now.way == way, name).clicked() {
                    chosen = Some(Action::SetStemWay(way));
                }
                ui.label(quiet(&needs));
            });
            if !low || now.way == way {
                ui.indent(name, |ui| ui.label(RichText::new(about).color(theme.ink[1])));
            }
        }

        if now.way == StemWay::Model && !here {
            heading(ui, "THE MODEL");
            let fact = |ui: &mut Ui, what: &str, text: &str| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(quiet(what));
                    ui.label(text);
                });
            };
            if let Some(done) = fetching {
                ui.label(format!("Fetching the model: {} of {model_size}", size_text(done as usize)));
                ui.add(ProgressBar::new(done as f32 / model.bytes().max(1) as f32));
                ctx.request_repaint();
            } else if now.ask {
                ui.label(RichText::new("The program will fetch the model from the internet.").strong());
                fact(ui, "From:", MODEL_PAGE);
                fact(ui, "What:", &format!("{} files, {model_size} together", model.files.len()));
                fact(ui, "Served by:", MODEL_SERVED_BY);
                fact(ui, "Licence:", MODEL_LICENCE);
                let folder = app.model_folder();
                let how = format!(
                    "The program fetches over https only, with the curl or the wget of this computer. It uses a \
                     file only when it is the file that this version of the program knows. The files go to {}. \
                     Nothing else is fetched, now or later.",
                    folder.display()
                );
                ui.label(quiet(&how));
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if ui.button(format!("Fetch {model_size}")).clicked() {
                        chosen = Some(Action::FetchModel);
                    }
                    if ui.button("Not now").clicked() {
                        chosen = Some(Action::AskForModel(false));
                    }
                });
            } else {
                let files = model.files.len();
                let missing = format!(
                    "The model is not on this computer. It is {files} files, {model_size} together. The program \
                     can fetch it when you say so. Or fetch the files with a browser, and give them to the program."
                );
                ui.label(missing);
            }
        }

        if now.way == StemWay::Fission {
            heading(ui, "THE MODEL OF STEM FISSION");
            ui.horizontal(|ui| {
                let about = ["faster, for a computer at home", "the best that it has, and much slower"];
                for (large, (name, _, size, _)) in FISSION_MODELS.into_iter().enumerate() {
                    if ui.radio(now.large == (large == 1), format!("{name}: {size}")).clicked() {
                        chosen = Some(Action::SetStemsLarge(large == 1));
                    }
                    ui.label(quiet(about[large]));
                    ui.add_space(10.0);
                }
            });
            if asking {
                ui.label(RichText::new("Stem Fission will fetch this model from the internet.").strong());
                let fact = |ui: &mut Ui, what: &str, text: &str| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(quiet(what));
                        ui.label(text);
                    });
                };
                fact(ui, "From:", FISSION_PAGE);
                fact(ui, "What:", &format!("the {} model, {size}", size_name.to_lowercase()));
                fact(ui, "Licence:", "MIT");
                let how = format!(
                    "Stem Fission fetches the files itself, over https, the first time that it runs with this \
                     model. They go to {}. NootTracker fetches nothing.",
                    app.fission_models.display()
                );
                ui.label(quiet(&how));
            } else if fission_fetches {
                ui.label(quiet(&format!("This model is not on this computer yet. Stem Fission fetches it: {size}.")));
            } else {
                ui.label(quiet("This model is on this computer."));
            }
        }

        if now.way != StemWay::Files && !asking {
            heading(ui, "WHAT");
            ui.horizontal(|ui| {
                let of = if a < b { format!("The selection: {}", seconds(b - a)) } else { "The selection".into() };
                ui.add_enabled_ui(a < b, |ui| {
                    if ui.radio(!now.whole && a < b, of).clicked() {
                        chosen = Some(Action::SetStemsWhole(false));
                    }
                });
                if ui.radio(now.whole || a == b, format!("The whole sample: {}", seconds(sound.frames()))).clicked() {
                    chosen = Some(Action::SetStemsWhole(true));
                }
            });
            ui.label(quiet("Stems of the selection are silent outside it."));
        }

        if !has.is_empty() && !asking {
            heading(ui, &format!("THE STEMS OF {}", sample.name.to_uppercase()));
            ui.horizontal_wrapped(|ui| {
                for (stem, one) in has.iter().enumerate() {
                    ui.label(&one.name);
                    if ui.small_button("Take off").on_hover_text(format!("Take {} off the sample", one.name)).clicked()
                    {
                        chosen = Some(Action::TakeStemsOff(Some(stem)));
                    }
                    ui.add_space(10.0);
                }
            });
        }

        if let Some((doing, done, time)) = work {
            ui.add_space(12.0);
            ui.label(doing);
            ui.add(ProgressBar::new(done).text(crate::sample::work_text(done, time)));
            ui.label(quiet("The editor can be used while this runs. The lanes come when it is done."));
            ctx.request_repaint();
        }

        ui.add_space(12.0);
        let each = size_text(sound.data.len() * sound.bits as usize / 8);
        let kept = matches!(view.place, Place::Bench(id) if app.doc().bench.iter().any(|one| one.id == id && one.keep));
        let saved = match kept {
            true => format!("Each stem of this sample adds {each} to the project file."),
            false => format!("Each stem of this sample is {each}. Stems are kept with the sample on the bench."),
        };
        ui.label(quiet(&format!("Each stem has a little of the other sounds in it. {saved}")));
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            match (work.is_some(), now.way) {
                (true, _) => {
                    if ui.button("Stop").clicked() {
                        chosen = Some(Action::StopStems);
                    }
                }
                (false, StemWay::Model) if fetching.is_some() => {
                    if ui.button("Stop the fetch").clicked() {
                        chosen = Some(Action::StopModelFetch);
                    }
                }
                (false, StemWay::Model) if !here => {
                    if !now.ask && ui.button("Get the model...").clicked() {
                        chosen = Some(Action::AskForModel(true));
                    }
                    if ui.button("Model files on this computer...").clicked() {
                        chosen = Some(Action::Browse(Purpose::Model));
                    }
                }
                (false, StemWay::Files) => {
                    if ui.button("Add a stem file...").clicked() {
                        chosen = Some(Action::MakeStems);
                    }
                }
                // The question about the fetch of Stem Fission is open: yes, or not now.
                (false, StemWay::Fission) if asking => {
                    if ui.button(format!("Make the stems, and let it fetch {size}")).clicked() {
                        chosen = Some(Action::MakeStems);
                    }
                    if ui.button("Not now").clicked() {
                        chosen = Some(Action::AskForModel(false));
                    }
                }
                (false, _) => {
                    if ui.button("Make the stems").clicked() || ui.input(|i| i.key_pressed(Key::Enter)) {
                        chosen = Some(Action::MakeStems);
                    }
                }
            }
            if !has.is_empty() && ui.button("Take all stems off").clicked() {
                chosen = Some(Action::TakeStemsOff(None));
            }
            if ui.button("Close").clicked() {
                chosen = Some(Action::ShowStems(false));
            }
        });
    });
    if modal.should_close() {
        chosen = chosen.or(Some(Action::ShowStems(false)));
    }
    chosen
}

/// The dialog "Send to slots" of the sample editor. Returns what the user asked for in it.
fn send(ctx: &Context, app: &App, theme: &Theme) -> Option<Action> {
    let (mut now, plan) = (app.view.send.clone()?, app.send_plan()?);
    let (view, (sample, _)) = (app.view.sample.as_ref()?, app.sample_in_editor()?);
    let mut chosen = None;
    let quiet = |text: &str| RichText::new(text).color(theme.ink[2]);
    let heading = |ui: &mut Ui, text: &str| {
        ui.add_space(10.0);
        ui.label(RichText::new(text).size(9.5).color(theme.ink[2]));
    };
    let name_of = |to: &SendTo| match to {
        SendTo::Module(id) => app.doc().module(*id).map_or(String::new(), |m| m.name.clone()),
        SendTo::New(kind) => app.descriptor(kind).map_or(String::new(), |d| d.name.as_str().to_string()),
    };
    let to = match &now.to {
        SendTo::Module(_) => name_of(&now.to),
        SendTo::New(_) => format!("a new {}", name_of(&now.to)),
    };
    let (ok, summary) = send_summary(app, &now, &plan, &to);
    let modal = Modal::new(Id::unique("send")).show(ctx, |ui| {
        ui.set_width(760.0);
        ui.label(RichText::new("Send to slots").strong().size(14.0));
        ui.label(quiet("A copy of each piece goes into a slot. The sample that is cut stays as it is."));

        heading(ui, "WHAT");
        ui.horizontal(|ui| {
            let selected = view.selection.0 < view.selection.1;
            let nothing = if selected { "" } else { " (nothing is selected)" };
            ui.radio_value(&mut now.what, Sent::Selection, format!("The selection{nothing}"));
            ui.radio_value(&mut now.what, Sent::Picked, format!("The picked slices: {}", view.slices.len()));
            ui.radio_value(&mut now.what, Sent::All, format!("All slices: {}", sample.slices.len() + 1));
        });
        if !app.stems_in_editor().is_empty() {
            let lanes: Vec<&str> = plan.lanes.iter().map(|(_, lane)| lane.as_str()).collect();
            let from = if lanes.is_empty() { "none is ticked".to_string() } else { lanes.join(", ") };
            ui.label(quiet(&format!("From the ticked lanes: {from}")));
        }

        heading(ui, "TO");
        ui.horizontal_wrapped(|ui| {
            for id in app.sample_modules() {
                let module = SendTo::Module(id);
                let slots = app.sample_slots_of(&module);
                let free = slots.iter().filter(|slot| slot.is_none()).count();
                let label = format!("{}: {free} of {} free", name_of(&module), slots.len());
                ui.selectable_value(&mut now.to, module, label);
            }
        });
        ui.horizontal(|ui| {
            ui.label("A new module:");
            for kind in SEND_KINDS {
                let new = SendTo::New(kind.into());
                let name = name_of(&new);
                ui.selectable_value(&mut now.to, new, name);
            }
        });

        heading(ui, &format!("SLOTS OF {}", to.to_uppercase()));
        ui.horizontal(|ui| {
            ui.label("First slot");
            let mut first = now.first + 1;
            ui.add(DragValue::new(&mut first).range(1..=plan.slots.len().max(1)));
            now.first = first - 1;
            ui.checkbox(&mut now.only_free, "Only free slots");
            ui.label(quiet("A click on a slot makes it the first slot."));
        });
        const ACROSS: usize = 8;
        const GAP: f32 = 6.0;
        let wide = (ui.available_width() - GAP * (ACROSS - 1) as f32) / ACROSS as f32;
        for (row, slots) in plan.slots.chunks(ACROSS).enumerate() {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = GAP;
                for (column, (has, takes)) in slots.iter().enumerate() {
                    let slot = row * ACROSS + column;
                    let (rect, clicked) = ui.allocate_exact_size(vec2(wide, 56.0), Sense::click());
                    // A slot that gets a piece, a slot whose sample is replaced, one that
                    // has a sample, and a free one.
                    let (colour, note) = match (has, takes) {
                        (Some(_), Some(_)) => (theme.rec, "replaced"),
                        (None, Some(_)) => (theme.accent, "new"),
                        (Some(_), None) => (theme.ink[2], ""),
                        (None, None) => (theme.m[4], ""),
                    };
                    let fill = if takes.is_some() { mix(colour, 0.18, theme.m[1]) } else { theme.m[1] };
                    ui.painter().rect_filled(rect, 4.0, fill);
                    ui.painter().rect_stroke(rect, 4.0, Stroke::new(1.0, colour), egui::StrokeKind::Inside);
                    let number = (slot + 1).to_string();
                    let ink = if takes.is_some() { colour } else { theme.ink[2] };
                    theme::text(
                        ui.painter(),
                        rect.left_top() + vec2(6.0, 10.0),
                        Align2::LEFT_CENTER,
                        &number,
                        SMALL,
                        ink,
                    );
                    theme::text(
                        ui.painter(),
                        rect.right_top() + vec2(-6.0, 10.0),
                        Align2::RIGHT_CENTER,
                        note,
                        SMALL,
                        ink,
                    );
                    // In one slot, each sample is all pieces of one lane.
                    let piece = |n: &usize| match (now.one_slot, &plan.lanes[..]) {
                        (true, [(0, _)]) => "all pieces".to_string(),
                        (true, lanes) => format!("all of {}", lanes[*n].1),
                        (false, _) => plan.pieces[*n].0.clone(),
                    };
                    let (name, ink) = match (takes, has) {
                        (Some(n), _) => (piece(n), theme.ink[0]),
                        (None, Some(old)) => (old.clone(), theme.ink[1]),
                        (None, None) => ("free".to_string(), theme.ink[3]),
                    };
                    let name = name.as_str();
                    let at = rect.left_bottom() + vec2(6.0, -5.0);
                    theme::name_within(ui.painter(), at, Align2::LEFT_BOTTOM, name, BODY, ink, wide - 12.0);
                    if clicked.clicked() {
                        now.first = slot;
                    }
                }
            });
        }

        ui.add_space(8.0);
        ui.checkbox(&mut now.fade, "Fade the ends of each piece over 2 ms, so that it does not click");
        if app.sends_to_a_slicer(&now.to) {
            ui.horizontal(|ui| {
                ui.label("In a beat slicer:");
                ui.radio_value(&mut now.one_slot, false, "A slot for each slice");
                ui.radio_value(&mut now.one_slot, true, "One slot, with a slice marker between the pieces");
            });
        }

        ui.add_space(12.0);
        ui.label(RichText::new(summary).color(if ok { theme.ink[1] } else { theme.rec }));
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            let label = match (now.what, &plan.lanes[..]) {
                (Sent::Selection, [(0, _)]) => "Send the selection".to_string(),
                (_, [(0, _)]) => format!("Send {}", counted(plan.pieces.len(), "slice")),
                _ => format!("Send {}", counted(plan.samples, "sample")),
            };
            if ui.add_enabled(ok, egui::Button::new(label)).clicked() || (ok && ui.input(|i| i.key_pressed(Key::Enter)))
            {
                chosen = Some(Action::SendNow);
            }
            if ui.button("Cancel").clicked() {
                chosen = Some(Action::ShowSend(false));
            }
        });
    });
    if modal.should_close() {
        chosen = chosen.or(Some(Action::ShowSend(false)));
    }
    if chosen.is_none() && Some(&now) != app.view.send.as_ref() {
        chosen = Some(Action::SetSend(now));
    }
    chosen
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
            _ => "no chord moves".to_string(),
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
