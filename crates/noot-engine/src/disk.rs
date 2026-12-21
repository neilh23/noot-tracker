//! The disk reader: it reads long sound files ahead of the place that is playing, into the
//! `Stream` of each (`stream.rs`). Where a sound card runs, the program gives it a thread of
//! its own (`ReadAhead::run`). Where none does, as in a render, the engine calls it as it
//! needs the sound.
//!
//! Nothing here is real-time code.
#![allow(clippy::disallowed_methods, clippy::disallowed_macros, clippy::disallowed_types)]

use crate::stream::{KEPT, Stream, frame_of, jump_of, word};
use std::cell::UnsafeCell;
use std::fs::File;
use std::io::BufReader;
use std::path::Path;
use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering::{Acquire, Release};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// The most frames that are read in one go.
const BATCH: u64 = 1 << 14;
/// How long the thread sleeps when every file has been read as far ahead as there is room.
/// With no file at all it sleeps ten times as long.
const NAP: Duration = Duration::from_millis(5);

/// One long file that is being read.
struct Reader {
    stream: Arc<Stream>,
    wav: hound::WavReader<BufReader<File>>,
    /// How many frames of the file go by in one frame of the engine.
    step: f64,
    /// The jump it is answering, and the next frame it reads, at the rate of the engine.
    jump: u64,
    at: u64,
    /// The frames of the file that the last read took, both sides of each in turn.
    source: Vec<f32>,
}

impl Reader {
    /// Reads one batch ahead, where there is room for it. False if there was nothing to do.
    fn read(&mut self) -> bool {
        let stream = self.stream.clone();
        let asked = stream.asked.load(Acquire);
        if jump_of(asked) != self.jump {
            (self.jump, self.at) = (jump_of(asked), frame_of(asked));
            // Nothing of this jump has been read yet.
            stream.read.store(word(self.jump, self.at), Release);
        }
        let left = stream.frames.saturating_sub(self.at);
        // The frames from here on that the audio thread has not finished with are not
        // written over.
        let room = KEPT.saturating_sub(self.at - stream.from.load(Acquire).min(self.at));
        let count = room.min(BATCH).min(left);
        // Many small reads are more work than a few large ones.
        if count == 0 || (count < BATCH / 2 && count < left) {
            return false;
        }
        // The frames of the file that are wanted. At another rate, the sound between two
        // frames is a curve through those two, the one before and the one after.
        let last = self.wav.duration().saturating_sub(1) as u64;
        let place = |frame: u64| frame as f64 * self.step;
        let (from, to) = match self.step == 1.0 {
            true => (self.at, self.at + count - 1),
            false => ((place(self.at) as u64).saturating_sub(1), (place(self.at + count - 1) as u64 + 2).min(last)),
        };
        let spec = self.wav.spec();
        let channels = spec.channels as usize;
        self.source.clear();
        if self.wav.seek(from as u32).is_ok() {
            let full = (1i64 << (spec.bits_per_sample - 1)) as f32;
            let mut values: Box<dyn Iterator<Item = f32>> = match spec.sample_format {
                hound::SampleFormat::Float => Box::new(self.wav.samples::<f32>().map(|x| x.unwrap_or(0.0))),
                hound::SampleFormat::Int => {
                    Box::new(self.wav.samples::<i32>().map(move |x| x.unwrap_or(0) as f32 / full))
                }
            };
            for _ in from..=to {
                let left = values.next().unwrap_or(0.0);
                // A file with one channel is heard on both sides. Of more than two, the
                // first two are played.
                let right = if channels > 1 { values.next().unwrap_or(0.0) } else { left };
                values.by_ref().take(channels.saturating_sub(2)).for_each(drop);
                self.source.extend([left, right]);
            }
        }
        // What could not be read is silent.
        self.source.resize((to + 1 - from) as usize * 2, 0.0);
        let source = &self.source;
        for frame in self.at..self.at + count {
            let sides = match self.step == 1.0 {
                true => [0, 1].map(|side| source[(frame - from) as usize * 2 + side]),
                false => {
                    let (whole, part) = (place(frame) as u64, place(frame).fract() as f32);
                    [0, 1].map(|side| {
                        let y = [0, 1, 2, 3].map(|n| {
                            source[((whole + n).saturating_sub(1).clamp(from, to) - from) as usize * 2 + side]
                        });
                        let bend =
                            2.0 * y[0] - 5.0 * y[1] + 4.0 * y[2] - y[3] + part * (3.0 * (y[1] - y[2]) + y[3] - y[0]);
                        y[1] + 0.5 * part * (y[2] - y[0] + part * bend)
                    })
                }
            };
            let at = (frame % KEPT) as usize * 2;
            unsafe { (*stream.kept[at].get(), *stream.kept[at + 1].get()) = (sides[0], sides[1]) };
        }
        self.at += count;
        stream.read.store(word(self.jump, self.at), Release);
        true
    }
}

/// The long files that are being read ahead. The engine and its controller each hold it.
/// The audio thread touches it only where no sound card runs.
#[derive(Clone, Default)]
pub struct ReadAhead(Arc<Mutex<Vec<Reader>>>);

impl ReadAhead {
    /// Opens a wav file to be played at the rate of the engine. It is read ahead for as long
    /// as what comes back is held.
    pub fn open(&self, path: &Path, rate: f64) -> Result<Arc<Stream>, String> {
        let wav = hound::WavReader::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let step = wav.spec().sample_rate as f64 / rate;
        let stream = Arc::new(Stream {
            kept: (0..KEPT * 2).map(|_| UnsafeCell::new(0.0)).collect(),
            frames: (wav.duration() as f64 / step).ceil() as u64,
            asked: AtomicU64::new(0),
            from: AtomicU64::new(0),
            read: AtomicU64::new(0),
        });
        let reader = Reader { stream: stream.clone(), wav, step, jump: 0, at: 0, source: Vec::new() };
        self.0.lock().unwrap().push(reader);
        Ok(stream)
    }

    /// Reads every file one batch further ahead, where there is room. False once there is
    /// nothing more to read.
    pub fn fill(&self) -> bool {
        let mut files = self.0.lock().unwrap();
        // A file that nobody else holds is no longer played.
        files.retain(|file| Arc::strong_count(&file.stream) > 1);
        files.iter_mut().fold(false, |any, file| file.read() | any)
    }

    /// The work of the disk reader thread, which the program starts where a sound card
    /// runs: it reads ahead until the engine and its controller have both gone.
    pub fn run(self) {
        while Arc::strong_count(&self.0) > 1 {
            if !self.fill() {
                let idle = self.0.lock().unwrap().is_empty();
                std::thread::sleep(if idle { NAP * 10 } else { NAP });
            }
        }
    }
}
