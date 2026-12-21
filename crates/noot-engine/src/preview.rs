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
        self.at as usize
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
        let step = sample.rate / rate;
        let fade = (1.0 / (FADE * rate)) as f32;
        for i in from..left.len() {
            let whole = self.at as usize;
            if whole >= end || self.level <= 0.0 {
                return false;
            }
            let between = (self.at - whole as f64) as f32;
            let next = (whole + 1).min(end - 1);
            left[i] += (near[whole] + (near[next] - near[whole]) * between) * self.level;
            right[i] += (far[whole] + (far[next] - far[whole]) * between) * self.level;
            self.at += step;
            if self.stopping {
                self.level -= fade;
            }
        }
        (self.at as usize) < end && self.level > 0.0
    }
}
