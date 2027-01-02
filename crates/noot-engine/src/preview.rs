//! The preview voice: one sample played straight to the sound card, past the graph. It is how
//! a sample is heard in the browser before it is loaded, and in the sample editor.

use noot_core::{ChunkTicks, Sample, TICKS_PER_BEAT};
use std::ops::Range;
use std::sync::Arc;

/// How long a preview that is stopped takes to fade away, in seconds.
const FADE: f64 = 0.005;

pub(crate) struct Preview {
    pub sample: Arc<Sample>,
    /// The frames of the sample to play.
    pub frames: Range<usize>,
    /// Waits for the next beat of the song, if the song is playing.
    pub on_the_beat: bool,
    /// The number the controller gave it: the audio thread says which one it has taken up.
    pub serial: u32,
    /// How many times as fast as it was recorded the sample plays: 2 is an octave up.
    pub speed: f64,
    /// The part that goes round until the preview is stopped: from this frame up to, not
    /// including, that one. With `true`, it goes back and forth.
    pub round: Option<(usize, usize, bool)>,
}

pub(crate) struct Voice {
    preview: Preview,
    /// The frame of the sample that is heard next. A sample at another rate than the sound
    /// card's is read between its frames.
    at: f64,
    waiting: bool,
    stopping: bool,
    level: f32,
}

impl Voice {
    pub fn new(preview: Preview) -> Self {
        Self { at: preview.frames.start as f64, waiting: preview.on_the_beat, stopping: false, level: 1.0, preview }
    }

    pub fn stop(&mut self) {
        self.stopping = true;
    }

    /// The frame of the sample that is heard next.
    pub fn at(&self) -> usize {
        self.frame(self.at as usize)
    }

    /// The frame of the sample at a place along the way of the voice. Past the end of a part
    /// that goes round come its frames again: from the first one, or from the last one
    /// backwards and then from the first.
    fn frame(&self, at: usize) -> usize {
        match self.preview.round {
            Some((from, to, back)) if at >= to => {
                let (span, past) = (to - from, at - to);
                match back {
                    true if past % (2 * span) < span => to - 1 - past % (2 * span),
                    _ => from + past % span,
                }
            }
            _ => at,
        }
    }

    /// Adds the next frames of the sample to a chunk, and says whether there is more to come.
    /// `ticks` are the ticks of the song this chunk covers, while the song is playing.
    pub fn render(&mut self, left: &mut [f32], right: &mut [f32], ticks: Option<&ChunkTicks>, rate: f64) -> bool {
        let mut from = 0;
        if self.waiting {
            if self.stopping {
                return false;
            }
            if let Some(ticks) = ticks {
                let beat = ticks.first.div_euclid(TICKS_PER_BEAT) * TICKS_PER_BEAT;
                let beat = if beat < ticks.first { beat + TICKS_PER_BEAT } else { beat };
                if beat >= ticks.end {
                    return true;
                }
                from = ticks.offset(beat) as usize;
            }
            self.waiting = false;
        }
        let sample = &*self.preview.sample;
        let frames = sample.frames();
        let end = self.preview.frames.end.min(frames);
        // One channel goes to both sides.
        let near = &sample.data[..frames];
        let far = if sample.channels > 1 { &sample.data[frames..2 * frames] } else { near };
        let step = sample.rate / rate * self.preview.speed;
        let fade = (1.0 / (FADE * rate)) as f32;
        // A part that goes round has no end: the voice plays until it is stopped.
        let round = self.preview.round.filter(|(from, to, _)| from < to && *to <= end);
        self.preview.round = round;
        let over = |at: f64| round.is_none() && at as usize >= end;
        for i in from..left.len() {
            if over(self.at) || self.level <= 0.0 {
                return false;
            }
            let along = self.at as usize;
            let between = (self.at - along as f64) as f32;
            let (whole, next) = (self.frame(along), self.frame(along + 1).min(end - 1));
            left[i] += (near[whole] + (near[next] - near[whole]) * between) * self.level;
            right[i] += (far[whole] + (far[next] - far[whole]) * between) * self.level;
            self.at += step;
            // Twice round a part is the same place as not round it at all.
            if let Some((from, to, _)) = round
                && self.at >= (to + 2 * (to - from)) as f64
            {
                self.at -= (2 * (to - from)) as f64;
            }
            if self.stopping {
                self.level -= fade;
            }
        }
        !over(self.at) && self.level > 0.0
    }
}
