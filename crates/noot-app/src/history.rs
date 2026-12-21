//! The history of a project as the user sees it: every step in order, the snapshots along it,
//! what it all takes up, dropping the old part of it, and a copy of the project without it.

use crate::files::Done;
use crate::{Action, App, Dialog};
use noot_core::Sample;
use noot_doc::{Document, HistoryStep, Module, Op, SampleRef};
use noot_storage::{Parts, Samples, StoredSample, StoredSnapshot};
use std::collections::{BTreeSet, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

/// A named point in the history: the whole project as it was then.
#[derive(Clone, Debug, PartialEq)]
pub struct Snapshot {
    pub id: u64,
    pub name: String,
    /// When it was taken, in seconds since the start of 1970.
    pub at: u64,
    /// How many steps of the history had been done when it was taken: where it is in the list.
    pub step: usize,
    /// The document, as it is written in the project file.
    json: Arc<str>,
    /// The samples the document uses, by their hashes.
    samples: Vec<String>,
}

/// The history screen: whether it is open, and what has been chosen on it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HistoryView {
    pub open: bool,
    /// The snapshot the right of the screen is about.
    pub selected: Option<u64>,
    /// The older snapshots that would go with the history before the selected one.
    pub letting_go: BTreeSet<u64>,
    /// A copy without history leaves the snapshots out too.
    pub copy_without_snapshots: bool,
}

/// What the history takes up, in bytes. Worked out while the history screen is open.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sizes {
    pub project: usize,
    /// Everything in the project that the document as it is now does not need.
    pub history: usize,
    /// What each snapshot holds, by its id: itself, and the samples the document no longer uses.
    pub snapshots: Vec<(u64, usize)>,
    /// What dropping the history before the selected snapshot would do.
    pub dropping: Option<Dropping>,
    /// A copy without history: with the snapshots, and without them.
    pub copy: [usize; 2],
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Dropping {
    /// The steps that would go, and what they take up.
    pub steps: usize,
    pub steps_size: usize,
    /// The samples that are kept only so that those steps can be undone.
    pub samples: usize,
    /// The steps and the snapshots from the selected one on.
    pub stays_steps: usize,
    pub stays_snapshots: usize,
    pub frees: usize,
    pub history_after: usize,
    pub project_after: usize,
}

/// The time now, in seconds since the start of 1970.
pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs())
}

/// How long ago something was, in words. Nothing for a time that is not known.
pub fn age(now: u64, at: u64) -> String {
    let ago = now.saturating_sub(at);
    match ago {
        _ if at == 0 => String::new(),
        0..60 => "just now".into(),
        60..3600 => format!("{} min ago", ago / 60),
        3600..86_400 => format!("{} h ago", ago / 3600),
        86_400..172_800 => "1 day ago".into(),
        _ => format!("{} days ago", ago / 86_400),
    }
}

/// A number of things, in words: 1 step, 2 steps.
pub fn counted(n: usize, what: &str) -> String {
    format!("{n} {what}{}", if n == 1 { "" } else { "s" })
}

/// A size as it is shown: 2.1 MB.
pub fn size_text(bytes: usize) -> String {
    let (size, unit) = match bytes {
        0..1000 => return format!("{bytes} bytes"),
        1000..1_000_000 => (bytes as f64 / 1e3, "kB"),
        1_000_000..1_000_000_000 => (bytes as f64 / 1e6, "MB"),
        _ => (bytes as f64 / 1e9, "GB"),
    };
    if size < 100.0 { format!("{size:.1} {unit}") } else { format!("{size:.0} {unit}") }
}

/// What a sample takes up in the project. It is worked out from its length, which is right
/// for a wav file, give or take what else the file had in it.
fn stored_size(sample: &Sample) -> usize {
    sample.data.len() * sample.bits as usize / 8 + 44 + sample.state.len()
}

/// The sounds of a module, and for each one that was edited the sound it was loaded as, which
/// "Reset" puts back.
fn samples_of_module(module: &Module) -> impl Iterator<Item = &str> {
    fn both(sample: &SampleRef) -> [&str; 2] {
        [sample.hash.as_str(), sample.original.as_str()]
    }
    module.sounds().flat_map(both).filter(|hash| !hash.is_empty())
}

fn samples_of(doc: &Document) -> impl Iterator<Item = &str> {
    doc.modules.iter().flat_map(|module| samples_of_module(module))
}

/// The samples a step needs so that it can be undone and done again.
fn samples_of_step(step: &HistoryStep) -> Vec<&str> {
    fn of_op(op: &Op) -> Vec<&str> {
        match op {
            Op::PutModule { module, .. } => samples_of_module(module).collect(),
            Op::SetDocument(doc) => samples_of(doc).collect(),
            _ => Vec::new(),
        }
    }
    step.ops.iter().chain(&step.inverses).flat_map(of_op).collect()
}

impl App {
    pub fn snapshots(&self) -> &[Snapshot] {
        &self.snapshots
    }

    /// How many steps there are in the history, and how many of them are done: the rest
    /// were undone, and can be done again.
    pub fn steps(&self) -> (usize, usize) {
        (self.history.done.len() + self.history.undone.len(), self.history.done.len())
    }

    /// A step of the history, counted from the oldest.
    pub fn step(&self, n: usize) -> Option<&HistoryStep> {
        let done = self.history.done.len();
        if n < done { self.history.done.get(n) } else { self.history.undone.iter().rev().nth(n - done) }
    }

    /// What the history takes up. None while the history screen is shut.
    pub fn history_sizes(&self) -> Option<&Sizes> {
        self.sizes.as_ref()
    }

    pub(crate) fn snapshot(&self, id: u64) -> Option<&Snapshot> {
        self.snapshots.iter().find(|snapshot| snapshot.id == id)
    }

    /// The snapshots have changed: the project file does not have them as they are now.
    fn snapshots_changed(&mut self) {
        self.changes += 1;
    }

    /// Takes up the snapshots that were saved in `file`. `left_out` is how many of the oldest
    /// steps of its history could not be used.
    pub(crate) fn load_snapshots(&mut self, file: &std::path::Path, left_out: usize) {
        let done = self.history.done.len();
        let read = |stored: StoredSnapshot| {
            let document: Document = serde_json::from_str(&stored.json).ok()?;
            Some(Snapshot {
                id: stored.id,
                name: stored.name,
                at: stored.at,
                step: stored.step.saturating_sub(left_out).min(done),
                samples: samples_of(&document).map(String::from).collect(),
                json: stored.json.into(),
            })
        };
        self.snapshots = noot_storage::snapshots(file).into_iter().filter_map(read).collect();
    }

    /// The snapshots as the project file keeps them.
    pub(crate) fn stored_snapshots(&self) -> Vec<StoredSnapshot> {
        let stored = |s: &Snapshot| StoredSnapshot {
            id: s.id,
            name: s.name.clone(),
            at: s.at,
            step: s.step,
            json: s.json.to_string(),
        };
        self.snapshots.iter().map(stored).collect()
    }

    /// A step that was undone is about to be replaced. A snapshot that was taken after it is
    /// now a point just before the new step.
    pub(crate) fn keep_snapshots_on_the_line(&mut self) {
        let done = self.history.done.len();
        self.snapshots.iter_mut().for_each(|snapshot| snapshot.step = snapshot.step.min(done));
    }

    pub(crate) fn history_action(&mut self, action: Action) {
        use Action::*;
        match action {
            ShowHistory(open) => self.view.history.open = open,
            GoToStep(step) => self.go_to_step(step),
            TakeSnapshot(name) => {
                // What is dragged next is a step after the snapshot.
                self.dragging = None;
                self.keep_states();
                let name = match name.trim() {
                    "" => format!("Snapshot {}", self.snapshots.len() + 1),
                    name => name.to_string(),
                };
                let id = self.snapshots.iter().map(|snapshot| snapshot.id).max().unwrap_or(0) + 1;
                let json = serde_json::to_string(&self.doc).expect("a document can always be written as JSON");
                self.snapshots.push(Snapshot {
                    id,
                    name: name.clone(),
                    at: now(),
                    step: self.history.done.len(),
                    json: json.into(),
                    samples: samples_of(&self.doc).map(String::from).collect(),
                });
                self.snapshots_changed();
                self.view.history.selected = Some(id);
                self.status = format!("Took the snapshot {name}");
            }
            SelectSnapshot(id) => {
                self.view.history.selected = id.filter(|id| self.snapshot(*id).is_some());
                self.view.history.letting_go.clear();
            }
            RenameSnapshot { id, name } => {
                let name = name.trim().to_string();
                if let Some(snapshot) = self.snapshots.iter_mut().find(|s| s.id == id && !name.is_empty()) {
                    snapshot.name = name;
                    self.snapshots_changed();
                }
            }
            GoToSnapshot(id) => {
                let Some(snapshot) = self.snapshot(id) else { return };
                let (name, json) = (snapshot.name.clone(), snapshot.json.clone());
                let Ok(document) = serde_json::from_str::<Document>(&json) else { return };
                let label = format!("Go back to the snapshot {name}");
                self.edit(&label, |e| {
                    e.apply(Op::SetDocument(Box::new(document)))?;
                    e.close_groups()
                });
            }
            DeleteSnapshot { id, sure: false } => {
                let Some(snapshot) = self.snapshot(id) else { return };
                self.dialog = Some(Dialog {
                    title: format!("Delete the snapshot {}?", snapshot.name),
                    text: "After that you cannot go back to it. The steps of the history stay as they are. \
                           This cannot be undone."
                        .into(),
                    choices: vec![
                        ("Delete the snapshot".into(), DeleteSnapshot { id, sure: true }),
                        ("Keep it".into(), CloseDialog),
                    ],
                });
            }
            DeleteSnapshot { id, sure: true } => {
                self.dialog = None;
                let Some(name) = self.snapshot(id).map(|snapshot| snapshot.name.clone()) else { return };
                self.snapshots.retain(|snapshot| snapshot.id != id);
                self.snapshots_changed();
                self.run(SelectSnapshot(None));
                self.status = format!("Deleted the snapshot {name}");
            }
            KeepSnapshot { id, keep: true } => drop(self.view.history.letting_go.remove(&id)),
            KeepSnapshot { id, keep: false } => drop(self.view.history.letting_go.insert(id)),
            DropHistory { before, sure: false } => self.ask_to_drop(before),
            DropHistory { before, sure: true } => self.drop_history(before),
            SetCopySnapshots(with) => self.view.history.copy_without_snapshots = !with,
            SaveCopy(path) => {
                self.dialog = None;
                self.save_copy(path);
            }
            _ => {}
        }
    }

    /// Undoes or redoes until this many steps of the history are done.
    fn go_to_step(&mut self, step: usize) {
        let before = self.history.done.len();
        let mut doc = self.doc.clone();
        while self.history.done.len() > step {
            let Some(undone) = self.history.undo(&doc) else { break };
            doc = undone;
        }
        while self.history.done.len() < step {
            let Some(redone) = self.history.redo(&doc) else { break };
            doc = redone;
        }
        let now = self.history.done.len();
        if now == before {
            return;
        }
        (self.dragging, self.taps) = (None, Vec::new());
        self.steps_changed_from(before.min(now));
        let status = match self.history.done.last() {
            Some(step) => format!("Went to the step: {}", step.label),
            None => "Went to where the history starts".into(),
        };
        self.replace(doc, status);
    }

    fn ask_to_drop(&mut self, before: u64) {
        let Some((name, at)) = self.snapshot(before).map(|snapshot| (snapshot.name.clone(), snapshot.step)) else {
            return;
        };
        if self.view.history.selected != Some(before) {
            self.run(Action::SelectSnapshot(Some(before)));
        }
        let Some(dropping) = self.measure().dropping else { return };
        let older = self.snapshots.iter().filter(|s| s.step < at);
        let going = older.filter(|s| self.view.history.letting_go.contains(&s.id)).count();
        let snapshots = match going {
            0 => String::new(),
            1 => " 1 older snapshot goes with it.".into(),
            n => format!(" {n} older snapshots go with it."),
        };
        let saved = if self.file.is_some() {
            " The project is saved at once, so that the disk space is free again."
        } else {
            ""
        };
        self.dialog = Some(Dialog {
            title: format!("Drop all history before {name}?"),
            text: format!(
                "The history before {name} goes: {}, and the samples that were kept only for them.{snapshots} \
                 Undo will then step back only as far as {name}. This frees {}.{saved} This cannot be undone.",
                counted(dropping.steps, "undo step"),
                size_text(dropping.frees)
            ),
            choices: vec![
                (format!("Drop {}", counted(dropping.steps, "step")), Action::DropHistory { before, sure: true }),
                ("Keep them".into(), Action::CloseDialog),
            ],
        });
    }

    fn drop_history(&mut self, before: u64) {
        self.dialog = None;
        let Some(at) = self.snapshot(before).map(|snapshot| snapshot.step) else { return };
        let count = at.min(self.history.done.len());
        self.history.done.drain(..count);
        // What was undone could mention a sample that is about to go.
        self.history.undone.clear();
        let letting_go = std::mem::take(&mut self.view.history.letting_go);
        self.snapshots.retain(|snapshot| snapshot.step >= at || !letting_go.contains(&snapshot.id));
        self.snapshots.iter_mut().for_each(|snapshot| snapshot.step = snapshot.step.saturating_sub(count));
        // The steps are numbered from the oldest, so every one of them is written again.
        self.steps_changed_from(0);
        self.snapshots_changed();
        let needed: HashSet<String> = self.needed(0, |_| true).into_iter().map(String::from).collect();
        self.samples.retain(|hash, _| needed.contains(hash));
        self.unsaved.retain(|sample| needed.contains(&sample.hash));
        self.sweep = true;
        self.status = format!("Dropped {} of the history", counted(count, "step"));
        if let Some(file) = self.file.clone() {
            self.write_file(file, false);
        }
    }

    /// The samples that the document, the steps from `first` on and the snapshots that
    /// `keep` picks need.
    fn needed(&self, first: usize, keep: impl Fn(&Snapshot) -> bool) -> HashSet<&str> {
        let steps = self.history.done[first..].iter().flat_map(samples_of_step);
        let snapshots = self.snapshots.iter().filter(|s| keep(s)).flat_map(|s| s.samples.iter().map(String::as_str));
        samples_of(&self.doc).chain(steps).chain(snapshots).collect()
    }

    /// Works out what the history takes up.
    pub(crate) fn measure(&mut self) -> Sizes {
        while self.step_sizes.len() < self.history.done.len() {
            let step = &self.history.done[self.step_sizes.len()];
            self.step_sizes.push(serde_json::to_string(step).map_or(0, |text| text.len()));
        }
        let size = |hashes: &HashSet<&str>| -> usize {
            hashes.iter().filter_map(|hash| self.samples.get(*hash)).map(|sample| stored_size(sample)).sum()
        };
        fn text<'a>(snapshots: impl Iterator<Item = &'a Snapshot>) -> usize {
            snapshots.map(|snapshot| snapshot.json.len()).sum()
        }
        let document = serde_json::to_string(&self.doc).map_or(0, |text| text.len());
        let in_document: HashSet<&str> = samples_of(&self.doc).collect();
        let now = document + size(&in_document);
        let every_sample: usize = self.samples.values().map(|sample| stored_size(sample)).sum();
        let project = document + self.step_sizes.iter().sum::<usize>() + text(self.snapshots.iter()) + every_sample;

        let holds = |snapshot: &Snapshot| {
            let only_it = snapshot.samples.iter().map(String::as_str).filter(|hash| !in_document.contains(hash));
            snapshot.json.len() + size(&only_it.collect())
        };
        let with_snapshots: HashSet<&str> = in_document
            .iter()
            .copied()
            .chain(self.snapshots.iter().flat_map(|s| s.samples.iter().map(String::as_str)))
            .collect();

        let dropping = self.view.history.selected.and_then(|id| self.snapshot(id)).map(|chosen| {
            let count = chosen.step.min(self.history.done.len());
            let stays = |s: &Snapshot| s.step >= chosen.step;
            let kept = |s: &Snapshot| stays(s) || !self.view.history.letting_go.contains(&s.id);
            let project_after = document
                + self.step_sizes[count..].iter().sum::<usize>()
                + text(self.snapshots.iter().filter(|s| kept(s)))
                + size(&self.needed(count, kept));
            Dropping {
                steps: count,
                steps_size: self.step_sizes[..count].iter().sum(),
                samples: every_sample - size(&self.needed(count, |_| true)),
                stays_steps: self.history.done.len() - count,
                stays_snapshots: self.snapshots.iter().filter(|s| stays(s)).count(),
                frees: project - project_after,
                history_after: project_after - now,
                project_after,
            }
        });
        Sizes {
            project,
            history: project - now,
            snapshots: self.snapshots.iter().map(|snapshot| (snapshot.id, holds(snapshot))).collect(),
            dropping,
            copy: [document + text(self.snapshots.iter()) + size(&with_snapshots), now],
        }
    }

    /// Writes a copy of the project with no history to a file of its own, on another thread.
    /// This project is left as it is.
    fn save_copy(&mut self, path: PathBuf) {
        if self.file.as_ref() == Some(&path) {
            self.status = "A copy needs a name of its own".into();
            return;
        }
        let document = serde_json::to_value(&self.doc).expect("a document can always be written as JSON");
        let snapshots = if self.view.history.copy_without_snapshots { Vec::new() } else { self.stored_snapshots() };
        let keep = !self.view.history.copy_without_snapshots;
        let wanted: HashSet<String> =
            self.needed(self.history.done.len(), |_| keep).into_iter().map(String::from).collect();
        let (old, new, beside) = (self.file.clone(), self.unsaved.clone(), self.doc.samples_beside);
        self.status = format!("Saving a copy without history as {}", path.display());
        self.job(move || {
            let write = || -> Result<(), String> {
                let from_old = match &old {
                    Some(old) => noot_storage::samples(old).map_err(|e| e.to_string())?.0,
                    None => Vec::new(),
                };
                let all = from_old.iter().chain(new.iter().map(|sample| &**sample));
                let samples: Vec<&StoredSample> = all.filter(|sample| wanted.contains(&sample.hash)).collect();
                let target = path.with_extension("writing");
                let _ = std::fs::remove_file(&target);
                let parts = Parts {
                    samples: Some(Samples { new: &samples, beside }),
                    snapshots: Some(&snapshots),
                    ..Default::default()
                };
                noot_storage::save_with(&target, &document, parts).map_err(|e| e.to_string())?;
                std::fs::rename(&target, &path).map_err(|e| e.to_string())
            };
            Done::Copied { result: write(), path }
        });
    }
}
