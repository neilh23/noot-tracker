//! The settings page: the sound card, MIDI in, hardware setups, where samples are kept, the
//! look, the help and the keys.

use crate::theme::{self, BODY, CAPS, MONO, STRONG, Theme, text};
use egui::{Align2, Event, Id, Key, Modifiers, Rect, Ui, vec2};
use noot_app::{
    Action, App, AudioSettings, CAPTURE_BARS, COMMANDS, Context, Headphones, HelpSize, Input, LiveSettings, NUDGES,
    NoteRecording, PluginFile, SCALES,
};
use noot_doc::BlockDisplay;

const RATES: [u32; 4] = [44_100, 48_000, 88_200, 96_000];
const BLOCKS: [u32; 6] = [64, 128, 256, 512, 1024, 2048];
const CORES: [(usize, &str); 3] = [(1, "One"), (2, "Two"), (4, "Four")];
const WIDE: f32 = 640.0;
/// How long before a row a recorded note may come and still go on that row, in milliseconds.
const SNAP_WINDOWS: [u32; 6] = [0, 5, 10, 20, 30, 50];
/// How tall a line of the list of keys is.
const KEY_ROW: f32 = 28.0;
/// The places commands work in, in the order the list of keys has them.
const PLACES: [(Context, &str); 9] = [
    (Context::Anywhere, "Anywhere"),
    (Context::Modules, "Module editor"),
    (Context::Mixer, "Mixer"),
    (Context::Sample, "Sample editor"),
    (Context::Pattern, "Pattern editor"),
    (Context::NoteColumn, "Pattern editor, on a note"),
    (Context::Song, "Song editor"),
    (Context::Launcher, "Launcher"),
    (Context::Controllers, "Controller editor"),
];

/// The key that was pressed since the last frame, as the command list writes it, for a
/// command that is being given a key. Esc is None: it leaves the key as it is.
fn pressed(ui: &Ui) -> Option<Option<String>> {
    ui.input(|i| {
        i.events.iter().find_map(|event| match event {
            Event::Key { key: Key::Escape, pressed: true, .. } => Some(None),
            Event::Key { key, pressed: true, modifiers, .. } => Some(Some(crate::keys::combo(*modifiers, *key))),
            // The toolkit turns these three keys into events of their own.
            Event::Copy => Some(Some(crate::keys::combo(Modifiers::COMMAND, Key::C))),
            Event::Cut => Some(Some(crate::keys::combo(Modifiers::COMMAND, Key::X))),
            Event::Paste(_) => Some(Some(crate::keys::combo(Modifiers::COMMAND, Key::V))),
            _ => None,
        })
    })
}

/// `capture` is the command that is waiting for its new key.
/// `editing` is the text that is being typed into a field.
pub fn show(
    ui: &mut Ui,
    app: &mut App,
    theme: &Theme,
    capture: &mut Option<&'static str>,
    editing: &mut Option<(Id, String)>,
) {
    let page = ui.max_rect();
    ui.painter().rect_filled(page, 0.0, theme.well2);
    if let Some(command) = *capture
        && let Some(key) = pressed(ui)
    {
        if let Some(key) = key {
            app.run(Action::SetKey { command, key });
        }
        *capture = None;
    }
    let wanted = app.settings().audio.clone();
    let (devices, sound_inputs) = (app.devices().to_vec(), app.sound_inputs().to_vec());
    let (inputs, outputs) = (app.midi_inputs().to_vec(), app.midi_outputs().to_vec());
    let setups = app.setups().to_vec();
    let module_files = app.module_files().to_vec();
    let mut folders = app.plugin_folders();
    folders.retain(|folder| folder.is_dir());
    // Some LV2 files only hold presets.
    let has_plugins = |file: &&PluginFile| file.plugins.as_ref().is_ok_and(|plugins| !plugins.is_empty());
    let shown = |file: &&PluginFile| file.plugins.is_err() || has_plugins(file);
    let plugin_files: Vec<PluginFile> = app.plugin_files().filter(shown).cloned().collect();
    let ports = inputs.len().max(1) + outputs.len().max(1);
    let listed = (devices.len() + 1 + sound_inputs.len() + 2 + ports + setups.len().max(1) + module_files.len()) as f32
        * 28.0
        + (folders.len() + plugin_files.len() + 7) as f32 * 28.0;
    let height = 2400.0 + listed + (COMMANDS.len() + 2 * PLACES.len()) as f32 * KEY_ROW;

    crate::scrolled(ui, page, "settings", height, |ui, origin| {
        let at = |y: f32| origin + vec2(40.0, y);
        let line = |ui: &Ui, y: f32, words: &str, kind: theme::Type, ink: usize| {
            text(ui.painter(), at(y), Align2::LEFT_CENTER, words, kind, theme.ink[ink]);
        };
        let heading = |ui: &Ui, y: f32, name: &str| line(ui, y, name, CAPS, 2);
        let label = |ui: &Ui, y: f32, name: &str| line(ui, y, name, BODY, 1);
        let note = |ui: &Ui, y: f32, words: &str| line(ui, y, words, MONO, 1);

        heading(ui, 28.0, "SOUND CARD");
        label(ui, 54.0, "Output");
        let mut y = 70.0;
        let choices = std::iter::once((None, "The system's default".to_string()))
            .chain(devices.into_iter().map(|(id, name)| (Some(id), name)));
        for (i, (id, name)) in choices.enumerate() {
            let row = Rect::from_min_size(at(y), vec2(WIDE, 24.0));
            if theme::button(ui, Id::unique(("device", i)), row, &name, wanted.device == id, theme).clicked() {
                app.run(Action::SetAudio(AudioSettings { device: id, ..wanted.clone() }));
            }
            y += 28.0;
        }

        y += 26.0;
        label(ui, y, "Headphones");
        let places = [
            (Headphones::Off, "None", "the click and the song go out together"),
            (Headphones::Outputs, "Outputs 3 and 4", "for a sound card with four outputs: the song stays on 1 and 2"),
            (
                Headphones::Split,
                "Right side",
                "for a cable that splits the output: the song is on the left, and each is mono",
            ),
        ];
        let names = places.map(|(_, name, _)| name);
        let chosen = places.iter().position(|(place, ..)| *place == wanted.headphones).unwrap();
        if let Some(place) = theme::segmented(ui, at(y - 13.0) + vec2(160.0, 0.0), &names, chosen, theme) {
            app.run(Action::SetAudio(AudioSettings { headphones: places[place].0, ..wanted.clone() }));
        }
        let beside = at(y) + vec2(540.0, 0.0);
        text(ui.painter(), beside, Align2::LEFT_CENTER, places[chosen].2, BODY, theme.ink[2]);
        y += 40.0;
        label(ui, y, "Sample rate");
        let rates: Vec<String> = RATES.iter().map(|r| format!("{} kHz", *r as f32 / 1000.0)).collect();
        let rates: Vec<&str> = rates.iter().map(String::as_str).collect();
        let chosen = RATES.iter().position(|r| *r == wanted.rate).unwrap_or(usize::MAX);
        if let Some(rate) = theme::segmented(ui, at(y - 13.0) + vec2(160.0, 0.0), &rates, chosen, theme) {
            app.run(Action::SetAudio(AudioSettings { rate: RATES[rate], ..wanted.clone() }));
        }
        y += 40.0;
        label(ui, y, "Block size");
        let blocks: Vec<String> = BLOCKS.iter().map(u32::to_string).collect();
        let blocks: Vec<&str> = blocks.iter().map(String::as_str).collect();
        let chosen = BLOCKS.iter().position(|b| *b == wanted.frames).unwrap_or(usize::MAX);
        if let Some(block) = theme::segmented(ui, at(y - 13.0) + vec2(160.0, 0.0), &blocks, chosen, theme) {
            app.run(Action::SetAudio(AudioSettings { frames: BLOCKS[block], ..wanted.clone() }));
        }
        y += 34.0;
        let delay = format!(
            "A block of {} frames at {} kHz lasts {:.1} ms. That is the delay this setting adds.",
            wanted.frames,
            wanted.rate as f32 / 1000.0,
            wanted.delay_ms()
        );
        note(ui, y, &delay);
        y += 34.0;
        label(ui, y, "Processor cores");
        let chosen = CORES.iter().position(|(cores, _)| *cores == wanted.cores).unwrap_or(usize::MAX);
        let names = CORES.map(|(_, name)| name);
        if let Some(cores) = theme::segmented(ui, at(y - 13.0) + vec2(160.0, 0.0), &names, chosen, theme) {
            app.run(Action::SetAudio(AudioSettings { cores: CORES[cores].0, ..wanted.clone() }));
        }
        let beside = at(y) + vec2(540.0, 0.0);
        let words = "more of them help with a big project: one is enough for a small project";
        text(ui.painter(), beside, Align2::LEFT_CENTER, words, BODY, theme.ink[2]);

        y += 34.0;
        let state = app.audio_state();
        let lines = match app.audio_error() {
            Some(error) => vec![format!("No sound: {error}")],
            None => vec![
                format!("Playing on {}", state.device),
                format!("Largest block asked for: {} frames", state.block),
                format!("Longest block took {:.0} % of its time", state.load * 100.0),
                format!("Dropouts: {}", state.dropouts),
                format!("Real-time priority: {}", if state.realtime { "yes" } else { "refused by the system" }),
            ],
        };
        for line in lines {
            note(ui, y, &line);
            y += 20.0;
        }
        if state.dropouts > 0 {
            let advice = "The sound dropped out at this block size on this machine. A larger block is safer.";
            text(ui.painter(), at(y), Align2::LEFT_CENTER, advice, BODY, theme.rec);
            y += 20.0;
        }

        y += 24.0;
        label(ui, y, "Input");
        y += 16.0;
        let first = [(Input::Off, "Off".to_string()), (Input::System, "The system's default".to_string())];
        let choices = first.into_iter().chain(sound_inputs.into_iter().map(|(id, name)| (Input::Device(id), name)));
        for (i, (input, name)) in choices.enumerate() {
            let row = Rect::from_min_size(at(y), vec2(WIDE, 24.0));
            if theme::button(ui, Id::unique(("input", i)), row, &name, wanted.input == input, theme).clicked() {
                app.run(Action::SetAudio(AudioSettings { input, ..wanted.clone() }));
            }
            y += 28.0;
        }
        y += 12.0;
        let words = match &state.input {
            None => "Nothing comes in. A Sound card in module switches the input on when it is added.".to_string(),
            Some(Err(why)) => format!("No sound comes in: {why}"),
            Some(Ok(name)) => format!("Listening to {name}. Gaps in what came in: {}", state.gaps_in),
        };
        note(ui, y, &words);
        y += 36.0;
        label(ui, y, "Round trip");
        let measure = Rect::from_min_size(at(y - 13.0) + vec2(160.0, 0.0), vec2(150.0, 26.0));
        let name = if app.measuring() { "Listening" } else { "Measure with a click" };
        if theme::button(ui, Id::unique("measure"), measure, name, app.measuring(), theme).clicked() {
            app.run(Action::MeasureDelay);
        }
        y += 34.0;
        let how = if wanted.round_trip.is_some() { "as measured" } else { "worked out from the block size" };
        let words = format!(
            "A sound comes back in {:.1} ms after it was played, {how}. What is recorded is moved back by that.",
            wanted.round_trip_ms()
        );
        note(ui, y, &words);
        y += 20.0;
        note(ui, y, "To measure it, put the microphone by the loudspeaker, or a cable from the output to the input.");

        y += 50.0;
        heading(ui, y, "MIDI IN");
        y += 16.0;
        if inputs.is_empty() {
            note(ui, y + 12.0, "No MIDI input was found. Plug one in, and open this tab again.");
            y += 28.0;
        }
        for (i, input) in inputs.iter().enumerate() {
            let row = Rect::from_min_size(at(y), vec2(WIDE, 24.0));
            let name = match &input.trouble {
                Some(why) => format!("{} - {why}", input.name),
                None => input.name.clone(),
            };
            if theme::button(ui, Id::unique(("midi in", i)), row, &name, input.chosen, theme).clicked() {
                app.run(Action::SetMidiInput { name: input.name.clone(), on: !input.chosen });
            }
            y += 28.0;
        }
        y += 26.0;
        label(ui, y, "A note is heard");
        let even = app.settings().midi.even;
        let times = ["At once", "Evenly"];
        if let Some(time) = theme::segmented(ui, at(y - 13.0) + vec2(160.0, 0.0), &times, even as usize, theme) {
            app.run(Action::SetMidiEven(time == 1));
        }
        y += 34.0;
        let timing = match even {
            true => format!("Every note is heard {:.1} ms after its key: one block, to the frame.", wanted.delay_ms()),
            false => {
                format!("A note is heard when the next block starts: up to {:.1} ms after its key.", wanted.delay_ms())
            }
        };
        note(ui, y, &timing);
        y += 20.0;
        note(ui, y, "A keyboard that is listened to plays the module the note keys play.");
        y += 34.0;
        label(ui, y, "Tempo");
        let follows = app.settings().midi.follow_clock;
        let tempos = ["Of the project", "Of the MIDI clock"];
        if let Some(tempo) = theme::segmented(ui, at(y - 13.0) + vec2(160.0, 0.0), &tempos, follows as usize, theme) {
            app.run(Action::FollowClock(tempo == 1));
        }
        y += 34.0;
        let clock = match (follows, app.clock_tempo()) {
            (false, _) => "The clock of a drum machine or of another program can set the tempo.".to_string(),
            (true, None) => "The other machine starts and stops this one. No clock has come in yet.".to_string(),
            (true, Some(tempo)) => format!("The other machine starts and stops this one. It is at {tempo:.1} BPM."),
        };
        note(ui, y, &clock);

        y += 40.0;
        heading(ui, y, "MIDI OUT");
        y += 16.0;
        if outputs.is_empty() {
            note(ui, y + 12.0, "No MIDI output was found. Plug one in, and open this tab again.");
            y += 28.0;
        }
        for (i, output) in outputs.iter().enumerate() {
            let row = Rect::from_min_size(at(y), vec2(WIDE, 24.0));
            let name = match &output.trouble {
                Some(why) => format!("{} - {why}", output.name),
                None => output.name.clone(),
            };
            if theme::button(ui, Id::unique(("midi out", i)), row, &name, output.chosen, theme).clicked() {
                app.run(Action::SetMidiOutput { name: output.name.clone(), on: !output.chosen });
            }
            y += 28.0;
        }
        y += 18.0;
        note(
            ui,
            y,
            "An output that is sent to plays the notes of every MIDI out module, on the channel of the module.",
        );
        y += 34.0;
        label(ui, y, "Clock");
        let sends = app.settings().midi.send_clock;
        if let Some(send) =
            theme::segmented(ui, at(y - 13.0) + vec2(160.0, 0.0), &["Not sent", "Sent"], sends as usize, theme)
        {
            app.run(Action::SendClock(send == 1));
        }
        y += 34.0;
        note(ui, y, "A machine that is sent the clock starts, stops and keeps its tempo with this one.");

        y += 40.0;
        heading(ui, y, "HARDWARE SETUPS");
        y += 16.0;
        if setups.is_empty() {
            note(ui, y + 12.0, "None yet. A setup keeps the MIDI controls learned in a project, for other projects.");
            y += 28.0;
        }
        for (i, setup) in setups.iter().enumerate() {
            label(ui, y + 12.0, setup);
            let button = Rect::from_min_size(at(y) + vec2(WIDE - 150.0, 0.0), vec2(150.0, 24.0));
            if theme::button(ui, Id::unique(("use setup", i)), button, "Use in this project", false, theme).clicked() {
                app.run(Action::UseSetup(setup.clone()));
            }
            y += 28.0;
        }
        y += 26.0;
        label(ui, y, "Save the controls learned in this project as");
        let field = Rect::from_min_size(at(y - 13.0) + vec2(WIDE - 220.0, 0.0), vec2(220.0, 26.0));
        if let Some(name) = theme::text_field(ui, Id::unique("setup name"), field, "", editing) {
            app.run(Action::SaveSetup(name));
        }

        y += 40.0;
        heading(ui, y, "MODULES FOLDER");
        y += 28.0;
        note(ui, y, &app.modules_folder().display().to_string());
        for file in &module_files {
            y += 20.0;
            let name = file.path.file_name().unwrap_or_default().to_string_lossy();
            let holds = match &file.modules {
                Ok(modules) => {
                    modules.iter().map(|module| module.descriptor.name.as_str()).collect::<Vec<_>>().join(", ")
                }
                Err(why) => format!("not used: {why}"),
            };
            note(ui, y, &format!("{name} - {holds}"));
        }
        y += 20.0;
        note(ui, y, "A module file runs as a part of this program. Use only files from people you trust.");
        y += 18.0;
        let again = Rect::from_min_size(at(y), vec2(150.0, 26.0));
        if theme::button(ui, Id::unique("read modules"), again, "Read it again", false, theme).clicked() {
            app.run(Action::RescanModules);
        }
        y += 26.0;

        y += 40.0;
        heading(ui, y, "PLUGINS");
        y += 28.0;
        let words =
            "CLAP, LV2, VST2, VST3 and LADSPA plugins are looked for in these folders, and in the folders inside them.";
        note(ui, y, words);
        if app.wine_prefix().is_some() {
            y += 20.0;
            note(ui, y, "VST2 and VST3 plugins for Windows are found too. Wine runs them, if it is installed.");
        }
        for folder in &folders {
            y += 24.0;
            note(ui, y, &folder.display().to_string());
            if app.settings().plugin_folders.contains(folder) {
                let remove = Rect::from_min_size(at(y - 12.0) + vec2(WIDE - 80.0, 0.0), vec2(80.0, 22.0));
                if theme::button(ui, Id::unique(("no folder", folder)), remove, "Remove", false, theme).clicked() {
                    app.run(Action::RemovePluginFolder(folder.clone()));
                }
            }
        }
        y += 32.0;
        label(ui, y, "Also look in the folder");
        let field = Rect::from_min_size(at(y - 13.0) + vec2(WIDE - 300.0, 0.0), vec2(300.0, 26.0));
        if let Some(folder) = theme::text_field(ui, Id::unique("plugin folder"), field, "", editing) {
            app.run(Action::AddPluginFolder(folder.trim().into()));
        }
        // Only on Linux does Wine run the plugins for Windows.
        if let Some(prefix) = app.wine_prefix() {
            let chosen =
                |typed: String| Some(typed.trim()).filter(|typed| !typed.is_empty()).map(std::path::PathBuf::from);
            let (program, own_prefix) = (app.settings().wine.clone(), app.settings().wine_prefix.clone());
            y += 34.0;
            label(ui, y, "Wine program, for plugins for Windows");
            let field = Rect::from_min_size(at(y - 13.0) + vec2(WIDE - 300.0, 0.0), vec2(300.0, 26.0));
            let now = program.clone().unwrap_or_else(|| "wine".into()).display().to_string();
            if let Some(typed) = theme::text_field(ui, Id::unique("wine program"), field, &now, editing) {
                let program = chosen(typed).filter(|program| program.as_os_str() != "wine");
                app.run(Action::SetWine { program, prefix: own_prefix.clone() });
            }
            y += 32.0;
            label(ui, y, "Wine prefix");
            let field = Rect::from_min_size(at(y - 13.0) + vec2(WIDE - 300.0, 0.0), vec2(300.0, 26.0));
            let now = prefix.display().to_string();
            if let Some(typed) = theme::text_field(ui, Id::unique("wine prefix"), field, &now, editing) {
                // The usual prefix is no choice: it stays the usual one when that changes.
                let own = own_prefix.is_some() || typed.trim() != now;
                app.run(Action::SetWine { program, prefix: chosen(typed).filter(|_| own) });
            }
        }
        y += 12.0;
        for file in &plugin_files {
            y += 26.0;
            let name = file.path.file_name().unwrap_or_default().to_string_lossy();
            let blocked = app.plugins_blocked(&file.path);
            let holds = match &file.plugins {
                _ if blocked => "blocked: it is not used".into(),
                Ok(plugins) if plugins.len() > 3 => format!("{} plugins by {}", plugins.len(), plugins[0].maker),
                Ok(plugins) => plugins.iter().map(|plugin| plugin.name.as_str()).collect::<Vec<_>>().join(", "),
                Err(why) => format!("not used: {why}"),
            };
            note(ui, y, &format!("{name} - {holds}"));
            if blocked || file.plugins.is_ok() {
                let button = Rect::from_min_size(at(y - 12.0) + vec2(WIDE - 80.0, 0.0), vec2(80.0, 22.0));
                let words = if blocked { "Allow" } else { "Block" };
                if theme::button(ui, Id::unique(("block", &file.path)), button, words, blocked, theme).clicked() {
                    app.run(Action::BlockPlugins { file: file.path.clone(), on: !blocked });
                }
            }
        }
        y += 26.0;
        note(ui, y, "Each file is tried by another run of this program first. One that crashes there is not used.");
        y += 18.0;
        let again = Rect::from_min_size(at(y), vec2(150.0, 26.0));
        let words = if app.looking_for_plugins() { "Looking ..." } else { "Look again" };
        if theme::button(ui, Id::unique("look for plugins"), again, words, false, theme).clicked() {
            app.run(Action::RescanPlugins);
        }
        y += 26.0;

        y += 40.0;
        heading(ui, y, "PROJECT");
        y += 30.0;
        label(ui, y, "Samples are kept");
        let places = ["In the project file", "In a folder beside it"];
        let beside = app.doc().samples_beside;
        if let Some(place) = theme::segmented(ui, at(y - 13.0) + vec2(160.0, 0.0), &places, beside as usize, theme) {
            app.run(Action::SetSamplesBeside(place == 1));
        }

        y += 50.0;
        heading(ui, y, "LOOK");
        y += 30.0;
        label(ui, y, "Theme");
        let dark = app.settings().dark;
        if let Some(look) =
            theme::segmented(ui, at(y - 13.0) + vec2(160.0, 0.0), &["Light", "Dark"], dark as usize, theme)
        {
            app.run(Action::SetDark(look == 1));
        }
        let choice = |ui: &Ui, y: f32, choices: &[&str], chosen: usize| {
            theme::segmented(ui, at(y - 13.0) + vec2(160.0, 0.0), choices, chosen, theme)
        };
        y += 40.0;
        label(ui, y, "Text weight");
        if let Some(weight) = choice(ui, y, &["Light", "Regular"], app.settings().heavier_text as usize) {
            app.run(Action::SetHeavierText(weight == 1));
        }
        y += 40.0;
        label(ui, y, "Size");
        let sizes = SCALES.map(|percent| format!("{percent} %"));
        let sizes: Vec<&str> = sizes.iter().map(String::as_str).collect();
        let chosen = SCALES.iter().position(|percent| *percent as f32 / 100.0 == app.scale()).unwrap_or(usize::MAX);
        if let Some(size) = choice(ui, y, &sizes, chosen) {
            app.run(Action::SetScale(SCALES[size]));
        }
        y += 40.0;
        label(ui, y, "Blocks in new projects");
        let displays = BlockDisplay::ALL.map(BlockDisplay::name);
        let chosen = BlockDisplay::ALL.iter().position(|display| *display == app.settings().block_display);
        if let Some(display) = choice(ui, y, &displays, chosen.unwrap_or(0)) {
            app.run(Action::SetNewBlockDisplay(BlockDisplay::ALL[display]));
        }
        y += 40.0;
        label(ui, y, "Preview of a block");
        if let Some(shown) = choice(ui, y, &["Off", "On"], !app.settings().no_block_preview as usize) {
            app.run(Action::SetBlockPreview(shown == 1));
        }

        y += 50.0;
        heading(ui, y, "RECORDING NOTES");
        let how = app.settings().recording;
        y += 30.0;
        label(ui, y, "Count-in");
        if let Some(count) = choice(ui, y, &["Off", "One bar"], how.count_in as usize) {
            app.run(Action::SetNoteRecording(NoteRecording { count_in: count == 1, ..how }));
        }
        y += 40.0;
        label(ui, y, "A note a little early");
        let windows = SNAP_WINDOWS.map(|ms| if ms == 0 { "Stays".to_string() } else { format!("{ms} ms") });
        let windows: Vec<&str> = windows.iter().map(String::as_str).collect();
        let chosen = SNAP_WINDOWS.iter().position(|ms| *ms == how.snap_ms).unwrap_or(usize::MAX);
        if let Some(window) = choice(ui, y, &windows, chosen) {
            app.run(Action::SetNoteRecording(NoteRecording { snap_ms: SNAP_WINDOWS[window], ..how }));
        }
        let hint = "goes on the row it was meant for, if it came no earlier than this";
        text(ui.painter(), at(y) + vec2(540.0, 0.0), Align2::LEFT_CENTER, hint, BODY, theme.ink[2]);
        y += 40.0;
        label(ui, y, "Timing");
        if let Some(to_rows) =
            choice(ui, y, &["Kept, in the delay column", "Snapped to the rows"], how.to_rows as usize)
        {
            app.run(Action::SetNoteRecording(NoteRecording { to_rows: to_rows == 1, ..how }));
        }
        y += 40.0;
        label(ui, y, "Each time round");
        let rounds = ["Adds to what is there", "Replaces it", "Is a take of its own"];
        if let Some(round) = choice(ui, y, &rounds, if how.takes { 2 } else { how.replace as usize }) {
            app.run(Action::SetNoteRecording(NoteRecording { replace: round == 1, takes: round == 2, ..how }));
        }

        y += 50.0;
        heading(ui, y, "LIVE");
        let live = app.settings().live.clone();
        let hint = |ui: &Ui, y: f32, words: &str| {
            text(ui.painter(), at(y) + vec2(540.0, 0.0), Align2::LEFT_CENTER, words, BODY, theme.ink[2]);
        };
        y += 30.0;
        label(ui, y, "A learned control");
        if let Some(soft) = choice(ui, y, &["Moves its value at once", "Catches up first"], live.soft_takeover as usize)
        {
            app.run(Action::SetLive(LiveSettings { soft_takeover: soft == 1, ..live.clone() }));
        }
        hint(ui, y, "a knob that is not where the value is moves nothing until it gets there");
        y += 40.0;
        label(ui, y, "Values to hardware");
        if let Some(back) = choice(ui, y, &["Off", "Sent back"], live.send_back as usize) {
            app.run(Action::SetLive(LiveSettings { send_back: back == 1, ..live.clone() }));
        }
        hint(ui, y, "for lights and motor faders: to each MIDI output that is chosen above as an input too");
        y += 40.0;
        label(ui, y, "Performance mode");
        if let Some(lock) = choice(ui, y, &["Leaves the lock", "Switches the lock on"], live.lock_on_stage as usize) {
            app.run(Action::SetLive(LiveSettings { lock_on_stage: lock == 1, ..live.clone() }));
        }
        hint(ui, y, "with the lock on, the controllers play and nothing else can be changed");
        y += 40.0;
        label(ui, y, "Tempo nudge");
        let nudges = NUDGES.map(|percent| format!("{percent} %"));
        let nudges: Vec<&str> = nudges.iter().map(String::as_str).collect();
        let chosen = NUDGES.iter().position(|percent| *percent == live.nudge).unwrap_or(usize::MAX);
        if let Some(nudge) = choice(ui, y, &nudges, chosen) {
            app.run(Action::SetLive(LiveSettings { nudge: NUDGES[nudge], ..live.clone() }));
        }
        y += 40.0;
        label(ui, y, "Capture goes back");
        let bars = CAPTURE_BARS.map(|bars| format!("{bars} bars"));
        let bars: Vec<&str> = bars.iter().map(String::as_str).collect();
        let chosen = CAPTURE_BARS.iter().position(|bars| *bars == live.capture_bars).unwrap_or(usize::MAX);
        if let Some(bars) = choice(ui, y, &bars, chosen) {
            app.run(Action::SetLive(LiveSettings { capture_bars: CAPTURE_BARS[bars], ..live }));
        }
        hint(ui, y, "at most: a pause of two bars is where it starts, and what went round and round is kept once");
        y += 40.0;
        label(ui, y, "This project");
        let words = app.ready().words();
        text(ui.painter(), at(y) + vec2(160.0, 0.0), Align2::LEFT_CENTER, &words, MONO, theme.ink[1]);

        y += 50.0;
        heading(ui, y, "HELP");
        y += 30.0;
        label(ui, y, "Help area");
        let sizes = [HelpSize::Hidden, HelpSize::Strip, HelpSize::Panel];
        let chosen = sizes.iter().position(|size| *size == app.settings().help).unwrap_or(1);
        if let Some(size) = choice(ui, y, &["Hidden", "One line", "Bigger"], chosen) {
            app.run(Action::SetHelp(sizes[size]));
        }
        y += 40.0;
        label(ui, y, "Tooltips");
        if let Some(shown) = choice(ui, y, &["Off", "On"], !app.settings().no_tooltips as usize) {
            app.run(Action::SetTooltips(shown == 1));
        }

        y += 50.0;
        heading(ui, y, "KEYS");
        let reset = Rect::from_min_size(at(y - 12.0) + vec2(160.0, 0.0), vec2(150.0, 24.0));
        if theme::button(ui, Id::unique("reset keys"), reset, "Reset every key", false, theme).clicked() {
            app.run(Action::ResetKeys);
        }
        y += 30.0;
        label(ui, y, "Click a key and press the new one. Esc leaves it as it is.");
        for (context, place) in PLACES {
            y += 2.0 * KEY_ROW;
            line(ui, y, place, STRONG, 0);
            for command in COMMANDS.iter().filter(|c| c.context == context) {
                y += KEY_ROW;
                label(ui, y, command.name);
                text(
                    ui.painter(),
                    at(y) + vec2(210.0, 0.0),
                    Align2::LEFT_CENTER,
                    command.help,
                    BODY.size(11.0),
                    theme.ink[2],
                );
                let key = app.key_of(command).to_string();
                let waiting = *capture == Some(command.id);
                let shown = match key.as_str() {
                    _ if waiting => "Press a key",
                    "" => "no key",
                    key => key,
                };
                let button = Rect::from_min_size(at(y - 12.0) + vec2(640.0, 0.0), vec2(130.0, 24.0));
                if theme::button(ui, Id::unique(("key", command.id)), button, shown, waiting, theme).clicked() {
                    *capture = (!waiting).then_some(command.id);
                }
                let none = Rect::from_min_size(button.right_top() + vec2(6.0, 0.0), vec2(52.0, 24.0));
                if !key.is_empty()
                    && theme::button(ui, Id::unique(("no key", command.id)), none, "None", false, theme).clicked()
                {
                    app.run(Action::SetKey { command: command.id, key: String::new() });
                }
                let back = Rect::from_min_size(none.right_top() + vec2(6.0, 0.0), vec2(120.0, 24.0));
                if key != command.key
                    && theme::button(ui, Id::unique(("old key", command.id)), back, "As it came", false, theme)
                        .clicked()
                {
                    app.run(Action::SetKey { command: command.id, key: command.key.into() });
                }
            }
        }
    });
}
