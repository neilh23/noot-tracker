//! Stems: the song as one file for each module that makes a sound, or for each group of
//! them. Played together, the files are the whole song again.

use crate::{Error, Rendered, Settings, cut, last_sound, pass, peak, shape, write};
use noot_core::Sample;
use noot_doc::{Document, Id, Link, LinkKind, Module};
use noot_module_api::{ModuleTable, group};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

/// One file of a render in stems.
#[derive(Clone, Debug, PartialEq)]
pub struct Stem {
    /// The name of the module or of the group.
    pub name: String,
    /// The modules that make its sound.
    pub modules: Vec<Id>,
}

/// The most passes that run side by side: each holds its whole stem in memory.
const SIDE_BY_SIDE: usize = 4;

fn table(kinds: &[&'static ModuleTable], kind: &str) -> Option<&'static ModuleTable> {
    kinds.iter().find(|table| table.descriptor.id.as_str() == kind).copied()
}

/// The links that bring a module sound that goes through it. What comes in at a key or a
/// carrier works on the sound of the module and is not heard itself.
fn carries_sound(doc: &Document, kinds: &[&'static ModuleTable], link: &Link) -> bool {
    let to = doc.module(link.to).and_then(|module| table(kinds, &module.kind));
    let port = to.and_then(|to| to.descriptor.inputs.as_slice().get(link.to_port));
    link.kind == LinkKind::Audio && !port.is_some_and(|port| matches!(port.name.as_str(), "key" | "carrier"))
}

/// The project as it is heard: without the links that a mute or a solo silences.
fn as_heard(doc: &Document) -> Document {
    let heard = noot_engine::heard(doc);
    let mut doc = doc.clone();
    doc.links.retain(|link| heard.contains(&link.id));
    for module in doc.modules.iter_mut().filter(|module| module.solo) {
        Arc::make_mut(module).solo = false;
    }
    doc.groups.iter_mut().for_each(|group| group.solo = false);
    doc
}

/// The modules that make a sound of their own: the sources, and whatever else has no input.
fn makers(doc: &Document, kinds: &[&'static ModuleTable]) -> HashSet<Id> {
    let makes = |table: &ModuleTable| {
        matches!(table.listing.group, group::SYNTH | group::SAMPLE_BASED | group::SOURCE)
            || table.descriptor.inputs.as_slice().is_empty()
    };
    let makers = doc.modules.iter().filter(|module| table(kinds, &module.kind).is_some_and(makes));
    makers.map(|module| module.id).collect()
}

/// The modules that the sound of some others goes through. It goes into another maker of
/// sound, such as a looper, as a part of what that one makes.
fn way_out(doc: &Document, kinds: &[&'static ModuleTable], from: &[Id]) -> HashSet<Id> {
    let makers = makers(doc, kinds);
    let mut way: HashSet<Id> = from.iter().copied().collect();
    let mut before = 0;
    while way.len() > before {
        before = way.len();
        for link in doc.links.iter().filter(|link| carries_sound(doc, kinds, link)) {
            if way.contains(&link.from) && !makers.contains(&link.to) {
                way.insert(link.to);
            }
        }
    }
    way
}

fn is_output(doc: &Document, id: Id) -> bool {
    doc.module(id).is_some_and(|module| module.kind == noot_engine::OUT)
}

/// The modules that make a sound which is heard.
fn heard_makers(doc: &Document, kinds: &[&'static ModuleTable]) -> HashSet<Id> {
    let doc = &as_heard(doc);
    let mut makers = makers(doc, kinds);
    makers.retain(|id| way_out(doc, kinds, &[*id]).iter().any(|id| is_output(doc, *id)));
    makers
}

/// The modules whose notes are heard, in the order of the project: those that make a sound
/// which is heard, and those that play MIDI hardware.
pub fn players(doc: &Document, kinds: &[&'static ModuleTable]) -> Vec<Id> {
    let (heard, solo) = (heard_makers(doc, kinds), doc.soloed().collect::<HashSet<Id>>());
    let hardware = |m: &Module| m.kind == noot_engine::MIDI_OUT && !m.mute && (solo.is_empty() || solo.contains(&m.id));
    doc.modules.iter().filter(|m| heard.contains(&m.id) || hardware(m)).map(|m| m.id).collect()
}

/// The stems of a song: one for each module that makes a sound which is heard, or for the
/// outermost group around it, in the order of the project.
pub fn stems(doc: &Document, kinds: &[&'static ModuleTable]) -> Vec<Stem> {
    let heard = heard_makers(doc, kinds);
    let mut stems: Vec<(Id, Stem)> = Vec::new();
    for module in doc.modules.iter().filter(|module| heard.contains(&module.id)) {
        let around = doc.groups_of(module.id).last().and_then(|id| doc.group(*id));
        let (id, name) = around.map_or((module.id, &module.name), |group| (group.id, &group.name));
        match stems.iter_mut().find(|(of, _)| *of == id) {
            Some((_, stem)) => stem.modules.push(module.id),
            None => stems.push((id, Stem { name: name.clone(), modules: vec![module.id] })),
        }
    }
    let mut stems: Vec<Stem> = stems.into_iter().map(|(_, stem)| stem).collect();
    // Two modules may have one name, and a name may hold what a file name cannot.
    let mut taken = HashSet::new();
    for stem in &mut stems {
        let name = stem.name.replace(['/', '\0'], "-").trim().trim_start_matches('.').to_string();
        let name = if name.is_empty() { "Stem".to_string() } else { name };
        let numbered = (2..).map(|n| format!("{name} {n}"));
        stem.name =
            std::iter::once(name.clone()).chain(numbered).find(|name| taken.insert(name.to_lowercase())).unwrap();
    }
    stems
}

/// The project with nothing heard but one stem. Every other module that the stem needs goes
/// on as it is in the whole song: what a compressor is keyed by, what an envelope follower
/// listens to, and what modulates. Only its sound does not get in.
fn only(doc: &Document, kinds: &[&'static ModuleTable], stem: &Stem) -> Document {
    let mut doc = as_heard(doc);
    let way = way_out(&doc, kinds, &stem.modules);
    let outside = |link: &Link| {
        let on_the_way = way.contains(&link.to) && !stem.modules.contains(&link.to) || is_output(&doc, link.to);
        on_the_way && !way.contains(&link.from) && carries_sound(&doc, kinds, link)
    };
    let cut: HashSet<Id> = doc.links.iter().filter(|link| outside(link)).map(|link| link.id).collect();
    doc.links.retain(|link| !cut.contains(&link.id));
    doc
}

/// Leaves a module in no group that does anything to its sound.
fn plain_around(doc: &mut Document, module: Id) {
    for id in doc.groups_of(module) {
        let group = doc.groups.iter_mut().find(|group| group.id == id).unwrap();
        (group.volume, group.pan, group.mute, group.bypass) = (0.0, 0.0, false, false);
    }
}

/// The project with nothing heard but what one module puts out, before its volume and its
/// pan. A render of it is what is played in place of the module while that is frozen.
pub fn alone(doc: &Document, module: Id) -> Document {
    let mut doc = doc.clone();
    for m in &mut doc.modules {
        let m = Arc::make_mut(m);
        m.solo = false;
        if m.id == module {
            (m.mute, m.volume, m.pan) = (false, 0.0, 0.0);
        }
        if m.kind == noot_engine::OUT {
            // Whatever it has no value for is as it comes.
            (m.mute, m.volume, m.pan, m.params) = (false, 0.0, 0.0, Vec::new());
        }
    }
    doc.groups.iter_mut().for_each(|group| group.solo = false);
    let outputs: Vec<Id> = doc.modules.iter().filter(|m| m.kind == noot_engine::OUT).map(|m| m.id).collect();
    outputs.iter().chain([&module]).for_each(|id| plain_around(&mut doc, *id));
    doc.links.retain(|link| !outputs.contains(&link.to));
    doc.links.extend(outputs.first().map(|out| {
        Arc::new(Link {
            id: doc.next_id,
            kind: LinkKind::Audio,
            from: module,
            from_port: 0,
            to: *out,
            to_port: 0,
            volume: 0.0,
            pan: 0.0,
            muted: false,
            gate: None,
            dynamics: None,
            control: None,
        })
    }));
    doc
}

/// Renders the song in stems, as files in a folder: a pass for each stem, side by side, and
/// then the finishing steps. The files are all of one length, and normalised by one amount,
/// so that they still add up to the song. A stem that is silent throughout has no file.
/// `progress` is told how far it has got, from 0 to 1, and stops it by answering false.
pub fn render_stems(
    doc: &Document,
    kinds: &[&'static ModuleTable],
    samples: &(dyn Fn(&str) -> Option<Arc<Sample>> + Sync),
    settings: &Settings,
    folder: &Path,
    ending: &str,
    progress: &(dyn Fn(f32) -> bool + Sync),
) -> Result<(Vec<PathBuf>, Rendered), Error> {
    let stems = stems(doc, kinds);
    let failed = |path: &Path, e: std::io::Error| Error::Failed(format!("{}: {e}", path.display()));
    std::fs::create_dir_all(folder).map_err(|e| failed(folder, e))?;
    // A stem waits on the disk for the others, as it came out of its pass.
    let waiting = |stem: &Stem| folder.join(format!("{}.part", stem.name));
    let made = passes(doc, kinds, samples, settings, &stems, &waiting, progress).and_then(|made| {
        let frames = made.iter().map(|made| made.last).max().unwrap_or(0);
        let loudest = made.iter().map(|made| made.peak).fold(0.0, f32::max);
        let gain = if settings.normalise && loudest > 0.0 { 1.0 / loudest } else { 1.0 };
        let mut files = Vec::new();
        for (stem, _) in stems.iter().zip(&made).filter(|(_, made)| made.peak > 0.0) {
            let path = waiting(stem);
            let bytes = std::fs::read(&path).map_err(|e| failed(&path, e))?;
            let mut sound: Vec<f32> = bytes.as_chunks::<4>().0.iter().map(|four| f32::from_le_bytes(*four)).collect();
            if settings.trim && !settings.seamless {
                cut(&mut sound, frames, settings.rate);
            }
            sound.iter_mut().for_each(|sample| *sample *= gain);
            let file = folder.join(format!("{}.{ending}", stem.name));
            write(&file, &sound, settings)?;
            files.push((file, sound.len() / 2));
        }
        let frames = files.first().map_or(0, |(_, frames)| *frames);
        Ok((files.into_iter().map(|(file, _)| file).collect(), Rendered { frames, peak: loudest * gain }))
    });
    stems.iter().for_each(|stem| _ = std::fs::remove_file(waiting(stem)));
    made
}

/// What is known of a stem once its pass is done.
#[derive(Clone, Copy, Default)]
struct Made {
    /// The frame after its last sound.
    last: usize,
    peak: f32,
}

fn passes(
    doc: &Document,
    kinds: &[&'static ModuleTable],
    samples: &(dyn Fn(&str) -> Option<Arc<Sample>> + Sync),
    settings: &Settings,
    stems: &[Stem],
    waiting: &(dyn Fn(&Stem) -> PathBuf + Sync),
    progress: &(dyn Fn(f32) -> bool + Sync),
) -> Result<Vec<Made>, Error> {
    let made = Mutex::new(Ok(vec![Made::default(); stems.len()]));
    let (next, over) = (AtomicUsize::new(0), AtomicBool::new(false));
    let done: Vec<AtomicU32> = stems.iter().map(|_| AtomicU32::new(0)).collect();
    let one = |at: usize, stem: &Stem| -> Result<Made, Error> {
        let mut told = |share: f32| {
            done[at].store(share.to_bits(), Relaxed);
            let all: f32 = done.iter().map(|share| f32::from_bits(share.load(Relaxed))).sum();
            progress(all / stems.len() as f32) && !over.load(Relaxed)
        };
        let (mut sound, body) = pass(&only(doc, kinds, stem), kinds, samples, settings, &mut told)?;
        shape(&mut sound, body, settings);
        let path = waiting(stem);
        let bytes: Vec<u8> = sound.iter().flat_map(|sample| sample.to_le_bytes()).collect();
        std::fs::write(&path, bytes).map_err(|e| Error::Failed(format!("{}: {e}", path.display())))?;
        Ok(Made { last: last_sound(&sound), peak: peak(&sound) })
    };
    let cores = std::thread::available_parallelism().map_or(1, |cores| cores.get());
    std::thread::scope(|scope| {
        for _ in 0..cores.min(SIDE_BY_SIDE).min(stems.len()) {
            scope.spawn(|| {
                while let Some((at, stem)) = Some(next.fetch_add(1, Relaxed)).and_then(|at| Some((at, stems.get(at)?)))
                {
                    let result = one(at, stem);
                    let mut made = made.lock().unwrap();
                    match (result, &mut *made) {
                        (Ok(result), Ok(all)) => all[at] = result,
                        // The first thing that goes wrong is what is said of it.
                        (Err(why), Ok(_)) => {
                            over.store(true, Relaxed);
                            *made = Err(why);
                            return;
                        }
                        (_, Err(_)) => return,
                    }
                }
            });
        }
    });
    made.into_inner().unwrap()
}
