//! From a document to a plan. This half of the engine runs on a normal thread.
#![allow(clippy::disallowed_methods, clippy::disallowed_macros, clippy::disallowed_types)]

use crate::control::{Control as Worked, ControlCell, LearnCell, Learned};
use crate::launcher;
use crate::preview::Preview;
use crate::{
    Buffer, CHANNELS, Cell, Command, ControlLink, Engine, Events, Held, InBeats, LIVE_NOTES, LetterCell, LetterMove,
    Lettered, Level, Line, Link, LinkCell, LiveIn, MAX_CHUNK, MAX_EVENTS, Mark, MidiMessage, Moved, Node, PatternEvent,
    Plan, RecordFrom, Saved, Slots, SongBlock, Stages, Telemetry, Write, changes_slot, only,
};
use noot_core::{Sample, SongClock, Tick, Tuning};
use noot_doc::{
    CUT, Change, ChangeTo, Control, Curve, Document, Edit, Group, Id, KNOB_TOP, LinkKind, MidiLink, MidiTarget, Note,
    NoteCut, PAN_RIGHT, Pattern, SungNote,
};
use noot_dsp::{db_to_gain, found};
use noot_module_api::host::{Handle, Instance};
use noot_module_api::{
    ModuleTable, NOTE_CUT, NOTE_EFFECT, NOTE_OFF, NOTE_ON, NOTE_PAN, NOTE_VOLUME, PATTERN_TOP, Part, ROW_EFFECT,
    RawLoop, RawSample, RawSlices, RawSung, RawVoice, RawZones, effect, part, text_slots, to_knob, voice, zone,
};
use std::cell::UnsafeCell;
use std::collections::{BTreeMap, HashMap, HashSet};

/// A chord of the song, and the key in force under it.
type Harmony = (noot_music::Chord, noot_music::Key);
use std::ops::Range;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, Weak};

/// The kind of module whose output goes to the sound card.
pub const OUT: &str = "noot.out";

/// The kind of module that puts out what comes in from the sound card.
pub const IN: &str = "noot.in";

/// The kind of module that records loops. What it puts out was lined up with the song when
/// it was recorded, so it is never late.
pub const LOOPER: &str = "noot.looper";

/// The kind of module that is an effects loop: what leaves it by a send goes through other
/// modules and comes back to a return. Its output is made of what came in and of what
/// comes back, so it has two sides in the run order: the near side takes the sound in and
/// sends it out, and the far side waits for what comes back. The module runs once, as the
/// near side. What comes back is the sound of the chunk before, held back to exactly
/// `MAX_CHUNK` frames, and the module holds its own sound back by as much (its latency).
pub const LOOP: &str = "noot.effects_loop";
/// The outputs of an effects loop that its sound leaves by, and the inputs it comes back to.
/// The first of each is of the main way round, and the second of the way of the dry sound.
pub const LOOP_SENDS: [usize; 2] = [1, 2];
pub const LOOP_RETURNS: [usize; 2] = [2, 3];

/// The link brings back to an effects loop what it sent out.
fn comes_back(doc: &Document, link: &noot_doc::Link) -> bool {
    link.kind == LinkKind::Audio
        && LOOP_RETURNS.contains(&link.to_port)
        && doc.module(link.to).is_some_and(|to| to.kind == LOOP)
}

/// The link leaves an effects loop by its send.
fn is_sent(doc: &Document, link: &noot_doc::Link) -> bool {
    link.kind == LinkKind::Audio
        && LOOP_SENDS.contains(&link.from_port)
        && doc.module(link.from).is_some_and(|from| from.kind == LOOP)
}

/// How many seconds of what the sound card was sent are kept for the meters to pick up.
const HEARD_SECONDS: usize = 2;

/// How much louder a volume control makes a sound. At its bottom nothing is heard at all.
fn gain_of(volume: f32) -> f32 {
    if volume <= noot_doc::SILENT { 0.0 } else { db_to_gain(volume) }
}

/// The level of each side at a pan. The middle leaves both sides as they are. Either way from
/// there turns the other side down.
fn sides(pan: f32) -> [f32; 2] {
    [1.0 - pan, 1.0 + pan].map(|side| side.clamp(0.0, 1.0))
}

/// What becomes of the sound of a module on its way to another, or with no `to` on its way to
/// the sound card, by the volumes and the pans it goes through there. The volume of the module
/// itself is not counted: that is on its output.
///
/// The pans of the module, of the link and of the groups that the sound leaves are added. But
/// what comes out of an effect is a mix of sounds that have their places already: that is moved
/// over by the pans of the groups, and not only turned down on the one side.
fn way(doc: &Document, from: Id, to: Option<Id>, link: Option<&noot_doc::Link>) -> Level {
    let left = doc.groups_left(from, to);
    if left.iter().any(|group| group.mute) {
        return Level::NONE;
    }
    let of_groups = pans_of_groups(doc, from, to);
    let effect = doc.links.iter().any(|l| l.kind == LinkKind::Audio && l.to == from);
    let (placed, moved) = if effect { (0.0, of_groups.clamp(-1.0, 1.0)) } else { (of_groups, 0.0) };
    let own = doc.module(from).map_or(0.0, |module| module.pan) + link.map_or(0.0, |link| link.pan) + placed;
    let gain = left.iter().map(|group| gain_of(group.volume)).product::<f32>()
        * link.map_or(1.0, |link| db_to_gain(link.volume));
    let sides = sides(own.clamp(-1.0, 1.0)).map(|side| side * gain);
    // What was on both sides adds up on the one it is moved to, so it is all turned down a
    // little: by 3 dB when everything is moved over.
    let even = 1.0 / (1.0 + moved.abs()).sqrt();
    let (to_right, to_left) = (moved.max(0.0), (-moved).max(0.0));
    Level {
        sides: [sides[0] * (1.0 - to_right) * even, sides[1] * (1.0 - to_left) * even],
        over: [sides[0] * to_right * even, sides[1] * to_left * even],
    }
}

/// True if the output of a group is linked to the output of the group around it and to nothing
/// else. Then the sound of the group is not changed on its way out of the outer one.
fn goes_straight_on(doc: &Document, group: &Group) -> bool {
    let (out, next) = (doc.out_of(group.id), group.parent.and_then(|parent| doc.out_of(parent)));
    let mut ways = doc.links.iter().filter(|l| l.kind == LinkKind::Audio && Some(l.from) == out).peekable();
    next.is_some() && ways.peek().is_some() && ways.all(|l| Some(l.to) == next)
}

/// The pans of the groups that act on a link, added up. The pan of a group acts where a module
/// is linked to the output of the group, so that it can be added to the pan of that module.
/// Where the output of the group goes straight on to the output of the group around it, the pan
/// of that one acts there too, and so on outwards.
fn pans_of_groups(doc: &Document, from: Id, to: Option<Id>) -> f32 {
    let group_of = |out: Id| doc.group_with_out(out).and_then(|group| doc.group(group));
    let Some(mut group) = to.and_then(group_of) else {
        // To the sound card, from a main output that is in a group.
        return if to.is_none() { doc.groups_left(from, to).iter().map(|group| group.pan).sum() } else { 0.0 };
    };
    // The output of an inner group that goes straight on had this pan added where it was fed.
    if group_of(from).is_some_and(|inner| goes_straight_on(doc, inner)) {
        return 0.0;
    }
    let mut pans = group.pan;
    for _ in 0..doc.groups.len() {
        let Some(outer) = group.parent.and_then(|parent| doc.group(parent)).filter(|_| goes_straight_on(doc, group))
        else {
            break;
        };
        (pans, group) = (pans + outer.pan, outer);
    }
    pans
}

/// How loud what leaves a group is, left and right, by how loud each module is: what its output
/// puts out, as loud as the group is set, and what a main output inside it sends to the sound card.
pub fn leaves(doc: &Document, group: Id, loud: impl Fn(Id) -> [f32; 2]) -> [f32; 2] {
    let inside = |id: Id| doc.groups_of(id).contains(&group);
    let heard = |module: &&Arc<noot_doc::Module>| !module.mute;
    let through = doc.out_of(group).and_then(|out| doc.module(out)).filter(heard).map(|out| loud(out.id));
    let gain = doc.group(group).filter(|group| !group.mute).map_or(0.0, |group| gain_of(group.volume));
    let mut power = through.map_or([0.0; 2], |sides| sides.map(|side| (side * gain).powi(2)));
    let cards = doc.modules.iter().filter(|m| m.kind == OUT && inside(m.id)).map(|m| (m.id, None, None));
    for (from, to, link) in cards.filter(|(from, ..)| doc.module(*from).is_some_and(|m| !m.mute)) {
        // The meter of the module counts its own pan already.
        let pan = sides(doc.module(from).map_or(0.0, |module| module.pan));
        let [left, right] = [0, 1].map(|side| if pan[side] > 0.0 { loud(from)[side] / pan[side] } else { 0.0 });
        let Level { sides, over } = way(doc, from, to, link);
        power[0] += (left * sides[0] + right * over[1]).powi(2);
        power[1] += (right * sides[1] + left * over[0]).powi(2);
    }
    power.map(f32::sqrt)
}

/// The sound that goes past a group that is bypassed: a link that leads into the group, and the
/// one of the links out of it that has its sound go on to `to`. `input` is the input it goes to.
fn past(doc: &Document, to: Id) -> Vec<(&noot_doc::Link, &noot_doc::Link)> {
    let audio = || doc.links.iter().filter(|l| l.kind == LinkKind::Audio);
    let mut found: Vec<(&noot_doc::Link, &noot_doc::Link)> = Vec::new();
    for out in audio().filter(|l| l.to == to && !l.muted) {
        // The outermost of the groups it leaves that are bypassed.
        let Some(group) = doc.groups_left(out.from, Some(to)).into_iter().rev().find(|group| group.bypass) else {
            continue;
        };
        let inside = |id: Id| doc.groups_of(id).contains(&group.id);
        // Whatever leads to where it comes from, inside the group: each module, and whether
        // all of its inputs lead there. What an effects loop sends out is not made of what
        // comes back to it, so from its send only its other inputs lead on.
        let mut before = vec![(out.from, true)];
        let leads = |before: &[(Id, bool)], l: &noot_doc::Link| {
            before.iter().any(|&(id, all)| id == l.to && (all || !comes_back(doc, l)))
        };
        while let Some(link) = audio().find(|l| {
            leads(&before, l)
                && inside(l.from)
                && !before.contains(&(l.from, true))
                && !before.contains(&(l.from, !is_sent(doc, l)))
        }) {
            before.push((link.from, !is_sent(doc, link)));
        }
        for into in audio().filter(|l| l.to_port == 0 && !l.muted && leads(&before, l) && !inside(l.from)) {
            if !found.iter().any(|(there, other)| there.id == into.id && other.to_port == out.to_port) {
                found.push((into, out));
            }
        }
    }
    found
}

/// True for a link out of a group that is bypassed and that sound comes into: the sound goes
/// past it.
fn passed_by(doc: &Document, link: &noot_doc::Link) -> bool {
    doc.groups_left(link.from, Some(link.to)).iter().any(|group| {
        let inside = |id: Id| doc.groups_of(id).contains(&group.id);
        let into = |l: &&Arc<noot_doc::Link>| l.kind == LinkKind::Audio && inside(l.to) && !inside(l.from);
        group.bypass && doc.links.iter().any(|l| into(&l))
    })
}

/// What a link in a plan stands for, to tell which links two plans share.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Key {
    /// A link, and how many frames its sound is held back to line it up. A link that comes to
    /// be held back by more or by less is a new link to the audio thread: the old one fades
    /// out and the new one fades in.
    Link(Id, u32),
    /// The sound that goes past a group that is bypassed: the link into the group, the link out
    /// of it, and how far it is held back.
    Past(Id, Id, u32),
    /// The way from an output module to the sound card, and how far it is held back.
    Card(Id, u32),
}

/// A line of a module as it was read for a voice bank: its notes as numbers, and how many
/// of them are sung before the key is let go.
type LineForABank = (Box<[f64]>, usize);

/// The normal-thread side of the engine: it compiles documents and tells the audio thread
/// what to do.
pub struct Controller {
    rate: f64,
    modules: Vec<&'static ModuleTable>,
    plans: rtrb::Producer<Box<Plan>>,
    retired: rtrb::Consumer<Box<Plan>>,
    commands: rtrb::Producer<Command>,
    previews: rtrb::Producer<Option<Preview>>,
    played: rtrb::Consumer<crate::Played>,
    /// The samples sent to be heard that the audio thread may still have, each with its number.
    previewed: Vec<(u32, Arc<Sample>)>,
    /// Where the last preview sent starts in its sample.
    preview_from: usize,
    heard: rtrb::Consumer<f32>,
    main: Arc<Buffer>,
    telemetry: Arc<Telemetry>,
    /// What the last plan sent was made of.
    cells: HashMap<Id, Arc<Cell>>,
    /// What each plugin has taken up of what the project keeps for it, by its hash.
    states: HashMap<Id, String>,
    /// Where the audio thread has each controller.
    controls: HashMap<Id, Arc<ControlCell>>,
    /// What the hardware has done with each control that was ever learned. One is kept when
    /// its control is forgotten, so that the count of its moves never starts again.
    learned: HashMap<MidiTarget, Arc<LearnCell>>,
    levels: HashMap<Key, Arc<LinkCell>>,
    links: Vec<Key>,
    patterns: HashMap<Id, (Arc<Pattern>, Arc<Events>)>,
    /// The tables of wave shapes that were cut from samples, by the hash of the sample: the
    /// sample each was cut from, and the table.
    tables: HashMap<String, (Arc<Sample>, Arc<Sample>)>,
    /// The notes of the recording of each module that sings one again.
    voices: HashMap<Id, Arc<SungAgain>>,
    /// For each module that sings with a voice bank: the pieces it is handed, and its lines
    /// as they were read for the bank.
    banks: HashMap<Id, (Arc<crate::bank::Made>, Vec<LineForABank>)>,
    disk: crate::disk::ReadAhead,
    /// The long file that is open for each module that plays one, with the path of the file
    /// and the name it has among the samples.
    files: HashMap<Id, ((String, String), Arc<crate::stream::Stream>)>,
    /// The swing of the song that `patterns` were worked out with, and its chords.
    swing: u8,
    chords: Vec<Harmony>,
    made_up: u32,
    recorded: crate::recorder::Recorded,
    launched: rtrb::Consumer<crate::Launched>,
    /// The modules whose sound has come in from the sound card.
    outside: HashSet<Id>,
    late: u32,
}

/// An engine playing nothing, its controller, and the way in for notes played by hand.
/// `modules` are the kinds of module a document may use.
pub fn start(
    rate: f64,
    modules: Vec<&'static ModuleTable>,
) -> (Controller, Engine, LiveIn, rtrb::Consumer<MidiMessage>) {
    let (plans, next_plans) = rtrb::RingBuffer::new(1);
    let (retire, retired) = rtrb::RingBuffer::new(2);
    let (commands, next_commands) = rtrb::RingBuffer::new(256);
    let (launch, launched) = rtrb::RingBuffer::new(4 * launcher::MOST_LANES);
    let (previews, next_previews) = rtrb::RingBuffer::new(8);
    let (notes, next_notes) = rtrb::RingBuffer::new(LIVE_NOTES);
    let (controls, next_controls) = rtrb::RingBuffer::new(LIVE_NOTES);
    let (clocks, next_clocks) = rtrb::RingBuffer::new(LIVE_NOTES);
    let (played, was_played) = rtrb::RingBuffer::new(LIVE_NOTES);
    let (midi, midi_out) = rtrb::RingBuffer::new(crate::midi::WAITING);
    let (tap, heard) = rtrb::RingBuffer::new(HEARD_SECONDS * rate as usize * CHANNELS);
    let main = Arc::new(Buffer::new(CHANNELS * MAX_CHUNK));
    let (recorder, recorded) = crate::recorder::recorder(rate);
    let telemetry = Arc::new(Telemetry::default());
    telemetry.preview_at.store(-1, Relaxed);
    telemetry.letter_values.iter().for_each(|value| value.store(crate::NO_CELL, Relaxed));
    let disk = crate::disk::ReadAhead::default();
    let empty = Plan {
        nodes: Box::new([]),
        levels: Box::new([]),
        links: Box::new([]),
        tempo: 120.0,
        tempos: Box::new([]),
        bars: Box::new([]),
        scales: Box::new([]),
        song_end: 0,
        chords: Box::new([]),
        loop_region: None,
        controls: Box::new([]),
        learned: Box::new([]),
        views: Box::new([]),
        automation: Box::new([]),
        letters: Box::new([]),
        launcher: Box::new([]),
        fade: Box::new([]),
        back: Box::new([]),
    };
    let engine = Engine {
        plan: Box::new(empty),
        next: None,
        old: None,
        plans: next_plans,
        retired: retire,
        commands: next_commands,
        previews: next_previews,
        preview: None,
        metronome: None,
        count: None,
        notes: next_notes,
        played,
        controls: next_controls,
        live: Vec::with_capacity(LIVE_NOTES),
        even: false,
        now: None,
        made: 0,
        heard_at: None,
        midi,
        tap,
        main: main.clone(),
        clock: SongClock::new(120.0, rate),
        from: 0.0,
        tempo: 120.0,
        playing: false,
        moved: false,
        letter_owners: [0; crate::LETTERS],
        tempo_turned: false,
        idle: 0,
        nudge: 1.0,
        speed: 120.0,
        clocks: next_clocks,
        follower: None,
        pace: None,
        sender: Default::default(),
        crew: None,
        soft_takeover: false,
        song: false,
        luck: crate::Luck::default(),
        rate,
        tuning: Tuning::twelve(440.0),
        telemetry: telemetry.clone(),
        disk: disk.clone(),
        waits: false,
        ears: vec![0.0; CHANNELS * MAX_CHUNK].into(),
        late: 0,
        recorder,
        click: 0,
        launcher: false,
        plays_on: false,
        lanes: Vec::with_capacity(launcher::MOST_LANES),
        launched: launch,
    };
    let controller = Controller {
        rate,
        disk,
        files: HashMap::new(),
        modules,
        plans,
        retired,
        commands,
        previews,
        played: was_played,
        previewed: Vec::new(),
        preview_from: 0,
        heard,
        main,
        telemetry,
        cells: HashMap::new(),
        states: HashMap::new(),
        controls: HashMap::new(),
        learned: HashMap::new(),
        levels: HashMap::new(),
        links: Vec::new(),
        patterns: HashMap::new(),
        voices: HashMap::new(),
        banks: HashMap::new(),
        tables: HashMap::new(),
        swing: 0,
        chords: Vec::new(),
        made_up: 0,
        recorded,
        launched,
        outside: HashSet::new(),
        late: 0,
    };
    (controller, engine, LiveIn { notes, controls, clocks }, midi_out)
}

/// A note effect: the notes it sends out go along its note links.
fn sends(table: &ModuleTable) -> bool {
    table.listing.group == noot_module_api::group::NOTES
}

fn find(modules: &[&'static ModuleTable], kind: &str) -> Result<&'static ModuleTable, String> {
    modules
        .iter()
        .copied()
        .find(|m| m.descriptor.id.as_str() == kind)
        .ok_or(format!("there is no module of the kind {kind}"))
}

/// Each part that is played: the module or the group whose patterns it is, and the modules
/// that play it. The first of them is played the patterns, and what is played by hand, and
/// it passes that on to the others. It is the one that runs first, so that a modulator can
/// play the same part as a module that it moves.
pub fn parts(doc: &Document) -> Vec<(Id, Vec<Id>)> {
    // Where the links make a loop the project cannot be played at all.
    let order = run_order(doc).unwrap_or_default();
    let mut parts: Vec<(Id, Vec<Id>)> = Vec::new();
    for module in order.into_iter().map(|(at, _)| &doc.modules[at]) {
        let Some(part) = doc.part_of(module.id) else { continue };
        match parts.iter_mut().find(|(id, _)| *id == part) {
            Some((_, players)) => players.push(module.id),
            None => parts.push((part, vec![module.id])),
        }
    }
    parts
}

/// The modules in the order they must run, as places in `doc.modules`, each with its level:
/// modules on one level do not depend on each other. A module runs after those whose sound
/// it takes in, and after the modulators that move its parameters. A loop of audio links is
/// refused, but for the one through an effects loop (`LOOP`): from its send to its return.
/// Control links may go round in a ring: one link of the ring is then left out of the order,
/// and what it moves reads it one chunk late.
pub fn run_order(doc: &Document) -> Result<Vec<(usize, usize)>, String> {
    order(doc, &[])
}

/// As `run_order`, with modules that run before others for a reason that is not a link: each
/// of `passes` is the module that runs first, and the one that runs after it.
fn order(doc: &Document, passes: &[(Id, Id)]) -> Result<Vec<(usize, usize)>, String> {
    Ok(near(doc, with_far_sides(doc, passes)?))
}

/// The modules of an order that has the far sides of the effects loops in it.
fn near(doc: &Document, mut order: Vec<(usize, usize)>) -> Vec<(usize, usize)> {
    order.retain(|(side, _)| *side < doc.modules.len());
    // A level that held nothing but far sides is not a level of the modules.
    let mut levels: Vec<usize> = order.iter().map(|(_, level)| *level).collect();
    levels.dedup();
    order.iter_mut().for_each(|(_, level)| *level = levels.binary_search(level).unwrap());
    order
}

/// As `order`, with the far side of each effects loop as well: the far side of the module at
/// place `n` is at `n` plus the number of modules. The far side comes after every module
/// that brings sound back to the loop, and before every module that hears its output.
fn with_far_sides(doc: &Document, passes: &[(Id, Id)]) -> Result<Vec<(usize, usize)>, String> {
    let modules = doc.modules.len();
    let place: HashMap<Id, usize> = doc.modules.iter().enumerate().map(|(i, m)| (m.id, i)).collect();
    let is_loop = |at: usize| doc.modules[at].kind == LOOP;
    // Which module runs before which, and whether that is a control link.
    let mut before: Vec<(usize, usize, bool)> = doc
        .links
        .iter()
        .filter_map(|l| {
            let (from, to) = (*place.get(&l.from)?, *place.get(&l.to)?);
            let audio = l.kind == LinkKind::Audio;
            // The output of a loop is of its far side, and its return is too.
            let sent = LOOP_SENDS.contains(&l.from_port);
            let from = if audio && is_loop(from) && !sent { from + modules } else { from };
            let to = if comes_back(doc, l) { to + modules } else { to };
            Some((from, to, l.kind == LinkKind::Control))
        })
        .collect();
    before.extend((0..modules).filter(|at| is_loop(*at)).map(|at| (at, at + modules, false)));
    for (first, after) in passes {
        // One that would close a loop is left out.
        if let (Some(&first), Some(&after)) = (place.get(first), place.get(after))
            && !reaches(&before, after, first)
        {
            before.push((first, after, false));
        }
    }
    loop {
        let mut waiting = vec![0; 2 * modules];
        before.iter().for_each(|&(_, to, _)| waiting[to] += 1);
        let mut level = vec![0; 2 * modules];
        let mut ready: Vec<usize> = (0..2 * modules).filter(|&i| waiting[i] == 0).collect();
        let mut order = Vec::new();
        while let Some(i) = ready.pop() {
            order.push((i, level[i]));
            for &(_, to, _) in before.iter().filter(|(from, ..)| *from == i) {
                level[to] = level[to].max(level[i] + 1);
                waiting[to] -= 1;
                if waiting[to] == 0 {
                    ready.push(to);
                }
            }
        }
        if order.len() == 2 * modules {
            order.sort_by_key(|&(i, level)| (level, i));
            return Ok(order);
        }
        // What is left is in a ring, or after one. A control link of a ring can wait.
        let in_a_ring = |&(from, to, control): &(usize, usize, bool)| control && reaches(&before, to, from);
        match before.iter().position(in_a_ring) {
            Some(link) => before.remove(link),
            None => {
                // The output of an effects loop that comes back to its own return would go
                // round for ever, and louder each time.
                let goes_round = |far: &usize| before.iter().any(|&(a, b, _)| a == *far && reaches(&before, b, *far));
                if let Some(far) = (modules..2 * modules).find(goes_round) {
                    let name = &doc.modules[far - modules].name;
                    return Err(format!(
                        "the output of {name} comes back to its own return. Only what leaves by its send can come back"
                    ));
                }
                let stuck = doc.modules.iter().zip(&waiting).find(|(_, w)| **w > 0).unwrap().0;
                return Err(format!(
                    "the links make a loop through {}. Only an effects loop can have one, from its send to its return",
                    stuck.name
                ));
            }
        };
    }
}

/// True if following links from one module leads to another.
fn reaches(links: &[(usize, usize, bool)], from: usize, to: usize) -> bool {
    let (mut seen, mut next) = (HashSet::from([from]), vec![from]);
    while let Some(at) = next.pop() {
        if at == to {
            return true;
        }
        next.extend(links.iter().filter(|(a, ..)| *a == at).map(|(_, b, _)| *b).filter(|b| seen.insert(*b)));
    }
    false
}

/// Which links can be heard, given what is muted and soloed. With a solo on, that is the
/// links on a way into a soloed module or on a way out of one, and the control links that
/// move a setting of any module on such a way.
pub fn heard(doc: &Document) -> HashSet<Id> {
    let reach = |start: &HashSet<Id>, forwards: bool| {
        let mut seen = start.clone();
        let mut grew = true;
        while grew {
            grew = false;
            for link in &doc.links {
                let (a, b) = if forwards { (link.from, link.to) } else { (link.to, link.from) };
                grew |= seen.contains(&a) && seen.insert(b);
            }
        }
        seen
    };
    let solo: HashSet<Id> = doc.soloed().collect();
    let (after, before) = (reach(&solo, true), reach(&solo, false));
    let muted: HashSet<Id> = doc.modules.iter().filter(|m| m.mute).map(|m| m.id).collect();
    let on_a_soloed_way =
        |from, to| after.contains(&from) && after.contains(&to) || before.contains(&from) && before.contains(&to);
    // A modulator of a module that is left on is left on too, and so are the modulators of
    // that modulator.
    let mut left_on: HashSet<Id> = after.union(&before).copied().collect();
    while doc.links.iter().any(|l| l.kind == LinkKind::Control && left_on.contains(&l.to) && left_on.insert(l.from)) {}
    let moves_one_left_on = |l: &noot_doc::Link| l.kind == LinkKind::Control && left_on.contains(&l.to);
    doc.links
        .iter()
        .filter(|l| !muted.contains(&l.from))
        .filter(|l| solo.is_empty() || on_a_soloed_way(l.from, l.to) || moves_one_left_on(l))
        .map(|l| l.id)
        .collect()
}

impl Cell {
    /// `level` is the level of what it puts out, to start at. `kept` is what a plugin kept the
    /// last time, if that is at hand: it gets it before it is started.
    fn new(table: &'static ModuleTable, rate: f64, level: f32, kept: Option<&[u8]>) -> Result<Self, String> {
        let d = table.descriptor;
        let instance = Instance::with(table, rate, MAX_CHUNK, kept)
            .ok_or(format!("the module {} failed to start", d.name.as_str()))?;
        let latency = instance.latency() as u32;
        let dry = d.inputs.as_slice().first().filter(|_| latency > 0);
        let dry = dry.map(|input| UnsafeCell::new(Line::new(latency as usize, input.channels as usize)));
        let size =
            |ports: &[noot_module_api::Port]| ports.iter().map(|p| p.channels as usize * MAX_CHUNK).sum::<usize>();
        let inputs_len = size(d.inputs.as_slice());
        let buffer = Buffer::new(inputs_len + size(d.outputs.as_slice()));
        let mut at = 0;
        let mut place = |ports: &[noot_module_api::Port]| -> Vec<*mut f32> {
            ports
                .iter()
                .map(|port| {
                    at += port.channels as usize * MAX_CHUNK;
                    buffer.at(at - port.channels as usize * MAX_CHUNK)
                })
                .collect()
        };
        let inputs = place(d.inputs.as_slice()).into_iter().map(|p| p as *const f32).collect();
        let outputs = place(d.outputs.as_slice()).into();
        let params = d.params.as_slice().len();
        let parts = table.parts.as_slice();
        let meters = parts.iter().map(|part| part.readings()).sum();
        let wave = parts.iter().any(|part| part.kind == part::WAVE) && !d.outputs.as_slice().is_empty();
        let drawn = parts.iter().any(|part| part.kind == part::PICTURE) && !d.outputs.as_slice().is_empty();
        // Not a number: no value of the project is the same, so the first chunk takes them all.
        let slots = Slots {
            set: vec![f32::NAN; params].into(),
            base: vec![0.0; params].into(),
            given: vec![0.0; params].into(),
            lettered: vec![false; params].into(),
        };
        Ok(Self {
            table,
            handle: instance.handle(),
            instance: UnsafeCell::new(instance),
            buffer,
            inputs,
            outputs,
            inputs_len,
            events: UnsafeCell::new(Vec::with_capacity(MAX_EVENTS)),
            sent: sends(table).then(|| UnsafeCell::new(Vec::with_capacity(MAX_EVENTS))),
            sounding: UnsafeCell::default(),
            bypassed: UnsafeCell::new(0.0),
            failed: AtomicBool::new(false),
            level: UnsafeCell::new(level),
            peak: [AtomicU32::new(0), AtomicU32::new(0)],
            took: AtomicU32::new(0),
            load: AtomicU32::new(0),
            latency,
            dry,
            slots: UnsafeCell::new(slots),
            values: (0..params).map(|_| AtomicU32::new(f32::NAN.to_bits())).collect(),
            read: UnsafeCell::new(vec![0.0; meters].into()),
            meters: (0..meters).map(|_| AtomicU32::new(0)).collect(),
            player: plays_files(table).then(|| UnsafeCell::new(crate::stream::Player::new(d.sample_slots as usize))),
            swing: wave.then(|| [f32::INFINITY, f32::NEG_INFINITY].map(|end| AtomicU32::new(end.to_bits()))),
            seen: drawn.then(|| crate::Seen {
                frames: (0..crate::SEEN_KEPT).map(|_| [AtomicU32::new(0), AtomicU32::new(0)]).collect(),
                written: AtomicU64::new(0),
            }),
        })
    }
}

fn tempo_of(change: &Change) -> Option<f64> {
    match change.to {
        ChangeTo::Tempo(tempo) => Some(tempo),
        ChangeTo::Signature(..) => None,
    }
}

/// The events of a pattern, in the order the audio thread will meet them. `swing` is the
/// swing of the song, for a pattern with none of its own. `chords` are the chords of the
/// song, each with the key in force under it: a pattern whose notes change with the chords
/// has what each of its notes becomes under each of them worked out here.
fn events(pattern: &Pattern, swing: u8, chords: &[Harmony]) -> Option<Events> {
    let length = pattern.length();
    let follows = pattern.follow.mode.changes_pitch() && pattern.follow.reference.is_some();
    let mut heard = Vec::new();
    // First, that the pattern is at its top, for the modules that sing.
    let mut events = vec![PatternEvent {
        tick: 0,
        kind: PATTERN_TOP,
        note: 0,
        step: 0,
        velocity: 0.0,
        bend: 1.0,
        heard: 0,
        row: 0,
        chance: 100,
        condition: None,
    }];
    let notes: Box<[u32]> =
        pattern.tracks.iter().zip(0u32..).map(|(track, note)| note | track.player.map_or(0, only)).collect();
    for (note, track) in pattern.tracks.iter().enumerate() {
        let note = notes[note];
        for (&at, cell) in track.cells.range(..pattern.rows) {
            let part = |value: u32| pattern.row_tick(at, value, swing);
            let late = pattern.note_tick(at, cell, swing);
            let velocity = cell.volume.map_or(1.0, |v| v as f32 / noot_doc::FULL_VOLUME as f32);
            let bend = cell.tune.map_or(1.0, |cents| 2f64.powf(cents as f64 / 1200.0));
            let (chance, condition) = (cell.chance.map_or(100, |chance| chance.min(99)), cell.condition);
            let mut event = |tick, kind, step, velocity, heard| {
                let cell = PatternEvent { tick, kind, note, step, velocity, bend, heard, row: at, chance, condition };
                events.push(cell)
            };
            // The program acts on some effects itself. The others are for the module: they go
            // to it just before the note of their row, or by themselves.
            let ours = |letter: char| effect::PROGRAM.iter().any(|ours| ours.letter == letter as u32);
            let own = |letter: char| cell.effects().find(|e| e.command == letter);
            // Where the note is put between left and right: by the pan column, and by the
            // effect, which has the last word.
            let middle = PAN_RIGHT as f32 / 2.0;
            let column = cell.pan.map(|pan| (pan.min(PAN_RIGHT) as f32 - middle) / middle);
            let pans = [column, own(effect::PAN).map(|e| ((e.value as f32 - 128.0) / 127.0).max(-1.0))];
            let sounds = matches!(cell.note, Note::On(_));
            // All that comes with the note of the row, or with the row if it has none.
            let with = |event: &mut dyn FnMut(Tick, u32, i32, f32, usize), tick: Tick| {
                for e in cell.effects().filter(|e| !ours(e.command)) {
                    let kind = if sounds { NOTE_EFFECT } else { ROW_EFFECT };
                    event(tick, kind, e.command as i32, e.value as f32, 0);
                }
                for pan in pans.into_iter().flatten() {
                    event(tick, NOTE_PAN, 0, pan, 0);
                }
            };
            with(&mut event, late);
            match cell.note {
                // A track sounds one note at a time: a new note lets the last one go.
                Note::On(step) => {
                    event(late, NOTE_OFF, 0, 0.0, 0);
                    event(late, NOTE_ON, step, velocity, heard.len());
                    // A retrigger plays the note again and again, evenly through its row, each
                    // time with what came with it the first time.
                    let again = own(effect::RETRIGGER).map_or((1, 0), |e| (effect::times(e.value), e.value));
                    let mut velocity = velocity;
                    for at in (1..again.0).map(|at| part(256 * at / again.0)) {
                        velocity = effect::retrigger(again.1, velocity);
                        if at > late {
                            with(&mut event, at);
                            event(at, NOTE_OFF, 0, 0.0, 0);
                            event(at, NOTE_ON, step, velocity, heard.len());
                        }
                    }
                    if follows {
                        heard.extend(chords.iter().map(|under| pattern.follow.heard(step, cell.pin, Some(*under))));
                    }
                }
                Note::Off => event(late, NOTE_OFF, 0, 0.0, 0),
                Note::Cut => event(late, NOTE_CUT, 0, 0.0, 0),
                Note::None if cell.volume.is_some() => event(late, NOTE_VOLUME, 0, velocity, 0),
                Note::None => {}
            }
            if let Some(cut) = cell.effects().find(|e| e.command == CUT) {
                event(part(cut.value as u32), NOTE_CUT, 0, 0.0, 0);
            }
        }
    }
    events.retain(|e| e.tick < length);
    // At the same tick a note is let go before the next one starts, and a note is placed
    // between left and right once it has started. An effect with no note comes after the notes
    // of the other tracks. The effects of a note stay just before that note, as they were put:
    // a note of another track does not come between.
    let order = |kind: u32| match kind {
        NOTE_EFFECT | NOTE_ON => 1,
        NOTE_PAN | ROW_EFFECT => 2,
        _ => 0,
    };
    events.sort_by_key(|e| (e.tick, order(e.kind)));
    let cells = |column: &noot_doc::ParamColumn| {
        let (module, param) = (column.module, column.param);
        let write = move |(&at, &knob): (&u32, &u8)| Write {
            tick: pattern.row_tick(at, 0, swing),
            module,
            param,
            knob: knob as f32 / KNOB_TOP as f32,
        };
        column.cells.range(..pattern.rows).map(write).collect::<Vec<Write>>()
    };
    let mut writes: Vec<Write> = pattern.columns.iter().flat_map(cells).collect();
    writes.sort_by_key(|write| write.tick);
    let number = |letter: &char| (*letter as u8).wrapping_sub(b'A');
    let of_letters = pattern.letters.iter().filter(|(letter, _)| (number(letter) as usize) < crate::LETTERS);
    let letters = of_letters.clone().fold(0, |all, (letter, _)| all | 1 << number(letter));
    let of_letter = |(letter, cells): (&char, &BTreeMap<u32, u8>)| {
        let letter = number(letter);
        let cell = move |(&at, &value): (&u32, &u8)| LetterCell { tick: pattern.row_tick(at, 0, swing), letter, value };
        cells.range(..pattern.rows).map(cell).collect::<Vec<LetterCell>>()
    };
    let mut letter_cells: Vec<LetterCell> = of_letters.flat_map(of_letter).collect();
    letter_cells.sort_by_key(|cell| (cell.tick, std::cmp::Reverse(cell.letter)));
    let words = events.iter().any(changes_slot);
    let (events, writes, cells) = (events.into(), writes.into(), letter_cells.into());
    let (module, lines, heard) = (pattern.module, pattern.lines.clone().into(), heard.into());
    (length > 0).then_some(Events { module, length, notes, events, writes, letters, cells, lines, words, heard })
}

/// The blocks of a lane as the audio thread plays them. `compiled` gives the events of a pattern.
/// A block that plays variations of its pattern in turn is a piece for each time round, and
/// a block that starts its pattern again on the bar is a piece from each of those bars.
fn song_blocks(
    doc: &Document,
    lane: &noot_doc::Lane,
    mut compiled: impl FnMut(Id) -> Option<Arc<Events>>,
) -> Vec<SongBlock> {
    let mut blocks = Vec::new();
    for (n, block) in lane.blocks.iter().enumerate() {
        let last = lane.blocks.get(n + 1).is_none_or(|next| next.start > block.end());
        let turns = block.order().len() as i64;
        let length = doc.pattern(block.pattern).map_or(0, |pattern| pattern.length());
        for (from, to, origin) in doc.runs(block) {
            let last = last && to == block.end();
            if turns == 0 || length <= 0 {
                if let Some(events) = compiled(block.pattern) {
                    blocks.push(SongBlock { start: from, end: to, origin, events, last });
                }
                continue;
            }
            let mut turn = (from - origin).div_euclid(length);
            while origin + turn * length < to {
                let (start, end) = ((origin + turn * length).max(from), (origin + (turn + 1) * length).min(to));
                if let Some(events) = compiled(doc.pattern_in_turn(block, turn.rem_euclid(turns) as usize)) {
                    blocks.push(SongBlock { start, end, origin, events, last: last && end == to });
                }
                turn += 1;
            }
        }
    }
    blocks
}

/// True for a module that plays a long file from the disk: one with a file among its parts.
fn plays_files(table: &ModuleTable) -> bool {
    table.parts.as_slice().iter().any(|part| part.kind == part::FILE)
}

/// True for a module that plays tables of wave shapes: one with a table among its parts.
fn plays_tables(table: &ModuleTable) -> bool {
    table.parts.as_slice().iter().any(|part| part.kind == part::TABLE)
}

/// The voice part of a module that sings a recording again at other pitches.
fn voice_part(table: &ModuleTable) -> Option<&Part> {
    table.parts.as_slice().iter().find(|part| part.kind == part::VOICE)
}

/// The slots of saved settings of a module, if something was saved to one of them.
fn saved_of(table: &ModuleTable, module: &noot_doc::Module) -> Option<Saved> {
    let part = table.parts.as_slice().iter().find(|part| part.kind == part::SLOTS)?;
    let (switch, keeps) = part.params.as_slice().split_first()?;
    module.saved.iter().any(Option::is_some).then(|| Saved {
        switch: *switch as usize,
        keeps: keeps.iter().map(|param| *param as usize).collect(),
        slots: module.saved.iter().map(|slot| slot.as_deref().map(Into::into)).collect(),
    })
}

/// The bank part of a module that sings with a voice bank.
fn bank_part(table: &ModuleTable) -> Option<&Part> {
    table.parts.as_slice().iter().find(|part| part.kind == part::BANK)
}

/// What was found in a recording, as the module that sings it is handed it.
pub struct SungAgain {
    pub found: Arc<found::Found>,
    pub notes: Arc<found::Notes>,
    /// For each of the notes, what the user did to it.
    pub by_hand: Vec<Option<SungNote>>,
    /// How readily it was split into notes, where they were cut by hand, and what else was done.
    made_with: (f32, Vec<NoteCut>, Vec<SungNote>),
    lines: Box<[f32]>,
    numbers: Box<[f64]>,
    /// Where the ends of the notes are heard, and where they were sung: see `RawVoice::ends`.
    pub ends: Box<[[f64; 2]]>,
}

/// Where the ends of the notes are heard: see `RawVoice::ends`.
fn ends_of(hops: usize, notes: &[found::Note], by_hand: &[Option<SungNote>]) -> Box<[[f64; 2]]> {
    let mut ends = vec![[0.0, 0.0]];
    for (note, hand) in notes.iter().zip(by_hand) {
        let moved = hand.map_or([0.0; 2], |hand| hand.moved);
        for (sung, later) in [note.start as f64, note.end as f64].into_iter().zip(moved) {
            // Two notes that meet have one end there.
            if sung > ends[ends.len() - 1][1] {
                ends.push([sung, sung]);
            }
            ends.last_mut().unwrap()[0] += later * found::HOPS;
        }
    }
    if hops as f64 > ends[ends.len() - 1][1] {
        ends.push([hops as f64; 2]);
    }
    // The recording starts where it did, and nothing is sung more than so many times faster.
    ends[0] = [0.0, 0.0];
    for n in 1..ends.len() {
        ends[n][0] = ends[n][0].max(ends[n - 1][0] + (ends[n][1] - ends[n - 1][1]) / MOST_FASTER);
    }
    ends.into()
}

/// How many times faster than it was sung a recording goes at the most, where the ends of its
/// notes were moved.
pub const MOST_FASTER: f64 = 4.0;

impl SungAgain {
    fn new(found: Arc<found::Found>, notes: Arc<found::Notes>, made_with: (f32, Vec<NoteCut>, Vec<SungNote>)) -> Self {
        let lines = [&found.pitch, &notes.drift, &notes.slide].into_iter().flatten().copied().collect();
        let by_hand = |note: &found::Note| {
            let hops = note.start as f64..note.end as f64;
            made_with.2.iter().find(|hand| hops.contains(&(hand.at * found::HOPS))).copied()
        };
        let by_hand: Vec<_> = notes.notes.iter().map(by_hand).collect();
        let number = |(note, hand): (&found::Note, &Option<SungNote>)| {
            let put_on = match hand {
                Some(SungNote { silent: true, .. }) => voice::SILENCED,
                Some(SungNote { pitch: Some(pitch), .. }) => *pitch as f64,
                _ => voice::AS_FOUND,
            };
            let keeps = hand.map_or([None; 3], |hand| hand.keeps);
            let [vibrato, drift, slides] = keeps.map(|keeps| keeps.map_or(-1.0, f64::from));
            [note.start as f64, note.end as f64, note.pitch as f64, put_on, vibrato, drift, slides]
        };
        let numbers = notes.notes.iter().zip(&by_hand).flat_map(number).collect();
        let ends = ends_of(found.pitch.len(), &notes.notes, &by_hand);
        Self { found, notes, by_hand, made_with, lines, numbers, ends }
    }

    pub(crate) fn raw(&self) -> RawVoice {
        RawVoice {
            hop: self.found.hop,
            hops: self.found.pitch.len() as u32,
            lines: self.lines.as_ptr(),
            marks: self.found.marks.as_ptr(),
            n_marks: self.found.marks.len() as u32,
            notes: self.numbers.as_ptr(),
            n_notes: self.notes.notes.len() as u32,
            ends: self.ends.as_ptr(),
            n_ends: self.ends.len() as u32,
        }
    }
}

/// The notes of a key, as a module is told them. See `Scale::notes`.
pub fn notes_of(key: Option<noot_music::Key>) -> u32 {
    key.map_or(0xFFF, |key| key.notes().iter().fold(0, |all, note| all | 1 << note))
}

/// What has been found in each recording that is still in memory.
static FOUND: Mutex<Vec<(Weak<Sample>, Arc<found::Found>)>> = Mutex::new(Vec::new());

/// Finds the notes in a recording of a voice. It takes a moment the first time: a second or two
/// for a few minutes of sound. The program does it where it loads the recording, away from the
/// thread that draws the screen.
pub fn find_notes(sample: &Arc<Sample>) -> Arc<found::Found> {
    let this = |(kept, _): &&(Weak<Sample>, Arc<found::Found>)| std::ptr::eq(kept.as_ptr(), Arc::as_ptr(sample));
    if let Some((_, found)) = FOUND.lock().unwrap().iter().find(this) {
        return found.clone();
    }
    let (frames, channels) = (sample.frames(), sample.channels.max(1) as usize);
    let frame = |n: usize| (0..channels).map(|c| sample.data[c * frames + n]).sum::<f32>() / channels as f32;
    let mono: Vec<f32> = (0..frames).map(frame).collect();
    let found = Arc::new(found::find(&mono, sample.rate));
    let mut all = FOUND.lock().unwrap();
    all.retain(|(kept, _)| kept.strong_count() > 0);
    all.push((Arc::downgrade(sample), found.clone()));
    found
}

/// A sample as a module that plays tables is handed it: its first channel cut into shapes,
/// and the copies of that table for high notes, one after another.
fn table_of(sample: &Sample) -> Sample {
    let first = &sample.data[..sample.frames()];
    let data = noot_dsp::wavetable::levels(&noot_dsp::wavetable::cut(first)).into_vec();
    Sample { channels: 1, rate: sample.rate, bits: sample.bits, data, state: Vec::new() }
}

impl Controller {
    /// Finds the notes in the recordings of voices. They are kept for as long as it is the same
    /// recording and the same is done to them.
    fn find_voices(&mut self, doc: &Document, sample: &dyn Fn(&str) -> Option<Arc<Sample>>) {
        let mut voices = HashMap::new();
        for module in &doc.modules {
            let Some(part) = find(&self.modules, &module.kind).ok().and_then(voice_part) else { continue };
            let Some(from) = module.samples.iter().flatten().next().and_then(|s| sample(&s.hash)) else { continue };
            let split = module.params.get(part.params.as_slice()[0] as usize).copied().unwrap_or(0.5);
            let found = find_notes(&from);
            let made_with = (split, module.cuts.clone(), module.by_hand.clone());
            let kept = self.voices.remove(&module.id).filter(|sung| Arc::ptr_eq(&sung.found, &found));
            let sung = match kept {
                Some(sung) if sung.made_with == made_with => sung,
                kept => {
                    let same = |sung: &Arc<SungAgain>| (sung.made_with.0, &sung.made_with.1) == (split, &module.cuts);
                    let notes = kept.filter(same).map(|sung| sung.notes.clone());
                    let notes = notes.unwrap_or_else(|| {
                        let cut = |cut: &NoteCut| {
                            let hop = (cut.at * found::HOPS).round() as usize;
                            if cut.join { found::Cut::Join(hop) } else { found::Cut::InTwo(hop) }
                        };
                        let cuts: Vec<_> = module.cuts.iter().map(cut).collect();
                        Arc::new(found.notes_cut(split, &cuts))
                    });
                    Arc::new(SungAgain::new(found, notes, made_with))
                }
            };
            voices.insert(module.id, sung);
        }
        self.voices = voices;
    }

    /// Reads the lines of the modules that sing with a voice bank, each for its bank, and reads
    /// from the bank the pieces that the lines need. A bank that is not there is left out: its
    /// module is handed no pieces and is silent.
    fn read_for_banks(&mut self, doc: &Document) {
        let mut banks = HashMap::new();
        for module in &doc.modules {
            let Ok(table) = find(&self.modules, &module.kind) else { continue };
            let Some(part) = bank_part(table) else { continue };
            let file = module.samples.first().and_then(Option::as_ref).map_or("", |named| named.file.as_str());
            let Ok(open) = crate::bank::open(file) else { continue };
            let voice = module.params.get(part.params.as_slice()[0] as usize).copied().unwrap_or(0.0).round() as usize;
            let voice = voice.min(open.bank.voices.len().saturating_sub(1));
            // A part with a second setting says what the words are written in.
            let language = part.params.as_slice().get(1).and_then(|param| module.params.get(*param as usize));
            let language = noot_sung::Language::of(language.copied().unwrap_or(0.0));
            let line = |slot: usize| {
                let text = module.text.get(slot).map_or("", String::as_str);
                let text = if text.trim().is_empty() { open.names.with_no_words(language) } else { text };
                let alone = module.by_note.contains(&slot);
                noot_sung::bank::read(text, &doc.said, &open.names, voice, alone, language)
            };
            let lines: Vec<noot_sung::bank::Sung> = (0..text_slots(table.parts.as_slice())).map(line).collect();
            let sung_with = |line: &noot_sung::bank::Sung| {
                line.pieces.iter().flat_map(|(pieces, _)| pieces.clone()).collect::<Vec<u32>>()
            };
            let groups: std::collections::BTreeSet<u32> = lines.iter().flat_map(sung_with).collect();
            // What it was handed before is kept for as long as its lines need the same pieces.
            let kept = self.banks.remove(&module.id).map(|(made, _)| made);
            let kept = kept.filter(|made| Arc::ptr_eq(&made.of, &open) && made.groups == groups);
            let made = kept.unwrap_or_else(|| Arc::new(open.made(&groups)));
            let numbers = |line: &noot_sung::bank::Sung| {
                (line.numbers(|group| made.number(group)).into_boxed_slice(), line.reading.before)
            };
            let rows = lines.iter().map(numbers).collect();
            banks.insert(module.id, (made, rows));
        }
        self.banks = banks;
    }

    /// Makes the engine play this document from now on. Whatever the two documents share
    /// carries on sounding; what is new fades in, what has gone fades out.
    ///
    /// `Ok(false)` means the audio thread has not yet taken the plan before this one: call
    /// again later. An error means the document cannot be played, and nothing has changed.
    pub fn update(&mut self, doc: &Document, sample: &dyn Fn(&str) -> Option<Arc<Sample>>) -> Result<bool, String> {
        self.collect();
        // The screen shows the notes of a voice, also while nothing takes the plans.
        self.find_voices(doc, sample);
        self.read_for_banks(doc);
        if self.plans.is_full() {
            return Ok(false);
        }
        // A module of a kind that is not there makes no sound, and the rest plays without it.
        let missing = doc.modules.iter().filter(|module| find(&self.modules, &module.kind).is_err());
        let missing: Vec<Id> = missing.map(|module| module.id).collect();
        let without;
        let doc = if missing.is_empty() {
            doc
        } else {
            let mut edit = Edit::new(doc);
            missing.into_iter().try_for_each(|id| edit.remove_module(id))?;
            without = edit.finish("").0;
            &without
        };
        // The stretches of the song that have a chord, and the chords themselves, each once.
        let harmony = doc.harmony();
        let mut chords: Vec<Harmony> = Vec::new();
        for (_, _, chord) in &harmony {
            if !chords.contains(chord) {
                chords.push(*chord);
            }
        }
        if doc.swing != self.swing || chords != self.chords {
            self.patterns.clear();
            self.swing = doc.swing;
            self.chords = chords.clone();
        }
        // The first of the modules that play a part passes what it is played on to each of
        // the others.
        let parts = parts(doc);
        let passes: Vec<(Id, Id)> =
            parts.iter().flat_map(|(_, players)| players[1..].iter().map(|other| (players[0], *other))).collect();
        let with_far_sides = with_far_sides(doc, &passes)?;
        let order = near(doc, with_far_sides.clone());
        let heard = heard(doc);
        let solo: HashSet<Id> = doc.soloed().collect();

        // The sample of a module that plays tables is cut into shapes here, on this thread,
        // with the copies of the table for high notes. A table is kept from one plan to the
        // next for as long as it is used and its sample is the same.
        let mut tables = HashMap::new();
        for module in &doc.modules {
            if !plays_tables(find(&self.modules, &module.kind)?) {
                continue;
            }
            for wanted in module.samples.iter().flatten() {
                let Some(from) = sample(&wanted.hash) else { continue };
                let kept = self.tables.remove(&wanted.hash).filter(|(was, _)| Arc::ptr_eq(was, &from));
                let made = kept.unwrap_or_else(|| (from.clone(), Arc::new(table_of(&from))));
                tables.insert(wanted.hash.clone(), made);
            }
        }
        self.tables = tables;

        // The long file of a module that plays one is opened here, and the disk reader starts
        // to read it. It stays open from one plan to the next for as long as the module has
        // it. A file that cannot be opened is not played: the program says so where it is
        // loaded.
        let mut files = HashMap::new();
        for module in &doc.modules {
            let wanted = module.samples.first().and_then(Option::as_ref).filter(|wanted| !wanted.file.is_empty());
            let Some(wanted) = wanted.filter(|_| find(&self.modules, &module.kind).is_ok_and(plays_files)) else {
                continue;
            };
            let slot = (wanted.file.clone(), wanted.hash.clone());
            let kept = self.files.remove(&module.id).filter(|(was, _)| *was == slot).map(|(_, stream)| stream);
            let open = || self.disk.open(std::path::Path::new(&wanted.file), self.rate).ok();
            if let Some(stream) = kept.or_else(open) {
                files.insert(module.id, (slot, stream));
            }
        }
        self.files = files;

        let mut cells = HashMap::new();
        for module in &doc.modules {
            let table = find(&self.modules, &module.kind)?;
            let state = module.state.as_ref().map(|state| &state.hash);
            let taken_up = self.states.get(&module.id);
            let cell = match self.cells.get(&module.id) {
                // A plugin that is to be as it was before it had a state starts afresh.
                Some(cell) if std::ptr::eq(cell.table, table) && (state.is_some() || taken_up.is_none()) => {
                    cell.clone()
                }
                _ => {
                    self.states.remove(&module.id);
                    let kept = state.and_then(|hash| Some((hash, sample(hash)?)));
                    let bytes = kept.as_ref().map(|(_, kept)| &kept.state[..]);
                    let cell = Arc::new(Cell::new(table, self.rate, gain_of(module.volume), bytes)?);
                    if let Some((hash, _)) = kept {
                        self.states.insert(module.id, hash.clone());
                    }
                    cell
                }
            };
            // The state may still be on its way from the disk.
            let other = state.filter(|state| self.states.get(&module.id) != Some(state));
            if let Some((hash, kept)) = other.and_then(|hash| Some((hash, sample(hash)?))) {
                unsafe { cell.handle.load(&kept.state) };
                self.states.insert(module.id, hash.clone());
            }
            cells.insert(module.id, cell);
        }
        self.states.retain(|id, _| cells.contains_key(id));

        let mut levels = HashMap::new();
        let mut level = |key: Key, late: u32, channels: usize| {
            let (Key::Link(_, held) | Key::Past(.., held) | Key::Card(_, held)) = key;
            let new = || Arc::new(LinkCell::new(held as usize, late as usize, channels));
            let cell = self.levels.get(&key).cloned().unwrap_or_else(new);
            levels.insert(key, cell.clone());
            cell
        };
        // How many frames late the output of each module is, by the latest way into it. What
        // an effects loop sends out is as late as what came into it, and that time is kept
        // apart: its output waits for what comes back, and is later.
        let (mut late, mut sent): (HashMap<Id, u32>, HashMap<Id, u32>) = Default::default();
        for (side, _) in with_far_sides {
            let (module, far) = (&doc.modules[side % doc.modules.len()], side >= doc.modules.len());
            let ways_in = doc.links.iter().filter(|l| l.kind == LinkKind::Audio && l.to == module.id);
            let times = ways_in.filter(|l| comes_back(doc, l) == far).filter_map(|l| match is_sent(doc, l) {
                true => sent.get(&l.from),
                false => late.get(&l.from),
            });
            let arrives = times.max().copied().unwrap_or(0);
            let latency = cells[&module.id].latency;
            match (module.kind == LOOP, far) {
                (true, false) => _ = sent.insert(module.id, arrives),
                (true, true) => _ = late.insert(module.id, arrives.max(sent[&module.id]) + latency),
                (false, false) => _ = late.insert(module.id, arrives + latency),
                (false, true) => {}
            }
        }
        // When the sound that a link carries left the module it comes from.
        let time = |link: &noot_doc::Link| {
            let time = if is_sent(doc, link) { sent.get(&link.from) } else { late.get(&link.from) };
            time.copied().unwrap_or(0)
        };
        let mut outside: HashSet<Id> = HashSet::new();
        let (mut nodes, mut links, mut keys, mut patterns) = (Vec::new(), Vec::new(), Vec::new(), HashMap::new());
        // A pattern that has not changed since the last plan is not worked out again.
        let mut compiled = |id: Id| {
            let pattern = doc.pattern(id)?;
            let compiled = match self.patterns.get(&id).or(patterns.get(&id)) {
                Some((from, events)) if Arc::ptr_eq(from, pattern) => events.clone(),
                _ => Arc::new(events(pattern, doc.swing, &chords)?),
            };
            patterns.insert(id, (pattern.clone(), compiled.clone()));
            Some(compiled)
        };
        for &(i, _) in &order {
            let module = &doc.modules[i];
            let cell = &cells[&module.id];
            let d = cell.table.descriptor;
            let start = links.len();
            let incoming = || doc.links.iter().filter(|l| l.kind == LinkKind::Audio && l.to == module.id);
            // The latest way in sets the time. Every other way in is held back to it.
            let hears = incoming().filter(|l| l.to_port == 0 && !l.muted).any(|l| outside.contains(&l.from));
            // What goes out is kept as it is heard, whatever it is made of.
            if module.kind == IN || (hears && module.kind != LOOPER && module.kind != OUT) {
                outside.insert(module.id);
            }
            // An effects loop takes in what comes back apart from the rest: that is the sound
            // of the chunk before, lined up with what the module holds back itself.
            let arrives = match sent.get(&module.id) {
                Some(arrives) => *arrives,
                None => late[&module.id] - cell.latency,
            };
            let returns = late[&module.id] - cell.latency;
            // How long the sound of a way in is held back, and whether it comes back to a loop.
            let held = |from: &noot_doc::Link, to: &noot_doc::Link| match comes_back(doc, to) {
                true => (MAX_CHUNK as u32 + returns - time(from), true),
                false => (arrives - time(from), false),
            };
            for link in incoming() {
                let from = cells
                    .get(&link.from)
                    .ok_or(format!("a link comes from a module that is not there ({})", link.from))?;
                let out = from
                    .table
                    .descriptor
                    .outputs
                    .as_slice()
                    .get(link.from_port)
                    .ok_or("a link leaves an output that is not there")?;
                let input = d.inputs.as_slice().get(link.to_port).ok_or("a link goes to an input that is not there")?;
                if out.channels != input.channels {
                    return Err(format!("a link joins {} channels to {}", out.channels, input.channels));
                }
                let (held, back) = held(link, link);
                links.push(Link {
                    from: from.outputs[link.from_port],
                    to: cell.inputs[link.to_port] as *mut f32,
                    channels: out.channels as usize,
                    gain: if heard.contains(&link.id) && !link.muted && !passed_by(doc, link) {
                        way(doc, link.from, Some(link.to), Some(link))
                    } else {
                        Level::NONE
                    },
                    stages: Stages::new(link.gate, link.dynamics, self.rate as f32),
                    cell: level(Key::Link(link.id, held), time(link) + held, out.channels as usize),
                    back,
                });
                keys.push(Key::Link(link.id, held));
            }
            for (into, out) in past(doc, module.id) {
                let (from, (held, back)) = (&cells[&into.from], held(into, out));
                let port = from.table.descriptor.outputs.as_slice().get(into.from_port);
                let channels = port.map_or(0, |port| port.channels);
                let input = d.inputs.as_slice().get(out.to_port);
                if channels == 0 || input.is_none_or(|input| input.channels != channels) {
                    continue;
                }
                let heard = heard.contains(&into.id) && heard.contains(&out.id);
                let ways = [into, out].map(|l| way(doc, l.from, Some(l.to), Some(l)));
                links.push(Link {
                    from: from.outputs[into.from_port],
                    to: cell.inputs[out.to_port] as *mut f32,
                    channels: channels as usize,
                    gain: if heard { ways[0].then(ways[1]) } else { Level::NONE },
                    stages: Stages::new(into.gate, into.dynamics, self.rate as f32),
                    cell: level(Key::Past(into.id, out.id, held), time(into) + held, channels as usize),
                    back,
                });
                keys.push(Key::Past(into.id, out.id, held));
            }

            let tabled = plays_tables(cell.table);
            let sample = |hash: &str| match tabled {
                true => self.tables.get(hash).map(|(_, table)| table.clone()),
                false => sample(hash),
            };
            let kept: Vec<Arc<Sample>> = module.samples.iter().flatten().filter_map(|s| sample(&s.hash)).collect();
            let mut samples = vec![RawSample::EMPTY; d.sample_slots as usize];
            let mut loops = vec![RawLoop::default(); d.sample_slots as usize];
            for ((slot, looped), wanted) in samples.iter_mut().zip(&mut loops).zip(&module.samples) {
                if let Some(s) = wanted.as_ref().and_then(|s| sample(&s.hash)).filter(|s| s.frames() > 0) {
                    *slot = RawSample {
                        data: s.data.as_ptr(),
                        frames: s.frames() as u32,
                        channels: s.channels,
                        rate: s.rate,
                    };
                }
                if let Some((start, end)) = wanted.as_ref().and_then(|s| s.loop_points) {
                    // A loop that goes back and forth is sent with its ends in the other order.
                    let back = wanted.as_ref().is_some_and(|s| s.back_and_forth);
                    *looped = if back { RawLoop { start: end, end: start } } else { RawLoop { start, end } };
                }
            }
            // A module that sings with a voice bank has the pieces of the bank in its first slot.
            let bank = self.banks.get(&module.id);
            if let Some(((made, _), slot)) =
                bank.zip(samples.first_mut()).filter(|((made, _), _)| made.sample.frames() > 0)
            {
                *slot = RawSample {
                    data: made.sample.data.as_ptr(),
                    frames: made.sample.frames() as u32,
                    channels: 1,
                    rate: made.sample.rate,
                };
            }
            let cut_at =
                |wanted: &Option<noot_doc::SampleRef>| wanted.as_ref().map_or(Vec::new(), |s| s.slices.clone());
            let starts: Box<[Box<[u32]>]> = module.samples.iter().map(|wanted| cut_at(wanted).into()).collect();
            let mut slices = vec![RawSlices::NONE; d.sample_slots as usize];
            for (slot, starts) in slices.iter_mut().zip(&starts) {
                *slot = RawSlices { starts: starts.as_ptr(), count: starts.len() as u32 };
            }
            let zoned = |wanted: &Option<noot_doc::SampleRef>| wanted.as_ref().map_or(Vec::new(), |s| s.zones.clone());
            let numbers: Box<[Box<[f64]>]> = module.samples.iter().map(|wanted| zoned(wanted).into()).collect();
            let mut zones = vec![RawZones::NONE; d.sample_slots as usize];
            for (slot, numbers) in zones.iter_mut().zip(&numbers) {
                *slot = RawZones { numbers: numbers.as_ptr(), count: (numbers.len() / zone::FIELDS) as u32 };
            }
            // The line of words in each text slot is read here, on this thread, and the
            // module is handed the notes to sing.
            let read = |slot: usize| {
                let line = noot_sung::read(module.text.get(slot).map_or("", String::as_str), &doc.said);
                (line.numbers().into_boxed_slice(), line.before)
            };
            // The lines of a module that sings with a voice bank were read for the bank.
            let lines = match bank {
                Some((_, lines)) => lines.clone(),
                None => (0..text_slots(cell.table.parts.as_slice())).map(read).collect(),
            };
            let (sung, befores): (Vec<Box<[f64]>>, Vec<usize>) = lines.into_iter().unzip();
            let mut text = vec![RawSung::NONE; sung.len()];
            for (slot, (numbers, before)) in text.iter_mut().zip(sung.iter().zip(&befores)) {
                let count = (numbers.len() / noot_module_api::sung::FIELDS) as u32;
                *slot = RawSung { numbers: numbers.as_ptr(), count, before: *before as u32 };
            }
            // The patterns of a part are played to the first of the modules that play it.
            let part = parts.iter().find(|(_, players)| players[0] == module.id).map(|(part, _)| *part);
            let pattern = part.and_then(|part| doc.looped(part)).and_then(&mut compiled);
            let lane = doc.lanes.iter().find(|lane| Some(lane.module) == part);
            let blocks = lane.map_or(Vec::new(), |lane| song_blocks(doc, lane, &mut compiled)).into();
            let passes =
                d.inputs.as_slice().first().map(|p| p.channels) == d.outputs.as_slice().first().map(|p| p.channels);
            // The control links that are heard, by the parameter they move.
            let mut moved: BTreeMap<usize, Vec<ControlLink>> = BTreeMap::new();
            for link in doc.links.iter().filter(|l| l.kind == LinkKind::Control && l.to == module.id) {
                let from = cells
                    .get(&link.from)
                    .ok_or(format!("a link comes from a module that is not there ({})", link.from))?;
                let outputs = from.table.descriptor.outputs.as_slice();
                outputs
                    .get(link.from_port)
                    .filter(|port| port.channels > 0)
                    .ok_or("a link leaves an output that is not there")?;
                let param =
                    d.params.as_slice().get(link.to_port).ok_or("a link goes to a setting that is not there")?;
                if !heard.contains(&link.id) || link.muted {
                    continue;
                }
                let whole = Control { min: param.min, max: param.max, multiplier: 1.0, curve: Curve::Linear };
                let control = link.control.unwrap_or(whole);
                moved.entry(link.to_port).or_default().push(ControlLink {
                    from: from.outputs[link.from_port],
                    low: to_knob(param, control.min),
                    high: to_knob(param, control.max),
                    multiplier: control.multiplier,
                    curve: control.curve,
                });
            }
            let params = d.params.as_slice().iter().enumerate();
            nodes.push(Node {
                id: module.id,
                cell: cell.clone(),
                links: start..links.len(),
                params: params
                    .map(|(i, p)| module.params.get(i).copied().unwrap_or(p.default).clamp(p.min, p.max))
                    .collect(),
                moved: moved.into_iter().map(|(param, links)| Moved { param, links: links.into() }).collect(),
                saved: saved_of(cell.table, module),
                beats: module
                    .beats
                    .iter()
                    .filter_map(|(param, beats)| {
                        let p = d.params.as_slice().get(*param)?;
                        Some(InBeats { param: *param, beats: *beats, range: (p.min, p.max) })
                    })
                    .collect(),
                samples: samples.into(),
                loops: loops.into(),
                slices: slices.into(),
                _slices: starts,
                zones: zones.into(),
                _zones: numbers,
                by_note: (0..sung.len()).map(|slot| module.by_note.contains(&slot)).collect(),
                text: text.into(),
                _text: sung.into(),
                sings: module.sings.iter().map(|slot| *slot as u32).collect(),
                _samples: kept.into(),
                file: self.files.get(&module.id).map(|(_, stream)| stream.clone()),
                voice: self.voices.get(&module.id).map(|sung| (sung.raw(), sung.clone())),
                pieces: bank.map(|(made, _)| (made.raw(), made.clone())),
                placed: voice_part(cell.table).is_some(),
                pattern,
                blocks,
                bypass: module.bypass && passes && !d.inputs.as_slice().is_empty(),
                gain: gain_of(module.volume),
                sides: sides(module.pan),
                notes_to: Box::new([]),
                part: doc.part_of(module.id),
                leads: part.is_some(),
                with: Box::new([]),
                sends: sends(cell.table) && !module.bypass,
                takes_notes: false,
                midi_out: module.kind == crate::MIDI_OUT,
                hears,
                behind: returns - arrives,
                linked: incoming().fold(0, |bits, link| bits | 1 << link.to_port),
            });
        }
        // Each output module is heard through a link of its own to the sound card. They are
        // lined up with each other there in the same way.
        let outputs = || doc.modules.iter().filter(|module| module.kind == OUT);
        let made_up = outputs().map(|module| late[&module.id]).max().unwrap_or(0);
        for &(i, _) in &order {
            let module = &doc.modules[i];
            if module.kind == OUT {
                let key = Key::Card(module.id, made_up - late[&module.id]);
                links.push(Link {
                    from: cells[&module.id].outputs[0],
                    to: self.main.ptr,
                    channels: CHANNELS,
                    gain: if !module.mute
                        && (solo.is_empty()
                            || solo.contains(&module.id)
                            || heard.iter().any(|l| doc.link(*l).unwrap().to == module.id))
                    {
                        // Nothing is mixed into it but what it puts out itself, so its pans
                        // are added as those of a module with nothing before it.
                        way(doc, module.id, None, None)
                    } else {
                        Level::NONE
                    },
                    stages: Stages::new(None, None, self.rate as f32),
                    cell: level(key, made_up, CHANNELS),
                    back: false,
                });
                keys.push(key);
            }
        }

        let mut level_ranges: Vec<std::ops::Range<usize>> = Vec::new();
        for (n, &(_, level)) in order.iter().enumerate() {
            match level_ranges.get_mut(level) {
                Some(range) => *range = range.start..n + 1,
                None => level_ranges.push(n..n + 1),
            }
        }
        // The lanes of the views of the controller editor: what is recorded there moves controllers.
        let of_views = doc.lanes.iter().filter(|lane| doc.desk(lane.module).is_some());
        let views = of_views.flat_map(|lane| song_blocks(doc, lane, &mut compiled)).collect();
        let node_of = |track: &Arc<noot_doc::Automation>| nodes.iter().position(|node| node.id == track.module);
        let automation =
            doc.automation.iter().filter_map(|track| Some((node_of(track)?, track.line.clone()))).collect();
        // For each letter, the value of each setting that it moves, for each value of a cell.
        let lettered = |letter: char| {
            let moved = |assignment: &noot_doc::Assignment| {
                let node = nodes.iter().position(|node| node.id == assignment.target.module)?;
                let param = nodes[node].cell.table.descriptor.params.as_slice().get(assignment.target.param)?;
                let values = (0..=u8::MAX).map(|cell| crate::letter_value(param, &assignment.how, cell)).collect();
                Some(LetterMove { node, param: assignment.target.param, values })
            };
            let moves = doc.letters.get(&letter).into_iter().flat_map(|letter| &letter.moves).filter_map(moved);
            Lettered { order: doc.owners_of(letter).into(), moves: moves.collect() }
        };
        let letters = noot_doc::LETTERS.map(lettered).collect();
        let mut lanes: BTreeMap<Id, Vec<launcher::Clip>> = BTreeMap::new();
        for scene in &doc.launcher.scenes {
            for (part, slot) in &scene.slots {
                let Some(pattern) = doc.pattern(slot.pattern) else { continue };
                let original = pattern.base.unwrap_or(pattern.id);
                let mut turns: Vec<(u32, Id)> = doc.variations(original).map(|v| (v.number, v.id)).collect();
                turns.sort();
                let all = std::iter::once(original).chain(turns.into_iter().map(|(_, id)| id));
                let turns: Box<[_]> = all.filter_map(|id| Some((id, compiled(id)?))).collect();
                let Some(first) = turns.iter().position(|(id, _)| *id == pattern.id) else { continue };
                let clip = launcher::Clip { scene: scene.id, turns, first, follow: slot.follow };
                lanes.entry(*part).or_default().push(clip);
            }
        }
        let launcher = lanes.into_iter().map(|(part, clips)| launcher::Lane { part, clips: clips.into() }).collect();
        let fade = self.links.iter().enumerate().filter(|(_, key)| !keys.contains(key)).map(|(i, _)| i).collect();
        let mut controls = HashMap::new();
        let worked = |controller: &noot_doc::Controller| {
            let new = || Arc::new(ControlCell::new(controller.kind.place().unwrap_or_default()));
            let cell = self.controls.get(&controller.id).cloned().unwrap_or_else(new);
            controls.insert(controller.id, cell.clone());
            Worked { id: controller.id, kind: controller.kind.clone(), cell }
        };
        let cells_of_learned = &mut self.learned;
        let learned =
            |link: &MidiLink| Learned { link: *link, cell: cells_of_learned.entry(link.target).or_default().clone() };
        // A note link that is not muted has its far end played what its near end is played.
        // The first of the modules that play one part has the others played its notes.
        let note_links = doc.links.iter().filter(|link| link.kind == LinkKind::Note && !link.muted);
        let note_links = note_links.map(|link| (link.from, link.to, true));
        for (from, to, link) in note_links.chain(passes.iter().map(|(from, to)| (*from, *to, false))) {
            let at = |id: Id| nodes.iter().position(|node| node.id == id);
            if let (Some(from), Some(to)) = (at(from), at(to))
                && from < to
            {
                let node = &mut nodes[from];
                let list = if link { &mut node.notes_to } else { &mut node.with };
                *list = list.iter().copied().chain([to]).collect();
                nodes[to].takes_notes = true;
            }
        }
        let back = links.iter().enumerate().filter(|(_, link)| link.back).map(|(at, _)| at).collect();
        let plan = Plan {
            nodes: nodes.into(),
            levels: level_ranges.into(),
            links: links.into(),
            tempo: doc.tempo,
            tempos: doc.changes.iter().filter_map(|change| Some((change.tick, tempo_of(change)?))).collect(),
            scales: std::iter::once((0, doc.key))
                .chain(doc.key_changes.iter().map(|change| (change.tick, Some(change.key))))
                .map(|(tick, key)| (tick, notes_of(key)))
                .collect(),
            bars: std::iter::once((0, doc.time_signature.0, doc.time_signature.1))
                .chain(doc.changes.iter().filter_map(|change| match change.to {
                    ChangeTo::Signature(beats, unit) => Some((change.tick, beats, unit)),
                    ChangeTo::Tempo(_) => None,
                }))
                .collect(),
            song_end: doc.song_end(),
            chords: (harmony.iter())
                .map(|(start, end, chord)| (*start, *end, chords.iter().position(|c| c == chord).unwrap_or(0)))
                .collect(),
            loop_region: doc.loop_region,
            controls: doc.desks.iter().flat_map(|desk| &desk.controllers).map(worked).collect(),
            learned: doc.midi.iter().map(learned).collect(),
            views,
            automation,
            letters,
            launcher,
            fade,
            back,
        };
        self.controls = controls;
        self.outside = outside;
        self.plans.push(Box::new(plan)).expect("there was room for a plan a moment ago");
        (self.cells, self.levels, self.links, self.patterns) = (cells, levels, keys, patterns);
        self.made_up = made_up;
        Ok(true)
    }

    /// Frees the plans the audio thread has finished with.
    pub fn collect(&mut self) {
        while self.retired.pop().is_ok() {}
    }

    /// The notes played by hand since this was last asked, each with where the song was.
    pub fn played(&mut self) -> Vec<crate::Played> {
        std::iter::from_fn(|| self.played.pop().ok()).collect()
    }

    /// Each module plays its own pattern round and round, from this tick. From before 0,
    /// nothing of them plays until 0.
    pub fn play(&mut self, from: Tick) {
        let _ = self.commands.push(Command::Play { from, song: false, count: None });
    }

    /// As `play`, from a tick before 0, with a tone on each beat until the patterns start:
    /// `signature` is the beats in a bar and the note that gets a beat.
    pub fn play_counted(&mut self, from: Tick, signature: (u32, u32)) {
        let _ = self.commands.push(Command::Play { from, song: false, count: Some(signature) });
    }

    /// Plays the song from this tick, to its end.
    pub fn play_song(&mut self, from: Tick) {
        let _ = self.commands.push(Command::Play { from, song: true, count: None });
    }

    pub fn stop(&mut self) {
        let _ = self.commands.push(Command::Stop);
    }

    /// With `on`, the song plays on past its end: it is being recorded into. Without, it
    /// stops at its end, as it does when it is only played.
    pub fn play_on(&mut self, on: bool) {
        let _ = self.commands.push(Command::PlayOn(on));
    }

    /// The song plays from this tick with every lane silent, until something is launched.
    pub fn play_launcher(&mut self, from: Tick) {
        let _ = self.commands.push(Command::PlayLauncher(from));
    }

    /// Starts the slot of a scene in the lane of a part, or stops the lane, at the first place
    /// that `timing` allows. Only while the launcher plays.
    pub fn launch(&mut self, part: Id, scene: Option<Id>, timing: noot_doc::Timing) {
        let _ = self.commands.push(Command::Launch { part, scene, timing });
    }

    /// Plays the slots of a scene at once, or stops them, whether the song plays or not. For
    /// the engine of the headphones: see `Engine::follow`.
    pub fn listen(&mut self, scene: Option<Id>) {
        let _ = self.commands.push(Command::Listen(scene));
    }

    /// What the lanes of the launcher have started and stopped since this was last asked, and
    /// what they will.
    pub fn launched(&mut self) -> Vec<crate::Launched> {
        std::iter::from_fn(|| self.launched.pop().ok()).collect()
    }

    /// The fill button is held, or let go: cells with the condition FIL play while it is.
    pub fn set_fill(&mut self, fill: bool) {
        let _ = self.commands.push(Command::Fill(fill));
    }

    /// The next project is another one: none of its modules is taken over from this one, even
    /// where the numbers are the same.
    pub fn forget(&mut self) {
        self.cells.clear();
        self.states.clear();
    }

    /// The kinds of module that a document may use from now on.
    pub fn set_modules(&mut self, modules: Vec<&'static ModuleTable>) {
        self.modules = modules;
    }

    /// The instance that plays a module. It stays at least until `collect` is called again.
    pub fn instance(&self, module: Id) -> Option<Handle> {
        self.cells.get(&module).map(|cell| cell.handle)
    }

    /// Says that a plugin is as the project will keep it under this hash: it is not handed
    /// its own state back.
    pub fn is_kept_as(&mut self, module: Id, hash: &str) {
        self.states.insert(module, hash.into());
    }

    /// Has the next plan start a module afresh.
    pub fn renew(&mut self, module: Id) {
        self.cells.remove(&module);
        self.states.remove(&module);
    }

    /// With `even`, a note played by hand that says when it was played is heard exactly one
    /// block after that. Without, every note is heard at the start of the next block: sooner,
    /// and not as evenly.
    pub fn set_even(&mut self, even: bool) {
        let _ = self.commands.push(Command::Even(even));
    }

    /// With soft takeover on, a control of MIDI hardware that is not where its value is moves
    /// nothing until it has caught up with it. Off, the value jumps to the control.
    pub fn set_soft_takeover(&mut self, on: bool) {
        let _ = self.commands.push(Command::SoftTakeover(on));
    }

    /// Plays everything this much faster or slower from now on: 1 is the tempo as it is.
    pub fn nudge_tempo(&mut self, by: f64) {
        let _ = self.commands.push(Command::Nudge(by));
    }

    /// An outside clock (`LiveIn::clocks`) starts and stops this, and sets the tempo, or no more.
    pub fn follow_clock(&mut self, follows: Option<crate::Follows>) {
        let _ = self.commands.push(Command::FollowClock(follows));
    }

    /// The MIDI outputs are sent a clock while something plays, or no more.
    pub fn send_clock(&mut self, on: bool) {
        let _ = self.commands.push(Command::SendClock(on));
    }

    /// How many frames after it was played a sound comes in from the sound card.
    pub fn set_late(&mut self, frames: u32) {
        self.late = frames;
        let _ = self.commands.push(Command::Late(frames));
    }

    /// How many frames late a recording of this is: the sound that has come in from the sound
    /// card is, and any other is not.
    pub fn late(&self, from: RecordFrom) -> u32 {
        match from {
            RecordFrom::Module(id) if !self.outside.contains(&id) => 0,
            _ => self.late,
        }
    }

    /// Records this from the next block on, or ends the recording. See `recorded`.
    pub fn record(&mut self, from: Option<RecordFrom>) {
        let _ = self.commands.push(Command::Record(from));
    }

    /// Adds what was recorded since this was last asked to `sound`, left and right samples in
    /// turn, and what the song did meanwhile to `marks`.
    pub fn recorded(&mut self, sound: &mut Vec<f32>, marks: &mut Vec<Mark>) {
        self.recorded.take(sound, marks);
    }

    /// Asks a module for one of the sounds it holds. `held` has the answer, later.
    pub fn ask(&mut self, module: Id, slot: usize) {
        self.recorded.asked.push_back((module, slot));
        if self.recorded.asked.len() == 1 {
            let _ = self.commands.push(Command::Ask { module, slot: slot as u32 });
        }
    }

    /// The next of the sounds that modules were asked for, once it is here. Its sound is
    /// empty where the module has none.
    pub fn held(&mut self) -> Option<Held> {
        let held = self.recorded.held()?;
        if let Some(&(module, slot)) = self.recorded.asked.front() {
            let _ = self.commands.push(Command::Ask { module, slot: slot as u32 });
        }
        Some(held)
    }

    /// Plays one short click at once.
    pub fn click(&mut self) {
        let _ = self.commands.push(Command::Click);
    }

    /// Stops every note that sounds, here and on the MIDI hardware. The song plays on.
    pub fn panic(&mut self) {
        let _ = self.commands.push(Command::Panic);
    }

    /// Switches the metronome on or off. It sounds on every beat while the song or the
    /// patterns play. The song has time signatures of its own; `signature` (the beats in a
    /// bar, and the note that gets a beat) is what it counts while the patterns play.
    pub fn set_metronome(&mut self, signature: Option<(u32, u32)>) {
        let _ = self.commands.push(Command::Metronome(signature));
    }

    /// Lets these frames of a sample be heard, past the graph, in place of any sample that was
    /// being heard this way. With `on_the_beat` it waits for the next beat of a song that is
    /// playing.
    pub fn preview(&mut self, sample: Arc<Sample>, frames: Range<usize>, on_the_beat: bool) {
        self.send_preview(sample, frames, on_the_beat, 1.0, None);
    }

    /// Lets a sample be heard as a note, in place of any sample that was being heard past
    /// the graph. It plays `speed` times as fast as it was recorded: 2 is an octave up. With
    /// `round`, it plays up to the end of that part and goes round it until the preview is
    /// stopped: from the first frame up to, not including, the second, and back and forth
    /// with `true`.
    pub fn preview_note(&mut self, sample: Arc<Sample>, speed: f64, round: Option<(usize, usize, bool)>) {
        let frames = 0..sample.frames();
        self.send_preview(sample, frames, false, speed, round);
    }

    fn send_preview(
        &mut self,
        sample: Arc<Sample>,
        frames: Range<usize>,
        on_the_beat: bool,
        speed: f64,
        round: Option<(usize, usize, bool)>,
    ) {
        let taken = self.telemetry.preview.load(Relaxed);
        self.previewed.retain(|(serial, _)| *serial >= taken);
        let serial = self.previewed.last().map_or(taken, |(serial, _)| *serial) + 1;
        let next = Preview { sample: sample.clone(), frames: frames.clone(), on_the_beat, serial, speed, round };
        if self.previews.push(Some(next)).is_ok() {
            self.previewed.push((serial, sample));
            self.preview_from = frames.start;
        }
    }

    /// Fades the preview away.
    pub fn stop_preview(&mut self) {
        let _ = self.previews.push(None);
    }

    /// The frame of its sample that the preview has got to, while there is one.
    pub fn previewing(&self) -> Option<usize> {
        let sent = self.previewed.last().map(|(serial, _)| *serial)?;
        if self.telemetry.preview.load(Relaxed) != sent {
            // On its way to the audio thread.
            return Some(self.preview_from);
        }
        usize::try_from(self.telemetry.preview_at.load(Relaxed)).ok()
    }

    /// Has the audio thread take a controller to a place, to be there in this many frames.
    /// A scene takes the controllers it has places for, in its own time.
    pub fn move_controller(&mut self, id: Id, at: [f32; 2], frames: u32) {
        let _ = self.commands.push(Command::Control { id, at, frames });
    }

    /// The user has taken hold of a controller and put it somewhere: the audio thread lets
    /// go of it, and has what it sets as it is there, at once.
    pub fn take_controller(&mut self, id: Id, at: [f32; 2]) {
        let _ = self.commands.push(Command::Take { id, at });
    }

    /// Gives a letter a value by hand, as a cell of its column does: `letter` is 0 for A.
    pub fn set_letter(&mut self, letter: usize, value: u8) {
        let _ = self.commands.push(Command::Letter { letter, value });
    }

    /// The owner of the pattern that has a letter now: `letter` is 0 for A. None while no
    /// pattern with a column of the letter plays.
    pub fn letter_owner(&self, letter: usize) -> Option<Id> {
        Some(self.telemetry.letter_owners.get(letter)?.load(Relaxed)).filter(|owner| *owner != 0)
    }

    /// The value of the cell of a letter that was played last since play started.
    pub fn letter_value(&self, letter: usize) -> Option<u8> {
        u8::try_from(self.telemetry.letter_values.get(letter)?.load(Relaxed)).ok()
    }

    /// Where the audio thread has a controller, while it is taking it somewhere.
    pub fn moving(&self, controller: Id) -> Option<[f32; 2]> {
        self.controls.get(&controller)?.moving()
    }

    /// What the hardware has done with the control that was learned for this: how many times
    /// it has been moved, and how far along its travel it is, from 0 to 1. None until it is
    /// moved.
    pub fn hardware(&self, target: MidiTarget) -> Option<(u32, f32)> {
        self.learned.get(&target)?.heard()
    }

    /// Where the control that was learned for this is, if it was moved and has yet to catch
    /// up with the value. Only with soft takeover on.
    pub fn hardware_waiting(&self, target: MidiTarget) -> Option<f32> {
        self.learned.get(&target)?.waiting()
    }

    /// Something other than its learned control has moved this: with soft takeover on, the
    /// control has to catch up with it again.
    pub fn let_go_of_hardware(&self, target: MidiTarget) {
        if let Some(learned) = self.learned.get(&target) {
            learned.let_go();
        }
    }

    /// Where a pattern of recorded moves has put a controller, until the user takes hold of
    /// it or it is put somewhere in the project.
    pub fn driven(&self, controller: Id) -> Option<[f32; 2]> {
        self.controls.get(&controller)?.driven()
    }

    /// Where the audio thread took a controller: once for each time it has arrived.
    pub fn landed(&self, controller: Id) -> Option<[f32; 2]> {
        self.controls.get(&controller)?.landed()
    }

    /// The recording that a module sings again, with the notes that were found in it.
    pub fn voice(&self, module: Id) -> Option<&Arc<SungAgain>> {
        self.voices.get(&module)
    }

    pub fn telemetry(&self) -> Arc<Telemetry> {
        self.telemetry.clone()
    }

    /// The loudest each side of a module's first output has been since this was last asked.
    /// 1.0 is full scale.
    pub fn peaks(&self, module: Id) -> [f32; 2] {
        let Some(cell) = self.cells.get(&module) else { return [0.0; 2] };
        [0, 1].map(|side| f32::from_bits(cell.peak[side].swap(0, Relaxed)))
    }

    /// What a module was given for a parameter in the last chunk: its base value, moved by
    /// its control links. None until the module has run.
    pub fn value(&self, module: Id, param: usize) -> Option<f32> {
        let value = f32::from_bits(self.cells.get(&module)?.values.get(param)?.load(Relaxed));
        (!value.is_nan()).then_some(value)
    }

    /// The long files that are being read ahead, for the thread that reads them, and for a
    /// test to read them by hand.
    pub fn read_ahead(&self) -> crate::disk::ReadAhead {
        self.disk.clone()
    }

    /// The most a meter of a module has read since this was last asked: the meter numbered
    /// `meter` among the parts of the module that read a value. For a table of wave shapes
    /// it is where the module is in the table now.
    pub fn read(&self, module: Id, meter: usize) -> f32 {
        let Some(cell) = self.cells.get(&module) else { return 0.0 };
        let Some(most) = cell.meters.get(meter) else { return 0.0 };
        let parts = cell.table.parts.as_slice().iter();
        let part = parts.flat_map(|part| std::iter::repeat_n(part.kind, part.readings())).nth(meter);
        let bits = match part.is_some_and(|kind| kind != part::METER) {
            true => most.load(Relaxed),
            false => most.swap(0, Relaxed),
        };
        f32::from_bits(bits)
    }

    /// The lowest and the highest the first output of a module has been since this was last
    /// asked, for a module whose wave is drawn. None if it has not run since.
    pub fn swing(&self, module: Id) -> Option<[f32; 2]> {
        let [lowest, highest] = self.cells.get(&module)?.swing.as_ref()?;
        let low = f32::from_bits(lowest.swap(f32::INFINITY.to_bits(), Relaxed));
        let high = f32::from_bits(highest.swap(f32::NEG_INFINITY.to_bits(), Relaxed));
        (low <= high).then_some([low, high])
    }

    /// Adds the sound of a module whose sound is drawn (`part::PICTURE`) to `sound`: the left
    /// and the right of each frame that left its first output after its first `since` frames,
    /// after the volume and with the pan of the module.
    /// No more than the last `SEEN_KEPT` frames are kept for it. The answer is how many
    /// frames have left the module in all: the `since` of the next call.
    pub fn seen(&self, module: Id, since: u64, sound: &mut Vec<[f32; 2]>) -> u64 {
        let Some(seen) = self.cells.get(&module).and_then(|cell| cell.seen.as_ref()) else { return 0 };
        let written = seen.written.load(Relaxed);
        // A module that was made again counts from 0 again.
        let since = if since > written { 0 } else { since };
        for frame in since.max(written.saturating_sub(crate::SEEN_KEPT as u64))..written {
            let kept = &seen.frames[frame as usize % crate::SEEN_KEPT];
            sound.push([0, 1].map(|side| f32::from_bits(kept[side].load(Relaxed))));
        }
        written
    }

    /// Adds what the sound card has been sent since this was last asked to `sound`: left and
    /// right samples in turn. No more than the last few seconds are kept for it.
    pub fn heard(&mut self, sound: &mut Vec<f32>) {
        let chunk = self.heard.read_chunk(self.heard.slots()).expect("no more than there is");
        let (first, second) = chunk.as_slices();
        sound.extend_from_slice(first);
        sound.extend_from_slice(second);
        chunk.commit_all();
    }

    /// The most of a chunk's time a module has taken since this was last asked, from 0 to 1.
    pub fn load(&self, module: Id) -> f32 {
        self.cells.get(&module).map_or(0.0, |cell| cell.load.swap(0, Relaxed) as f32 / 1e6)
    }

    /// True while the gate of a link is shut.
    pub fn shut(&self, link: Id) -> bool {
        let this = |key: &&Key| matches!(key, Key::Link(id, _) if *id == link);
        self.levels.keys().find(this).is_some_and(|key| self.levels[key].shut.load(Relaxed))
    }

    /// How many frames late the sound reaches the sound card, with every way there lined
    /// up: the lateness of the latest of them.
    pub fn made_up(&self) -> usize {
        self.made_up as usize
    }

    /// True for a module that was turned off because it failed.
    pub fn failed(&self, module: Id) -> bool {
        self.cells.get(&module).is_some_and(|cell| cell.failed.load(Relaxed))
    }
}
