//! A piano note, worked out from a model and not from a recording.
//!
//! A key has one, two or three strings. Each string is a loop as long as one turn of its
//! note, in which the sound goes round and loses a little each time, as the plucked string
//! is. A piano needs three things more:
//!
//! - **The hammer.** The loop is cut where the hammer strikes. A hammer is a weight with
//!   felt on it, and the felt gets harder the more it is pressed. It is thrown at the string,
//!   feels the string give way under it and come back, and is thrown off again. A harder
//!   blow is over sooner, so the note is brighter and not only louder.
//! - **Stiffness.** A piano string is stiff, so its overtones are sharp, and the higher ones
//!   more so. Filters in the loop hold the low tones back for longer than the high ones.
//! - **The bridge.** The strings of a key end on one bridge. They move it, and it moves
//!   them. What they do together moves the bridge a lot and dies away fast: that is the loud
//!   start of a note. What they do against each other hardly moves it, and rings on for a
//!   long time. What is heard of a note is the movement of the bridge.
//!
//! The figures for each key (how sharp its overtones are, how far it is tuned from equal
//! temperament, how fast it dies away) were measured in recordings of single notes of a
//! grand piano. Those of the hammers are from Chaigne and Askenfelt (1994).

use crate::string::Hold;
use std::f64::consts::{PI, TAU};

/// The most strings a key has.
pub const STRINGS: usize = 3;
/// The most filters in a row that make a string stiff.
const STAGES: usize = 12;
/// The lowest pitch a string can be tuned to, in Hz.
const LOWEST_HZ: f32 = 20.0;
/// A note is quiet when what is heard of it has stayed below this. A loud note starts at
/// about 0.5. It has to stay below for longer while the key is held, since the strings of a
/// key can all but cancel for a moment and come back.
const QUIET: f32 = 1e-4;
const QUIET_S: f32 = 0.5;
const QUIET_DAMPED_S: f32 = 0.05;
/// The bridge gives way less to slow movement than to fast: below this, in Hz, less and less.
/// So the low tones of a string stay in it for long and are heard little, as measured.
const BRIDGE_HZ: f32 = 300.0;
/// It also gives way less to the high tones of a string than to the low: above this, in Hz,
/// less and less. So the overtones of a note stay in the strings and ring on, as measured,
/// and are not gone a moment after the blow as those of a plucked string are. The board
/// gives high tones to the air well, so no less of them is heard. The two pitches are for
/// `Blow::sing` at 0 and at 1.
const SING_HZ: [f32; 2] = [3000.0, 53.0];
/// The hammer is on its way back when it is this far from the string, in m.
const GONE: f64 = 5e-4;
/// The way from the hammer to the near end of a string and back is not shorter than this,
/// in frames.
const SHORTEST: f64 = 1.2;
/// A key above this note has no damper: its strings ring on when it is let go.
pub const LAST_DAMPER: f32 = 90.5;

/// How sharp the overtones of a key are: overtone n is at n times the first tone times
/// the square root of (1 + B n n) / (1 + B), and this is B.
const SHARP: [(f32, f32); 9] = [
    (21.0, 3.4e-4),
    (24.0, 2.4e-4),
    (36.0, 1.24e-4),
    (48.0, 1.16e-4),
    (60.0, 3.15e-4),
    (72.0, 1.12e-3),
    (84.0, 2.6e-3),
    (96.0, 7.7e-3),
    (108.0, 2.0e-2),
];
/// How far the first tone of a key is from equal temperament, in cents. A piano is tuned so
/// that its sharp overtones agree from one octave to the next.
const STRETCH: [(f32, f32); 9] = [
    (21.0, -20.0),
    (24.0, -16.0),
    (36.0, -3.0),
    (48.0, -1.0),
    (60.0, 0.0),
    (72.0, 0.0),
    (84.0, 4.0),
    (96.0, 13.0),
    (108.0, 33.0),
];
/// The hammer, for one string: its weight in kg, how hard its felt is, and the power by
/// which the felt gets harder as it is pressed.
///
/// In the top octave the hammer stays on the string for about as long as the string takes
/// for one turn. If it stays for one and a half turns, it takes the first tone of the note
/// out again, and one key in a few is weak and thin. So the hammers there are light and
/// their felt is hard: then the time is set by the short end of the string, and is nearly
/// the same for a soft blow and a hard one. With these, the keys are even at every speed
/// of the hammer, and the top keys get louder with the blow by about as much as measured.
const HAMMER_KG: [(f32, f32); 5] = [(21.0, 5.5e-3), (36.0, 4.9e-3), (60.0, 2.97e-3), (96.0, 1.7e-3), (108.0, 0.87e-3)];
const FELT: [(f32, f32); 6] =
    [(21.0, 1.5e8), (36.0, 4.0e8), (60.0, 4.5e9), (84.0, 1.65e11), (96.0, 1.0e13), (108.0, 1.0e14)];
const FELT_POWER: [(f32, f32); 5] = [(21.0, 2.2), (36.0, 2.3), (60.0, 2.5), (96.0, 3.0), (108.0, 3.0)];
/// How hard a string is to move: the force that moves it at 1 m/s one way, in kg/s.
const HEAVY: [(f32, f32); 5] = [(21.0, 10.0), (36.0, 3.72), (60.0, 2.06), (96.0, 1.97), (108.0, 1.9)];
/// Where the hammer strikes, as a share of the length of the string.
const STRIKE_AT: [(f32, f32); 3] = [(21.0, 0.12), (84.0, 0.12), (108.0, 0.07)];
/// How fast a string by itself dies away, in dB a second, before what is added for its
/// higher tones.
const LOSS_DB: [(f32, f32); 8] =
    [(21.0, 0.6), (36.0, 0.7), (48.0, 1.0), (60.0, 2.5), (72.0, 3.5), (84.0, 5.0), (96.0, 4.0), (108.0, 50.0)];
/// How much faster its higher tones die away: this times the square of their turning speed
/// (in radians a second) is added, in nepers a second. In the high keys a tone above 4 kHz
/// is gone in a tenth of a second.
const HIGH_LOSS: [(f32, f32); 4] = [(21.0, 5e-9), (48.0, 6e-9), (60.0, 8e-9), (72.0, 1.0e-8)];
/// How fast the strings of a key die away when they move together, through the bridge, in
/// dB a second, for tones well above `BRIDGE_HZ`.
const BRIDGE_DB: [(f32, f32); 8] =
    [(21.0, 8.0), (36.0, 12.0), (48.0, 25.0), (60.0, 60.0), (72.0, 65.0), (84.0, 50.0), (96.0, 9.0), (108.0, 9.0)];
/// How far apart the strings of a key are tuned, in cents.
const APART: [(f32, f32); 4] = [(21.0, 0.4), (60.0, 0.64), (84.0, 0.6), (96.0, 0.4)];
/// How much of the movement of the bridge is heard, in dB, so that each key is as loud as
/// it was measured to be. The board gives the high tones to the air better than the low.
const LEVEL_DB: [(f32, f32); 10] = [
    (21.0, 18.6),
    (36.0, 17.4),
    (48.0, 18.3),
    (60.0, 17.7),
    (72.0, 21.9),
    (84.0, 24.7),
    (90.0, 32.0),
    (96.0, 40.3),
    (102.0, 40.2),
    (108.0, 44.2),
];
/// How much the bridge feels of a string that moves from side to side, next to one that
/// moves up and down.
const SIDEWAYS: f32 = 0.3;
/// A hammer that is lighter than this knocks on the board as one of this weight, in kg.
const KNOCKS_AS_KG: f32 = 2.0e-3;
/// The knock of the hammer: how much of its force goes into the board.
const KNOCK: f32 = 0.006;
/// How long a string takes to die away under its damper (to fall by 60 dB), in seconds.
const DAMPED_S: [(f32, f32); 3] = [(21.0, 0.6), (60.0, 0.25), (90.0, 0.15)];

/// A delay of a set number of frames: what is put in comes out that many frames later.
#[derive(Default)]
struct Ring {
    kept: Box<[f32]>,
    frames: usize,
    at: usize,
}

impl Ring {
    /// Room for a delay of up to `most` frames. This allocates.
    #[allow(clippy::disallowed_macros)]
    fn new(most: usize) -> Self {
        Self { kept: vec![0.0; most.max(1)].into(), frames: most.max(1), at: 0 }
    }

    /// Sets how long the delay is, and forgets what was in it.
    fn set(&mut self, frames: usize) {
        (self.frames, self.at) = (frames.clamp(1, self.kept.len()), 0);
        self.kept.fill(0.0);
    }

    /// What comes out now. It is to be read before the next frame is put in.
    fn out(&self) -> f32 {
        self.kept[self.at]
    }

    fn put(&mut self, x: f32) {
        self.kept[self.at] = x;
        self.at += 1;
        if self.at == self.frames {
            self.at = 0;
        }
    }
}

/// The value at a note, from a table of values at some notes: on a straight line between two
/// of them, and the same beyond the ends.
fn line(table: &[(f32, f32)], note: f32) -> f32 {
    let Some(above) = table.iter().position(|(at, _)| note <= *at) else { return table[table.len() - 1].1 };
    let Some(below) = above.checked_sub(1) else { return table[0].1 };
    let ((from, a), (to, b)) = (table[below], table[above]);
    a + (note - from) / (to - from) * (b - a)
}

/// As `line`, for a value that goes over a wide range: it changes by the same share from each
/// note to the next.
fn curve(table: &[(f32, f32)], note: f32) -> f32 {
    let Some(above) = table.iter().position(|(at, _)| note <= *at) else { return table[table.len() - 1].1 };
    let Some(below) = above.checked_sub(1) else { return table[0].1 };
    let ((from, a), (to, b)) = (table[below], table[above]);
    a * (b / a).powf((note - from) / (to - from))
}

/// What a key of a piano is like.
#[derive(Clone, Copy, Debug)]
pub struct Key {
    /// The number of its note. A note between two keys is a key between them.
    pub note: f32,
    /// How far it is tuned from equal temperament, in cents.
    pub stretch: f32,
    /// How many strings it has.
    pub strings: usize,
    /// How sharp its overtones are (B).
    pub sharp: f32,
    pub hammer_kg: f32,
    pub felt: f32,
    pub felt_power: f32,
    pub heavy: f32,
    pub strike_at: f32,
    pub loss_db: f32,
    pub high_loss: f32,
    pub bridge_db: f32,
    pub apart: f32,
    /// How long it rings under its damper, in seconds. None for a key with no damper.
    pub damped_s: Option<f32>,
    /// How much of the movement of its bridge is heard.
    pub level: f32,
}

impl Key {
    pub fn of(note: f32) -> Self {
        Self {
            note,
            stretch: line(&STRETCH, note),
            strings: if note < 28.5 {
                1
            } else if note < 46.5 {
                2
            } else {
                3
            },
            sharp: curve(&SHARP, note),
            hammer_kg: curve(&HAMMER_KG, note),
            felt: curve(&FELT, note),
            felt_power: line(&FELT_POWER, note),
            heavy: curve(&HEAVY, note),
            strike_at: line(&STRIKE_AT, note),
            loss_db: curve(&LOSS_DB, note),
            high_loss: curve(&HIGH_LOSS, note),
            bridge_db: curve(&BRIDGE_DB, note),
            apart: line(&APART, note),
            damped_s: (note < LAST_DAMPER).then(|| curve(&DAMPED_S, note)),
            level: 10f32.powf(line(&LEVEL_DB, note) / 20.0),
        }
    }
}

/// The filter that takes more of the high tones of a string each time round: its pole, for
/// a first tone of `hz`.
pub(crate) fn loss_pole(rate: f64, hz: f64, high_loss: f64) -> f64 {
    let q = 2.0 * high_loss * rate * rate / hz;
    ((2.0 * q + 1.0) - (4.0 * q + 1.0).sqrt()) / (2.0 * q)
}

/// How many frames that filter holds a tone back, that turns through `w` in a frame.
pub(crate) fn loss_frames(pole: f64, w: f64) -> f64 {
    (pole * w.sin()).atan2(1.0 - pole * w.cos()) / w
}

/// The overtones that the fit of the filters looks at, and the coefficients it starts from.
const LOOKED_AT: [usize; 13] = [2, 3, 4, 5, 6, 8, 10, 12, 16, 20, 24, 32, 40];
const ROW: [f64; 14] =
    [-0.05, -0.1, -0.16, -0.24, -0.33, -0.44, -0.55, -0.66, -0.76, -0.84, -0.9, -0.94, -0.965, -0.98];

/// For each note, the filters that make its strings as stiff as they are: how many, and
/// their coefficient. Worked out once for a sample rate.
pub struct Stiffness {
    of: [(f32, u8); 128],
}

impl Default for Stiffness {
    /// No filters: strings that are not stiff.
    fn default() -> Self {
        Self { of: [(0.0, 0); 128] }
    }
}

impl Stiffness {
    /// This takes some ms, so it is for setting up and not for playing.
    pub fn new(rate: f32) -> Self {
        let mut of = [(0.0, 0); 128];
        for (note, of) in of.iter_mut().enumerate() {
            *of = Self::fit(rate as f64, note as f32);
        }
        Self { of }
    }

    /// How far the overtones of a note are from where a stiff string has them, with `stages`
    /// filters of the coefficient `a`: the squares of the cents, the low overtones counting
    /// for more. None if the loop is too short for the filters.
    fn off(rate: f64, hz: f64, key: &Key, stages: usize, a: f64) -> Option<f64> {
        let (w1, sharp) = (TAU * hz / rate, key.sharp as f64);
        let pole = loss_pole(rate, hz, key.high_loss as f64);
        let rest = TAU / w1 - stages as f64 * Hold::frames(a, w1) - loss_frames(pole, w1);
        if rest < 4.0 {
            return None;
        }
        let whole = (rest - 0.5).floor();
        let tune = Hold::of(rest - whole, w1);
        let frames = |w: f64| whole + stages as f64 * Hold::frames(a, w) + Hold::frames(tune, w) + loss_frames(pole, w);
        let (mut off, mut last) = (0.0, 1);
        // Some of the overtones up to 3 kHz, and of the first eight at least.
        let most = ((3000.0 / hz) as usize).clamp(8, 40);
        for n in LOOKED_AT.into_iter().take_while(|n| *n <= most) {
            let want = n as f64 * w1 * ((1.0 + sharp * (n * n) as f64) / (1.0 + sharp)).sqrt();
            if want > TAU * (0.45 * rate).min(6000.0f64.max(2.2 * hz)) / rate {
                break;
            }
            // Where the loop is in step with itself n times round.
            let mut w = want;
            for _ in 0..2 {
                w = TAU * n as f64 / frames(w);
            }
            // With filters that hold too much of the loop, there is no such tone.
            if !(w > 0.0 && w < PI) {
                return None;
            }
            // It stands for the overtones between it and the one before, and a low overtone
            // counts for more than a high one.
            let cents = 1200.0 * (w / want).log2();
            off += cents * cents * (n - last) as f64 / (1.0 + 0.15 * (n - 2) as f64);
            last = n;
        }
        Some(off)
    }

    fn fit(rate: f64, note: f32) -> (f32, u8) {
        let key = Key::of(note);
        let hz = 440.0 * 2f64.powf((note as f64 - 69.0) / 12.0 + key.stretch as f64 / 1200.0);
        let stages = STAGES.min((rate / hz / 2.5) as usize);
        let off = |a: f64| Self::off(rate, hz, &key, stages, a).unwrap_or(f64::INFINITY);
        // The best of a row of coefficients, and then closer and closer to it.
        let (mut a, mut least) = (0.0, f64::INFINITY);
        for tried in ROW {
            let off = off(tried);
            if off < least {
                (a, least) = (tried, off);
            }
        }
        let mut step = 0.35;
        for _ in 0..8 {
            for near in [a - step * (1.0 + a), a + step * (1.0 + a)] {
                let off = if (-0.9999..0.0).contains(&near) { off(near) } else { f64::INFINITY };
                if off < least {
                    (a, least) = (near, off);
                }
            }
            step *= 0.7;
        }
        if least.is_finite() { (a as f32, stages as u8) } else { (0.0, 0) }
    }

    fn of(&self, note: f32) -> (f32, usize) {
        let (a, stages) = self.of[(note.round().max(0.0) as usize).min(127)];
        (a, stages as usize)
    }
}

/// Above this, in Hz, less and less of a tone was heard of the piano that was measured.
pub const LID_HZ: f32 = 1500.0;
/// How a key is struck.
#[derive(Clone, Copy)]
pub struct Blow {
    /// How fast the hammer is when it meets the string, in m/s. A soft note is under 1, and
    /// a very loud one about 5.
    pub speed: f32,
    /// How hard the felt is, as a number of times what it is on the piano that was measured.
    pub hardness: f32,
    /// How far apart the strings of the key are tuned, as a number of times the same.
    pub apart: f32,
    /// How long the note rings, as a number of times the same.
    pub ring: f32,
    /// How long the overtones ring on after the blow, from 0 to 1: see `SING_HZ`. 0.5 is as
    /// it was measured.
    pub sing: f32,
    /// The board and the lid give less of the high tones to the air: above this, in Hz, less
    /// and less. `LID_HZ` is as it was measured.
    pub lid_hz: f32,
}

#[derive(Default)]
struct OneString {
    /// The two sides of the place where the hammer strikes: the sound goes to the end of
    /// the string and back.
    short: Ring,
    long: Ring,
    /// The part of a frame that the short side is longer than its ring.
    near: Hold,
    tune: Hold,
    stiff: [Hold; STAGES],
    low: f32,
    /// How hard it pulls on the bridge, and its share of the blow of the hammer.
    weight: f32,
    share: f32,
}

/// The strings of one key and its hammer.
#[derive(Default)]
pub struct PianoNote {
    rate: f32,
    strings: [OneString; STRINGS],
    count: usize,
    stages: usize,
    /// The pitch its strings are tuned to. 0 before the first blow.
    hz: f32,
    /// The filter that takes a little of the high tones each time round, what is left of the
    /// first tone after one turn, and what is left of that under the damper.
    pole: f32,
    kept: f32,
    damped: f32,
    damper_down: bool,
    /// How much the bridge gives way to the strings, and the slow part of their pull, which it
    /// does not give way to.
    bridge: f32,
    /// How much of the movement of the bridge is heard, and of the force of the hammer.
    level: f32,
    knock: f32,
    /// What is heard, with less of its high tones.
    lid_k: f32,
    heard: f32,
    bridge_k: f32,
    slow: f32,
    /// The movement of the bridge as the strings feel it, with less of its high tones.
    top_k: f32,
    felt_by_strings: f32,
    /// The hammer: whether it is at the string, its weight, its felt, how far the felt is
    /// pressed in, how fast it moves towards the string, and the force between the two.
    at_string: bool,
    kg: f64,
    felt: f64,
    felt_power: f64,
    /// How fast a force moves the string, to each side: 1 / (2 heavy).
    gives: f64,
    pressed: f64,
    speed: f64,
    force: f64,
    /// The most that was heard of it lately, and how fast that falls: with the damper off the
    /// strings, and with it on them.
    peak: f32,
    fall: [f32; 2],
    /// What the strings were set up with, besides their pitch: how far apart they are tuned,
    /// their ring, how they sing and the lid.
    set_up: [f32; 4],
}

impl PianoNote {
    /// This allocates, so it is for setting up and not for playing.
    pub fn new(rate: f32) -> Self {
        let frames = (rate / LOWEST_HZ) as usize + 2;
        let string = || OneString { short: Ring::new(frames / 4 + 2), long: Ring::new(frames), ..OneString::default() };
        let fall = [QUIET_S, QUIET_DAMPED_S].map(|seconds| (-1.0 / (seconds * rate)).exp());
        let bridge_k = 1.0 - (-std::f32::consts::TAU * BRIDGE_HZ / rate).exp();
        Self { rate, strings: std::array::from_fn(|_| string()), fall, bridge_k, ..Self::default() }
    }

    /// Strikes the key, which sounds at `hz` (before the stretch of its tuning, by `stretch`
    /// of the whole of it). If its strings are ringing at that pitch already, they go on from
    /// where they are, as on a piano. The damper is lifted.
    pub fn strike(&mut self, key: &Key, hz: f32, stretch: f32, blow: &Blow, stiffness: &Stiffness) {
        let hz = (hz * 2f32.powf(stretch * key.stretch / 1200.0)).clamp(LOWEST_HZ, self.rate / 6.0);
        let set_up = [blow.apart, blow.ring, blow.sing, blow.lid_hz];
        if hz != self.hz || set_up != self.set_up {
            self.tune(key, hz, blow, stiffness);
            self.set_up = set_up;
        }
        self.damper_down = false;
        let power = key.felt_power as f64;
        (self.kg, self.felt, self.felt_power) = (key.hammer_kg as f64, (key.felt * blow.hardness) as f64, power);
        self.gives = 0.5 / key.heavy as f64;
        (self.at_string, self.pressed, self.speed, self.force) = (true, 0.0, blow.speed.max(0.0) as f64, 0.0);
        // Its sound is not at the bridge yet.
        self.peak = self.peak.max(2.0 * QUIET);
    }

    /// The strings are still at the next strike, whatever they were doing: for a note that was
    /// cut off, and not left to die away.
    pub fn forget(&mut self) {
        self.hz = 0.0;
    }

    /// Sets the strings up for a pitch. What they were doing is forgotten.
    fn tune(&mut self, key: &Key, hz: f32, blow: &Blow, stiffness: &Stiffness) {
        let rate = self.rate as f64;
        let (a, stages) = stiffness.of(key.note);
        // A loop that is too short for its filters goes without them.
        let room =
            rate / hz as f64 - loss_frames(loss_pole(rate, hz as f64, key.high_loss as f64), TAU * hz as f64 / rate);
        let stages =
            if room - stages as f64 * Hold::frames(a as f64, TAU * hz as f64 / rate) < 3.5 { 0 } else { stages };
        self.hz = hz;
        self.stages = stages;
        let ring = blow.ring.max(0.01) as f64;
        // A bridge that gives way less moves less, and is heard as loud all the same.
        // The light hammers of the top keys knock as loud as the heavier ones below them.
        let knock = KNOCK * 2.0 * key.heavy * (KNOCKS_AS_KG / key.hammer_kg).max(1.0);
        self.knock = knock;
        let pole = loss_pole(rate, hz as f64, key.high_loss as f64);
        self.pole = pole as f32;
        // A string moves up and down, as the hammer strikes it, and from side to side, which
        // the bridge hardly feels: that movement dies away slowly, and is what is heard of
        // a note after its loud start. The last string of a key stands for it. A key with
        // one string has a second for it, which the hammer moves less.
        let one = key.strings == 1;
        self.count = key.strings.max(2);
        let mut weights = [1.0; STRINGS];
        weights[self.count - 1] = SIDEWAYS;
        let shares: [f32; STRINGS] = if one { [1.0, 0.5, 0.0] } else { [1.0, 0.9, 1.08] };
        let apart = [0.0, 1.0, -0.8].map(|of| of * key.apart * blow.apart);
        let count = self.count;
        // Where the bridge gives way to the strings, it also holds them back a little, most
        // for tones near `BRIDGE_HZ`. The loop is made shorter by as much.
        let together = 10f64.powf(-(key.bridge_db as f64 / ring) / (20.0 * hz as f64));
        let top = SING_HZ[0] * (SING_HZ[1] / SING_HZ[0]).powf(blow.sing.clamp(0.0, 1.0));
        self.top_k = 1.0 - (-std::f32::consts::TAU * top / self.rate).exp();
        let (near, far) = (hz as f64 / BRIDGE_HZ as f64, (hz / top) as f64);
        // The first tone goes into the bridge as fast as it would if the bridge took the
        // high tones as well, and is heard as loud.
        let more = near * (1.0 + far * far) / (near + far);
        let gives = (1.0 - together) * more;
        // The first tone is heard as loud under any lid.
        let lid = blow.lid_hz.max(LOWEST_HZ);
        self.lid_k = 1.0 - (-std::f32::consts::TAU * lid / self.rate).exp();
        self.level = key.level * (ring / more) as f32 * (1.0 + (hz / lid).powi(2)).sqrt();
        let turned = (near - near * near * far) / ((1.0 + near * near) * (1.0 + far * far));
        let held_back = gives * turned / (TAU * hz as f64 / rate);
        for (n, string) in self.strings[..count].iter_mut().enumerate() {
            let hz = hz as f64 * 2f64.powf(apart[n] as f64 / 1200.0);
            let w = TAU * hz / rate;
            let rest = rate / hz - stages as f64 * Hold::frames(a as f64, w) - loss_frames(pole, w) - held_back;
            // The way from the hammer to the near end and back is seldom a whole number of
            // frames. In the top keys it is one or two frames, and a whole number would put
            // the hammer in a place of its own for every few keys.
            let short = (key.strike_at as f64 * rate / hz).max(SHORTEST);
            let short_whole = ((short - 0.5) as usize).max(1);
            string.near = Hold::with(Hold::of(short - short_whole as f64, w));
            let long = rest - short;
            let long_whole = ((long - 0.5) as usize).max(1);
            string.tune = Hold::with(Hold::of(long - long_whole as f64, w));
            string.stiff = [Hold::with(a as f64); STAGES];
            string.short.set(short_whole);
            string.long.set(long_whole);
            (string.weight, string.share, string.low) = (weights[n], shares[n], 0.0);
        }
        // What is left after one turn: what the string loses by itself, and what goes into
        // the bridge when the strings move together.
        self.kept = 10f64.powf(-(key.loss_db as f64 / ring) / (20.0 * hz as f64)) as f32;
        let pull: f32 = weights[..count].iter().map(|weight| weight * weight).sum();
        self.bridge = gives as f32 / pull;
        (self.slow, self.felt_by_strings, self.heard) = (0.0, 0.0, 0.0);
        self.damped = key.damped_s.map_or(1.0, |seconds| 10f32.powf(-3.0 / (seconds * hz)));
    }

    /// Lets the damper down on the strings, or lifts it.
    pub fn damp(&mut self, down: bool) {
        self.damper_down = down;
    }

    /// The hammer for one frame: `comes` is how fast the string comes towards it there, if
    /// nothing pushed it. Gives how fast the hammer pushes the string away, to each side.
    fn hammer(&mut self, comes: f32) -> f32 {
        let dt = 1.0 / self.rate as f64;
        // How far the felt would be pressed in with no force, and how much less for each
        // newton: the force slows the hammer and moves the string.
        let free = self.pressed + dt * (self.speed - comes as f64);
        let eases = dt * (dt / self.kg + self.gives);
        let mut force = 0.0;
        if free > 0.0 {
            let most = free / eases;
            force = self.force.clamp(0.0, most);
            for _ in 0..6 {
                let pressed = (free - eases * force).max(0.0);
                let hard = self.felt * pressed.powf(self.felt_power - 1.0);
                let slope = 1.0 + self.felt_power * eases * hard;
                force = (force - (force - hard * pressed) / slope).clamp(0.0, most);
            }
        }
        self.speed -= dt * force / self.kg;
        self.pressed = free - eases * force;
        self.force = force;
        self.at_string = self.pressed > -GONE;
        (force * self.gives) as f32
    }

    /// The next frame: what is heard of the strings, and the knock of the hammer, which is
    /// for the board.
    pub fn frame(&mut self) -> (f32, f32) {
        let count = self.count;
        let (mut from_short, mut at_bridge) = ([0.0; STRINGS], [0.0; STRINGS]);
        let mut pull = 0.0;
        for (n, string) in self.strings[..count].iter_mut().enumerate() {
            from_short[n] = -string.near.next(string.short.out());
            at_bridge[n] = string.long.out();
            pull += string.weight * at_bridge[n];
        }
        self.slow += self.bridge_k * (pull - self.slow);
        let bridge = self.bridge * (pull - self.slow);
        self.felt_by_strings += self.top_k * (bridge - self.felt_by_strings);
        let felt = self.felt_by_strings;
        let kept = self.kept * if self.damper_down { self.damped } else { 1.0 };
        let (pole, stages) = (self.pole, self.stages);
        let mut back = [0.0; STRINGS];
        for (n, string) in self.strings[..count].iter_mut().enumerate() {
            // It comes back from the bridge the other way up, less what the bridge gave way.
            string.low += (1.0 - pole) * (string.weight * felt - at_bridge[n] - string.low);
            let mut round = string.low * kept;
            for hold in &mut string.stiff[..stages] {
                round = hold.next(round);
            }
            back[n] = string.tune.next(round);
        }
        let push = if self.at_string { self.hammer(from_short[0] + back[0]) } else { 0.0 };
        for (n, string) in self.strings[..count].iter_mut().enumerate() {
            let push = push * string.share;
            string.short.put(back[n] + push);
            string.long.put(from_short[n] + push);
        }
        self.heard += self.lid_k * (bridge * self.level - self.heard);
        let heard = self.heard;
        self.peak = (self.peak * self.fall[self.damper_down as usize]).max(heard.abs());
        (heard, push * self.knock)
    }

    /// Nothing is heard of the strings any more, and the hammer is away.
    pub fn quiet(&self) -> bool {
        !self.at_string && self.peak < QUIET
    }
}

/// A board of wood that rings for a short time with all that moves it: a few delays that
/// feed each other. One with long delays that rings for seconds stands for all the strings
/// of a piano with their dampers lifted.
pub struct Board {
    lines: [Ring; 8],
    frames: [usize; 8],
    kept: [f32; 8],
    low: [f32; 8],
    pole: f32,
}

impl Board {
    /// A board with these delays in ms, that takes `seconds` to die away, its high tones
    /// sooner the higher `dull` is (the pole of a filter). This allocates.
    pub fn new(rate: f32, ms: [f32; 8], seconds: f32, dull: f32) -> Self {
        let frames = ms.map(|ms| ((ms * 0.001 * rate) as usize).max(2));
        Self {
            lines: frames.map(Ring::new),
            frames,
            kept: frames.map(|frames| 10f32.powf(-3.0 * frames as f32 / (seconds * rate))),
            low: [0.0; 8],
            pole: dull,
        }
    }

    /// Changes how long it rings.
    pub fn ring(&mut self, rate: f32, seconds: f32) {
        self.kept = self.frames.map(|frames| 10f32.powf(-3.0 * frames as f32 / (seconds * rate)));
    }

    /// The next frame of each side, with `x` moving the board.
    pub fn frame(&mut self, x: f32) -> [f32; 2] {
        let out: [f32; 8] = std::array::from_fn(|n| self.lines[n].out());
        let all: f32 = out.iter().sum();
        for (((line, low), out), kept) in self.lines.iter_mut().zip(&mut self.low).zip(out).zip(self.kept) {
            // Each delay is fed by all of them, in a way that loses nothing.
            let fed = (out - 0.25 * all) * kept;
            *low += (1.0 - self.pole) * (fed - *low);
            line.put(x + *low);
        }
        [0.5 * (out[0] - out[2] + out[4] - out[6]), 0.5 * (out[1] - out[3] + out[5] - out[7])]
    }
}
