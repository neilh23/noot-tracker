//! Rendering the song to a file, or into a sample slot: what the render dialog holds, and
//! the pass that runs on another thread.

use crate::files::Done;
use crate::{App, Dialog, Selected};
use noot_core::{Sample, Tick};
use noot_doc::SampleRef;
pub use noot_render::{Depth, Format};
use noot_render::{Error, Rendered, Settings, Tail};
use noot_storage::StoredSample;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};

/// The part of the song that is rendered.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Range {
    Song,
    /// The selected block or section.
    Selection,
    Loop,
}

/// What the render dialog holds.
#[derive(Clone, Debug, PartialEq)]
pub struct RenderOptions {
    pub range: Range,
    pub format: Format,
    pub rate: u32,
    pub depth: Depth,
    pub dither: bool,
    pub normalise: bool,
    /// What rings on after the end is heard, for `tail_seconds` at the most.
    pub tail: bool,
    pub tail_seconds: f32,
    pub fade: bool,
    pub trim: bool,
    pub seamless: bool,
    /// A file for each module that makes a sound, or for each group of them, in a folder.
    pub stems: bool,
    /// Where the file goes. None is under the project's name, in `renders` beside it.
    pub file: Option<PathBuf>,
}

impl Default for RenderOptions {
    fn default() -> Self {
        Self {
            range: Range::Song,
            format: Format::Wav,
            rate: 48_000,
            depth: Depth::Bits24,
            dither: true,
            normalise: false,
            tail: true,
            tail_seconds: 8.0,
            fade: false,
            trim: true,
            seamless: false,
            stems: false,
            file: None,
        }
    }
}

pub const RATES: [u32; 4] = [44_100, 48_000, 88_200, 96_000];
const ENDINGS: [(Format, &str); 3] = [(Format::Wav, "wav"), (Format::Flac, "flac"), (Format::Ogg, "ogg")];

/// The render dialog, and the render that is going on.
#[derive(Default)]
pub struct Render {
    /// The dialog is open.
    pub open: bool,
    pub options: RenderOptions,
    /// How far the render has got, from 0 to 1 as the bits of a number, and the wish to stop it.
    pub(crate) job: Option<(Arc<AtomicU32>, Arc<AtomicBool>)>,
}

/// The file type that the ending of a name asks for.
pub fn format_of(file: &Path) -> Option<Format> {
    let ending = file.extension()?;
    ENDINGS.iter().find(|(_, known)| ending.eq_ignore_ascii_case(known)).map(|(format, _)| *format)
}

/// A length of time as minutes and seconds: `2:03`.
pub fn clock(seconds: f64) -> String {
    let whole = seconds.round() as u64;
    format!("{}:{:02}", whole / 60, whole % 60)
}

/// How long a render is, and how loud.
fn said_of(rendered: &Rendered, rate: u32) -> String {
    let length = clock(rendered.frames as f64 / rate as f64);
    match rendered.peak {
        peak if peak > 0.0 => format!("{length} long, peak {:.1} dB", 20.0 * peak.log10()),
        _ => format!("{length} long, all of it silent"),
    }
}

impl App {
    /// How far the render that is going on has got, from 0 to 1.
    pub fn render_progress(&self) -> Option<f32> {
        self.render.job.as_ref().map(|(done, _)| f32::from_bits(done.load(Relaxed)))
    }

    /// The stretch of the song that a range takes in, if there is anything there.
    pub fn render_range(&self, range: Range) -> Option<(Tick, Tick)> {
        let found = match (range, self.view.selected) {
            (Range::Song, _) => Some((0, self.doc.song_end())),
            (Range::Loop, _) => self.doc.loop_region,
            (Range::Selection, Selected::Block(id)) => {
                self.doc.lanes.iter().flat_map(|lane| &lane.blocks).find(|b| b.id == id).map(|b| (b.start, b.end()))
            }
            (Range::Selection, Selected::Marker(id)) => self.section(id),
            (Range::Selection, _) => None,
        };
        found.filter(|(from, to)| to > from)
    }

    /// How long a range lasts in seconds, without what rings on after it.
    pub fn range_seconds(&self, range: Range) -> Option<f64> {
        self.render_range(range).map(|(from, to)| self.seconds_at(to) - self.seconds_at(from))
    }

    /// The file a render is written to, with the ending of its file type.
    pub fn render_file(&self) -> PathBuf {
        let options = &self.render.options;
        let file = options.file.clone().unwrap_or_else(|| {
            let folder = match &self.file {
                Some(project) => project.with_file_name("renders"),
                None => std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| "/".into()),
            };
            folder.join(self.name())
        });
        let ending = ENDINGS.iter().find(|(format, _)| *format == options.format).unwrap().1;
        // A name may have a full stop of its own: "Low Tide v1.2".
        if format_of(&file).is_some() {
            file.with_extension(ending)
        } else {
            PathBuf::from(format!("{}.{ending}", file.display()))
        }
    }

    /// The folder the stems go to: named after the file that the whole song would be.
    pub fn stems_folder(&self) -> PathBuf {
        let file = self.render_file().with_extension("");
        PathBuf::from(format!("{} stems", file.display()))
    }

    /// The names of the stems that the song can be rendered in.
    pub fn stems(&self) -> Vec<String> {
        noot_render::stems(&self.doc, &self.kinds).into_iter().map(|stem| stem.name).collect()
    }

    /// The longest the render could be in seconds, and about how many bytes of file that is.
    /// A wav file is exactly that size, a flac file is smaller, an ogg file is near it.
    pub fn render_estimate(&self) -> Option<(f64, u64)> {
        let options = &self.render.options;
        let tail = if options.tail && !options.seamless { options.tail_seconds as f64 } else { 0.0 };
        let seconds = self.range_seconds(options.range)? + tail;
        let a_second = match (options.format, options.depth) {
            // What the encoder aims for when it is not told otherwise: 160 thousand bits a second.
            (Format::Ogg, _) => 20_000,
            (_, Depth::Bits16) => options.rate * 4,
            (Format::Flac, _) | (_, Depth::Bits24) => options.rate * 6,
            (_, Depth::Float32) => options.rate * 8,
        };
        Some((seconds, (seconds * a_second as f64) as u64))
    }

    pub(crate) fn show_render(&mut self) {
        if self.render_range(self.render.options.range).is_none() {
            self.render.options.range = Range::Song;
        }
        self.render.open = true;
    }

    pub(crate) fn set_render(&mut self, mut options: RenderOptions) {
        options.tail_seconds = options.tail_seconds.clamp(0.0, 60.0);
        // A flac file holds whole numbers only.
        if options.format == Format::Flac && options.depth == Depth::Float32 {
            options.depth = Depth::Bits24;
        }
        self.render.options = options;
    }

    pub(crate) fn stop_render(&mut self) {
        if let Some((_, stop)) = &self.render.job {
            stop.store(true, Relaxed);
        }
    }

    /// What a render of this range is called: the project, and the part of it.
    fn render_name(&self, range: Range) -> String {
        let part = match (range, self.view.selected) {
            (Range::Song, _) => None,
            (Range::Loop, _) => Some("loop".to_string()),
            (_, Selected::Marker(id)) => self.doc.markers.iter().find(|m| m.id == id).map(|m| m.name.clone()),
            (_, Selected::Block(id)) => {
                let block = self.doc.lanes.iter().flat_map(|lane| &lane.blocks).find(|b| b.id == id);
                block.and_then(|b| self.doc.pattern(b.pattern)).map(|p| p.name.clone())
            }
            _ => None,
        };
        [Some(self.name()), part].into_iter().flatten().collect::<Vec<_>>().join(" ")
    }

    /// Starts a render of what the dialog holds, to its file or into a sample slot.
    pub(crate) fn start_render(&mut self, to_slot: bool) {
        if self.render.job.is_some() {
            return;
        }
        let options = self.render.options.clone();
        let Some(range) = self.render_range(options.range) else {
            self.status = "There is nothing in that part of the song to render".into();
            return;
        };
        if to_slot && !self.kinds.iter().any(|kind| kind.descriptor.sample_slots > 0) {
            self.status = "There is no module that plays samples to put it in".into();
            return;
        }
        let settings = Settings {
            range,
            rate: options.rate,
            tail: options.tail.then_some(Tail { seconds: options.tail_seconds as f64, fade: options.fade }),
            trim: options.trim,
            seamless: options.seamless,
            normalise: options.normalise,
            // A sample is kept as a wav file.
            format: if to_slot { Format::Wav } else { options.format },
            depth: options.depth,
            dither: options.dither,
        };
        if options.stems && !to_slot && self.stems().is_empty() {
            self.status = "No module that makes a sound is heard: there are no stems".into();
            return;
        }
        let (done, stop) = (Arc::new(AtomicU32::new(0)), Arc::new(AtomicBool::new(false)));
        self.render.job = Some((done.clone(), stop.clone()));
        self.render.open = false;
        self.keep_states();
        let (doc, kinds, samples) = (self.doc.clone(), self.kinds.clone(), self.samples.clone());
        let (session, file, name) = (self.session, self.render_file(), self.render_name(options.range));
        let stems = self.stems_folder();
        self.status = format!("Rendering {name}");
        self.job(move || {
            let progress = |at: f32| {
                done.store(at.to_bits(), Relaxed);
                !stop.load(Relaxed)
            };
            let samples = |hash: &str| samples.get(hash).cloned();
            if to_slot {
                let result =
                    noot_render::pass(&doc, &kinds, &samples, &settings, &mut { progress }).map(|(mut sound, body)| {
                        noot_render::finish(&mut sound, body, &settings);
                        let bytes = noot_render::wav(&sound, &settings);
                        let sound = noot_storage::decode(&bytes).expect("this program reads the wav files it writes");
                        (StoredSample { hash: noot_storage::hash(&bytes), name: name.clone(), bytes }, sound)
                    });
                return Done::Resampled { session, name, result };
            }
            if options.stems {
                let ending = file.extension().unwrap_or_default().to_string_lossy();
                let result = noot_render::render_stems(&doc, &kinds, &samples, &settings, &stems, &ending, &progress);
                return Done::Stems { folder: stems, rate: settings.rate, result };
            }
            let folder = file.parent().unwrap_or(Path::new("/"));
            let result = std::fs::create_dir_all(folder)
                .map_err(|e| Error::Failed(format!("{}: {e}", folder.display())))
                .and_then(|()| noot_render::render(&doc, &kinds, &samples, &settings, &file, &mut { progress }));
            Done::Rendered { file, rate: settings.rate, result }
        });
    }

    pub(crate) fn rendered(&mut self, file: PathBuf, rate: u32, result: Result<Rendered, Error>) {
        self.render.job = None;
        let name = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
        match result {
            Ok(rendered) => self.status = format!("Rendered {name}: {}", said_of(&rendered, rate)),
            Err(why) => self.not_rendered(&name, why),
        }
    }

    pub(crate) fn stems_rendered(
        &mut self,
        folder: PathBuf,
        rate: u32,
        result: Result<(Vec<PathBuf>, Rendered), Error>,
    ) {
        self.render.job = None;
        let name = folder.file_name().unwrap_or_default().to_string_lossy().into_owned();
        match result {
            Ok((files, rendered)) => {
                let files = crate::counted(files.len(), "file");
                self.status = format!("Rendered {files} into {name}: {}", said_of(&rendered, rate));
            }
            Err(why) => self.not_rendered(&name, why),
        }
    }

    /// The render that was made for a sample slot is put in the first slot of a new module.
    pub(crate) fn resampled(&mut self, session: u64, name: String, result: Result<(StoredSample, Sample), Error>) {
        self.render.job = None;
        match result {
            Ok((stored, sound)) if session == self.session => {
                let sample = SampleRef {
                    hash: stored.hash.clone(),
                    name,
                    loop_points: None,
                    slices: Vec::new(),
                    original: String::new(),
                    ..Default::default()
                };
                self.samples.insert(stored.hash.clone(), Arc::new(sound));
                if !self.unsaved.iter().any(|s| s.hash == stored.hash) {
                    self.unsaved.push(Arc::new(stored));
                }
                let kind = self.kinds.iter().find(|kind| kind.descriptor.sample_slots > 0).unwrap().descriptor.id;
                // Below everything that is there.
                let lowest = self.doc.modules.iter().map(|m| m.pos[1]).fold(0.0, f32::max);
                self.add_module(kind.as_str(), [80.0, lowest + 140.0], Some(sample));
            }
            Ok(_) => {}
            Err(why) => self.not_rendered(&name, why),
        }
    }

    fn not_rendered(&mut self, name: &str, why: Error) {
        match why {
            Error::Stopped => self.status = format!("The render was stopped, so {name} was not made"),
            Error::Failed(why) => self.dialog = Some(Dialog::message(format!("{name} was not rendered"), why)),
        }
    }
}
