//! Sings a recording again at another pitch, at another speed and with another size of throat.
//!
//! The recording is taken apart into the turns of its wave, each with the one before and after
//! it faded in and out. The turns are put down again closer together for a higher pitch and
//! further apart for a lower one. Each turn is the sound of the mouth as it was, so the voice
//! stays that of the same person. A turn that is played faster is that of a smaller throat.

use crate::stretch::read;
use std::f32::consts::PI;

/// What has no pitch is put down in pieces of this length, in seconds.
const PIECE: f64 = 0.006;
/// The longest turn of a wave, in seconds.
const LONGEST: f64 = 0.03;
/// The most turns that sound at once: those of a voice moved up by two octaves.
const TURNS: usize = 12;

/// In how many places a turn is looked at to find out how strong it is.
const LOOKS: usize = 32;
/// The most a turn is made louder or softer, so that a voice is as loud at another pitch.
const MOST: f32 = 4.0;

/// One turn of the wave that is sounding.
#[derive(Clone, Copy, Default)]
struct Turn {
    /// Where its middle is in the recording.
    middle: f64,
    /// How far it is from its middle now, in frames that are played, and how long it is on
    /// both sides of it.
    at: f64,
    left: f64,
    right: f64,
    /// How many frames of the recording go by in a frame.
    speed: f64,
    level: f32,
}

impl Turn {
    /// Its sound at this many frames from its middle.
    fn sound(&self, sound: &impl Fn(i64) -> [f32; 2], at: f64) -> [f32; 2] {
        let along = if at < 0.0 { at / self.left } else { at / self.right };
        let level = self.level * (0.5 + 0.5 * (PI * along as f32).cos());
        read(sound, self.middle + at * self.speed).map(|x| x * level)
    }

    /// The power of the sound that it makes when it is put down again and again, so far apart.
    fn power(&self, sound: &impl Fn(i64) -> [f32; 2], apart: f64) -> f32 {
        let look = |n: usize| {
            let (mut at, mut sum) = (n as f64 / LOOKS as f64 * apart - self.left, [0.0; 2]);
            while at < self.right {
                let one = self.sound(sound, at);
                sum = [sum[0] + one[0], sum[1] + one[1]];
                at += apart;
            }
            sum[0] * sum[0] + sum[1] * sum[1]
        };
        (0..LOOKS).map(look).sum::<f32>() / LOOKS as f32
    }
}

/// Where the voice is in the recording, and how it is to sing.
#[derive(Clone, Copy, Debug)]
pub struct Want {
    /// Where it is, in frames of the recording, and how fast that moves.
    pub at: f64,
    pub speed: f64,
    /// How many frames of the recording make a frame, at its own pitch.
    pub own: f64,
    /// How many times higher the pitch is than it was sung. None where there is no pitch.
    pub higher: Option<f64>,
    /// How many times smaller the throat is.
    pub smaller: f64,
    pub level: f32,
}

/// One voice.
#[derive(Clone, Copy)]
pub struct Singing {
    turns: [Turn; TURNS],
    next: usize,
    /// How many frames ago the middle of the last turn was: below 0 while it is still to come.
    /// None before the first.
    since: Option<f64>,
    /// The last one had a pitch.
    pitched: bool,
    /// For this many frames there is nothing to put down.
    wait: u32,
}

impl Default for Singing {
    fn default() -> Self {
        Self { turns: [Turn::default(); TURNS], next: 0, since: None, pitched: false, wait: 0 }
    }
}

impl Singing {
    /// A voice with nothing sounding yet, which puts down its turns `earlier` frames before
    /// this one does. `apart` is how many frames lie between two turns. A sound that is faded
    /// in over another at the same pitch is sung by such a voice, so that the waves of the two
    /// fall together and do not cancel each other.
    pub fn in_step(&self, earlier: f64, apart: f64) -> Self {
        let since = self.since.filter(|_| self.pitched && apart > 0.0).map(|since| (since + earlier).rem_euclid(apart));
        Self { since, pitched: since.is_some(), ..Self::default() }
    }

    /// The next frame. `sound` gives a frame of the recording by its number, and `marks` are
    /// its turns (`Found::marks`).
    pub fn next(&mut self, sound: impl Fn(i64) -> [f32; 2], marks: &[f64], rate: f64, want: &Want) -> [f32; 2] {
        self.put_down(&sound, marks, rate, want);
        let mut out = [0.0; 2];
        for turn in self.turns.iter_mut().filter(|turn| turn.at < turn.right) {
            let frame = turn.sound(&sound, turn.at);
            out = [0, 1].map(|side| out[side] + frame[side]);
            turn.at += 1.0;
        }
        self.since = self.since.map(|since| since + 1.0);
        out
    }

    /// Starts the next turn, if it is time for it to fade in.
    fn put_down(&mut self, sound: &impl Fn(i64) -> [f32; 2], marks: &[f64], rate: f64, want: &Want) {
        if self.wait > 0 {
            self.wait -= 1;
            return;
        }
        // How far ahead the middle of a turn is that comes this long after the last one.
        let ahead = |apart: f64| self.since.map_or(0.0, |since| (apart - since).max(0.0));
        // The turn of the recording that is nearest to a place, how long the one before it is and
        // how long it is itself, if there is a pitch there.
        let turn_at = |at: f64| {
            let next = marks.partition_point(|mark| *mark < at);
            let near = [next.checked_sub(1), Some(next)].into_iter().flatten().filter(|n| *n < marks.len());
            let n = near.min_by(|a, b| (marks[*a] - at).abs().total_cmp(&(marks[*b] - at).abs()))?;
            let apart = |a: usize, b: usize| Some((marks.get(b)? - marks[a]) / want.own);
            // A longer way than that is a gap between two stretches with a pitch.
            let whole = |length: &f64| *length < LONGEST * rate;
            let (before, after) = (n.checked_sub(1).and_then(|m| apart(m, n)), apart(n, n + 1));
            let (before, after) = (before.filter(whole), after.filter(whole));
            Some((marks[n], before.or(after)?, after.or(before)?))
        };
        let piece = PIECE * rate;
        let last = (self.next + TURNS - 1) % TURNS;
        let turn = want.higher.and_then(|higher| {
            let (_, length, _) = turn_at(want.at)?;
            let (mark, before, after) = turn_at(want.at + want.speed * ahead(length / higher))?;
            Some((mark, before, after, higher))
        });
        let changes = self.since.filter(|_| self.pitched != turn.is_some());
        let (turn, ahead, left) = match (turn, changes) {
            // The first turn of a stretch with a pitch comes when it did in the recording. What
            // came before it fades out until then.
            (Some((.., higher)), Some(since)) => {
                let from = want.at - since * want.speed;
                let next = marks.partition_point(|mark| *mark < from + 0.4 * piece * want.speed);
                let way = marks.get(next).map(|mark| (mark - from) / want.speed).filter(|way| *way < 2.0 * piece);
                match way.and_then(|way| Some((way, turn_at(marks[next])?))) {
                    Some((way, _)) if since < -1.0 => (None, way - since, 0.0),
                    Some((way, (mark, before, after))) => {
                        self.turns[last].right = way;
                        (Some((mark, before, after, higher)), way - since, way)
                    }
                    None => (None, piece - since, piece),
                }
            }
            // What has no pitch fades in as the last turn fades out.
            (None, Some(since)) => {
                let way = self.turns[last].right;
                (None, (way - since).max(0.0), way)
            }
            (Some((_, before, _, higher)), None) => (turn, ahead(before / higher), before / want.smaller),
            (None, None) => (None, ahead(piece), piece),
        };
        if ahead > left + 1.0 {
            // Looked at again soon, in case the pitch changes.
            self.wait = (ahead - left - 1.0).min(32.0) as u32;
            return;
        }
        let (middle, right, speed) = match turn {
            Some((mark, _, after, _)) => (mark, after / want.smaller, want.own * want.smaller),
            None => (want.at + want.speed * ahead, piece, want.own),
        };
        // It is to be as loud as it is at its own pitch, with the throat as it was.
        let level = turn.map_or(1.0, |(_, before, after, higher)| {
            let was = Turn { middle, at: 0.0, left: before, right: after, speed: want.own, level: 1.0 };
            let now = Turn { left: before / want.smaller, right, speed, ..was };
            let apart = (before + after) / 2.0;
            let (was, now) = (was.power(sound, apart), now.power(sound, apart / higher));
            if now > 0.0 { (was / now).sqrt().clamp(1.0 / MOST, MOST) } else { 1.0 }
        });
        // A turn that has less time than it needs to fade in has what there is. The first of
        // all starts at its middle, so that a hard start stays one.
        let left = if ahead < left && changes.is_none() { ahead.max(1.0) } else { left };
        self.turns[self.next] = Turn { middle, at: -ahead, left, right, speed, level: level * want.level };
        self.next = (self.next + 1) % TURNS;
        self.since = Some(-ahead);
        self.pitched = turn.is_some();
    }
}
