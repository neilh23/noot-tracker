//! The program with no window and no sound card, for the tests to drive.
#![allow(dead_code)]

use noot_app::{Action, App, Audio, LiveInput, Offline, Selected};
use noot_doc::{Cell, Id};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

pub const RATE: usize = 48_000;
/// At the 120 beats a minute of a new project.
pub const BEAT: usize = 24_000;
pub const ROW: usize = BEAT / 4;

pub struct Studio {
    pub app: App,
    pub live: Arc<LiveInput>,
    audio: Offline,
    /// A folder of its own for settings and files.
    pub folder: PathBuf,
}

static COUNT: AtomicU32 = AtomicU32::new(0);

impl Studio {
    /// A new session in a folder of its own.
    pub fn new() -> Self {
        let name = format!("studio-{}-{}", std::process::id(), COUNT.fetch_add(1, Relaxed));
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        Self::in_folder(folder)
    }

    /// A session that finds the settings and files another session left in `folder`.
    pub fn in_folder(folder: PathBuf) -> Self {
        Self::with_sound_card(folder, |offline| Box::new(offline))
    }

    /// A session whose sound card is made of the one the tests play through, to say of
    /// itself what a test needs it to.
    pub fn with_sound_card(folder: PathBuf, card: impl FnOnce(Offline) -> Box<dyn Audio>) -> Self {
        let (audio, live) = (Offline::default(), Arc::new(LiveInput::default()));
        live.set_enabled(true);
        let mut app =
            App::new(noot_modules::MODULES.to_vec(), card(audio.clone()), folder.join("config"), live.clone());
        // The temporary files of the bench of the sample editor, where the next session finds them.
        app.keep_bench_files_in(folder.join("bench"));
        // A test does not find the Demucs that this computer can have, nor its Stem Fission
        // and the models that Stem Fission has fetched.
        app.demucs_program = folder.join("no-demucs");
        app.fission_program = folder.join("no-stem-fission");
        app.fission_models = folder.join("no-models");
        Self { app, live, audio, folder }
    }

    pub fn run(&mut self, action: Action) {
        self.app.run(action);
    }

    /// Starts a new project with nothing in it but the sound card output.
    pub fn start_empty(&mut self) {
        self.run(Action::CreateProject { template: noot_app::EMPTY, name: String::new(), beside: false });
    }

    /// Presses each key in turn: "Ctrl+Z".
    pub fn keys(&mut self, keys: &[&str]) {
        for key in keys {
            assert!(self.app.key(key), "{key} does nothing here");
        }
    }

    /// Adds a module of this kind and returns it. It is left selected.
    pub fn add(&mut self, kind: &str) -> Id {
        self.run(Action::AddModule { kind: kind.into(), pos: [0.0, 0.0] });
        match self.app.view.selected {
            Selected::Module(id) => id,
            _ => panic!("no {kind} was added: {}", self.app.status),
        }
    }

    /// The module the project starts with.
    pub fn main_out(&self) -> Id {
        self.app.doc().modules.iter().find(|m| m.kind == "noot.out").unwrap().id
    }

    /// The output of a group.
    pub fn out_of(&self, group: Id) -> Id {
        self.app.doc().out_of(group).unwrap()
    }

    /// Adds a module of this kind, wired to the main output.
    pub fn add_wired(&mut self, kind: &str) -> Id {
        let id = self.add(kind);
        self.run(Action::AddLink { from: id, to: self.main_out() });
        self.run(Action::Select(Selected::Module(id)));
        id
    }

    /// The next `frames` of the left side of what the sound card would be sent.
    pub fn sound(&mut self, frames: usize) -> Vec<f32> {
        self.app.tick();
        self.audio.render(frames).chunks(2).map(|frame| frame[0]).collect()
    }

    /// The next `frames` as the sound card gets them: a value for each of its channels in turn.
    pub fn with_headphones(&mut self, frames: usize) -> Vec<f32> {
        self.audio.with_headphones(frames)
    }

    /// The left side of what the sound card would be sent while this comes in from it, on
    /// both sides.
    pub fn with(&mut self, sound_in: &[f32]) -> Vec<f32> {
        let mut out = Vec::new();
        for part in sound_in.chunks(1024) {
            self.app.tick();
            let both: Vec<f32> = part.iter().flat_map(|x| [*x; 2]).collect();
            out.extend(self.audio.with(&both).chunks(2).map(|frame| frame[0]));
        }
        self.app.tick();
        out
    }

    /// The left side of one block of `frames`, which the sound card says starts at `now`
    /// nanoseconds.
    pub fn block_at(&mut self, frames: usize, now: u64) -> Vec<f32> {
        self.app.tick();
        self.audio.block_at(frames, now).chunks(2).map(|frame| frame[0]).collect()
    }

    /// Lets what was just added or taken away fade in or out.
    pub fn settle(&mut self) {
        self.sound(1024);
        self.sound(1024);
    }

    /// The cell at a row of a track of the pattern in the editor.
    pub fn cell(&self, track: usize, row: u32) -> Cell {
        self.app.pattern().unwrap().tracks[track].cells.get(&row).copied().unwrap_or_default()
    }

    /// Writes a wav file of a steady level into the session's folder.
    pub fn wav(&self, name: &str, level: f32, frames: usize) -> PathBuf {
        let path = self.folder.join(name);
        let spec = hound::WavSpec {
            channels: 1,
            sample_rate: RATE as u32,
            bits_per_sample: 32,
            sample_format: hound::SampleFormat::Float,
        };
        let mut wav = hound::WavWriter::create(&path, spec).unwrap();
        (0..frames).for_each(|_| wav.write_sample(level).unwrap());
        wav.finalize().unwrap();
        path
    }
}

/// Writes a shell script that can be run at once. A shell writes it, so that the test never
/// has the file open to write. With the file open here, a test that starts a program at the
/// same moment takes the open file along for a moment, and the script is then "busy".
#[cfg(unix)]
pub fn script(path: &Path, text: &str) {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let write = "cat > \"$0\" && chmod 755 \"$0\"";
    let mut shell = Command::new("sh").args(["-c", write]).arg(path).stdin(Stdio::piped()).spawn().unwrap();
    shell.stdin.take().unwrap().write_all(text.as_bytes()).unwrap();
    assert!(shell.wait().unwrap().success());
}

pub fn peak(sound: &[f32]) -> f32 {
    sound.iter().fold(0.0, |peak, s| peak.max(s.abs()))
}

/// The biggest step from one frame to the next. A click is a big one.
pub fn biggest_step(sound: &[f32]) -> f32 {
    sound.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max)
}
