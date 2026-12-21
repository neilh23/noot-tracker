//! The metronome: a short tone on every beat while the song or the patterns play, higher on
//! the first beat of a bar. It goes straight into what the sound card is sent, past the plan,
//! as the preview does, so it is never part of a render.

use noot_core::{ChunkTicks, TICKS_PER_BEAT, Tick};
use std::f64::consts::TAU;

/// A stretch of bars: where it starts, the beats in a bar, and the note that gets one beat.
pub(crate) type Bars = (Tick, u32, u32);

const LEVEL: f32 = 0.3;
/// How long a tone takes to die away, in seconds.
const LENGTH: f64 = 0.04;
/// The pitch of the tone on a beat, and on the first beat of a bar.
const HZ: [f64; 2] = [1000.0, 2000.0];

pub(crate) struct Metronome {
    /// The bars of pattern mode, where every pattern goes round by itself: they start at 0.
    pub bars: Bars,
    hz: f64,
    /// How far the tone is through its cycle, from 0 to 1.
    phase: f64,
    /// How loud the tone is now. It is 0 between tones.
    level: f32,
    /// A count-in sounds no beat from this tick on.
    until: Tick,
}

impl Metronome {
    pub fn new(beats: u32, unit: u32) -> Self {
        Self { bars: (0, beats, unit), hz: 0.0, phase: 0.0, level: 0.0, until: Tick::MAX }
    }

    /// The tones that count patterns in: bars that start at `from`, before 0, and are over at 0.
    pub fn count_in(from: Tick, beats: u32, unit: u32) -> Self {
        Self { bars: (from, beats, unit), until: 0, ..Self::new(beats, unit) }
    }

    /// Adds the tone of each beat that falls in a chunk, and what is left of the tone before.
    /// `ticks` are the ticks the chunk covers while something is playing, and `bars` the
    /// stretches of bars it is playing through, in order.
    pub fn render(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
        ticks: Option<&ChunkTicks>,
        bars: &[Bars],
        rate: f64,
    ) {
        let mut from = 0;
        if let Some(ticks) = ticks {
            let mut tick = ticks.first;
            let end = ticks.end.min(self.until);
            while let Some((beat, first)) = next_beat(bars, tick).filter(|(beat, _)| *beat < end) {
                let to = ticks.offset(beat) as usize;
                self.sound(&mut left[from..to], &mut right[from..to], rate);
                (self.hz, self.phase, self.level) = (HZ[first as usize], 0.0, LEVEL);
                (from, tick) = (to, beat + 1);
            }
        }
        self.sound(&mut left[from..], &mut right[from..], rate);
    }

    fn sound(&mut self, left: &mut [f32], right: &mut [f32], rate: f64) {
        let fall = (-6.908 / (LENGTH * rate)).exp() as f32;
        for (left, right) in left.iter_mut().zip(right) {
            if self.level < 1e-4 {
                self.level = 0.0;
                break;
            }
            // The cycle moves on first, so a tone is heard from the very frame of its beat.
            self.phase = (self.phase + self.hz / rate).fract();
            let sound = (self.phase * TAU).sin() as f32 * self.level;
            *left += sound;
            *right += sound;
            self.level *= fall;
        }
    }
}

/// The first beat at or after `tick`, and whether it is the first beat of its bar.
fn next_beat(bars: &[Bars], tick: Tick) -> Option<(Tick, bool)> {
    // The chunk that starts the song starts half a frame before it. A count-in starts
    // before 0, where its bars do.
    let tick = tick.max(bars.first()?.0.min(0));
    let at = bars.iter().rposition(|(start, ..)| *start <= tick)?;
    let (start, beats, unit) = bars[at];
    let beat = TICKS_PER_BEAT * 4 / unit.max(1) as Tick;
    let number = (tick - start + beat - 1) / beat;
    let next = start + number * beat;
    // A new time signature starts a new bar, wherever the one before had got to.
    match bars.get(at + 1) {
        Some((change, ..)) if *change <= next => Some((*change, true)),
        _ => Some((next, number % beats.max(1) as Tick == 0)),
    }
}
