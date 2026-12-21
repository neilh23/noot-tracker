//! An instrument that is blown: a flute, a reed instrument or a brass instrument, as the
//! overtones it has at each loudness.
//!
//! The overtones of a blown tube are exact multiples of the pitch of the note. How loud each
//! one is comes from a curve over frequency that belongs to the instrument, and that stays
//! where it is whatever the note. The curve rises to a peak and falls after it. How steeply
//! it falls depends on how hard the instrument is blown: a soft note is close to a pure tone
//! and a loud one is bright. That, more than its level, is what makes a note sound soft or
//! loud. A clarinet is a tube that is closed at one end, so its even overtones are weak
//! below the frequency where its finger holes stop sending the sound back.
//!
//! The figures come from published measurements of orchestral instruments: the curves of
//! the brass from Luce and Clark (1967), the peaks of the woodwind, the times the notes
//! take to start and the ranges of loudness from Meyer, "Acoustics and the Performance of
//! Music", and the clarinet from Benade, "Fundamentals of Musical Acoustics".

use crate::{BAND, Filter};
use std::f64::consts::TAU;

/// The most overtones a note has.
pub const OVERTONES: usize = 80;
/// The levels of the overtones are worked out anew every so many frames, and move evenly
/// in between.
const EVERY: u32 = 64;
/// Nothing above this share of the sample rate is made.
const TOP: f32 = 0.45;
/// The breath may go this far over 1, for the bite at the start of a note.
pub const OVER: f32 = 1.25;
/// The softest note that the range of loudness is counted from is blown this hard.
const SOFTEST: f32 = 0.25;
/// What the air of an instrument is multiplied by so that its level is as the table says,
/// for air around `AIR_HZ`. Air around a higher frequency is wider, and so there is more of it.
const AIR: f32 = 2.64;
const AIR_HZ: f32 = 3000.0;

/// An instrument, as figures.
#[derive(Clone, Copy)]
pub struct Tube {
    /// Where the curve of the overtones has its peak, in Hz.
    pub peak_hz: f32,
    /// How the curve rises to the peak, in dB for each octave, blown softly and blown hard.
    /// Under 0 it falls towards the peak: the note itself is the loudest overtone, as it is
    /// for a clarinet, and for any instrument that is blown very softly.
    pub rises_db: [f32; 2],
    /// How it falls after the peak, in dB for each octave, blown softly and blown hard.
    pub falls_db: [f32; 2],
    /// A second peak: where it is in Hz, how many dB it adds, and how many octaves wide it
    /// is. No dB for none.
    pub second: [f32; 3],
    /// How many dB the even overtones are under the odd ones at the bottom of the curve.
    /// They come level at the peak.
    pub even_db: f32,
    /// How many dB louder the hardest note is than a soft one.
    pub range_db: f32,
    /// The noise of the air, in dB under the hardest note, and the frequency it is around.
    pub air_db: f32,
    pub air_hz: f32,
    /// How long a note takes to come to nine tenths of its level, in ms, with the softest
    /// and with the hardest tongue.
    pub starts_ms: [f32; 2],
    /// How far the pitch is from the note while there is no breath yet, in cents. The
    /// pitch of a flute rises with the breath, so its notes start and end a little flat.
    pub bends_cents: f32,
}

const NO_SECOND: [f32; 3] = [1000.0, 0.0, 1.0];

/// Flute, piccolo, oboe, cor anglais, clarinet, bass clarinet and bassoon.
pub const WOODWIND: [Tube; 7] = [
    Tube {
        peak_hz: 800.0,
        rises_db: [-3.0, 3.0],
        falls_db: [26.0, 13.0],
        second: NO_SECOND,
        even_db: 0.0,
        range_db: 18.0,
        air_db: -28.0,
        air_hz: 3000.0,
        starts_ms: [130.0, 55.0],
        bends_cents: -18.0,
    },
    Tube {
        peak_hz: 1600.0,
        rises_db: [-3.0, 3.0],
        falls_db: [26.0, 14.0],
        second: NO_SECOND,
        even_db: 0.0,
        range_db: 16.0,
        air_db: -26.0,
        air_hz: 5000.0,
        starts_ms: [90.0, 40.0],
        bends_cents: -15.0,
    },
    Tube {
        peak_hz: 1150.0,
        rises_db: [3.0, 7.0],
        falls_db: [20.0, 12.0],
        second: [2900.0, 9.0, 0.45],
        even_db: 0.0,
        range_db: 20.0,
        air_db: -45.0,
        air_hz: 3000.0,
        starts_ms: [45.0, 15.0],
        bends_cents: -5.0,
    },
    Tube {
        peak_hz: 950.0,
        rises_db: [3.0, 6.0],
        falls_db: [20.0, 12.0],
        second: [2300.0, 6.0, 0.45],
        even_db: 0.0,
        range_db: 20.0,
        air_db: -45.0,
        air_hz: 2500.0,
        starts_ms: [55.0, 20.0],
        bends_cents: -5.0,
    },
    Tube {
        peak_hz: 1500.0,
        rises_db: [-15.0, -5.0],
        falls_db: [28.0, 14.0],
        second: NO_SECOND,
        even_db: 36.0,
        range_db: 30.0,
        air_db: -42.0,
        air_hz: 2500.0,
        starts_ms: [90.0, 25.0],
        bends_cents: 4.0,
    },
    Tube {
        peak_hz: 800.0,
        rises_db: [-15.0, -5.0],
        falls_db: [26.0, 14.0],
        second: NO_SECOND,
        even_db: 34.0,
        range_db: 28.0,
        air_db: -40.0,
        air_hz: 1500.0,
        starts_ms: [100.0, 35.0],
        bends_cents: 4.0,
    },
    Tube {
        peak_hz: 480.0,
        rises_db: [3.0, 6.0],
        falls_db: [16.0, 10.0],
        second: [1180.0, 7.0, 0.4],
        even_db: 0.0,
        range_db: 22.0,
        air_db: -42.0,
        air_hz: 1500.0,
        starts_ms: [60.0, 25.0],
        bends_cents: -4.0,
    },
];

/// Trumpet, French horn, trombone and tuba.
pub const BRASS: [Tube; 4] = [
    Tube {
        peak_hz: 1250.0,
        rises_db: [-9.0, 4.0],
        falls_db: [30.0, 8.0],
        second: NO_SECOND,
        even_db: 0.0,
        range_db: 32.0,
        air_db: -50.0,
        air_hz: 2000.0,
        starts_ms: [90.0, 22.0],
        bends_cents: -15.0,
    },
    Tube {
        peak_hz: 400.0,
        rises_db: [-8.0, 5.0],
        falls_db: [24.0, 9.0],
        second: NO_SECOND,
        even_db: 0.0,
        range_db: 34.0,
        air_db: -50.0,
        air_hz: 1200.0,
        starts_ms: [100.0, 30.0],
        bends_cents: -15.0,
    },
    Tube {
        peak_hz: 520.0,
        rises_db: [-9.0, 4.0],
        falls_db: [28.0, 7.0],
        second: NO_SECOND,
        even_db: 0.0,
        range_db: 34.0,
        air_db: -50.0,
        air_hz: 1500.0,
        starts_ms: [90.0, 28.0],
        bends_cents: -15.0,
    },
    Tube {
        peak_hz: 230.0,
        rises_db: [-8.0, 4.0],
        falls_db: [24.0, 10.0],
        second: NO_SECOND,
        even_db: 0.0,
        range_db: 30.0,
        air_db: -46.0,
        air_hz: 600.0,
        starts_ms: [110.0, 40.0],
        bends_cents: -12.0,
    },
];

impl Tube {
    /// How loud an overtone at `hz` is, in dB over the peak of the curve, when the
    /// instrument is blown this hard: from 0 to 1, and a little over. `bright` turns the
    /// fall after the peak: 0.5 is as measured, 0 is twice as steep and 1 is half as steep.
    pub fn level_db(&self, hz: f32, even: bool, blown: f32, bright: f32) -> f32 {
        let octaves = (hz / self.peak_hz).log2();
        let falls = self.falls_db[0] + (self.falls_db[1] - self.falls_db[0]) * blown;
        let rises = self.rises_db[0] + (self.rises_db[1] - self.rises_db[0]) * blown;
        let mut db = if octaves < 0.0 { rises * octaves } else { -falls * (1.0 - 2.0 * bright).exp2() * octaves };
        let [at, lifts, wide] = self.second;
        if lifts != 0.0 {
            let away = (hz / at).log2() / wide;
            db += lifts * (-away * away).exp();
        }
        if even {
            db -= self.even_db * (1.0 - hz / self.peak_hz).max(0.0);
        }
        db
    }

    /// How many times as loud as its hardest note the instrument is, blown this hard.
    pub fn loud(&self, blown: f32) -> f32 {
        blown.max(0.0).powf(self.range_db / (-20.0 * SOFTEST.log10()))
    }

    /// The breath comes this share of the way to where it is going with each frame, so that
    /// the note is at nine tenths of its level after `ms`.
    pub fn comes(&self, ms: f32, rate: f32) -> f32 {
        let power = self.range_db / (-20.0 * SOFTEST.log10());
        let frames = ms.max(0.1) * 0.001 * rate / -(1.0 - 0.9f32.powf(1.0 / power)).ln();
        1.0 - (-1.0 / frames).exp()
    }

    /// The breath goes this share of the way to nothing with each frame, so that the note
    /// is 60 dB down after `ms`.
    pub fn goes(&self, ms: f32, rate: f32) -> f32 {
        let power = self.range_db / (-20.0 * SOFTEST.log10());
        1.0 - (-6.908 / (power * ms.max(0.1) * 0.001 * rate)).exp()
    }
}

/// One note of a blown instrument.
#[derive(Clone, Copy)]
pub struct Blown {
    /// Where the note is in its turn, from 0 to 1.
    turn: f64,
    /// How loud each overtone is now, and how much louder it gets with each frame.
    level: [f32; OVERTONES],
    grows: [f32; OVERTONES],
    /// How many overtones are added up, and how many of them the note has at its pitch
    /// now. The others are on their way to nothing.
    count: usize,
    wanted: usize,
    /// In so many frames the levels are worked out anew.
    until: u32,
    air: Filter,
    hiss: f32,
    seed: u32,
}

impl Default for Blown {
    fn default() -> Self {
        Self {
            turn: 0.0,
            level: [0.0; OVERTONES],
            grows: [0.0; OVERTONES],
            count: 0,
            wanted: 0,
            until: 0,
            air: Filter::default(),
            hiss: 0.0,
            seed: 0x2545_f491,
        }
    }
}

impl Blown {
    /// The next frame of a note at `hz` that is blown this hard: from 0 to `OVER`. `air`
    /// is how much of the noise of the air there is: 1 is as measured.
    pub fn next(&mut self, tube: &Tube, hz: f32, blown: f32, bright: f32, air: f32, rate: f32) -> f32 {
        if self.until == 0 {
            self.until = EVERY;
            self.aim(tube, hz, blown.clamp(0.0, OVER), bright, rate);
            self.air.set(tube.air_hz, 0.3, rate);
            // The air is heard more under a soft note than under a loud one.
            let level = AIR * (AIR_HZ / tube.air_hz).sqrt() * 10f32.powf(tube.air_db / 20.0);
            self.hiss = air * level * tube.loud(blown).sqrt();
        }
        self.until -= 1;
        self.turn = (self.turn + (hz / rate) as f64).fract();
        // Each overtone is the sine of so many times the angle of the note. One is worked
        // out from the two before it.
        let (sine, cosine) = (TAU * self.turn).sin_cos();
        let (mut before, mut now) = (0.0, sine);
        let mut sound = 0.0;
        for (level, grows) in self.level[..self.count].iter_mut().zip(&self.grows) {
            *level += grows;
            sound += *level as f64 * now;
            (before, now) = (now, 2.0 * cosine * now - before);
        }
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        let white = self.seed as i32 as f32 / i32::MAX as f32;
        sound as f32 + self.hiss * self.air.next(white)[BAND]
    }

    /// Works out where the level of each overtone goes over the next `EVERY` frames.
    fn aim(&mut self, tube: &Tube, hz: f32, blown: f32, bright: f32, rate: f32) {
        // The overtones that were on their way to nothing have got there.
        self.level[self.wanted.min(self.count)..self.count].fill(0.0);
        let wanted = ((TOP * rate / hz.max(1.0)) as usize).min(OVERTONES);
        let mut to = [0.0f32; OVERTONES];
        // All the overtones together are as loud as one tone at the level of the note.
        let mut all = 0.0;
        for (number, to) in to[..wanted].iter_mut().enumerate() {
            *to = 10f32.powf(tube.level_db(hz * (number + 1) as f32, number % 2 == 1, blown, bright) / 20.0);
            all += *to * *to;
        }
        let loud = tube.loud(blown) / all.sqrt().max(1e-9);
        self.count = self.wanted.max(wanted);
        self.wanted = wanted;
        for ((level, grows), to) in self.level[..self.count].iter().zip(&mut self.grows).zip(to) {
            *grows = (to * loud - level) / EVERY as f32;
        }
    }

    /// Nothing of the note is left.
    pub fn quiet(&self) -> bool {
        self.level[..self.count].iter().all(|level| level.abs() < 1e-6)
    }
}
