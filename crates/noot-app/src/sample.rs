//! The sample editor: what it shows, and its edits. A sample is never changed. Each edit
//! makes a new version and points the slot at it, so undo goes back to the version before.

use crate::stems::set_stems;
use crate::{Action, App, Dialog, SnapTo, Tab};
use noot_core::Sample;
use noot_doc::{Edit, Id, SampleRef, Stem};
use noot_storage::StoredSample;
use std::f64::consts::PI;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Where a sample is: in a slot of a module, or on the bench of the sample editor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Place {
    Slot { module: Id, slot: usize },
    Bench(Id),
}

impl Place {
    /// The module, for a sample that is in a slot.
    pub fn module(self) -> Option<Id> {
        match self {
            Place::Slot { module, .. } => Some(module),
            Place::Bench(_) => None,
        }
    }
}

/// Puts what a place says of its sample in the place of what it said before.
pub(crate) fn put(e: &mut Edit, place: Place, sample: SampleRef) -> Result<(), String> {
    match place {
        Place::Slot { module, slot } => e.change_module(module, |m| m.samples[slot] = Some(sample)),
        Place::Bench(id) => e.change_bench(|bench| {
            if let Some(one) = bench.iter_mut().find(|one| one.id == id) {
                one.sample = sample;
            }
        }),
    }
}

/// Where each place of a sound is after an edit. None for a place that the edit took away.
type Moved = std::rc::Rc<dyn Fn(usize) -> Option<usize>>;
/// What an edit makes of a sound: the name of the edit, the new sound, where the places of
/// the old one are in it, and what is selected afterwards.
type Change = (String, Sample, Moved, (usize, usize));

/// What the sample editor shows.
#[derive(Clone, Debug, PartialEq)]
pub struct SampleView {
    pub place: Place,
    /// The selected frames: from the first up to, not including, the second. Where the two
    /// are the same nothing is selected, and that is where a paste goes.
    pub selection: (usize, usize),
    /// The frames in view.
    pub shown: (usize, usize),
    /// What the ends of a selection, a slice marker that is dragged and the place for a
    /// paste snap to.
    pub snap: SnapTo,
    /// The key that turns the snap off is held.
    pub snap_held: bool,
    /// How long the crossfade of the loop is to be, in milliseconds.
    pub crossfade: f32,
    /// How long a fade in or a fade out is, in milliseconds. At 0 it runs over all of what
    /// is faded.
    pub fade: f32,
    /// How many hits "Find slices" finds: from 0, only the loudest, to 1, every small one.
    pub sensitivity: f32,
    /// The slices that are picked, in the order they were picked: 0 is the slice the sample
    /// starts with. Fades, reverse, normalise and gain work on each of them by itself.
    pub slices: Vec<usize>,
    /// The lanes of a sample with stems, the sample itself first.
    pub lanes: Vec<crate::stems::LaneView>,
}

/// The markers with one of them moved, no further than the markers on either side of it.
pub(crate) fn moved(mut slices: Vec<u32>, slice: usize, to: usize, frames: usize) -> Option<Vec<u32>> {
    let after = slice.checked_sub(1).map_or(Some(1), |last| slices.get(last).map(|last| last + 1))?;
    let before = slices.get(slice + 1).map_or(frames as u32, |next| *next).saturating_sub(1);
    let marker = slices.get_mut(slice).filter(|_| after <= before)?;
    *marker = (to as u32).clamp(after, before);
    Some(slices)
}

/// How a click picks a slice.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pick {
    /// This slice and no other.
    Only,
    /// Every slice from the one picked last to this one.
    Through,
    /// One more, or one fewer if it was picked.
    Toggle,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SampleEdit {
    /// Keeps the selection and takes away the rest.
    Trim,
    Cut,
    Copy,
    /// Puts what was copied where the selection is, in its place.
    Paste,
    /// Takes the selection away without keeping it.
    Delete,
    FadeIn,
    FadeOut,
    Reverse,
    /// Makes the selection, or each picked slice, silent. The length stays.
    Silence,
    /// As loud as it can be with a little room to spare, and with no steady offset.
    Normalise,
    /// Louder or quieter by so many dB.
    Gain(f32),
    /// The same sound at another sample rate.
    Rate(u32),
    /// The same sound kept in this many bits.
    Bits(u32),
    /// Blends the end of the loop into what comes before its start, over the crossfade time,
    /// so that going round is not heard.
    Crossfade,
}

/// The sample rates and the bits the editor offers.
pub const SAMPLE_RATES: [u32; 9] = [8000, 11_025, 16_000, 22_050, 32_000, 44_100, 48_000, 88_200, 96_000];
pub const SAMPLE_BITS: [u32; 4] = [8, 16, 24, 32];
/// What a normalised sample peaks at: 0.3 dB below full level.
const NORMAL: f32 = 0.966;
/// How many crossings of the curve, to each side, go into each frame of a change of rate.
const REACH: f64 = 16.0;
/// A change of rate keeps the weights of this many places between two old frames at the most.
const MOST_PLACES: u64 = 4096;

/// How many frames each entry of a peak table covers.
const PEAK_RUN: usize = 256;

/// The lowest and the highest value of each run of frames of each channel. A wave that is
/// drawn small is read from here, not frame by frame.
pub struct Peaks {
    channels: Vec<Vec<(f32, f32)>>,
}

fn span(values: impl Iterator<Item = (f32, f32)>) -> (f32, f32) {
    values.fold((f32::MAX, f32::MIN), |(low, high), (a, b)| (low.min(a), high.max(b)))
}

impl Peaks {
    pub(crate) fn of(sample: &Sample) -> Self {
        let table = |wave: &[f32]| wave.chunks(PEAK_RUN).map(|run| span(run.iter().map(|v| (*v, *v)))).collect();
        Self { channels: channels(sample).map(table).collect() }
    }

    /// The lowest and the highest value of a channel over some frames.
    pub fn range(&self, sample: &Sample, channel: usize, frames: Range<usize>) -> (f32, f32) {
        let wave = &sample.data[channel * sample.frames()..][..sample.frames()];
        let frames = frames.start.min(wave.len())..frames.end.min(wave.len());
        if frames.is_empty() {
            return (0.0, 0.0);
        }
        if frames.len() < 2 * PEAK_RUN {
            return span(wave[frames].iter().map(|v| (*v, *v)));
        }
        // Whole runs from the table, and the frames at either end from the sample.
        let runs = frames.start.div_ceil(PEAK_RUN)..frames.end / PEAK_RUN;
        let ends = wave[frames.start..runs.start * PEAK_RUN].iter().chain(&wave[runs.end * PEAK_RUN..frames.end]);
        span(self.channels[channel][runs].iter().copied().chain(ends.map(|v| (*v, *v))))
    }
}

/// The channels of a sample, one after another.
pub(crate) fn channels(sample: &Sample) -> impl Iterator<Item = &[f32]> {
    sample.data.chunks(sample.frames().max(1))
}

/// A sample of the same kind, with each channel made from the old one.
pub(crate) fn remade(sample: &Sample, channel: impl FnMut(&[f32]) -> Vec<f32>) -> Sample {
    let data = channels(sample).flat_map(channel).collect();
    Sample { channels: sample.channels, rate: sample.rate, bits: sample.bits, data, state: Vec::new() }
}

pub(crate) fn part_of(sample: &Sample, frames: Range<usize>) -> Sample {
    remade(sample, |wave| wave[frames.clone()].to_vec())
}

fn without(sample: &Sample, frames: Range<usize>) -> Sample {
    remade(sample, |wave| [&wave[..frames.start], &wave[frames.end..]].concat())
}

/// `piece` in the place of some frames of the sample, which can be all of them. The two are
/// of the same kind.
fn replaced(sample: &Sample, frames: Range<usize>, piece: &Sample) -> Sample {
    let mut pieces = channels(piece);
    remade(sample, |wave| [&wave[..frames.start], pieces.next().unwrap_or(&[]), &wave[frames.end..]].concat())
}

/// Each frame of each part multiplied by a gain, which is worked out from how far into its
/// part the frame is and how long the part is.
pub(crate) fn scaled(sample: &Sample, parts: &[Range<usize>], gain: impl Fn(usize, usize) -> f32) -> Sample {
    remade(sample, |wave| {
        let mut wave = wave.to_vec();
        for part in parts {
            let length = part.len();
            wave[part.clone()].iter_mut().enumerate().for_each(|(i, value)| *value *= gain(i, length));
        }
        wave
    })
}

/// The same sound at another rate. Each new frame is a sum of the old ones around it, weighed
/// by a windowed sinc curve. Going down, the curve is stretched so that it also takes away
/// what the new rate cannot hold.
fn at_rate(sample: &Sample, rate: u32) -> Sample {
    let ratio = rate as f64 / sample.rate;
    let (frames, cutoff) = (sample.frames() as i64, ratio.min(1.0));
    let reach = (REACH / cutoff).ceil() as i64;
    let new_frames = (frames as f64 * ratio).round() as usize;
    // How much the old frame that is `distance` frames before a new one counts in it.
    let weight = |distance: f64| {
        let x = distance * cutoff;
        let sinc = if x == 0.0 { 1.0 } else { (PI * x).sin() / (PI * x) };
        let window = if x.abs() < REACH { 0.5 + 0.5 * (PI * x / REACH).cos() } else { 0.0 };
        sinc * window * cutoff
    };
    // Between two whole rates, the new frames fall between the old ones in a row of places
    // that comes round again: 147 places from 48 kHz to 44.1 kHz. The weights of each place
    // are worked out once.
    let (old, new) = (sample.rate as u64, rate as u64);
    let step = old / gcd(old, new).max(1);
    let places = new / gcd(old, new).max(1);
    if sample.rate.fract() == 0.0 && places <= MOST_PLACES {
        let taps = 2 * reach as usize;
        let weights: Vec<f64> = (0..places)
            .flat_map(|place| (0..taps as i64).map(move |tap| (place, tap)))
            .map(|(place, tap)| weight(place as f64 / places as f64 - (tap - reach + 1) as f64))
            .collect();
        let frame = |wave: &[f32], i: usize| {
            let (whole, place) = ((i as u64 * step / places) as i64, (i as u64 * step % places) as usize);
            let weights = &weights[place * taps..][..taps];
            let first = whole - reach + 1;
            let taps = (-first).max(0)..(frames - first).min(taps as i64);
            taps.map(|tap| wave[(first + tap) as usize] as f64 * weights[tap as usize]).sum::<f64>() as f32
        };
        return Sample {
            rate: rate as f64,
            ..remade(sample, |wave| (0..new_frames).map(|i| frame(wave, i)).collect())
        };
    }
    let frame = |wave: &[f32], i: usize| {
        let at = i as f64 / ratio;
        let around = (at.floor() as i64 - reach + 1).max(0)..(at.floor() as i64 + reach + 1).min(frames);
        around.map(|k| wave[k as usize] as f64 * weight(at - k as f64)).sum::<f64>() as f32
    };
    Sample { rate: rate as f64, ..remade(sample, |wave| (0..new_frames).map(|i| frame(wave, i)).collect()) }
}

/// The largest number that divides both.
fn gcd(a: u64, b: u64) -> u64 {
    if b == 0 { a } else { gcd(b, a % b) }
}

/// A copied piece as another sample can take it: with that sample's number of channels, at
/// its rate.
pub(crate) fn like(piece: &Sample, other: &Sample) -> Sample {
    let frames = piece.frames();
    let channel = |c: usize| &piece.data[c * frames..][..frames];
    let data: Vec<f32> = match (piece.channels as usize, other.channels as usize) {
        (had, wanted) if had == wanted => piece.data.clone(),
        // Several channels are mixed into one. Otherwise each new channel is the old one of
        // the same number, or the last there is.
        (had, 1) => (0..frames).map(|i| (0..had).map(|c| channel(c)[i]).sum::<f32>() / had as f32).collect(),
        (had, wanted) => (0..wanted).flat_map(|c| channel(c.min(had - 1)).to_vec()).collect(),
    };
    let piece = Sample { channels: other.channels, rate: piece.rate, bits: other.bits, data, state: Vec::new() };
    if piece.rate == other.rate { piece } else { at_rate(&piece, other.rate as u32) }
}

/// The end of the loop blended, over `length` frames, into what comes before its start: the
/// last frame of the loop becomes the frame before its first, so going round is not heard.
fn crossfaded(sample: &Sample, (start, end): (usize, usize), length: usize) -> Sample {
    remade(sample, |wave| {
        let mut blended = wave.to_vec();
        for i in 0..length {
            let share = (i + 1) as f32 / length as f32;
            blended[end - length + i] = wave[end - length + i] * (1.0 - share) + wave[start - length + i] * share;
        }
        blended
    })
}

/// The nearest frame at which the wave, all channels together, crosses zero or touches it.
/// The two ends of the sample count as crossings. With none within a twentieth of a second,
/// the frame stays where it is.
pub(crate) fn crossing_near(sample: &Sample, frame: usize) -> usize {
    let frames = sample.frames();
    let together = |i: usize| channels(sample).map(|wave| wave[i]).sum::<f32>();
    let crosses =
        |i: usize| i == 0 || i == frames || together(i) == 0.0 || (together(i - 1) < 0.0) != (together(i) < 0.0);
    let reach = (sample.rate / 20.0) as usize;
    let around = (0..=reach).flat_map(|away| [frame.checked_sub(away), Some(frame + away)]).flatten();
    around.filter(|i| *i <= frames).find(|i| crosses(*i)).unwrap_or(frame)
}

/// How many frames go into each reading of how loud a sample is, when its hits are looked for.
const HIT_RUN: usize = 128;
/// Two hits are never closer together than this, in seconds, nor a hit to the start.
const HIT_GAP: f64 = 0.05;

/// Where the hits of a drum loop start: the places where the sound is suddenly louder than
/// it was a moment before, and loud enough to count. With a `sensitivity` of a half that
/// is twice as loud, and a tenth of the loudest there is. At 0 it is four times as loud and
/// seven tenths of the loudest, which finds only the big hits, and at 1 a quarter louder and
/// a seventieth, which finds every small one.
fn hits(sample: &Sample, sensitivity: f32) -> Vec<usize> {
    let (jump, least) = ((4f32.powf(1.0 - sensitivity)).max(1.25), 0.1 * 7f32.powf(1.0 - 2.0 * sensitivity));
    let frames = sample.frames();
    let loud = |frame: usize| channels(sample).map(|side| side[frame].abs()).fold(0.0, f32::max);
    let levels: Vec<f32> = (0..frames)
        .step_by(HIT_RUN)
        .map(|run| (run..(run + HIT_RUN).min(frames)).map(loud).fold(0.0, f32::max))
        .collect();
    let floor = levels.iter().copied().fold(0.0, f32::max) * least;
    let gap = (HIT_GAP * sample.rate) as usize;
    // A hit may start part of the way through a reading, so each reading is held against
    // how loud it was two readings back.
    let (mut found, mut last, mut before, mut earlier) = (Vec::new(), 0, 0f32, 0f32);
    for (run, level) in levels.into_iter().enumerate() {
        let (from, over) = (run * HIT_RUN, floor.max(jump * earlier));
        if level > over && from >= last + gap {
            // The hit is the first frame that is as loud as that.
            last = (from..frames).find(|frame| loud(*frame) > over).unwrap_or(from);
            found.push(last);
        }
        // What it was a moment before dies away over a few readings.
        (earlier, before) = (before, level.max(before * 0.9));
    }
    found
}

impl App {
    /// The sample in the editor: what its slot says of it, and its sound.
    pub fn sample_in_editor(&self) -> Option<(&SampleRef, &Arc<Sample>)> {
        let wanted = self.sample_at(self.view.sample.as_ref()?.place)?;
        Some((wanted, self.samples.get(&wanted.hash)?))
    }

    /// The sound of the sample of a place.
    pub fn sound_at(&self, place: Place) -> Option<&Arc<Sample>> {
        self.samples.get(&self.sample_at(place)?.hash)
    }

    /// What a place says of its sample, if it has one.
    pub fn sample_at(&self, place: Place) -> Option<&SampleRef> {
        match place {
            Place::Slot { module, slot } => self.doc.module(module)?.samples.get(slot)?.as_ref(),
            Place::Bench(id) => self.doc.bench.iter().find(|one| one.id == id).map(|one| &one.sample),
        }
    }

    /// The sound of the sample in a slot, once it has been read.
    pub fn sample(&self, module: Id, slot: usize) -> Option<&Arc<Sample>> {
        let wanted = self.doc.module(module)?.samples.get(slot)?.as_ref()?;
        self.samples.get(&wanted.hash)
    }

    /// The peak table of a sample, which is made the first time it is asked for.
    pub fn peaks(&mut self, hash: &str) -> Option<Arc<Peaks>> {
        if !self.peaks.contains_key(hash) {
            let table = Peaks::of(self.samples.get(hash)?);
            self.peaks.insert(hash.into(), Arc::new(table));
        }
        self.peaks.get(hash).cloned()
    }

    pub(crate) fn open_sample(&mut self, module: Id, slot: usize) {
        if self.plays_files(module) {
            self.status = "A long file is played from the disk, and is not edited here".into();
            return;
        }
        if self.sings_with_a_bank(module) {
            self.status = "A voice bank is read from the disk, and is not edited here".into();
            return;
        }
        if self.sample(module, slot).is_none() {
            self.status = "There is no sample in that slot to edit".into();
            return;
        }
        // The sound of an instrument is many sounds in a row, and its zones say where each is.
        let wanted = self.doc.module(module).and_then(|m| m.samples.get(slot)?.as_ref());
        if wanted.is_some_and(|sample| !sample.zones.is_empty()) {
            self.status = "The sound of an instrument out of a SoundFont file is not edited here".into();
            return;
        }
        self.show_sample(Place::Slot { module, slot });
    }

    /// A sample that has been read goes onto the bench, and the editor shows it.
    pub(crate) fn sample_onto_bench(&mut self, stored: StoredSample, sound: Arc<Sample>, sample: SampleRef) {
        let label = format!("Load {} to the bench", sample.name);
        self.samples.insert(stored.hash.clone(), sound);
        self.keep_for_bench(stored);
        let mut id = 0;
        if self.edit(&label, |e| {
            id = e.add_to_bench(sample);
            Ok(())
        }) {
            self.show_sample(Place::Bench(id));
        }
    }

    /// The temporary file of a sound of the bench.
    pub(crate) fn bench_file(&self, hash: &str) -> PathBuf {
        self.bench_folder.join(format!("{hash}.wav"))
    }

    /// Keeps the sound of a bench sample that is not kept in the project: in a temporary
    /// file, so that the project file stays small. If the file cannot be written, the sound
    /// goes with the next save.
    pub(crate) fn keep_for_bench(&mut self, stored: StoredSample) {
        if self.bench_files.contains(&stored.hash) {
            return;
        }
        let file = self.bench_file(&stored.hash);
        match std::fs::create_dir_all(&self.bench_folder).and_then(|()| std::fs::write(file, &stored.bytes)) {
            Ok(()) => drop(self.bench_files.insert(stored.hash)),
            Err(_) if self.unsaved.iter().any(|sample| sample.hash == stored.hash) => {}
            Err(_) => self.unsaved.push(Arc::new(stored)),
        }
    }

    /// After any change: the sounds of the bench samples that are kept in the project go
    /// with the next save.
    pub(crate) fn keep_bench_in_step(&mut self) {
        if self.bench_files.is_empty() {
            return;
        }
        let kept = self.doc.bench.iter().filter(|one| one.keep);
        let wanted: Vec<(String, String)> = kept
            .flat_map(|one| one.sounds().map(|hash| (hash.to_string(), one.sample.name.clone())))
            .filter(|(hash, _)| self.bench_files.contains(hash) && !self.bench_in_project.contains(hash))
            .collect();
        for (hash, name) in wanted {
            let Ok(bytes) = std::fs::read(self.bench_file(&hash)) else { continue };
            self.bench_in_project.insert(hash.clone());
            if !self.unsaved.iter().any(|sample| sample.hash == hash) {
                self.unsaved.push(Arc::new(StoredSample { hash, name, bytes }));
            }
        }
    }

    /// A bench sample that is not kept in the project is gone when the program closes.
    pub(crate) fn clear_bench_files(&mut self) {
        for hash in std::mem::take(&mut self.bench_files) {
            let _ = std::fs::remove_file(self.bench_file(&hash));
        }
        let _ = std::fs::remove_dir(&self.bench_folder);
    }

    /// The bench samples that a save asks about: those that are not kept in the project, and
    /// that the user has not said to save without.
    fn loose_on_bench(&self) -> Vec<&noot_doc::BenchSample> {
        let loose = |one: &&noot_doc::BenchSample| {
            !one.keep && !self.bench_asked.contains(&one.id) && self.samples.contains_key(&one.sample.hash)
        };
        self.doc.bench.iter().filter(loose).collect()
    }

    /// Asks what a save is to do with the bench samples that are not kept in the project.
    /// Returns whether it asked.
    pub(crate) fn ask_about_bench(&mut self, path: &Path) -> bool {
        let loose = self.loose_on_bench();
        if loose.is_empty() {
            return false;
        }
        let names: Vec<&str> = loose.iter().map(|one| one.sample.name.as_str()).collect();
        // A stem is as much to save as the sample it is a stem of.
        let now = loose
            .iter()
            .flat_map(|one| std::iter::once(&one.sample.hash).chain(one.stems.iter().map(|stem| &stem.hash)));
        let size: usize =
            now.filter_map(|hash| self.samples.get(hash)).map(|s| s.data.len() * s.bits as usize / 8).sum();
        let (title, it) = match names[..] {
            [one] => (format!("{one} is on the bench, and is not kept in the project"), "it"),
            _ => (format!("{} samples are on the bench, and are not kept in the project", names.len()), "them"),
        };
        // The title has the name of a single sample.
        let which = if names.len() == 1 { String::new() } else { format!("{}\n\n", names.join(", ")) };
        let text = format!(
            "{which}A bench sample that is not kept is gone when the program closes. A sample that is kept is saved \
             in the project file: {} more.",
            crate::size_text(size)
        );
        let choices = vec![
            (format!("Keep {it} in the project"), Action::SaveBench { path: path.into(), keep: true }),
            (format!("Save without {it}"), Action::SaveBench { path: path.into(), keep: false }),
            ("Go back".into(), Action::CloseDialog),
        ];
        self.dialog = Some(Dialog { title, text, choices });
        true
    }

    /// Saves after the question about the bench was answered.
    pub(crate) fn save_bench(&mut self, path: PathBuf, keep: bool) {
        self.dialog = None;
        let loose: Vec<Id> = self.loose_on_bench().iter().map(|one| one.id).collect();
        if keep {
            let label = match loose.len() {
                1 => "Keep the bench sample in the project",
                _ => "Keep the bench samples in the project",
            };
            let keep = |bench: &mut Vec<noot_doc::BenchSample>| {
                bench.iter_mut().filter(|one| loose.contains(&one.id)).for_each(|one| one.keep = true)
            };
            self.edit(label, |e| e.change_bench(keep));
            self.keep_bench_in_step();
        } else {
            self.bench_asked.extend(loose);
        }
        self.save(path);
    }

    pub(crate) fn take_off_bench(&mut self, id: Id) {
        let Some(name) = self.sample_at(Place::Bench(id)).map(|sample| sample.name.clone()) else { return };
        self.edit(&format!("Take {name} off the bench"), |e| e.change_bench(|bench| bench.retain(|one| one.id != id)));
    }

    pub(crate) fn keep_on_bench(&mut self, id: Id, keep: bool) {
        let Some(name) = self.sample_at(Place::Bench(id)).map(|sample| sample.name.clone()) else { return };
        let label =
            if keep { format!("Keep {name} in the project") } else { format!("Do not keep {name} in the project") };
        self.edit(&label, |e| {
            e.change_bench(|bench| bench.iter_mut().filter(|one| one.id == id).for_each(|one| one.keep = keep))
        });
    }

    /// Shows the sample of a place in the tab "Sample", all of it, with nothing selected.
    pub(crate) fn show_sample(&mut self, place: Place) {
        let Some(frames) = self.sample_at(place).and_then(|wanted| Some(self.samples.get(&wanted.hash)?.frames()))
        else {
            self.status = "That sample is no longer there".into();
            return;
        };
        // What is being heard is the sample that was shown.
        if self.view.sample.as_ref().is_some_and(|view| view.place != place)
            && matches!(self.audition, Some(crate::Audition::Editor(_)))
        {
            self.stop_audition();
        }
        self.view.sample = Some(SampleView {
            place,
            selection: (0, 0),
            shown: (0, frames),
            snap: SnapTo::Zero,
            snap_held: false,
            crossfade: 10.0,
            fade: 0.0,
            sensitivity: 0.5,
            slices: Vec::new(),
            lanes: Vec::new(),
        });
        self.view.stems = None;
        self.keep_lanes_in_step();
        self.view.tab = Tab::Sample;
    }

    pub(crate) fn select_in_sample(&mut self, from: usize, to: usize) {
        if self.sample_in_editor().is_none() {
            return;
        }
        let selection = (self.snapped(from.min(to)), self.snapped(from.max(to)));
        let view = self.view.sample.as_mut().unwrap();
        view.selection = selection;
        // A stretch of the wave is selected, or slices are picked: not both.
        if selection.0 < selection.1 {
            view.slices.clear();
        }
    }

    /// Picks a slice of the sample in the editor: 0 is the one the sample starts with.
    pub(crate) fn select_slice(&mut self, slice: usize, how: Pick) {
        let last = self.slices().len();
        let Some(view) = self.view.sample.as_mut().filter(|_| slice <= last) else { return };
        let picked = &mut view.slices;
        match how {
            Pick::Only => *picked = vec![slice],
            Pick::Toggle => match picked.iter().position(|one| *one == slice) {
                Some(at) => drop(picked.remove(at)),
                None => picked.push(slice),
            },
            Pick::Through => {
                let from = picked.last().copied().unwrap_or(slice);
                *picked = (from.min(slice)..=from.max(slice)).filter(|one| *one != from).chain([from]).collect();
            }
        }
        view.selection.1 = view.selection.0;
    }

    pub(crate) fn show_in_sample(&mut self, from: usize, to: usize) {
        let Some(frames) = self.sample_in_editor().map(|(_, sound)| sound.frames()) else { return };
        // Never closer than 16 frames across.
        let to = to.clamp(16.min(frames), frames);
        let from = from.min(to - 16.min(frames));
        self.view.sample.as_mut().unwrap().shown = (from, to);
    }

    /// Shows half as many frames of the sample, or twice as many: around the selection when
    /// it is in view, and else around the middle of what is shown.
    pub(crate) fn zoom_sample(&mut self, closer: bool) {
        let Some(((from, to), selection)) = self.view.sample.as_ref().map(|view| (view.shown, view.selection)) else {
            return;
        };
        let Some(frames) = self.sample_in_editor().map(|(_, sound)| sound.frames()) else { return };
        let middle = match selection {
            (a, b) if a >= from && b <= to && (a, b) != (0, 0) => (a + b) / 2,
            _ => (from + to) / 2,
        };
        let half = (if closer { (to - from) / 4 } else { to - from }).max(8);
        let from = middle.saturating_sub(half).min(frames.saturating_sub(2 * half));
        self.show_in_sample(from, from + 2 * half);
    }

    /// Sets the loop to the selection, or takes it away.
    pub(crate) fn set_sample_loop(&mut self, on: bool) {
        let (Some(view), Some((wanted, _))) = (self.view.sample.clone(), self.sample_in_editor()) else { return };
        let (start, end) = view.selection;
        if on && start == end {
            self.status = "Select the part of the sample that is to go round first".into();
            return;
        }
        let loop_points = on.then_some((start as u32, end as u32));
        // A sample with no loop has none that goes back and forth.
        let back_and_forth = on && wanted.back_and_forth;
        let sample = SampleRef { loop_points, back_and_forth, ..wanted.clone() };
        self.edit(if on { "Set loop" } else { "Clear loop" }, |e| put(e, view.place, sample));
    }

    /// Says whether the loop of the sample goes back and forth, or starts again at its end.
    pub(crate) fn set_loop_back_and_forth(&mut self, on: bool) {
        let (Some(view), Some((wanted, _))) = (self.view.sample.clone(), self.sample_in_editor()) else { return };
        if wanted.loop_points.is_none() {
            self.status = "Set a loop first: select the part that is to go round, and click \"Set loop\"".into();
            return;
        }
        let sample = SampleRef { back_and_forth: on, ..wanted.clone() };
        let label = if on { "Loop back and forth" } else { "Loop from the start again" };
        self.edit(label, |e| put(e, view.place, sample));
    }

    pub(crate) fn set_slices(&mut self, label: String, done: bool, mut slices: Vec<u32>) {
        match self.view.sample.as_ref().map(|view| view.place) {
            Some(Place::Slot { module, slot }) => self.put_slices(module, slot, label, done, slices),
            Some(place @ Place::Bench(_)) => {
                let Some((wanted, sound)) = self.sample_in_editor() else { return };
                let frames = sound.frames() as u32;
                slices.retain(|at| (1..frames).contains(at));
                slices.sort_unstable();
                slices.dedup();
                let sample = SampleRef { slices, ..wanted.clone() };
                self.drag(label, done, |e| put(e, place, sample));
            }
            None => {}
        }
    }

    /// Changes where a sample is cut into slices: markers in order, each inside the sample, no
    /// two at one frame.
    pub(crate) fn put_slices(&mut self, module: Id, slot: usize, label: String, done: bool, mut slices: Vec<u32>) {
        let Some(frames) = self.sample(module, slot).map(|sound| sound.frames() as u32) else { return };
        let Some(wanted) = self.doc.module(module).and_then(|m| m.samples[slot].clone()) else { return };
        slices.retain(|at| (1..frames).contains(at));
        slices.sort_unstable();
        slices.dedup();
        let jumps = self.jumps_after(module, &wanted.slices, &slices);
        let sample = SampleRef { slices, ..wanted };
        self.drag(label, done, |e| {
            e.change_module(module, |m| m.samples[slot] = Some(sample))?;
            jumps.into_iter().try_for_each(|(pattern, track, cells)| e.set_cells(pattern, track, cells))
        });
    }

    /// The slice markers of the sample in the editor.
    fn slices(&self) -> Vec<u32> {
        self.sample_in_editor().map_or(Vec::new(), |(wanted, _)| wanted.slices.clone())
    }

    /// Puts a slice marker where the selection starts.
    pub(crate) fn add_slice(&mut self) {
        let (Some(view), Some((_, sound))) = (&self.view.sample, self.sample_in_editor()) else { return };
        let (at, mut slices) = (view.selection.0 as u32, self.slices());
        if at == 0 || at as usize >= sound.frames() {
            self.status = "Click on the wave where the slice is to start first".into();
        } else if slices.contains(&at) {
            self.status = "There is a slice marker there already".into();
        } else {
            slices.push(at);
            self.set_slices("Add slice marker".into(), true, slices);
        }
    }

    pub(crate) fn remove_slice(&mut self, slice: usize) {
        let mut slices = self.slices();
        if slice < slices.len() {
            slices.remove(slice);
            self.set_slices("Remove slice marker".into(), true, slices);
        }
    }

    pub(crate) fn move_slice(&mut self, slice: usize, to: usize, done: bool) {
        let Some(frames) = self.sample_in_editor().map(|(_, sound)| sound.frames()) else { return };
        let to = self.snapped(to);
        if let Some(slices) = moved(self.slices(), slice, to, frames) {
            self.set_slices("Move slice marker".into(), done, slices);
        }
    }

    /// Cuts the sample into this many slices of the same length.
    pub(crate) fn slice_evenly(&mut self, slices: u32) {
        let Some(frames) = self.sample_in_editor().map(|(_, sound)| sound.frames() as u64) else { return };
        let markers = (1..slices as u64).map(|slice| (frames * slice / slices.max(1) as u64) as u32).collect();
        self.set_slices(format!("Slice into {slices}"), true, markers);
    }

    /// Puts a slice marker at each hit of a drum loop. `dragged` is for the sensitivity
    /// slider, which moves the markers as it goes: whether the drag is over.
    pub(crate) fn find_slices(&mut self, dragged: Option<bool>) {
        let (Some(view), Some((_, sound))) = (&self.view.sample, self.sample_in_editor()) else { return };
        let place = |hit: usize| if view.snap == SnapTo::Zero { crossing_near(sound, hit) } else { hit } as u32;
        let found: Vec<u32> = hits(sound, view.sensitivity).into_iter().map(place).collect();
        if found.is_empty() {
            self.status =
                "No hits were found in the sample: turn the sensitivity up, put markers in by hand, or slice it evenly"
                    .into();
        }
        match dragged {
            // All of a drag is one step.
            Some(done) => self.set_slices("Find slices".into(), done, found),
            None if !found.is_empty() => self.set_slices(format!("Find slices ({})", found.len() + 1), true, found),
            None => {}
        }
    }

    pub(crate) fn set_slice_sensitivity(&mut self, sensitivity: f32, done: bool) {
        if let Some(view) = &mut self.view.sample {
            view.sensitivity = sensitivity.clamp(0.0, 1.0);
            self.find_slices(Some(done));
        }
    }

    /// Puts the sound of the sample in the editor back as it was loaded. Its slice markers
    /// and its loop stay where they are, as far as they fit the sound.
    pub(crate) fn reset_sample(&mut self) {
        let (Some(view), Some((wanted, _))) = (self.view.sample.clone(), self.sample_in_editor()) else { return };
        let Some(loaded) = self.samples.get(&wanted.original) else {
            self.status = "The sample is as it was loaded".into();
            return;
        };
        let frames = loaded.frames();
        // Stems are as long as the sample. Stems that are not as long as the sample was when
        // it was loaded, or are of another kind, go.
        let fits =
            |stem: &Arc<Sample>| (stem.frames(), stem.rate, stem.channels) == (frames, loaded.rate, loaded.channels);
        let stems_fit = self.stem_sounds().iter().all(|(_, stem)| fits(stem));
        let sample = SampleRef {
            hash: wanted.original.clone(),
            name: wanted.name.clone(),
            loop_points: wanted.loop_points.filter(|(_, end)| *end as usize <= frames),
            back_and_forth: wanted.back_and_forth && wanted.loop_points.is_some_and(|(_, end)| end as usize <= frames),
            slices: wanted.slices.iter().copied().filter(|at| (*at as usize) < frames).collect(),
            original: String::new(),
            grid: wanted.grid.clone(),
            ..Default::default()
        };
        // What is being heard is the sample as it was edited.
        if matches!(self.audition, Some(crate::Audition::Editor(_))) {
            self.stop_audition();
        }
        let both = |e: &mut Edit| {
            put(e, view.place, sample)?;
            match (stems_fit, view.place) {
                (false, Place::Bench(id)) => e.change_bench(|all| set_stems(all, id, &[])),
                _ => Ok(()),
            }
        };
        if self.edit("Reset sample", both) {
            self.view.sample = Some(SampleView { selection: (0, 0), shown: (0, frames), ..view });
            if !stems_fit {
                self.status = "The stems were taken off: they do not fit the sample as it was loaded".into();
            }
        }
    }

    pub(crate) fn clear_slices(&mut self) {
        if !self.slices().is_empty() {
            self.set_slices("Clear slice markers".into(), true, Vec::new());
        }
    }

    /// What an edit makes of one sound: the sample in the editor, or one of its stems. With
    /// the sound are the name of the edit, where each place of the old sound is in the new
    /// one, and what is selected afterwards. `clip` is what a paste puts in.
    fn edited(
        edit: SampleEdit,
        sound: &Sample,
        wanted: &SampleRef,
        view: &SampleView,
        clip: Option<&Sample>,
    ) -> Result<Change, String> {
        use SampleEdit::*;
        let (a, b) = view.selection;
        let cut = b - a;
        // With nothing selected, an edit that keeps the length is for each picked slice by
        // itself, and with no slice picked for all of the sample.
        let slice = |slice: &usize| {
            let start = if *slice == 0 { 0 } else { wanted.slices[slice - 1] as usize };
            start..wanted.slices.get(*slice).map_or(sound.frames(), |at| *at as usize)
        };
        let one = |part: Range<usize>| std::iter::once(part).collect();
        let parts: Vec<Range<usize>> = match (cut > 0, view.slices.is_empty()) {
            (true, _) => one(a..b),
            (false, false) => view.slices.iter().map(slice).collect(),
            (false, true) => one(0..sound.frames()),
        };
        // How much of a part a fade takes: the fade length, or all of the part.
        let fade = |part: &Range<usize>| match view.fade {
            ms if ms > 0.0 => ((ms as f64 * 0.001 * sound.rate) as usize).clamp(1, part.len().max(1)),
            _ => part.len(),
        };
        let seconds = |frames: usize| frames as f64 / sound.rate;
        let unmoved = |place: usize| Some(place);
        // What the edit makes of the sound, where each place of the old sound is in the new
        // one, and what is selected afterwards.
        let (label, new, moved, selection): Change = match edit {
            Trim | Cut | Copy | Delete if cut == 0 => return Err("Select a part of the sample first".into()),
            // A copy changes nothing.
            Copy => return Err(format!("Copied {:.3} s", seconds(cut))),
            Trim => {
                let moved = move |place: usize| (a..=b).contains(&place).then(|| place - a);
                ("Trim sample".into(), part_of(sound, a..b), std::rc::Rc::new(moved), (0, cut))
            }
            Cut | Delete => {
                let moved = move |place: usize| match place {
                    before if before <= a => Some(before),
                    after if after >= b => Some(after - cut),
                    _ => None,
                };
                let label = if edit == Cut { "Cut from sample" } else { "Delete from sample" };
                (label.into(), without(sound, a..b), std::rc::Rc::new(moved), (a, a))
            }
            Paste => {
                let Some(piece) = clip else {
                    return Err("There is nothing to paste: nothing was copied from a sample".into());
                };
                let piece = like(piece, sound);
                let pasted = piece.frames();
                let moved = move |place: usize| match place {
                    before if before <= a => Some(before),
                    after if after >= b => Some(after - cut + pasted),
                    _ => None,
                };
                ("Paste into sample".into(), replaced(sound, a..b, &piece), std::rc::Rc::new(moved), (a, a + pasted))
            }
            FadeIn => {
                let starts: Vec<_> = parts.iter().map(|part| part.start..part.start + fade(part)).collect();
                let new = scaled(sound, &starts, |i, length| i as f32 / length as f32);
                ("Fade sample in".into(), new, std::rc::Rc::new(unmoved), view.selection)
            }
            FadeOut => {
                let ends: Vec<_> = parts.iter().map(|part| part.end - fade(part)..part.end).collect();
                let new = scaled(sound, &ends, |i, length| 1.0 - (i + 1) as f32 / length as f32);
                ("Fade sample out".into(), new, std::rc::Rc::new(unmoved), view.selection)
            }
            Reverse => {
                let new = remade(sound, |wave| {
                    let mut wave = wave.to_vec();
                    parts.iter().for_each(|part| wave[part.clone()].reverse());
                    wave
                });
                ("Reverse sample".into(), new, std::rc::Rc::new(unmoved), view.selection)
            }
            Silence => {
                if cut == 0 && view.slices.is_empty() {
                    return Err("Select the part that is to be silent first".into());
                }
                let new = scaled(sound, &parts, |_, _| 0.0);
                ("Silence part of sample".into(), new, std::rc::Rc::new(unmoved), view.selection)
            }
            Normalise => {
                // A steady offset is where a channel is on average: all of the channel, so
                // that a low note in a short part is not taken for one.
                let mean =
                    |wave: &[f32]| (wave.iter().map(|v| *v as f64).sum::<f64>() / wave.len().max(1) as f64) as f32;
                let offsets: Vec<f32> = channels(sound).map(mean).collect();
                let peak = |part: &Range<usize>| {
                    let centred = |(wave, offset): (&[f32], &f32)| {
                        wave[part.clone()].iter().fold(0.0, |peak: f32, v| peak.max((v - offset).abs()))
                    };
                    channels(sound).zip(&offsets).map(centred).fold(0.0, f32::max)
                };
                // Each part comes up to full level by itself. A silent one is left as it is.
                let loud: Vec<(&Range<usize>, f32)> =
                    parts.iter().map(|part| (part, peak(part))).filter(|(_, peak)| *peak > 0.0).collect();
                if loud.is_empty() {
                    return Err("There is only silence there to normalise".into());
                }
                let mut offsets = offsets.iter();
                let new = remade(sound, |wave| {
                    let (mut wave, offset) = (wave.to_vec(), offsets.next().expect("one for each channel"));
                    for (part, peak) in &loud {
                        wave[(*part).clone()].iter_mut().for_each(|value| *value = (*value - offset) * NORMAL / peak);
                    }
                    wave
                });
                ("Normalise sample".into(), new, std::rc::Rc::new(unmoved), view.selection)
            }
            Gain(db) => {
                let new = scaled(sound, &parts, |_, _| 10f32.powf(db / 20.0));
                (format!("Change sample gain by {db:+.1} dB"), new, std::rc::Rc::new(unmoved), view.selection)
            }
            Rate(rate) => {
                let ratio = rate as f64 / sound.rate;
                let moved = move |place: usize| Some((place as f64 * ratio).round() as usize);
                let selection = (moved(a).unwrap(), moved(b).unwrap());
                let label = format!("Change sample rate to {} kHz", rate as f32 / 1000.0);
                (label, at_rate(sound, rate), std::rc::Rc::new(moved), selection)
            }
            Bits(bits) => {
                let new = Sample { bits, ..remade(sound, <[f32]>::to_vec) };
                (format!("Change sample to {bits} bit"), new, std::rc::Rc::new(unmoved), view.selection)
            }
            Crossfade => {
                let Some((start, end)) = wanted.loop_points.map(|(start, end)| (start as usize, end as usize)) else {
                    return Err("Set a loop first: select the part that is to go round, then Loop".into());
                };
                // No longer than the loop, and no longer than what there is before it.
                let length = ((view.crossfade as f64 * 0.001 * sound.rate) as usize).min(start).min(end - start);
                if length == 0 {
                    return Err("There is nothing before the loop to blend its end into".into());
                }
                let new = crossfaded(sound, (start, end), length);
                ("Crossfade loop".into(), new, std::rc::Rc::new(unmoved), view.selection)
            }
        };
        if new.frames() == 0 {
            return Err("That leaves nothing of the sample".into());
        }
        Ok((label, new, moved, selection))
    }

    pub(crate) fn edit_sample(&mut self, edit: SampleEdit) {
        use SampleEdit::*;
        let Some((wanted, sound)) = self.sample_in_editor().map(|(wanted, sound)| (wanted.clone(), sound.clone()))
        else {
            return;
        };
        // What is being heard is the sample as it was.
        if matches!(self.audition, Some(crate::Audition::Editor(_))) {
            self.stop_audition();
        }
        let view = self.view.sample.clone().expect("there is a sample in it");
        let (a, b) = view.selection;
        let stems: Vec<(Stem, Arc<Sample>)> = {
            let with_sound = |stem: &Stem| Some((stem.clone(), self.samples.get(&stem.hash)?.clone()));
            self.stems_in_editor().iter().filter_map(with_sound).collect()
        };
        // What is copied is copied from every lane, so that a paste keeps the lanes in step.
        if matches!(edit, Copy | Cut) && a < b {
            self.sample_clip = Some(part_of(&sound, a..b));
            self.stem_clips = stems.iter().map(|(stem, sound)| (stem.name.clone(), part_of(sound, a..b))).collect();
        }
        // An edit that changes the length, the rate or the bits works on every lane, so that
        // the lanes stay in step. Each other edit works on the lanes that are ticked.
        let every = matches!(edit, Trim | Cut | Copy | Delete | Paste | Rate(_) | Bits(_));
        let ticked = |lane: usize| every || view.lanes.get(lane).map_or(lane == 0, |lane| lane.tick);
        let mix = match ticked(0).then(|| Self::edited(edit, &sound, &wanted, &view, self.sample_clip.as_ref())) {
            Some(Err(why)) => {
                self.status = why;
                return;
            }
            Some(Ok(change)) => Some(change),
            None => None,
        };
        let mut lanes: Vec<(usize, Change)> = Vec::new();
        for (lane, (stem, sound)) in stems.iter().enumerate().filter(|(lane, _)| ticked(lane + 1)) {
            // What goes into a stem is what was copied from the stem of that name. With no
            // such stem it is silence, as long as what goes into the sample.
            let own = self.stem_clips.iter().find(|(name, _)| *name == stem.name).map(|(_, clip)| clip);
            let silent = |clip: &Sample| Sample { data: vec![0.0; clip.data.len()], ..part_of(clip, 0..0) };
            let silence = self.sample_clip.as_ref().map(silent);
            match Self::edited(edit, sound, &wanted, &view, own.or(silence.as_ref())) {
                Ok(change) => lanes.push((lane, change)),
                // A lane that the edit can do nothing with is left as it is.
                Err(why) if mix.is_none() && lanes.is_empty() => self.status = why,
                Err(_) => {}
            }
        }
        let Some((label, moved, selection)) = mix
            .as_ref()
            .or(lanes.first().map(|(_, change)| change))
            .map(|(label, _, moved, selection)| (label.clone(), moved.clone(), *selection))
        else {
            if !(0..=stems.len()).any(ticked) {
                self.status = "Tick a lane first: this edit works on the lanes that are ticked".into();
            }
            return;
        };
        // A sample in a slot has no stems.
        let (bench, kept) = match view.place {
            Place::Bench(id) => (id, self.doc.bench.iter().any(|one| one.id == id && one.keep)),
            Place::Slot { .. } => (0, true),
        };
        // Each stem that was changed is a new sound.
        let mut new_stems: Vec<Stem> = stems.iter().map(|(stem, _)| stem.clone()).collect();
        for (lane, (_, new, ..)) in &lanes {
            let name = new_stems[*lane].name.clone();
            new_stems[*lane].hash = self.keep_stem_sound(&name, new, kept);
        }
        let stems_changed = !lanes.is_empty();
        let frames_before = sound.frames();
        let Some((_, new, ..)) = mix else {
            // Only stems were changed: the sample itself, its markers and its loop are as they were.
            if self.edit(&label, |e| e.change_bench(|all| set_stems(all, bench, &new_stems))) {
                self.view.sample = Some(SampleView { selection, ..view });
            }
            return;
        };
        // The loop moves with the sound. A loop that has lost an end is no loop.
        let place = |at: u32| moved(at as usize).map(|at| at as u32);
        let loop_points = wanted.loop_points.and_then(|(start, end)| Some((place(start)?, place(end)?)));
        let loop_points = loop_points.filter(|(start, end)| start < end);

        let bytes = noot_storage::encode(&new);
        let hash = noot_storage::hash(&bytes);
        // What is kept in memory is what the file gives back: in 16 bits, each value is one
        // of the steps 16 bits have.
        let new = noot_storage::decode(&bytes).expect("it was written a moment ago");
        let (frames, shown) = (new.frames(), view.shown);
        // The slice markers move with the sound too. One that was in what is gone goes with it.
        let mut slices: Vec<u32> = wanted.slices.iter().filter_map(|at| place(*at)).collect();
        slices.retain(|at| (1..frames as u32).contains(at));
        slices.sort_unstable();
        slices.dedup();
        self.samples.insert(hash.clone(), Arc::new(new));
        let stored = StoredSample { hash: hash.clone(), name: wanted.name.clone(), bytes };
        match view.place {
            Place::Bench(_) if !kept => self.keep_for_bench(stored),
            _ if self.unsaved.iter().any(|sample| sample.hash == hash) => {}
            _ => self.unsaved.push(Arc::new(stored)),
        }
        // The sound it was loaded as is kept, for Reset. An edit that makes that sound again
        // leaves nothing to go back to.
        let original = if wanted.original.is_empty() { wanted.hash } else { wanted.original };
        let original = if original == hash { String::new() } else { original };
        // The grid stays on the beats that are left.
        let grid = wanted.grid.as_ref().map(|grid| crate::grid::moved_grid(grid, sound.rate, sound.frames(), &*moved));
        let back_and_forth = wanted.back_and_forth && loop_points.is_some();
        let sample = SampleRef {
            hash,
            name: wanted.name,
            loop_points,
            back_and_forth,
            slices,
            original,
            grid,
            ..Default::default()
        };
        let both = |e: &mut Edit| {
            put(e, view.place, sample)?;
            if stems_changed { e.change_bench(|all| set_stems(all, bench, &new_stems)) } else { Ok(()) }
        };
        if self.edit(&label, both) {
            // All of a sample that has changed its length is in view.
            let shown = if frames == frames_before { shown } else { (0, frames) };
            self.view.sample = Some(SampleView { selection, shown, ..view });
        }
    }

    pub(crate) fn save_sample_copy(&mut self, path: std::path::PathBuf) {
        let Some((_, sound)) = self.sample_in_editor() else { return };
        self.status = match std::fs::write(&path, noot_storage::encode(sound)) {
            Ok(()) => format!("Saved a copy of the sample as {}", path.display()),
            Err(e) => format!("{}: {e}", path.display()),
        };
    }

    /// After any change: the sample editor shows a sample that is there, and nothing past
    /// its end.
    pub(crate) fn keep_sample_view_in_step(&mut self) {
        match self.sample_in_editor().map(|(wanted, sound)| (sound.frames(), wanted.slices.len())) {
            Some((frames, markers)) => {
                let view = self.view.sample.as_mut().expect("there is a sample in it");
                view.selection = (view.selection.0.min(frames), view.selection.1.min(frames));
                view.shown = (view.shown.0.min(frames), view.shown.1.min(frames));
                view.slices.retain(|slice| *slice <= markers);
                if view.shown.0 >= view.shown.1 {
                    view.shown = (0, frames);
                }
            }
            None => (self.view.sample, self.view.send, self.view.stems) = (None, None, None),
        }
        self.find_hits_to_snap_to();
    }
}
