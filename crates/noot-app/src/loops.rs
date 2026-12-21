//! The loops of a looper: its buttons, and what it has recorded, which is kept in the project
//! as samples.

use crate::files::Done;
use crate::{Action, App, CLIP_PLAYER};
use noot_core::Sample;
use noot_doc::{Id, LinkKind, SampleRef, Take};
use noot_module_api::clip::BEATS;
use noot_module_api::looper::{EMPTY, READINGS, WAITS};
use noot_module_api::{Part, part};
use noot_storage::StoredSample;
use std::sync::Arc;

/// The most takes that are kept for one slot: the last ones.
const MOST_TAKES: usize = 16;

/// What a slot of a looper does now.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LoopNow {
    /// One of the numbers of `noot_module_api::looper`: `EMPTY`, `RECORDING` and so on.
    pub does: u32,
    /// It waits for the next bar or beat to do something else.
    pub waits: bool,
    /// How far through its loop it is, from 0 to 1.
    pub along: f32,
    /// How long the loop is, or how long it has been recorded for.
    pub beats: f32,
}

/// A loop that a looper has recorded, on its way into the project.
pub(crate) struct Kept {
    pub session: u64,
    module: Id,
    slot: usize,
    beats: f32,
    /// The tempo at which the loop is that many beats long.
    tempo: f64,
    stored: StoredSample,
    sound: Sample,
}

/// A sample of sound that came from a module: `sound` is left and right samples in turn. It
/// has one channel where both sides are the same.
pub(crate) fn sample_of(sound: &[f32], rate: f64) -> Sample {
    let side = |side: usize| sound.iter().skip(side).step_by(2).copied();
    let mono = side(0).eq(side(1));
    let data: Vec<f32> = if mono { side(0).collect() } else { side(0).chain(side(1)).collect() };
    Sample { rate, channels: if mono { 1 } else { 2 }, bits: 32, data, state: Vec::new() }
}

impl App {
    /// The part of a module that has its loops, and which of its readings is the first of it.
    pub(crate) fn loops(&self, module: Id) -> Option<(&Part, usize)> {
        let parts = self.table(&self.doc.module(module)?.kind)?.parts.as_slice();
        let at = parts.iter().position(|part| part.kind == part::LOOPS)?;
        Some((&parts[at], parts[..at].iter().map(Part::readings).sum()))
    }

    /// What a slot of a looper does now. None for a module that records no loops.
    pub fn loop_now(&self, module: Id, slot: usize) -> Option<LoopNow> {
        let (_, first) = self.loops(module)?;
        let reads = |at: usize| self.reading(module, first + slot * READINGS + at);
        let does = reads(0);
        let (number, waits) = (does as u32 % WAITS, does as u32 >= WAITS);
        Some(LoopNow { does: number, waits, along: does.fract(), beats: reads(1) })
    }

    /// The takes that are kept of a slot, the newest first.
    pub fn takes(&self, module: Id, slot: usize) -> Vec<&Take> {
        let takes = self.doc.module(module).map_or(&[][..], |m| &m.takes);
        takes.iter().rev().filter(|take| take.slot == slot).collect()
    }

    pub(crate) fn loop_action(&mut self, action: Action) {
        match action {
            Action::PressLoop { module, slot, button } => self.live.tap(module, button + slot as i32),
            Action::UseTake { module, slot, number } => self.as_played(|app| app.use_take(module, slot, number)),
            Action::TakeToPlayer { module, slot, clips } => self.take_to_player(module, slot, clips),
            _ => {}
        }
    }

    /// The setting of how many beats the loop in a slot lasts. The settings of the loops are
    /// in one row after another: their volumes, speeds, directions and lengths.
    fn beats_of(&self, module: Id, slot: usize) -> Option<usize> {
        let volumes = self.loops(module)?.0.params.as_slice();
        Some(*volumes.get(slot)? as usize + 3 * volumes.len())
    }

    fn use_take(&mut self, module: Id, slot: usize, number: u32) {
        let Some(take) = self.takes(module, slot).into_iter().find(|take| take.number == number).cloned() else {
            return;
        };
        let Some(beats) = self.beats_of(module, slot) else { return };
        let label = format!("Use take {number} in slot {} of {}", slot + 1, self.module_name(module));
        self.edit(&label, |e| {
            e.change_module(module, |m| (m.samples[slot], m.params[beats]) = (Some(take.sample), take.beats))
        });
    }

    /// A sample player or a clip player with the loop in its first slot, linked to the output.
    fn take_to_player(&mut self, module: Id, slot: usize, clips: bool) {
        let Some(from) = self.doc.module(module) else { return };
        let Some(sample) = from.samples.get(slot).cloned().flatten() else {
            self.status = "There is no loop in this slot yet".into();
            return;
        };
        let (pos, out) = (from.pos, self.doc.modules.iter().find(|m| m.kind == crate::OUT).map(|m| m.id));
        let (id, called) = if clips { (CLIP_PLAYER, "clip") } else { ("noot.sampler", "sample") };
        let Some(kind) = self.descriptor(id) else { return };
        let mut values: Vec<f32> = kind.params.as_slice().iter().map(|param| param.default).collect();
        if clips && let Some(beats) = self.beats_of(module, slot) {
            values[BEATS] = from.params[beats];
        }
        let (slots, small) = (kind.sample_slots as usize, crate::small_view(kind));
        let name = sample.name.clone();
        self.edit(&format!("Put {name} in a {called} player"), |e| {
            let player = e.add_module(id, &name, values, slots, [pos[0] + 40.0, pos[1] + 180.0]);
            e.change_module(player, |m| (m.samples[0], m.small) = (Some(sample), small))?;
            out.map_or(Ok(()), |out| e.add_link(LinkKind::Audio, (player, 0), (out, 0)).map(|_| ()))
        });
    }

    /// Asks the loopers for what they have recorded since the last time, and takes in what
    /// they were asked for. The same for the modules that record into a sample slot.
    pub(crate) fn follow_loops(&mut self) {
        for module in self.doc.modules.clone() {
            if let Some(first) = self.recorder_of(module.id) {
                let ended = self.reading(module.id, first + 1) as u32;
                if ended > self.loops_seen.insert((module.id, 0), ended).unwrap_or(0) {
                    self.engine.ask(module.id, 0);
                }
            }
            let Some((part, first)) = self.loops(module.id) else { continue };
            for slot in 0..part.params.as_slice().len() {
                let changes = self.reading(module.id, first + slot * READINGS + 2) as u32;
                let seen = self.loops_seen.insert((module.id, slot), changes).unwrap_or(0);
                if changes > seen {
                    self.engine.ask(module.id, slot);
                }
            }
        }
        while let Some(held) = self.engine.held() {
            let (module, slot) = (held.module, held.slot);
            // A sound that changed while it was handed over is not one to keep. What the
            // module holds now is asked for again.
            if !held.whole {
                self.loops_seen.remove(&(module, slot));
                continue;
            }
            if self.recorder_of(module).is_some() && !held.sound.is_empty() {
                self.keep_recording(module, held.sound);
                continue;
            }
            let Some(now) = self.loop_now(module, slot) else { continue };
            if !held.sound.is_empty() {
                self.keep_loop(module, slot, now.beats, held.sound);
            } else if now.does == EMPTY {
                self.as_played(|app| app.clear_loop(module, slot));
            }
        }
    }

    fn clear_loop(&mut self, module: Id, slot: usize) {
        let there = self.doc.module(module).is_some_and(|m| m.samples[slot].is_some());
        if let Some(beats) = self.beats_of(module, slot).filter(|_| there) {
            let label = format!("Clear slot {} of {}", slot + 1, self.module_name(module));
            self.edit(&label, |e| e.change_module(module, |m| (m.samples[slot], m.params[beats]) = (None, 0.0)));
        }
    }

    /// Makes a sample of a loop. `sound` is left and right samples in turn.
    fn keep_loop(&mut self, module: Id, slot: usize, beats: f32, sound: Vec<f32>) {
        let frames = sound.len() / 2;
        // A loop that was put in the slot as a sample keeps its sample rate.
        let was = self.sample(module, slot).filter(|was| was.frames() == frames);
        let rate = was.map_or(self.settings.audio.rate as f64, |was| was.rate);
        let name = format!("{} {}", self.module_name(module), slot + 1);
        let session = self.session;
        self.job(move || {
            let sound = sample_of(&sound, rate);
            let bytes = noot_storage::encode(&sound);
            let stored = StoredSample { hash: noot_storage::hash(&bytes), name, bytes };
            let tempo = 60.0 * beats as f64 * rate / frames as f64;
            Done::Loop(Kept { session, module, slot, beats, tempo, stored, sound })
        });
    }

    /// A loop that has been made a sample goes into its slot, and among the takes of the slot.
    pub(crate) fn loop_kept(&mut self, kept: Kept) {
        let Kept { module, slot, beats, tempo, stored, sound, .. } = kept;
        let (Some(m), Some(setting)) = (self.doc.module(module).cloned(), self.beats_of(module, slot)) else { return };
        let frames = sound.frames() as f64;
        // The first loop, recorded while the song is stopped, says how fast the song is. One
        // that was recorded in time with the song is as long as its beats, to the frame.
        let alone = m.samples.iter().enumerate().all(|(other, sample)| other == slot || sample.is_none());
        let sets_tempo = !self.playing && alone && (frames - frames * tempo / self.doc.tempo).abs() > 1.0;
        let tempo = sets_tempo.then_some(tempo).filter(|tempo| (20.0..=400.0).contains(tempo));
        // After an undo, the loop is one that was kept before.
        let before = m.takes.iter().find(|take| take.slot == slot && take.sample.hash == stored.hash).cloned();
        let number = self.takes(module, slot).first().map_or(0, |take| take.number) + 1;
        let take = before.clone().unwrap_or_else(|| {
            let name = format!("{} take {number}", stored.name);
            Take { slot, number, beats, sample: SampleRef { hash: stored.hash.clone(), name, ..Default::default() } }
        });
        self.samples.insert(stored.hash.clone(), Arc::new(sound));
        if !self.unsaved.iter().any(|s| s.hash == stored.hash) {
            self.unsaved.push(Arc::new(StoredSample { name: take.sample.name.clone(), ..stored }));
        }
        let project = self.doc.name.clone();
        let label = match &before {
            Some(take) => format!("Go back to {}", take.sample.name),
            None => format!("Record {}", take.sample.name),
        };
        let done = self.as_played(|app| {
            app.edit(&label, |e| {
                tempo.into_iter().for_each(|tempo| e.set_project(&project, tempo));
                e.change_module(module, |m| {
                    (m.samples[slot], m.params[setting]) = (Some(take.sample.clone()), take.beats);
                    if before.is_none() {
                        m.takes.push(take);
                        let of_slot = m.takes.iter().filter(|take| take.slot == slot).count();
                        if of_slot > MOST_TAKES {
                            let oldest = m.takes.iter().position(|take| take.slot == slot);
                            oldest.into_iter().for_each(|oldest| drop(m.takes.remove(oldest)));
                        }
                    }
                })
            })
        });
        if let Some(tempo) = tempo.filter(|_| done) {
            self.status = format!("The first loop sets the tempo: {tempo:.2} beats a minute");
        }
    }
}
