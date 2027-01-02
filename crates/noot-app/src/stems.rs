//! The stems of a sample on the bench: the parts of a mix, each a lane of the sample editor.

use crate::App;
use crate::files::{Done, wav_bytes};
use crate::sample::{Place, like, part_of, remade};
use crate::separator::Separator;
use noot_core::Sample;
use noot_doc::{BenchSample, Id, Stem};
use noot_storage::StoredSample;
use std::ops::Range;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};

/// Where the stems of a sample come from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StemWay {
    /// The files that another program made from the song.
    Files,
    /// What starts suddenly, and what sounds on.
    HitsAndTones,
    /// What is in the middle of a stereo mix, and what is at its sides.
    CentreAndSides,
    /// The voice, the drums, the bass and the rest, from the Spleeter model.
    Model,
    /// The same four, from the Demucs that is installed on the computer.
    Demucs,
    /// The same four, from the Stem Fission that is installed on the computer.
    Fission,
}

/// Each way with its name, what it needs, and what the dialog says about it.
pub const STEM_WAYS: [(StemWay, &str, &str, &str); 6] = [
    (
        StemWay::Model,
        "Spleeter model",
        "needs the model",
        "Four lanes: vocals, drums, bass and other, which is the rest. The model is from 2019: each stem has some of \
         the other sounds in it, and can sound thin or watery. It is good enough to sample from.",
    ),
    (
        StemWay::Demucs,
        "Demucs",
        "found on this computer",
        "Four lanes: vocals, drums, bass and other, cleaner than those of the Spleeter model. NootTracker runs the \
         Demucs that is installed on this computer, and reads its files back. This can take minutes. The first \
         time, Demucs fetches its own model from the internet. Its makers say that the licence of that model is not \
         clear: it was trained on music that was for research only.",
    ),
    (
        StemWay::Fission,
        "Stem Fission",
        "found on this computer",
        "Four lanes: vocals, drums, bass and other. NootTracker runs the Stem Fission that is installed on this \
         computer, and reads its files back. Its makers say that it needs a graphics card to be fast: without one \
         it can take a long time. It does not say how far it is. Its code and its models have the MIT licence.",
    ),
    (
        StemWay::Files,
        "Stem files",
        "needs the files",
        "The stems that another program or a web service made from this song. Each file is a lane. The files must be \
         as long as the sample.",
    ),
    (
        StemWay::HitsAndTones,
        "Hits and tones",
        "built in",
        "Two lanes: the hits (drums, plucks) and the tones (chords, bass, voice). It takes the drums out of a loop. \
         It does not tell instruments apart.",
    ),
    (
        StemWay::CentreAndSides,
        "Centre and sides",
        "built in",
        "Two lanes of a stereo mix: what is in the middle (often the voice, the kick and the bass together) and what \
         is at the sides.",
    ),
];

/// The two models of Stem Fission for four stems, the small one first: the name, what the
/// program is told, how much the program fetches for it the first time, and how many files
/// that is.
pub const FISSION_MODELS: [(&str, &str, &str, usize); 2] =
    [("Small", "v1-Small", "1.8 GB", 2), ("Large", "v1-Large", "4.1 GB", 4)];
/// Where Stem Fission fetches its models from.
pub const FISSION_PAGE: &str = "https://huggingface.co/facebook/stem-fission";

/// A stem file can be this much shorter or longer than the sample, in seconds: programs
/// round the length of what they write.
const NEAR: f64 = 0.1;

/// The dialog "Stems".
#[derive(Clone, Debug, PartialEq)]
pub struct StemsDialog {
    pub way: StemWay,
    /// The stems are made of the whole sample. Else of the selection, and they are silent
    /// outside it.
    pub whole: bool,
    /// The dialog shows what a fetch of the model brings and from where, and asks.
    pub ask: bool,
    /// Where Demucs is on this computer, when it was found. The dialog offers Demucs only then.
    pub demucs: Option<PathBuf>,
    /// The same for Stem Fission.
    pub fission: Option<PathBuf>,
    /// Stem Fission works with its large model. Else with its small one.
    pub large: bool,
}

/// Where the programs that are built on PyTorch keep the models that they fetch. Stem
/// Fission is one of them.
pub(crate) fn torch_checkpoints() -> PathBuf {
    let var = |name: &str| std::env::var_os(name).map(PathBuf::from);
    let home = var("HOME").or_else(|| var("USERPROFILE")).unwrap_or_default();
    let torch = var("TORCH_HOME").or_else(|| Some(var("XDG_CACHE_HOME")?.join("torch")));
    torch.unwrap_or_else(|| home.join(".cache/torch")).join("hub/checkpoints")
}

/// A lane of the sample editor: the sample itself, or one of its stems.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LaneView {
    /// Only the lanes with this are heard.
    pub solo: bool,
    /// The lane is not heard.
    pub mute: bool,
    /// The edits that keep the length work on the lane, and a send takes its pieces.
    pub tick: bool,
}

/// A switch on the head of a lane.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LaneSwitch {
    Solo,
    Mute,
    Tick,
}

/// Stems that are being made on another thread.
pub(crate) struct StemJob {
    serial: u64,
    /// What the status line and the dialog say is being done.
    doing: String,
    /// How far it is, from 0 to 1, as the bits of an f32.
    done: Arc<AtomicU32>,
    stop: Arc<AtomicBool>,
    started: std::time::Instant,
}

/// A stem as a job gives it back: its name, what is stored of it, and its sound.
pub(crate) type Made = (String, StoredSample, Sample);

/// What is stored of a sound, and the sound as the stored bytes give it back: in 16 bits,
/// each value is one of the steps 16 bits have.
fn stored(name: &str, sound: &Sample) -> Made {
    let bytes = noot_storage::encode(sound);
    let hash = noot_storage::hash(&bytes);
    let sound = noot_storage::decode(&bytes).expect("it was written a moment ago");
    (name.into(), StoredSample { hash, name: name.into(), bytes }, sound)
}

/// The two stems of a stereo sound: what is the same on both sides, and what is left of
/// each side.
fn centre_and_sides(sound: &Sample, part: Range<usize>) -> [Sample; 2] {
    let frames = sound.frames();
    let (left, right) = sound.data.split_at(frames);
    let mut centre = vec![0.0; 2 * frames];
    let mut sides = vec![0.0; 2 * frames];
    for frame in part {
        let middle = (left[frame] + right[frame]) / 2.0;
        (centre[frame], centre[frames + frame]) = (middle, middle);
        (sides[frame], sides[frames + frame]) = (left[frame] - middle, right[frame] - middle);
    }
    let mut made = [centre, sides].into_iter();
    [(); 2].map(|()| Sample { data: made.next().expect("there are two"), ..part_of(sound, 0..0) })
}

/// A piece of the kind of a sound, as a sound of its length: the piece at its part, and
/// silence around it. A piece that is a frame longer or shorter than the part is cut or filled.
pub(crate) fn in_place(piece: &Sample, sound: &Sample, part: &Range<usize>) -> Sample {
    let mut channels = piece.data.chunks(piece.frames().max(1));
    remade(sound, |wave| {
        let mut whole = vec![0.0; wave.len()];
        let from = channels.next().unwrap_or(&[]);
        let length = part.len().min(from.len());
        whole[part.start..part.start + length].copy_from_slice(&from[..length]);
        whole
    })
}

/// A stem file as a lane of this sample: with its channels and at its rate, and as long.
pub(crate) fn fitted(file: Sample, sound: &Sample) -> Result<Sample, String> {
    let stem = like(&file, sound);
    let (has, wanted) = (stem.frames(), sound.frames());
    if has.abs_diff(wanted) as f64 > NEAR * sound.rate {
        let seconds = |frames: usize| frames as f64 / sound.rate;
        return Err(format!(
            "it is {:.1} s long, and the sample is {:.1} s long. A stem file must be as long as the sample",
            seconds(has),
            seconds(wanted)
        ));
    }
    // What is missing at the end is silence, and what is too much is cut off.
    Ok(remade(&stem, |wave| {
        let mut wave = wave[..has.min(wanted)].to_vec();
        wave.resize(wanted, 0.0);
        wave
    }))
}

/// Several sounds of one kind as one: frame for frame, the sum of them.
fn summed(lanes: &[Arc<Sample>], part: Range<usize>) -> Sample {
    let mut sum = part_of(&lanes[0], part.clone());
    let length = part.len();
    for lane in &lanes[1..] {
        let frames = lane.frames();
        for channel in 0..(sum.channels as usize).min(lane.channels as usize) {
            let from = &lane.data[channel * frames..][part.start.min(frames)..part.end.min(frames)];
            sum.data[channel * length..].iter_mut().zip(from).for_each(|(sum, value)| *sum += value);
        }
    }
    sum
}

impl App {
    /// The bench sample that is in the editor. A sample in a slot of a module is none.
    fn bench_in_editor(&self) -> Option<&BenchSample> {
        match self.view.sample.as_ref()?.place {
            Place::Bench(id) => self.doc.bench.iter().find(|one| one.id == id),
            Place::Slot { .. } => None,
        }
    }

    /// The stems of the sample in the editor. A sample in a slot of a module has none.
    pub fn stems_in_editor(&self) -> &[Stem] {
        self.bench_in_editor().map_or(&[], |one| one.stems.as_slice())
    }

    /// The sound of each stem of the sample in the editor, with its name.
    pub fn stem_sounds(&self) -> Vec<(&str, &Arc<Sample>)> {
        let stems = self.stems_in_editor().iter();
        stems.filter_map(|stem| Some((stem.name.as_str(), self.samples.get(&stem.hash)?))).collect()
    }

    /// The stems of the sample in the editor as lanes to draw: the name, the sound and the
    /// peaks of each. None while a sound is not there yet, or does not fit the sample.
    pub fn stem_lanes(&mut self) -> Vec<(String, Arc<Sample>, Arc<crate::Peaks>)> {
        let Some((frames, channels)) = self.sample_in_editor().map(|(_, sound)| (sound.frames(), sound.channels))
        else {
            return Vec::new();
        };
        let stems = self.stems_in_editor().to_vec();
        let lane = |stem: &Stem| {
            let sound = self.samples.get(&stem.hash).filter(|s| (s.frames(), s.channels) == (frames, channels))?;
            Some((stem.name.clone(), sound.clone(), self.peaks(&stem.hash)?))
        };
        stems.iter().map(lane).collect::<Option<Vec<_>>>().unwrap_or_default()
    }

    /// What is being done to make stems, how far it is from 0 to 1, and for how many seconds
    /// it has run.
    pub fn stems_at_work(&self) -> Option<(&str, f32, f32)> {
        let job = self.stem_job.as_ref()?;
        Some((&job.doing, f32::from_bits(job.done.load(Relaxed)), job.started.elapsed().as_secs_f32()))
    }

    pub(crate) fn show_stems(&mut self, show: bool) {
        let Some(view) = &self.view.sample else { return };
        if show && !matches!(view.place, Place::Bench(_)) {
            self.status = "Stems are for a sample on the bench: load the file to the bench first".into();
            return;
        }
        let whole = view.selection.0 == view.selection.1;
        let demucs = show.then(|| crate::separator::find_program(&self.demucs_program)).flatten();
        let fission = show.then(|| crate::separator::find_program(&self.fission_program)).flatten();
        // An installed Stem Fission is the way that is chosen: its stems are the cleanest.
        let way = if fission.is_some() { StemWay::Fission } else { StemWay::Model };
        let dialog = StemsDialog { way, whole, ask: false, demucs, fission, large: false };
        self.view.stems = show.then_some(dialog);
    }

    /// True when the files of a model of Stem Fission are where Stem Fission keeps them. It
    /// fetches them itself the first time that it runs with the model.
    pub fn fission_model_is_here(&self, large: bool) -> bool {
        let (_, told, _, files) = FISSION_MODELS[large as usize];
        let start = format!("stem-fission-{told}-");
        let is_of_it = |name: std::ffi::OsString| {
            let name = name.to_string_lossy();
            name.starts_with(&start) && name.ends_with(".pt")
        };
        let here = std::fs::read_dir(&self.fission_models).into_iter().flatten().flatten();
        here.filter(|entry| is_of_it(entry.file_name())).count() >= files
    }

    /// Starts a job that makes stems of the sample in the editor. `work` hears how far it
    /// is, and stops when its answer is false.
    fn start_stems(
        &mut self,
        doing: String,
        label: String,
        all: bool,
        work: impl FnOnce(&mut dyn FnMut(f32) -> bool) -> Result<Vec<Made>, String> + Send + 'static,
    ) {
        let Some(one) = self.bench_in_editor() else { return };
        let (bench, hash) = (one.id, one.sample.hash.clone());
        if let Some(job) = &self.stem_job {
            self.status = format!("Wait, or stop this first: {}", job.doing);
            return;
        }
        let (done, stop) = (Arc::new(AtomicU32::new(0)), Arc::new(AtomicBool::new(false)));
        self.stem_serial += 1;
        let (session, serial) = (self.session, self.stem_serial);
        self.status = doing.clone();
        let started = std::time::Instant::now();
        self.stem_job = Some(StemJob { serial, doing, done: done.clone(), stop: stop.clone(), started });
        self.job(move || {
            let mut progress = |at: f32| {
                done.store(at.to_bits(), Relaxed);
                !stop.load(Relaxed)
            };
            Done::SampleStems { session, serial, bench, hash, label, all, result: work(&mut progress) }
        });
    }

    /// Makes the stems that the dialog says, of the sample in the editor.
    pub(crate) fn make_stems(&mut self) {
        let (Some(dialog), Some(view)) = (self.view.stems.clone(), self.view.sample.clone()) else { return };
        let Some((wanted, sound)) = self.sample_in_editor().map(|(wanted, sound)| (wanted.clone(), sound.clone()))
        else {
            return;
        };
        let part = match view.selection {
            (a, b) if !dialog.whole && a < b => a..b,
            _ => 0..sound.frames(),
        };
        let name = wanted.name;
        match dialog.way {
            StemWay::Files => self.browse(crate::Purpose::Stem),
            StemWay::CentreAndSides if sound.channels != 2 => {
                self.status = "A sample with one channel has no centre and no sides".into();
            }
            StemWay::CentreAndSides => {
                let doing = format!("Making the centre and the sides of {name}");
                self.start_stems(doing, "Make stems: centre and sides".into(), true, move |_| {
                    let [centre, sides] = centre_and_sides(&sound, part);
                    Ok(vec![stored("centre", &centre), stored("sides", &sides)])
                });
            }
            StemWay::Model if !self.model_is_here() => {
                self.status = "The model is not on this computer: get it first".into();
            }
            StemWay::Model => {
                let (folder, source) = (self.model_folder(), self.model_source.clone());
                let doing = format!("Making the stems of {name} with the Spleeter model");
                self.start_stems(doing, "Make stems: Spleeter model".into(), true, move |progress| {
                    let nets = crate::model::nets(&folder, &source)?;
                    let made = crate::model::model_stems(&nets, &sound, part, progress)?.ok_or("it was stopped")?;
                    Ok(crate::MODEL_STEMS.iter().zip(made).map(|(name, stem)| stored(name, &stem)).collect())
                });
            }
            StemWay::Demucs | StemWay::Fission => {
                let (separator, program) = match dialog.way {
                    StemWay::Demucs => (Separator::Demucs, &self.demucs_program),
                    _ => (Separator::Fission { large: dialog.large }, &self.fission_program),
                };
                let by = separator.name();
                let Some(program) = crate::separator::find_program(program) else {
                    self.status = format!("{by} was not found on this computer");
                    return;
                };
                // Stem Fission fetches some GB the first time. The dialog says so first,
                // and the user says yes.
                let fetches = matches!(separator, Separator::Fission { large } if !self.fission_model_is_here(large));
                if let Some(dialog) = &mut self.view.stems {
                    dialog.ask = fetches && !dialog.ask;
                    if dialog.ask {
                        return;
                    }
                }
                let folder = self.bench_folder.join(format!("stems-{}-{}", std::process::id(), self.stem_serial));
                let doing = format!("Making the stems of {name} with {by}");
                self.start_stems(doing, format!("Make stems: {by}"), true, move |progress| {
                    let made = crate::separator::stems_with(separator, &program, &sound, part, &folder, progress)?;
                    let made = made.ok_or("it was stopped")?;
                    Ok(made.iter().map(|(name, stem)| stored(name, stem)).collect())
                });
            }
            StemWay::HitsAndTones => {
                let doing = format!("Making the hits and the tones of {name}");
                self.start_stems(doing, "Make stems: hits and tones".into(), true, move |progress| {
                    let [hits, tones] =
                        crate::hits_tones::hits_and_tones(&sound, part, progress).ok_or("it was stopped")?;
                    Ok(vec![stored("hits", &hits), stored("tones", &tones)])
                });
            }
        }
    }

    /// Reads a file as one more stem of the sample in the editor. A stem of the same name
    /// gets the sound of the file.
    pub(crate) fn load_stem_file(&mut self, path: PathBuf) {
        let Some((_, sound)) = self.sample_in_editor().map(|(wanted, sound)| (wanted.clone(), sound.clone())) else {
            return;
        };
        if self.bench_in_editor().is_none() {
            self.status = "Stems are for a sample on the bench: load the file to the bench first".into();
            return;
        }
        let file = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        self.start_stems(format!("Reading the stem file {file}"), format!("Add stem {name}"), false, move |_| {
            let read = wav_bytes(&path).and_then(|bytes| noot_storage::decode(&bytes));
            let stem = read.and_then(|read| fitted(read, &sound)).map_err(|why| format!("{file}: {why}"))?;
            Ok(vec![stored(&name, &stem)])
        });
    }

    pub(crate) fn stop_stems(&mut self) {
        if let Some(doing) = self.end_stem_job() {
            self.status = format!("Stopped: {doing}");
        }
    }

    /// Ends the making of stems, if there is one. Returns what was being done.
    pub(crate) fn end_stem_job(&mut self) -> Option<String> {
        let job = self.stem_job.take()?;
        job.stop.store(true, Relaxed);
        Some(job.doing)
    }

    /// The stems that a job made go to the bench sample that they were made of: in place of
    /// the stems it has when `all` is set, and else beside them.
    pub(crate) fn stems_made(
        &mut self,
        (serial, bench, hash): (u64, Id, String),
        label: String,
        all: bool,
        result: Result<Vec<Made>, String>,
    ) {
        // A job that was stopped says nothing more.
        if self.stem_job.as_ref().map(|job| job.serial) != Some(serial) {
            return;
        }
        self.stem_job = None;
        let made = match result {
            Ok(made) => made,
            Err(why) => {
                self.status = format!("No stem was made: {why}");
                return;
            }
        };
        let Some(one) = self.doc.bench.iter().find(|one| one.id == bench) else { return };
        if one.sample.hash != hash {
            self.status = format!("{} was changed in the meantime, so it did not get the stems", one.sample.name);
            return;
        }
        let (kept, sample) = (one.keep, one.sample.name.clone());
        let mut stems = if all { Vec::new() } else { one.stems.clone() };
        let names: Vec<String> = made.iter().map(|(name, ..)| name.clone()).collect();
        for (name, stored, sound) in made {
            let hash = self.keep_stem(stored, sound, kept);
            match stems.iter_mut().find(|stem| stem.name == name) {
                Some(stem) => stem.hash = hash,
                None => stems.push(Stem { name, hash }),
            }
        }
        if self.edit(&label, |e| e.change_bench(|all| set_stems(all, bench, &stems))) {
            self.status = match names.as_slice() {
                [one] => format!("{one} is a stem of {sample} now: a lane under it"),
                _ => format!("{sample} has {} now, each a lane under it", crate::counted(stems.len(), "stem")),
            };
            // The dialog stays for the next stem file. With all stems made, it has done its work.
            if all {
                self.view.stems = None;
            }
        }
    }

    /// Takes the sound of a stem into the sample store, for a bench sample that is kept in
    /// the project or not. Returns its hash.
    fn keep_stem(&mut self, stored: StoredSample, sound: Sample, kept: bool) -> String {
        let hash = stored.hash.clone();
        self.samples.entry(hash.clone()).or_insert_with(|| Arc::new(sound));
        match kept {
            false => self.keep_for_bench(stored),
            true if self.unsaved.iter().any(|sample| sample.hash == hash) => {}
            true => self.unsaved.push(Arc::new(stored)),
        }
        hash
    }

    /// Takes a sound that an edit made of a stem into the sample store. Returns its hash.
    pub(crate) fn keep_stem_sound(&mut self, name: &str, sound: &Sample, kept: bool) -> String {
        let (_, stored, sound) = stored(name, sound);
        self.keep_stem(stored, sound, kept)
    }

    /// Takes one stem off the sample in the editor, or all of them.
    pub(crate) fn take_stems_off(&mut self, stem: Option<usize>) {
        let Some(one) = self.bench_in_editor() else { return };
        let (id, mut stems) = (one.id, one.stems.clone());
        let label = match stem {
            Some(stem) if stem < stems.len() => format!("Take stem {} off sample", stems.remove(stem).name),
            None if !stems.is_empty() => {
                stems.clear();
                "Take stems off sample".to_string()
            }
            _ => return,
        };
        if self.edit(&label, |e| e.change_bench(|bench| set_stems(bench, id, &stems)))
            && let (Some(stem), Some(view)) = (stem, &mut self.view.sample)
        {
            // The lanes after it keep their switches.
            view.lanes.remove(stem + 1);
        }
    }

    /// After any change: the editor has a lane for the sample and one for each of its stems.
    /// The sample is ticked at first, and a new stem is not.
    pub(crate) fn keep_lanes_in_step(&mut self) {
        let lanes = 1 + self.stems_in_editor().len();
        let Some(view) = &mut self.view.sample else { return };
        if view.lanes.is_empty() {
            view.lanes.push(LaneView { tick: true, ..LaneView::default() });
        }
        view.lanes.resize(lanes, LaneView::default());
    }

    /// Turns a switch of a lane of the sample editor on or off.
    pub(crate) fn switch_lane(&mut self, lane: usize, switch: LaneSwitch) {
        let Some(lane) = self.view.sample.as_mut().and_then(|view| view.lanes.get_mut(lane)) else { return };
        match switch {
            LaneSwitch::Solo => lane.solo = !lane.solo,
            LaneSwitch::Mute => lane.mute = !lane.mute,
            LaneSwitch::Tick => lane.tick = !lane.tick,
        }
        // What is being heard goes on from where it is, with the lanes as they are now.
        if switch != LaneSwitch::Tick
            && let Some((crate::Audition::Editor(_), at)) = self.auditioning()
            && at < self.audition_end
        {
            self.play_lanes(at..self.audition_end);
        }
    }

    /// Whether a lane of the sample editor is heard when the sample plays.
    pub fn lane_heard(&self, lane: usize) -> bool {
        let lanes = self.view.sample.as_ref().map_or(&[][..], |view| &view.lanes);
        let set = |lane: usize| lanes.get(lane).copied().unwrap_or_default();
        match (lanes.iter().any(|lane| lane.solo), lanes.iter().any(|lane| lane.mute)) {
            (true, _) => set(lane).solo,
            (false, false) => true,
            // The sample has in it what its stems have: with a stem that is not heard, the
            // other stems are heard, and the sample is not.
            (false, true) => lane > 0 && !set(lane).mute,
        }
    }

    /// Plays these frames of the sample in the editor: the sample as it is, or the lanes
    /// that the switches S and M leave to be heard.
    pub(crate) fn play_lanes(&mut self, part: Range<usize>) {
        let Some((wanted, sound)) = self.sample_in_editor().map(|(wanted, sound)| (wanted.hash.clone(), sound.clone()))
        else {
            return;
        };
        let stems = self.stems_in_editor();
        let lanes = self.view.sample.as_ref().map_or(&[][..], |view| &view.lanes);
        let plain = stems.is_empty() || !lanes.iter().any(|lane| lane.solo || lane.mute);
        if plain {
            self.engine.preview(sound, part.clone(), false);
            self.audition_from = 0;
        } else {
            let all = std::iter::once(Some(sound.clone()))
                .chain(stems.iter().map(|stem| self.samples.get(&stem.hash).cloned()));
            let heard: Vec<Arc<Sample>> =
                all.enumerate().filter(|(lane, _)| self.lane_heard(*lane)).filter_map(|(_, sound)| sound).collect();
            // With no lane to be heard, what plays is silence: the place still moves along.
            let sum = match heard.is_empty() {
                true => remade(&sound, |_| vec![0.0; part.len()]),
                false => summed(&heard, part.clone()),
            };
            self.engine.preview(Arc::new(sum), 0..part.len(), false);
            self.audition_from = part.start;
        }
        self.audition = Some(crate::Audition::Editor(wanted));
        self.audition_end = part.end;
    }
}

/// Gives the bench sample with this id these stems.
pub(crate) fn set_stems(bench: &mut [BenchSample], id: Id, stems: &[Stem]) {
    bench.iter_mut().filter(|one| one.id == id).for_each(|one| one.stems = stems.to_vec());
}
