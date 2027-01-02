//! Files: settings, opening and saving projects, autosave, samples, and the file list.

use crate::midi_file::MIDI_FILE;
use crate::plugins::Changed;
use crate::{Action, App, AudioSettings, Dialog, View};
use noot_core::Sample;
use noot_doc::{Document, History, HistoryStep, Id, SampleRef};
use noot_storage::StoredSample;
use noot_storage::tracker::{self, Loop};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

/// What is remembered from one session to the next.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub audio: AudioSettings,
    pub midi: crate::MidiSettings,
    pub dark: bool,
    /// The projects opened or saved last, newest first.
    pub recent: Vec<PathBuf>,
    /// The folders the file list opens in.
    pub projects: Option<PathBuf>,
    pub samples: Option<PathBuf>,
    /// The keys of the items of the browser that are favourites.
    pub favourites: BTreeSet<String>,
    /// The tags of items of the browser, under the key of the item.
    pub tags: BTreeMap<String, Vec<String>>,
    /// A sample chosen in the browser waits for the next beat of a song that is playing.
    pub preview_in_time: bool,
    /// The folders that the sample loader keeps at hand.
    pub bookmarks: Vec<PathBuf>,
    /// The files that were loaded as samples last, newest first.
    pub recent_samples: Vec<PathBuf>,
    /// A file that is chosen in the sample loader does not play at once.
    pub no_play_when_chosen: bool,
    /// The start screen is not shown when the program starts.
    pub skip_start: bool,
    /// The keys the user has given to commands, by the id of the command. Empty for no key.
    pub keys: BTreeMap<String, String>,
    pub help: crate::HelpSize,
    /// Tooltips are not shown.
    pub no_tooltips: bool,
    /// Text is a weight heavier than Light, for those who find thin text hard to read.
    pub heavier_text: bool,
    /// How big the whole program is shown, in percent. One of `SCALES`, or 0 for 100.
    pub scale: u32,
    /// What is drawn inside the blocks of the song in a new project.
    pub block_display: noot_doc::BlockDisplay,
    /// Pointing at a block of the song does not show a bigger picture of what is in it.
    pub no_block_preview: bool,
    /// How notes are recorded into a pattern.
    pub recording: crate::NoteRecording,
    /// What keeps a set safe on stage.
    pub live: crate::LiveSettings,
    /// The folders that are looked through for plugins, beside those of the system.
    pub plugin_folders: Vec<PathBuf>,
    /// The plugin files that are not used.
    pub blocked_plugins: Vec<PathBuf>,
    /// The plugins that run in a process of their own, by the id of their module.
    pub apart_plugins: Vec<String>,
    /// On Linux: the Wine program that runs the plugins for Windows, where it is not `wine`.
    pub wine: Option<PathBuf>,
    /// The prefix that Wine works in for them, where it is not the one that Wine takes itself.
    pub wine_prefix: Option<PathBuf>,
}

const RECENT: usize = 10;
/// The ending of a project file.
pub const PROJECT: &str = "noot";
/// The ending of a SoundFont file, and the kind of module that plays one.
pub const SOUND_FONT: &str = "sf2";
pub const SF2_PLAYER: &str = "noot.sf2";

/// A name that was typed, with the ending of its kind of file after it. A dot in the name
/// stays: "Song v1.2" becomes "Song v1.2.noot".
fn with_ending(path: PathBuf, ending: &str) -> PathBuf {
    let mut name = path.into_os_string();
    name.push(format!(".{ending}"));
    name.into()
}

pub(crate) fn load_settings(config: &Path) -> Settings {
    let text = std::fs::read_to_string(config.join("settings.json")).unwrap_or_default();
    serde_json::from_str(&text).unwrap_or_default()
}

/// What the file list is open for.
#[derive(Clone, Debug, PartialEq)]
pub enum Purpose {
    Open,
    SaveAs,
    /// A sample for a slot of a module.
    Sample {
        module: Id,
        slot: usize,
    },
    /// The file a render is written to.
    Render,
    /// The file a copy of the sample in the sample editor is written to.
    SampleCopy,
    /// A sample for the bench of the sample editor.
    Bench,
    /// A file that is a stem of the sample in the sample editor.
    Stem,
    /// One of the files of the model for stems. The others are taken from its folder.
    Model,
    /// The file the settings of a module are written to, as a preset.
    Preset {
        module: Id,
    },
    /// The file a copy of the project without its history is written to.
    Copy,
    /// A MIDI file whose notes go into the song.
    ImportMidi,
    /// The MIDI file that the notes of the song are written to.
    ExportMidi,
}

/// The file list: one folder, and the files in it that could be chosen.
#[derive(Clone, Debug, PartialEq)]
pub struct Picker {
    pub purpose: Purpose,
    pub folder: PathBuf,
    pub entries: Vec<Entry>,
    /// In the sample loader: the file or the folder that is chosen.
    pub chosen: Option<PathBuf>,
    /// In the sample loader: the files that were loaded last, of the kind that this list loads.
    pub recent: Vec<PathBuf>,
    /// In the sample loader: why the chosen file cannot be played.
    pub problem: String,
}

impl Picker {
    /// True for the sample loader: the file list that loads a sample, a stem file, a
    /// SoundFont file, a long file or a voice bank.
    pub fn loads_a_sample(&self) -> bool {
        matches!(self.purpose, Purpose::Sample { .. } | Purpose::Bench | Purpose::Stem)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub name: String,
    pub folder: bool,
}

/// What a background job hands back.
pub(crate) enum Done {
    /// What was found in the folders for plugins.
    Plugins(Vec<noot_plugins::scan::PluginFile>),
    /// A sample read from a file for a slot, as the slot will name it. `name` is the file.
    Sample {
        session: u64,
        module: Id,
        slot: usize,
        path: PathBuf,
        name: String,
        result: Result<(StoredSample, Arc<Sample>, SampleRef), String>,
    },
    /// The hits, the tempo and the beats that were found in the sound with this hash.
    Beats {
        session: u64,
        hash: String,
        found: crate::beats::Found,
    },
    /// The stems that were made of the bench sample with this id, when its sound had this
    /// hash.
    SampleStems {
        session: u64,
        serial: u64,
        bench: Id,
        hash: String,
        label: String,
        all: bool,
        result: Result<Vec<crate::stems::Made>, String>,
    },
    /// The model for stems was fetched, or was not.
    ModelFetched(Result<(), String>),
    /// A sample read from a file for the bench of the sample editor.
    ForBench {
        session: u64,
        path: PathBuf,
        name: String,
        result: Result<(StoredSample, Arc<Sample>, SampleRef), String>,
    },
    /// The instruments of a SoundFont file, for the panel of an SF2 player.
    Instruments {
        file: String,
        result: Result<Vec<crate::Instrument>, String>,
    },
    /// A long file that was read through, for the slot it goes into: none for a file of a
    /// project that was opened, which is in its slot already.
    LongFile {
        session: u64,
        slot: Option<(Id, usize)>,
        path: PathBuf,
        result: Result<crate::LongFile, String>,
    },
    /// A group was saved, or could not be: the line that says so.
    GroupSaved(String),
    /// What was found in the modules folder.
    ModuleFiles(Vec<crate::ModuleFile>),
    /// A loop of a looper that is a sample now.
    Loop(crate::loops::Kept),
    /// What a module recorded for a sample slot of another module, as a sample: the module
    /// and the slot it goes into, and the name of the step that puts it there.
    RecordedInto {
        session: u64,
        module: Id,
        slot: usize,
        label: String,
        stored: StoredSample,
        sound: Arc<Sample>,
        sample: SampleRef,
    },
    /// The file of a recording that is over.
    Recorded {
        path: PathBuf,
        result: Result<crate::LongFile, String>,
    },
    /// The samples of a project that was opened, or of a saved group. `kept` are the ones the
    /// project file does not have.
    Samples {
        session: u64,
        loaded: Vec<(String, Arc<Sample>)>,
        kept: Vec<StoredSample>,
        problems: Vec<String>,
    },
    Saved {
        session: u64,
        path: PathBuf,
        changes: u64,
        autosave: bool,
        /// The samples that nothing mentions any more were taken out.
        swept: bool,
        hashes: Vec<String>,
        result: Result<(), String>,
    },
    /// A copy of the project without its history.
    Copied {
        path: PathBuf,
        result: Result<(), String>,
    },
    /// How many tracks and notes were written to a MIDI file.
    MidiWritten {
        path: PathBuf,
        result: Result<(usize, usize), String>,
    },
    /// The recording of a module that is to be frozen, and the project it was made from.
    Frozen {
        session: u64,
        module: Id,
        was: Box<Document>,
        path: PathBuf,
        result: Result<crate::LongFile, noot_render::Error>,
    },
    Stems {
        folder: PathBuf,
        rate: u32,
        result: Result<(Vec<PathBuf>, noot_render::Rendered), noot_render::Error>,
    },
    Rendered {
        file: PathBuf,
        rate: u32,
        result: Result<noot_render::Rendered, noot_render::Error>,
    },
    /// A render that was made for a sample slot.
    Resampled {
        session: u64,
        name: String,
        result: Result<(StoredSample, Sample), noot_render::Error>,
    },
    /// What the browser lists.
    Found(Vec<crate::Item>),
    /// A sample file read to be heard from the browser or the sample loader, with its loop.
    Heard {
        path: PathBuf,
        sound: Result<(Sample, Option<Loop>), String>,
    },
}

/// True for a file that is loaded as a sample, by the ending of its name: a wav, FLAC,
/// Ogg Vorbis or MP3 file.
pub fn is_sound_file(path: &Path) -> bool {
    let ending = path.extension().map(|ending| ending.to_string_lossy().to_lowercase()).unwrap_or_default();
    ending == "wav" || noot_storage::IMPORTS.contains(&ending.as_str())
}

/// Reads a sound file as the bytes of a wav file. A file of another kind is turned into a
/// wav file of the same sound: that is what the project keeps. The file can be in a zip file,
/// and it can be a sample of a tracker file.
pub(crate) fn wav_bytes(path: &Path) -> Result<Vec<u8>, String> {
    Ok(looped_wav_bytes(path)?.0)
}

/// The bytes of a wav file as `wav_bytes` reads them, and the loop that a sample of a
/// tracker file has.
fn looped_wav_bytes(path: &Path) -> Result<(Vec<u8>, Option<Loop>), String> {
    if let Some((file, sample)) = tracker::through(path) {
        let (sound, round) = tracker::read_sample(&file, &sample)?;
        return Ok((noot_storage::encode(&sound), round));
    }
    let bytes = noot_storage::zip::read_file(path)?;
    let ending = path.extension().map(|ending| ending.to_string_lossy().to_lowercase()).unwrap_or_default();
    match noot_storage::IMPORTS.contains(&ending.as_str()) {
        true => Ok((noot_storage::encode(&noot_storage::import(&bytes, &ending)?), None)),
        false => Ok((bytes, None)),
    }
}

/// Reads a sound file to be heard: its sound as the project would keep it, and its loop.
pub(crate) fn read_sound(path: &Path) -> Result<(Sample, Option<Loop>), String> {
    let (bytes, round) = looped_wav_bytes(path)?;
    Ok((noot_storage::decode(&bytes)?, round))
}

/// Reads a sample out of a file: what the project stores, the sound, and what a place says
/// of it. The loop of a sample of a tracker file comes with it.
fn read_sample(path: &Path, name: &str) -> Result<(StoredSample, Arc<Sample>, SampleRef), String> {
    let (bytes, round) = looped_wav_bytes(path)?;
    let sound = Arc::new(noot_storage::decode(&bytes)?);
    let hash = noot_storage::hash(&bytes);
    let sample = SampleRef {
        hash: hash.clone(),
        name: name.into(),
        loop_points: round.map(|round| (round.start, round.end)),
        back_and_forth: round.is_some_and(|round| round.back_and_forth),
        ..Default::default()
    };
    Ok((StoredSample { hash, name: name.into(), bytes }, sound, sample))
}

impl App {
    pub(crate) fn save_settings(&mut self) {
        let written = std::fs::create_dir_all(&self.config).and_then(|()| {
            // A folder whose name is not text cannot be written down: that is said, not a stop.
            let text = serde_json::to_string_pretty(&self.settings)?;
            std::fs::write(self.config.join("settings.json"), text)
        });
        if let Err(e) = written {
            self.status = format!("The settings were not saved: {e}");
        }
    }

    pub(crate) fn job(&mut self, work: impl FnOnce() -> Done + Send + 'static) {
        let (send, main) = (self.send.clone(), noot_plugins::Main::here());
        self.running += 1;
        std::thread::spawn(move || {
            // A plugin that is made for a render still has this thread as its main thread.
            main.follow();
            let _ = send.send(work());
        });
    }

    /// Where autosave keeps its copy of this project.
    pub(crate) fn side_file(&self) -> PathBuf {
        match &self.file {
            Some(file) => PathBuf::from(format!("{}.autosave", file.display())),
            None => self.config.join("untitled.autosave"),
        }
    }

    /// Makes `doc` the project, with nothing to undo.
    pub(crate) fn load(&mut self, mut doc: Document, file: Option<PathBuf>) {
        // A bench sample that is not kept in the project is there while its temporary file is:
        // until the program closes, and after a crash.
        doc.bench.retain(|one| one.keep || self.bench_file(&one.sample.hash).exists());
        for one in doc.bench.iter_mut().filter(|one| !one.keep) {
            one.stems.retain(|stem| self.bench_file(&stem.hash).exists());
        }
        self.bench_in_project.clear();
        self.bench_asked.clear();
        self.session += 1;
        (self.doc, self.file, self.history) = (doc, file, History::default());
        (self.changes, self.saved, self.autosaved) = (0, 0, 0);
        (self.steps_in_file, self.steps_being_written) = (0, None);
        self.samples.clear();
        self.long_files.clear();
        self.unsaved.clear();
        self.snapshots.clear();
        self.step_sizes.clear();
        (self.sizes, self.sweep) = (None, false);
        self.meters.clear();
        self.readings.clear();
        self.loops_seen.clear();
        self.remembered.clear();
        self.waves.clear();
        self.hits.clear();
        self.detecting = None;
        self.end_stem_job();
        let split = !self.doc.keyboard.is_empty();
        self.view = View { tab: self.view.tab, full_screen: self.view.full_screen, split, ..View::default() };
        (self.dialog, self.picker, self.dragging) = (None, None, None);
        self.plugins.forget();
        self.changed = Changed { at: Instant::now(), is_a_step: false };
        self.status.clear();
        self.engine.stop();
        self.engine.forget();
        self.cue.engine.forget();
        self.listen(None);
        self.playing = false;
        self.sync();
    }

    /// The project in a file, and whether the file is in an older save format.
    fn read(&mut self, path: &Path) -> Option<(Document, bool)> {
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let document = noot_storage::open(path).map_err(|e| e.to_string()).and_then(|project| {
            let older = project.format < noot_storage::FORMAT;
            let document = serde_json::from_value::<Document>(project.document);
            document
                .map(|mut document| {
                    document.mend();
                    (document, older)
                })
                .map_err(|e| format!("the project in it cannot be read ({e})"))
        });
        let document = document.map(|(mut document, older)| {
            self.settle_letters(&mut document);
            (document, older)
        });
        match document {
            Ok(document) => Some(document),
            Err(why) => {
                self.dialog = Some(Dialog::message(format!("{name} was not opened"), why));
                None
            }
        }
    }

    /// Takes up the history that was saved with the project in `file`: as much of it as fits.
    /// The steps that fit are those that can be undone one after another from the document
    /// as it is. A step that cannot be read, or does not fit, ends the history there: undo
    /// goes back as far as the step after it. Then takes up the snapshots. The steps of a
    /// file in an `older` save format are all written again when the project is saved.
    fn load_history(&mut self, file: &Path, older: bool) {
        let saved = noot_storage::history(file);
        let read: Vec<Option<HistoryStep>> = saved.iter().map(|step| serde_json::from_str(step).ok()).collect();
        let mut doc = self.doc.clone();
        let mut fits = read.len();
        for (n, step) in read.iter().enumerate().rev() {
            let Some(step) = step else { break };
            if step.inverses.iter().rev().any(|op| doc.apply(op.clone()).is_err()) {
                break;
            }
            fits = n;
        }
        self.history.done = read.into_iter().skip(fits).flatten().collect();
        // Rows are numbered from the oldest step. With some left out, they are all written again.
        self.steps_in_file = if fits == 0 && !older { self.history.done.len() } else { 0 };
        if fits > 0 {
            self.status = "Some of the history in this project cannot be used. Undo goes back less far".into();
        }
        self.load_snapshots(file, fits);
    }

    pub(crate) fn open(&mut self, path: PathBuf) {
        // A name from the folder the program was started in means nothing in another session.
        let mut path = std::path::absolute(&path).unwrap_or(path);
        // With ".." in it, the system says where it leads: a link on the way can lead elsewhere.
        // The file is then remembered once, by the one path with no ".." in it.
        if path.components().any(|part| part == std::path::Component::ParentDir) {
            path = path.canonicalize().unwrap_or(path);
        }
        let Some((doc, older)) = self.read(&path) else { return };
        self.load(doc, Some(path.clone()));
        self.load_history(&path, older);
        self.give_groups_their_outputs();
        self.load_samples(vec![path.clone()]);
        self.remember(&path);
        if self.side_file().exists() {
            self.offer_recovery();
        }
    }

    /// A project from before groups had outputs is put right as it is opened, in a step that
    /// can be undone: every group gets its output, and the sound that left it goes through that.
    fn give_groups_their_outputs(&mut self) {
        self.edit("Give each group its output", |e| e.close_groups());
    }

    pub(crate) fn offer_recovery(&mut self) {
        let side = self.side_file();
        self.dialog = Some(Dialog {
            title: format!("{} was not closed properly", self.name()),
            text: "There is a copy that was autosaved after the project was last saved. \
                   Recovering opens that copy, and nothing is written until you save."
                .into(),
            choices: vec![("Recover".into(), Action::Recover(side)), ("Not now".into(), Action::CloseDialog)],
        });
    }

    pub(crate) fn recover(&mut self, side: PathBuf) {
        let Some((doc, older)) = self.read(&side) else { return };
        let file = self.file.clone();
        self.load(doc, file.clone());
        self.load_history(&side, older);
        self.give_groups_their_outputs();
        // What was recovered is not what is in the project file.
        (self.changes, self.steps_in_file) = (self.changes + 1, 0);
        self.load_samples(file.into_iter().chain([side]).collect());
        self.status = "Recovered the autosaved copy".into();
    }

    /// Reads the samples of the project out of its files, the autosaved copy last.
    fn load_samples(&mut self, files: Vec<PathBuf>) {
        let session = self.session;
        let project = self.file.clone();
        let voices = self.voices();
        // The sounds of the bench samples that are not kept in the project are in temporary files.
        let loose = self.doc.bench.iter().filter(|one| !one.keep);
        let on_bench: Vec<(String, PathBuf)> = loose
            .flat_map(|one| one.sounds())
            .map(|hash| (hash.to_string(), self.bench_file(hash)))
            .filter(|(_, file)| file.exists())
            .collect();
        self.bench_files.extend(on_bench.iter().map(|(hash, _)| hash.clone()));
        self.job(move || {
            let (mut loaded, mut kept, mut problems) = (Vec::new(), Vec::new(), Vec::new());
            for (hash, file) in on_bench {
                let sound =
                    std::fs::read(&file).map_err(|e| e.to_string()).and_then(|bytes| noot_storage::decode(&bytes));
                if let Ok(sound) = sound {
                    loaded.push((hash, Arc::new(sound)));
                }
            }
            for file in files {
                let in_project = Some(&file) == project.as_ref();
                match noot_storage::samples(&file) {
                    Ok((stored, gone)) => {
                        problems.extend(gone.into_iter().map(|name| format!("{name} is missing")));
                        for sample in stored {
                            match noot_storage::decode(&sample.bytes) {
                                Ok(sound) => {
                                    let sound = Arc::new(sound);
                                    if voices.contains(&sample.hash) {
                                        noot_engine::find_notes(&sound);
                                    }
                                    loaded.push((sample.hash.clone(), sound));
                                }
                                Err(why) => problems.push(format!("{}: {why}", sample.name)),
                            }
                            if !in_project {
                                kept.push(sample);
                            }
                        }
                    }
                    Err(e) => problems.push(e.to_string()),
                }
            }
            Done::Samples { session, loaded, kept, problems }
        });
    }

    pub(crate) fn load_sample(&mut self, module: Id, slot: usize, path: PathBuf) {
        // A voice bank stays on the disk.
        if self.sings_with_a_bank(module) {
            return self.load_bank(module, slot, path);
        }
        let session = self.session;
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        // A SoundFont file goes into an SF2 player, and nothing else does.
        let sound_font = path.extension().is_some_and(|ending| ending.eq_ignore_ascii_case(SOUND_FONT));
        match (sound_font, self.plays_sound_fonts(module)) {
            (true, true) => {
                // The file may have changed since its instruments were listed.
                self.sound_fonts.remove(path.to_string_lossy().as_ref());
                return self.load_instrument(module, path, 0);
            }
            (true, false) => {
                self.status = format!("{name} is a SoundFont file: an SF2 player plays those");
                return;
            }
            (false, true) => {
                self.status = format!("{} plays SoundFont files (.sf2)", self.module_name(module));
                return;
            }
            (false, false) => {}
        }
        // A long file stays on the disk.
        if self.plays_files(module) {
            return self.load_long_file(module, slot, path);
        }
        self.status = format!("Loading {name}");
        let sings = self.sings_again(module);
        self.job(move || {
            // It takes a moment to find the notes of a long recording, so it is done here.
            let result = read_sample(&path, &name).inspect(|(_, sound, _)| {
                if sings {
                    noot_engine::find_notes(sound);
                }
            });
            Done::Sample { session, module, slot, path, name, result }
        });
    }

    /// Reads a sample file for the bench of the sample editor.
    pub(crate) fn load_to_bench(&mut self, path: PathBuf) {
        let session = self.session;
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        self.status = format!("Loading {name}");
        self.job(move || Done::ForBench { session, result: read_sample(&path, &name), path, name });
    }

    /// A sample that has been read or made goes into the project and into a slot of a module.
    pub(crate) fn sample_into_slot(
        &mut self,
        module: Id,
        slot: usize,
        label: &str,
        stored: StoredSample,
        sound: Arc<Sample>,
        sample: SampleRef,
    ) {
        self.samples.insert(stored.hash.clone(), sound);
        if !self.unsaved.iter().any(|s| s.hash == stored.hash) {
            self.unsaved.push(Arc::new(stored));
        }
        // A recording of a voice is taken to be in the tempo of the song.
        let sung_at = self.sung_at(module);
        self.edit(label, |e| {
            e.change_module(module, |m| {
                if let Some(slot) = m.samples.get_mut(slot) {
                    *slot = Some(sample);
                }
                if let Some((param, tempo)) = sung_at {
                    m.params[param] = tempo;
                    (m.by_hand, m.cuts) = (Vec::new(), Vec::new());
                }
            })
        });
    }

    pub(crate) fn plays_sound_fonts(&self, module: Id) -> bool {
        self.doc.module(module).is_some_and(|m| m.kind == SF2_PLAYER)
    }

    /// Reads one instrument out of a SoundFont file for an SF2 player: `instrument` is its
    /// place in the list of the file. Its sound goes into the project as a sample.
    pub(crate) fn load_instrument(&mut self, module: Id, path: PathBuf, instrument: usize) {
        let session = self.session;
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        self.status = format!("Reading {name}");
        self.job(move || {
            let read = || {
                let mut file = std::fs::File::open(&path).map_err(|e| e.to_string())?;
                let font = noot_storage::sf2::SoundFont::read(&mut file)?;
                let chosen = font.instruments().nth(instrument).ok_or("it has no such instrument")?.name.clone();
                let (sound, zones) = font.instrument(&mut file, instrument)?;
                let bytes = noot_storage::encode(&sound);
                let hash = noot_storage::hash(&bytes);
                let file = path.to_string_lossy().into_owned();
                let sample = SampleRef { hash: hash.clone(), name: chosen.clone(), zones, file, ..Default::default() };
                Ok((StoredSample { hash, name: chosen, bytes }, Arc::new(sound), sample))
            };
            Done::Sample { session, module, slot: 0, result: read(), path, name }
        });
    }

    /// Another instrument of the SoundFont file that the instrument of a module came out of.
    pub(crate) fn choose_instrument(&mut self, module: Id, instrument: usize) {
        let file = self.doc.module(module).and_then(|m| m.samples.first()?.as_ref()).map(|sample| sample.file.clone());
        match file.filter(|file| !file.is_empty()) {
            Some(file) => self.load_instrument(module, PathBuf::from(file), instrument),
            None => self.status = "Load a SoundFont file first: its instruments are listed then".into(),
        }
    }

    /// The instruments of a SoundFont file, once they have been read: for the panel of the
    /// SF2 player that is selected, which lists them.
    pub fn instruments(&self, file: &str) -> Option<&Result<Vec<crate::Instrument>, String>> {
        self.sound_fonts.get(file)?.as_ref()
    }

    /// Reads the instruments of the SoundFont file of the selected module, if that has not
    /// been done yet.
    pub(crate) fn list_instruments(&mut self) {
        let crate::Selected::Module(id) = self.view.selected else { return };
        let sample = self.doc.module(id).and_then(|m| m.samples.first()?.as_ref());
        let Some(file) = sample.map(|s| s.file.clone()).filter(|f| !f.is_empty() && !self.sound_fonts.contains_key(f))
        else {
            return;
        };
        self.sound_fonts.insert(file.clone(), None);
        self.job(move || {
            let read = || {
                let mut opened = std::fs::File::open(&file).map_err(|e| e.to_string())?;
                Ok(noot_storage::sf2::SoundFont::read(&mut opened)?.instruments().cloned().collect())
            };
            Done::Instruments { result: read(), file }
        });
    }

    pub(crate) fn save(&mut self, path: PathBuf) {
        if self.ask_about_bench(&path) {
            return;
        }
        self.status = format!("Saving {}", path.display());
        self.write_file(path, false);
    }

    pub(crate) fn autosave(&mut self) {
        self.last_autosave = Instant::now();
        self.autosaved = self.changes;
        self.write_file(self.side_file(), true);
    }

    /// Writes the project to a file on another thread, from the document as it is now.
    pub(crate) fn write_file(&mut self, path: PathBuf, autosave: bool) {
        self.keep_states();
        let (session, changes) = (self.session, self.changes);
        let document = serde_json::to_value(&self.doc).expect("a document can always be written as JSON");
        let new = self.unsaved.clone();
        let beside = self.doc.samples_beside && !autosave;
        // Saving under a new name takes the samples of the old file along.
        let old = self.file.clone().filter(|old| !autosave && *old != path);
        // A file under a name that is not this project's is written whole to one side and then
        // moved into place: whatever was there is replaced, and never left half written.
        let whole = autosave || self.file.as_ref() != Some(&path);
        let kept = if whole { 0 } else { self.steps_in_file };
        let to_text = |step: &HistoryStep| serde_json::to_string(step).expect("a step can always be written as JSON");
        let steps: Vec<String> = self.history.done[kept..].iter().map(to_text).collect();
        if !autosave {
            self.steps_being_written = Some(self.history.done.len());
        }
        let snapshots = self.stored_snapshots();
        let sweep = self.sweep && !autosave;
        self.job(move || {
            let write = || -> Result<Vec<String>, String> {
                let from_old = match &old {
                    Some(old) => noot_storage::samples(old).map_err(|e| e.to_string())?.0,
                    None => Vec::new(),
                };
                let samples: Vec<&StoredSample> = from_old.iter().chain(new.iter().map(|s| &**s)).collect();
                let target = if whole { path.with_extension("writing") } else { path.clone() };
                if whole {
                    std::fs::create_dir_all(target.parent().unwrap_or(Path::new("."))).map_err(|e| e.to_string())?;
                    let _ = std::fs::remove_file(&target);
                }
                let parts = noot_storage::Parts {
                    samples: Some(noot_storage::Samples { new: &samples, beside }),
                    history: Some(noot_storage::Steps { kept, new: &steps }),
                    snapshots: Some(&snapshots),
                    sweep,
                };
                noot_storage::save_with(&target, &document, parts).map_err(|e| e.to_string())?;
                if whole {
                    std::fs::rename(&target, &path).map_err(|e| e.to_string())?;
                }
                Ok(new.iter().map(|s| s.hash.clone()).collect())
            };
            let result = write();
            let hashes = result.clone().unwrap_or_default();
            Done::Saved { session, path, changes, autosave, swept: sweep, hashes, result: result.map(|_| ()) }
        });
    }

    fn remember(&mut self, path: &Path) {
        self.settings.recent.retain(|recent| recent != path);
        self.settings.recent.insert(0, path.into());
        self.settings.recent.truncate(RECENT);
        self.save_settings();
    }

    /// Takes in the result of a background job.
    pub(crate) fn finish(&mut self, done: Done) {
        self.take_in(done);
        // What a job brings can take the place of what the view points at, as an action can.
        self.keep_view_in_step();
    }

    fn take_in(&mut self, done: Done) {
        match done {
            Done::ModuleFiles(files) => self.found_module_files(files),
            Done::Plugins(files) => self.found_plugins(files),
            Done::Sample { session, module, slot, path, name, result } if session == self.session => match result {
                Ok((stored, sound, sample)) => {
                    // A sample with zones is an instrument out of a SoundFont file.
                    let label = match sample.zones.is_empty() {
                        true => format!("Load {name} into {}", self.module_name(module)),
                        false => format!("Choose {} for {}", sample.name, self.module_name(module)),
                    };
                    let looped = sample.loop_points.is_some();
                    self.sample_into_slot(module, slot, &label, stored, sound, sample);
                    self.remember_sample(&path);
                    if looped {
                        self.status = self.says_of_a_loop(module, &name);
                    }
                }
                Err(why) => self.status = format!("{name} was not loaded: {why}"),
            },
            Done::Beats { session, hash, found } if session == self.session => self.found_beats(hash, found),
            Done::SampleStems { session, serial, bench, hash, label, all, result } if session == self.session => {
                self.stems_made((serial, bench, hash), label, all, result)
            }
            Done::ModelFetched(result) => self.model_fetched(result),
            Done::ForBench { session, path, name, result } if session == self.session => match result {
                Ok((stored, sound, sample)) => {
                    self.sample_onto_bench(stored, sound, sample);
                    self.remember_sample(&path);
                }
                Err(why) => self.status = format!("{name} was not loaded: {why}"),
            },
            Done::RecordedInto { session, module, slot, label, stored, sound, sample } if session == self.session => {
                // It is the playing of a switch, so it is done with the lock on too.
                self.as_played(|app| app.sample_into_slot(module, slot, &label, stored, sound, sample));
            }
            Done::LongFile { session, slot, path, result } if session == self.session => {
                self.long_file_read(slot, path, result)
            }
            Done::GroupSaved(says) => {
                self.status = says;
                self.look_for_items();
            }
            Done::Samples { session, loaded, kept, problems } if session == self.session => {
                self.samples.extend(loaded);
                self.unsaved.extend(kept.into_iter().map(Arc::new));
                if !problems.is_empty() {
                    self.status = format!("Some samples were not loaded: {}", problems.join(", "));
                }
                let missing = self.missing_kinds();
                if !missing.is_empty() {
                    self.status = format!("It plays without the modules that are not here: {}", missing.join(", "));
                }
                self.sync();
            }
            Done::Saved { session, path, changes, autosave, swept, hashes, result } if session == self.session => {
                match result {
                    Ok(()) if autosave => {}
                    Ok(()) => {
                        self.sweep &= !swept;
                        // The autosaved copy is out of date now, under the old name and the new one.
                        let _ = std::fs::remove_file(self.side_file());
                        self.unsaved.retain(|sample| !hashes.contains(&sample.hash));
                        (self.saved, self.autosaved, self.file) = (changes, changes, Some(path.clone()));
                        self.steps_in_file = self.steps_being_written.take().unwrap_or(0);
                        let _ = std::fs::remove_file(self.side_file());
                        self.remember(&path);
                        self.status = format!("Saved {}", self.name());
                    }
                    Err(why) if autosave => self.status = format!("Autosave failed: {why}"),
                    Err(why) => {
                        self.steps_being_written = None;
                        let title = format!("{} was not saved", path.file_name().unwrap_or_default().to_string_lossy());
                        self.dialog = Some(Dialog::message(title, why));
                    }
                }
            }
            Done::Loop(kept) if kept.session == self.session => self.loop_kept(kept),
            Done::Recorded { path, result } => self.recording_written(path, result),
            Done::Copied { path, result } => {
                let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
                match result {
                    Ok(()) => self.status = format!("Saved a copy without history as {name}"),
                    Err(why) => self.dialog = Some(Dialog::message(format!("{name} was not saved"), why)),
                }
            }
            Done::Rendered { file, rate, result } => self.rendered(file, rate, result),
            Done::MidiWritten { path, result } => self.midi_written(&path, result),
            Done::Frozen { session, module, was, path, result } => self.froze(session, module, &was, path, result),
            Done::Stems { folder, rate, result } => self.stems_rendered(folder, rate, result),
            Done::Resampled { session, name, result } => self.resampled(session, name, result),
            Done::Instruments { file, result } => {
                self.sound_fonts.insert(file, Some(result));
            }
            Done::Found(items) => self.browser.items = items,
            Done::Heard { path, sound } => self.read_to_be_heard(path, sound),
            _ => {}
        }
    }

    pub(crate) fn ask_to_discard(&mut self, action: Action) {
        let then = match &action {
            Action::Quit => "Leave",
            Action::CreateProject { .. } => "Start a new project",
            _ => "Open the other project",
        };
        self.dialog = Some(Dialog {
            title: format!("{} has changes that are not saved", self.name()),
            text: "They will be lost.".into(),
            choices: vec![
                (format!("{then} and lose them"), Action::Discard(Box::new(action))),
                ("Go back".into(), Action::CloseDialog),
            ],
        });
    }

    pub(crate) fn browse(&mut self, purpose: Purpose) {
        let remembered = match purpose {
            Purpose::Sample { .. } | Purpose::SampleCopy | Purpose::Bench | Purpose::Stem => {
                self.settings.samples.clone()
            }
            // A folder for the presets of each kind of module.
            Purpose::Preset { module } => {
                self.doc.module(module).map(|m| self.presets().join(&m.kind)).inspect(|folder| {
                    let _ = std::fs::create_dir_all(folder);
                })
            }
            // The files of the model are where the user put them: the list starts at home.
            Purpose::Model => None,
            // The folder the render would go to, or the nearest one above it that is there.
            Purpose::Render => self.render_file().ancestors().skip(1).find(|f| f.is_dir()).map(PathBuf::from),
            _ => self.settings.projects.clone(),
        };
        let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| "/".into());
        let zips = self.opens_zip_files(&purpose);
        let there = |folder: PathBuf| match noot_storage::zip::through(&folder) {
            // A folder of a zip file is listed where a sample is loaded. A list for
            // something else starts at the folder that the zip file is in.
            Some((zip, _)) if !zips => zip.parent().map(PathBuf::from),
            Some(_) => Some(folder),
            // So it is with a tracker file.
            None if tracker::is_there(&folder) && !zips => folder.parent().map(PathBuf::from),
            None => Some(folder).filter(|folder| folder.is_dir() || tracker::is_there(folder)),
        };
        let folder = remembered.and_then(there).unwrap_or(home.clone());
        // The files that were loaded last, of the kind that this list loads. One that is
        // gone is left out.
        let is_there = |file: &&PathBuf| {
            file.exists() || noot_storage::zip::through(file).is_some() || tracker::through(file).is_some()
        };
        let lately = self.settings.recent_samples.iter().filter(|file| self.lists(&purpose, file)).filter(is_there);
        let recent = lately.cloned().collect();
        self.picker = Some(Picker {
            purpose,
            folder: PathBuf::new(),
            entries: Vec::new(),
            chosen: None,
            recent,
            problem: String::new(),
        });
        self.show_folder(folder);
        // What is remembered can be a folder of a zip file that has changed since.
        if self.picker.as_ref().is_some_and(|picker| picker.folder.as_os_str().is_empty()) {
            self.show_folder(home);
        }
    }

    /// True for a file list in which a zip file is a folder: one that loads a sample into
    /// the project. A voice bank can be a zip file itself, and a SoundFont file or a long
    /// file is read from the disk again later.
    fn opens_zip_files(&self, purpose: &Purpose) -> bool {
        match purpose {
            Purpose::Sample { module, .. } => {
                !(self.plays_sound_fonts(*module) || self.sings_with_a_bank(*module) || self.plays_files(*module))
            }
            Purpose::Bench | Purpose::Stem => true,
            _ => false,
        }
    }

    /// True for a file that the file list for this purpose shows, by its name.
    fn lists(&self, purpose: &Purpose, file: &Path) -> bool {
        let ends_in = |ending: &str| file.extension().is_some_and(|x| x.eq_ignore_ascii_case(ending));
        match purpose {
            Purpose::Sample { module, .. } if self.plays_sound_fonts(*module) => ends_in(SOUND_FONT),
            // A voice bank is a folder, or a zip file of one.
            Purpose::Sample { module, .. } if self.sings_with_a_bank(*module) => ends_in("zip") || file.is_dir(),
            Purpose::Sample { .. } | Purpose::Bench | Purpose::Stem => {
                // A sample of a tracker file has no ending that says what it is.
                let in_tracker = self.opens_zip_files(purpose) && file.parent().is_some_and(tracker::is_tracker_file);
                is_sound_file(file) || in_tracker
            }
            Purpose::Model => ends_in("onnx"),
            Purpose::SampleCopy => crate::format_of(file) == Some(crate::Format::Wav),
            Purpose::Render => crate::format_of(file).is_some(),
            Purpose::Preset { .. } => file.extension().is_some_and(|x| x == crate::PRESET),
            Purpose::ImportMidi | Purpose::ExportMidi => ends_in(MIDI_FILE) || ends_in("midi"),
            _ => ends_in(PROJECT),
        }
    }

    pub(crate) fn show_folder(&mut self, folder: PathBuf) {
        let Some(purpose) = self.picker.as_ref().map(|picker| picker.purpose.clone()) else { return };
        let zips = self.opens_zip_files(&purpose);
        // What is in the folder: each name, and true for a folder. Where a sample is loaded,
        // a zip file is a folder too, and so is each folder in it. So is a tracker file: what
        // is in it are its samples, in the order that they have in the file.
        let in_tracker = zips && tracker::is_there(&folder);
        let opens = |name: &Path| name.extension().is_some_and(|x| x.eq_ignore_ascii_case("zip"));
        let opens = |name: &Path| zips && (opens(name) || tracker::is_tracker_file(name));
        let inside = match noot_storage::zip::through(&folder).filter(|_| zips) {
            _ if in_tracker => tracker::folder(&folder).map(|names| names.into_iter().map(|n| (n, false)).collect()),
            Some((zip, inside)) => noot_storage::zip::folder(&zip, &inside)
                .map(|inside| inside.into_iter().map(|(name, folder)| (folder || opens(Path::new(&name)), name)))
                .map(|inside| inside.map(|(folder, name)| (name, folder)).collect())
                .map_err(|why| format!("{} {why}", zip.file_name().unwrap_or_default().to_string_lossy())),
            None => std::fs::read_dir(&folder).map_err(|e| format!("{}: {e}", folder.display())).map(|entries| {
                let entry = |e: std::fs::DirEntry| {
                    let path = e.path();
                    (e.file_name().to_string_lossy().into_owned(), path.is_dir() || (path.is_file() && opens(&path)))
                };
                entries.flatten().map(entry).collect()
            }),
        };
        match inside {
            Ok(inside) => {
                // `__MACOSX` is what a Mac adds to a zip file: nothing in it is a sound.
                let shown = |(name, is_folder): &(String, bool)| {
                    let wanted = *is_folder || self.lists(&purpose, &folder.join(name));
                    in_tracker || (wanted && !name.starts_with('.') && name != "__MACOSX")
                };
                let inside: Vec<(String, bool)> = inside;
                let mut entries: Vec<Entry> =
                    inside.into_iter().filter(shown).map(|(name, folder)| Entry { name, folder }).collect();
                if !in_tracker {
                    entries.sort_by_key(|e| (!e.folder, e.name.to_lowercase()));
                }
                // What was chosen and heard in the folder before is left behind.
                self.stop_file();
                let picker = self.picker.as_mut().expect("it was there a moment ago");
                (picker.folder, picker.entries) = (folder, entries);
                (picker.chosen, picker.problem) = (None, String::new());
            }
            Err(why) => {
                self.picker.as_mut().expect("it was there a moment ago").problem = why.clone();
                self.status = why;
            }
        }
    }

    /// The file list goes away, and so does a sound that it plays.
    pub(crate) fn close_picker(&mut self) {
        if self.picker.take().is_some_and(|picker| picker.loads_a_sample()) {
            self.stop_file();
        }
    }

    /// The user has picked a file in the file list.
    pub(crate) fn choose(&mut self, path: PathBuf) {
        let Some(picker) = self.picker.take() else { return };
        if picker.loads_a_sample() {
            self.stop_file();
        }
        let folder = path.parent().map(PathBuf::from);
        match picker.purpose {
            Purpose::Sample { module, slot } => {
                self.settings.samples = folder;
                self.run(Action::LoadSample { module, slot, path });
            }
            Purpose::Bench => {
                self.settings.samples = folder;
                self.run(Action::LoadToBench(path));
            }
            Purpose::Stem => {
                self.settings.samples = folder;
                self.run(Action::LoadStemFile(path));
            }
            Purpose::Model => self.run(Action::LoadModelFiles(path)),
            Purpose::SampleCopy => {
                self.settings.samples = folder;
                let wav = path.extension().is_some_and(|x| x.eq_ignore_ascii_case("wav"));
                let named = if wav { path } else { with_ending(path, "wav") };
                if named.exists() {
                    let name = named.file_name().unwrap_or_default().to_string_lossy().into_owned();
                    self.dialog = Some(Dialog {
                        title: format!("{name} is already there"),
                        text: "Saving will replace it with the sample as it is in the editor.".into(),
                        choices: vec![
                            ("Replace it".into(), Action::SaveSampleCopy(named)),
                            ("Go back".into(), Action::CloseDialog),
                        ],
                    });
                } else {
                    self.run(Action::SaveSampleCopy(named));
                }
            }
            Purpose::Preset { module } => {
                let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
                let ending = format!(".{}", crate::PRESET);
                let named = path.with_file_name(format!("{}{ending}", name.trim_end_matches(&ending)));
                if named.exists() {
                    self.dialog = Some(Dialog {
                        title: format!("The preset {} is already there", name.trim_end_matches(&ending)),
                        text: "Saving will replace it with the settings of this module.".into(),
                        choices: vec![
                            ("Replace it".into(), Action::SavePreset { module, path: named }),
                            ("Go back".into(), Action::CloseDialog),
                        ],
                    });
                } else {
                    self.run(Action::SavePreset { module, path: named });
                }
            }
            Purpose::ImportMidi => self.run(Action::ImportMidi(path)),
            Purpose::ExportMidi => {
                let midi = path.extension().is_some_and(|x| x.eq_ignore_ascii_case(MIDI_FILE));
                let named = if midi { path } else { with_ending(path, MIDI_FILE) };
                if named.exists() {
                    let name = named.file_name().unwrap_or_default().to_string_lossy().into_owned();
                    self.dialog = Some(Dialog {
                        title: format!("{name} is already there"),
                        text: "Writing will replace it with the notes of this song.".into(),
                        choices: vec![
                            ("Replace it".into(), Action::ExportMidi(named)),
                            ("Go back".into(), Action::CloseDialog),
                        ],
                    });
                } else {
                    self.run(Action::ExportMidi(named));
                }
            }
            Purpose::Open => {
                self.settings.projects = folder;
                self.run(Action::Open(path));
            }
            Purpose::Render => {
                // A name that ends in a file type asks for that file type.
                if let Some(format) = crate::format_of(&path) {
                    self.render.options.format = format;
                }
                self.render.options.file = Some(path);
                let options = self.render.options.clone();
                self.set_render(options);
            }
            Purpose::Copy => {
                self.settings.projects = folder;
                let named =
                    if path.extension().is_some_and(|x| x == PROJECT) { path } else { with_ending(path, PROJECT) };
                if named.exists() && self.file.as_ref() != Some(&named) {
                    let name = named.file_name().unwrap_or_default().to_string_lossy().into_owned();
                    self.dialog = Some(Dialog {
                        title: format!("{name} is already there"),
                        text: "Saving will replace it with a copy of this project without its history.".into(),
                        choices: vec![
                            ("Replace it".into(), Action::SaveCopy(named)),
                            ("Go back".into(), Action::CloseDialog),
                        ],
                    });
                } else {
                    self.run(Action::SaveCopy(named));
                }
            }
            Purpose::SaveAs => {
                self.settings.projects = folder;
                let named =
                    if path.extension().is_some_and(|x| x == PROJECT) { path } else { with_ending(path, PROJECT) };
                if named.exists() && self.file.as_ref() != Some(&named) {
                    let name = named.file_name().unwrap_or_default().to_string_lossy().into_owned();
                    self.dialog = Some(Dialog {
                        title: format!("{name} is already there"),
                        text: "Saving will replace it with this project.".into(),
                        choices: vec![
                            ("Replace it".into(), Action::SaveAs(named)),
                            ("Go back".into(), Action::CloseDialog),
                        ],
                    });
                } else {
                    self.run(Action::SaveAs(named));
                }
            }
        }
        self.save_settings();
    }
}
