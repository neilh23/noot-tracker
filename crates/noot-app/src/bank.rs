//! Voice banks, which a module that sings with one reads from the disk (`part::BANK`). The
//! project names the folder or the zip file of a bank, and holds nothing of it.

use crate::App;
use noot_doc::{Id, Module, SampleRef};
use noot_engine::bank::Open;
use noot_module_api::part;
use noot_sung::bank::Kind;
use noot_sung::{Language, Reading};
use std::path::PathBuf;
use std::sync::Arc;

/// A line of words as a module will sing it.
pub struct Line {
    pub reading: Reading,
    /// For a module that sings with a bank: the names of the pieces that each note of the
    /// reading is sung with.
    pub pieces: Option<Vec<String>>,
    /// Its words were read with the dictionary: how a word is said can be put right.
    pub put_right: bool,
}

impl Line {
    /// What is written under a note of the line: the pieces of a bank, or else its sounds.
    pub fn under(&self, note: usize) -> String {
        match &self.pieces {
            Some(pieces) => pieces.get(note).cloned().unwrap_or_default(),
            None => self.reading.notes.get(note).map_or(String::new(), |note| noot_sung::spelled(&note.sounds)),
        }
    }
}

impl App {
    /// True for a module that sings with a voice bank: one with a bank among its parts.
    pub fn sings_with_a_bank(&self, module: Id) -> bool {
        let kind = self.doc.module(module).and_then(|m| self.table(&m.kind));
        kind.is_some_and(|kind| kind.parts.as_slice().iter().any(|part| part.kind == part::BANK))
    }

    /// The bank of a module that sings with one, or why it cannot be read. None for a module
    /// that has no bank yet, and for one that does not sing with a bank.
    pub fn bank(&self, module: &Module) -> Option<Result<Arc<Open>, String>> {
        let named = module.samples.first()?.as_ref().filter(|_| self.sings_with_a_bank(module.id))?;
        Some(noot_engine::bank::open(&named.file))
    }

    /// Which voice of its bank a module sings with, and the setting that says so.
    pub fn voice_of_bank(&self, module: &Module, bank: &Open) -> (usize, usize) {
        let parts = self.view_parts(&module.kind);
        let param =
            parts.iter().find(|part| part.kind == part::BANK).map_or(0, |part| part.params.as_slice()[0] as usize);
        let voice = module.params.get(param).copied().unwrap_or(0.0).round() as usize;
        (voice.min(bank.bank.voices.len().saturating_sub(1)), param)
    }

    /// What the Latin letters of the words of a module that sings with a bank are read as,
    /// and the setting that says so, if its kind has one.
    pub fn language_of_bank(&self, module: &Module) -> (Language, Option<usize>) {
        let parts = self.view_parts(&module.kind);
        let bank = parts.iter().find(|part| part.kind == part::BANK);
        let param = bank.and_then(|part| part.params.as_slice().get(1)).map(|param| *param as usize);
        let switch = param.and_then(|param| module.params.get(param)).copied().unwrap_or(0.0);
        (Language::of(switch), param)
    }

    /// How a line of words is read for a slot of a module: for its bank, if it sings with one.
    pub fn read_line(&self, module: &Module, slot: usize, text: &str) -> Line {
        let Some(Ok(bank)) = self.bank(module) else {
            return Line { reading: noot_sung::read(text, &self.doc.said), pieces: None, put_right: true };
        };
        let voice = self.voice_of_bank(module, &bank).0;
        let language = self.language_of_bank(module).0;
        let alone = module.by_note.contains(&slot);
        let sung = noot_sung::bank::read(text, &self.doc.said, &bank.names, voice, alone, language);
        let names = |(pieces, _): &(Vec<u32>, usize)| {
            pieces.iter().map(|piece| bank.names.name(*piece)).collect::<Vec<_>>().join(" + ")
        };
        let pieces = Some(sung.pieces.iter().map(names).collect());
        Line { reading: sung.reading, pieces, put_right: bank.names.reads(language) == Kind::English }
    }

    /// Gives a module that sings with a bank its bank: a folder, or a zip file. The bank stays
    /// where it is: the project keeps its path.
    pub(crate) fn load_bank(&mut self, module: Id, slot: usize, path: PathBuf) {
        let file = path.to_string_lossy().into_owned();
        match noot_engine::bank::open(&file) {
            Ok(bank) => {
                let name = bank.bank.name.clone();
                let hash = noot_storage::hash(file.as_bytes());
                let sample = SampleRef { hash, name: name.clone(), file, ..Default::default() };
                self.edit(&format!("Load the voice bank {name} into {}", self.module_name(module)), |e| {
                    e.change_module(module, |m| {
                        if let Some(slot) = m.samples.get_mut(slot) {
                            *slot = Some(sample);
                        }
                    })
                });
                self.remember_sample(&path);
            }
            Err(why) => {
                let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
                self.status = format!("{name} was not loaded as a voice bank: it {why}");
            }
        }
    }
}
