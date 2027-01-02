//! The sample loader: the file list for a sample, in which a file is chosen and heard before
//! it is loaded. It keeps folders as bookmarks, and lists the files that were loaded last.

use crate::browser::Hear;
use crate::files::is_sound_file;
use crate::{Action, App, Audition, Heard};
use noot_doc::Id;
use noot_storage::tracker;
use std::path::{Path, PathBuf};

/// How many files the list of the samples that were loaded last holds.
const RECENT_SAMPLES: usize = 12;
/// The note at which a sample plays as it was recorded: the root note of a new Sample player.
const OWN_PITCH: i32 = 60;

impl App {
    pub(crate) fn loader_action(&mut self, action: Action) {
        use Action::*;
        match action {
            LoaderChoose(path) => self.choose_in_loader(path),
            LoaderStep(by) => self.step_in_loader(by),
            LoaderEnter => {
                if let Some((chosen, folder)) = self.chosen_in_loader() {
                    self.run(if folder { PickerGo(chosen) } else { PickerChoose(chosen) });
                }
            }
            LoaderPlay => {
                let Some(chosen) = self.chosen_sound() else { return };
                if self.audition == Some(Audition::File(chosen.clone())) {
                    self.stop_audition();
                } else {
                    self.hear(chosen, Hear::Once);
                }
            }
            LoaderNote(key) => {
                let Some(chosen) = self.chosen_sound() else { return };
                let semitones = 12 * (self.view.octave + 1) + key as i32 - OWN_PITCH;
                self.hear(chosen, Hear::Note { semitones, held: true });
            }
            LoaderNoteOff => {
                // A file that is still being read plays once it is here, and not round its loop.
                if let Some((_, Hear::Note { held, .. })) = &mut self.browser.wanted {
                    *held = false;
                }
                if self.browser.held {
                    self.stop_audition();
                }
            }
            ToggleBookmark => {
                let Some(folder) = self.picker.as_ref().map(|picker| picker.folder.clone()) else { return };
                match self.settings.bookmarks.iter().position(|kept| *kept == folder) {
                    Some(at) => drop(self.settings.bookmarks.remove(at)),
                    None => self.settings.bookmarks.push(folder),
                }
                self.save_settings();
            }
            SetPlayWhenChosen(on) => {
                self.settings.no_play_when_chosen = !on;
                self.save_settings();
            }
            _ => {}
        }
    }

    /// What is chosen in the sample loader, and true for a folder.
    fn chosen_in_loader(&self) -> Option<(PathBuf, bool)> {
        let picker = self.picker.as_ref().filter(|picker| picker.loads_a_sample())?;
        let chosen = picker.chosen.clone()?;
        let folder = picker.entries.iter().any(|entry| entry.folder && picker.folder.join(&entry.name) == chosen);
        Some((chosen, folder))
    }

    /// The file that is chosen in the sample loader, if it is one that can be heard: a sound
    /// file, or a sample of a tracker file.
    fn chosen_sound(&self) -> Option<PathBuf> {
        let (chosen, folder) = self.chosen_in_loader()?;
        let heard = is_sound_file(&chosen) || chosen.parent().is_some_and(tracker::is_tracker_file);
        (!folder && heard).then_some(chosen)
    }

    fn choose_in_loader(&mut self, path: PathBuf) {
        let Some(picker) = self.picker.as_mut().filter(|picker| picker.loads_a_sample()) else { return };
        (picker.chosen, picker.problem) = (Some(path), String::new());
        self.stop_file();
        // A sound file is read, for its wave and its length. It plays when that is wanted.
        if let Some(chosen) = self.chosen_sound() {
            self.hear(chosen, if self.settings.no_play_when_chosen { Hear::No } else { Hear::Once });
        }
    }

    fn step_in_loader(&mut self, by: i32) {
        let Some(picker) = self.picker.as_ref().filter(|picker| picker.loads_a_sample()) else { return };
        let Some(last) = picker.entries.len().checked_sub(1) else { return };
        let path = |at: usize| picker.folder.join(&picker.entries[at].name);
        let at = picker.chosen.as_ref().and_then(|chosen| (0..=last).find(|at| path(*at) == *chosen));
        let next = match at {
            Some(at) => (at as i32 + by).clamp(0, last as i32) as usize,
            // With nothing of the folder chosen, the way down starts at the top.
            None => {
                if by > 0 {
                    0
                } else {
                    last
                }
            }
        };
        if at != Some(next) {
            self.choose_in_loader(path(next));
        }
    }

    /// The sample file that was read for the sample loader, while it is the chosen one.
    pub fn heard_in_loader(&self) -> Option<&Heard> {
        let chosen = self.picker.as_ref()?.chosen.as_ref()?;
        self.browser.heard.as_ref().filter(|heard| heard.path == *chosen)
    }

    /// Stops a file that is being heard, or that is being read to be heard.
    pub(crate) fn stop_file(&mut self) {
        if matches!(self.audition, Some(Audition::File(_))) || self.browser.wanted.is_some() {
            self.stop_audition();
        }
    }

    /// Puts a file at the top of the list of the files that were loaded as samples last.
    pub(crate) fn remember_sample(&mut self, path: &Path) {
        self.settings.recent_samples.retain(|recent| recent != path);
        self.settings.recent_samples.insert(0, path.into());
        self.settings.recent_samples.truncate(RECENT_SAMPLES);
        self.save_settings();
    }

    /// What the status line says when a sample with a loop has been loaded into a module.
    /// The Sample player goes round a loop only while its switch "loop" is on.
    pub(crate) fn says_of_a_loop(&self, module: Id, name: &str) -> String {
        let switch = self.doc.module(module).and_then(|m| {
            let params = self.table(&m.kind)?.descriptor.params.as_slice();
            let at = params.iter().position(|param| param.name.as_str() == "loop")?;
            Some(m.params.get(at).is_some_and(|value| *value >= 0.5))
        });
        match switch {
            Some(false) => format!("Loaded {name}. It has a loop: the switch \"loop\" of the module plays it"),
            _ => format!("Loaded {name}. It has a loop: the sample editor shows it"),
        }
    }
}
