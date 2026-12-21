//! A module that records into a sample slot of another module (`part::RECORDER`): which slot
//! that is, and what becomes of a recording when it is over.

use crate::App;
use crate::files::Done;
use noot_doc::{Id, Module, SampleRef};
use noot_module_api::{Part, part};
use noot_storage::StoredSample;
use std::sync::Arc;

impl App {
    /// The first of the readings of a module that records into a sample slot. None for any
    /// other module.
    pub(crate) fn recorder_of(&self, module: Id) -> Option<usize> {
        let parts = self.table(&self.doc.module(module)?.kind)?.parts.as_slice();
        let at = parts.iter().position(|part| part.kind == part::RECORDER)?;
        Some(parts[..at].iter().map(Part::readings).sum())
    }

    /// How many seconds long the recording is that a module is making now. None while it
    /// makes none.
    pub fn recording_into(&self, module: Id) -> Option<f32> {
        let seconds = self.reading(module, self.recorder_of(module)?);
        (seconds > 0.0).then_some(seconds)
    }

    /// The modules that a recording can go into, each with how many sample slots it has:
    /// those that keep the sound in their slots in the project, but for a looper, which fills
    /// its slots itself.
    pub fn takes_recordings(&self) -> Vec<(Id, usize)> {
        let files = |m: &Module| self.plays_files(m.id) || self.sings_with_a_bank(m.id) || self.plays_sound_fonts(m.id);
        let keeps = |m: &Module| !files(m) && self.loops(m.id).is_none();
        let with_slots = self.doc.modules.iter().filter(|m| !m.samples.is_empty() && keeps(m));
        with_slots.map(|m| (m.id, m.samples.len())).collect()
    }

    pub(crate) fn record_into(&mut self, module: Id, into: Option<(Id, usize)>) {
        let takes = self.takes_recordings();
        let fits = |(target, slot): (Id, usize)| takes.iter().any(|(id, slots)| *id == target && slot < *slots);
        if self.recorder_of(module).is_none() || !into.is_none_or(fits) {
            return;
        }
        let name = self.module_name(module);
        let label = match into {
            Some((target, slot)) => format!("{name} records into slot {} of {}", slot + 1, self.module_name(target)),
            None => format!("{name} records into no slot"),
        };
        self.edit(&label, |e| e.change_module(module, |m| m.records_into = into));
    }

    /// Makes a sample of what a module recorded, for the slot it records into. `sound` is left
    /// and right samples in turn.
    pub(crate) fn keep_recording(&mut self, module: Id, sound: Vec<f32>) {
        let name = self.module_name(module);
        let into = self.doc.module(module).and_then(|m| m.records_into);
        let Some((target, slot)) = into else {
            self.status = format!("{name} has no sample slot to record into: choose one in its panel");
            return;
        };
        let rate = self.settings.audio.rate as f64;
        let sings = self.sings_again(target);
        let label = format!("Record into slot {} of {}", slot + 1, self.module_name(target));
        let session = self.session;
        self.job(move || {
            let sound = Arc::new(crate::loops::sample_of(&sound, rate));
            // It takes a moment to find the notes of a long recording, so it is done here.
            if sings {
                noot_engine::find_notes(&sound);
            }
            let bytes = noot_storage::encode(&sound);
            let hash = noot_storage::hash(&bytes);
            let name = format!("Recorded by {name}");
            let sample = SampleRef { hash: hash.clone(), name: name.clone(), ..Default::default() };
            let stored = StoredSample { hash, name, bytes };
            Done::RecordedInto { session, module: target, slot, label, stored, sound, sample }
        });
    }
}
