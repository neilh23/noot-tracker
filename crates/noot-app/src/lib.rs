//! The program without its windows: the session, the commands and what they do.
//! Everything here can be driven and tested with no window and no sound card.

use noot_core::{Sample, Tick};
use noot_doc::{
    BlockDisplay, ChangeTo, Control, ControllerKind, Curve, Document, Dynamics, Edit, Effect, Gate, History, Id, Link,
    LinkKind, Module, Pattern, Plays, Progression, SampleRef,
};
use noot_engine::{Controller, Follows, LiveClock, LiveControl, LiveIn, LiveNote, Telemetry};
use noot_module_api::{Descriptor, ModuleTable, Param, Part, group, part};
pub use noot_module_api::{from_knob, to_knob};
use noot_storage::StoredSample;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

mod analysis;
pub mod audio;
mod automation;
use automation::RECORDING;
mod bank;
mod beats;
mod browser;
mod capture;
mod chords;
mod clips;
pub mod commands;
mod controllers;
mod cue;
mod files;
mod follow;
mod freeze;
mod grid;
mod groups;
mod history;
mod hits_tones;
mod keys;
mod launcher;
mod learn;
mod letters;
mod stems;
pub use letters::{Grey, LetterColumn, parse_values, show_values};
mod live;
mod loader;
mod long_file;
mod loops;
mod midi;
mod midi_file;
mod model;
mod module_files;
mod pattern;
mod plugins;
mod progressions;
mod record;
mod record_into;
mod record_notes;
mod record_sound;
mod render;
mod sample;
mod saved;
mod send;
mod separator;
mod song;
mod split;
mod start;
mod sung;
mod variations;
mod versions;
pub mod visual;
mod voice;

pub use analysis::{Analysis, BARS, FLOOR};
pub use audio::{Audio, AudioSettings, AudioState, Headphones, Input, Offline, Sound, SoundCard};
pub use bank::Line;
pub use browser::{Audition, Browser, CATEGORIES, Heard, Item, ItemKind, PRESET, Target, module_key};
pub use capture::CAPTURE_BARS;
pub use chords::{KeyFor, KeyPicker};
pub use clips::ClipLength;
pub use commands::{COMMANDS, Command, Context, Kind};
pub use controllers::{NewController, SMALLEST_CONTROLLER};
pub use cue::Cue;
pub use files::{Entry, Picker, Purpose, SF2_PLAYER, SOUND_FONT, Settings};
pub use follow::{Helper, Tone};
pub use grid::{SNAPS, SnapTo};
pub use groups::GROUP;
pub use history::{Dropping, HistoryView, Sizes, Snapshot, age, counted, now, size_text};
pub use keys::{Found, HelpPage, HelpSetting, HelpSize, SCALES};
pub use launcher::{LaneNow, Playing};
pub use learn::midi_name;
pub use live::{LiveSettings, NUDGES, Ready};
pub use long_file::LongFile;
pub use loops::LoopNow;
pub use midi::{Midi, MidiPort, MidiPorts, MidiSettings, NoMidi, midi_due};
pub use model::{MODEL_LICENCE, MODEL_PAGE, MODEL_SERVED_BY, MODEL_STEMS, ModelFile, ModelSource};
pub use module_files::{ModuleFile, ReadModules, kinds_with, modules_folder};
pub use noot_doc::GROUP_OUT;
pub use noot_engine::OUT;
pub use noot_engine::{Clock, MidiMessage};
pub use noot_engine::{LOOP, LOOP_RETURNS, LOOP_SENDS};
pub use noot_plugins::{is_plugin, origin, scan::PluginFile};
pub use noot_storage::sf2::Instrument;
pub use pattern::{Block, COLUMNS, Cursor, MORE_PARTS, PARTS, effect_part, effect_place};
pub use plugins::{LookForPlugins, plugin_folders};
pub use progressions::{COMMON, Common, numerals};
pub use record::{MOVES_PER_BEAT, RecordMode};
pub use record_notes::NoteRecording;
pub use render::{Depth, Format, RATES, Range, Render, RenderOptions, clock, format_of};
pub use sample::{Peaks, Pick, Place, SAMPLE_BITS, SAMPLE_RATES, SampleEdit, SampleView};
pub use send::{SEND_KINDS, SendPlan, SendTo, Sending, Sent};
pub use song::{Snap, display_that_fits};
pub use split::LAST_NOTE;
pub use start::{COLUMN, EMPTY, TEMPLATES, Template};
pub use stems::{FISSION_MODELS, FISSION_PAGE, LaneSwitch, LaneView, STEM_WAYS, StemWay, StemsDialog};
pub use voice::{ALL_BEATS, Voice, VoiceView};

/// How many readings of the output of a module are kept for its wave to be drawn from: four
/// seconds of them, at one for each frame of the screen.
pub const WAVE_KEPT: usize = 240;

/// The beat slicer, and which of its settings is the note of its first slice.
const SLICER: &str = "noot.slicer";
pub const CLIP_PLAYER: &str = "noot.clip";
const LFO: &str = "noot.lfo";
const ARPEGGIATOR: &str = "noot.arp";
/// The settings that a new module holds in beats, so that it keeps time with the song: the
/// kind of module, the name of the setting, and how many beats.
pub const HELD_IN_BEATS: [(&str, &str, f32); 10] = [
    (ARPEGGIATOR, "step", 0.25),
    ("noot.bounce", "first gap", 1.0),
    ("noot.vocal", "step", 0.25),
    ("noot.uta", "step", 0.25),
    ("noot.steps", "step", 0.25),
    ("noot.repeat", "piece", 0.25),
    ("noot.tape_stop", "slow down", 1.0),
    ("noot.glitch", "buffer", 4.0),
    ("noot.glitch", "piece", 0.25),
    ("noot.bars", "roll step", 0.125),
];
const SLICER_FIRST_NOTE: usize = 0;
const SLICER_SLOT: usize = 6;
/// The setting of the beat slicer with how many beats a sample lasts.
const SLICER_BEATS: usize = 8;

/// The groups that modules are listed in, in the order they are listed, with the heading of each.
pub const MODULE_GROUPS: [(u32, &str); 16] = [
    (group::SYNTH, "Synths"),
    (group::DRUMS, "Drums"),
    (group::SAMPLE_BASED, "Sample-Based"),
    (group::SOURCE, "Other Input"),
    (group::VOICE, "Voice Manipulation"),
    (group::DYNAMICS, "Dynamics"),
    (group::EQ_AND_FILTER, "EQ and filter"),
    (group::DELAY_AND_REVERB, "Delay and reverb"),
    (group::DRIVE, "Drive"),
    (group::MODULATION, "Modulation effects"),
    (group::LIVE, "Live effects"),
    (group::NOTES, "Note effects"),
    (group::UTILITY, "Utility"),
    (group::MODULATOR, "Modulators"),
    (group::OUTPUT, "Outputs"),
    (group::VISUALIZER, "Visualizers"),
];

/// The smallest and the largest that the box of a module whose sound is drawn can be made.
pub const BOX_SIZES: [[f32; 2]; 2] = [[164.0, 103.0], [1600.0, 1200.0]];

/// The pages of the list of modules that can be added, in the order that they come round.
/// The first has the favourites from all the others.
pub const ADD_PAGES: [&str; 6] = ["Favourites", "Inputs", "Effects", "Modulators", "Visualizers", "Plugins"];

/// The place in `MODULE_GROUPS` of the group a kind of module is listed in. A module that
/// does not say is placed by its ports.
pub fn group_of(table: &ModuleTable) -> usize {
    let (inputs, outputs) = (table.descriptor.inputs.as_slice(), table.descriptor.outputs.as_slice());
    let group = match table.listing.group {
        group::UNSAID => match outputs.first().map(|port| port.channels) {
            Some(1) => group::MODULATOR,
            None if !inputs.is_empty() => group::OUTPUT,
            _ if inputs.is_empty() => group::SOURCE,
            _ => group::UTILITY,
        },
        group::NOTE_MODULATOR => group::MODULATOR,
        said => said,
    };
    let utility = MODULE_GROUPS.iter().position(|(id, _)| *id == group::UTILITY).unwrap();
    MODULE_GROUPS.iter().position(|(id, _)| *id == group).unwrap_or(utility)
}

/// The effects of the effect column that work with every module: the letter that is typed,
/// the name, and what the number after it means. The module interface says what they are.
pub fn effects_of_the_program() -> impl Iterator<Item = (char, &'static str, &'static str)> {
    let listed = |effect: &noot_module_api::Effect| {
        (char::from_u32(effect.letter).unwrap(), effect.name.as_str(), effect.about.as_str())
    };
    noot_module_api::effect::PROGRAM.iter().map(listed)
}

/// The note keys of the computer keyboard: two octaves and one more C.
pub const NOTE_KEYS: usize = 25;
/// The keys of a MIDI keyboard.
const MIDI_KEYS: usize = 128;
/// The number of the key that the buttons of a module on the screen press. The keys of the
/// computer come first, and then those of a MIDI keyboard.
const TAP_KEY: u32 = (NOTE_KEYS + MIDI_KEYS) as u32;

/// The way from a note key to the sound, short of the screen. The thread that receives keys
/// calls `key`. The rest of the program says which module the keys play.
#[derive(Default)]
pub struct LiveInput {
    held: Mutex<Held>,
    module: AtomicU64,
    /// What the keys play in place of the module, if it is not empty.
    zones: Mutex<Vec<Zone>>,
    /// The text slot that a note sings, if the module has text slots, and the effect that says
    /// which syllable of it.
    sings: Mutex<(usize, Option<Effect>)>,
    octave: AtomicI32,
    enabled: AtomicBool,
    /// The cursor is where letters and numbers are typed into a pattern, so the note keys
    /// of the computer are silent. A MIDI keyboard still plays.
    typed: AtomicBool,
    /// The control of MIDI hardware that was moved last and has yet to be asked for: a 1
    /// above its channel and its number, or 0.
    moved: AtomicU32,
    /// What the MIDI out modules are played, as the engine that runs now hands it over.
    sent: Mutex<Option<rtrb::Consumer<MidiMessage>>>,
}

#[derive(Default)]
struct Held {
    notes: Option<rtrb::Producer<LiveNote>>,
    controls: Option<rtrb::Producer<LiveControl>>,
    clocks: Option<rtrb::Producer<LiveClock>>,
    /// What each key that is down plays, so that the key going up reaches the same modules:
    /// the number of the key, the module and the note.
    down: Vec<(u32, Id, i32)>,
}

/// A stretch of the keys that plays a module.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Zone {
    module: Id,
    notes: (i32, i32),
    up: i32,
}

impl LiveInput {
    /// Plays a key of this number, or lets go of it.
    fn play(&self, key: u32, step: i32, velocity: f32, down: bool, at: Option<u64>) {
        let mut held = self.held.lock().unwrap();
        let goes: Vec<(u32, Id, i32)> = match down {
            true => {
                let zones = self.zones.lock().unwrap();
                let here = zones.iter().filter(|zone| (zone.notes.0..=zone.notes.1).contains(&step));
                let mut plays: Vec<_> = here.map(|zone| (key, zone.module, step + zone.up)).collect();
                if zones.is_empty() {
                    plays.push((key, self.module.load(Relaxed), step));
                }
                // A module that has the key twice plays it once.
                plays.sort_by_key(|(_, module, _)| *module);
                plays.dedup_by_key(|(_, module, _)| *module);
                plays.retain(|(_, module, _)| *module != 0);
                held.down.extend(&plays);
                plays
            }
            false => held.down.extract_if(.., |(held, ..)| *held == key).collect(),
        };
        let (slot, effect) = *self.sings.lock().unwrap();
        for (key, module, step) in goes {
            if let Some(notes) = &mut held.notes {
                let _ = notes.push(LiveNote { module, on: down, key, step, velocity, at, slot: slot as u32, effect });
            }
        }
    }

    /// The messages for the MIDI outputs that have been made since this was last asked.
    pub fn sent(&self) -> Vec<MidiMessage> {
        let mut sent = self.sent.lock().unwrap();
        std::iter::from_fn(|| sent.as_mut()?.pop().ok()).collect()
    }

    /// A note key going down or up. `key` counts semitones from the Z key.
    pub fn key(&self, key: u32, down: bool) {
        if !down || (self.enabled.load(Relaxed) && !self.typed.load(Relaxed)) {
            self.play(key, 12 * (self.octave.load(Relaxed) + 1) + key as i32, 1.0, down, None);
        }
    }

    /// A key that is pressed and let go at once, for the buttons of a module on the screen.
    pub(crate) fn tap(&self, module: Id, step: i32) {
        if let Some(notes) = &mut self.held.lock().unwrap().notes {
            let key = TAP_KEY;
            for on in [true, false] {
                let _ = notes.push(LiveNote { module, on, key, step, velocity: 1.0, at: None, slot: 0, effect: None });
            }
        }
    }

    /// The notes that are held down for a module now, on the keys of the computer and on
    /// those of a MIDI keyboard.
    pub fn held(&self, module: Id) -> Vec<i32> {
        let held = self.held.lock().unwrap();
        held.down.iter().filter(|(_, plays, _)| *plays == module).map(|(.., step)| *step).collect()
    }

    /// A key of a MIDI keyboard going down or up, at a time on the clock of
    /// `noot_io::midi::now`. It plays the module the note keys play, as hard as it was hit.
    pub fn midi(&self, key: u8, velocity: u8, down: bool, at: u64) {
        // The keys of the computer are numbered from 0, and these after them.
        self.play((NOTE_KEYS + key as usize) as u32, key as i32, velocity as f32 / 127.0, down, Some(at));
    }

    /// A control of the MIDI hardware was moved to `value`, from 0 to 127.
    pub fn control(&self, channel: u8, number: u8, value: u8) {
        self.moved.store(1 << 16 | (channel as u32) << 8 | number as u32, Relaxed);
        if let Some(controls) = &mut self.held.lock().unwrap().controls {
            let _ = controls.push(LiveControl { channel, number, value });
        }
    }

    /// A message of the clock of another machine, at a time on the clock of
    /// `noot_io::midi::now`.
    pub fn clock(&self, clock: Clock, at: u64) {
        if let Some(clocks) = &mut self.held.lock().unwrap().clocks {
            let _ = clocks.push(LiveClock { at, clock });
        }
    }

    /// The control of the MIDI hardware that was moved last, as (channel, number): once, and
    /// only if one was moved since this was last asked.
    pub(crate) fn moved_control(&self) -> Option<(u8, u8)> {
        let moved = self.moved.swap(0, Relaxed);
        (moved != 0).then_some(((moved >> 8) as u8, moved as u8))
    }

    /// Turn off while typing text, so that a name does not play a tune.
    pub fn set_enabled(&self, enabled: bool) {
        self.enabled.store(enabled, Relaxed);
    }

    pub fn enabled(&self) -> bool {
        self.enabled.load(Relaxed)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tab {
    Modules,
    Pattern,
    Song,
    /// The sample editor.
    Sample,
    Letters,
    Controllers,
    Settings,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Selected {
    #[default]
    Nothing,
    Module(Id),
    /// A group of modules.
    Group(Id),
    Link(Id),
    /// A block of the song.
    Block(Id),
    Marker(Id),
    /// A change of tempo or time signature along the song.
    Change(Id),
    /// A chord of the chord track.
    Chord(Id),
    KeyChange(Id),
    /// A controller on a view of the controller editor.
    Controller(Id),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Flag {
    Mute,
    Solo,
    Bypass,
}

/// Where the user has got to. None of this is part of the project.
#[derive(Clone, Debug, PartialEq)]
pub struct View {
    pub tab: Tab,
    pub selected: Selected,
    /// Every setting of the selected module is shown beside the graph.
    pub full_view: bool,
    /// The module editor shows the modules as a mixing desk, not as a graph.
    pub mixer: bool,
    /// The sample that the tab "Sample" shows, and how it shows it.
    pub sample: Option<SampleView>,
    /// The dialog "Send to slots" of the sample editor is open, and says this.
    pub send: Option<Sending>,
    /// The dialog "Stems" of the sample editor, when it is open.
    pub stems: Option<StemsDialog>,
    /// The notes of a recording of a voice are shown in the place of the graph.
    pub voice: Option<VoiceView>,
    /// The list of modules that can be added is open.
    pub adding: bool,
    /// Which of `ADD_PAGES` that list shows.
    pub add_page: usize,
    /// The versions of this module are shown at the bottom of its full view.
    pub versions: Option<Id>,
    /// Only the settings with this in their name are listed, for a plugin that has many.
    pub settings_like: String,
    /// The start screen is open, with this template of `TEMPLATES` chosen.
    pub start: Option<usize>,
    /// The history screen, and what is chosen on it.
    pub history: HistoryView,
    /// The command search is open.
    pub searching: bool,
    /// The help page of this kind of module is open.
    pub help_page: Option<String>,
    /// The editor has the whole window: no bars, panels, help or status.
    pub full_screen: bool,
    /// The pattern in the pattern editor.
    pub pattern: Option<Id>,
    /// The letter that the Letters tab shows.
    pub letter: char,
    pub cursor: Cursor,
    /// Where the selection started. It runs from here to the cursor.
    pub anchor: Option<(u32, usize)>,
    /// The octave of the Z key. Octave 4 starts on middle C.
    pub octave: i32,
    /// What the note keys play outside the pattern editor: the last module selected that takes
    /// notes, or the last group selected that has a part.
    pub played: Option<Id>,
    /// The text slot of a module that sings which its full view shows, counted from 0. The
    /// note keys sing it outside the pattern editor.
    pub slot: usize,
    /// How many rows the cursor moves down after a note is typed.
    pub edit_step: u32,
    /// The pattern editor scrolls with the playing row.
    pub follow: bool,
    /// The pattern editor shows the notes as they are heard under the chords of the song.
    /// The pattern is not changed in this view.
    pub as_heard: bool,
    /// Where in the song the pass of the pattern begins that is shown as heard. None is
    /// the first.
    pub heard_from: Option<Tick>,
    /// The chord helper is shown beside the grid of the pattern editor.
    pub chord_helper: bool,
    /// Only the notes of the key can be typed into a pattern.
    pub scale_lock: bool,
    /// A variation is shown without the notes it has from its original.
    pub hide_ghosts: bool,
    /// The modules and groups that are selected with the one in `selected`: to make a group of.
    pub also: Vec<Id>,
    /// The columns of `COLUMNS` that are switched on in the pattern editor.
    pub columns: [bool; 5],
    /// Play plays the song, not each module's own pattern round and round.
    pub song_mode: bool,
    /// The song editor shows the launcher, and play plays what is launched.
    pub launcher: bool,
    /// The slot of the launcher that is chosen: a scene and a part.
    pub clip: Option<(Id, Id)>,
    /// The keys play the split of the project.
    pub split: bool,
    /// The place in the song that play starts from, and that new things go to.
    pub song_cursor: Tick,
    /// The chord progression editor is open under the song.
    pub chord_editor: bool,
    /// The chord progression that is being written there.
    pub progression: Progression,
    /// The card of that progression that is selected, counted from 0. A chord that is
    /// clicked in the key or on the circle of fifths then goes in its place.
    pub progression_chord: Option<usize>,
    pub snap: Snap,
    /// The view of the controller editor that is shown. None shows the first.
    pub desk: Option<Id>,
    /// Edit layout: the controllers are moved and resized, not played.
    pub layout: bool,
    /// Performance mode: the view of the controller editor has the whole window.
    pub performing: bool,
    /// The module whose sound is recorded while the song plays and record is on.
    pub records: Option<Id>,
    /// Only what is played inside the loop is kept of it.
    pub punch: bool,
    /// Record is on: the moves of controllers are recorded while the song plays.
    pub record: bool,
    /// The list of effects that can go in the effect column is open at the cursor.
    pub effects: bool,
    pub record_mode: RecordMode,
}

impl Default for View {
    fn default() -> Self {
        Self {
            tab: Tab::Modules,
            selected: Selected::Nothing,
            full_view: true,
            mixer: false,
            sample: None,
            send: None,
            stems: None,
            voice: None,
            adding: false,
            add_page: 0,
            versions: None,
            settings_like: String::new(),
            start: None,
            history: HistoryView::default(),
            searching: false,
            help_page: None,
            full_screen: false,
            pattern: None,
            letter: 'A',
            cursor: Cursor::default(),
            anchor: None,
            octave: 4,
            played: None,
            slot: 0,
            edit_step: 1,
            follow: true,
            as_heard: false,
            heard_from: None,
            chord_helper: false,
            scale_lock: false,
            hide_ghosts: false,
            also: Vec::new(),
            columns: [false; 5],
            song_mode: false,
            launcher: false,
            clip: None,
            split: false,
            song_cursor: 0,
            chord_editor: false,
            progression: Progression::default(),
            progression_chord: None,
            snap: Snap::Bar,
            desk: None,
            layout: false,
            performing: false,
            record: false,
            effects: false,
            records: None,
            punch: false,
            record_mode: RecordMode::default(),
        }
    }
}

/// Everything the user can do. The screen turns input into these and does nothing else.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    TogglePlay,
    Play,
    PlayFromCursor,
    Stop,
    /// The record button. In pattern mode it starts the pattern in the editor playing and
    /// records what is played into the track at the cursor, or ends that. In song mode it
    /// starts the song at the cursor and records into it: the notes that are played, the
    /// moves of controllers and, if the project keeps knobs as automation tracks, the knobs
    /// that are turned. In the launcher it writes a new song.
    Record,
    /// As `Record`. In song mode the song starts at the start of the part that goes round,
    /// or at its own start where no part does.
    RecordFromStart,
    /// How notes are recorded: the count-in, the window for early notes, and the rest.
    SetNoteRecording(NoteRecording),
    /// While a control is being dragged `done` is false, so that the whole drag is one step to undo.
    SetTempo {
        tempo: f64,
        done: bool,
    },
    /// One tap of a run of taps on the beat, which set the tempo.
    TapTempo,
    ToggleMetronome,
    /// Holds the fill button, or lets it go: the cells with the condition FIL play while it
    /// is held.
    SetFill(bool),
    /// Plays a little faster (1) or slower (-1) while it is held, or as the tempo says again (0).
    NudgeTempo(i32),
    /// The clock that comes in by MIDI starts and stops the program, and sets its tempo.
    FollowClock(bool),
    /// The MIDI outputs are sent a clock.
    SendClock(bool),
    /// Looks through the modules folder again.
    RescanModules,
    /// Looks for plugins again, and tries each file again.
    RescanPlugins,
    /// Looks for plugins in this folder too, or no longer.
    AddPluginFolder(PathBuf),
    RemovePluginFolder(PathBuf),
    /// On Linux: which Wine program runs the plugins for Windows, and in which prefix. None
    /// is the usual one.
    SetWine {
        program: Option<PathBuf>,
        prefix: Option<PathBuf>,
    },
    /// Leaves out the plugins of a file, or uses them again.
    BlockPlugins {
        file: PathBuf,
        on: bool,
    },
    /// Lists only the settings of a plugin that have this in their name. All of them for none.
    FindSettings(String),
    /// Opens the window of the plugin that a module stands for, or shuts it.
    PluginWindow(Id),
    /// Puts the window of a plugin into the window of the program, or takes it out.
    DockPluginWindow(Id),
    /// Starts a plugin afresh that has crashed, with what the project keeps of it.
    StartPlugin(Id),
    /// Runs the plugin that a module stands for in a process of its own, or in this one again.
    PluginApart(Id),
    /// Stops every note that sounds.
    Panic,
    /// With the lock on, the project is played and cannot be changed.
    ToggleLock,
    SetLive(LiveSettings),
    Undo,
    Redo,

    /// Opens the start screen, where a new project is made.
    New,
    CloseStart,
    ChooseTemplate(usize),
    /// Starts a project from a template of `TEMPLATES`. `beside` keeps its samples in a folder
    /// beside the project file.
    CreateProject {
        template: usize,
        name: String,
        beside: bool,
    },
    /// Whether the start screen is shown when the program starts.
    SetStartAtLaunch(bool),
    Open(PathBuf),
    Save,
    SaveAs(PathBuf),
    /// The answer to the question that a save asks when the bench has samples that are not
    /// kept in the project: keep them and save, or save without them.
    SaveBench {
        path: PathBuf,
        keep: bool,
    },
    /// Opens or shuts the history screen.
    ShowHistory(bool),
    /// Undoes or redoes until this many steps of the history are done.
    GoToStep(usize),
    /// Keeps the project as it is now as a snapshot with this name.
    TakeSnapshot(String),
    /// Chooses the snapshot the history screen is about.
    SelectSnapshot(Option<u64>),
    RenameSnapshot {
        id: u64,
        name: String,
    },
    /// Makes the project what it was at a snapshot, as a step that can be undone.
    GoToSnapshot(u64),
    DeleteSnapshot {
        id: u64,
        sure: bool,
    },
    /// Whether an older snapshot stays when the history before the selected one is dropped.
    KeepSnapshot {
        id: u64,
        keep: bool,
    },
    /// Drops every step of the history before a snapshot.
    DropHistory {
        before: u64,
        sure: bool,
    },
    /// Whether a copy without history has the snapshots in it.
    SetCopySnapshots(bool),
    /// Writes a copy of the project without its history to this file.
    SaveCopy(PathBuf),
    /// Opens the copy that autosave left behind.
    Recover(PathBuf),
    /// Does something that throws unsaved changes away, after the user has agreed to it.
    Discard(Box<Action>),
    CloseDialog,
    /// Says what the program is, and which version of it this is.
    About,
    Quit,
    /// Opens the file list.
    Browse(Purpose),
    /// Shows another folder in the file list.
    PickerGo(PathBuf),
    PickerChoose(PathBuf),
    /// In the sample loader: chooses a file or a folder. A sound file is read to be shown,
    /// and it plays when "Play when chosen" is on.
    LoaderChoose(PathBuf),
    /// In the sample loader: chooses what is so many places after the chosen one in the list.
    LoaderStep(i32),
    /// In the sample loader: opens the chosen folder, or loads the chosen file.
    LoaderEnter,
    /// In the sample loader: plays the chosen file, or stops it.
    LoaderPlay,
    /// In the sample loader: plays the chosen file as a note. The number is the place of the
    /// key among the note keys: 0 for the Z key. The sample goes round its loop until
    /// `LoaderNoteOff`.
    LoaderNote(u32),
    /// The note key went up: a sample that goes round its loop stops.
    LoaderNoteOff,
    /// Keeps the folder that the sample loader shows as a bookmark, or takes its bookmark away.
    ToggleBookmark,
    /// A file that is chosen in the sample loader plays at once, or does not.
    SetPlayWhenChosen(bool),
    /// Opens the render dialog.
    ShowRender,
    CloseRender,
    SetRender(Box<RenderOptions>),
    /// Renders what the dialog holds to its file.
    Render,
    /// Renders what the dialog holds into the first slot of a new sample player.
    RenderToSlot,
    StopRender,
    ClosePicker,

    ShowTab(Tab),
    SetDark(bool),
    /// Gives a command, by its id, another key. An empty key is none.
    SetKey {
        command: &'static str,
        key: String,
    },
    /// Gives every command the key it came with.
    ResetKeys,
    ShowSearch(bool),
    /// Opens the help page of a kind of module, or shuts the one that is open.
    ShowHelpPage(Option<String>),
    /// Opens the help page of the selected module.
    HelpForSelected,
    SetHelp(HelpSize),
    /// The next size of the help area: bigger, hidden, and back to its one line.
    CycleHelp,
    SetTooltips(bool),
    SetHeavierText(bool),
    /// The size of the whole program, in percent: one of `SCALES`.
    SetScale(u32),
    ToggleFullScreen,
    SetAudio(AudioSettings),
    /// Listens to a MIDI input, or stops listening to it.
    SetMidiInput {
        name: String,
        on: bool,
    },
    /// Sends what the MIDI out modules are played to a MIDI output, or stops sending to it.
    SetMidiOutput {
        name: String,
        on: bool,
    },
    /// See `MidiSettings::even`.
    SetMidiEven(bool),
    /// Waits for a control of the MIDI hardware to be moved, which moves this from then on.
    /// Asked for again, stops waiting.
    LearnMidi(noot_doc::MidiTarget),
    /// The same, for the controller that is selected.
    LearnSelected,
    ForgetMidi(noot_doc::MidiTarget),
    /// Keeps the learned controls of this project as a hardware setup of this name.
    SaveSetup(String),
    /// Has the controls of a hardware setup move what has the same names in this project.
    UseSetup(String),
    SetSamplesBeside(bool),
    ToggleFullView,
    ShowMixer(bool),
    /// The fader of a module or of a group in the mixer view, in dB.
    SetModuleVolume {
        id: Id,
        volume: f32,
        done: bool,
    },
    SetModulePan {
        id: Id,
        pan: f32,
        done: bool,
    },
    /// Selects the strip so many to the right of the selected one.
    SelectStrip(i32),
    /// Moves the fader of the selected module by so many dB.
    NudgeVolume(f32),
    /// Starts the loudness, the true peak and the count of clips again.
    ResetMeters,
    /// Opens the list of modules that can be added, at its favourites, or shuts it.
    ShowAdd(bool),
    /// Opens the list of modules that can be added, at its favourites. With the list open,
    /// goes so many of its pages on: past the last page comes the first.
    TurnAddPage(i32),
    ToggleFollow,
    ChangeOctave(i32),
    ChangeEditStep(i32),

    AddModule {
        kind: String,
        pos: [f32; 2],
    },
    /// Shows the versions of this module at the bottom of its full view. None hides them.
    ShowVersions(Option<Id>),
    /// Makes a module the version of itself that has this kind.
    UseVersion {
        id: Id,
        kind: String,
    },
    Select(Selected),
    /// Picks a module or a group as one more of what is selected, or lets go of it.
    SelectAlso(Id),
    /// Makes a group of the modules and groups that are selected.
    GroupSelected,
    /// Takes the selected group apart. What was in it stays.
    Ungroup,
    /// Keeps a group open, with the modules in it on the floor whatever is selected, or lets
    /// it shut into one box again when something else is selected.
    KeepOpen {
        id: Id,
        keep: bool,
    },
    /// Keeps the selected group open, or lets it shut again if it is kept open. With a
    /// module selected, opens its pattern.
    ToggleGroup,
    /// Shows the pattern a module plays in the pattern editor. A module that has none is
    /// given one.
    OpenPattern(Id),
    /// Selects a module and shows every setting it has.
    OpenFullView(Id),
    RenameGroup {
        id: Id,
        name: String,
    },
    /// Moves a group and everything in it by so much.
    MoveGroup {
        id: Id,
        by: [f32; 2],
        done: bool,
    },
    /// Puts a knob for a setting of a module inside a group on the box of the group, or
    /// takes it off.
    ShowOutside {
        group: Id,
        param: noot_doc::ParamRef,
        show: bool,
    },
    /// Gives each module of a group a lane of its own in the song, or the group one lane.
    SplitGroup {
        id: Id,
        split: bool,
    },
    /// Sets whose part a module plays: its own patterns, those of a group or of another
    /// module, or none.
    SetPlays {
        module: Id,
        plays: Plays,
    },
    /// Has the modules of a group that play notes play the part of the group.
    AllPlayGroup(Id),
    /// Puts the patterns of the modules in a group together into patterns of the group, with
    /// the tracks of each module side by side.
    JoinParts(Id),
    /// Has one module alone play a track of the pattern in the editor, or every module that
    /// plays the part.
    SetTrackPlayer {
        track: usize,
        player: Option<Id>,
    },
    /// Moves a pattern, with its variations and its blocks in the song, to the part of
    /// another module or of a group.
    MovePattern {
        pattern: Id,
        to: Id,
    },
    /// Copies a pattern to the part of another module or of a group, and shows the copy.
    CopyPatternTo {
        pattern: Id,
        to: Id,
    },
    /// Writes a group as a file for other projects, which the browser lists.
    SaveGroup(Id),
    /// Makes a combined pattern for a group: a pattern of one new name for each of its
    /// modules that makes sound.
    AddGroupPattern(Id),
    /// Shows another part of the combined pattern of a group in the pattern editor, with the
    /// cursor at the time it was at.
    ShowPart(Id),
    /// Puts a block on the one lane of a group: a block for each module that has a part in
    /// the combined pattern the group plays.
    AddGroupBlock {
        group: Id,
        start: Tick,
    },
    /// Has a block on the one lane of a group play the combined pattern of this name.
    SetGroupBlockPattern {
        id: Id,
        name: String,
    },
    /// Puts a module or a group into a group, or takes it out of the groups it is in.
    PutInGroup {
        id: Id,
        group: Option<Id>,
    },
    MoveModule {
        id: Id,
        pos: [f32; 2],
        done: bool,
    },
    /// Makes the box of a module whose sound is drawn this large, while its corner is
    /// dragged. `done` when the corner is let go.
    SizeModule {
        id: Id,
        size: [f32; 2],
        done: bool,
    },
    RenameModule {
        id: Id,
        name: String,
    },
    /// The line of words in a text slot of a module that sings. `done` when the typing is
    /// over: all of it is one step to undo.
    SetWords {
        module: Id,
        slot: usize,
        text: String,
        done: bool,
    },
    /// The words of every text slot of a module that sings, at once: the first line of the
    /// text is for the first slot, the second for the second, and so on. An empty line is an
    /// empty slot, and lines past the last slot are left out.
    SetLyrics {
        module: Id,
        text: String,
    },
    /// How a text slot of a module that sings is sung: one syllable for each note of its
    /// track, at the pitch of the note, or as a line with its own tune.
    SingByNote {
        module: Id,
        slot: usize,
        on: bool,
    },
    /// The same for every text slot of the module at once.
    SingAllByNote {
        module: Id,
        on: bool,
    },
    /// The sample slot that a module that records into one records into: the module that
    /// has the slot, and which of its slots.
    RecordInto {
        module: Id,
        into: Option<(Id, usize)>,
    },
    /// Shows a text slot in the full view of a module that sings.
    SelectSlot(usize),
    /// Gives a track of the patterns of a module that sings the slot it sings.
    SingSlot {
        module: Id,
        track: usize,
        slot: usize,
    },
    /// Puts a word right for every module that sings: its sounds, as "m ee - k oo". With no
    /// sounds, the program reads the word by itself again.
    SayAs {
        word: String,
        sounds: String,
    },
    RecolourModule {
        id: Id,
        colour: u32,
    },
    /// Sets the settings of a module by chance, to come upon new sounds.
    Randomise(Id),
    SetParam {
        module: Id,
        param: usize,
        value: f32,
        done: bool,
    },
    /// Sets two settings of a module at once: a corner of a drawn envelope is a time and a level.
    SetParams {
        module: Id,
        sets: [(usize, f32); 2],
        done: bool,
    },
    /// Holds a time setting in beats, so that it follows the tempo, or in milliseconds again.
    HoldInBeats {
        module: Id,
        param: usize,
        on: bool,
    },
    /// How many beats a setting that is held in beats lasts.
    SetBeats {
        module: Id,
        param: usize,
        beats: f32,
        done: bool,
    },
    /// Puts a parameter's knob on the module's box, or takes it off.
    ToggleSmall {
        module: Id,
        param: usize,
    },
    Toggle(Id, Flag),
    ToggleSelected(Flag),
    /// Plays a recording of a module in its place, or plays the module again.
    Freeze(Id),
    FreezeSelected,
    /// Puts the notes of a MIDI file into the song, with a new module for each of its tracks.
    ImportMidi(PathBuf),
    /// Writes the notes of the song to a MIDI file, as they are heard.
    ExportMidi(PathBuf),
    DeleteSelected,
    AddLink {
        from: Id,
        to: Id,
    },
    /// As `AddLink`, to an input of the module other than its first: 1 is its second.
    AddLinkTo {
        from: Id,
        to: Id,
        input: usize,
    },
    /// As `AddLinkTo`, from an output of the module other than its first: 1 is its second.
    AddLinkFrom {
        from: Id,
        output: usize,
        to: Id,
        input: usize,
    },
    /// Has a module played every note that another is played.
    AddNoteLink {
        from: Id,
        to: Id,
    },
    /// Links the output of a module to a parameter of a module, which then moves with it.
    AddControl {
        from: Id,
        to: Id,
        param: usize,
    },
    /// "Add an LFO here": a new LFO beside a module, linked to one of its settings already.
    AddLfoFor {
        module: Id,
        param: usize,
    },
    /// "Add an arpeggiator": a new arpeggiator beside a module, with a note link to it
    /// already.
    AddArpeggiatorFor {
        module: Id,
    },
    /// Changes how a control link moves its parameter.
    SetControl {
        id: Id,
        control: Control,
        done: bool,
    },
    SetLinkVolume {
        id: Id,
        volume: f32,
        done: bool,
    },
    SetLinkPan {
        id: Id,
        pan: f32,
        done: bool,
    },
    MuteLink {
        id: Id,
        muted: bool,
    },
    /// Changes the gate of a link, or switches it on, or off with None.
    SetLinkGate {
        id: Id,
        gate: Option<Gate>,
        done: bool,
    },
    /// Changes the limiter or compressor of a link, or switches one on, or off with None.
    SetLinkDynamics {
        id: Id,
        dynamics: Option<Dynamics>,
        done: bool,
    },
    /// Loads a sample file into a slot. A SoundFont file goes into an SF2 player, which
    /// takes the first instrument of the file.
    LoadSample {
        module: Id,
        slot: usize,
        path: PathBuf,
    },
    /// Gives an SF2 player another instrument of its SoundFont file: `instrument` is its
    /// place in the list of the file.
    ChooseInstrument {
        module: Id,
        instrument: usize,
    },
    ClearSample {
        module: Id,
        slot: usize,
    },
    /// Opens the sample of a slot in the sample editor.
    EditSample {
        module: Id,
        slot: usize,
    },
    /// Shows the sample of a place in the sample editor.
    ShowSample(Place),
    /// Loads a sample file onto the bench of the sample editor.
    LoadToBench(PathBuf),
    /// Takes a sample off the bench of the sample editor.
    TakeOffBench(Id),
    /// Says whether a sample of the bench is saved with the project.
    KeepOnBench {
        id: Id,
        keep: bool,
    },
    /// Selects from one frame of the sample in the editor to another. The same frame twice
    /// selects nothing, and puts the place for a paste there.
    SelectInSample {
        from: usize,
        to: usize,
    },
    /// Selections go to where the wave crosses zero.
    SetSampleSnap(SnapTo),
    /// Whether the key that turns the snap of the sample editor off is held.
    HoldSampleSnap(bool),
    /// Gives the sample in the editor a tempo, in beats a minute. 0 takes its tempo off.
    SetSampleTempo {
        tempo: f64,
        done: bool,
    },
    /// Doubles the tempo of the sample in the editor, or halves it.
    ScaleSampleTempo {
        double: bool,
    },
    TapSampleTempo,
    /// The selection of the sample in the editor is this many bars: sets its tempo from that.
    SampleTempoFromBars(u32),
    /// The first beat of bar 1 of the sample in the editor is at the cursor.
    SetSampleBarOne,
    /// How many beats a bar of the sample in the editor has.
    SetSampleBeats(u32),
    /// Sets the tempo of the song to that of the sample in the editor.
    SongToSampleTempo,
    /// Opens or closes the dialog "Stems" of the sample editor.
    ShowStems(bool),
    /// In that dialog: where the stems come from.
    SetStemWay(StemWay),
    /// Stem Fission works with its large model, or with its small one.
    SetStemsLarge(bool),
    /// In that dialog: the stems are made of the whole sample, or of the selection only.
    SetStemsWhole(bool),
    /// Makes the stems that the dialog says.
    MakeStems,
    /// Stops the making of stems.
    StopStems,
    /// Reads a file as one more stem of the sample in the editor.
    LoadStemFile(PathBuf),
    /// Takes a stem off the sample in the editor, or all of its stems.
    TakeStemsOff(Option<usize>),
    /// Shows, in the dialog "Stems", what a fetch of the model brings and from where. Or
    /// takes that away again.
    AskForModel(bool),
    /// Fetches the model for stems from its address. The user has seen what is fetched.
    FetchModel,
    StopModelFetch,
    /// Takes the model from the folder of this file, which is on the computer already.
    LoadModelFiles(PathBuf),
    /// Turns a switch on the head of a lane of the sample editor on or off: lane 0 is the
    /// sample itself, lane 1 its first stem.
    SwitchLane {
        lane: usize,
        switch: LaneSwitch,
    },
    /// Puts a slice marker at each beat of the sample in the editor, or at every `every`-th
    /// beat or bar: in the selection, or in all of the sample when nothing is selected.
    SliceByGrid {
        every: u32,
        bars: bool,
    },
    /// Looks for the hits, the tempo and the beats of the sample in the editor, in the
    /// background, and gives the sample the tempo that is found.
    DetectBeats,
    /// Stops that.
    StopDetect,
    /// Makes the grid of the sample in the editor steady, or lets it follow its beats.
    SetSampleGridSteady(bool),
    /// Moves a beat of a grid that follows its beats: the beat with this place in the row.
    MoveSampleBeat {
        beat: usize,
        to: usize,
        done: bool,
    },
    /// Brings these frames of the sample into view.
    ShowInSample {
        from: usize,
        to: usize,
    },
    /// Shows half as much of the sample, or twice as much.
    ZoomSample {
        closer: bool,
    },
    /// How long the crossfade of a loop is to be, in milliseconds.
    SetSampleCrossfade(f32),
    /// Makes the selection the loop of the sample, or takes its loop away.
    SetSampleLoop(bool),
    /// The loop of the sample in the editor goes back and forth, or starts again at its end.
    SetLoopBackAndForth(bool),
    /// Puts a slice marker where the selection of the sample in the editor starts.
    AddSlice,
    /// Takes a slice marker away: 0 is the first marker, where the second slice starts.
    RemoveSlice(usize),
    /// Moves a slice marker to a frame of the sample.
    MoveSlice {
        slice: usize,
        to: usize,
        done: bool,
    },
    /// Cuts the sample in the editor into this many slices of the same length.
    SliceEvenly(u32),
    /// Puts a slice marker at each drum hit of the sample in the editor.
    FindSlices,
    /// How many hits are found, from 0, only the loudest, to 1, every small one. The markers
    /// are found again as it changes.
    SetSliceSensitivity {
        sensitivity: f32,
        done: bool,
    },
    ClearSlices,
    /// Opens or closes the dialog "Send to slots" of the sample editor.
    ShowSend(bool),
    /// Changes what that dialog says.
    SetSend(Sending),
    /// Does what that dialog says: copies of the selection or of slices go into the slots
    /// of a module.
    SendNow,
    /// Sends the selection of the sample editor to a module without the dialog: into the
    /// slot that is named, or into the first free slot.
    DropSelection {
        module: Id,
        slot: Option<usize>,
    },
    /// Picks a slice of the sample in the editor: 0 is the one the sample starts with.
    SelectSlice {
        slice: usize,
        how: Pick,
    },
    /// How long a fade in or a fade out of the sample editor is, in milliseconds. At 0 it
    /// runs over all of what is faded.
    SetSampleFade(f32),
    /// Puts the sound of the sample in the editor back as it was loaded.
    ResetSample,
    Sample(SampleEdit),
    /// Writes the sample in the editor, as it is now, to a wav file.
    SaveSampleCopy(PathBuf),
    /// Plays the selection of the sample in the editor, or from the place for a paste on.
    PlaySample,
    /// Stops what is being heard from the sample editor or the browser.
    StopPreview,

    ShowBrowser(bool),
    ToggleBrowser,
    SearchBrowser(String),
    /// Lists one of `CATEGORIES` in the browser.
    SetBrowserCategory(usize),
    /// Lists only the favourites.
    SetBrowserFavourites(bool),
    /// Lists only what has this tag.
    SetBrowserTag(Option<String>),
    /// Shows an item in the lower part of the browser. A sample is played, or stopped if it
    /// is the one playing.
    ChooseItem(Box<Item>),
    /// Puts an item of the browser into the project, or opens it if it is a project.
    UseItem {
        item: Box<Item>,
        on: Target,
    },
    /// `key` is the key of an item of the browser.
    SetFavourite {
        key: String,
        on: bool,
    },
    /// Gives an item these tags, which are written with commas between them.
    SetTags {
        key: String,
        tags: String,
    },
    /// A sample chosen in the browser waits for the next beat of a song that is playing.
    SetPreviewInTime(bool),
    /// Writes the settings of a module to a preset file.
    SavePreset {
        module: Id,
        path: PathBuf,
    },

    /// A new pattern for a module, which it then plays.
    AddPattern(Id),
    /// Shows a pattern in the editor and has its module play it.
    SelectPattern(Id),
    /// The same, and goes to the pattern editor.
    EditPattern(Id),
    DeletePattern(Id),
    RenamePattern(String),
    SetRows(u32),
    /// Changes the detail of the pattern. Every note keeps its time. Where that cannot be,
    /// the user is asked first.
    SetRowsPerBeat(u32),
    /// The same, when the user has been told what will move or be lost.
    SetRowsPerBeatAnyway(u32),
    /// The swing of the pattern in the editor, or none for it to have the swing of the song.
    SetSwing(Option<u8>),
    SetSongSwing(u8),
    /// Shows or hides one of `COLUMNS` in the pattern editor.
    ShowColumn {
        column: usize,
        show: bool,
    },
    SetTimeSignature(u32, u32),
    SetTracks(usize),
    /// One more track in the pattern in the editor, after the others. The cursor goes there.
    AddTrack,
    /// Takes a parameter column out of the pattern in the editor, counted from the first of them.
    RemoveParamColumn(usize),
    /// Shows a letter on the Letters tab.
    ShowLetter(char),
    /// Gives the pattern in the editor a column of a letter, or takes that column away.
    LetterColumn(char),
    /// From the menu of a knob: gives a setting to a letter, or takes it out of a letter
    /// that has it. With `alone`, the letter is cleared first and then moves only this setting.
    AssignLetter {
        letter: char,
        target: noot_doc::ParamRef,
        alone: bool,
    },
    /// How a letter moves a setting that it has.
    SetAssignment {
        letter: char,
        target: noot_doc::ParamRef,
        how: noot_doc::How,
        done: bool,
    },
    /// The cell values that choose a position of a setting, as they are typed: "00, 40-7F".
    SetPositionValues {
        letter: char,
        target: noot_doc::ParamRef,
        position: usize,
        text: String,
    },
    UnassignLetter {
        letter: char,
        target: noot_doc::ParamRef,
    },
    NameLetter {
        letter: char,
        name: String,
    },
    /// Takes every setting out of a letter, and its name.
    ClearLetter(char),
    /// Puts an owner at another place in the order of a letter: 0 is the highest.
    OrderLetter {
        letter: char,
        owner: Id,
        to: usize,
    },
    /// Moves the settings of a letter by hand, as a cell of its column does.
    TryLetter {
        letter: char,
        value: u8,
    },
    /// A knob that is turned while the song editor records becomes an automation track, or not.
    SetKnobsToTracks(bool),
    /// Tags a setting for the controller editor, or takes the tag off.
    TagParam {
        module: Id,
        param: usize,
        on: bool,
    },
    /// A new view of the controller editor.
    AddDesk,
    ShowDesk(Id),
    RenameDesk {
        id: Id,
        name: String,
    },
    DeleteDesk(Id),
    /// Edit layout on or off: there, controllers are moved and resized, not played.
    ToggleLayout,
    /// Puts a controller on the view that is shown: at `pos`, or below what is there.
    AddController {
        new: NewController,
        pos: Option<[f32; 2]>,
    },
    MoveController {
        id: Id,
        pos: [f32; 2],
        done: bool,
    },
    ResizeController {
        id: Id,
        size: [f32; 2],
        done: bool,
    },
    RenameController {
        id: Id,
        name: String,
    },
    /// Changes what a controller does: its kind, with its settings, ranges and curves.
    SetController {
        id: Id,
        kind: ControllerKind,
        done: bool,
    },
    /// Moves a controller as a player does, and sets what it sets. `at` runs from 0 to 1:
    /// a viewport has a place across and a place down, a button is 1 while it is on, and a
    /// switch is given the number of a position.
    PlayController {
        id: Id,
        at: [f32; 2],
        done: bool,
    },
    /// Has a scene keep where the controllers of its view stand now.
    StoreScene(Id),
    /// Performance mode on or off: a view of the controller editor on the whole window.
    TogglePerformance,
    /// Record on or off: with it on, the moves of controllers are recorded while the song plays.
    /// In the launcher, record writes a new song: see `RecordFromLauncher`.
    ToggleRecord,
    /// Switches record on to write a new song from the launcher. What plays is stopped and
    /// the song is cleared first. Unless `sure`, a song that has something in it is asked about.
    RecordFromLauncher {
        sure: bool,
    },
    /// An automation track in the song for a setting, level at where its knob is.
    AddAutomation {
        module: Id,
        param: usize,
    },
    RemoveAutomation(Id),
    /// Puts a corner of the line of an automation track somewhere else, or with no `point`
    /// gives the line a new corner. `tick` is a place in the song, and `knob` is where the
    /// knob of the setting is there, from 0 to 1.
    SetAutomationPoint {
        track: Id,
        point: Option<usize>,
        tick: Tick,
        knob: f32,
        done: bool,
    },
    RemoveAutomationPoint {
        track: Id,
        point: usize,
    },
    /// The module whose sound is recorded while the song plays and record is on.
    RecordsSoundOf(Option<Id>),
    /// Starts or ends a recording of all that is heard, to a file.
    RecordToFile,
    /// Starts or ends a recording into a slot of a module: of the module that is chosen to
    /// be recorded, or of the sound card input.
    RecordToSlot {
        module: Id,
        slot: usize,
    },
    /// Has something heard on the headphones before the audience hears it, or nothing. Asked
    /// for again, it stops.
    Listen(Option<Cue>),
    /// The slot of the launcher that is chosen.
    ListenToSelected,
    /// The pattern in the editor.
    ListenToPattern,
    /// Has the keys play the split of the project, or the module that is selected.
    PlaySplit(bool),
    /// Has the keys play one module or group, or with none the split: for a button.
    PlayWith(Option<Id>),
    /// Puts a module or a group in the split, over all the keys.
    AddZone(Id),
    SetZone {
        at: usize,
        zone: noot_doc::KeyZone,
        done: bool,
    },
    RemoveZone(usize),
    /// Makes a pattern of what was just played on the keys, whether it was recorded or not.
    Capture,
    /// A pattern as long as the clip in a slot of a clip player, with the note that plays it.
    PatternOfClip {
        module: Id,
        slot: usize,
    },
    /// A pattern of the notes that were found in the recording of a module that sings it again.
    PatternOfVoice(Id),
    /// Those notes in the track that the cursor is in, in place of what is there.
    FillFromVoice,
    /// Shows the notes of the recording of a module that sings it again, to change them by
    /// hand. The actions after this one are for the notes on that page, counted from 0.
    EditVoice(Id),
    CloseVoice,
    /// The part of the recording in view, in hops.
    ShowInVoice {
        from: f64,
        to: f64,
    },
    /// The note, and the hop where it was clicked: it is cut there.
    SelectVoiceNote(Option<(usize, f64)>),
    /// How much the note that is selected keeps, from 0 to 1, of its vibrato (0), its drift (1)
    /// or its slides (2).
    KeepOfNote {
        which: usize,
        share: f32,
    },
    /// Cuts the note that is selected in two.
    CutNote,
    /// Joins the note that is selected to the one after it.
    JoinNote,
    /// Marks the start of the note that is selected as a place in the recording that an effect
    /// of a pattern can go to, or takes the mark away.
    MarkPlace,
    /// Moves one of those marks to a hop of the recording: 0 is the first of them.
    MovePlace {
        place: usize,
        to: f64,
        done: bool,
    },
    RemovePlace(usize),
    PutNoteOn {
        note: usize,
        pitch: f32,
        done: bool,
    },
    SilenceNote(usize),
    /// Has the start (0) or the end (1) of a note heard at another hop.
    MoveNoteEnd {
        note: usize,
        which: usize,
        to: f64,
        done: bool,
    },
    /// Puts a note back as it was sung.
    PutNoteBack(usize),
    PutAllBack,
    /// Shows the launcher in the song editor, or the timeline. While it shows, play plays
    /// what is launched.
    ShowLauncher(bool),
    ToggleLauncher,
    /// Starts the slot of a scene in the lane of a part.
    Launch {
        scene: Id,
        part: Id,
    },
    /// Starts every slot of a scene, and stops the lanes it has none for.
    LaunchScene(Id),
    StopLane(Id),
    StopLanes,
    /// The slot that the keys work on: a scene and a part.
    ChooseSlot(Option<(Id, Id)>),
    MoveSlot {
        across: i32,
        down: i32,
    },
    LaunchSelected,
    LaunchSelectedScene,
    StopSelectedLane,
    ClearSelectedSlot,
    /// Puts a pattern in a slot, or empties it.
    FillSlot {
        scene: Id,
        part: Id,
        pattern: Option<Id>,
    },
    /// What happens by itself once the pattern of a slot has played.
    SetFollowOn {
        scene: Id,
        part: Id,
        follow: Option<noot_doc::FollowOn>,
    },
    /// A new scene, with the next pattern of each lane that no scene has yet.
    AddScene,
    RenameScene {
        scene: Id,
        name: String,
    },
    MoveScene {
        scene: Id,
        by: i32,
    },
    DeleteScene(Id),
    SetLaunchTiming(noot_doc::Timing),
    /// Does this as a part of playing: with the lock on too. For the controllers that are
    /// made of the settings of one module, and for the tempo.
    AsPlayed(Box<Action>),
    /// Presses a button of a slot of a looper: one of the steps of `noot_module_api::looper`.
    PressLoop {
        module: Id,
        slot: usize,
        button: i32,
    },
    /// Puts a take that was kept back in its slot.
    UseTake {
        module: Id,
        slot: usize,
        number: u32,
    },
    /// Puts the loop in a slot into a new sample player, or a new clip player.
    TakeToPlayer {
        module: Id,
        slot: usize,
        clips: bool,
    },
    /// Plays a click and listens for it, to find how late a sound comes back in.
    MeasureDelay,
    /// Of the sound that is recorded with the song, only what is played inside the loop is
    /// kept, or all of it.
    SetPunch(bool),
    SetRecordMode(RecordMode),
    /// Gives the pattern in the editor a line for a setting of the module that plays it.
    AddLine(usize),
    /// Takes the line for a setting out of the pattern in the editor.
    RemoveLine(usize),
    /// Puts a corner of the line for a setting somewhere else, or with no `point` gives the
    /// line a new corner. `tick` counts from the start of the pattern, and `knob` is where
    /// the knob of the setting is, from 0 to 1.
    SetLinePoint {
        param: usize,
        point: Option<usize>,
        tick: Tick,
        knob: f32,
        done: bool,
    },
    RemoveLinePoint {
        param: usize,
        point: usize,
    },
    MoveCursor {
        rows: i32,
        parts: i32,
        tracks: i32,
        select: bool,
    },
    SetCursor {
        cursor: Cursor,
        select: bool,
    },
    /// A note key, counted in semitones from the Z key, typed into the pattern.
    EnterNote(u32),
    NoteOff,
    NoteCut,
    /// A digit or letter typed into the volume or effect column.
    Type(char),
    Clear,
    Copy,
    Cut,
    Paste,
    /// Pastes into the empty cells only: what is there already is kept.
    PasteMix,
    /// Moves the notes of the selection up by so many semitones.
    Transpose(i32),
    /// Fills the rows between the first and the last of the selection with values on the way
    /// from the one to the other, in the column the cursor is in.
    Interpolate,
    /// Makes the selection play at half speed: twice as long, with a row between each two.
    Stretch,
    /// Makes the selection play at twice the speed: half as long.
    Squash,
    /// Changes the volume and the timing of the selected notes a little, by chance.
    Humanise,
    /// How the pattern in the editor follows the chords of the song.
    SetFollow(noot_doc::FollowMode),
    /// The next way of following chords: off, lock, shift, smart.
    NextFollow,
    /// The chord the pattern in the editor was written against, and the key in force there.
    SetReference(noot_music::Chord, noot_music::Key),
    /// Keep notes close: each note that changes goes to the octave nearest to where it was.
    SetKeepClose(bool),
    /// A mapping of the user's own for the note under the cursor, under this chord.
    AddOwnMapping(noot_music::Chord),
    /// The note that plays, in this one of the mappings of the pattern in the editor.
    SetOwnMapping {
        which: usize,
        to: u8,
    },
    RemoveOwnMapping(usize),
    /// Pins the note under the cursor, so that the chords never change it, or lets it go.
    PinNote,
    /// The pattern editor shows the notes as they are heard under the chords, not as written.
    ShowAsHeard(bool),
    ToggleAsHeard,
    /// The pass of the pattern that is shown as heard: the one that begins here in the song.
    HearUnder(Tick),
    /// Shows or hides the chord helper of the pattern editor.
    ToggleChordHelper,
    /// With scale lock on, only the notes of the key can be typed into a pattern.
    ToggleScaleLock,
    /// A variation of the pattern in the editor, shown there and played by its module.
    AddVariationHere,
    /// A variation of what the selected block plays, played by that block alone.
    AddVariationOfBlock,
    /// Deletes an original with its variations, when the user has been told what goes.
    DeletePatternAnyway(Id),
    /// Makes the variation in the editor a pattern of its own, with every note of its
    /// original made real. It follows the original no longer.
    MakeVariationUnique,
    /// What a variation has overwritten at the cursor, or in the selected cells, is as its
    /// original has it again.
    ClearOverwrites,
    /// The same for the whole of the variation in the editor.
    ClearAllOverwrites,
    /// Shows or hides the notes that a variation has from its original.
    ToggleGhosts,
    /// Puts an empty row into the track at the cursor: what is below moves down.
    InsertRow,
    /// Takes the row at the cursor out of its track: what is below moves up.
    RemoveRow,
    /// Empties what is selected. With nothing selected, takes the row at the cursor out.
    DeleteRow,
    /// Writes the letter of an effect into the effect column at the cursor, and leaves the
    /// cursor on its number.
    SetEffect(char),
    /// A step of a drag on a number of a cell: the volume, or the number of the effect that
    /// the place of the cursor is in. A cell with no such effect is left as it is. The whole
    /// drag is one step to undo.
    TurnCell {
        cursor: Cursor,
        value: u8,
        done: bool,
    },
    /// Gives each track of the pattern in the editor this many effect columns, from one up.
    /// The effects in a column that is taken away are lost.
    SetEffectColumns(usize),
    /// Shows or hides the list of effects that can go in the effect column at the cursor.
    ShowEffects(bool),
    /// The variations a block plays in turn, one each time round, as their numbers:
    /// "1 1 1 2". Empty for a block that plays its pattern every time.
    SetBlockOrder {
        id: Id,
        order: String,
    },
    SelectAll,

    /// Play plays the song, or each module's own pattern round and round.
    SetSongMode(bool),
    SetSnap(Snap),
    SetSongCursor(Tick),
    /// Moves the song cursor by bars or beats, as snap is set.
    MoveSongCursor(i32),
    GoToStart,
    GoToEnd,
    NextMarker,
    LastMarker,
    /// Puts a block that plays a pattern in the song, as long as the pattern is.
    AddBlock {
        pattern: Id,
        start: Tick,
    },
    /// The same, for the pattern the module plays. A module with no pattern gets one.
    AddBlockOn {
        module: Id,
        start: Tick,
    },
    MoveBlock {
        id: Id,
        start: Tick,
        done: bool,
    },
    /// Longer than its pattern, a block plays the pattern again.
    ResizeBlock {
        id: Id,
        length: Tick,
        done: bool,
    },
    /// Moves the start of a block and leaves its end: it starts part of the way into its pattern.
    TrimBlock {
        id: Id,
        start: Tick,
        done: bool,
    },
    /// Moves the end of a block and fits its pattern to the new length: the block plays
    /// what it played, faster or slower.
    FitBlock {
        id: Id,
        end: Tick,
        done: bool,
    },
    /// The fit of a pattern as it is typed: "3:4" plays three beats of the pattern in the
    /// time of four beats of the song. Empty for a pattern whose beat is that of the song.
    SetFit {
        pattern: Id,
        fit: String,
    },
    /// A block starts its pattern again at every so many bars of the song. With 0 the
    /// pattern goes round at its own length.
    SetBlockRestart {
        id: Id,
        bars: u8,
    },
    /// A linked copy: another block that plays the same pattern.
    CopyBlock {
        id: Id,
        start: Tick,
    },
    /// A linked copy of the selected block, straight after it.
    DuplicateBlock,
    SetBlockPattern {
        id: Id,
        pattern: Id,
    },
    /// Gives the selected block a pattern of its own, so that it is no longer a linked copy.
    MakeUnique,
    SetLoop {
        region: Option<(Tick, Tick)>,
        done: bool,
    },
    /// Loops the selected block or section, or the bar at the cursor. Takes a loop off.
    ToggleLoop,
    /// What is drawn inside the blocks of every lane that has no choice of its own.
    SetBlockDisplay(BlockDisplay),
    /// Goes to the next display of `BlockDisplay::ALL`, and round to the first.
    NextBlockDisplay,
    /// What is drawn inside the blocks of a module's lane, or None for what the project draws.
    SetLaneDisplay {
        module: Id,
        display: Option<BlockDisplay>,
    },
    /// Every lane draws its blocks as the project does.
    ClearLaneDisplays,
    /// What is drawn inside the blocks of a project that is started from now on.
    SetNewBlockDisplay(BlockDisplay),
    /// Whether pointing at a block shows a bigger picture of what is in it.
    SetBlockPreview(bool),
    AddMarker {
        tick: Tick,
        name: String,
    },
    /// A marker at the song cursor.
    AddMarkerHere,
    RenameMarker {
        id: Id,
        name: String,
    },
    MoveMarker {
        id: Id,
        tick: Tick,
        done: bool,
    },
    /// The time signature the song starts in.
    SetSongSignature(u32, u32),
    /// A change of tempo or time signature part of the way through the song.
    AddChange {
        tick: Tick,
        to: ChangeTo,
    },
    SetChange {
        id: Id,
        to: ChangeTo,
        done: bool,
    },
    MoveChange {
        id: Id,
        tick: Tick,
        done: bool,
    },
    /// Makes room on every lane: everything from `at` on moves later.
    InsertTime {
        at: Tick,
        length: Tick,
    },
    /// Takes a stretch out of every lane and closes the gap.
    RemoveTime {
        from: Tick,
        to: Tick,
    },
    /// Makes room at `at` for a copy of a stretch of the song, and puts the copy there.
    CopyTime {
        from: Tick,
        to: Tick,
        at: Tick,
    },
    MoveTime {
        from: Tick,
        to: Tick,
        at: Tick,
    },

    /// Opens the key picker.
    ShowKeyPicker(KeyFor),
    /// Opens the key picker for the key the song starts in.
    SetSongKey,
    /// Opens the key picker for a new change of key at the cursor.
    AddKeyChangeHere,
    SetKeyPicker(KeyPicker),
    CloseKeyPicker,
    /// What the key picker shows is put in the song.
    ChooseKey,
    MoveKeyChange {
        id: Id,
        tick: Tick,
        done: bool,
    },
    AddChord {
        start: Tick,
        length: Tick,
        chord: noot_music::Chord,
    },
    /// Adds the home chord of the key at a place in the song, to be given its name after.
    AddChordAt(Tick),
    AddChordHere,
    /// Another chord for a chord of the chord track, as it is typed: "C minor 7".
    NameChord {
        id: Id,
        name: String,
    },
    MoveChord {
        id: Id,
        start: Tick,
        done: bool,
    },
    ResizeChord {
        id: Id,
        length: Tick,
        done: bool,
    },

    /// Saves the settings that the slots of a module keep, as they stand now, into the slot
    /// with this number from 0, and selects that slot.
    SaveSlot {
        module: Id,
        slot: usize,
    },
    /// Makes a slot of saved settings empty.
    ClearSlot {
        module: Id,
        slot: usize,
    },

    /// Opens the chord progression editor under the song, or shuts it.
    ToggleChordEditor,
    /// The progression that is being written becomes this one.
    SetProgression(Progression),
    /// Adds a chord to the end of the progression, for a bar. With a card selected, the
    /// chord goes in the place of the chord of that card, and has its length.
    AddToProgression(noot_music::Chord),
    /// Selects a card of the progression, counted from 0, or none.
    SelectProgressionChord(Option<usize>),
    /// The chord of a card becomes the one that was typed. It keeps its place and its length.
    NameProgressionChord {
        at: usize,
        name: String,
    },
    /// Moves a card to another place in the progression. Both are counted from 0.
    MoveProgressionChord {
        from: usize,
        to: usize,
    },
    /// As `AddToProgression`, with the chord as it was typed: "C minor 7".
    TypeChord(String),
    /// Takes up this one of `COMMON`, on the home note of the key.
    LoadCommon(usize),
    /// Keeps the progression with the project, under its name.
    SaveProgression,
    DeleteProgression(String),
    /// Plays the progression on the built-in sound, or stops it.
    PlayProgression,
    /// Puts the progression on the chord track of the song from this place.
    DropProgression(Tick),
    /// As `DropProgression`, at the cursor.
    DropProgressionHere,
}

/// A question the user has to answer before anything else.
#[derive(Clone, Debug, PartialEq)]
pub struct Dialog {
    pub title: String,
    pub text: String,
    /// What each button says and does.
    pub choices: Vec<(String, Action)>,
}

impl Dialog {
    fn message(title: String, text: String) -> Self {
        Self { title, text, choices: vec![("Close".into(), Action::CloseDialog)] }
    }
}

/// How loud a module is and how much work it is, smoothed for the eye.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Meter {
    /// 1.0 is full level.
    pub peak: f32,
    /// The same for the left and the right.
    pub sides: [f32; 2],
    /// Its share of the time there is to make each chunk of sound.
    pub load: f32,
}

pub struct App {
    doc: Document,
    history: History,
    /// Counts every change to the document, to tell what has been saved.
    changes: u64,
    saved: u64,
    autosaved: u64,
    /// How many steps of the history, from the oldest on, are in the project file as they are here.
    steps_in_file: usize,
    /// The same, for a save that is being written now.
    steps_being_written: Option<usize>,
    last_autosave: Instant,
    /// How often an unsaved project is autosaved.
    pub autosave_every: Duration,
    file: Option<PathBuf>,
    /// Goes up when another project is opened, so that work started for the last one is ignored.
    session: u64,
    kinds: Vec<&'static ModuleTable>,
    /// The modules among `kinds` that have more than one version: the kinds of each, from
    /// version 1 up.
    versions: Vec<Vec<&'static str>>,
    engine: Controller,
    cue: cue::CueDesk,
    telemetry: Arc<Telemetry>,
    /// The engine has not been given the document as it is now.
    behind: bool,
    playing: bool,
    /// How many times the engine had stopped at the end of the song when play was last pressed.
    song_ends: u32,
    /// What was started last was the song, not the patterns.
    playing_song: bool,
    audio: Box<dyn Audio>,
    audio_error: Option<String>,
    /// The sound card outputs, as they were when the settings were last shown.
    devices: Vec<(String, String)>,
    inputs: Vec<(String, String)>,
    midi: Box<dyn Midi>,
    midi_inputs: Vec<MidiPort>,
    midi_outputs: Vec<MidiPort>,
    settings: Settings,
    config: PathBuf,
    live: Arc<LiveInput>,
    samples: HashMap<String, Arc<Sample>>,
    /// The instruments of each SoundFont file that has been asked about, by its path: none
    /// while the file is being read.
    sound_fonts: HashMap<String, Option<Result<Vec<Instrument>, String>>>,
    /// What is known of each long file that a module plays from the disk, by its path: none
    /// while the file is being read through, and then what was found or why it was not read.
    long_files: HashMap<String, Option<Result<Arc<LongFile>, String>>>,
    peaks: HashMap<String, Arc<Peaks>>,
    /// The hits that were found in a sample, by its hash: the frame of each, and how strong
    /// it is from 0 to 1.
    hits: HashMap<String, Arc<Vec<(u32, f32)>>>,
    /// The sample whose hits and beats are being looked for, by its hash, and whether its
    /// tempo is to be set from what is found.
    detecting: Option<(String, bool, String)>,
    /// What was copied in the sample editor.
    sample_clip: Option<Sample>,
    /// What was copied from each stem of that sample, with the name of the stem.
    stem_clips: Vec<(String, Sample)>,
    /// The stems that are being made, and the number of the job that makes them.
    stem_job: Option<stems::StemJob>,
    /// Where the model for stems comes from, and which files it is.
    pub model_source: ModelSource,
    /// The name of the program Demucs, which is looked for in the folders of PATH. Or its path.
    pub demucs_program: PathBuf,
    /// The same for the program Stem Fission.
    pub fission_program: PathBuf,
    /// The folder in which Stem Fission keeps the models that it has fetched.
    pub fission_models: PathBuf,
    model_fetch: Option<model::FetchJob>,
    stem_serial: u64,
    /// The frame of the sample in the editor that what is heard of it started at, when the
    /// lanes are heard as a sound of their own. And the frame that it plays to.
    audition_from: usize,
    audition_end: usize,
    /// What the preview voice of the engine is playing.
    audition: Option<Audition>,
    metronome: bool,
    /// The fill button is held: the cells with the condition FIL play.
    fill: bool,
    nudging: i32,
    locked: bool,
    /// Whether the lock was on before performance mode was entered.
    locked_before: bool,
    /// Where each value that has a learned control stood at the last tick, from 0 to 127.
    stood: HashMap<noot_doc::MidiTarget, u8>,
    /// The values that their learned controls moved in this tick.
    by_hardware: Vec<noot_doc::MidiTarget>,
    /// The learned control that the status line has asked to catch up, and where it was.
    waits: Option<(noot_doc::MidiTarget, f32)>,
    /// What the engine was last told about the metronome: off, or the bars it counts.
    counting: Option<(u32, u32)>,
    /// What the engine was told that an outside clock starts, if it follows one.
    follows: Option<Follows>,
    /// How many times an outside clock had started or stopped the engine when it was last asked.
    clock_turns: u32,
    /// When the tempo was tapped, in the run of taps that is going on.
    taps: Vec<Instant>,
    /// Samples the project file does not have yet.
    unsaved: Vec<Arc<StoredSample>>,
    /// Where the sound of a bench sample is while it is not kept in the project: a file for
    /// each sound, named by its hash.
    bench_folder: PathBuf,
    /// The sounds that have a file there. The files are deleted when the program closes.
    bench_files: HashSet<String>,
    /// The sounds of those that were given to the next save, when their sample was kept.
    bench_in_project: HashSet<String>,
    /// The bench samples that the user has said the project is saved without.
    bench_asked: HashSet<Id>,
    snapshots: Vec<Snapshot>,
    /// What the history takes up, while the history screen is open.
    sizes: Option<Sizes>,
    /// What each done step of the history takes up in the project file, as far as it has been worked out.
    step_sizes: Vec<usize>,
    /// The next save takes out the samples that nothing in the project mentions any more.
    sweep: bool,
    meters: HashMap<Id, Meter>,
    /// What the meters among the parts of the modules read: by module, and by which of its meters.
    readings: HashMap<(Id, usize), f32>,
    /// How many sounds each slot of a looper had made when it was last asked for one.
    loops_seen: HashMap<(Id, usize), u32>,
    /// The song that plays is what is launched.
    playing_launcher: bool,
    lanes_now: HashMap<Id, LaneNow>,
    /// What was started and stopped in the launcher, until the engine has the project as it
    /// is now: a part, and the scene of the slot or None to stop.
    launches: Vec<(Id, Option<Id>)>,
    performance: Option<launcher::Performance>,
    /// The last keys that were played, for capture.
    remembered: Vec<capture::Remembered>,
    /// For each module whose wave is drawn, the lowest and the highest its output was in each
    /// of the last moments: the newest last, and no more than `WAVE_KEPT` of them.
    waves: HashMap<Id, Vec<[f32; 2]>>,
    /// The pictures of the modules whose sound is drawn.
    pictures: HashMap<Id, visual::Picture>,
    /// The controllers the audio thread is taking somewhere, each with where it has it.
    moving: Vec<(Id, [f32; 2])>,
    /// What the step is called that is made when they get there.
    landing: Option<String>,
    /// The controllers that patterns of recorded moves have put somewhere, each with where.
    driven: Vec<(Id, [f32; 2])>,
    /// The controllers that a control of MIDI hardware has put somewhere, and where, until
    /// the control rests and the project is told.
    hardware: Vec<(Id, [f32; 2])>,
    /// Those of them that were moved since the last tick.
    hardware_moved: Vec<Id>,
    learning: Option<noot_doc::MidiTarget>,
    followed: HashMap<noot_doc::MidiTarget, learn::Followed>,
    setups: Vec<String>,
    from_files: module_files::FromFiles,
    plugins: plugins::Plugins,
    changed: plugins::Changed,
    /// The controllers the user has hold of.
    held: Vec<Id>,
    /// The recording of moves that is going on.
    take: Option<record::Take>,
    /// The recording of notes into a pattern that is going on.
    note_take: Option<record_notes::NoteTake>,
    sound_take: Option<record_sound::SoundTake>,
    /// The recordings of sound that are over, until their files are written.
    taken: Vec<record_sound::Taken>,
    /// What has come in since the click that measures the delay, left and right in turn.
    measuring: Option<Vec<f32>>,
    analysis: Analysis,
    /// What the sound card was sent since the last tick.
    heard: Vec<f32>,
    send: Sender<files::Done>,
    jobs: Receiver<files::Done>,
    running: usize,
    clip: Option<pattern::Clip>,
    /// The label of the drag that is going on: its steps become one.
    dragging: Option<String>,
    /// The blocks whose start is being trimmed by a drag, as they were when the drag began.
    trimmed: Vec<noot_doc::Block>,
    pub view: View,
    /// The version that the start screen and "About" show. The program sets it to what git
    /// calls its source. Until then it is the version of the package.
    pub version: String,
    /// One line for the status bar: what just happened, or why something did not.
    pub status: String,
    pub dialog: Option<Dialog>,
    pub picker: Option<Picker>,
    pub browser: Browser,
    pub render: Render,
    /// The key picker, while it is open.
    pub key_picker: Option<KeyPicker>,
    /// The user has asked to leave, and nothing stands in the way.
    pub quit: bool,
}

fn start_engine(
    kinds: &[&'static ModuleTable],
    audio: &mut dyn Audio,
    settings: &AudioSettings,
    live: &LiveInput,
) -> (Controller, cue::CueDesk, Option<String>) {
    let (controller, engine, LiveIn { notes, controls, clocks }, sent) =
        noot_engine::start(settings.rate as f64, kinds.to_vec());
    *live.held.lock().unwrap() =
        Held { notes: Some(notes), controls: Some(controls), clocks: Some(clocks), ..Held::default() };
    *live.sent.lock().unwrap() = Some(sent);
    // The disk reader: it reads long files ahead of where they play, until the engine has gone.
    let ahead = controller.read_ahead();
    let _ = std::thread::Builder::new().name("disk reader".into()).spawn(move || ahead.run());
    let (cue, phones, ..) = noot_engine::start(settings.rate as f64, kinds.to_vec());
    let alone = Arc::new(AtomicBool::new(false));
    let sound = Sound::new(engine, phones, alone.clone(), settings);
    (controller, cue::CueDesk::new(cue, alone), audio.start(settings, sound).err())
}

impl App {
    /// Puts the temporary files of the bench into another folder than that of the system.
    pub fn keep_bench_files_in(&mut self, folder: PathBuf) {
        self.bench_folder = folder;
    }

    /// `kinds` are the modules a project can use. `config` is the folder for settings.
    pub fn new(
        kinds: Vec<&'static ModuleTable>,
        mut audio: Box<dyn Audio>,
        config: PathBuf,
        live: Arc<LiveInput>,
    ) -> Self {
        let settings = files::load_settings(&config);
        noot_plugins::bridge::run_apart(&settings.apart_plugins);
        plugins::settle_wine(&settings);
        let (engine, cue, audio_error) = start_engine(&kinds, audio.as_mut(), &settings.audio, &live);
        let (send, jobs) = std::sync::mpsc::channel();
        let mut app = Self {
            doc: Document::new(""),
            history: History::default(),
            changes: 0,
            saved: 0,
            autosaved: 0,
            steps_in_file: 0,
            steps_being_written: None,
            last_autosave: Instant::now(),
            autosave_every: Duration::from_secs(60),
            file: None,
            session: 0,
            versions: versions::families(&kinds),
            kinds,
            telemetry: engine.telemetry(),
            engine,
            cue,
            behind: false,
            playing: false,
            song_ends: 0,
            playing_song: false,
            audio,
            audio_error,
            devices: Vec::new(),
            inputs: Vec::new(),
            midi: Box::new(NoMidi),
            midi_inputs: Vec::new(),
            midi_outputs: Vec::new(),
            config,
            live,
            samples: HashMap::new(),
            sound_fonts: HashMap::new(),
            long_files: HashMap::new(),
            peaks: HashMap::new(),
            hits: HashMap::new(),
            detecting: None,
            sample_clip: None,
            stem_clips: Vec::new(),
            stem_job: None,
            model_source: ModelSource::default(),
            demucs_program: "demucs".into(),
            fission_program: "stem-fission".into(),
            fission_models: crate::stems::torch_checkpoints(),
            model_fetch: None,
            stem_serial: 0,
            audition_from: 0,
            audition_end: 0,
            audition: None,
            metronome: false,
            fill: false,
            nudging: 0,
            locked: false,
            locked_before: false,
            stood: HashMap::new(),
            by_hardware: Vec::new(),
            waits: None,
            counting: None,
            follows: None,
            clock_turns: 0,
            taps: Vec::new(),
            unsaved: Vec::new(),
            bench_folder: std::env::temp_dir().join("noot-bench"),
            bench_files: HashSet::new(),
            bench_in_project: HashSet::new(),
            bench_asked: HashSet::new(),
            snapshots: Vec::new(),
            sizes: None,
            step_sizes: Vec::new(),
            sweep: false,
            meters: HashMap::new(),
            readings: HashMap::new(),
            loops_seen: HashMap::new(),
            playing_launcher: false,
            lanes_now: HashMap::new(),
            launches: Vec::new(),
            performance: None,
            remembered: Vec::new(),
            waves: HashMap::new(),
            pictures: HashMap::new(),
            moving: Vec::new(),
            landing: None,
            driven: Vec::new(),
            hardware: Vec::new(),
            hardware_moved: Vec::new(),
            learning: None,
            followed: HashMap::new(),
            setups: Vec::new(),
            from_files: Default::default(),
            plugins: Default::default(),
            changed: plugins::Changed { at: Instant::now(), is_a_step: false },
            held: Vec::new(),
            take: None,
            note_take: None,
            sound_take: None,
            taken: Vec::new(),
            measuring: None,
            analysis: Analysis::new(settings.audio.rate),
            heard: Vec::new(),
            settings,
            send,
            jobs,
            running: 0,
            clip: None,
            dragging: None,
            trimmed: Vec::new(),
            view: View::default(),
            version: env!("CARGO_PKG_VERSION").into(),
            status: String::new(),
            dialog: None,
            picker: None,
            browser: Browser::default(),
            render: Render::default(),
            key_picker: None,
            quit: false,
        };
        app.engine.set_even(app.settings.midi.even);
        app.engine.send_clock(app.settings.midi.send_clock);
        app.set_up_live();
        app.set_up_sound_in();
        let doc = app.template_project(&TEMPLATES[EMPTY], "Untitled", false);
        app.load(doc, None);
        if app.side_file().exists() {
            app.offer_recovery();
        }
        app
    }

    /// Starts a project that has no name yet from a document: a template, say.
    pub fn new_from(&mut self, doc: Document) {
        self.load(doc, None);
    }

    /// Counts the projects that have been started or opened. A window fits its view to the
    /// project when this changes.
    pub fn session(&self) -> u64 {
        self.session
    }

    /// The way from the note keys to the sound.
    pub fn live(&self) -> &Arc<LiveInput> {
        &self.live
    }

    pub fn doc(&self) -> &Document {
        &self.doc
    }

    /// The project's name: its file's name once it has one.
    pub fn name(&self) -> String {
        let from_file = self.file.as_ref().and_then(|f| f.file_stem()).map(|n| n.to_string_lossy().into_owned());
        from_file.unwrap_or_else(|| self.doc.name.clone())
    }

    pub fn file(&self) -> Option<&Path> {
        self.file.as_deref()
    }

    /// True when there are changes that have not been saved.
    pub fn dirty(&self) -> bool {
        self.changes != self.saved
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// True while the metronome is switched on. It is heard while the song or the patterns play.
    pub fn metronome(&self) -> bool {
        self.metronome
    }

    /// The fill button is held.
    pub fn fill(&self) -> bool {
        self.fill
    }

    /// Takes one tap of a run of taps. From the second tap of the run on, returns the tempo
    /// of the taps, to the nearest beat a minute. A tap long after the last starts a new run,
    /// and a new step of undo.
    pub(crate) fn tapped(&mut self, at: Instant) -> Option<f64> {
        if self.taps.last().is_some_and(|last| at.duration_since(*last) > TAP_GAP) {
            self.taps.clear();
        }
        if self.taps.is_empty() {
            self.dragging = None;
        }
        self.taps.push(at);
        let keep = self.taps.len().saturating_sub(TAPS);
        self.taps.drain(..keep);
        let beats = self.taps.len().checked_sub(1).filter(|beats| *beats > 0)?;
        let beat = at.duration_since(self.taps[0]).as_secs_f64() / beats as f64;
        Some((60.0 / beat).round().clamp(20.0, 400.0))
    }

    /// One tap of the tempo, at this time. From the second tap of a run on, the tempo is that
    /// of the taps, to the nearest beat a minute. A tap long after the last starts a new run.
    pub fn tap(&mut self, at: Instant) {
        let Some(tempo) = self.tapped(at) else {
            self.status = "Tap again, on the beat, to set the tempo".into();
            return;
        };
        let name = self.doc.name.clone();
        self.drag("Tap tempo".into(), false, |e| {
            e.set_project(&name, tempo);
            Ok(())
        });
        self.status = format!("Tapped {tempo} beats a minute");
    }

    pub fn kinds(&self) -> &[&'static ModuleTable] {
        &self.kinds
    }

    /// The kinds of module that can be added by hand: all but the output of a group, which
    /// is made with its group, and the older versions of a module.
    pub fn kinds_to_add(&self) -> impl Iterator<Item = &&'static ModuleTable> {
        let offered = |kind: &str| kind != GROUP_OUT && self.is_newest(kind);
        self.kinds.iter().filter(move |kind| offered(kind.descriptor.id.as_str()))
    }

    pub fn descriptor(&self, kind: &str) -> Option<&'static Descriptor> {
        self.kinds.iter().map(|k| k.descriptor).find(|d| d.id.as_str() == kind)
    }

    fn table(&self, kind: &str) -> Option<&'static ModuleTable> {
        self.kinds.iter().copied().find(|k| k.descriptor.id.as_str() == kind)
    }

    /// The module takes notes, so the note keys can play it.
    pub fn takes_notes(&self, id: Id) -> bool {
        let table = self.doc.module(id).and_then(|module| self.table(&module.kind));
        table.is_some_and(|table| {
            table.listing.group == group::NOTE_MODULATOR
                || matches!(
                    MODULE_GROUPS[group_of(table)].0,
                    group::SYNTH | group::DRUMS | group::SAMPLE_BASED | group::SOURCE | group::VOICE | group::NOTES
                )
        })
    }

    /// The pattern editor lists the module: its kind has a use for patterns, or the module
    /// has a pattern. A visualizer says that it has no use for them.
    pub fn listed_for_patterns(&self, module: &noot_doc::Module) -> bool {
        let no_use = self.table(&module.kind).is_some_and(|table| table.listing.no_patterns != 0);
        !no_use || self.doc.patterns.iter().any(|pattern| pattern.module == module.id)
    }

    /// The module is a note effect: its note links carry the notes it sends out, and not
    /// the notes it is played.
    pub fn is_note_effect(&self, id: Id) -> bool {
        let table = self.doc.module(id).and_then(|module| self.table(&module.kind));
        table.is_some_and(|table| table.listing.group == group::NOTES)
    }

    /// What the note keys play now: in the pattern editor the module or the group of the
    /// track at the cursor, in the sample editor the module of the sample, and elsewhere the
    /// last module selected that takes notes, or the last group selected that has a part.
    pub fn keys_play(&self) -> Option<Id> {
        let on_pattern = self.pattern().map(|p| p.module).filter(|_| self.view.tab == Tab::Pattern);
        let of_sample = self.view.sample.as_ref().and_then(|view| view.place.module());
        let of_sample = of_sample.filter(|id| self.view.tab == Tab::Sample && self.takes_notes(*id));
        on_pattern.or(of_sample).or(self.view.played)
    }

    /// The module that the notes played by hand go to.
    pub fn played(&self) -> Option<&Arc<Module>> {
        self.doc.module(self.first_player(self.keys_play()?)?)
    }

    /// What the note keys play, by name: a group, if they play its part. Every name of a split.
    pub fn keys_play_name(&self) -> Option<String> {
        if self.plays_split() {
            return Some(self.doc.keyboard.iter().map(|zone| self.name_of(zone.plays)).collect::<Vec<_>>().join(" + "));
        }
        let id = self.keys_play()?;
        Some(self.name_of(self.doc.part_of(id).unwrap_or(id))).filter(|name| !name.is_empty())
    }

    /// The module that is played the notes of the part that this module or group plays: the
    /// first of those that play it. It passes them on to the others.
    pub fn first_player(&self, id: Id) -> Option<Id> {
        let Some(part) = self.doc.part_of(id) else { return Some(id) };
        noot_engine::parts(&self.doc).into_iter().find(|(of, _)| *of == part).map(|(_, players)| players[0])
    }

    /// True for a module that does not play patterns of its own: it plays the part of a
    /// group or of another module, or none. Those it has are kept, and are not shown.
    pub fn led(&self, id: Id) -> bool {
        self.doc.part_of(id) != Some(id)
    }

    /// A module, a group or a view of the controller editor, by name.
    pub fn name_of(&self, id: Id) -> String {
        let group = || self.doc.group(id).map(|group| group.name.clone());
        let view = || self.doc.desk(id).map(|view| view.name.clone());
        self.doc.module(id).map(|module| module.name.clone()).or_else(group).or_else(view).unwrap_or_default()
    }

    /// The note that plays the first slice of the sample in the editor, when the sample is
    /// in a beat slicer: the note after it plays the second, and so on.
    pub fn first_slice_note(&self) -> Option<i32> {
        let module = self.doc.module(self.view.sample.as_ref()?.place.module()?)?;
        (module.kind == SLICER).then(|| module.params[SLICER_FIRST_NOTE].round() as i32)
    }

    /// The slices of the sample in the editor that the keys held down now play. The keys
    /// play the slot that the "slot" setting of the slicer names.
    pub fn slices_played(&self) -> Vec<usize> {
        let (Some(view), Some(first)) = (&self.view.sample, self.first_slice_note()) else { return Vec::new() };
        let Place::Slot { module, slot } = view.place else { return Vec::new() };
        let plays = self.doc.module(module).and_then(|module| module.params.get(SLICER_SLOT));
        if plays.map_or(0, |slot| *slot as usize) != slot {
            return Vec::new();
        }
        let Some(played) = self.first_player(module) else { return Vec::new() };
        self.live.held(played).into_iter().filter_map(|step| usize::try_from(step - first).ok()).collect()
    }

    /// The effects that can go in the effect column of the pattern in the editor: the ones
    /// that work with every module, then the ones that the modules that play it add. A module
    /// that is played through a note link is sent the effects too.
    pub fn effects(&self) -> Vec<(char, &'static str, &'static str)> {
        let mut effects: Vec<_> = effects_of_the_program().collect();
        let players = self.pattern().into_iter().flat_map(|pattern| self.doc.players(pattern.module));
        let mut played: Vec<Id> = players.map(|module| module.id).collect();
        let mut at = 0;
        while let Some(&from) = played.get(at) {
            let links = self.doc.links.iter().filter(|link| link.kind == LinkKind::Note && link.from == from);
            let further: Vec<Id> = links.map(|link| link.to).collect();
            further.into_iter().for_each(|to| {
                if !played.contains(&to) {
                    played.push(to)
                }
            });
            at += 1;
        }
        let tables = played.iter().filter_map(|id| self.table(&self.doc.module(*id)?.kind));
        for effect in tables.flat_map(|table| table.listing.effects.as_slice()) {
            if let Some(letter) = char::from_u32(effect.letter)
                && !effects.iter().any(|(_, name, _)| *name == effect.name.as_str())
            {
                effects.push((letter, effect.name.as_str(), effect.about.as_str()));
            }
        }
        effects
    }

    /// The cursor is on the effect column of a track of notes.
    pub fn on_an_effect(&self) -> bool {
        pattern::effect_place(self.view.cursor.part).is_some()
            && self.column_at_cursor().is_none()
            && !self.draws_lines()
    }

    /// The id and name of each sound card output. Looked up when the settings are shown.
    pub fn devices(&self) -> &[(String, String)] {
        &self.devices
    }

    pub fn audio_state(&self) -> AudioState {
        self.audio.state()
    }

    /// Why there is no sound, when the sound card could not be started.
    pub fn audio_error(&self) -> Option<&str> {
        self.audio_error.as_deref()
    }

    pub fn playing(&self) -> bool {
        self.playing
    }

    /// Where the song has got to.
    pub fn position(&self) -> Tick {
        self.telemetry.position.load(Relaxed)
    }

    pub fn telemetry(&self) -> &Telemetry {
        &self.telemetry
    }

    ///
    /// That of a group is worked out from those of the modules whose sound leaves it.
    pub fn meter(&self, module: Id) -> Meter {
        if self.doc.group(module).is_some() {
            let sides = noot_engine::leaves(&self.doc, module, |id| self.meter(id).sides);
            let load = self.doc.members(module).map(|m| self.meter(m.id).load).sum();
            return Meter { peak: sides[0].max(sides[1]), sides, load };
        }
        self.meters.get(&module).copied().unwrap_or_default()
    }

    /// The ready-made parts of the full view of a kind of module.
    pub fn view_parts(&self, kind: &str) -> &'static [Part] {
        self.table(kind).map_or(&[], |table| table.parts.as_slice())
    }

    /// The switch that a setting waits for: the setting is in the group of that switch, and it
    /// does nothing while the switch is at "off". None while the switch is on, and for a
    /// setting that is in no such group.
    pub fn waits_for(&self, module: Id, param: usize) -> Option<&'static str> {
        let module = self.doc.module(module)?;
        let params = self.descriptor(&module.kind)?.params.as_slice();
        let in_group = |part: &&Part| part.kind == part::GROUP && part.params.as_slice().contains(&(param as u32));
        let group = self.view_parts(&module.kind).iter().find(in_group)?;
        let switch = *group.params.as_slice().first()? as usize;
        let about = params.get(switch)?;
        let at = module.params.get(switch).copied().unwrap_or(about.default).round() as usize;
        let off = about.labels.as_slice().get(at).is_some_and(|label| label.as_str() == "off");
        (switch != param && about.name.as_str() == group.name.as_str() && off).then_some(about.name.as_str())
    }

    /// What a meter among the parts of a module reads: the one numbered `meter` of them. It
    /// falls back slowly, so that a short peak can be seen.
    pub fn reading(&self, module: Id, meter: usize) -> f32 {
        self.readings.get(&(module, meter)).copied().unwrap_or(0.0)
    }

    /// The output of a module whose wave is drawn, over the last moments: the lowest and the
    /// highest it was in each, the newest last.
    pub fn wave(&self, module: Id) -> &[[f32; 2]] {
        self.waves.get(&module).map_or(&[], |wave| wave)
    }

    /// Where the fader of a module stands, in dB. The fader of an output is its own volume
    /// setting, so that there is one volume on the way out and not two.
    pub fn fader(&self, module: &noot_doc::Module) -> f32 {
        if module.kind == OUT { module.params[0] } else { module.volume }
    }

    /// The meters of what the sound card is sent.
    pub fn heard(&self) -> &Analysis {
        &self.analysis
    }

    /// The modules in the order of their strips in the mixer view: from left to right as they
    /// stand in the graph, with the outputs last.
    pub fn strips(&self) -> Vec<Id> {
        // The output of a group has no strip: the group has one.
        let mut modules: Vec<&Arc<noot_doc::Module>> =
            self.doc.modules.iter().filter(|m| m.kind != GROUP_OUT).collect();
        modules.sort_by(|a, b| {
            (a.kind == OUT, a.pos[0], a.pos[1]).partial_cmp(&(b.kind == OUT, b.pos[0], b.pos[1])).unwrap()
        });
        let mut strips: Vec<Id> = modules.into_iter().map(|module| module.id).collect();
        // A group is beside the last of the modules in it, the outer one of two after the inner.
        let mut groups: Vec<&noot_doc::Group> = self.doc.groups.iter().collect();
        groups.sort_by_key(|group| std::cmp::Reverse(self.doc.groups_of(group.id).len()));
        for group in groups {
            let inside = |id: &Id| self.doc.groups_of(*id).contains(&group.id);
            if let Some(last) = strips.iter().rposition(inside) {
                strips.insert(last + 1, group.id);
            }
        }
        strips
    }

    /// True for a module that was turned off because it failed.
    pub fn failed(&self, module: Id) -> bool {
        self.engine.failed(module)
    }

    /// True while a sample a module asks for has not been loaded.
    pub fn loading(&self) -> bool {
        self.running > 0
    }

    /// True while the gate of a link is shut, so that nothing gets through it.
    pub fn gate_shut(&self, link: Id) -> bool {
        self.engine.shut(link)
    }

    /// How late the sound reaches the sound card because of modules that are late, in
    /// milliseconds, with every way there lined up. None where no module is late.
    pub fn latency_made_up(&self) -> Option<f32> {
        let frames = self.engine.made_up();
        (frames > 0).then(|| frames as f32 * 1000.0 / self.settings.audio.rate as f32)
    }

    /// What undo and redo would do next.
    pub fn undo_label(&self) -> Option<&str> {
        self.history.done.last().map(|step| step.label.as_str())
    }

    pub fn redo_label(&self) -> Option<&str> {
        self.history.undone.last().map(|step| step.label.as_str())
    }

    /// The commands that work where the user is now, the most particular first.
    pub fn commands(&self) -> impl Iterator<Item = &'static Command> {
        let here = match self.view.tab {
            Tab::Sample => vec![Context::Sample, Context::Anywhere],
            // On the page with the notes of a recording, Delete must not take the module away.
            Tab::Modules if self.view.voice.is_some() && !self.view.mixer => vec![Context::Anywhere],
            Tab::Modules if self.view.mixer => vec![Context::Mixer, Context::Modules, Context::Anywhere],
            Tab::Modules => vec![Context::Modules, Context::Anywhere],
            // There is no cursor and there are no cells where lines are drawn.
            Tab::Pattern if self.draws_lines() => vec![Context::Anywhere],
            Tab::Pattern if self.view.cursor.part == 0 => {
                vec![Context::NoteColumn, Context::Pattern, Context::Anywhere]
            }
            Tab::Pattern => vec![Context::Pattern, Context::Anywhere],
            Tab::Song if self.view.launcher => vec![Context::Launcher, Context::Anywhere],
            Tab::Song => vec![Context::Song, Context::Anywhere],
            Tab::Controllers => vec![Context::Controllers, Context::Anywhere],
            Tab::Letters | Tab::Settings => vec![Context::Anywhere],
        };
        here.into_iter().flat_map(|context| COMMANDS.iter().filter(move |c| c.context == context))
    }

    /// Runs the command that has this key here, if there is one. Keys are written "Ctrl+Shift+Z".
    pub fn key(&mut self, key: &str) -> bool {
        let Some(command) = self.commands().find(|c| self.key_of(c) == key) else { return false };
        self.run(command.action.clone());
        true
    }

    /// Call often: it takes in what background work has finished, and keeps the engine,
    /// the meters and the autosave up to date.
    pub fn tick(&mut self) {
        while let Ok(done) = self.jobs.try_recv() {
            self.running -= 1;
            self.finish(done);
        }
        self.engine.collect();
        self.follow_plugins();
        if self.behind {
            self.sync();
            self.send_launches();
        }
        self.list_instruments();
        if self.engine.previewing().is_none() {
            self.audition = None;
        }
        // The song stops by itself when it reaches its end.
        if self.playing && self.telemetry.song_ends.load(Relaxed) != self.song_ends {
            self.playing = self.telemetry.playing.load(Relaxed);
        }
        self.follow_clock();
        self.heard.clear();
        self.engine.heard(&mut self.heard);
        self.analysis.take(&self.heard);
        for module in &self.doc.modules {
            let meter = self.meters.entry(module.id).or_default();
            let sides = self.engine.peaks(module.id);
            meter.sides = [0, 1].map(|side| sides[side].max(meter.sides[side] * 0.85));
            meter.peak = meter.sides[0].max(meter.sides[1]);
            meter.load = self.engine.load(module.id).max(meter.load * 0.95);
            let kind = self.kinds.iter().find(|kind| kind.descriptor.id.as_str() == module.kind);
            let parts = kind.map_or(&[][..], |kind| kind.parts.as_slice());
            let parts = parts.iter().flat_map(|part| std::iter::repeat_n(part, part.readings()));
            for (meter, part) in parts.enumerate() {
                let shown = self.readings.entry((module.id, meter)).or_default();
                let read = self.engine.read(module.id, meter);
                // A meter falls back slowly. The others are shown as they are.
                *shown = if part.kind == part::METER { read.max(*shown * 0.85) } else { read };
            }
            if let Some(swing) = self.engine.swing(module.id) {
                let wave = self.waves.entry(module.id).or_default();
                if wave.len() == WAVE_KEPT {
                    wave.remove(0);
                }
                wave.push(swing);
            }
        }
        self.follow_pictures();
        self.follow_hardware();
        self.follow_controllers();
        self.follow_values();
        self.as_played(Self::follow_recording);
        let played = self.engine.played();
        if let Some(performance) = &mut self.performance {
            performance.hear(&played);
        }
        self.remember_notes(&played);
        self.record_notes(played);
        self.follow_sound();
        self.follow_loops();
        self.follow_launcher();
        self.follow_cue();
        if self.changes != self.autosaved && self.last_autosave.elapsed() >= self.autosave_every {
            self.autosave();
        }
    }

    /// Waits for background work to finish. For tests and for rendering.
    pub fn wait(&mut self) {
        // A recording that is going on has its thread, and is over when the user says so.
        while self.running > self.sound_take.is_some() as usize {
            // A job may be waiting for this thread to do something with a plugin.
            noot_plugins::idle();
            match self.jobs.recv_timeout(Duration::from_millis(2)) {
                Ok(done) => {
                    self.running -= 1;
                    self.finish(done);
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => unreachable!("the app has a sender of its own"),
            }
        }
    }

    pub fn run(&mut self, action: Action) {
        use Action::*;
        match action {
            action if self.kept_out_by_the_lock(&action) => self.say_locked(),
            NudgeTempo(_) | Panic | ToggleLock | SetLive(_) => self.live_action(action),
            RecordsSoundOf(_) | RecordToFile | RecordToSlot { .. } | MeasureDelay | SetPunch(_) => {
                self.sound_action(action)
            }
            AsPlayed(action) => self.as_played(|app| app.run(*action)),
            PressLoop { .. } | UseTake { .. } | TakeToPlayer { .. } => self.loop_action(action),
            TogglePlay if self.playing => self.run(Stop),
            TogglePlay | Play => self.play(0),
            PlayFromCursor if self.view.song_mode => self.play(self.view.song_cursor),
            PlayFromCursor => {
                let from = self.pattern().map_or(0, |p| p.row_start(self.view.cursor.row));
                self.play(from);
            }
            Stop => {
                // What was launched until now belongs to the performance.
                self.follow_launcher();
                self.engine.stop();
                self.stopped();
            }
            Record => self.press_record(false),
            RecordFromStart => self.press_record(true),
            Capture => self.as_played(Self::capture),
            PatternOfClip { module, slot } => self.pattern_of_clip(module, slot),
            PatternOfVoice(module) => self.pattern_of_voice(module),
            FillFromVoice => self.fill_from_voice(),
            EditVoice(module) => self.open_voice(module),
            CloseVoice => self.view.voice = None,
            ShowInVoice { from, to } => self.show_in_voice(from, to),
            SelectVoiceNote(note) => {
                if let Some(view) = &mut self.view.voice {
                    view.note = note;
                }
            }
            KeepOfNote { which, share } => self.keep_of_note(which, share),
            CutNote => self.cut_note(false),
            JoinNote => self.cut_note(true),
            MarkPlace => self.mark_place(),
            MovePlace { place, to, done } => self.move_place(place, to, done),
            RemovePlace(place) => self.remove_place(place),
            PutNoteOn { note, pitch, done } => self.put_note_on(note, pitch, done),
            MoveNoteEnd { note, which, to, done } => self.move_note_end(note, which, to, done),
            SilenceNote(note) => self.silence_note(note),
            PutNoteBack(note) => self.put_back(Some(note)),
            PutAllBack => self.put_back(None),
            SetNoteRecording(how) => {
                self.settings.recording = NoteRecording { snap_ms: how.snap_ms.min(250), ..how };
                self.save_settings();
            }
            SetTempo { tempo, done } => {
                let (name, tempo) = (self.doc.name.clone(), tempo.clamp(20.0, 400.0));
                self.drag("Change tempo".into(), done, |e| {
                    e.set_project(&name, tempo);
                    Ok(())
                });
            }
            TapTempo => self.tap(Instant::now()),
            SetFill(fill) => {
                self.fill = fill;
                self.engine.set_fill(fill);
            }
            ToggleMetronome => {
                self.metronome = !self.metronome;
                self.status = format!("The metronome is {}", if self.metronome { "on" } else { "off" });
            }
            Undo => {
                // What is tapped or dragged next is a step of its own.
                (self.dragging, self.taps) = (None, Vec::new());
                let label = self.undo_label().map(String::from);
                match self.history.undo(&self.doc) {
                    Some(doc) => {
                        self.steps_changed_from(self.history.done.len());
                        self.replace(doc, format!("Undid: {}", label.unwrap_or_default()));
                    }
                    None => self.status = "Nothing to undo".into(),
                }
            }
            Redo => {
                let label = self.redo_label().map(String::from);
                match self.history.redo(&self.doc) {
                    Some(doc) => {
                        self.steps_changed_from(self.history.done.len() - 1);
                        self.replace(doc, format!("Redid: {}", label.unwrap_or_default()));
                    }
                    None => self.status = "Nothing to redo".into(),
                }
            }

            CreateProject { .. } | Open(_) | Quit | Recover(_) if self.dirty() => self.ask_to_discard(action),
            Discard(action) => {
                // The changes are given up only if the action goes through: a file that is
                // then refused leaves the project open, with its changes still to save.
                let (saved, session) = (self.saved, self.session);
                self.saved = self.changes;
                self.dialog = None;
                self.run(*action);
                if self.session == session && !self.quit {
                    self.saved = saved;
                }
            }
            New | CloseStart | ChooseTemplate(_) | CreateProject { .. } | SetStartAtLaunch(_) => {
                self.start_action(action)
            }
            ShowHistory(_)
            | GoToStep(_)
            | TakeSnapshot(_)
            | SelectSnapshot(_)
            | RenameSnapshot { .. }
            | GoToSnapshot(_)
            | DeleteSnapshot { .. }
            | KeepSnapshot { .. }
            | DropHistory { .. }
            | SetCopySnapshots(_)
            | SaveCopy(_) => self.history_action(action),
            Open(path) => self.open(path),
            Recover(side) => self.recover(side),
            Save => match self.file.clone() {
                Some(file) => self.save(file),
                None => self.run(Browse(Purpose::SaveAs)),
            },
            SaveAs(path) => {
                self.dialog = None;
                self.save(path);
            }
            SaveBench { path, keep } => self.save_bench(path, keep),
            Quit => {
                // A copy from an earlier session that was offered and not recovered ("Not now")
                // stays, and is offered again: only this session's own copy is cleared.
                if self.autosaved > 0 {
                    let _ = std::fs::remove_file(self.side_file());
                }
                self.clear_bench_files();
                self.quit = true;
            }
            CloseDialog => self.dialog = None,
            About => {
                let text = format!(
                    "Version {}\n\nA modular music studio with a tracker at its heart.\n\nUntil version 1.0.0, a \
                     module can change from one version to the next. A song that was made with an older version \
                     can then sound different.\n\nThe licence is Apache 2.0.",
                    self.version
                );
                self.dialog = Some(Dialog::message("About noot".into(), text));
            }
            Browse(purpose) => self.browse(purpose),
            PickerGo(folder) => self.show_folder(folder),
            PickerChoose(path) => self.choose(path),
            LoaderChoose(_) | LoaderStep(_) | LoaderEnter | LoaderPlay | LoaderNote(_) | LoaderNoteOff => {
                self.loader_action(action)
            }
            ToggleBookmark | SetPlayWhenChosen(_) => self.loader_action(action),
            ShowRender => self.show_render(),
            CloseRender => self.render.open = false,
            SetRender(options) => self.set_render(*options),
            Render => self.start_render(false),
            RenderToSlot => self.start_render(true),
            StopRender => self.stop_render(),
            ClosePicker => self.close_picker(),

            ShowTab(tab) => {
                // The key of the module editor, pressed again, goes between its two views.
                if tab == Tab::Modules && self.view.tab == Tab::Modules {
                    self.view.mixer = !self.view.mixer;
                }
                self.view.tab = tab;
                // What the sample editor plays stops when the editor is left.
                if tab != Tab::Sample && matches!(self.audition, Some(Audition::Editor(_))) {
                    self.stop_audition();
                }
                // Performance mode is a way of showing the controller editor.
                self.view.performing &= tab == Tab::Controllers;
                // Play plays what is on the screen: the song, or the pattern.
                match tab {
                    Tab::Pattern => {
                        self.view.song_mode = false;
                        self.find_a_pattern();
                    }
                    Tab::Song => self.view.song_mode = true,
                    Tab::Settings => {
                        (self.devices, self.inputs) = (self.audio.devices(), self.audio.inputs());
                        self.listen_to_midi();
                        self.send_to_midi();
                        self.find_setups();
                    }
                    Tab::Modules | Tab::Controllers | Tab::Letters | Tab::Sample => {}
                }
            }
            SetDark(dark) => {
                self.settings.dark = dark;
                self.save_settings();
            }
            SetKey { .. }
            | ResetKeys
            | ShowSearch(_)
            | ShowHelpPage(_)
            | HelpForSelected
            | SetHelp(_)
            | CycleHelp
            | SetTooltips(_)
            | SetHeavierText(_)
            | SetScale(_)
            | ToggleFullScreen => self.keys_action(action),
            RescanModules => self.module_files_action(action),
            FindSettings(like) => self.view.settings_like = like,
            RescanPlugins
            | AddPluginFolder(_)
            | RemovePluginFolder(_)
            | SetWine { .. }
            | BlockPlugins { .. }
            | PluginWindow(_)
            | DockPluginWindow(_)
            | StartPlugin(_)
            | PluginApart(_) => self.plugin_action(action),
            SetAudio(audio) => {
                // How late a sound comes in is of one way out and one way in.
                let was = &self.settings.audio;
                let same = AudioSettings { round_trip: was.round_trip, cores: was.cores, ..audio.clone() } == *was;
                let round_trip = audio.round_trip.filter(|_| same);
                self.settings.audio = AudioSettings { round_trip, ..audio };
                self.save_settings();
                self.start_sound_again();
                self.status = match &self.audio_error {
                    Some(error) => format!("No sound: {error}"),
                    None => "The sound card was started again".into(),
                };
            }
            SetSamplesBeside(beside) => {
                let label = if beside { "Keep samples beside the project" } else { "Keep samples in the project file" };
                self.edit(label, |e| e.apply(noot_doc::Op::SetSamplesBeside(beside)));
            }
            ToggleFullView => self.view.full_view = !self.view.full_view,
            OpenFullView(id) => {
                self.run(Select(Selected::Module(id)));
                self.view.full_view = true;
            }
            ShowMixer(mixer) => self.view.mixer = mixer,
            SetModuleVolume { id, volume, done } => {
                if self.doc.module(id).is_some_and(|module| module.kind == OUT) {
                    return self.set_param(id, 0, volume, done);
                }
                let volume = within(&MODULE_VOLUME, volume);
                if self.doc.group(id).is_some() {
                    return self
                        .drag("Change group volume".into(), done, |e| e.change_group(id, |g| g.volume = volume));
                }
                self.drag("Change module volume".into(), done, |e| e.change_module(id, |m| m.volume = volume));
            }
            SetModulePan { id, pan, done } => {
                let pan = within(&LINK_PAN, pan);
                if self.doc.group(id).is_some() {
                    return self.drag("Change group pan".into(), done, |e| e.change_group(id, |g| g.pan = pan));
                }
                self.drag("Change module pan".into(), done, |e| e.change_module(id, |m| m.pan = pan));
            }
            SelectStrip(by) => {
                let strips = self.strips();
                let (Selected::Module(id) | Selected::Group(id)) = self.view.selected else { return };
                let Some(at) = strips.iter().position(|strip| *strip == id) else { return };
                let next = strips[(at as i32 + by).clamp(0, strips.len() as i32 - 1) as usize];
                self.view.selected = match self.doc.group(next) {
                    Some(_) => Selected::Group(next),
                    None => Selected::Module(next),
                };
            }
            NudgeVolume(by) => {
                let (Selected::Module(id) | Selected::Group(id)) = self.view.selected else { return };
                let of_module = self.doc.module(id).map(|module| self.fader(module));
                let Some(volume) = of_module.or(self.doc.group(id).map(|group| group.volume)) else { return };
                let volume = volume + by;
                self.run(SetModuleVolume { id, volume, done: true });
            }
            ResetMeters => self.analysis.reset(),
            ShowAdd(adding) => (self.view.adding, self.view.add_page) = (adding, 0),
            TurnAddPage(by) => {
                let pages = ADD_PAGES.len() as i32;
                let page = if self.view.adding { (self.view.add_page as i32 + by).rem_euclid(pages) } else { 0 };
                (self.view.adding, self.view.add_page) = (true, page as usize);
            }
            ToggleFollow => self.view.follow = !self.view.follow,
            ChangeOctave(by) => self.view.octave = (self.view.octave + by).clamp(0, 8),
            ChangeEditStep(by) => self.view.edit_step = (self.view.edit_step as i32 + by).clamp(0, 16) as u32,

            AddModule { kind, pos } => {
                self.add_module(&kind, pos, None);
                if let Selected::Module(id) = self.view.selected
                    && kind == noot_engine::IN
                {
                    self.input_was_added(id);
                }
            }
            ShowVersions(of) => self.view.versions = of,
            UseVersion { id, kind } => self.use_version(id, &kind),
            Select(selected) => {
                self.view.selected = selected;
                self.view.also.clear();
            }
            MoveModule { id, pos, done } => {
                let label = format!("Move {}", self.module_name(id));
                self.drag(label, done, |e| e.change_module(id, |m| m.pos = pos));
            }
            SizeModule { id, size, done } => {
                let size =
                    [size[0].clamp(BOX_SIZES[0][0], BOX_SIZES[1][0]), size[1].clamp(BOX_SIZES[0][1], BOX_SIZES[1][1])];
                let label = format!("Change the size of {}", self.module_name(id));
                self.drag(label, done, |e| e.change_module(id, |m| m.size = size));
            }
            RenameModule { id, name } => {
                let label = format!("Rename {} to {name}", self.module_name(id));
                self.edit(&label, |e| e.change_module(id, |m| m.name = name));
            }
            SetWords { module, slot, text, done } => self.set_words(module, slot, text, done),
            SetLyrics { module, text } => self.set_lyrics(module, &text),
            SingByNote { module, slot, on } => self.sing_by_note(module, slot, on),
            SingAllByNote { module, on } => self.sing_all_by_note(module, on),
            RecordInto { module, into } => self.record_into(module, into),
            SelectSlot(slot) => self.view.slot = slot,
            SingSlot { module, track, slot } => self.sing_slot(module, track, slot),
            SayAs { word, sounds } => self.say_as(&word, &sounds),
            RecolourModule { id, colour } => {
                let label = format!("Recolour {}", self.module_name(id));
                self.edit(&label, |e| e.change_module(id, |m| m.colour = colour));
            }
            Randomise(id) => self.randomise(id),
            SetParam { module, param, value, done } => self.set_param(module, param, value, done),
            SetParams { module, sets, done } => self.set_params(module, sets, done),
            HoldInBeats { module, param, on } => self.hold_in_beats(module, param, on),
            SetBeats { module, param, beats, done } => {
                let Some(m) = self.doc.module(module).filter(|m| m.beats.contains_key(&param)) else { return };
                let name = self.descriptor(&m.kind).map_or("", |d| d.params.as_slice()[param].name.as_str());
                let (label, beats) = (format!("Change {} {name}", m.name), LENGTHS[nearest_length(beats)].0);
                self.drag(label, done, |e| {
                    e.change_module(module, |m| {
                        m.beats.insert(param, beats);
                    })
                });
            }
            ToggleSmall { module, param } => {
                self.edit("Change the small view", |e| {
                    e.change_module(module, |m| match m.small.iter().position(|p| *p == param) {
                        Some(at) => drop(m.small.remove(at)),
                        None => m.small.push(param),
                    })
                });
            }
            Toggle(id, flag) => self.toggle(id, flag),
            Freeze(id) => self.toggle_freeze(id),
            ImportMidi(path) => self.import_midi(&path),
            ExportMidi(path) => self.export_midi(path),
            FreezeSelected => match self.view.selected {
                Selected::Module(id) => self.toggle_freeze(id),
                _ => self.status = "Select a module first".into(),
            },
            ToggleSelected(flag) => match self.view.selected {
                // In the pattern editor it is the module of the track at the cursor.
                _ if self.view.tab == Tab::Pattern => {
                    if let Some(part) = self.pattern().map(|p| p.module) {
                        self.toggle(part, flag);
                    }
                }
                Selected::Module(id) | Selected::Group(id) => self.toggle(id, flag),
                Selected::Link(id) if flag == Flag::Mute => {
                    let muted = self.doc.link(id).is_some_and(|link| !link.muted);
                    self.run(MuteLink { id, muted });
                }
                _ => {}
            },
            DeleteSelected => match self.view.selected {
                Selected::Module(id) => {
                    let label = format!("Delete {}", self.module_name(id));
                    self.edit(&label, |e| e.remove_module(id));
                }
                Selected::Group(id) => self.delete_group(id),
                Selected::Link(id) => drop(self.edit("Delete link", |e| e.remove_link(id))),
                Selected::Block(id) => {
                    let all = self.partners(id);
                    self.edit("Delete block", |e| all.into_iter().try_for_each(|id| e.remove_block(id)));
                }
                Selected::Marker(id) => drop(self.edit("Delete marker", |e| e.remove_marker(id))),
                Selected::Change(id) => drop(self.edit("Delete a change", |e| e.remove_change(id))),
                Selected::Chord(id) => drop(self.edit("Delete chord", |e| e.remove_chord(id))),
                Selected::KeyChange(id) => drop(self.edit("Delete a change of key", |e| e.remove_key_change(id))),
                Selected::Controller(id) => self.delete_controller(id),
                Selected::Nothing => {}
            },
            AddLink { from, to } => self.add_link((from, 0), to, 0),
            AddLinkTo { from, to, input } => self.add_link((from, 0), to, input),
            AddLinkFrom { from, output, to, input } => self.add_link((from, output), to, input),
            AddNoteLink { from, to } => self.add_note_link(from, to),
            AddControl { from, to, param } => self.add_control(from, to, param),
            AddLfoFor { module, param } => self.add_lfo_for(module, param),
            AddArpeggiatorFor { module } => self.add_arpeggiator_for(module),
            SetControl { id, control, done } => {
                let Some((link, _, _, about)) = self.control(id) else { return };
                let control = Control {
                    min: within(about, control.min),
                    max: within(about, control.max),
                    multiplier: within(&CONTROL_MULTIPLIER, control.multiplier),
                    curve: control.curve,
                };
                let label = format!("Change how {} moves {}", self.module_name(link.from), self.module_name(link.to));
                self.drag(label, done, |e| e.change_link(id, |link| link.control = Some(control)));
            }
            SetLinkVolume { id, volume, done } => {
                let volume = volume.clamp(noot_doc::SILENT, 6.0);
                self.drag("Change link volume".into(), done, |e| e.set_link_volume(id, volume));
            }
            SetLinkPan { id, pan, done } => {
                let pan = within(&LINK_PAN, pan);
                self.drag("Change link pan".into(), done, |e| e.change_link(id, |link| link.pan = pan));
            }
            MuteLink { id, muted } => {
                let label = if muted { "Mute link" } else { "Mute link off" };
                self.edit(label, |e| e.change_link(id, |link| link.muted = muted));
            }
            SetLinkGate { id, gate, done } => {
                let Some(link) = self.doc.link(id) else { return };
                let gate = gate.map(|gate| Gate {
                    level: within(&LINK_GATE_LEVEL, gate.level),
                    release: within(&LINK_GATE_RELEASE, gate.release),
                });
                let label = match (link.gate, gate) {
                    (None, Some(_)) => "Switch link gate on",
                    (Some(_), None) => "Switch link gate off",
                    _ => "Change link gate",
                };
                self.drag(label.into(), done, |e| e.change_link(id, |link| link.gate = gate));
            }
            SetLinkDynamics { id, dynamics, done } => {
                let Some(link) = self.doc.link(id) else { return };
                let dynamics = dynamics.map(|dynamics| match dynamics {
                    Dynamics::Limiter { ceiling } => Dynamics::Limiter { ceiling: within(&LINK_CEILING, ceiling) },
                    Dynamics::Compressor { threshold, ratio, makeup } => Dynamics::Compressor {
                        threshold: within(&LINK_THRESHOLD, threshold),
                        ratio: within(&LINK_RATIO, ratio),
                        makeup: within(&LINK_MAKEUP, makeup),
                    },
                });
                let word = |dynamics: &Dynamics| match dynamics {
                    Dynamics::Limiter { .. } => "limiter",
                    Dynamics::Compressor { .. } => "compressor",
                };
                let label = match (&link.dynamics, &dynamics) {
                    (Some(was), None) => format!("Switch link {} off", word(was)),
                    (Some(was), Some(now)) if word(was) == word(now) => format!("Change link {}", word(now)),
                    (_, Some(now)) => format!("Switch link {} on", word(now)),
                    (None, None) => return,
                };
                self.drag(label, done, |e| e.change_link(id, |link| link.dynamics = dynamics));
            }
            LoadSample { module, slot, path } => self.load_sample(module, slot, path),
            ChooseInstrument { module, instrument } => self.choose_instrument(module, instrument),
            ClearSample { module, slot } => {
                let label = format!("Empty slot {} of {}", slot + 1, self.module_name(module));
                self.edit(&label, |e| e.change_module(module, |m| m.samples[slot] = None));
            }
            EditSample { module, slot } => self.open_sample(module, slot),
            ShowSample(place) => self.show_sample(place),
            LoadToBench(path) => self.load_to_bench(path),
            TakeOffBench(id) => self.take_off_bench(id),
            KeepOnBench { id, keep } => self.keep_on_bench(id, keep),
            SelectInSample { from, to } => self.select_in_sample(from, to),
            SetSampleSnap(snap) => {
                if let Some(view) = &mut self.view.sample {
                    view.snap = snap;
                }
                self.find_hits_to_snap_to();
            }
            HoldSampleSnap(held) => {
                if let Some(view) = &mut self.view.sample {
                    view.snap_held = held;
                }
            }
            SetSampleTempo { tempo, done } => self.set_sample_tempo(tempo, done),
            ScaleSampleTempo { double } => self.scale_sample_tempo(double),
            TapSampleTempo => self.tap_sample_tempo(Instant::now()),
            SampleTempoFromBars(bars) => self.sample_tempo_from_bars(bars),
            SetSampleBarOne => self.set_sample_bar_one(),
            SetSampleBeats(beats) => self.set_sample_beats(beats),
            SongToSampleTempo => self.song_to_sample_tempo(),
            ShowStems(show) => self.show_stems(show),
            SetStemWay(way) => {
                if let Some(dialog) = &mut self.view.stems {
                    (dialog.way, dialog.ask) = (way, false);
                }
            }
            SetStemsLarge(large) => {
                if let Some(dialog) = &mut self.view.stems {
                    (dialog.large, dialog.ask) = (large, false);
                }
            }
            SetStemsWhole(whole) => {
                if let Some(dialog) = &mut self.view.stems {
                    dialog.whole = whole;
                }
            }
            MakeStems => self.make_stems(),
            StopStems => self.stop_stems(),
            LoadStemFile(path) => self.load_stem_file(path),
            TakeStemsOff(stem) => self.take_stems_off(stem),
            AskForModel(ask) => {
                if let Some(dialog) = &mut self.view.stems {
                    dialog.ask = ask;
                }
            }
            FetchModel => {
                self.run(AskForModel(false));
                self.fetch_model();
            }
            StopModelFetch => self.stop_model_fetch(),
            LoadModelFiles(path) => self.load_model_files(&path),
            SwitchLane { lane, switch } => self.switch_lane(lane, switch),
            SliceByGrid { every, bars } => self.slice_by_grid(every, bars),
            DetectBeats => self.detect_beats(true),
            StopDetect => self.stop_detect(),
            SetSampleGridSteady(steady) => self.set_sample_grid_steady(steady),
            MoveSampleBeat { beat, to, done } => self.move_sample_beat(beat, to, done),
            ShowInSample { from, to } => self.show_in_sample(from, to),
            ZoomSample { closer } => self.zoom_sample(closer),
            SetSampleCrossfade(ms) => {
                if let Some(view) = &mut self.view.sample {
                    view.crossfade = ms.clamp(1.0, 500.0);
                }
            }
            SetSampleLoop(on) => self.set_sample_loop(on),
            SetLoopBackAndForth(on) => self.set_loop_back_and_forth(on),
            AddSlice => self.add_slice(),
            RemoveSlice(slice) => self.remove_slice(slice),
            MoveSlice { slice, to, done } => self.move_slice(slice, to, done),
            SliceEvenly(slices) => self.slice_evenly(slices),
            FindSlices => self.find_slices(None),
            SetSliceSensitivity { sensitivity, done } => self.set_slice_sensitivity(sensitivity, done),
            ClearSlices => self.clear_slices(),
            ShowSend(show) => self.show_send(show),
            SetSend(sending) => self.set_send(sending),
            SendNow => self.send_now(),
            DropSelection { module, slot } => self.drop_selection(module, slot),
            SelectSlice { slice, how } => self.select_slice(slice, how),
            SetSampleFade(ms) => {
                if let Some(view) = &mut self.view.sample {
                    view.fade = ms.clamp(0.0, 5000.0);
                }
            }
            ResetSample => self.reset_sample(),
            Sample(edit) => self.edit_sample(edit),
            SaveSampleCopy(path) => {
                self.dialog = None;
                self.save_sample_copy(path);
            }
            ToggleBrowser => self.run(ShowBrowser(!self.browser.shown)),
            PlaySample | StopPreview | ShowBrowser(_) | SearchBrowser(_) | SetBrowserCategory(_) => {
                self.browser_action(action)
            }
            SetBrowserFavourites(_) | SetBrowserTag(_) | ChooseItem(_) | UseItem { .. } | SetFavourite { .. } => {
                self.browser_action(action)
            }
            SetTags { .. } | SetPreviewInTime(_) | SavePreset { .. } => self.browser_action(action),

            other => {
                if let Err(other) = self.song_action(other)
                    && let Err(other) = self.launch_action(other)
                    && let Err(other) = self.automation_action(other)
                    && let Err(other) = self.letter_action(other)
                    && let Err(other) = self.split_action(other)
                    && let Err(other) = self.cue_action(other)
                    && let Err(other) = self.chord_action(other)
                    && let Err(other) = self.progression_action(other)
                    && let Err(other) = self.saved_action(other)
                    && let Err(other) = self.follow_action(other)
                    && let Err(other) = self.variation_action(other)
                    && let Err(other) = self.group_action(other)
                    && let Err(other) = self.controller_action(other)
                    && let Err(other) = self.midi_action(other)
                    && let Err(pattern) = self.learn_action(other)
                {
                    self.pattern_action(pattern);
                }
            }
        }
        self.keep_view_in_step();
    }

    fn play(&mut self, from: Tick) {
        // From before 0 the patterns are counted in, in the bars of the pattern in the editor.
        let signature = self.pattern().map_or((4, 4), |p| p.time_signature);
        self.ready_to_record_sound();
        match self.view.song_mode {
            true if self.view.launcher => self.engine.play_launcher(from),
            true => self.engine.play_song(from),
            // The audience does not hear the count-in either.
            false if from < 0 && self.has_headphones() => {
                self.engine.play(from);
                self.cue.engine.play_counted(from, signature);
            }
            false if from < 0 => self.engine.play_counted(from, signature),
            false => self.engine.play(from),
        }
        self.started();
    }

    /// The engine plays from now on.
    fn started(&mut self) {
        self.playing_launcher = self.view.song_mode && self.view.launcher;
        self.lanes_now.clear();
        self.launches.clear();
        (self.playing, self.playing_song) = (true, self.view.song_mode);
        // The loudness of a song is of one playing of it.
        self.analysis.reset();
        self.song_ends = self.telemetry.song_ends.load(Relaxed);
    }

    /// Starts the sound card and an engine afresh, with the modules and the settings as they
    /// are now.
    fn start_sound_again(&mut self) {
        self.playing = false;
        let (engine, cue, error) = start_engine(&self.kinds, self.audio.as_mut(), &self.settings.audio, &self.live);
        (self.telemetry, self.engine, self.audio_error) = (engine.telemetry(), engine, error);
        self.cue = cue;
        // The new engine has not been told about the metronome, nor how notes are timed.
        self.counting = None;
        (self.follows, self.clock_turns) = (None, 0);
        self.engine.send_clock(self.settings.midi.send_clock);
        self.engine.set_even(self.settings.midi.even);
        self.set_up_live();
        self.set_up_sound_in();
        self.analysis = Analysis::new(self.settings.audio.rate);
        self.sync();
    }

    /// The engine has stopped.
    fn stopped(&mut self) {
        self.playing = false;
        self.follow_launcher();
        self.end_note_take();
    }

    fn module_name(&self, id: Id) -> String {
        self.doc.module(id).map_or(String::new(), |m| m.name.clone())
    }

    /// Makes a change to the document as one step to undo. False if it was refused,
    /// with the reason in the status line.
    fn edit(&mut self, label: &str, change: impl FnOnce(&mut Edit) -> Result<(), String>) -> bool {
        self.dragging = None;
        self.commit(label, false, change)
    }

    /// As `edit`, for a control that is being dragged: every change since the drag began
    /// becomes one step.
    fn drag(&mut self, label: String, done: bool, change: impl FnOnce(&mut Edit) -> Result<(), String>) {
        let going_on = self.dragging.as_deref() == Some(&label);
        self.commit(&label, going_on, change);
        self.dragging = (!done).then_some(label);
    }

    fn commit(&mut self, label: &str, merge: bool, change: impl FnOnce(&mut Edit) -> Result<(), String>) -> bool {
        if self.locked {
            self.say_locked();
            return false;
        }
        let mut edit = Edit::new(&self.doc);
        let refused = change(&mut edit).err();
        let (doc, mut step) = edit.finish(label);
        step.at = now();
        let refused = refused.or_else(|| self.changes_what_is_frozen(&doc));
        // The engine would refuse a loop of links. It is better not to let one into the project.
        if let Some(why) = refused.or_else(|| noot_engine::run_order(&doc).err()) {
            self.status = why;
            return false;
        }
        if step.ops.is_empty() {
            return true;
        }
        self.keep_snapshots_on_the_line();
        self.history.record(step, merge);
        // The newest step is new, or has had more added to it.
        self.steps_changed_from(self.history.done.len() - 1);
        self.replace(doc, label.into());
        self.changed.is_a_step = true;
        true
    }

    /// Notes that the history is no longer what the project file has, from this step on.
    fn steps_changed_from(&mut self, step: usize) {
        self.steps_in_file = self.steps_in_file.min(step);
        self.steps_being_written = self.steps_being_written.map(|written| written.min(step));
        self.step_sizes.truncate(step);
    }

    /// Takes a new document as the project, and has the engine play it.
    fn replace(&mut self, doc: Document, status: String) {
        self.doc = doc;
        self.status = status;
        self.changes += 1;
        self.changed = plugins::Changed { at: Instant::now(), is_a_step: false };
        self.sync();
    }

    fn sync(&mut self) {
        self.read_long_files();
        let (samples, recorded) = (&self.samples, self.with_recordings());
        match self.engine.update(recorded.as_ref().unwrap_or(&self.doc), &|hash| samples.get(hash).cloned()) {
            Ok(taken) => self.behind = !taken,
            Err(why) => (self.behind, self.status) = (false, why),
        }
        self.sync_cue();
    }

    /// After any change: nothing in the view may point at something that has gone, and the
    /// note keys play what the user is looking at.
    fn keep_view_in_step(&mut self) {
        let there = match self.view.selected {
            Selected::Module(id) => self.doc.module(id).is_some(),
            Selected::Group(id) => self.doc.group(id).is_some(),
            Selected::Link(id) => self.doc.link(id).is_some(),
            Selected::Block(id) => self.doc.block(id).is_some(),
            Selected::Marker(id) => self.doc.markers.iter().any(|m| m.id == id),
            Selected::Change(id) => self.doc.changes.iter().any(|c| c.id == id),
            Selected::Chord(id) => self.doc.chords.iter().any(|c| c.id == id),
            Selected::KeyChange(id) => self.doc.key_changes.iter().any(|c| c.id == id),
            Selected::Controller(id) => self.doc.controller(id).is_some(),
            Selected::Nothing => true,
        };
        if !there {
            self.view.selected = Selected::Nothing;
        }
        // The page with the notes closes with its module, and when its slot is emptied.
        let has_one = |view: &VoiceView| {
            self.doc.module(view.module).is_some_and(|module| module.samples.iter().any(Option::is_some))
        };
        if !self.view.voice.as_ref().is_some_and(has_one) {
            self.view.voice = None;
        }
        let doc = &self.doc;
        self.view.also.retain(|id| doc.module(*id).is_some() || doc.group(*id).is_some());
        if self.pattern().is_none() {
            self.view.pattern = None;
        }
        // A pattern of a module that plays the part of another is not played any more: the
        // editor shows a pattern of that part in its place.
        if let Some(shown) = self.pattern().filter(|pattern| self.led(pattern.module)) {
            let part = self.doc.part_of(shown.module);
            self.show_pattern(part.and_then(|part| self.doc.looped(part).or(self.doc.first_pattern(part))));
        }
        if let Some((rows, tracks, columns)) = self.pattern().map(|p| (p.rows, p.tracks.len(), p.value_columns())) {
            let cursor = &mut self.view.cursor;
            let last = (tracks + columns).saturating_sub(1);
            (cursor.row, cursor.track) = (cursor.row.min(rows - 1), cursor.track.min(last));
            // A column of values has two places for the cursor: its two digits.
            if cursor.track >= tracks {
                cursor.part = cursor.part.clamp(1, 2);
            }
            if let Some((row, track)) = &mut self.view.anchor {
                (*row, *track) = ((*row).min(rows - 1), (*track).min(last));
            }
        }
        self.keep_sample_view_in_step();
        self.keep_lanes_in_step();
        self.keep_bench_in_step();
        // An edit makes a new sound, whose hits are not known yet.
        self.find_hits_to_snap_to();
        if self.view.history.selected.is_some_and(|id| self.snapshot(id).is_none()) {
            self.view.history.selected = None;
        }
        self.sizes = if self.view.history.open { Some(self.measure()) } else { None };
        // While the patterns play, the metronome counts the bars of the pattern in the editor.
        // A recording of notes ends when the patterns stop, or another pattern is in the editor.
        let ended = |take: &record_notes::NoteTake| {
            !self.playing || self.playing_song || self.view.pattern != Some(take.pattern)
        };
        if self.note_take.as_ref().is_some_and(ended) {
            self.end_note_take();
        }
        let counting = self.metronome.then(|| self.pattern().map_or((4, 4), |p| p.time_signature));
        if counting != self.counting {
            // With headphones, the audience does not hear the click.
            let phones = self.has_headphones();
            self.engine.set_metronome(counting.filter(|_| !phones));
            self.cue.engine.set_metronome(counting.filter(|_| phones));
            self.counting = counting;
        }
        // The cursor is never in a column that is out of view.
        if pattern::column_of(self.view.cursor.part).is_some_and(|column| !self.columns()[column]) {
            self.view.cursor.part = 0;
        }
        // The note keys go on playing the last module selected that takes notes, while an
        // effect, a link or nothing is selected.
        if let Selected::Module(id) = self.view.selected
            && self.takes_notes(id)
        {
            self.view.played = Some(id);
        }
        if let Selected::Group(id) = self.view.selected
            && self.doc.players(id).next().is_some()
        {
            self.view.played = Some(id);
        }
        if self.view.played.is_some_and(|id| self.doc.module(id).is_none() && self.doc.group(id).is_none()) {
            self.view.played = None;
        }
        self.live.module.store(self.played().map_or(0, |module| module.id), Relaxed);
        *self.live.zones.lock().unwrap() = self.zones();
        *self.live.sings.lock().unwrap() = self.what_the_keys_sing();
        let typed = self.view.tab == Tab::Pattern
            && !self.recording_notes()
            && !self.draws_lines()
            && (self.view.cursor.part != 0 || self.column_at_cursor().is_some());
        self.live.typed.store(typed, Relaxed);
        self.view.effects &= self.view.tab == Tab::Pattern && self.on_an_effect();
        self.live.octave.store(self.view.octave, Relaxed);
    }

    /// Adds a module. With `rendered`, it starts with that render in its first sample slot.
    fn add_module(&mut self, kind: &str, pos: [f32; 2], rendered: Option<SampleRef>) {
        let said = rendered.as_ref().map(|sample| sample.name.clone());
        let label = |name: &str| match &said {
            Some(sample) => format!("Render {sample} into {name}"),
            None => format!("Add {name}"),
        };
        self.add_filled(kind, pos, label, |m| {
            if let Some(slot) = m.samples.first_mut() {
                *slot = rendered;
            }
        });
    }

    /// Adds a module of a kind and selects it. `fill` changes it in the same step, and
    /// `label` makes the name of the step from the name of the module. Returns its id.
    pub(crate) fn add_filled(
        &mut self,
        kind: &str,
        pos: [f32; 2],
        label: impl Fn(&str) -> String,
        fill: impl FnOnce(&mut noot_doc::Module),
    ) -> Option<Id> {
        let Some(d) = self.descriptor(kind) else {
            self.status = format!("there is no module of the kind {kind}");
            return None;
        };
        if kind == GROUP_OUT {
            self.status = "A group gets its output when it is made: select modules and group them".into();
            return None;
        }
        let params = d.params.as_slice();
        let name = self.free_name(d);
        let (small, in_beats) = (small_view(d), held_in_beats(d));
        // A module that sings starts with every slot sung a syllable for each note.
        let slots = self.table(kind).map_or(0, |table| noot_module_api::text_slots(table.parts.as_slice()));
        let mut id = 0;
        self.edit(&label(&name), |e| {
            let values = params.iter().map(|p| p.default).collect();
            id = e.add_module(d.id.as_str(), &name, values, d.sample_slots as usize, pos);
            e.change_module(id, |m| {
                m.small = small;
                m.beats.extend(in_beats);
                m.by_note = (0..slots).collect();
                fill(m);
            })
        });
        (self.view.selected, self.view.adding) = (Selected::Module(id), false);
        Some(id)
    }

    /// The name of a new module of a kind: "LFO", or "LFO 2" where there is an LFO already.
    fn free_name(&self, d: &Descriptor) -> String {
        let taken = |name: &str| self.doc.modules.iter().any(|m| m.name == name);
        let names = std::iter::once(d.name.as_str().to_string());
        names.chain((2..).map(|n| format!("{} {n}", d.name.as_str()))).find(|name| !taken(name)).unwrap()
    }

    fn set_param(&mut self, module: Id, param: usize, value: f32, done: bool) {
        let Some(m) = self.doc.module(module) else { return };
        let Some(params) = self.descriptor(&m.kind).map(|d| d.params.as_slice()) else { return };
        let Some(p) = params.get(param) else { return };
        let value = if p.labels.as_slice().is_empty() { value } else { value.round() }.clamp(p.min, p.max);
        let label = format!("Change {} {}", m.name, p.name.as_str());
        // A slot of saved settings that plays is not changed. The settings take what it holds,
        // its switch goes to off, and the change is made to the settings.
        let taken = self.taken_from_slot(module, param);
        let taken_now = taken.is_some();
        // A setting that is put where it is already is no step of the history.
        let same = taken.is_none() && m.params.get(param) == Some(&value);
        self.knob_turned(module, param, to_knob(p, value), !done);
        // While the timeline is recorded, the change is a part of the step of the recording.
        let (label, done) = if self.records_knobs_live() { (RECORDING.into(), false) } else { (label, done) };
        self.drag(label, done, |e| {
            if same {
                return Ok(());
            }
            e.change_module(module, |m| {
                if let Some((switch, taken)) = taken {
                    taken.into_iter().for_each(|(param, value)| *value_of(m, params, param) = value);
                    *value_of(m, params, switch) = 0.0;
                }
                *value_of(m, params, param) = value
            })
        });
        // The slot plays on where the hand cannot put its switch to off.
        if !taken_now && let Some((slot, _)) = self.slot_now(module).filter(|_| self.saved_at(module, param).is_some())
        {
            let name = self.module_name(module);
            self.status =
                format!("Slot {} of {name} plays: the change is kept, and is heard when no slot plays", slot + 1);
        }
    }

    /// Every setting goes anywhere in its range, but for those that say how loud the module
    /// is or whether it plays at all, and those held in beats.
    fn randomise(&mut self, module: Id) {
        const KEPT: [&str; 5] = ["bypass", "vol", "gain", "level", "master"];
        let Some(m) = self.doc.module(module) else { return };
        let Some(params) = self.descriptor(&m.kind).map(|d| d.params.as_slice()) else { return };
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
        let mut seed = now.subsec_nanos().wrapping_add(self.changes as u32).wrapping_mul(2_654_435_761) | 1;
        let mut chance = || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) as f32 / 0x00ff_ffff as f32
        };
        let mut sets = Vec::new();
        for (place, p) in params.iter().enumerate() {
            let name = p.name.as_str().to_lowercase();
            let kept = name.split_whitespace().any(|word| KEPT.iter().any(|start| word.starts_with(start)));
            if kept || m.beats.contains_key(&place) {
                continue;
            }
            let value = from_knob(p, chance());
            sets.push((place, if p.labels.as_slice().is_empty() { value } else { value.round() }));
        }
        let label = format!("Randomise {}", m.name);
        self.edit(&label, |e| {
            e.change_module(module, |m| {
                for (place, value) in sets {
                    *value_of(m, params, place) = value;
                }
            })
        });
    }

    fn set_params(&mut self, module: Id, sets: [(usize, f32); 2], done: bool) {
        let Some(m) = self.doc.module(module) else { return };
        let Some(params) = self.descriptor(&m.kind).map(|d| d.params.as_slice()) else { return };
        let (Some(first), Some(second)) = (params.get(sets[0].0), params.get(sets[1].0)) else { return };
        let label = format!("Change {} {} and {}", m.name, first.name.as_str(), second.name.as_str());
        // A switch goes to the nearest of its positions.
        let sets = sets.map(|(param, value)| {
            let p = &params[param];
            (param, if p.labels.as_slice().is_empty() { value } else { value.round() }.clamp(p.min, p.max))
        });
        for (param, value) in sets {
            self.knob_turned(module, param, to_knob(&params[param], value), !done);
        }
        let (label, done) = if self.records_knobs_live() { (RECORDING.into(), false) } else { (label, done) };
        self.drag(label, done, |e| {
            e.change_module(module, |m| {
                for (param, value) in sets {
                    *value_of(m, params, param) = value;
                }
            })
        });
    }

    fn hold_in_beats(&mut self, module: Id, param: usize, on: bool) {
        let Some(m) = self.doc.module(module) else { return };
        let Some(params) = self.descriptor(&m.kind).map(|d| d.params.as_slice()) else { return };
        let Some(p) = params.get(param) else { return };
        if !can_be_in_beats(p) {
            self.status = format!("{} is not a length of time, so it cannot be held in beats", p.name.as_str());
            return;
        }
        // At the tempo the song starts at, so that the sound changes as little as it can.
        let beat_ms = (60_000.0 / self.doc.tempo) as f32;
        let (ms, beats) = (m.params.get(param).copied().unwrap_or(p.default), m.beats.get(&param).copied());
        let label = format!("Hold {} {} in {}", m.name, p.name.as_str(), if on { "beats" } else { "milliseconds" });
        self.edit(&label, |e| {
            e.change_module(module, |m| match (on, beats) {
                (true, None) => {
                    m.beats.insert(param, LENGTHS[nearest_length(ms / beat_ms)].0);
                }
                (false, Some(beats)) => {
                    m.beats.remove(&param);
                    *value_of(m, params, param) = (beats * beat_ms).clamp(p.min, p.max);
                }
                _ => {}
            })
        });
    }

    fn toggle(&mut self, id: Id, flag: Flag) {
        let (name, mute, solo, bypass) = match (self.doc.module(id), self.doc.group(id)) {
            (Some(m), _) => (&m.name, m.mute, m.solo, m.bypass),
            (_, Some(g)) => (&g.name, g.mute, g.solo, g.bypass),
            _ => return,
        };
        let (what, on) = match flag {
            Flag::Mute => ("Mute", mute),
            Flag::Solo => ("Solo", solo),
            Flag::Bypass => ("Bypass", bypass),
        };
        let label = format!("{what} {name}{}", if on { " off" } else { "" });
        let is_group = self.doc.group(id).is_some();
        self.edit(&label, |e| {
            let set = |mute: &mut bool, solo: &mut bool, bypass: &mut bool| match flag {
                Flag::Mute => *mute = !on,
                Flag::Solo => *solo = !on,
                Flag::Bypass => *bypass = !on,
            };
            match is_group {
                true => e.change_group(id, |g| set(&mut g.mute, &mut g.solo, &mut g.bypass)),
                false => e.change_module(id, |m| set(&mut m.mute, &mut m.solo, &mut m.bypass)),
            }
        });
    }

    /// True for a module made to move the settings of others: its first output has one
    /// channel, which is not sound for a sound input.
    pub fn is_modulator(&self, module: &Module) -> bool {
        let first = self.descriptor(&module.kind).and_then(|d| d.outputs.as_slice().first());
        first.is_some_and(|port| port.channels == 1)
    }

    /// A control link with the modules at its ends and the parameter it moves.
    pub fn control(&self, id: Id) -> Option<(&Link, &Module, &Module, &'static Param)> {
        let link = self.doc.link(id).filter(|link| link.kind == LinkKind::Control)?;
        let (from, to) = (self.doc.module(link.from)?, self.doc.module(link.to)?);
        let about = self.descriptor(&to.kind)?.params.as_slice().get(link.to_port)?;
        Some((link, from, to, about))
    }

    /// Where a parameter is now, if that is not where its knob is set: a modulator is moving
    /// it, or a pattern has set it.
    pub fn moved(&self, module: Id, param: usize) -> Option<f32> {
        let m = self.doc.module(module).filter(|_| !self.is_frozen(module))?;
        let now = self.engine.value(module, param)?;
        let linked = |l: &Arc<Link>| l.kind == LinkKind::Control && (l.to, l.to_port) == (module, param);
        let set = !m.beats.contains_key(&param) && m.params.get(param) != Some(&now);
        (set || self.doc.links.iter().any(linked)).then_some(now)
    }

    /// What a modulator moves: each control link from it, with the setting it moves ("Sine
    /// level") and how far the link takes it ("0.00 to 1.00").
    pub fn moves(&self, modulator: Id) -> Vec<(Id, String, String)> {
        let told = |link: &Arc<Link>| {
            let (link, _, to, about) = self.control(link.id).filter(|(_, from, ..)| from.id == modulator)?;
            let control = link.control.unwrap_or(whole_range(about));
            let range = format!("{} to {}", show_value(about, control.min), show_value(about, control.max));
            Some((link.id, format!("{} {}", to.name, about.name.as_str()), range))
        };
        self.doc.links.iter().filter_map(told).collect()
    }

    /// What moves a setting, as pointing at it says: "Moved by LFO and Wobble". An automation
    /// track has the setting while the song plays.
    pub fn moved_by(&self, module: Id, param: usize) -> Option<String> {
        let linked = |l: &&Arc<Link>| l.kind == LinkKind::Control && (l.to, l.to_port) == (module, param);
        let from = |link: &Arc<Link>| Some(self.doc.module(link.from)?.name.clone());
        let mut names: Vec<String> = self.doc.links.iter().filter(linked).filter_map(from).collect();
        names.extend(self.letters_of(module, param).into_iter().map(|letter| format!("the letter {letter}")));
        if self.doc.automation_of(module, param).is_some() {
            names.push("its automation track in the song".into());
        }
        (!names.is_empty()).then(|| format!("Moved by {}", names.join(" and ")))
    }

    /// A new LFO under a module, linked to one of its settings already: one step to undo.
    fn add_lfo_for(&mut self, to: Id, param: usize) {
        let (Some(module), Some(d)) = (self.doc.module(to), self.descriptor(LFO)) else { return };
        let Some(about) = self.descriptor(&module.kind).and_then(|d| d.params.as_slice().get(param)) else { return };
        let name = self.free_name(d);
        let label = format!("Add {name} to move {} {}", module.name, about.name.as_str());
        // Under the module.
        let pos = self.free_place([module.pos[0], module.pos[1] + 150.0]);
        let (control, small) = (Some(whole_range(about)), small_view(d));
        let mut link = 0;
        let added = self.edit(&label, |e| {
            let lfo = e.add_module(LFO, &name, d.params.as_slice().iter().map(|p| p.default).collect(), 0, pos);
            e.change_module(lfo, |m| m.small = small)?;
            link = e.add_link(LinkKind::Control, (lfo, 0), (to, param))?;
            e.change_link(link, |link| link.control = control)
        });
        if added {
            self.view.selected = Selected::Link(link);
        }
    }

    fn add_arpeggiator_for(&mut self, to: Id) {
        let (Some(module), Some(d)) = (self.doc.module(to), self.descriptor(ARPEGGIATOR)) else { return };
        if !self.takes_notes(to) {
            self.status = format!("{} plays no notes", module.name);
            return;
        }
        let name = self.free_name(d);
        let label = format!("Add {name} to play {}", module.name);
        // Over the module.
        let pos = self.free_place([module.pos[0], module.pos[1] - 150.0]);
        let (small, in_beats) = (small_view(d), held_in_beats(d));
        let mut arpeggiator = 0;
        let added = self.edit(&label, |e| {
            let values = d.params.as_slice().iter().map(|p| p.default).collect();
            arpeggiator = e.add_module(ARPEGGIATOR, &name, values, 0, pos);
            e.change_module(arpeggiator, |m| {
                m.small = small;
                m.beats.extend(in_beats);
            })?;
            e.add_link(LinkKind::Note, (arpeggiator, 0), (to, 0)).map(|_| ())
        });
        // The notes are played to the arpeggiator from now on, so it is the one selected.
        if added {
            self.view.selected = Selected::Module(arpeggiator);
        }
    }

    /// A place for a new module in the module editor: this one, or the first to the right of
    /// it that no module is at.
    fn free_place(&self, pos: [f32; 2]) -> [f32; 2] {
        let taken = |pos: &[f32; 2]| {
            self.doc.modules.iter().any(|m| (m.pos[0] - pos[0]).abs() < 170.0 && (m.pos[1] - pos[1]).abs() < 110.0)
        };
        (0..).map(|n| [pos[0] + n as f32 * 180.0, pos[1]]).find(|pos| !taken(pos)).unwrap()
    }

    fn add_control(&mut self, from: Id, to: Id, param: usize) {
        let (Some(a), Some(b)) = (self.doc.module(from), self.doc.module(to)) else { return };
        let Some(about) = self.descriptor(&b.kind).and_then(|d| d.params.as_slice().get(param)) else { return };
        if self.descriptor(&a.kind).is_none_or(|d| d.outputs.as_slice().is_empty()) {
            self.status = format!("{} has no output", a.name);
            return;
        }
        let name = about.name.as_str();
        let same = |l: &Arc<Link>| l.kind == LinkKind::Control && (l.from, l.to, l.to_port) == (from, to, param);
        if self.doc.links.iter().any(same) {
            self.status = format!("{} already moves {} {name}", a.name, b.name);
            return;
        }
        let label = format!("Link {} to {} {name}", a.name, b.name);
        let control = Some(whole_range(about));
        let mut id = 0;
        let add = |e: &mut Edit| {
            id = e.add_link(LinkKind::Control, (from, 0), (to, param))?;
            e.change_link(id, |link| link.control = control)
        };
        if self.edit(&label, add) {
            self.view.selected = Selected::Link(id);
        }
    }

    fn add_note_link(&mut self, from: Id, to: Id) {
        let (Some(a), Some(b)) = (self.doc.module(from), self.doc.module(to)) else { return };
        if from == to {
            self.status = "A module cannot be linked to itself".into();
            return;
        }
        if b.kind == OUT {
            self.status = format!("{} plays no notes", b.name);
            return;
        }
        let label = format!("Play {} with the notes of {}", b.name, a.name);
        let mut id = 0;
        if self.edit(&label, |e| e.add_link(LinkKind::Note, (from, 0), (to, 0)).map(|link| id = link)) {
            self.view.selected = Selected::Link(id);
        }
    }

    fn add_link(&mut self, (from, output): (Id, usize), to: Id, input: usize) {
        let (Some(a), Some(b)) = (self.doc.module(from), self.doc.module(to)) else { return };
        // What an effects loop sent out can come back to a return alone. So a link that
        // would go round by another input of the loop goes to a return: to the dry return
        // where it brings back only what left by the dry send, and else to the main return.
        let round = |input: usize| {
            let mut e = Edit::new(&self.doc);
            e.add_link(LinkKind::Audio, (from, output), (to, input)).is_ok() && noot_engine::run_order(e.doc()).is_err()
        };
        let sent_by = |send: usize| {
            let audio = || self.doc.links.iter().filter(|l| l.kind == LinkKind::Audio);
            let mut reached: Vec<Id> = Vec::new();
            let mut next: Vec<Id> = audio().filter(|l| l.from == to && l.from_port == send).map(|l| l.to).collect();
            while let Some(module) = next.pop() {
                if module != to && !reached.contains(&module) {
                    reached.push(module);
                    next.extend(audio().filter(|l| l.from == module).map(|l| l.to));
                }
            }
            reached.contains(&from)
        };
        let input = match b.kind == LOOP && round(input) {
            true if sent_by(LOOP_SENDS[1]) && !sent_by(LOOP_SENDS[0]) => LOOP_RETURNS[1],
            true => LOOP_RETURNS[0],
            false => input,
        };
        let outputs = self.descriptor(&a.kind).map_or(&[][..], |d| d.outputs.as_slice());
        let port = |m: &Module, out: bool| {
            let d = self.descriptor(&m.kind)?;
            if out { outputs.get(output) } else { d.inputs.as_slice().get(input) }.map(|p| p.channels)
        };
        let refused = match (port(a, true), port(b, false)) {
            _ if from == to => Some("A module cannot be linked to itself".to_string()),
            (None, _) => Some(format!("{} has no output", a.name)),
            (_, None) => Some(format!("{} has no input", b.name)),
            // What a modulator puts out is not sound.
            (Some(1), Some(input)) if input != 1 => {
                Some(format!("Drop {} on a knob of {} to move that setting with it", a.name, b.name))
            }
            (Some(out), Some(input)) if out != input => {
                Some(format!("{} has {out} channels and {} takes {input}", a.name, b.name))
            }
            _ => None,
        };
        if let Some(why) = refused {
            self.status = why;
            return;
        }
        // An input after the first has a name to tell it by.
        let named = self.descriptor(&b.kind).and_then(|d| d.inputs.as_slice().get(input)).filter(|_| input > 0);
        // So has each output of a module that has more than one.
        let source = match outputs.get(output).filter(|_| outputs.len() > 1) {
            Some(port) => format!("the {} output of {}", port.name.as_str(), a.name),
            None => a.name.clone(),
        };
        let label = match named {
            Some(port) => format!("Link {source} to the {} input of {}", port.name.as_str(), b.name),
            None => format!("Link {source} to {}", b.name),
        };
        let mut id = 0;
        if self.edit(&label, |e| e.add_link(LinkKind::Audio, (from, output), (to, input)).map(|link| id = link)) {
            self.view.selected = Selected::Link(id);
        }
    }
}

/// The tempo is that of the last few taps, and a gap this long between two taps starts again.
const TAPS: usize = 8;
const TAP_GAP: Duration = Duration::from_secs(2);

/// The settings of a module of this kind that get a knob on its box when it is new.
pub(crate) fn small_view(d: &Descriptor) -> Vec<usize> {
    let params = d.params.as_slice();
    let knob = |name: &&str| params.iter().position(|p| p.name.as_str() == *name);
    match SMALL_VIEWS.iter().find(|(kind, _)| *kind == d.id.as_str()) {
        Some((_, names)) => names.iter().filter_map(knob).collect(),
        None => (0..params.len()).filter(|p| params[*p].labels.as_slice().is_empty()).take(3).collect(),
    }
}

/// The parameters that get a knob on the box of a new module, by name.
pub const SMALL_VIEWS: [(&str, &[&str]); 59] = [
    // These two draw their slots and their squares on their boxes.
    ("noot.looper", &[]),
    ("noot.matrix", &[]),
    // These draw their pictures on their boxes.
    (visual::OSCILLOSCOPE, &[]),
    (visual::SPECTRUM, &[]),
    (visual::SPECTROGRAM, &[]),
    (visual::STEREO_SCOPE, &[]),
    (visual::SUNBURST, &[]),
    (visual::RIDGES, &[]),
    ("noot.synth", &["cutoff", "resonance", "volume"]),
    ("noot.acid", &["cutoff", "resonance", "envelope"]),
    ("noot.fm", &["feedback", "level 2", "volume"]),
    ("noot.piano", &["hardness", "sing", "lid", "volume"]),
    ("noot.bowed", &["pressure", "position", "vibrato", "volume"]),
    ("noot.woodwind", &["tongue", "brightness", "vibrato", "volume"]),
    ("noot.brass", &["tongue", "brightness", "vibrato", "volume"]),
    ("noot.plucked", &["pluck at", "pick", "ring", "volume"]),
    ("noot.bars", &["mallet", "strike at", "ring", "volume"]),
    ("noot.rave", &["cutoff", "resonance", "detune", "volume"]),
    ("noot.edm_bass", &["wobble", "cutoff", "drive", "volume"]),
    ("noot.vocal", &["size", "effort", "morph", "overtone"]),
    ("noot.vocalnoot", &["correct", "speed", "volume"]),
    ("noot.uta", &["size", "vibrato", "consonants", "volume"]),
    ("noot.wavetable", &["position", "cutoff", "volume"]),
    ("noot.granular", &["position", "size", "scatter", "volume"]),
    ("noot.file", &["volume", "pan"]),
    ("noot.clip", &["pitch", "volume"]),
    ("noot.organ", &["16'", "8'", "volume"]),
    ("noot.chip", &["width", "arpeggio", "volume"]),
    ("noot.noise", &["cutoff", "resonance", "volume"]),
    ("noot.drums", &["kick level", "snare level", "hat level"]),
    ("noot.drum_machine", &["kick level", "snare level", "hat level", "volume"]),
    ("noot.fm_drum", &["pitch", "decay", "fm", "volume"]),
    ("noot.electronic_drum", &["pitch", "bend", "noise level", "volume"]),
    ("noot.kick", &["bend", "decay", "drive", "volume"]),
    ("noot.metal", &["beater", "dull", "rattle", "volume"]),
    ("noot.sampler", &["attack", "release", "volume"]),
    ("noot.delay", &["time", "feedback", "mix"]),
    ("noot.reverb", &["decay", "damping", "mix"]),
    ("noot.distortion", &["drive", "high cut", "volume"]),
    ("noot.waveshaper", &["drive", "shape", "bias", "volume"]),
    ("noot.lofi", &["wow", "drive", "high cut", "hiss"]),
    ("noot.eq", &["low gain", "band 8 gain", "high gain"]),
    ("noot.notch", &["frequency", "width", "depth"]),
    ("noot.compressor", &["threshold", "ratio", "gain"]),
    ("noot.multiband", &["low gain", "mid gain", "high gain"]),
    ("noot.chorus", &["rate", "depth", "mix"]),
    ("noot.flanger", &["rate", "feedback", "mix"]),
    ("noot.phaser", &["rate", "feedback", "mix"]),
    ("noot.gate", &["threshold", "hold", "release"]),
    ("noot.ring", &["frequency", "mix"]),
    ("noot.spread", &["spread", "width", "delay", "mono below"]),
    ("noot.vocoder", &["bands", "formant", "release", "mix"]),
    ("noot.feedbacker", &["ride", "feedback", "damping", "volume"]),
    ("noot.mixer", &["volume 1", "volume 2", "volume 3", "volume 4"]),
    ("noot.splitter", &["volume 1", "volume 2", "volume 3", "volume 4"]),
    // Its wave is drawn on its box as well, in the place of a third knob.
    ("noot.lfo", &["cycle", "depth"]),
    ("noot.envelope", &["attack", "release"]),
    ("noot.steps", &["step", "depth"]),
    ("noot.note_value", &["low note", "high note"]),
];

/// Settings that had another name once, each with the kind of its module, the old name and
/// the name it has now. A preset or a hardware setup that was saved with the old name still
/// finds the setting.
pub const ONCE_CALLED: [(&str, &str, &str); 61] = [
    ("noot.sf2", "transpose", "pitch"),
    ("noot.sf2", "tune", "fine"),
    ("noot.acid", "tuning", "pitch"),
    ("noot.pitch", "semitones", "pitch"),
    ("noot.pitch", "cents", "fine"),
    ("noot.sampler", "root", "root note"),
    ("noot.granular", "root", "root note"),
    ("noot.chip", "vibrato speed", "vibrato rate"),
    ("noot.vocal", "vibrato speed", "vibrato rate"),
    ("noot.uta", "vibrato speed", "vibrato rate"),
    ("noot.filter", "kind", "type"),
    ("noot.distortion", "kind", "type"),
    ("noot.rave", "high-pass", "low cut"),
    ("noot.reverb", "damp", "damping"),
    ("noot.overdrive", "level", "volume"),
    ("noot.feedbacker", "level", "volume"),
    ("noot.gate", "level", "threshold"),
    ("noot.level_gate", "level", "threshold"),
    ("noot.eq", "low", "low gain"),
    ("noot.eq", "low mid", "band 4 gain"),
    ("noot.eq", "mid", "band 6 gain"),
    ("noot.eq", "high mid", "band 8 gain"),
    ("noot.eq", "presence", "band 10 gain"),
    ("noot.eq", "high", "high gain"),
    ("noot.eq", "low mid gain", "band 4 gain"),
    ("noot.eq", "low mid freq", "band 4 freq"),
    ("noot.eq", "low mid width", "band 4 width"),
    ("noot.eq", "mid gain", "band 6 gain"),
    ("noot.eq", "mid freq", "band 6 freq"),
    ("noot.eq", "mid width", "band 6 width"),
    ("noot.eq", "high mid gain", "band 8 gain"),
    ("noot.eq", "high mid freq", "band 8 freq"),
    ("noot.eq", "high mid width", "band 8 width"),
    ("noot.eq", "presence gain", "band 10 gain"),
    ("noot.eq", "presence freq", "band 10 freq"),
    ("noot.eq", "presence width", "band 10 width"),
    ("noot.distortion", "tone", "high cut"),
    ("noot.overdrive", "tone", "high cut"),
    ("noot.drums", "hat tone", "hat cutoff"),
    ("noot.mixer", "level 1", "volume 1"),
    ("noot.mixer", "level 2", "volume 2"),
    ("noot.mixer", "level 3", "volume 3"),
    ("noot.mixer", "level 4", "volume 4"),
    ("noot.splitter", "level 1", "volume 1"),
    ("noot.splitter", "level 2", "volume 2"),
    ("noot.splitter", "level 3", "volume 3"),
    ("noot.splitter", "level 4", "volume 4"),
    ("noot.bowed", "slide", "glide"),
    ("noot.woodwind", "slide", "glide"),
    ("noot.brass", "slide", "glide"),
    ("noot.lfo", "shape", "wave"),
    ("noot.edm_bass", "wobble shape", "wobble wave"),
    ("noot.edm_bass", "env decay", "filter decay"),
    ("noot.edm_bass", "env sustain", "filter sustain"),
    ("noot.notch", "cut", "depth"),
    ("noot.feedbacker", "wakes at", "threshold"),
    ("noot.rave", "unison", "copies"),
    ("noot.chip", "slide", "bend"),
    ("noot.chip", "slide time", "bend time"),
    ("noot.bars", "motor speed", "motor rate"),
    ("noot.level_gate", "fade", "smooth"),
];

/// The name that a setting of a module of this kind has now.
pub(crate) fn name_now<'a>(kind: &str, name: &'a str) -> &'a str {
    ONCE_CALLED.iter().find(|(of, old, _)| *of == kind && *old == name).map_or(name, |(.., now)| now)
}

/// The lengths a setting that is held in beats can have, and how each is written.
pub const LENGTHS: [(f32, &str); 16] = [
    (0.125, "1/8 beat"),
    (1.0 / 6.0, "1/6 beat"),
    (0.25, "1/4 beat"),
    (1.0 / 3.0, "1/3 beat"),
    (0.375, "3/8 beat"),
    (0.5, "1/2 beat"),
    (2.0 / 3.0, "2/3 beat"),
    (0.75, "3/4 beat"),
    (1.0, "1 beat"),
    (1.5, "1 1/2 beats"),
    (2.0, "2 beats"),
    (3.0, "3 beats"),
    (4.0, "4 beats"),
    (6.0, "6 beats"),
    (8.0, "8 beats"),
    (16.0, "16 beats"),
];

/// Which of `LENGTHS` is nearest to a number of beats, as the ear judges it: by ratio.
pub fn nearest_length(beats: f32) -> usize {
    let off = |length: &(f32, &str)| (length.0 / beats.max(0.001)).ln().abs();
    (0..LENGTHS.len()).min_by(|a, b| off(&LENGTHS[*a]).total_cmp(&off(&LENGTHS[*b]))).unwrap()
}

/// The settings a new module of this kind holds in beats, each with how many beats.
fn held_in_beats(d: &Descriptor) -> Vec<(usize, f32)> {
    let named = |name: &str| d.params.as_slice().iter().position(|p| p.name.as_str() == name);
    let of_kind = HELD_IN_BEATS.iter().filter(|(kind, ..)| *kind == d.id.as_str());
    of_kind.filter_map(|(_, name, beats)| Some((named(name)?, *beats))).collect()
}

/// A time setting can be held in beats, so that it follows the tempo.
pub fn can_be_in_beats(param: &Param) -> bool {
    param.unit.as_str() == "ms"
}

/// The value of a setting in a module, to write to. A module that was saved before its kind
/// gained the setting has no value for it yet: it is given the usual ones up to there.
fn value_of<'a>(module: &'a mut Module, params: &[Param], param: usize) -> &'a mut f32 {
    if module.params.len() <= param {
        module.params.extend(params[module.params.len()..=param].iter().map(|p| p.default));
    }
    &mut module.params[param]
}

/// How a new control link moves a parameter: over the whole of its range.
pub fn whole_range(about: &Param) -> Control {
    Control { min: about.min, max: about.max, multiplier: 1.0, curve: Curve::Linear }
}

/// The settings of a link that are knobs: their names, units, ends and usual values.
pub const LINK_PAN: Param = Param::new("pan", "", -1.0, 1.0, 0.0);
/// How much of its range a control link goes. Below 0 it goes the other way.
pub const CONTROL_MULTIPLIER: Param = Param::new("multiplier", "", -1.0, 1.0, 1.0);
/// The fader of a module in the mixer view. At the bottom the module is not heard at all.
pub const MODULE_VOLUME: Param = Param::new("volume", "dB", noot_doc::SILENT, 6.0, 0.0);
pub const LINK_GATE_LEVEL: Param = Param::new("threshold", "dB", -70.0, 0.0, -40.0);
pub const LINK_GATE_RELEASE: Param = Param::new("release", "ms", 1.0, 2000.0, 100.0).exponential();
pub const LINK_CEILING: Param = Param::new("ceiling", "dB", -40.0, 0.0, -1.0);
pub const LINK_THRESHOLD: Param = Param::new("threshold", "dB", -50.0, 0.0, -18.0);
pub const LINK_RATIO: Param = Param::new("ratio", "to 1", 1.0, 20.0, 4.0).exponential();
/// What the compressor of a link turns everything up by after it has turned the loud parts down.
pub const LINK_MAKEUP: Param = Param::new("makeup gain", "dB", 0.0, 24.0, 0.0);

fn within(param: &Param, value: f32) -> f32 {
    value.clamp(param.min, param.max)
}

/// How long a row of this pattern lasts in the song, which counts how it is fitted.
pub fn row_ticks(pattern: &Pattern) -> Tick {
    pattern.row_start(1).max(1)
}

/// The row of a looping pattern that the song position falls on. A pattern that is being
/// counted in, before 0, waits on its first row.
pub fn play_row(pattern: &Pattern, position: Tick) -> u32 {
    pattern.row_at(position.max(0)) % pattern.rows.max(1)
}

/// A note as a tracker writes it: `C-4`, `F#3`.
pub fn note_name(step: i32) -> String {
    const NAMES: [&str; 12] = ["C-", "C#", "D-", "D#", "E-", "F-", "F#", "G-", "G#", "A-", "A#", "B-"];
    format!("{}{}", NAMES[step.rem_euclid(12) as usize], step.div_euclid(12) - 1)
}

/// A parameter's value as the user reads it: `320 Hz`, `-4.5 dB`, `Saw`.
pub fn show_value(param: &Param, value: f32) -> String {
    if let Some(label) = param.labels.as_slice().get(value.round() as usize) {
        return label.as_str().into();
    }
    match param.unit.as_str() {
        "dB" if value <= noot_doc::SILENT => "-inf dB".into(),
        "dB" => format!("{value:+.1} dB"),
        "Hz" if value >= 1000.0 => format!("{:.2} kHz", value / 1000.0),
        // A slow rate is told to the thousandth of a Hz.
        "Hz" if value < 1.0 => format!("{value:.3} Hz"),
        "Hz" if param.min < 1.0 && value < 100.0 => format!("{value:.2} Hz"),
        "Hz" => format!("{value:.0} Hz"),
        "beats" if value >= 10.0 => format!("{value:.0} beats"),
        "beats" if value > 0.0 && value < 1.0 => format!("{value:.2} beats"),
        "ms" if value >= 1000.0 => format!("{:.2} s", value / 1000.0),
        "ms" if value < 10.0 => format!("{value:.1} ms"),
        "ms" => format!("{value:.0} ms"),
        "note" => note_name(value.round() as i32),
        // A setting of a plugin, where the plugin has no words for it.
        "number" => format!("{value:.2}"),
        // A count, such as how many octaves or steps, is not a share of anything.
        "" if param.min >= 1.0 => format!("{value:.0}"),
        "" => format!("{:.0} %", value * 100.0),
        // Only a setting that can go below nothing is written with its sign.
        unit if param.min >= 0.0 => format!("{value:.1} {unit}"),
        unit if param.max - param.min > 20.0 => format!("{value:+.0} {unit}"),
        unit => format!("{value:+.2} {unit}"),
    }
}
