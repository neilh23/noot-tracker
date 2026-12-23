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
        let mut one = [(0.0, 0.0)];
        (self.some(low, high, &mut one) == 1).then_some(one[0].0)
    }

    /// The strongest tones between two frequencies, the strongest first: as many as `found`
    /// has room for, or as there are. It says how many. Each is its frequency in Hz and how
    /// loud it is, where a tone at full level is 1.
    pub fn some(&mut self, low: f32, high: f32, found: &mut [(f32, f32)]) -> usize {
        let frames = self.kept.len();
        // Where the sound has just stopped, the little that is left of it says nothing of its pitch.
        let newest = (1..=frames / 4).map(|back| self.kept[(self.at + frames - back) % frames].abs());
        if (newest.fold(0.0, f32::max) as f64) < QUIET {
            return 0;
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
        // The peak that was found last: the next is the loudest of those that are quieter.
        let mut before: Option<usize> = None;
        let mut count = 0;
        while count < found.len() {
            // A tone is a peak: louder than what is on both sides of it. What spills over from
            // a tone outside the two frequencies is not.
            let peaks = (first..=last).filter(|n| size(*n) > size(n - 1) && size(*n) >= size(n + 1));
            let quieter = peaks.filter(|n| before.is_none_or(|was| (size(*n), was) < (size(was), *n)));
            let Some(loudest) = quieter.max_by(|a, b| size(*a).total_cmp(&size(*b)).then(b.cmp(a))) else { break };
            let level = size(loudest) * 4.0 / (frames as f64);
            if level < QUIET {
                break;
            }
            // Where the top of the peak is between its parts. For a sound that is faded as it
            // is here, the loudest part and the louder of its neighbours say so exactly.
            let (side, beside) =
                if size(loudest + 1) > size(loudest - 1) { (1.0, loudest + 1) } else { (-1.0, loudest - 1) };
            let share = size(beside) / size(loudest);
            let off = side * ((2.0 * share - 1.0) / (share + 1.0)).clamp(0.0, 0.5);
            let hz = (((loudest as f64 + off) * self.apart) as f32).clamp(low, high.max(low));
            found[count] = (hz, level as f32);
            (before, count) = (Some(loudest), count + 1);
        }
        count
    }
}
