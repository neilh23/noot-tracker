//! The song: what the timeline can do to blocks, the loop, markers, and time itself.

use crate::{Action, App, Selected};
use noot_core::{TICKS_PER_BEAT, Tick};
use noot_doc::{BlockDisplay, ChangeTo, Edit, Id, bar_ticks};

/// What a block shows when there is not the room to draw what was chosen clearly: the
/// display itself, or a simpler one, down to the name alone. `inside` is the room under the
/// name of the block, `row` how wide one row of its pattern is, both in points, and `sounds`
/// how many different notes the pattern plays.
pub fn display_that_fits(wanted: BlockDisplay, [wide, tall]: [f32; 2], row: f32, sounds: usize) -> BlockDisplay {
    use BlockDisplay::*;
    let fits = |display| match display {
        Name => true,
        Activity => tall >= 4.0 && wide >= 8.0,
        Rhythm => tall >= 8.0 && row >= 0.75,
        Contour => tall >= 12.0 && row >= 1.0,
        Roll => tall >= 16.0 && row >= 1.0,
        Hits => tall >= 4.0 * sounds as f32 && row >= 1.5,
    };
    let mut display = wanted;
    while !fits(display) {
        display = match display {
            Roll | Contour | Hits => Rhythm,
            Rhythm => Activity,
            _ => Name,
        };
    }
    display
}

/// What places in the song the pointer and the cursor keys go to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Snap {
    Bar,
    Beat,
    Off,
}

impl App {
    /// The place nearest to `tick` that the snap setting allows.
    pub fn snap(&self, tick: Tick) -> Tick {
        self.snap_to(tick, true)
    }

    /// The last place at or before `tick` that the snap setting allows.
    pub fn snap_before(&self, tick: Tick) -> Tick {
        self.snap_to(tick, false)
    }

    fn snap_to(&self, tick: Tick, nearest: bool) -> Tick {
        let tick = tick.max(0);
        let bar = self.doc.bar_at(tick);
        let unit = match self.view.snap {
            Snap::Bar => bar_ticks(bar.time_signature),
            Snap::Beat => TICKS_PER_BEAT * 4 / bar.time_signature.1 as Tick,
            Snap::Off => return tick,
        };
        let round = if nearest { unit / 2 } else { 0 };
        // A bar that a new time signature cuts short ends where the next one starts.
        bar.start + ((tick - bar.start + round) / unit * unit).min(bar.length)
    }

    /// How long the song takes to reach a place, in seconds, at the tempos it has on the way.
    pub fn seconds_at(&self, tick: Tick) -> f64 {
        let seconds = |ticks: Tick, tempo: f64| ticks as f64 / TICKS_PER_BEAT as f64 * 60.0 / tempo;
        let (mut total, mut from, mut tempo) = (0.0, 0, self.doc.tempo);
        for change in self.doc.changes.iter().filter(|change| change.tick < tick) {
            if let ChangeTo::Tempo(next) = change.to {
                total += seconds(change.tick - from, tempo);
                (from, tempo) = (change.tick, next);
            }
        }
        total + seconds(tick - from, tempo)
    }

    /// Where the song is, while it is the song that is playing.
    pub fn song_position(&self) -> Option<Tick> {
        (self.playing && self.playing_song).then(|| self.position())
    }

    /// One step of the snap setting at a place in the song: a bar or a beat. A beat with snap off.
    pub fn snap_step(&self, tick: Tick) -> Tick {
        let bar = self.doc.bar_at(tick.max(0));
        match self.view.snap {
            Snap::Bar => bar.length,
            _ => TICKS_PER_BEAT * 4 / bar.time_signature.1 as Tick,
        }
    }

    /// The stretch of the song from a marker to the next one, or to the end of the song.
    pub fn section(&self, marker: Id) -> Option<(Tick, Tick)> {
        let start = self.doc.markers.iter().find(|m| m.id == marker)?.tick;
        let next = self.doc.markers.iter().map(|m| m.tick).find(|tick| *tick > start);
        let end = next.unwrap_or(self.doc.song_end());
        (end > start).then_some((start, end))
    }

    /// Does the action if it is one of the song's. Hands it back if it is not.
    pub(crate) fn song_action(&mut self, action: Action) -> Result<(), Action> {
        use Action::*;
        match action {
            SetSongMode(song) => self.view.song_mode = song,
            SetSnap(snap) => self.view.snap = snap,
            SetSongCursor(tick) => self.view.song_cursor = tick.max(0),
            MoveSongCursor(steps) => {
                let cursor = self.view.song_cursor;
                // Going back, the step is that of the bar it goes back into.
                let step = self.snap_step(if steps < 0 { cursor - 1 } else { cursor });
                self.view.song_cursor = self.snap(cursor + steps as Tick * step);
            }
            GoToStart => self.view.song_cursor = 0,
            GoToEnd => self.view.song_cursor = self.doc.song_end(),
            NextMarker => {
                let next = self.doc.markers.iter().map(|m| m.tick).find(|tick| *tick > self.view.song_cursor);
                self.view.song_cursor = next.unwrap_or(self.doc.song_end().max(self.view.song_cursor));
            }
            LastMarker => {
                let last = self.doc.markers.iter().map(|m| m.tick).rfind(|tick| *tick < self.view.song_cursor);
                self.view.song_cursor = last.unwrap_or(0);
            }

            AddBlock { pattern, start } => {
                let Some(found) = self.doc.pattern(pattern) else { return Ok(()) };
                let (label, length) = (format!("Add a block of {}", found.name), found.length());
                self.add_block(&label, |e| e.add_block(pattern, start, length));
            }
            AddBlockOn { module, start } => {
                let playing = self.doc.looped(module).or(self.doc.first_pattern(module));
                // A block of a long file player is as long as its file is from there.
                let file = self.long_file(module).map(|file| self.ticks_after(start, file.seconds()) - start);
                let label = format!("Add a block for {}", self.name_of(module));
                match (playing, file) {
                    (Some(pattern), None) => self.run(AddBlock { pattern, start }),
                    (Some(pattern), Some(length)) => self.add_block(&label, |e| e.add_block(pattern, start, length)),
                    (None, _) => {
                        self.add_block(&label, |e| {
                            let pattern = e.add_pattern(module, "Pattern 1", 64, 4, 4)?;
                            e.set_looped(module, Some(pattern))?;
                            e.add_block(pattern, start, file.unwrap_or(16 * TICKS_PER_BEAT))
                        });
                    }
                }
            }
            // On the one lane of a group, what is done to a block is done to the blocks of the
            // other modules of the group that start and end with it.
            MoveBlock { id, start, done } => {
                let all = self.partners(id);
                self.drag("Move block".into(), done, |e| {
                    all.into_iter().try_for_each(|id| e.change_block(id, |b| b.start = start.max(0)))
                });
            }
            ResizeBlock { id, length, done } => {
                let all = self.partners(id);
                self.drag("Resize block".into(), done, |e| {
                    all.into_iter().try_for_each(|id| e.change_block(id, |b| b.length = length.max(1)))
                });
            }
            FitBlock { id, end, done } => {
                let Some((lane, block)) = self.doc.block(id) else { return Ok(()) };
                if self.plays_files(lane.module) {
                    self.status = "A long file plays at its own speed: its block cannot be fitted".into();
                    return Ok(());
                }
                let Some((own, song)) = self.doc.pattern(block.pattern).map(|p| p.fit.unwrap_or((1, 1))) else {
                    return Ok(());
                };
                let (block, length) = (*block, (end - block.start).max(1));
                // As much longer as the block gets, each beat of its pattern lasts longer.
                match lowest_terms(own as i128 * block.length as i128, song as i128 * length as i128) {
                    Ok(fit) => self.drag("Fit block".into(), done, |e| {
                        e.change_pattern(block.pattern, |p| p.set_fit(fit))?;
                        let offset = (block.offset as i128 * length as i128 / block.length.max(1) as i128) as Tick;
                        e.change_block(id, |b| (b.length, b.offset) = (length, offset))
                    }),
                    Err(why) => {
                        self.status = why;
                        if done {
                            self.dragging = None;
                        }
                    }
                }
            }
            SetFit { pattern, fit } => {
                let Some(name) = self.doc.pattern(pattern).map(|p| p.name.clone()) else { return Ok(()) };
                let typed = fit.trim();
                let numbers = typed
                    .split_once(':')
                    .and_then(|(own, song)| Some((own.trim().parse::<u32>().ok()?, song.trim().parse::<u32>().ok()?)));
                let fit = match numbers {
                    _ if typed.is_empty() => Ok(None),
                    Some((own, song)) if own > 0 && song > 0 => lowest_terms(own as i128, song as i128),
                    _ => Err("A fit is two numbers, as in 3:4: three beats of the pattern in the time of four \
beats of the song"
                        .into()),
                };
                match fit {
                    Ok(None) => self.edit(&format!("Play {name} at the beat of the song"), |e| {
                        e.change_pattern(pattern, |p| p.set_fit(None))
                    }),
                    Ok(Some((own, song))) => self.edit(&format!("Fit {name} {own}:{song}"), |e| {
                        e.change_pattern(pattern, |p| p.set_fit(Some((own, song))))
                    }),
                    Err(why) => {
                        self.status = why;
                        false
                    }
                };
            }
            SetBlockRestart { id, bars } => {
                let name = self.doc.block(id).and_then(|(_, block)| self.doc.pattern(block.pattern)).map(|p| &p.name);
                let Some(name) = name.cloned() else { return Ok(()) };
                let label = match bars {
                    0 => format!("A block of {name} goes round at its own length"),
                    1 => format!("A block of {name} starts again at every bar"),
                    bars => format!("A block of {name} starts again every {bars} bars"),
                };
                self.edit(&label, |e| e.change_block(id, |b| b.restart = bars));
            }
            TrimBlock { id, start, done } => {
                let Some((_, block)) = self.doc.block(id) else { return Ok(()) };
                let (start, all) = (start.clamp(0, block.end() - 1), self.partners(id));
                // A pattern goes round, and a long file does not: before its start and after
                // its end there is nothing.
                let files = self.doc.block(id).is_some_and(|(lane, _)| self.plays_files(lane.module));
                // Every step of a drag trims the blocks as they were when it began: a start that
                // is dragged away and back leaves the block as it was.
                let going_on = self.dragging.as_deref() == Some("Trim block");
                if !going_on || !self.trimmed.iter().map(|block| block.id).eq(all.iter().copied()) {
                    self.trimmed = all.iter().filter_map(|id| Some(*self.doc.block(*id)?.1)).collect();
                }
                let from = self.trimmed.clone();
                self.drag("Trim block".into(), done, |e| {
                    for block in from {
                        let around = e.doc().pattern(block.pattern).map_or(1, |p| p.length().max(1));
                        // As where a block is cut in two: what is left goes on counting the times
                        // round. Before the first time round of a pattern comes the end of the
                        // pattern. Before the start of a long file there is nothing.
                        let offset = e.offset_into(&block, start - block.start);
                        e.change_block(block.id, |b| {
                            b.offset = if files || offset >= 0 { offset } else { offset.rem_euclid(around) };
                            (b.start, b.length) = (start, block.end() - start);
                        })?;
                    }
                    Ok(())
                });
            }
            CopyBlock { id, start } => {
                let all: Vec<_> = self.partners(id).into_iter().filter_map(|id| Some(*self.doc.block(id)?.1)).collect();
                self.add_block("Copy block", |e| {
                    let mut first = None;
                    for block in all {
                        let copy = e.add_block(block.pattern, start.max(0), block.length)?;
                        e.change_block(copy, |b| {
                            (b.offset, b.order, b.restart) = (block.offset, block.order, block.restart);
                        })?;
                        first = first.or(Some(copy));
                    }
                    first.ok_or("there is no such block".into())
                });
            }
            DuplicateBlock => {
                if let Selected::Block(id) = self.view.selected
                    && let Some((_, block)) = self.doc.block(id)
                {
                    self.run(CopyBlock { id, start: block.end() });
                }
            }
            SetBlockPattern { id, pattern } => {
                let name = self.doc.pattern(pattern).map_or(String::new(), |p| self.pattern_name(p));
                self.edit(&format!("Block plays {name}"), |e| {
                    let (lane, block) = e.doc().block(id).ok_or("there is no such block")?;
                    let (lane, was) = (lane.module, block.pattern);
                    if e.doc().pattern(pattern).is_none_or(|p| p.module != lane) {
                        return Err("a block plays a pattern of its own module".into());
                    }
                    // Between variations of one pattern the block stays where it is in it.
                    let original = |id: Id| e.doc().pattern(id).map(|p| p.base.unwrap_or(p.id));
                    let related = original(was) == original(pattern);
                    e.change_block(id, |b| {
                        b.pattern = pattern;
                        if !related {
                            (b.offset, b.order) = (0, Default::default());
                        }
                    })
                });
            }
            MakeUnique => {
                let Selected::Block(id) = self.view.selected else { return Ok(()) };
                let Some(pattern) = self.doc.block(id).and_then(|(_, block)| self.doc.pattern(block.pattern)) else {
                    return Ok(());
                };
                // On the one lane of a group every part is copied, under one new name.
                let all: Vec<_> = self.partners(id).into_iter().filter_map(|id| Some(*self.doc.block(id)?.1)).collect();
                let modules: Vec<Id> = all.iter().filter_map(|b| Some(self.doc.pattern(b.pattern)?.module)).collect();
                let taken =
                    |name: &str| self.doc.patterns.iter().any(|p| modules.contains(&p.module) && p.name == name);
                let names = (2..).map(|n| format!("{} {n}", pattern.name));
                let name = names.into_iter().find(|name| !taken(name)).unwrap();
                if self.edit(&format!("Make a block of {} unique", pattern.name), |e| {
                    for block in all {
                        let copy = e.copy_pattern(block.pattern, &name)?;
                        e.change_block(block.id, |b| b.pattern = copy)?;
                    }
                    Ok(())
                }) {
                    self.status = format!("This block now plays {name}, a pattern of its own");
                }
            }

            SetLoop { region, done } => {
                let label = if region.is_some() { "Set the loop" } else { "Take the loop off" };
                self.drag(label.into(), done, |e| e.set_loop(region));
            }
            SetBlockDisplay(display) => {
                self.edit("Set block display", |e| e.set_block_display(display));
                self.status = format!("Blocks are shown as: {}", display.name().to_lowercase());
            }
            NextBlockDisplay => {
                let now = BlockDisplay::ALL.iter().position(|display| *display == self.doc.block_display);
                self.run(SetBlockDisplay(BlockDisplay::ALL[(now.unwrap_or(0) + 1) % BlockDisplay::ALL.len()]));
            }
            SetLaneDisplay { module, display } => {
                let name = self.name_of(module);
                self.edit("Set lane block display", |e| e.set_lane_display(module, display));
                self.status = match display {
                    Some(display) => format!("{name} lane: blocks shown as {}", display.name().to_lowercase()),
                    None => format!("{name} lane: blocks shown as in the rest of the project"),
                };
            }
            ClearLaneDisplays => {
                let own: Vec<Id> = self.doc.lanes.iter().filter(|l| l.display.is_some()).map(|l| l.module).collect();
                self.edit("Use one block display on every lane", |e| {
                    own.iter().try_for_each(|module| e.set_lane_display(*module, None))
                });
            }
            SetNewBlockDisplay(display) => {
                self.settings.block_display = display;
                self.save_settings();
            }
            SetBlockPreview(shown) => {
                self.settings.no_block_preview = !shown;
                self.save_settings();
            }
            ToggleLoop => {
                let bar = self.doc.bar_at(self.view.song_cursor);
                let around = match self.view.selected {
                    Selected::Block(id) => self.doc.block(id).map(|(_, block)| (block.start, block.end())),
                    Selected::Marker(id) => self.section(id),
                    _ => None,
                };
                let region = match self.doc.loop_region {
                    Some(_) => None,
                    None => around.or(Some((bar.start, bar.start + bar.length))),
                };
                self.run(SetLoop { region, done: true });
            }

            AddMarker { tick, name } => {
                let mut id = 0;
                if self.edit(&format!("Add marker {name}"), |e| e.add_marker(tick, &name).map(|marker| id = marker)) {
                    self.view.selected = Selected::Marker(id);
                }
            }
            AddMarkerHere => {
                let name = format!("Part {}", self.doc.markers.len() + 1);
                self.run(AddMarker { tick: self.view.song_cursor, name });
            }
            RenameMarker { id, name } => {
                self.edit(&format!("Rename marker to {name}"), |e| e.change_marker(id, |m| m.name = name));
            }
            MoveMarker { id, tick, done } => {
                self.drag("Move marker".into(), done, |e| e.change_marker(id, |m| m.tick = tick.max(0)));
            }
            SetSongSignature(beats, unit) => {
                self.edit("Change the song's time signature", |e| e.set_signature(beats, unit));
            }
            AddChange { tick, to } => {
                let label = if to.is_tempo() { "Add a change of tempo" } else { "Add a change of time signature" };
                let mut id = 0;
                if self.edit(label, |e| e.add_change(tick, to).map(|change| id = change)) && tick > 0 {
                    self.view.selected = Selected::Change(id);
                }
            }
            SetChange { id, to, done } => {
                let to = match to {
                    ChangeTo::Tempo(tempo) => ChangeTo::Tempo(tempo.clamp(20.0, 400.0)),
                    signature => signature,
                };
                self.drag("Change a change".into(), done, |e| e.change_change(id, |c| c.to = to));
            }
            MoveChange { id, tick, done } => {
                self.drag("Move a change".into(), done, |e| e.change_change(id, |c| c.tick = tick.max(1)));
            }

            InsertTime { at, length } => drop(self.edit("Put time in", |e| e.insert_time(at, length))),
            RemoveTime { from, to } => drop(self.edit("Take time out", |e| e.remove_time(from, to))),
            CopyTime { from, to, at } => drop(self.edit("Copy part of the song", |e| e.copy_time(from, to, at))),
            MoveTime { from, to, at } => {
                self.edit("Move part of the song", |e| {
                    if from < at && at < to {
                        return Err("a part of the song cannot be moved into itself".into());
                    }
                    if at == from || at == to {
                        return Ok(());
                    }
                    e.copy_time(from, to, at)?;
                    // The copy pushed the part it was made from along, when it went in before it.
                    let along = if at < from { to - from } else { 0 };
                    e.remove_time(from + along, to + along)
                });
            }
            other => return Err(other),
        }
        Ok(())
    }

    /// Makes an edit that adds a block, and selects the block.
    fn add_block(&mut self, label: &str, add: impl FnOnce(&mut Edit) -> Result<Id, String>) {
        let mut id = 0;
        if self.edit(label, |e| add(e).map(|block| id = block)) {
            self.view.selected = Selected::Block(id);
        }
    }
}

/// A fit as it is kept: in its lowest terms, and none where the two numbers are the same.
/// It is refused where either number would be more than a fit can have.
fn lowest_terms(own: i128, song: i128) -> Result<Option<(u32, u32)>, String> {
    let (mut a, mut b) = (own, song);
    while b != 0 {
        (a, b) = (b, a % b);
    }
    let (own, song, most) = (own / a, song / a, noot_doc::MOST_FIT as i128);
    match () {
        _ if own == song => Ok(None),
        _ if own > most || song > most => {
            Err(format!("That is a fit of {own}:{song}. Neither number of a fit can be more than {most}"))
        }
        _ => Ok(Some((own as u32, song as u32))),
    }
}
