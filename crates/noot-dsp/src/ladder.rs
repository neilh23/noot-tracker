//! A low-pass filter of four stages in a row, with what comes out fed back in so that it
//! rings at its cutoff (a ladder filter).

use std::f32::consts::PI;

/// How much of the bass that the feedback takes away is put back.
const BASS: f32 = 0.75;
/// How much is fed back at full resonance. With 4 the filter would only just ring by itself.
const MOST: f32 = 4.3;

#[derive(Clone, Copy, Default)]
pub struct Ladder {
    /// What each stage holds.
    held: [f32; 4],
    g: f32,
    k: f32,
}

impl Ladder {
    /// `resonance` runs from 0 (none) to 1 (it rings by itself).
    pub fn set(&mut self, cutoff_hz: f32, resonance: f32, rate: f32) {
        let g = (PI * (cutoff_hz / rate).clamp(0.0001, 0.45)).tan();
        self.g = g / (1.0 + g);
        self.k = MOST * resonance.clamp(0.0, 1.0);
    }

    /// What is below the cutoff. Each octave above it is 24 dB quieter than the one before.
    pub fn next(&mut self, x: f32) -> f32 {
        let g = self.g;
        let [a, b, c, d] = self.held;
        // What the four stages would put out with nothing going in.
        let rings = (1.0 - g) * (g * g * g * a + g * g * b + g * c + d);
        let fed = (x * (1.0 + self.k * BASS) - self.k * rings) / (1.0 + self.k * g * g * g * g);
        // Bent, so that it stays in range when it rings by itself.
        let mut y = fed.tanh();
        for held in &mut self.held {
            let v = (y - *held) * g;
            y = v + *held;
            *held = y + v;
        }
        y
    }
}
