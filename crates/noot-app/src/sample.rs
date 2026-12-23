//! The sample editor: what it shows, and its edits. A sample is never changed. Each edit
//! makes a new version and points the slot at it, so undo goes back to the version before.

use crate::{App, Tab};
use noot_core::Sample;
use noot_doc::{Id, SampleRef};
use noot_storage::StoredSample;
use std::f64::consts::PI;
use std::ops::Range;
use std::sync::Arc;

/// What the sample editor shows.
#[derive(Clone, Debug, PartialEq)]
pub struct SampleView {
    pub module: Id,
    pub slot: usize,
    /// The selected frames: from the first up to, not including, the second. Where the two
    /// are the same nothing is selected, and that is where a paste goes.
    pub selection: (usize, usize),
    /// The frames in view.
    pub shown: (usize, usize),
    /// A selection starts and ends where the wave crosses zero, so that a cut there does
    /// not click.
    pub snap: bool,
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
    /// As loud as it can be with a little room to spare.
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
fn channels(sample: &Sample) -> impl Iterator<Item = &[f32]> {
    sample.data.chunks(sample.frames().max(1))
}

/// A sample of the same kind, with each channel made from the old one.
fn remade(sample: &Sample, channel: impl FnMut(&[f32]) -> Vec<f32>) -> Sample {
    let data = channels(sample).flat_map(channel).collect();
    Sample { channels: sample.channels, rate: sample.rate, bits: sample.bits, data, state: Vec::new() }
}

fn part_of(sample: &Sample, frames: Range<usize>) -> Sample {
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
fn scaled(sample: &Sample, parts: &[Range<usize>], gain: impl Fn(usize, usize) -> f32) -> Sample {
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
    let frame = |wave: &[f32], i: usize| {
        let at = i as f64 / ratio;
        let around = (at.floor() as i64 - reach + 1).max(0)..(at.floor() as i64 + reach + 1).min(frames);
        let weighed = around.map(|k| {
            let x = (at - k as f64) * cutoff;
            let sinc = if x == 0.0 { 1.0 } else { (PI * x).sin() / (PI * x) };
            let window = if x.abs() < REACH { 0.5 + 0.5 * (PI * x / REACH).cos() } else { 0.0 };
            wave[k as usize] as f64 * sinc * window * cutoff
        });
        weighed.sum::<f64>() as f32
    };
    Sample { rate: rate as f64, ..remade(sample, |wave| (0..new_frames).map(|i| frame(wave, i)).collect()) }
}

/// A copied piece as another sample can take it: with that sample's number of channels, at
/// its rate.
fn like(piece: &Sample, other: &Sample) -> Sample {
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
fn crossing_near(sample: &Sample, frame: usize) -> usize {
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
        let view = self.view.sample.as_ref()?;
        let wanted = self.doc.module(view.module)?.samples.get(view.slot)?.as_ref()?;
        Some((wanted, self.samples.get(&wanted.hash)?))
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
        let Some(frames) = self.sample(module, slot).map(|sound| sound.frames()) else {
            self.status = "There is no sample in that slot to edit".into();
            return;
        };
        // The sound of an instrument is many sounds in a row, and its zones say where each is.
        let wanted = self.doc.module(module).and_then(|m| m.samples.get(slot)?.as_ref());
        if wanted.is_some_and(|sample| !sample.zones.is_empty()) {
            self.status = "The sound of an instrument out of a SoundFont file is not edited here".into();
            return;
        }
        let (selection, shown) = ((0, 0), (0, frames));
        self.view.sample = Some(SampleView {
            module,
            slot,
            selection,
            shown,
            snap: true,
            crossfade: 10.0,
            fade: 0.0,
            sensitivity: 0.5,
            slices: Vec::new(),
        });
        self.view.tab = Tab::Modules;
    }

    pub(crate) fn select_in_sample(&mut self, from: usize, to: usize) {
        let Some((_, sound)) = self.sample_in_editor() else { return };
        let snap = self.view.sample.as_ref().is_some_and(|view| view.snap);
        let place = |frame: usize| {
            let frame = frame.min(sound.frames());
            if snap { crossing_near(sound, frame) } else { frame }
        };
        let selection = (place(from.min(to)), place(from.max(to)));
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

    /// Sets the loop to the selection, or takes it away.
    pub(crate) fn set_sample_loop(&mut self, on: bool) {
        let (Some(view), Some((wanted, _))) = (self.view.sample.clone(), self.sample_in_editor()) else { return };
        let (start, end) = view.selection;
        if on && start == end {
            self.status = "Select the part of the sample that is to go round first".into();
            return;
        }
        let loop_points = on.then_some((start as u32, end as u32));
        let (sample, label) = (SampleRef { loop_points, ..wanted.clone() }, if on { "Set loop" } else { "Clear loop" });
        self.edit(label, |e| e.change_module(view.module, |m| m.samples[view.slot] = Some(sample)));
    }

    fn set_slices(&mut self, label: String, done: bool, slices: Vec<u32>) {
        let Some((module, slot)) = self.view.sample.as_ref().map(|view| (view.module, view.slot)) else { return };
        self.put_slices(module, slot, label, done, slices);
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
        let (Some(view), Some((_, sound))) = (&self.view.sample, self.sample_in_editor()) else { return };
        let to = if view.snap { crossing_near(sound, to.min(sound.frames())) } else { to };
        if let Some(slices) = moved(self.slices(), slice, to, sound.frames()) {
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
        let place = |hit: usize| if view.snap { crossing_near(sound, hit) } else { hit } as u32;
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
        let Some(frames) = self.samples.get(&wanted.original).map(|sound| sound.frames()) else {
            self.status = "The sample is as it was loaded".into();
            return;
        };
        let sample = SampleRef {
            hash: wanted.original.clone(),
            name: wanted.name.clone(),
            loop_points: wanted.loop_points.filter(|(_, end)| *end as usize <= frames),
            slices: wanted.slices.iter().copied().filter(|at| (*at as usize) < frames).collect(),
            original: String::new(),
            ..Default::default()
        };
        // What is being heard is the sample as it was edited.
        if matches!(self.audition, Some(crate::Audition::Editor(_))) {
            self.stop_audition();
        }
        if self.edit("Reset sample", |e| e.change_module(view.module, |m| m.samples[view.slot] = Some(sample))) {
            self.view.sample = Some(SampleView { selection: (0, 0), shown: (0, frames), ..view });
        }
    }

    pub(crate) fn clear_slices(&mut self) {
        if !self.slices().is_empty() {
            self.set_slices("Clear slice markers".into(), true, Vec::new());
        }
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
        type Moved = Box<dyn Fn(usize) -> Option<usize>>;
        let (label, new, moved, selection): (String, Sample, Moved, (usize, usize)) = match edit {
            Trim | Cut | Copy | Delete if cut == 0 => {
                self.status = "Select a part of the sample first".into();
                return;
            }
            Copy => {
                self.sample_clip = Some(part_of(&sound, a..b));
                self.status = format!("Copied {:.3} s", seconds(cut));
                return;
            }
            Trim => {
                let moved = move |place: usize| (a..=b).contains(&place).then(|| place - a);
                ("Trim sample".into(), part_of(&sound, a..b), Box::new(moved), (0, cut))
            }
            Cut | Delete => {
                if edit == Cut {
                    self.sample_clip = Some(part_of(&sound, a..b));
                }
                let moved = move |place: usize| match place {
                    before if before <= a => Some(before),
                    after if after >= b => Some(after - cut),
                    _ => None,
                };
                let label = if edit == Cut { "Cut from sample" } else { "Delete from sample" };
                (label.into(), without(&sound, a..b), Box::new(moved), (a, a))
            }
            Paste => {
                let Some(piece) = &self.sample_clip else {
                    self.status = "There is nothing to paste: nothing was copied from a sample".into();
                    return;
                };
                let piece = like(piece, &sound);
                let pasted = piece.frames();
                let moved = move |place: usize| match place {
                    before if before <= a => Some(before),
                    after if after >= b => Some(after - cut + pasted),
                    _ => None,
                };
                ("Paste into sample".into(), replaced(&sound, a..b, &piece), Box::new(moved), (a, a + pasted))
            }
            FadeIn => {
                let starts: Vec<_> = parts.iter().map(|part| part.start..part.start + fade(part)).collect();
                let new = scaled(&sound, &starts, |i, length| i as f32 / length as f32);
                ("Fade sample in".into(), new, Box::new(unmoved), view.selection)
            }
            FadeOut => {
                let ends: Vec<_> = parts.iter().map(|part| part.end - fade(part)..part.end).collect();
                let new = scaled(&sound, &ends, |i, length| 1.0 - (i + 1) as f32 / length as f32);
                ("Fade sample out".into(), new, Box::new(unmoved), view.selection)
            }
            Reverse => {
                let new = remade(&sound, |wave| {
                    let mut wave = wave.to_vec();
                    parts.iter().for_each(|part| wave[part.clone()].reverse());
                    wave
                });
                ("Reverse sample".into(), new, Box::new(unmoved), view.selection)
            }
            Normalise => {
                let peak = |part: &Range<usize>| {
                    channels(&sound).flat_map(|wave| &wave[part.clone()]).fold(0.0, |peak: f32, v| peak.max(v.abs()))
                };
                // Each part comes up to full level by itself. A silent one is left as it is.
                let loud: Vec<(&Range<usize>, f32)> =
                    parts.iter().map(|part| (part, peak(part))).filter(|(_, peak)| *peak > 0.0).collect();
                if loud.is_empty() {
                    self.status = "There is only silence there to normalise".into();
                    return;
                }
                let new = remade(&sound, |wave| {
                    let mut wave = wave.to_vec();
                    for (part, peak) in &loud {
                        wave[(*part).clone()].iter_mut().for_each(|value| *value *= NORMAL / peak);
                    }
                    wave
                });
                ("Normalise sample".into(), new, Box::new(unmoved), view.selection)
            }
            Gain(db) => {
                let new = scaled(&sound, &parts, |_, _| 10f32.powf(db / 20.0));
                (format!("Change sample gain by {db:+.1} dB"), new, Box::new(unmoved), view.selection)
            }
            Rate(rate) => {
                let ratio = rate as f64 / sound.rate;
                let moved = move |place: usize| Some((place as f64 * ratio).round() as usize);
                let selection = (moved(a).unwrap(), moved(b).unwrap());
                let label = format!("Change sample rate to {} kHz", rate as f32 / 1000.0);
                (label, at_rate(&sound, rate), Box::new(moved), selection)
            }
            Bits(bits) => {
                let new = Sample { bits, ..remade(&sound, <[f32]>::to_vec) };
                (format!("Change sample to {bits} bit"), new, Box::new(unmoved), view.selection)
            }
            Crossfade => {
                let Some((start, end)) = wanted.loop_points.map(|(start, end)| (start as usize, end as usize)) else {
                    self.status = "Set a loop first: select the part that is to go round, then Loop".into();
                    return;
                };
                // No longer than the loop, and no longer than what there is before it.
                let length = ((view.crossfade as f64 * 0.001 * sound.rate) as usize).min(start).min(end - start);
                if length == 0 {
                    self.status = "There is nothing before the loop to blend its end into".into();
                    return;
                }
                let new = crossfaded(&sound, (start, end), length);
                ("Crossfade loop".into(), new, Box::new(unmoved), view.selection)
            }
        };
        if new.frames() == 0 {
            self.status = "That leaves nothing of the sample".into();
            return;
        }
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
        if !self.unsaved.iter().any(|sample| sample.hash == hash) {
            self.unsaved.push(Arc::new(StoredSample { hash: hash.clone(), name: wanted.name.clone(), bytes }));
        }
        // The sound it was loaded as is kept, for Reset. An edit that makes that sound again
        // leaves nothing to go back to.
        let original = if wanted.original.is_empty() { wanted.hash } else { wanted.original };
        let original = if original == hash { String::new() } else { original };
        let sample = SampleRef { hash, name: wanted.name, loop_points, slices, original, ..Default::default() };
        if self.edit(&label, |e| e.change_module(view.module, |m| m.samples[view.slot] = Some(sample))) {
            // All of a sample that has changed its length is in view.
            let shown = if frames == sound.frames() { shown } else { (0, frames) };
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
            None => self.view.sample = None,
        }
    }
}
