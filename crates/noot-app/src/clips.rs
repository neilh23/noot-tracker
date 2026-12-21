//! Clips in time with the song: how many beats each lasts, and a pattern that plays it.

use crate::pattern::MAX_ROWS;
use crate::{App, CLIP_PLAYER};
use noot_doc::{Cell, Id, Note, Plays, Track};
use noot_module_api::clip;

/// How long the clip in a slot is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClipLength {
    pub beats: f64,
    /// The user has said so. If not, it is worked out from the length of the clip.
    pub set: bool,
    /// The tempo it was recorded at, if it lasts that many beats.
    pub tempo: f64,
}

impl App {
    /// The clip in a slot of a clip player. None for an empty slot, and for any other module.
    pub fn clip(&self, module: Id, slot: usize) -> Option<ClipLength> {
        let player = self.doc.module(module).filter(|module| module.kind == CLIP_PLAYER)?;
        let sound = self.sample(module, slot)?;
        let points = player.samples[slot].as_ref()?.loop_points;
        let frames = points.map_or(sound.frames(), |(start, end)| (end - start) as usize);
        let seconds = frames as f64 / sound.rate;
        let set = player.params.get(clip::BEATS + slot).copied().filter(|beats| *beats > 0.0);
        let beats = set.map_or(clip::beats_of(seconds), f64::from);
        Some(ClipLength { beats, set: set.is_some(), tempo: beats * 60.0 / seconds })
    }

    /// Makes a pattern as long as the clip, with the note that plays it on its first row.
    pub(crate) fn pattern_of_clip(&mut self, module: Id, slot: usize) {
        let (Some(length), Some(player)) = (self.clip(module, slot), self.doc.module(module)) else { return };
        let name = &player.samples[slot].as_ref().unwrap().name;
        let name = name.rsplit_once('.').map_or(name.as_str(), |(name, _)| name).to_string();
        let note = Note::On(player.params[clip::FIRST_NOTE].round() as i32 + slot as i32);
        let rows = ((length.beats * 4.0).round() as u32).clamp(1, MAX_ROWS);
        let of = self.doc.part_of(module);
        let part = of.unwrap_or(module);
        let mut id = None;
        self.edit(&format!("Pattern of {name}"), |e| {
            if of.is_none() {
                e.set_plays(module, Plays::Own)?;
            }
            let pattern = *id.insert(e.add_pattern(part, &name, rows, 4, 1)?);
            e.change_pattern(pattern, |pattern| {
                pattern.tracks =
                    vec![Track { cells: [(0, Cell { note, ..Cell::default() })].into(), player: None }.into()];
            })?;
            e.set_looped(part, Some(pattern))
        });
        self.show_pattern(id);
    }
}
