//! The parts of a voice that sings: the buzz of the vocal folds, the resonances of the mouth
//! that shape it, and the table of the sounds of speech.

use std::f32::consts::{PI, TAU};

/// The buzz of the vocal folds: for each turn of the wave the folds open, air flows faster
/// and faster, and then they shut all at once. What is heard is how fast the flow changes,
/// and that is what this makes. The jump where the folds shut is rounded off, so that it
/// does not fold back from the top of the range.
#[derive(Clone, Copy, Debug, Default)]
pub struct Buzz {
    phase: f32,
    /// Every other turn is the weaker one when the voice growls.
    weak: bool,
    tilt: f32,
}

/// The rounding of a jump: what is added just before and just after it, where `since` is
/// how far the wave has turned since the jump and `step` is how far it turns in a frame.
fn rounded(since: f32, step: f32) -> f32 {
    if since < step {
        let x = since / step;
        x + x - x * x - 1.0
    } else if since > 1.0 - step {
        let x = (since - 1.0) / step;
        x * x + x + x + 1.0
    } else {
        0.0
    }
}

impl Buzz {
    /// The next frame. `step` is how far the wave turns in a frame: the pitch over the rate.
    ///
    /// `effort` is how hard the voice is pushed, from 0 to 1. Pushed hard, the folds are
    /// open for a small part of each turn and shut fast, which is bright and buzzy. Pushed
    /// softly they are open for most of it, and the sound is dull.
    ///
    /// `growl` weakens every other turn, from 0 to 1, which is heard as a second, rough
    /// voice an octave below.
    pub fn next(&mut self, step: f32, effort: f32, growl: f32) -> f32 {
        let step = step.clamp(0.0, 0.25);
        let open = 0.85 - 0.5 * effort;
        // While the folds are open the flow is x * x - x * x * x, from nothing back to
        // nothing: this is how fast it changes. It ends at -1, and then jumps to 0.
        let x = self.phase / open;
        let naive = if x < 1.0 { 2.0 * x - 3.0 * x * x } else { 0.0 };
        let since_shut = (self.phase - open).rem_euclid(1.0);
        let flow = naive + 0.5 * rounded(since_shut, step);
        let loud = if self.weak { 1.0 - 0.85 * growl } else { 1.0 };

        self.phase += step;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
            self.weak = !self.weak;
        }
        // A soft voice has less of the high overtones as well.
        let cutoff = 500.0 * 2f32.powf(4.5 * effort);
        // `step` is the pitch over the rate, so the rate is not needed. The cutoff follows
        // the pitch: it is where it says for a note of 110 Hz.
        let follows = (cutoff / 110.0 * step * TAU).min(1.0);
        self.tilt += follows * (flow * loud - self.tilt);
        self.tilt
    }
}

/// One resonance: it rings at `hz`, and `wide` is how many Hz wide the peak is. What is far
/// below the peak passes as it is.
#[derive(Clone, Copy, Debug, Default)]
pub struct Resonance {
    a: f32,
    b: f32,
    c: f32,
    y1: f32,
    y2: f32,
}

impl Resonance {
    pub fn set(&mut self, hz: f32, wide: f32, rate: f32) {
        let hz = hz.clamp(20.0, 0.45 * rate);
        self.c = -(-TAU * wide / rate).exp();
        self.b = 2.0 * (-PI * wide / rate).exp() * (TAU * hz / rate).cos();
        self.a = 1.0 - self.b - self.c;
    }

    pub fn next(&mut self, x: f32) -> f32 {
        let y = self.a * x + self.b * self.y1 + self.c * self.y2;
        (self.y2, self.y1) = (self.y1, y);
        y
    }

    pub fn clear(&mut self) {
        (self.y1, self.y2) = (0.0, 0.0);
    }
}

/// How many resonances the mouth has.
pub const RESONANCES: usize = 5;

/// How the mouth is held, on top of the sound that is being sung. All but `whistle` are
/// from 0 to 1. At the middle `open`, `front` and `round` change nothing.
#[derive(Clone, Copy, Debug)]
pub struct Mouth {
    /// The length of the throat: every resonance is lower in a longer one. `MAN` is a man,
    /// the middle is a woman, and a child is smaller still.
    pub size: f32,
    /// The jaw: open lifts the first resonance, as in "ah". Shut lowers it, as in "ee".
    pub open: f32,
    /// The tongue: to the front lifts the second resonance, as in "ee". To the back
    /// lowers it, as in "oo".
    pub front: f32,
    /// The lips: rounded lowers the second and the third resonance.
    pub round: f32,
    /// How far the second and the third resonance are pulled together into one narrow
    /// peak, which picks out one overtone of the voice as a whistle.
    pub overtone: f32,
    /// The pitch that peak is at, in Hz.
    pub whistle: f32,
}

/// The `size` of a man, whose mouth the table of sounds is for.
pub const MAN: f32 = 0.68;

impl Default for Mouth {
    fn default() -> Self {
        Self { size: MAN, open: 0.5, front: 0.5, round: 0.5, overtone: 0.0, whistle: 1000.0 }
    }
}

impl Mouth {
    /// Where each resonance sits and how wide it is, in Hz, for a sound whose first three
    /// resonances the table has at `at`.
    pub fn resonances(&self, at: [f32; 3]) -> [(f32, f32); RESONANCES] {
        let size = 2f32.powf((MAN - self.size) * 1.3);
        let turned = |by: f32, octaves: f32| 2f32.powf((by - 0.5) * octaves);
        let first = at[0] * turned(self.open, 1.2);
        let second = at[1] * turned(self.front, 1.2) / turned(self.round, 0.5);
        let third = at[2] / turned(self.round, 0.3);
        let pulled = |from: f32| from + (self.whistle / size - from) * self.overtone;
        let narrow = |wide: f32| wide + (45.0 - wide) * self.overtone;
        [
            (first * size, 80.0),
            (pulled(second) * size, narrow(100.0)),
            (pulled(third) * size, narrow(160.0)),
            (3500.0 * size, 250.0),
            (4500.0 * size, 300.0),
        ]
    }

    /// How much quieter the voice is made, so that the peak of the overtone is not louder
    /// than the range.
    pub fn level(&self) -> f32 {
        1.0 - 0.9 * self.overtone
    }
}

/// One of the sounds of speech, as the voice makes it.
#[derive(Clone, Copy, Debug)]
pub struct Speech {
    pub name: &'static str,
    /// Where the first three resonances of the mouth sit for it, in Hz, for a man. A sound
    /// with 0 here leaves the mouth where the sound after it has it: "h".
    pub at: [f32; 3],
    /// Where they move to by the end of it, for a vowel that is two vowels in one, as in
    /// "my". For the other sounds it is the same as `at`.
    pub then: [f32; 3],
    /// How loud the buzz of the voice is in it, from 0 to 1.
    pub voiced: f32,
    /// Noise made at a narrow place in the mouth, as in "s": how loud it is, the pitch it
    /// is round, in Hz, and how narrow the band is.
    pub hiss: f32,
    pub hiss_at: f32,
    pub hiss_narrow: f32,
    /// Noise of breath through the whole mouth, as in "h" and after "p", "t" and "k".
    pub breath: f32,
    /// How much of it goes through the nose, as "m" does.
    pub nose: f32,
    /// How long it lasts as a consonant, in ms.
    pub ms: f32,
    /// How long the mouth is shut first, in ms, for a sound that is let out all at once,
    /// as "t" is.
    pub shut_ms: f32,
}

const fn vowel(name: &'static str, at: [f32; 3], then: [f32; 3]) -> Speech {
    Speech {
        name,
        at,
        then,
        voiced: 1.0,
        hiss: 0.0,
        hiss_at: 1000.0,
        hiss_narrow: 1.0,
        breath: 0.0,
        nose: 0.0,
        ms: 0.0,
        shut_ms: 0.0,
    }
}

/// A consonant that is voiced and has no noise: "l", "m".
const fn soft(name: &'static str, at: [f32; 3], nose: f32, ms: f32) -> Speech {
    Speech { voiced: 0.85, nose, ms, ..vowel(name, at, at) }
}

/// A consonant with noise in it. `shut_ms` is 0 for one that can be held, as "s" can.
const fn noisy(
    name: &'static str,
    at: [f32; 3],
    voiced: f32,
    (hiss, hiss_at, hiss_narrow): (f32, f32, f32),
    breath: f32,
    (shut_ms, ms): (f32, f32),
) -> Speech {
    Speech { voiced, hiss, hiss_at, hiss_narrow, breath, ms, shut_ms, ..vowel(name, at, at) }
}

/// A breath in, at its loudest: air through a mouth that is wide open, and a soft, wide hiss
/// over it. It is no sound of speech, and a word cannot have it. `ms` is how
/// long it lasts where there is the time.
pub const BREATH_IN: Speech = noisy("breath in", [800.0, 1350.0, 2500.0], 0.0, (0.45, 4500.0, 0.5), 1.3, (0.0, 200.0));
/// How loud the breath out is that ends a vowel before a breath in, next to the breath of
/// "h" in `Speech`, and how long it takes to die away, in ms.
pub const BREATH_OUT: (f32, f32) = (1.0, 90.0);

/// The sounds of speech. The first `VOWELS` are the vowels.
pub const VOWELS: usize = 15;

#[rustfmt::skip]
pub const SPEECH: [Speech; 39] = [
    vowel("ee", [270.0, 2290.0, 3010.0], [270.0, 2290.0, 3010.0]),
    vowel("i", [390.0, 1990.0, 2550.0], [390.0, 1990.0, 2550.0]),
    vowel("e", [530.0, 1840.0, 2480.0], [530.0, 1840.0, 2480.0]),
    vowel("a", [660.0, 1720.0, 2410.0], [660.0, 1720.0, 2410.0]),
    vowel("ah", [730.0, 1090.0, 2440.0], [730.0, 1090.0, 2440.0]),
    vowel("aw", [570.0, 840.0, 2410.0], [570.0, 840.0, 2410.0]),
    vowel("uu", [440.0, 1020.0, 2240.0], [440.0, 1020.0, 2240.0]),
    vowel("oo", [300.0, 870.0, 2240.0], [300.0, 870.0, 2240.0]),
    vowel("uh", [620.0, 1200.0, 2390.0], [620.0, 1200.0, 2390.0]),
    vowel("er", [490.0, 1350.0, 1690.0], [490.0, 1350.0, 1690.0]),
    vowel("ay", [500.0, 1880.0, 2500.0], [350.0, 2150.0, 2700.0]),
    vowel("eye", [730.0, 1090.0, 2440.0], [400.0, 1950.0, 2550.0]),
    vowel("oy", [570.0, 840.0, 2410.0], [400.0, 1950.0, 2550.0]),
    vowel("ow", [720.0, 1250.0, 2440.0], [440.0, 1020.0, 2240.0]),
    vowel("oh", [550.0, 950.0, 2400.0], [370.0, 880.0, 2300.0]),
    noisy("p", [300.0, 900.0, 2300.0], 0.0, (0.4, 1000.0, 0.7), 1.0, (60.0, 30.0)),
    noisy("b", [250.0, 900.0, 2300.0], 0.3, (0.25, 1000.0, 0.7), 0.0, (50.0, 12.0)),
    noisy("t", [300.0, 1750.0, 2700.0], 0.0, (0.7, 4500.0, 1.5), 1.0, (55.0, 30.0)),
    noisy("d", [250.0, 1750.0, 2700.0], 0.3, (0.35, 4500.0, 1.5), 0.0, (45.0, 12.0)),
    noisy("k", [300.0, 2100.0, 2500.0], 0.0, (0.9, 2000.0, 2.5), 1.0, (55.0, 35.0)),
    noisy("g", [250.0, 2100.0, 2500.0], 0.3, (0.45, 2000.0, 2.5), 0.0, (45.0, 15.0)),
    noisy("f", [350.0, 1100.0, 2300.0], 0.0, (0.15, 6000.0, 0.5), 0.0, (0.0, 90.0)),
    noisy("v", [300.0, 1100.0, 2300.0], 0.6, (0.08, 6000.0, 0.5), 0.0, (0.0, 60.0)),
    noisy("th", [300.0, 1500.0, 2600.0], 0.0, (0.1, 7000.0, 0.5), 0.0, (0.0, 80.0)),
    noisy("dh", [300.0, 1500.0, 2600.0], 0.6, (0.05, 7000.0, 0.5), 0.0, (0.0, 50.0)),
    noisy("s", [320.0, 1700.0, 2700.0], 0.0, (0.75, 6500.0, 2.0), 0.0, (0.0, 100.0)),
    noisy("z", [300.0, 1700.0, 2700.0], 0.6, (0.45, 6500.0, 2.0), 0.0, (0.0, 75.0)),
    noisy("sh", [300.0, 1900.0, 2500.0], 0.0, (0.7, 2800.0, 1.5), 0.0, (0.0, 100.0)),
    noisy("zh", [300.0, 1900.0, 2500.0], 0.6, (0.4, 2800.0, 1.5), 0.0, (0.0, 70.0)),
    noisy("h", [0.0, 0.0, 0.0], 0.0, (0.0, 1000.0, 1.0), 0.8, (0.0, 60.0)),
    noisy("ch", [300.0, 1850.0, 2600.0], 0.0, (0.9, 3000.0, 1.5), 0.0, (45.0, 70.0)),
    noisy("j", [250.0, 1850.0, 2600.0], 0.4, (0.55, 3000.0, 1.5), 0.0, (40.0, 55.0)),
    soft("m", [250.0, 1000.0, 2200.0], 1.0, 70.0),
    soft("n", [250.0, 1700.0, 2600.0], 1.0, 65.0),
    soft("ng", [250.0, 2200.0, 2500.0], 1.0, 75.0),
    soft("l", [360.0, 1100.0, 2800.0], 0.0, 60.0),
    soft("r", [330.0, 1100.0, 1500.0], 0.0, 60.0),
    soft("w", [300.0, 650.0, 2200.0], 0.0, 55.0),
    soft("y", [270.0, 2200.0, 3000.0], 0.0, 50.0),
];
