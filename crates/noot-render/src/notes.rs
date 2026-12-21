//! The notes of the song as they are heard, for a MIDI file: the engine plays the song with
//! a MIDI out module in the place of a module that takes notes, and what that sends is kept.

use crate::{BLOCK, WARM_UP};
use noot_core::{TICKS_PER_BEAT, Tick};
use noot_doc::{Document, Id, LinkKind, Plays};
use noot_engine::{MIDI_OUT, start};
use noot_module_api::ModuleTable;
use std::collections::HashSet;
use std::sync::Arc;

/// A note that a module was played.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeardNote {
    pub start: Tick,
    pub end: Tick,
    pub key: u8,
    /// 1 to 127.
    pub velocity: u8,
}

const RATE: f64 = 48_000.0;
/// At one steady tempo, a place in the sound is a place in the song.
const TEMPO: f64 = 120.0;

/// The project with a MIDI out module in the place of a module, and with nothing else but
/// what its notes come from.
fn only_its_notes(doc: &Document, module: Id) -> Document {
    let mut doc = doc.clone();
    let mut needed = HashSet::from([module]);
    let mut before = 0;
    while needed.len() > before {
        before = needed.len();
        let into =
            |id: Id| (doc.links.iter()).filter(move |l| l.to == id && (id != module || l.kind == LinkKind::Note));
        let links: Vec<Id> = needed.iter().flat_map(|id| into(*id)).map(|link| link.from).collect();
        let parts: Vec<Id> = (doc.modules.iter().filter(|m| needed.contains(&m.id)))
            .filter_map(|m| match m.plays {
                Plays::Part(part) => Some(part),
                _ => None,
            })
            .collect();
        needed.extend(links.into_iter().chain(parts));
    }
    doc.modules.retain(|m| needed.contains(&m.id));
    for m in &mut doc.modules {
        let m = Arc::make_mut(m);
        m.solo = false;
        if m.id == module {
            (m.kind, m.mute, m.bypass) = (MIDI_OUT.into(), false, false);
            (m.params, m.samples) = (vec![0.0], Vec::new());
            m.beats.clear();
        }
    }
    doc.groups.iter_mut().for_each(|group| (group.mute, group.solo, group.bypass) = (false, false, false));
    doc.links.retain(|link| {
        let there = needed.contains(&link.from) && needed.contains(&link.to);
        there && (link.to != module || link.kind == LinkKind::Note) && link.from != module
    });
    (doc.tempo, doc.loop_region) = (TEMPO, None);
    doc.changes.retain(|change| !change.to.is_tempo());
    doc
}

/// The notes that a module is played in the song, in the order they start: after swing,
/// chance, chords and note effects. Nothing else of a note is kept than its key, how hard
/// it was struck and how long it lasted.
pub fn notes(doc: &Document, kinds: &[&'static ModuleTable], module: Id) -> Result<Vec<HeardNote>, String> {
    let doc = only_its_notes(doc, module);
    let (mut controller, mut engine, _live, mut sent) = start(RATE, kinds.to_vec());
    controller.update(&doc, &|_| None)?;
    noot_engine::offline::render(&mut engine, WARM_UP, BLOCK);
    controller.play_song(0);

    let end = doc.song_end();
    let frame = TICKS_PER_BEAT as f64 * TEMPO / 60.0 / RATE;
    let frames = (end as f64 / frame).ceil() as u64;
    // The blocks are timed from 1, as a block at 0 has no time.
    let nanoseconds = |at: u64| 1 + (at as f64 * 1e9 / RATE).round() as u64;
    let (mut notes, mut down): (Vec<HeardNote>, Vec<usize>) = Default::default();
    let mut sound = [0.0; BLOCK * 2];
    for at in (0..frames).step_by(BLOCK) {
        let count = (frames - at).min(BLOCK as u64) as usize;
        engine.process_at(&[], &mut sound[..count * 2], nanoseconds(at));
        while let Ok(message) = sent.pop() {
            // A block is heard as long after it is asked for as it lasts.
            let played = ((message.at - 1) as f64 * RATE / 1e9).round() - count as f64;
            let tick = ((played * frame).round() as Tick).min(end);
            let [status, key, velocity] = message.bytes;
            if status & 0xF0 == 0x90 {
                down.push(notes.len());
                notes.push(HeardNote { start: tick, end, key, velocity });
            } else if let Some(ended) = down.iter().position(|n| notes[*n].key == key) {
                notes[down.remove(ended)].end = tick;
            }
        }
    }
    Ok(notes)
}
