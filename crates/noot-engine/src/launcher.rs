//! The patterns that are started by hand. Each lane of the launcher plays one at a time, from
//! the bar or the beat it was started on, whatever the song has at that place.

use crate::{Events, TICKS_PER_BEAT, metronome};
use noot_core::Tick;
use noot_doc::{FollowOn, FollowTo, Id, Timing};
use std::ops::Range;
use std::sync::Arc;

/// The most lanes that can have a pattern started.
pub(crate) const MOST_LANES: usize = 64;

/// What the launcher of the project has for one lane.
pub(crate) struct Lane {
    /// The module, the group or the view of the controller editor whose patterns they are.
    pub part: Id,
    /// In the order of their scenes.
    pub clips: Box<[Clip]>,
}

pub(crate) struct Clip {
    pub scene: Id,
    /// The pattern with its variations, in the order of their numbers, each with its id.
    pub turns: Box<[(Id, Arc<Events>)]>,
    /// The one that is in the slot.
    pub first: usize,
    pub follow: Option<FollowOn>,
}

/// A lane has started or stopped a pattern, or will.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Launched {
    pub part: Id,
    /// The scene of the slot and the pattern, which may be a variation of the one in the slot.
    /// None where the lane stops.
    pub plays: Option<(Id, Id)>,
    /// Where in the song.
    pub at: Tick,
    /// It waits until then.
    pub waits: bool,
}

/// What a lane plays in a part of a chunk: the pattern, where it began, and the ticks.
pub(crate) type Run<'a> = (&'a Events, Tick, Range<Tick>);

#[derive(Clone, Copy)]
struct Playing {
    scene: Id,
    turn: usize,
    origin: Tick,
}

/// One lane as it plays.
pub(crate) struct State {
    pub part: Id,
    now: Option<Playing>,
    /// What was started by hand and waits: where, and the scene, or None to stop.
    next: Option<(Tick, Option<Id>)>,
}

/// What one lane does in one chunk: it goes on with what it plays, and may then go over to
/// something else.
#[derive(Default)]
pub(crate) struct Turn<'a> {
    pub before: Option<Run<'a>>,
    /// Where the notes of what was playing are let go.
    pub cut: Option<Tick>,
    pub after: Option<Run<'a>>,
    /// What started or stopped.
    pub told: Option<Launched>,
}

impl State {
    pub fn new(part: Id) -> Self {
        Self { part, now: None, next: None }
    }

    /// The lane of a part that has played the slot of a scene since `origin`.
    pub fn since(lane: &Lane, scene: Id, origin: Tick) -> Option<Self> {
        let turn = lane.clip(scene)?.first;
        Some(Self { part: lane.part, now: Some(Playing { scene, turn, origin }), next: None })
    }

    /// What it plays starts again from its beginning at `origin`.
    pub fn start_again(&mut self, origin: Tick) {
        self.now.iter_mut().for_each(|playing| playing.origin = origin);
    }

    /// Starts the slot of a scene, or stops the lane, at the first place that `timing` allows.
    pub fn launch(
        &mut self,
        lane: Option<&Lane>,
        scene: Option<Id>,
        here: Tick,
        timing: Timing,
        bar: Tick,
    ) -> Launched {
        let length = self.playing(lane).map(|(playing, clip)| (playing.origin, clip.turns[playing.turn].1.length));
        let at = match (timing, length) {
            (Timing::Beat, _) => (here + TICKS_PER_BEAT - 1).div_euclid(TICKS_PER_BEAT) * TICKS_PER_BEAT,
            (Timing::Pattern, Some((origin, length))) if here > origin => {
                origin + (here - origin + length - 1).div_euclid(length) * length
            }
            _ => bar,
        };
        self.next = Some((at, scene));
        let first = |scene: Id| lane.and_then(|lane| lane.clip(scene)).map(|clip| (scene, clip.turns[clip.first].0));
        Launched { part: self.part, plays: scene.and_then(first), at, waits: true }
    }

    fn playing<'a>(&self, lane: Option<&'a Lane>) -> Option<(Playing, &'a Clip)> {
        let playing = self.now?;
        let clip = lane?.clip(playing.scene)?;
        // A variation may have gone since it was started.
        Some((Playing { turn: playing.turn.min(clip.turns.len() - 1), ..playing }, clip))
    }

    /// What the lane does in the ticks of a chunk. `chance` picks where something is random.
    pub fn turn<'a>(&mut self, lane: Option<&'a Lane>, ticks: Range<Tick>, chance: u64) -> Turn<'a> {
        let mut turn = Turn::default();
        let playing = self.playing(lane);
        // A slot that was emptied while it played has stopped.
        if self.now.is_some() && playing.is_none() {
            self.now = None;
            turn.cut = Some(ticks.start);
            turn.told = Some(Launched { part: self.part, plays: None, at: ticks.start, waits: false });
        }
        let follows = playing.and_then(|(playing, clip)| {
            let follow = clip.follow?;
            let at = playing.origin + follow.after.max(1) as Tick * clip.turns[playing.turn].1.length;
            (at < ticks.end).then_some((at, clip, playing.turn, follow.to))
        });
        let by_hand = self.next.filter(|(at, _)| *at < ticks.end);
        // What was started by hand goes before what follows by itself.
        let (at, next) = match (by_hand, follows) {
            (Some((at, scene)), follows) if follows.is_none_or(|(follows, ..)| at <= follows) => {
                self.next = None;
                (at, scene.and_then(|scene| Some((scene, lane?.clip(scene)?.first))))
            }
            (_, Some((at, clip, turn, to))) => (at, lane.and_then(|lane| lane.after(clip, turn, to, chance))),
            _ => {
                let run = |(playing, clip): (Playing, &'a Clip)| (&*clip.turns[playing.turn].1, playing.origin, ticks);
                turn.before = playing.map(run);
                return turn;
            }
        };
        let at = at.max(ticks.start);
        if let Some((playing, clip)) = playing {
            turn.before = Some((&clip.turns[playing.turn].1, playing.origin, ticks.start..at));
            turn.cut = Some(at);
        }
        self.now = next.map(|(scene, turn)| Playing { scene, turn, origin: at });
        let started = self.playing(lane);
        turn.after = started.map(|(playing, clip)| (&*clip.turns[playing.turn].1, at, at..ticks.end));
        let plays = started.map(|(playing, clip)| (playing.scene, clip.turns[playing.turn].0));
        turn.told = Some(Launched { part: self.part, plays, at, waits: false });
        turn
    }
}

impl Lane {
    fn clip(&self, scene: Id) -> Option<&Clip> {
        self.clips.iter().find(|clip| clip.scene == scene)
    }

    /// The slot and the variation that follow by themselves.
    fn after(&self, clip: &Clip, turn: usize, to: FollowTo, chance: u64) -> Option<(Id, usize)> {
        let here = self.clips.iter().position(|other| other.scene == clip.scene)?;
        // One of the others, each as likely.
        let other = |here: usize, of: usize| (here + 1 + chance as usize % (of - 1).max(1)) % of;
        let slot = |at: usize| (self.clips[at].scene, self.clips[at].first);
        match to {
            FollowTo::Stop => None,
            FollowTo::NextSlot => Some(slot((here + 1) % self.clips.len())),
            FollowTo::RandomSlot => Some(slot(other(here, self.clips.len()))),
            FollowTo::NextVariation => Some((clip.scene, (turn + 1) % clip.turns.len())),
            FollowTo::RandomVariation => Some((clip.scene, other(turn, clip.turns.len()))),
        }
    }
}

/// The first bar line of the song at or after a place.
pub(crate) fn next_bar(bars: &[metronome::Bars], here: Tick) -> Tick {
    let now = bars.iter().rposition(|(from, ..)| *from <= here);
    let (from, beats, unit) = now.map_or((0, 4, 4), |now| bars[now]);
    let length = TICKS_PER_BEAT * 4 * beats.max(1) as Tick / unit.max(1) as Tick;
    let next = from + (here - from + length - 1).div_euclid(length) * length;
    // A new time signature starts a bar of its own.
    let changes = bars.get(now.map_or(0, |now| now + 1)).map_or(Tick::MAX, |(from, ..)| *from);
    next.min(changes.max(here))
}
