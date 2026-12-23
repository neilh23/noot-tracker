//! What the meters of the mixer view show of the sound the sound card is sent: loudness,
//! spectrum, scope, the stereo picture, levels and clipping.

use std::collections::VecDeque;
use std::f64::consts::PI;

/// How many bars the spectrum has, from 20 Hz to 20 kHz.
pub const BARS: usize = 48;
/// The quietest the spectrum shows, in dB.
pub const FLOOR: f32 = -90.0;
/// How many frames the spectrum is worked out from.
const FFT: usize = 4096;
/// How many samples each side of a moment the true peak is worked out from.
const AROUND: usize = 6;

pub struct Analysis {
    rate: usize,
    /// The last third of a second, newest last.
    recent: VecDeque<[f32; 2]>,
    /// The filters that weigh sound as the ear does, for each side.
    weigh: [[Biquad; 2]; 2],
    /// The tenth of a second being filled: the sum of the weighted squares, and how many frames.
    filling: (f64, usize),
    /// The energy of the last 3 seconds, a tenth of a second each, newest last.
    tenths: VecDeque<f64>,
    /// The energy of every 0.4 seconds since the start, a new one each tenth of a second.
    windows: Vec<f64>,
    /// The energy of every 3 seconds since the start, a new one each tenth of a second.
    long_windows: Vec<f64>,
    integrated: f32,
    range: f32,
    /// The last few samples of each side, newest first, and what they are weighted by to find
    /// the sound between two samples.
    last: [[f32; 2 * AROUND]; 2],
    between: [[f32; 2 * AROUND]; 3],
    true_peak: f32,
    /// The loudest sample of each side lately, and for how many frames it has been held.
    held: [(f32, usize); 2],
    clips: u64,
    spectrum: Vec<f32>,
}

/// One second-order filter.
#[derive(Clone, Copy)]
struct Biquad {
    b: [f64; 3],
    a: [f64; 2],
    z: [f64; 2],
}

impl Biquad {
    fn run(&mut self, x: f64) -> f64 {
        let y = self.b[0] * x + self.z[0];
        self.z[0] = self.b[1] * x - self.a[0] * y + self.z[1];
        self.z[1] = self.b[2] * x - self.a[1] * y;
        y
    }
}

/// The two filters of ITU-R BS.1770 that weigh sound as the ear does: a lift of the top, and
/// a cut of the very bottom. The standard gives them for 48 kHz. These are the same curves
/// at any rate.
fn weighting(rate: f64) -> [Biquad; 2] {
    let (f0, gain, q) = (1681.974450955533, 3.999843853973347, 0.7071752369554196);
    let k = (PI * f0 / rate).tan();
    let vh = 10f64.powf(gain / 20.0);
    let vb = vh.powf(0.4996667741545416);
    let a0 = 1.0 + k / q + k * k;
    let lift = Biquad {
        b: [(vh + vb * k / q + k * k) / a0, 2.0 * (k * k - vh) / a0, (vh - vb * k / q + k * k) / a0],
        a: [2.0 * (k * k - 1.0) / a0, (1.0 - k / q + k * k) / a0],
        z: [0.0; 2],
    };
    let (f0, q) = (38.13547087602444, 0.5003270373238773);
    let k = (PI * f0 / rate).tan();
    let a0 = 1.0 + k / q + k * k;
    let cut = Biquad { b: [1.0, -2.0, 1.0], a: [2.0 * (k * k - 1.0) / a0, (1.0 - k / q + k * k) / a0], z: [0.0; 2] };
    [lift, cut]
}

/// Loudness in LUFS, from the mean of the weighted squares of both sides.
fn lufs(energy: f64) -> f32 {
    (-0.691 + 10.0 * energy.log10()) as f32
}

fn mean(values: impl ExactSizeIterator<Item = f64>) -> f64 {
    let count = values.len();
    if count == 0 { 0.0 } else { values.sum::<f64>() / count as f64 }
}

/// The energies that pass both gates of the standard: louder than -70 LUFS, and no more than
/// `under` LU below the mean of those that are. This is what keeps the silence between songs,
/// and a quiet lead-in, from pulling the figure down.
fn gated(energies: &[f64], under: f64) -> Vec<f64> {
    let absolute = 10f64.powf((-70.0 + 0.691) / 10.0);
    let over: Vec<f64> = energies.iter().copied().filter(|energy| *energy > absolute).collect();
    let relative = mean(over.iter().copied()) * 10f64.powf(-under / 10.0);
    over.into_iter().filter(|energy| *energy > relative).collect()
}

/// The spectrum of a sound whose length is a power of two, in place of it: the real parts and
/// the imaginary parts.
fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let angle = -2.0 * std::f32::consts::PI / len as f32;
        let turn = (angle.cos(), angle.sin());
        for start in (0..n).step_by(len) {
            let mut w = (1.0f32, 0.0f32);
            for k in 0..len / 2 {
                let (a, b) = (start + k, start + k + len / 2);
                let t = (re[b] * w.0 - im[b] * w.1, re[b] * w.1 + im[b] * w.0);
                (re[b], im[b]) = (re[a] - t.0, im[a] - t.1);
                (re[a], im[a]) = (re[a] + t.0, im[a] + t.1);
                w = (w.0 * turn.0 - w.1 * turn.1, w.0 * turn.1 + w.1 * turn.0);
            }
        }
        len *= 2;
    }
}

impl Analysis {
    pub fn new(rate: u32) -> Self {
        // The sound a quarter, a half and three quarters of the way from one sample to the
        // next is each a weighted sum of the samples around it.
        let between = [0.25, 0.5, 0.75].map(|part: f64| {
            std::array::from_fn(|k| {
                let u = k as f64 - AROUND as f64 + part;
                let window = 0.5 + 0.5 * (PI * u / AROUND as f64).cos();
                ((PI * u).sin() / (PI * u) * window) as f32
            })
        });
        Self {
            rate: rate as usize,
            recent: VecDeque::new(),
            weigh: [weighting(rate as f64); 2],
            filling: (0.0, 0),
            tenths: VecDeque::new(),
            windows: Vec::new(),
            long_windows: Vec::new(),
            integrated: f32::NEG_INFINITY,
            range: 0.0,
            last: [[0.0; 2 * AROUND]; 2],
            between,
            true_peak: 0.0,
            held: [(0.0, 0); 2],
            clips: 0,
            spectrum: vec![FLOOR; BARS],
        }
    }

    /// Takes in the next stretch of sound: left and right samples in turn.
    pub fn take(&mut self, sound: &[f32]) {
        let keep = (self.rate * 3 / 10).max(FFT);
        for frame in sound.as_chunks::<2>().0 {
            let mut energy = 0.0;
            for (side, sample) in frame.iter().enumerate() {
                self.clips += (sample.abs() >= 1.0) as u64;
                let last = &mut self.last[side];
                last.copy_within(0..2 * AROUND - 1, 1);
                last[0] = *sample;
                let part =
                    |weights: &[f32; 2 * AROUND]| weights.iter().zip(last.iter()).map(|(w, x)| w * x).sum::<f32>();
                let loudest = self.between.iter().map(part).fold(sample.abs(), |peak, x| peak.max(x.abs()));
                self.true_peak = self.true_peak.max(loudest);

                // A sample that is not a number would stay in the filters for good.
                let [lift, cut] = &mut self.weigh[side];
                let weighted = cut.run(lift.run(if sample.is_finite() { *sample as f64 } else { 0.0 }));
                energy += weighted * weighted;
            }
            self.filling = (self.filling.0 + energy, self.filling.1 + 1);
            if self.filling.1 == self.rate / 10 {
                self.tenth_of_a_second();
            }
            self.recent.push_back(*frame);
            if self.recent.len() > keep {
                self.recent.pop_front();
            }
        }
        let frames = sound.len() / 2;
        for side in 0..2 {
            let loudest = sound.iter().skip(side).step_by(2).fold(0f32, |peak, x| peak.max(x.abs()));
            let (held, age) = self.held[side];
            // A peak is held for two seconds, unless a louder one comes first.
            self.held[side] = match loudest >= held || age + frames > 2 * self.rate {
                true => (loudest, 0),
                false => (held, age + frames),
            };
        }
        if frames > 0 {
            self.work_out_the_spectrum();
        }
    }

    fn tenth_of_a_second(&mut self) {
        self.tenths.push_back(self.filling.0 / self.filling.1 as f64);
        self.filling = (0.0, 0);
        if self.tenths.len() > 30 {
            self.tenths.pop_front();
        }
        if self.tenths.len() >= 4 {
            self.windows.push(mean(self.tenths.iter().rev().take(4).copied()));
            self.integrated = lufs(mean(gated(&self.windows, 10.0).into_iter()));
        }
        if self.tenths.len() == 30 {
            self.long_windows.push(mean(self.tenths.iter().copied()));
            // The range is from the quietest tenth of what is left to the loudest twentieth.
            let mut kept = gated(&self.long_windows, 20.0);
            kept.sort_by(f64::total_cmp);
            let at = |part: f64| kept[(part * (kept.len() - 1) as f64).round() as usize];
            self.range = if kept.is_empty() { 0.0 } else { lufs(at(0.95)) - lufs(at(0.10)) };
        }
    }

    fn work_out_the_spectrum(&mut self) {
        let (mut re, mut im) = (vec![0.0; FFT], vec![0.0; FFT]);
        let skip = self.recent.len().saturating_sub(FFT);
        for (i, [left, right]) in self.recent.iter().skip(skip).enumerate() {
            let window = 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / FFT as f32).cos();
            re[i] = (left + right) / 2.0 * window;
        }
        fft(&mut re, &mut im);
        let hz_per_bin = self.rate as f32 / FFT as f32;
        let edge = |bar: usize| 20.0 * 1000f32.powf(bar as f32 / BARS as f32);
        for (bar, shown) in self.spectrum.iter_mut().enumerate() {
            let first = (edge(bar) / hz_per_bin) as usize;
            let last = ((edge(bar + 1) / hz_per_bin) as usize).clamp(first + 1, FFT / 2);
            let loudest = (first..last).map(|bin| re[bin].hypot(im[bin])).fold(0f32, f32::max);
            // A steady tone at full level stands at 0 dB. A bar falls back slowly.
            let level = (20.0 * (loudest * 4.0 / FFT as f32).log10()).max(FLOOR);
            *shown = level.max(*shown - 1.5);
        }
    }

    /// Starts the figures that add up over time again: the integrated loudness and its range,
    /// the true peak and the count of clips.
    pub fn reset(&mut self) {
        self.tenths.clear();
        self.windows.clear();
        self.long_windows.clear();
        (self.filling, self.integrated, self.range) = ((0.0, 0), f32::NEG_INFINITY, 0.0);
        (self.true_peak, self.clips, self.held) = (0.0, 0, [(0.0, 0); 2]);
    }

    /// How loud the last 0.4 seconds were, in LUFS. Silence is minus infinity.
    pub fn momentary(&self) -> f32 {
        lufs(mean(self.tenths.iter().rev().take(4).copied()))
    }

    /// How loud the last 3 seconds were.
    pub fn short_term(&self) -> f32 {
        lufs(mean(self.tenths.iter().copied()))
    }

    /// How loud everything since the start was, leaving out the silences and what is far
    /// quieter than the rest. This is the figure a streaming service goes by.
    pub fn integrated(&self) -> f32 {
        self.integrated
    }

    /// How far apart the quiet parts and the loud parts are, in LU.
    pub fn range(&self) -> f32 {
        self.range
    }

    /// The highest the sound itself has reached, which can be between two samples and above
    /// both. 1.0 is full level.
    pub fn true_peak(&self) -> f32 {
        self.true_peak
    }

    /// The level of each bar of the spectrum in dB, from 20 Hz to 20 kHz. Each bar covers the
    /// same musical distance. A steady tone at full level stands at 0.
    pub fn spectrum(&self) -> &[f32] {
        &self.spectrum
    }

    /// The last 20 ms of both sides together. It starts where the wave crosses the middle on
    /// its way up, so that a steady tone stands still.
    pub fn scope(&self) -> Vec<f32> {
        let wave: Vec<f32> = self.recent.iter().map(|[left, right]| (left + right) / 2.0).collect();
        let shown = (self.rate / 50).min(wave.len());
        let latest = wave.len() - shown;
        let rising = |at: &usize| *at > 0 && wave[*at - 1] < 0.0 && wave[*at] >= 0.0;
        let start = (0..=latest).rev().find(rising).unwrap_or(latest);
        wave[start..start + shown].to_vec()
    }

    /// The left and right of some of the latest frames, for a picture of how the two sides
    /// stand to each other.
    pub fn stereo(&self) -> Vec<[f32; 2]> {
        self.recent.iter().rev().take(2048).step_by(4).copied().collect()
    }

    /// How alike the two sides are: 1.0 when they are the same, 0.0 when they have nothing to
    /// do with each other, -1.0 when each is the other upside down, which is lost in mono.
    pub fn correlation(&self) -> f32 {
        let sum = |of: fn(&[f32; 2]) -> f32| self.recent.iter().map(of).sum::<f32>();
        let both = (sum(|[left, _]| left * left) * sum(|[_, right]| right * right)).sqrt();
        if both > 0.0 { sum(|[left, right]| left * right) / both } else { 0.0 }
    }

    /// How wide the sound is: 0.0 when both sides are the same, 0.5 when all of it is on one
    /// side, 1.0 when each side is the other upside down.
    pub fn width(&self) -> f32 {
        let sum = |of: fn(&[f32; 2]) -> f32| self.recent.iter().map(of).sum::<f32>().sqrt();
        let (middle, sides) =
            (sum(|[left, right]| (left + right).powi(2)), sum(|[left, right]| (left - right).powi(2)));
        if middle + sides > 0.0 { sides / (middle + sides) } else { 0.0 }
    }

    /// The loudest sample of each side lately. A peak is held for 2 seconds.
    pub fn peaks(&self) -> [f32; 2] {
        self.held.map(|(peak, _)| peak)
    }

    /// The level of the last 0.3 seconds as a whole, both sides together. A sine wave at full
    /// level is 0.707.
    pub fn rms(&self) -> f32 {
        let squares = self.recent.iter().map(|[left, right]| (left * left + right * right) / 2.0);
        (squares.sum::<f32>() / self.recent.len().max(1) as f32).sqrt()
    }

    /// How many samples have been at full level or over.
    pub fn clips(&self) -> u64 {
        self.clips
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn at_48_khz_the_weighting_filters_are_the_ones_the_standard_gives() {
        let [lift, cut] = weighting(48_000.0);
        let near = |ours: &[f64], theirs: &[f64]| ours.iter().zip(theirs).all(|(a, b)| (a - b).abs() < 1e-9);
        assert!(near(&lift.b, &[1.53512485958697, -2.69169618940638, 1.19839281085285]), "{:?}", lift.b);
        assert!(near(&lift.a, &[-1.69065929318241, 0.73248077421585]), "{:?}", lift.a);
        assert_eq!(cut.b, [1.0, -2.0, 1.0]);
        assert!(near(&cut.a, &[-1.99004745483398, 0.99007225036621]), "{:?}", cut.a);
    }

    #[test]
    fn the_spectrum_of_a_wave_that_fits_8_times_is_all_in_bin_8() {
        let mut re: Vec<f32> = (0..64).map(|i| (2.0 * std::f32::consts::PI * 8.0 * i as f32 / 64.0).cos()).collect();
        let mut im = vec![0.0; 64];
        fft(&mut re, &mut im);
        for bin in 0..64 {
            let expected = if bin == 8 || bin == 56 { 32.0 } else { 0.0 };
            assert!((re[bin].hypot(im[bin]) - expected).abs() < 1e-3, "bin {bin}: {}", re[bin].hypot(im[bin]));
        }
    }
}
