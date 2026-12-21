//! Recording sound: into the song beside what plays, into the slot of a sampler, or to a file
//! of its own. And measuring how late a sound comes back in from the sound card.

use crate::files::Done;
use crate::{Action, App, AudioSettings, Input, LongFile};
use noot_core::{TICKS_PER_BEAT, Tick};
use noot_doc::{Id, Link, LinkKind, SampleRef};
use noot_engine::{IN, Mark, OUT, RecordFrom, Turn};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender};

/// The most times round the loop that are kept of one recording: the last ones.
const MOST_TAKES: usize = 8;
/// How long the program listens for the click that measures the delay, in seconds.
const LISTEN_SECONDS: f64 = 1.0;
/// A click that comes back quieter than this is not told from noise.
const HEARD: f32 = 0.02;
/// What is quieter than this before the first sound of a sample is left out, and how much of
/// it is kept, in seconds.
const SILENCE: f32 = 0.004;
const LEAD_SECONDS: f64 = 0.005;

/// What becomes of a recording.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Use {
    /// A long file player for each time round, in its place in the song.
    Song,
    /// A sample in a slot of a module.
    Slot(Id, usize),
    /// A file, and nothing else.
    File,
}

/// A recording that is going on.
pub(crate) struct SoundTake {
    of: Use,
    /// The module that is recorded.
    module: Id,
    /// How many frames late its sound is: that much is left off the start.
    late: u64,
    /// The frames that have been recorded.
    frames: u64,
    marks: Vec<Mark>,
    /// Once it is to end: the number of frames it ends at. What was played just before then
    /// is still on its way in.
    until: Option<u64>,
    path: PathBuf,
    /// The project it was started in.
    session: u64,
    /// To the thread that writes the file. It ends when this is dropped.
    to: Sender<Vec<f32>>,
}

/// A recording that is over, and whose file is being finished.
pub(crate) struct Taken {
    of: Use,
    module: Id,
    marks: Vec<Mark>,
    frames: u64,
    path: PathBuf,
    session: u64,
}

/// A stretch of a recording in which the song played on without a jump.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Pass {
    /// Where it starts in the file, and how long it is, in frames.
    from: u64,
    frames: u64,
    /// Where the song was.
    at: Tick,
    /// It went on until the song jumped: to the end of the loop.
    whole: bool,
}

impl App {
    /// The inputs of the sound card, by id and name.
    pub fn sound_inputs(&self) -> &[(String, String)] {
        &self.inputs
    }

    /// The module whose sound is recorded while the song plays and record is on.
    pub fn records(&self) -> Option<Id> {
        self.view.records.filter(|id| self.doc.module(*id).is_some())
    }

    /// True while a sound is being recorded.
    pub fn recording_sound(&self) -> bool {
        self.sound_take.is_some()
    }

    /// True while what is heard is recorded to a file.
    pub fn recording_to_file(&self) -> bool {
        self.sound_take.as_ref().is_some_and(|take| take.of == Use::File)
    }

    /// True while a sound is recorded for this slot.
    pub fn recording_to_slot(&self, module: Id, slot: usize) -> bool {
        self.sound_take.as_ref().is_some_and(|take| take.of == Use::Slot(module, slot))
    }

    /// How many seconds of sound have been recorded.
    pub fn recorded_seconds(&self) -> Option<f64> {
        Some(self.sound_take.as_ref()?.frames as f64 / self.settings.audio.rate as f64)
    }

    /// True while the program listens for the click that measures the delay.
    pub fn measuring(&self) -> bool {
        self.measuring.is_some()
    }

    /// True for a module that puts out sound.
    pub fn makes_sound(&self, module: Id) -> bool {
        let Some(module) = self.doc.module(module) else { return false };
        let puts_out = self.descriptor(&module.kind).is_some_and(|d| !d.outputs.as_slice().is_empty());
        puts_out && !self.is_modulator(module)
    }

    /// Tells a new engine how late the sound card is.
    pub(crate) fn set_up_sound_in(&mut self) {
        let frames = self.settings.audio.round_trip_ms() * self.settings.audio.rate as f64 / 1000.0;
        self.engine.set_late(frames.round() as u32);
        // What was going on went with the old engine.
        self.measuring = None;
        self.close_sound_take();
    }

    /// The module for the input was added: without an input it would be silent.
    pub(crate) fn input_was_added(&mut self, module: Id) {
        if self.settings.audio.input == Input::Off {
            self.run(Action::SetAudio(AudioSettings { input: Input::System, ..self.settings.audio.clone() }));
        }
        self.view.records.get_or_insert(module);
        self.status = match self.audio.state().input {
            Some(Err(why)) => format!("No sound comes in: {why}"),
            _ => "The sound card input is on. Link this to an effect or to the main out to hear it".into(),
        };
    }

    pub(crate) fn sound_action(&mut self, action: Action) {
        match action {
            Action::RecordsSoundOf(module) => {
                self.view.records = module.filter(|id| self.makes_sound(*id));
                self.status = match self.records() {
                    Some(id) => format!(
                        "{} is recorded while the song plays and record is on in the Song tab",
                        self.module_name(id)
                    ),
                    None => "The song records no sound".into(),
                };
            }
            Action::RecordToFile => match &self.sound_take {
                Some(take) if take.of == Use::File => self.end_sound_take(),
                _ => {
                    if let Some(out) = self.doc.modules.iter().find(|m| m.kind == OUT).map(|m| m.id) {
                        self.start_sound_take(Use::File, out);
                    }
                }
            },
            Action::RecordToSlot { module, slot } if self.recording_to_slot(module, slot) => self.end_sound_take(),
            Action::RecordToSlot { module, slot } => {
                let input = self.doc.modules.iter().find(|m| m.kind == IN).map(|m| m.id);
                match self.records().filter(|id| *id != module).or(input) {
                    Some(from) => self.start_sound_take(Use::Slot(module, slot), from),
                    None => {
                        self.status = "There is nothing to record: add a Sound card in module, or choose a module \
to record in its menu"
                            .into();
                    }
                }
            }
            Action::MeasureDelay => self.measure_delay(),
            Action::SetPunch(punch) => self.view.punch = punch,
            _ => {}
        }
    }

    fn start_sound_take(&mut self, of: Use, module: Id) {
        if self.sound_take.is_some() || self.measuring.is_some() {
            self.status = "One recording at a time: end the other first".into();
            return;
        }
        let name = match of {
            Use::File => self.doc.name.clone(),
            _ => self.module_name(module),
        };
        let path = match self.new_recording(&name) {
            Ok(path) => path,
            Err(why) => {
                self.status = format!("Nothing is recorded: {why}");
                return;
            }
        };
        let (to, sound) = std::sync::mpsc::channel();
        let (rate, file, trim) = (self.settings.audio.rate, path.clone(), matches!(of, Use::Slot(..)));
        self.job(move || Done::Recorded { result: write(&file, rate, trim, sound), path: file });
        let from = RecordFrom::Module(module);
        self.drop_what_was_recorded();
        self.engine.record(Some(from));
        let (late, session) = (self.engine.late(from) as u64, self.session);
        let marks = Vec::new();
        self.sound_take = Some(SoundTake { of, module, late, frames: 0, marks, until: None, path, session, to });
        self.status = format!("Recording {name}");
    }

    /// The take ends once what was played until now has come in.
    fn end_sound_take(&mut self) {
        if let Some(take) = &mut self.sound_take {
            take.until.get_or_insert(take.frames + take.late);
        }
    }

    /// What the last recording left behind is not of the next one.
    fn drop_what_was_recorded(&mut self) {
        self.engine.recorded(&mut Vec::new(), &mut Vec::new());
    }

    /// Just before the song starts: the recording of a sound has to be there from its first
    /// frame.
    pub(crate) fn ready_to_record_sound(&mut self) {
        if self.view.song_mode
            && self.view.record
            && self.sound_take.is_none()
            && let Some(module) = self.records()
        {
            self.start_sound_take(Use::Song, module);
        }
    }

    /// Keeps the recording of sound going: takes what there is of it, and ends it when it is
    /// time.
    pub(crate) fn follow_sound(&mut self) {
        self.listen_for_the_click();
        // Record was switched on while the song played.
        if self.recording() {
            self.ready_to_record_sound();
        }
        let goes_on = self.recording() && self.records() == self.sound_take.as_ref().map(|take| take.module);
        if self.sound_take.as_ref().is_some_and(|take| take.of == Use::Song) && !goes_on {
            self.end_sound_take();
        }
        // A take that nothing can end any more is over: the module it records, or the one it
        // is for, has been taken out, or another project has been opened. Its file is kept.
        let there = |id: Id| self.doc.module(id).is_some();
        let lost = |take: &SoundTake| {
            let for_one_there = match take.of {
                Use::Slot(module, _) => there(module),
                _ => true,
            };
            take.session != self.session || !there(take.module) || !for_one_there
        };
        if self.sound_take.as_ref().is_some_and(lost) {
            self.engine.record(None);
            self.close_sound_take();
        }
        let Some(take) = &mut self.sound_take else { return };
        let (mut sound, mut marks) = (Vec::new(), Vec::new());
        self.engine.recorded(&mut sound, &mut marks);
        // A sound that is late was played that much before it came in: its first frames were
        // played before the recording started.
        let skip = take.late.saturating_sub(take.frames).min(sound.len() as u64 / 2) as usize;
        take.frames += sound.len() as u64 / 2;
        take.marks.extend(marks);
        sound.drain(..skip * 2);
        let _ = take.to.send(sound);
        if take.until.is_some_and(|until| take.frames >= until) {
            take.until = Some(u64::MAX);
            self.engine.record(None);
        }
        if take.marks.last().is_some_and(|mark| mark.turn == Turn::Ended) {
            if take.until.is_none() {
                self.status = "The recording ended by itself: the program could not keep up".into();
            }
            self.close_sound_take();
        }
    }

    /// There is no more to come of the recording. The thread that writes its file finishes it.
    fn close_sound_take(&mut self) {
        if let Some(take) = self.sound_take.take() {
            let SoundTake { of, module, marks, frames, late, path, session, .. } = take;
            self.taken.push(Taken { of, module, marks, frames: frames.saturating_sub(late), path, session });
        }
    }

    /// The file of a recording has been written. What it becomes is one step to undo.
    pub(crate) fn recording_written(&mut self, path: PathBuf, result: Result<LongFile, String>) {
        let Some(taken) = self.taken.iter().position(|taken| taken.path == path) else {
            // The file gave up while the recording still runs, as on a disk that is full:
            // there is nowhere for the rest to go.
            if let (true, Err(why)) = (self.sound_take.as_ref().is_some_and(|take| take.path == path), result) {
                self.sound_take = None;
                self.engine.record(None);
                self.status = format!("The recording was not written: {why}");
            }
            return;
        };
        let taken = self.taken.remove(taken);
        let file = match result {
            Ok(file) => file,
            Err(why) => {
                self.status = format!("The recording was not written: {why}");
                return;
            }
        };
        let seconds = file.seconds();
        match taken.of {
            // The project it was for has been closed.
            _ if taken.session != self.session => {
                self.status = format!("Recorded {seconds:.1} seconds to {}", taken.path.display());
            }
            Use::File => self.status = format!("Recorded {seconds:.1} seconds to {}", taken.path.display()),
            // With no sound at all there is nothing to put in the slot: what it holds stays.
            Use::Slot(..) if file.frames == 0 => {
                let _ = std::fs::remove_file(&taken.path);
                self.status = "Nothing was recorded: no sound came in".into();
            }
            // The module it was for has been taken out meanwhile.
            Use::Slot(module, _) if self.doc.module(module).is_none() => {
                self.status = format!("Recorded {seconds:.1} seconds to {}", taken.path.display());
            }
            Use::Slot(module, slot) => {
                self.run(Action::LoadSample { module, slot, path: taken.path });
            }
            Use::Song => self.as_played(|app| app.put_in_the_song(taken, file)),
        }
    }

    /// A long file player for each time round the loop, linked to where the module that was
    /// recorded is linked to. The last whole time round is heard, and the others are muted.
    fn put_in_the_song(&mut self, taken: Taken, file: LongFile) {
        let rate = file.rate;
        let shortest = (60.0 / self.doc.tempo * rate / 4.0) as u64;
        let mut passes = passes(&taken.marks, taken.frames);
        passes.retain(|pass| {
            let end = self.ticks_after(pass.at, pass.frames as f64 / rate);
            let (from, to) = self.punch().unwrap_or((pass.at, end));
            // A pass that comes to the loop from before it is kept from where the loop starts.
            pass.frames >= shortest && end.min(to) - pass.at.max(from) >= TICKS_PER_BEAT / 4
        });
        passes.drain(..passes.len().saturating_sub(MOST_TAKES));
        if passes.is_empty() {
            self.status = format!("Nothing was recorded while the song played. It is in {}", taken.path.display());
            return;
        }
        let heard = passes.iter().rposition(|pass| pass.whole).unwrap_or(0);

        // Where the file would start, had the block not been trimmed, and where the block is.
        let seconds = |frames: u64| frames as f64 / rate;
        let placed: Vec<(Tick, Tick, Tick)> = passes
            .iter()
            .map(|pass| {
                let end = self.ticks_after(pass.at, seconds(pass.frames));
                let (from, to) = self.punch().unwrap_or((pass.at, end));
                (self.ticks_before(pass.at, seconds(pass.from)), pass.at.max(from), end.min(to))
            })
            .collect();
        let name = self.module_name(taken.module);
        let path = taken.path.to_string_lossy().into_owned();
        let hash = noot_storage::hash(format!("{path}:{}", file.frames).as_bytes());
        let sample = SampleRef {
            hash,
            name: taken.path.file_name().unwrap_or_default().to_string_lossy().into_owned(),
            file: path.clone(),
            ..Default::default()
        };
        self.long_files.insert(path, Some(Ok(std::sync::Arc::new(file))));
        let Some(kind) = self.descriptor("noot.file") else { return };
        let values: Vec<f32> = kind.params.as_slice().iter().map(|p| p.default).collect();
        let links: Vec<_> =
            self.doc.links.iter().filter(|l| l.from == taken.module && l.kind == LinkKind::Audio).cloned().collect();
        let (pos, colour) = self.doc.module(taken.module).map_or(([0.0; 2], 0), |m| (m.pos, m.colour));
        let count = placed.len();
        let added = self.edit(&format!("Record {name}"), |e| {
            for (n, (origin, start, end)) in placed.into_iter().enumerate() {
                let name = if count > 1 { format!("{name} take {}", n + 1) } else { format!("{name} recorded") };
                let pos = [pos[0] + 30.0 * n as f32, pos[1] + 130.0 + 40.0 * n as f32];
                let player = e.add_module("noot.file", &name, values.clone(), 1, pos);
                e.change_module(player, |m| {
                    (m.samples[0], m.colour, m.mute) = (Some(sample.clone()), colour, n != heard);
                })?;
                for link in &links {
                    let copy = e.add_link(LinkKind::Audio, (player, 0), (link.to, link.to_port))?;
                    e.change_link(copy, |l| *l = Link { id: copy, from: player, from_port: 0, ..(**link).clone() })?;
                }
                let pattern = e.add_pattern(player, &name, 16, 4, 1)?;
                let block = e.add_block(pattern, start, (end - start).max(1))?;
                e.change_block(block, |b| b.offset = start - origin)?;
            }
            Ok(())
        });
        if !added {
            return;
        }
        self.status = match count {
            1 => format!("{name} was recorded into the song"),
            _ => format!("{count} takes of {name} were recorded. Take {} is heard: mute it to hear another", heard + 1),
        };
    }

    /// The loop, where only what is played inside it is kept.
    fn punch(&self) -> Option<(Tick, Tick)> {
        self.doc.loop_region.filter(|_| self.view.punch)
    }

    /// The place this many seconds before another place in the song. Below 0 for one before
    /// the song starts.
    fn ticks_before(&self, at: Tick, seconds: f64) -> Tick {
        let start = self.seconds_at(at) - seconds;
        if start >= 0.0 {
            return self.ticks_after(0, start);
        }
        (start * self.doc.tempo / 60.0 * TICKS_PER_BEAT as f64).round() as Tick
    }

    /// A file for a new recording: beside the project, or with the settings of the program
    /// for a project that has not been saved.
    pub(crate) fn new_recording(&self, name: &str) -> Result<PathBuf, String> {
        let folder = match &self.file {
            Some(file) => file.with_extension("recordings"),
            None => self.config.join("recordings"),
        };
        std::fs::create_dir_all(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
        let name: String = name.chars().map(|c| if "/\\:*?\"<>|".contains(c) { '-' } else { c }).collect();
        let path = |n: u32| folder.join(format!("{} {n}.wav", name.trim()));
        Ok((1..).map(path).find(|path| !path.exists()).expect("some number is free"))
    }

    fn measure_delay(&mut self) {
        if self.sound_take.is_some() || self.measuring.is_some() {
            self.status = "End the recording first".into();
            return;
        }
        if !matches!(self.audio.state().input, Some(Ok(_))) {
            self.status = "Choose a sound card input first".into();
            return;
        }
        self.run(Action::Stop);
        self.drop_what_was_recorded();
        self.engine.record(Some(RecordFrom::SoundCard));
        self.engine.click();
        self.measuring = Some(Vec::new());
        self.status = "Listening for the click".into();
    }

    fn listen_for_the_click(&mut self) {
        let Some(sound) = &mut self.measuring else { return };
        self.engine.recorded(sound, &mut Vec::new());
        let rate = self.settings.audio.rate as f64;
        if (sound.len() as f64) < 2.0 * LISTEN_SECONDS * rate {
            return;
        }
        let sound = self.measuring.take().unwrap_or_default();
        self.engine.record(None);
        self.status = match first_sound(&sound) {
            Some(frames) => {
                let ms = (frames as f64 * 1000.0 / rate) as f32;
                self.settings.audio.round_trip = Some(ms);
                self.save_settings();
                self.engine.set_late(frames as u32);
                format!("A sound comes back in {ms:.1} ms after it was played. Recordings are put right by that")
            }
            None => "The click was not heard. Put the microphone by the loudspeaker, or plug a cable from the \
output into the input, and turn the input up"
                .into(),
        };
    }
}

/// The frame at which the click in a recording starts. None where nothing is loud enough.
fn first_sound(sound: &[f32]) -> Option<usize> {
    let loudest = sound.iter().fold(0f32, |loudest, x| loudest.max(x.abs()));
    let found = sound.iter().position(|x| x.abs() >= loudest / 2.0)?;
    (loudest >= HEARD).then_some(found / 2)
}

/// The stretches of a recording in which the song played on without a jump.
fn passes(marks: &[Mark], frames: u64) -> Vec<Pass> {
    let next = marks.iter().skip(1).map(Some).chain([None]);
    let all = marks.iter().zip(next).filter_map(|(mark, next)| {
        let Turn::Plays(at) = mark.turn else { return None };
        let end = next.map_or(frames, |next| next.frame.min(frames));
        let whole = next.is_some_and(|next| matches!(next.turn, Turn::Plays(_)));
        Some(Pass { from: mark.frame, frames: end.saturating_sub(mark.frame), at, whole })
    });
    all.collect()
}

/// Writes a recording as it comes in, until there is no more of it. With `trim`, the
/// silence before its first sound is left out.
fn write(path: &Path, rate: u32, mut trim: bool, sound: Receiver<Vec<f32>>) -> Result<LongFile, String> {
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: rate,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let failed = |e: hound::Error| format!("{}: {e}", path.display());
    let mut wav = hound::WavWriter::create(path, spec).map_err(failed)?;
    let (mut waiting, mut lead) = (0, Vec::new());
    while let Ok(mut part) = sound.recv() {
        if trim {
            lead.append(&mut part);
            let first = lead.iter().position(|x: &f32| x.abs() > SILENCE);
            let kept = 2 * (LEAD_SECONDS * rate as f64) as usize;
            let from = first.unwrap_or(lead.len()).saturating_sub(kept) / 2 * 2;
            lead.drain(..from);
            if first.is_none() {
                continue;
            }
            (trim, part) = (false, std::mem::take(&mut lead));
        }
        part.iter().try_for_each(|x| wav.write_sample(*x)).map_err(failed)?;
        waiting += part.len();
        // Every few seconds the file is made whole, so that little is lost if the program is
        // stopped.
        if waiting > 8 * rate as usize {
            wav.flush().map_err(failed)?;
            waiting = 0;
        }
    }
    wav.finalize().map_err(failed)?;
    LongFile::read(path)
}
