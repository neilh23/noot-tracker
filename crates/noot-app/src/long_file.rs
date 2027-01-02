//! Long sound files, which a long file player plays from the disk (`part::FILE`). The
//! program does not hold their sound. It knows where each file is, how long it is, and the
//! lows and highs of its wave, which is enough to draw it.

use crate::App;
use crate::files::Done;
use noot_core::{TICKS_PER_BEAT, Tick};
use noot_doc::{ChangeTo, Id, SampleRef};
use noot_module_api::part;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// How many frames of a long file go into one low and one high of its wave.
const RUN: usize = 1024;

/// What the program knows of a long file.
pub struct LongFile {
    pub frames: u64,
    /// How many frames go by in a second.
    pub rate: f64,
    pub channels: u32,
    /// The lowest and the highest value of each run of `RUN` frames, over all channels.
    peaks: Vec<(f32, f32)>,
}

impl LongFile {
    /// Reads a wav file from end to end, once, without keeping its sound.
    pub(crate) fn read(path: &Path) -> Result<Self, String> {
        let mut wav = hound::WavReader::open(path).map_err(|e| format!("not a wav file it can read ({e})"))?;
        let spec = wav.spec();
        let (frames, full) = (wav.duration() as u64, (1i64 << (spec.bits_per_sample - 1)) as f32);
        let values: Box<dyn Iterator<Item = f32>> = match spec.sample_format {
            hound::SampleFormat::Float => Box::new(wav.samples::<f32>().map(|x| x.unwrap_or(0.0))),
            hound::SampleFormat::Int => Box::new(wav.samples::<i32>().map(move |x| x.unwrap_or(0) as f32 / full)),
        };
        let mut peaks = Vec::with_capacity(frames as usize / RUN + 1);
        let (mut low, mut high, mut taken) = (f32::MAX, f32::MIN, 0);
        for value in values {
            (low, high, taken) = (low.min(value), high.max(value), taken + 1);
            if taken == RUN * spec.channels as usize {
                peaks.push((low, high));
                (low, high, taken) = (f32::MAX, f32::MIN, 0);
            }
        }
        if taken > 0 {
            peaks.push((low, high));
        }
        Ok(Self { frames, rate: spec.sample_rate as f64, channels: spec.channels as u32, peaks })
    }

    pub fn seconds(&self) -> f64 {
        self.frames as f64 / self.rate
    }

    /// The lowest and the highest the wave is between two times in the file, in seconds.
    /// Nothing before the file starts and after it ends.
    pub fn range(&self, seconds: Range<f64>) -> (f32, f32) {
        let run = |seconds: f64| (seconds.max(0.0) * self.rate / RUN as f64) as usize;
        let runs = run(seconds.start).min(self.peaks.len())..(run(seconds.end) + 1).min(self.peaks.len());
        if seconds.end <= 0.0 || runs.is_empty() {
            return (0.0, 0.0);
        }
        self.peaks[runs].iter().fold((f32::MAX, f32::MIN), |(low, high), (a, b)| (low.min(*a), high.max(*b)))
    }
}

impl App {
    /// True for a module that plays a long file from the disk: one with a file among its parts.
    pub fn plays_files(&self, module: Id) -> bool {
        let kind =
            self.doc.module(module).and_then(|m| self.kinds.iter().find(|kind| kind.descriptor.id.as_str() == m.kind));
        kind.is_some_and(|kind| kind.parts.as_slice().iter().any(|part| part.kind == part::FILE))
    }

    /// What is known of the long file of a module, once the file has been read through.
    pub fn long_file(&self, module: Id) -> Option<&Arc<LongFile>> {
        self.long_files.get(self.path_of_long_file(module)?)?.as_ref()?.as_ref().ok()
    }

    /// Why the long file of a module could not be read, if it could not.
    pub fn long_file_problem(&self, module: Id) -> Option<&str> {
        let read = self.long_files.get(self.path_of_long_file(module)?)?.as_ref()?;
        read.as_ref().err().map(String::as_str)
    }

    fn path_of_long_file(&self, module: Id) -> Option<&String> {
        let slot = self.doc.module(module).filter(|_| self.plays_files(module))?.samples.first()?.as_ref()?;
        Some(&slot.file)
    }

    /// Puts a long file in the slot of a module that plays one. The file stays where it is:
    /// the project keeps its path, and not its sound.
    pub(crate) fn load_long_file(&mut self, module: Id, slot: usize, path: PathBuf) {
        let session = self.session;
        self.status = format!("Reading {}", path.file_name().unwrap_or_default().to_string_lossy());
        self.job(move || Done::LongFile { session, slot: Some((module, slot)), result: LongFile::read(&path), path });
    }

    /// Reads through the long files of the project that have not been read yet: after a
    /// project is opened, and when a step that is undone brings a file back.
    pub(crate) fn read_long_files(&mut self) {
        let session = self.session;
        let players = self.doc.modules.iter().filter(|m| self.plays_files(m.id));
        let files = players.filter_map(|m| Some(m.samples.first()?.as_ref()?.file.clone()));
        let files = files.chain(self.doc.modules.iter().filter_map(|m| m.frozen.clone()));
        let new: Vec<String> = files.filter(|file| !file.is_empty() && !self.long_files.contains_key(file)).collect();
        for file in new {
            // None until it has been read, so that it is read once.
            self.long_files.insert(file.clone(), None);
            let path = PathBuf::from(file);
            self.job(move || Done::LongFile { session, slot: None, result: LongFile::read(&path), path });
        }
    }

    pub(crate) fn long_file_read(
        &mut self,
        slot: Option<(Id, usize)>,
        path: PathBuf,
        result: Result<LongFile, String>,
    ) {
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let file = path.to_string_lossy().into_owned();
        match (result, slot) {
            (Ok(read), Some((module, slot))) => {
                // The name it has among the samples: a file of another length is another file.
                let hash = noot_storage::hash(format!("{file}:{}", read.frames).as_bytes());
                self.long_files.insert(file.clone(), Some(Ok(Arc::new(read))));
                let sample = SampleRef { hash, name: name.clone(), file, ..Default::default() };
                self.edit(&format!("Load {name} into {}", self.module_name(module)), |e| {
                    e.change_module(module, |m| {
                        if let Some(slot) = m.samples.get_mut(slot) {
                            *slot = Some(sample);
                        }
                    })
                });
                self.remember_sample(&path);
            }
            (Ok(read), None) => {
                self.long_files.insert(file.clone(), Some(Ok(Arc::new(read))));
                // A frozen module was played itself until its recording was there.
                if self.doc.modules.iter().any(|m| m.frozen.as_ref() == Some(&file)) {
                    self.sync();
                }
            }
            // The slot is left as it was.
            (Err(why), Some(_)) => self.status = format!("{name} was not loaded: {why}"),
            // A file of the project that cannot be read: its player is silent, and says why.
            (Err(why), None) => {
                let frozen = self.doc.modules.iter().find(|m| m.frozen.as_ref() == Some(&file));
                self.status = match frozen {
                    Some(module) => format!("{name} was not found: {} plays itself, not frozen ({why})", module.name),
                    None => format!("{name} was not found: its long file player is silent ({why})"),
                };
                self.long_files.insert(file, Some(Err(why)));
            }
        }
    }

    /// The place the song reaches this many seconds after another place, at the tempos it
    /// has on the way.
    pub fn ticks_after(&self, start: Tick, seconds: f64) -> Tick {
        let lasts = |ticks: Tick, tempo: f64| ticks as f64 / TICKS_PER_BEAT as f64 * 60.0 / tempo;
        let tempos = self.doc.changes.iter().filter_map(|change| match change.to {
            ChangeTo::Tempo(tempo) => Some((change.tick, tempo)),
            ChangeTo::Signature(..) => None,
        });
        let (mut at, mut left, mut tempo) = (start, seconds, self.doc.tempo);
        for (tick, next) in tempos {
            if tick > at {
                if lasts(tick - at, tempo) >= left {
                    break;
                }
                (left, at) = (left - lasts(tick - at, tempo), tick);
            }
            tempo = next;
        }
        at + (left * tempo / 60.0 * TICKS_PER_BEAT as f64).ceil() as Tick
    }
}
