//! Freezing a module: what it plays in the song is rendered to a file, and the file is
//! played in its place, which costs next to nothing. The module stays in the project as it
//! was, and unfreezing it plays it again. What its sound is made of cannot be changed while
//! it is frozen, so that the file is always what the module would play.

use crate::files::Done;
use crate::{App, LongFile};
use noot_core::Tick;
use noot_doc::{Block, Desk, Document, Edit, Id, Link, Module, Op, Pattern, Plays, SampleRef};
use noot_module_api::Descriptor;
use noot_music::{Chord, Key};
use noot_render::{Depth, Error, Format, Settings, Tail};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};

/// How long the last notes may ring on after the end of the song, in seconds.
const TAIL: f64 = 8.0;

impl App {
    /// True while the recording of a module is played in its place.
    pub fn is_frozen(&self, module: Id) -> bool {
        self.doc.module(module).is_some_and(|module| self.recording_of(module).is_some())
    }

    /// The recording of a frozen module, with its file. None if the file cannot be read: the
    /// module is played then.
    fn recording_of<'a>(&'a self, module: &'a Module) -> Option<(&'a String, &'a LongFile)> {
        let file = module.frozen.as_ref()?;
        Some((file, self.long_files.get(file)?.as_ref()?.as_ref().ok()?))
    }

    /// Freezes a module, or unfreezes it.
    pub(crate) fn toggle_freeze(&mut self, id: Id) {
        let Some(module) = self.doc.module(id).cloned() else { return };
        let name = &module.name;
        if module.frozen.is_some() {
            self.edit(&format!("Unfreeze {name}"), |e| e.change_module(id, |m| m.frozen = None));
            return;
        }
        if self.locked {
            return self.say_locked();
        }
        if self.render.job.is_some() {
            return;
        }
        if let Err(why) = self.can_freeze(&module) {
            self.status = why;
            return;
        }
        let path = match self.new_recording(&format!("{name} frozen")) {
            Ok(path) => path,
            Err(why) => {
                self.status = format!("{name} was not frozen: {why}");
                return;
            }
        };
        // It lasts as long as the song and the end of its last notes, with nothing cut off.
        let settings = Settings {
            range: (0, self.doc.song_end()),
            rate: self.settings.audio.rate,
            tail: Some(Tail { seconds: TAIL, fade: false }),
            trim: false,
            seamless: false,
            normalise: false,
            format: Format::Wav,
            depth: Depth::Float32,
            dither: false,
        };
        let (done, stop) = (Arc::new(AtomicU32::new(0)), Arc::new(AtomicBool::new(false)));
        self.render.job = Some((done.clone(), stop.clone()));
        self.status = format!("Freezing {name}");
        self.keep_states();
        let (was, kinds, samples) = (self.doc.clone(), self.kinds.clone(), self.samples.clone());
        let session = self.session;
        self.job(move || {
            let mut progress = |at: f32| {
                done.store(at.to_bits(), Relaxed);
                !stop.load(Relaxed)
            };
            let samples = |hash: &str| samples.get(hash).cloned();
            let alone = noot_render::alone(&was, id);
            let result = noot_render::render(&alone, &kinds, &samples, &settings, &path, &mut progress)
                .and_then(|_| LongFile::read(&path).map_err(Error::Failed));
            Done::Frozen { session, module: id, was: Box::new(was), path, result }
        });
    }

    fn can_freeze(&self, module: &Module) -> Result<(), String> {
        let name = &module.name;
        let outputs = self.descriptor(&module.kind).map_or(&[][..], |kind| kind.outputs.as_slice());
        if outputs.len() != 1 || outputs[0].channels != 2 || module.kind == noot_engine::OUT {
            return Err(format!("{name} cannot be frozen: only a module with one way out for its sound can"));
        }
        if self.doc.song_end() == 0 {
            return Err(format!("There is nothing in the song yet, so there is nothing to freeze {name} for"));
        }
        if let Some(other) = self.doc.modules.iter().find(|m| m.plays == Plays::Part(module.id)) {
            return Err(format!("{name} cannot be frozen: {} plays its patterns", other.name));
        }
        let needs = needs(&self.doc, module.id);
        if self.doc.modules.iter().any(|m| needs.contains(&m.id) && m.kind == noot_engine::IN) {
            return Err(format!("{name} cannot be frozen: it hears the sound card"));
        }
        Ok(())
    }

    /// The recording of a module has been made, or not.
    pub(crate) fn froze(
        &mut self,
        session: u64,
        id: Id,
        was: &Document,
        path: PathBuf,
        result: Result<LongFile, Error>,
    ) {
        self.render.job = None;
        let same = session == self.session && self.doc.module(id).is_some() && same_sound(was, &self.doc, id);
        let name = was.module(id).map_or(String::new(), |module| module.name.clone());
        match result {
            Ok(recording) if same => {
                let file = path.to_string_lossy().into_owned();
                self.long_files.insert(file.clone(), Some(Ok(Arc::new(recording))));
                if self.edit(&format!("Freeze {name}"), |e| e.change_module(id, |m| m.frozen = Some(file))) {
                    self.status = format!("{name} is frozen: its recording plays in the song until you unfreeze it");
                }
            }
            Ok(_) => {
                let _ = std::fs::remove_file(path);
                self.status = format!("{name} was changed in the meantime, so it was not frozen");
            }
            Err(Error::Stopped) => self.status = format!("{name} was not frozen: it was stopped"),
            Err(Error::Failed(why)) => self.status = format!("{name} was not frozen: {why}"),
        }
    }

    /// Why a change cannot be made while a module is frozen, if it would change its sound.
    pub(crate) fn changes_what_is_frozen(&self, next: &Document) -> Option<String> {
        let frozen = self.doc.modules.iter().filter(|module| module.frozen.is_some());
        let changed = |was: &&Arc<Module>| {
            let Some(now) = next.module(was.id).filter(|now| now.frozen == was.frozen) else { return false };
            next.modules.iter().any(|m| m.plays == Plays::Part(now.id)) || !same_sound(&self.doc, next, was.id)
        };
        let module = frozen.into_iter().find(changed)?;
        Some(format!("{} is frozen, and that would change its sound. Unfreeze it first", module.name))
    }

    /// The project as it is played while something in it is frozen: in the place of a frozen
    /// module is a player of its recording, and what nothing else needed is not there at all.
    pub(crate) fn with_recordings(&self) -> Option<Document> {
        let frozen: Vec<(Id, &String, &LongFile)> = self
            .doc
            .modules
            .iter()
            .filter_map(|module| self.recording_of(module).map(|(file, recording)| (module.id, file, recording)))
            .collect();
        let kind = self.descriptor("noot.file").filter(|_| !frozen.is_empty())?;
        let mut e = Edit::new(&self.doc);
        for (id, file, recording) in frozen {
            let lasts = self.ticks_after(0, recording.seconds());
            self.put_recording(&mut e, id, kind, file, lasts).ok()?;
        }
        let (before, after) = (self.leads_out(&self.doc), self.leads_out(e.doc()));
        let part_of_another = |id: Id| self.doc.modules.iter().any(|m| m.plays == Plays::Part(id));
        for id in before.difference(&after).filter(|id| !part_of_another(**id)) {
            e.remove_module(*id).ok()?;
        }
        Some(e.finish("").0)
    }

    fn put_recording(&self, e: &mut Edit, id: Id, kind: &Descriptor, file: &str, lasts: Tick) -> Result<(), String> {
        e.clear_module(id)?;
        e.change_module(id, |m| {
            *m = Module {
                kind: kind.id.as_str().into(),
                params: kind.params.as_slice().iter().map(|p| p.default).collect(),
                samples: vec![Some(SampleRef { file: file.into(), ..Default::default() })],
                bypass: false,
                pattern: None,
                beats: Default::default(),
                plays: Plays::Own,
                text: Vec::new(),
                sings: Vec::new(),
                by_note: Vec::new(),
                by_hand: Vec::new(),
                cuts: Vec::new(),
                takes: Vec::new(),
                ..m.clone()
            }
        })?;
        for link in self.doc.links.iter().filter(|link| link.from == id) {
            e.apply(Op::PutLink { link: link.clone(), at: e.doc().links.len() })?;
        }
        let pattern = e.add_pattern(id, "", 16, 4, 1)?;
        e.add_block(pattern, 0, lasts).map(|_| ())
    }

    /// The modules whose sound, notes or movement get to something that has no way out of
    /// its own, such as the sound card.
    fn leads_out(&self, doc: &Document) -> HashSet<Id> {
        let ends = |m: &Module| {
            m.kind == noot_engine::OUT
                || self.descriptor(&m.kind).is_some_and(|kind| kind.outputs.as_slice().is_empty())
        };
        let mut found: HashSet<Id> = doc.modules.iter().filter(|m| ends(m)).map(|m| m.id).collect();
        follow_back(doc, &mut found);
        found
    }
}

/// Adds every module that is linked to one of these, and what is linked to that.
fn follow_back(doc: &Document, found: &mut HashSet<Id>) {
    let mut before = 0;
    while found.len() > before {
        before = found.len();
        for link in &doc.links {
            if found.contains(&link.to) {
                found.insert(link.from);
            }
        }
    }
}

/// A module and all that is linked to it.
fn needs(doc: &Document, id: Id) -> HashSet<Id> {
    let mut found = HashSet::from([id]);
    follow_back(doc, &mut found);
    found
}

/// All that the sound of a module in the song is made of.
#[derive(PartialEq)]
struct Made<'a> {
    time: (f64, &'a [noot_doc::Change], (u32, u32), u8),
    harmony: Vec<(Tick, Tick, (Chord, Key))>,
    said: &'a std::collections::BTreeMap<String, String>,
    modules: Vec<Module>,
    links: Vec<&'a Link>,
    /// What the groups that each of those links leaves do to the sound.
    groups: Vec<Vec<(f32, f32, bool, bool)>>,
    desks: Vec<&'a Desk>,
    patterns: Vec<&'a Pattern>,
    lanes: Vec<(Id, &'a [Block])>,
}

fn made_of(doc: &Document, id: Id) -> Made<'_> {
    let needs = needs(doc, id);
    let module = |m: &Module| {
        let mut m = Module {
            name: String::new(),
            colour: 0,
            pos: [0.0; 2],
            solo: false,
            pattern: None,
            small: Vec::new(),
            group: None,
            frozen: None,
            ..m.clone()
        };
        // What becomes of its sound after that is not in the recording.
        if m.id == id {
            (m.mute, m.volume, m.pan) = (false, 0.0, 0.0);
        }
        m
    };
    let moves = |desk: &Desk| {
        let mut targets = desk.controllers.iter().flat_map(|controller| controller.kind.targets());
        doc.lanes.iter().any(|lane| lane.module == desk.id) && targets.any(|target| needs.contains(&target.module))
    };
    let desks: Vec<&Desk> = doc.desks.iter().map(|desk| &**desk).filter(|desk| moves(desk)).collect();
    // Whose patterns play it, and whose patterns set its settings.
    let mut players: HashSet<Id> = needs.iter().filter_map(|id| doc.part_of(*id)).collect();
    players.extend(desks.iter().map(|desk| desk.id));
    let sets = |pattern: &Pattern| pattern.columns.iter().any(|column| needs.contains(&column.module));
    players.extend(doc.patterns.iter().filter(|pattern| sets(pattern)).map(|pattern| pattern.module));
    let links: Vec<&Link> = doc.links.iter().filter(|link| needs.contains(&link.to)).map(|link| &**link).collect();
    let left = |link: &&Link| {
        let groups = doc.groups_left(link.from, Some(link.to));
        groups.into_iter().map(|group| (group.volume, group.pan, group.mute, group.bypass)).collect()
    };
    Made {
        groups: links.iter().map(left).collect(),
        time: (doc.tempo, &doc.changes, doc.time_signature, doc.swing),
        harmony: doc.harmony(),
        said: &doc.said,
        modules: doc.modules.iter().filter(|m| needs.contains(&m.id)).map(|m| module(m)).collect(),
        links,
        desks,
        patterns: doc.patterns.iter().filter(|p| players.contains(&p.module)).map(|p| &**p).collect(),
        lanes: doc.lanes.iter().filter(|l| players.contains(&l.module)).map(|l| (l.module, &l.blocks[..])).collect(),
    }
}

/// True if a module plays the same in the song in two states of a project.
fn same_sound(was: &Document, now: &Document, id: Id) -> bool {
    made_of(was, id) == made_of(now, id)
}
