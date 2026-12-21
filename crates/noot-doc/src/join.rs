//! Putting the parts of several modules together into one, with their tracks side by side.

use crate::{Document, Edit, Follow, Id, MOST_IN_ORDER, Pattern, Plays, Slot, Track};
use noot_core::Tick;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// The most rows that a pattern made of others can have.
const MOST_ROWS: u32 = 1024;

/// A pattern of each of the modules, in their order, to be played together. None where a module
/// has nothing to play.
type Together = Vec<Option<Id>>;

/// A stretch of the song in which no block starts or ends.
struct Stretch {
    start: Tick,
    length: Tick,
    together: Together,
    /// How far into its pattern each module is at the start.
    offsets: Vec<Tick>,
}

struct Join<'a> {
    e: &'a mut Edit,
    modules: &'a [Id],
    /// How many tracks each module gets: the most that any of its patterns uses.
    wide: Vec<usize>,
    into: Id,
    made: Vec<(Together, Id)>,
}

impl Edit {
    /// Makes one part of the patterns of these modules: the part of the group `into`, which has
    /// no patterns yet. The tracks of each module stay its own (`Track::player`), so it sounds
    /// as it did. What played together in the song, in pattern mode and in the scenes of the
    /// launcher becomes one pattern. Refused if that cannot be done without a change to what is
    /// heard, and then it says why.
    pub fn join_parts(&mut self, modules: &[Id], into: Id) -> Result<(), String> {
        let doc = self.doc().clone();
        let name = |id: Id| doc.module(id).map_or(String::new(), |module| module.name.clone());
        if doc.first_pattern(into).is_some() {
            return Err("the group has patterns of its own already".into());
        }
        if let Some(id) = modules.iter().find(|id| doc.part_of(**id) != Some(**id) || doc.players(**id).count() > 1) {
            return Err(format!("another module plays the same part as {}", name(*id)));
        }
        let of = |id: Id| doc.patterns.iter().filter(move |pattern| pattern.module == id);
        let used = |p: &Arc<Pattern>| p.tracks.iter().rposition(|t| !t.cells.is_empty()).map_or(1, |last| last + 1);
        let wide = modules.iter().map(|id| of(*id).map(used).max().unwrap_or(0)).collect();
        let stretches = stretches(&doc, modules)?;
        let mut join = Join { e: self, modules, wide, into, made: Vec::new() };

        for stretch in stretches {
            let pattern = join.pattern(stretch.together.clone())?;
            let offset = join.offset(pattern, &stretch)?;
            let block = join.e.add_block(pattern, stretch.start, stretch.length)?;
            join.e.change_block(block, |block| block.offset = offset)?;
        }
        let looped: Together = modules.iter().map(|id| doc.looped(*id)).collect();
        let looped = if looped.iter().any(Option::is_some) { Some(join.pattern(looped)?) } else { None };
        for scene in &doc.launcher.scenes {
            let slots: Vec<Option<Slot>> = modules.iter().map(|id| scene.slots.get(id).copied()).collect();
            let Some(first) = slots.iter().flatten().next() else { continue };
            if slots.iter().flatten().any(|slot| slot.follow != first.follow) {
                return Err(format!("in the scene {} they do not go on in the same way", scene.name));
            }
            let pattern = join.pattern(slots.iter().map(|slot| slot.map(|slot| slot.pattern)).collect())?;
            join.e.change_scene(scene.id, |scene| {
                modules.iter().for_each(|id| _ = scene.slots.remove(id));
                scene.slots.insert(into, Slot { pattern, follow: first.follow });
            })?;
        }
        // What is used nowhere is put together in the order it is listed.
        let used: BTreeSet<Id> =
            join.made.iter().flat_map(|(together, _)| together.iter().flatten().copied()).collect();
        let rest: Vec<Vec<Id>> =
            modules.iter().map(|id| of(*id).map(|p| p.id).filter(|id| !used.contains(id)).collect()).collect();
        for n in 0..rest.iter().map(Vec::len).max().unwrap_or(0) {
            join.pattern(rest.iter().map(|ids| ids.get(n).copied()).collect())?;
        }

        for pattern in modules.iter().flat_map(|id| of(*id)).filter(|pattern| pattern.base.is_none()) {
            self.remove_pattern(pattern.id)?;
        }
        for module in modules {
            self.set_plays(*module, Plays::Part(into))?;
        }
        self.set_looped(into, looped.or(self.doc().first_pattern(into)))
    }
}

/// The song of these modules, cut wherever a block of one of them starts or ends.
fn stretches(doc: &Document, modules: &[Id]) -> Result<Vec<Stretch>, String> {
    let blocks = |id: Id| doc.lanes.iter().filter(move |lane| lane.module == id).flat_map(|lane| &lane.blocks);
    let all = || modules.iter().flat_map(|id| blocks(*id));
    if all().any(|block| block.order != [0; MOST_IN_ORDER]) {
        return Err("a block plays the variations of its pattern in turn".into());
    }
    if all().any(|block| block.restart != 0) {
        return Err("a block starts its pattern again on the bar".into());
    }
    let cuts: BTreeSet<Tick> = all().flat_map(|block| [block.start, block.end()]).collect();
    let cuts: Vec<Tick> = cuts.into_iter().collect();
    let stretch = |ends: &[Tick]| {
        let (start, end) = (ends[0], ends[1]);
        let here: Vec<_> = modules.iter().map(|id| blocks(*id).find(|b| b.start <= start && b.end() >= end)).collect();
        let into = |block: &crate::Block| {
            let length = doc.pattern(block.pattern).map_or(1, |pattern| pattern.length().max(1));
            (block.offset + start - block.start).rem_euclid(length)
        };
        here.iter().any(Option::is_some).then(|| Stretch {
            start,
            length: end - start,
            together: here.iter().map(|block| block.map(|block| block.pattern)).collect(),
            offsets: here.iter().map(|block| block.map_or(0, into)).collect(),
        })
    };
    Ok(cuts.windows(2).filter_map(stretch).collect())
}

impl Join<'_> {
    /// How far into the pattern `made` of several the stretch starts: where each of them is as
    /// far into its own pattern as it was.
    fn offset(&self, made: Id, stretch: &Stretch) -> Result<Tick, String> {
        let doc = self.e.doc();
        let length = |id: Id| doc.pattern(id).map_or(1, |pattern| pattern.length().max(1));
        let each: Vec<(Tick, Tick)> = stretch
            .together
            .iter()
            .zip(&stretch.offsets)
            .filter_map(|(id, offset)| Some((length((*id)?), *offset)))
            .collect();
        let (step, first) = each[0];
        let mut at = (0..length(made) / step).map(|n| first + n * step);
        let fits = |at: &Tick| each.iter().all(|(length, offset)| at.rem_euclid(*length) == *offset);
        at.find(fits).ok_or("their patterns do not line up in the song".into())
    }

    /// The pattern in which these are played together. It is made the first time.
    fn pattern(&mut self, together: Together) -> Result<Id, String> {
        if let Some((_, id)) = self.made.iter().find(|(there, _)| *there == together) {
            return Ok(*id);
        }
        let doc = self.e.doc().clone();
        let patterns: Vec<Option<&Arc<Pattern>>> =
            together.iter().map(|id| id.and_then(|id| doc.pattern(id))).collect();
        let first = *patterns.iter().flatten().next().ok_or("there is nothing to put together")?;
        let names = patterns.iter().flatten().map(|p| doc.pattern(p.base.unwrap_or(p.id)).map_or("", |p| &p.name));
        let names: Vec<&str> = names.collect();
        let differs = |what: &str| Err(format!("{} do not have the same {what}", names.join(" and ")));
        let same = |other: &dyn Fn(&Pattern) -> bool| patterns.iter().flatten().all(|pattern| other(pattern));
        if !same(&|p| p.lines.is_empty()) {
            return Err("a pattern has lines drawn in it, which are for the settings of its own module".into());
        }
        if !same(&|p| p.swing == first.swing) {
            return differs("swing");
        }
        if !same(&|p| p.fit == first.fit) {
            return differs("fit to the beat");
        }
        // A pattern with no notes does not mind whether it follows the chords.
        let follows =
            |p: &Pattern| if p.tracks.iter().all(|t| t.cells.is_empty()) { None } else { Some(p.follow.clone()) };
        let follow: Vec<Follow> = patterns.iter().flatten().filter_map(|p| follows(p)).collect();
        if follow.iter().any(|one| *one != follow[0]) {
            return differs("way of following the chords");
        }

        let rows_per_beat = patterns.iter().flatten().map(|p| p.rows_per_beat.max(1)).fold(1, least_common);
        let mut scaled: Vec<Option<Pattern>> = Vec::new();
        for pattern in &patterns {
            let Some(pattern) = pattern else {
                scaled.push(None);
                continue;
            };
            if pattern.rows_per_beat != rows_per_beat {
                // A part of a row would be a part of a shorter row.
                let by_rows =
                    |t: &Arc<Track>| t.cells.values().any(|c| c.delay.is_some() || c.effects().next().is_some());
                let swings = pattern.swing.unwrap_or(doc.swing) > 0;
                if swings || pattern.tracks.iter().any(by_rows) {
                    return differs("number of rows per beat");
                }
            }
            scaled.push(Some(pattern.made_real().with_rows_per_beat(rows_per_beat).0));
        }
        let rows = scaled.iter().flatten().map(|p| p.rows.max(1)).fold(1, least_common);
        if rows > MOST_ROWS {
            return Err(format!("{}: {rows} rows are needed to line up", names.join(" and ")));
        }

        let (mut tracks, mut columns) = (Vec::new(), Vec::new());
        for ((pattern, module), wide) in scaled.iter().zip(self.modules).zip(&self.wide) {
            for n in 0..*wide {
                let track = pattern.as_ref().and_then(|p| Some((p.tracks.get(n)?, p.rows)));
                let cells = track.map_or(BTreeMap::new(), |(track, of)| again(&track.cells, of, rows));
                tracks.push(Arc::new(Track { cells, player: Some(*module) }));
            }
            for (column, of) in pattern.iter().flat_map(|p| p.columns.iter().map(|column| (column, p.rows))) {
                columns.push(crate::ParamColumn { cells: again(&column.cells, of, rows), ..column.clone() });
            }
        }
        let mut name = names.clone();
        name.dedup();
        let name = name.join(" + ");
        let taken = |name: &String| doc.patterns.iter().any(|p| p.module == self.into && p.name == *name);
        let numbered = (2..).map(|n| format!("{name} {n}"));
        let name = std::iter::once(name.clone()).chain(numbered).find(|name| !taken(name)).unwrap();
        let id = self.e.copy_pattern(first.id, &name)?;
        let (into, follow) = (self.into, follow.first().cloned().unwrap_or(first.follow.clone()));
        // As many effect columns as the part with the most of them.
        let more_effects = scaled.iter().flatten().map(|p| p.more_effects).max().unwrap_or(0);
        self.e.change_pattern(id, |pattern| {
            *pattern =
                Pattern { module: into, rows, rows_per_beat, tracks, columns, follow, more_effects, ..pattern.clone() }
        })?;
        self.made.push((together, id));
        Ok(id)
    }
}

/// Cells of a pattern of so many rows, again and again up to another number of rows.
fn again<T: Copy>(cells: &BTreeMap<u32, T>, of: u32, rows: u32) -> BTreeMap<u32, T> {
    let within = || cells.range(..of);
    (0..rows / of.max(1)).flat_map(|n| within().map(move |(row, cell)| (row + n * of, *cell))).collect()
}

fn least_common(a: u32, b: u32) -> u32 {
    let (mut high, mut low) = (a, b);
    while low > 0 {
        (high, low) = (low, high % low);
    }
    (a / high).saturating_mul(b)
}
