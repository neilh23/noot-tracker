//! Listens for the strongest tone in a sound.

use crate::wavetable::fft;

/// A tone quieter than this is not counted: about 60 dB below full level.
const QUIET: f64 = 1e-3;

/// Keeps the last tenth of a second or so of a sound, and finds the strongest tone in it.
pub struct Strongest {
    /// How many Hz apart the parts of the spectrum are.
    apart: f64,
    kept: Box<[f32]>,
    at: usize,
    re: Box<[f64]>,
    im: Box<[f64]>,
}

impl Strongest {
    /// Allocates: it is for setting up, never for playing.
    #[allow(clippy::disallowed_macros)]
    pub fn new(rate: f32) -> Self {
        // 4096 frames at 48 kHz, and as long a time at a higher rate.
        let frames = if rate > 50_000.0 { 8192 } else { 4096 };
        Self {
            apart: rate as f64 / frames as f64,
            kept: vec![0.0; frames].into(),
            at: 0,
            re: vec![0.0; frames].into(),
            im: vec![0.0; frames].into(),
        }
    }

    /// Takes in one frame of sound. True four times in the length of what it keeps: there is
    /// enough new sound to look again.
    pub fn hear(&mut self, x: f32) -> bool {
        self.kept[self.at] = x;
        self.at = (self.at + 1) % self.kept.len();
        self.at.is_multiple_of(self.kept.len() / 4)
    }

    /// The strongest tone between two frequencies, in Hz. None where there is none to speak of.
    pub fn find(&mut self, low: f32, high: f32) -> Option<f32> {
        let frames = self.kept.len();
        // Where the sound has just stopped, the little that is left of it says nothing of its pitch.
        let newest = (1..=frames / 4).map(|back| self.kept[(self.at + frames - back) % frames].abs());
        if (newest.fold(0.0, f32::max) as f64) < QUIET {
            return None;
        }
        for i in 0..frames {
            // Faded in and out, so that a tone does not spill over the whole spectrum.
            let fade = 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / frames as f64).cos();
            (self.re[i], self.im[i]) = (self.kept[(self.at + i) % frames] as f64 * fade, 0.0);
        }
        fft(&mut self.re, &mut self.im);
        let size = |n: usize| self.re[n].hypot(self.im[n]);
        let first = ((low as f64 / self.apart) as usize).max(1);
        let last = ((high as f64 / self.apart).ceil() as usize).min(frames / 2 - 1);
        // A tone is a peak: louder than what is on both sides of it. What spills over from a
        // tone outside the two frequencies is not.
        let peaks = (first..=last).filter(|n| size(*n) > size(n - 1) && size(*n) >= size(n + 1));
        let loudest = peaks.max_by(|a, b| size(*a).total_cmp(&size(*b)))?;
        if size(loudest) * 4.0 / (frames as f64) < QUIET {
            return None;
        }
        // Where the top of the peak is between its three parts.
        let [a, b, c] = [loudest - 1, loudest, loudest + 1].map(|n| size(n).max(1e-12).ln());
        let off = 0.5 * (a - c) / (a - 2.0 * b + c);
        Some((((loudest as f64 + off) * self.apart) as f32).clamp(low, high.max(low)))
    }
}
