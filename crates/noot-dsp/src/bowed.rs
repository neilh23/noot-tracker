//! A string under a bow, and the body of a bowed instrument: the parts of the violin, the
//! viola, the cello and the double bass. All of it is worked out, and nothing is recorded.
//!
//! The string is a loop of sound that is cut where the bow touches it: a short side to the
//! bridge and a long side to the finger. In every frame the bow either holds the string, which
//! then moves with it, or the string slips back under it. Which of the two is worked out from
//! how hard the bow presses and how well rosin holds. That is all that makes the tone: the
//! string is held for most of a turn and flies back once, as on a real instrument.
//!
//! The string flies back in an instant, so its sound has overtones far above what can be
//! heard. At the rate of the sound card these would fold back down as false tones under a
//! high note. So all but the low notes are worked out at four times that rate.

use crate::piano::{loss_frames, loss_pole};
use crate::string::Hold;
use crate::{Band, Filter, HIGH, Oversampler, TIMES};

/// How well rosin holds a string that does not slide under the bow, how well one that slides
/// fast, and the speed of sliding, in m/s, at which it is half way between the two.
const STICKS: f32 = 0.8;
const SLIDES: f32 = 0.3;
const SLIP_SPEED: f32 = 0.2;
/// The lowest and the highest note a string can be set to: the lowest in Hz, the highest as
/// the fewest frames one turn of it may take.
const LOWEST_HZ: f32 = 28.0;
const SHORTEST_TURN: f32 = 12.0;
/// The bow is never further from the bridge than this share of the part of the string that
/// sounds. High on a string a player moves the bow towards the bridge: half as fast as the
/// part that sounds gets shorter. Further out the string does not fly back cleanly.
const FURTHEST_BOW: f32 = 0.14;
/// A finger plucks a string further from the bridge than a bow is: this share of the open
/// string, and never more than this share of the part that sounds.
const PLUCKED_AT: f32 = 0.2;
const FURTHEST_PLUCK: f32 = 0.42;
/// The short side of the string is not shorter than this, in frames.
const SHORTEST_SIDE: f64 = 1.3;
/// A body gives less and less of what is below this share of the pitch of its lowest string.
const UNDER_THE_LOWEST: f32 = 0.7;
/// A note whose turn is shorter than this many frames of the sound card is worked out at
/// the fast rate. The false tones of a lower note are too quiet to hear.
const SLOW_TURN: f32 = 400.0;
/// A string is quiet when the bridge has moved less than this for a while.
const QUIET: f32 = 1e-5;
const QUIET_S: f32 = 0.02;

/// A delay with room for a set number of frames, read at any place between two frames.
#[derive(Default)]
struct Line {
    kept: Box<[f32]>,
    at: usize,
}

impl Line {
    /// Room for a delay of up to `most` frames. This allocates.
    #[allow(clippy::disallowed_macros)]
    fn new(most: usize) -> Self {
        Self { kept: vec![0.0; (most + 4).next_power_of_two()].into(), at: 0 }
    }

    fn put(&mut self, x: f32) {
        self.at = (self.at + 1) & (self.kept.len() - 1);
        self.kept[self.at] = x;
    }

    /// What was put in `frames` puts ago. The last one is 0 ago.
    fn ago(&self, frames: usize) -> f32 {
        self.kept[(self.at + self.kept.len() - frames) & (self.kept.len() - 1)]
    }

    /// The same for a place between two frames, on a curve through the four frames around it.
    /// `frames` is 1 or more.
    fn read(&self, frames: f32) -> f32 {
        let whole = frames as usize;
        let x = frames - whole as f32;
        let [a, b, c, d] = [whole - 1, whole, whole + 1, whole + 2].map(|ago| self.ago(ago));
        let (below, above) = ((x + 1.0) * (x - 1.0), x * (x - 2.0));
        (d * x * below - a * (x - 1.0) * above) / 6.0 + (b * below * (x - 2.0) - c * (x + 1.0) * above) / 2.0
    }

    fn fill(&mut self, x: f32) {
        self.kept.fill(x);
    }
}

/// What a string is set to for a note.
#[derive(Clone, Copy, Debug)]
pub struct Stop {
    /// The pitch of the note, in Hz.
    pub hz: f32,
    /// The pitch of the string with no finger on it.
    pub open_hz: f32,
    /// How far the bow is from the bridge, as a share of the open string.
    pub bow_at: f32,
    /// A finger plucks it: it is touched further from the bridge than a bow would be.
    pub plucked: bool,
    /// How fast the string dies away by itself, in dB a second.
    pub loss_db: f32,
    /// What each turn takes of the higher tones: this many dB times the square of the
    /// number of the tone.
    pub high_db: f32,
    /// How much a finger on the string takes each time the sound comes back from it, in dB.
    pub finger_db: f32,
}

/// One string with its bow.
#[derive(Default)]
pub struct BowedString {
    /// The rate of the sound card, and how many times that rate the string runs at for
    /// the note it is set to.
    card: f32,
    times: usize,
    down: Oversampler,
    /// The rate the string runs at.
    rate: f32,
    to_bridge: Line,
    to_finger: Line,
    /// The whole frames of the short side, and the part of a frame that is left.
    bridge_frames: usize,
    near: Hold,
    /// The frames of the long side, and the frames of a turn that are not in it.
    finger_frames: f32,
    elsewhere: f32,
    /// The losses at the bridge: what is kept of all tones, and the filter for the high ones.
    kept: f32,
    pole: f32,
    low: f32,
    /// What is kept at the finger, and with the string let go.
    at_finger: f32,
    let_go: f32,
    /// The share of the part that sounds between the bow and the bridge.
    share: f32,
    slipping: bool,
    /// What `grip` found in the frame before: how far the string was past what the bow can
    /// hold, and whether it could still slide (both as the numbers `c` and `root` there).
    over: f32,
    root: f32,
    /// How hard a string that a finger has pulled aside pushes on the bridge, and how much
    /// of that is left a frame later.
    pulled: f32,
    pulled_fall: f32,
    seed: u32,
    peak: f32,
    fall: f32,
}

impl BowedString {
    /// A string for the rate of the sound card. This allocates.
    pub fn new(rate: f32) -> Self {
        // Room for the longest turn at the fast rate: a finger can slide from a high note,
        // which is worked out at that rate, down to the lowest.
        let most = (rate * TIMES as f32 / LOWEST_HZ) as usize + 8;
        Self {
            card: rate,
            times: 1,
            rate,
            to_bridge: Line::new(most / 2),
            to_finger: Line::new(most),
            let_go: 1.0,
            seed: 0x2545_f491,
            ..Self::default()
        }
    }

    /// Sets the string for a note. What rings in it goes on.
    pub fn stop(&mut self, stop: &Stop) {
        self.times = if self.card / stop.hz < SLOW_TURN { TIMES } else { 1 };
        self.rate = self.card * self.times as f32;
        self.fall = (-1.0 / (QUIET_S * self.rate)).exp();
        let rate = self.rate as f64;
        let hz = (stop.hz.max(LOWEST_HZ) as f64).min(rate / SHORTEST_TURN as f64);
        let turn = rate / hz;
        let open = (stop.open_hz as f64).min(hz);
        let share = if stop.plucked {
            (PLUCKED_AT as f64 * hz / open).min(FURTHEST_PLUCK as f64)
        } else {
            (stop.bow_at as f64 * (hz / open).sqrt()).min(FURTHEST_BOW as f64)
        };
        // `loss_pole` takes 343 * f * f times what it is given, in dB a second, of a tone
        // of f Hz. Here a turn is to take `high_db` times the square of the number of the tone.
        let pole = loss_pole(rate, hz, stop.high_db as f64 / (343.0 * hz));
        let w = std::f64::consts::TAU / turn;
        let short = (share * turn).max(SHORTEST_SIDE);
        let whole = ((short - 0.3) as usize).max(1);
        self.near.a = Hold::of(short - whole as f64, w) as f32;
        self.bridge_frames = whole;
        self.elsewhere = (short + loss_frames(pole, w)) as f32;
        self.pole = pole as f32;
        self.kept = 10f64.powf(-(stop.loss_db as f64) / (20.0 * hz)) as f32;
        self.at_finger = 10f32.powf(-stop.finger_db / 20.0);
        self.let_go = 1.0;
        self.bend(hz as f32);
    }

    /// Moves the pitch of the note that the string is set to, as a finger does that slides
    /// or shakes.
    pub fn bend(&mut self, hz: f32) {
        let turn = (self.rate / hz.max(LOWEST_HZ)).max(SHORTEST_TURN);
        self.finger_frames = (turn - self.elsewhere).max(2.0);
        self.share = self.elsewhere / (self.finger_frames + self.elsewhere);
    }

    /// The string is let go: it dies away in `seconds` (to a thousandth).
    pub fn let_go(&mut self, seconds: f32) {
        let turn = self.finger_frames + self.elsewhere;
        self.let_go = 10f32.powf(-3.0 * turn / (seconds.max(0.001) * self.rate));
    }

    /// The string is taken up again after it was let go.
    pub fn take_up(&mut self) {
        self.let_go = 1.0;
    }

    /// A finger pulls the string aside by `strength` and holds it there. `frame` is then
    /// called with `pull` falling from `strength` to nothing as the finger lets it slip.
    pub fn pull(&mut self, strength: f32) {
        self.to_bridge.fill(strength * (1.0 - self.share));
        self.to_finger.fill(strength * self.share);
        (self.near.x, self.near.y) = (strength * (1.0 - self.share), strength * (1.0 - self.share));
        self.low = strength * (1.0 - self.share);
        self.pulled = strength * (1.0 - self.share);
        let turn = self.finger_frames + self.elsewhere;
        self.pulled_fall = (self.kept * self.at_finger).powf(1.0 / turn);
        self.slipping = false;
    }

    /// Sets a string that is at rest into the movement of a clean tone under a bow of this
    /// speed, in m/s: held for most of a turn, and flying back once. A real string gets
    /// there within a few turns, by the hand of the player. This one is put there, because
    /// left to itself it can settle into two flights a turn (the octave), or take a second
    /// to settle.
    pub fn start(&mut self, bow: f32) {
        let turn = self.finger_frames + self.elsewhere;
        let short = self.elsewhere / turn;
        // What comes to the bow from the finger is a ramp that jumps back once a turn. It
        // starts in the middle of the time the bow holds the string.
        let high = bow / short;
        let from_finger = |frames_ago: f32| high * ((0.5 + 0.5 * short - frames_ago / turn).rem_euclid(1.0) - 0.5);
        let frames = turn as usize + 4;
        for ago in (1..=frames).rev() {
            self.to_bridge.put(from_finger(ago as f32));
            self.to_finger.put(-from_finger(ago as f32 + self.elsewhere));
        }
        let at_bridge = from_finger(self.elsewhere);
        (self.near.x, self.near.y, self.low) = (at_bridge, at_bridge, at_bridge);
        self.slipping = false;
    }

    /// A number between -1 and 1 that is different each time.
    fn chance(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        self.seed as i32 as f32 / i32::MAX as f32
    }

    /// How much the bow adds to the movement of the string where it touches it. `meets` is
    /// how the string would move there by itself, `bow` the speed of the bow and `force` how
    /// hard it presses, as the speed it could give a string that it held with all its grip.
    fn grip(&mut self, meets: f32, bow: f32, force: f32) -> f32 {
        if force <= 0.0 {
            self.slipping = true;
            return 0.0;
        }
        // What the bow must add to hold the string. The same is worked out for both ways.
        let needs = bow - meets;
        let (way, needs) = (needs.signum(), needs.abs());
        // Sliding at the speed `slide`, the bow adds `needs - slide`, and rosin gives
        // `force * (SLIDES + (STICKS - SLIDES) * SLIP_SPEED / (SLIP_SPEED + slide))`.
        let b = needs - force * SLIDES - SLIP_SPEED;
        let c = (needs - force * STICKS) * SLIP_SPEED;
        let root = b * b + 4.0 * c;
        let holds = c <= 0.0;
        let slides = root >= 0.0 && (c > 0.0 || b > 0.0);
        // A string that is held stays held for as long as the bow can hold it, and one that
        // slides goes on sliding for as long as it can. It breaks away or is caught somewhere
        // between two frames, and not on a frame. So in the frame after, it slides by the
        // share of the frame that it did slide. Without this the moment moves from turn to
        // turn of a high note by part of a frame, in a pattern, which is heard as a false
        // tone under the note.
        let slide = if slides && (!holds || self.slipping) {
            let broke = if self.slipping || self.over >= 0.0 { 1.0 } else { c / (c - self.over) };
            broke * 0.5 * (b + root.sqrt())
        } else if self.slipping && root < 0.0 && self.root > 0.0 && b > 0.0 {
            self.root / (self.root - root) * 0.5 * b
        } else {
            0.0
        };
        self.slipping = slides && (!holds || self.slipping);
        (self.over, self.root) = (c, root);
        way * (needs - slide)
    }

    /// The next frame: how the bridge is moved. `bow` is the speed of the bow in m/s, `force`
    /// how hard it presses (see `grip`), `noise` how uneven its hair is, from 0 to 1, and
    /// `pull` what a finger that plucks still holds of the string.
    pub fn frame(&mut self, bow: f32, force: f32, noise: f32, pull: f32) -> f32 {
        // The hair is as uneven at the fast rate as at the slow one: one draw for a frame
        // of the sound card.
        let force = force * (1.0 + noise * self.chance());
        if self.times == 1 {
            return self.step(bow, force, pull);
        }
        let fast = std::array::from_fn(|_| self.step(bow, force, pull));
        self.down.down(fast)
    }

    /// One frame at the rate the string runs at.
    fn step(&mut self, bow: f32, force: f32, pull: f32) -> f32 {
        // What was put into a line in the frame before this one is one frame old already.
        let at_bridge = self.near.next(self.to_bridge.ago(self.bridge_frames - 1));
        self.low += (1.0 - self.pole) * (at_bridge - self.low);
        let from_bridge = -self.kept * self.let_go * self.low;
        let from_finger = -self.at_finger * self.to_finger.read(self.finger_frames - 1.0);
        let adds = self.grip(from_bridge + from_finger, bow, force) + pull;
        self.to_bridge.put(from_finger + adds);
        self.to_finger.put(from_bridge + adds);
        // A string that was pulled aside pushes on the bridge before it is let go. That is
        // not heard, so it is taken off.
        self.pulled *= self.pulled_fall;
        let heard = at_bridge - self.pulled;
        self.peak = (self.peak * self.fall).max(heard.abs());
        heard
    }

    /// The force that makes a clean tone with a bow at this speed: the most a bow can press
    /// before the string cannot fly back any more, times `share` (well under 1).
    pub fn force_for(&self, bow: f32, share: f32) -> f32 {
        share * bow.abs() / (self.share * (STICKS - SLIDES))
    }

    pub fn quiet(&self) -> bool {
        self.peak < QUIET
    }

    /// Forgets everything that rings.
    pub fn clear(&mut self) {
        self.to_bridge.fill(0.0);
        self.to_finger.fill(0.0);
        (self.near.x, self.near.y) = (0.0, 0.0);
        (self.low, self.pulled, self.peak, self.slipping) = (0.0, 0.0, 0.0, false);
        (self.over, self.root) = (0.0, 0.0);
        self.down.clear();
    }
}

/// One thing the body of an instrument does to the sound of its strings: around `hz`, over
/// a width of `octaves`, it gives the air `db` more of it, or less.
#[derive(Clone, Copy, Debug)]
pub struct Rings {
    pub hz: f32,
    pub db: f32,
    pub octaves: f32,
}

/// The most such things a body can have.
pub const RINGS: usize = 40;

/// The wooden body of an instrument. It rings at pitches of its own, and gives the air more
/// of the tones of a string that are near one of them. It gives next to nothing of what is
/// below its lowest note.
pub struct Body {
    rings: [Band; RINGS],
    count: usize,
    lows: Filter,
}

impl Body {
    /// A body for the rate of the sound card, that gives nothing well below `lowest_hz`.
    pub fn new(rate: f32, rings: &[Rings], lowest_hz: f32) -> Self {
        let mut bands = [Band::default(); RINGS];
        let mut count = 0;
        for (band, rings) in bands.iter_mut().zip(rings.iter().filter(|rings| rings.hz < 0.45 * rate)) {
            band.bell(rings.hz, rings.db, rings.octaves, rate);
            count += 1;
        }
        let mut lows = Filter::default();
        lows.set(UNDER_THE_LOWEST * lowest_hz, 0.0, rate);
        Self { rings: bands, count, lows }
    }

    pub fn frame(&mut self, x: f32) -> f32 {
        let x = self.lows.next(x)[HIGH];
        self.rings[..self.count].iter_mut().fold(x, |x, band| band.next(x))
    }
}

/// What one of the four instruments is like.
pub struct Instrument {
    /// The pitches of its four strings with no finger on them, from the lowest, in Hz.
    pub open: [f32; 4],
    /// How fast a string dies away by itself, in dB a second.
    pub loss_db: f32,
    /// What each turn takes of the higher tones: this many dB times the square of the
    /// number of the tone. The first is for a bowed note and the second for a plucked one,
    /// which loses its higher tones much sooner: a plucked note falls fast at first.
    pub high_db: f32,
    pub plucked_high_db: f32,
    /// What a finger takes each time the sound comes back from it, in dB.
    pub finger_db: f32,
    /// How long a string rings when the bow has left it or the finger has let it go, in
    /// seconds.
    pub rings_s: f32,
    /// How loud it is, in dB, so that the four are as loud as each other.
    pub level_db: f32,
    /// How much louder a plucked string is taken than the model gives it, in dB, so that
    /// the peak of a plucked note is about 6 dB under that of a bowed note played as hard.
    pub plucked_db: f32,
    /// How its body rings.
    pub body: &'static [Rings],
}

/// A note within this many semitones above the pitch of an open string is played on that
/// string with no finger on it, if it is the lowest string. On the others a player takes
/// the string below, with a finger, which can shake.
const OPEN_WITHIN: f32 = 0.5;

impl Instrument {
    /// How a note is taken: the string it is played on, and whether a finger is on it.
    /// `bow_at` is how far the bow is from the bridge, as a share of the open string.
    pub fn stop(&self, hz: f32, bow_at: f32, plucked: bool) -> Stop {
        let above = |open: f32| 12.0 * (hz / open).log2();
        // The highest string that the note is well above, or else the lowest.
        let open_hz = self.open.iter().rev().copied().find(|open| above(*open) > OPEN_WITHIN).unwrap_or(self.open[0]);
        let fingered = above(open_hz) > OPEN_WITHIN;
        Stop {
            hz,
            open_hz: open_hz.min(hz),
            bow_at,
            plucked,
            loss_db: self.loss_db,
            high_db: if plucked { self.plucked_high_db } else { self.high_db },
            finger_db: if fingered { self.finger_db } else { 0.0 },
        }
    }
}

impl Stop {
    /// A finger is on the string.
    pub fn fingered(&self) -> bool {
        self.finger_db > 0.0
    }
}

// What the four bodies do, fitted to the recordings.
const VIOLIN_BODY: [Rings; 21] = [
    Rings { hz: 150.0, db: -8.0, octaves: 0.45 },
    Rings { hz: 189.0, db: -12.6, octaves: 0.45 },
    Rings { hz: 238.1, db: 2.9, octaves: 0.45 },
    Rings { hz: 300.0, db: 11.6, octaves: 0.45 },
    Rings { hz: 378.0, db: 11.8, octaves: 0.45 },
    Rings { hz: 476.2, db: 4.3, octaves: 0.45 },
    Rings { hz: 600.0, db: 1.6, octaves: 0.45 },
    Rings { hz: 756.0, db: 5.0, octaves: 0.45 },
    Rings { hz: 952.4, db: 3.9, octaves: 0.45 },
    Rings { hz: 1200.0, db: -3.3, octaves: 0.45 },
    Rings { hz: 1511.9, db: 2.2, octaves: 0.45 },
    Rings { hz: 1904.9, db: 9.6, octaves: 0.45 },
    Rings { hz: 2400.0, db: 5.0, octaves: 0.45 },
    Rings { hz: 3023.8, db: 1.6, octaves: 0.45 },
    Rings { hz: 3809.8, db: 6.5, octaves: 0.45 },
    Rings { hz: 4800.0, db: 2.2, octaves: 0.45 },
    Rings { hz: 6047.6, db: -2.3, octaves: 0.45 },
    Rings { hz: 7619.5, db: -1.7, octaves: 0.45 },
    Rings { hz: 9600.0, db: -6.9, octaves: 0.45 },
    Rings { hz: 12095.2, db: -9.6, octaves: 0.45 },
    Rings { hz: 15239.1, db: -13.5, octaves: 0.45 },
];
const VIOLA_BODY: [Rings; 23] = [
    Rings { hz: 100.0, db: -13.8, octaves: 0.45 },
    Rings { hz: 126.0, db: -17.4, octaves: 0.45 },
    Rings { hz: 158.7, db: -3.8, octaves: 0.45 },
    Rings { hz: 200.0, db: 12.3, octaves: 0.45 },
    Rings { hz: 252.0, db: 7.0, octaves: 0.45 },
    Rings { hz: 317.5, db: 1.7, octaves: 0.45 },
    Rings { hz: 336.4, db: 9.3, octaves: 0.12 },
    Rings { hz: 400.0, db: 10.4, octaves: 0.45 },
    Rings { hz: 504.0, db: 1.1, octaves: 0.45 },
    Rings { hz: 635.0, db: 1.7, octaves: 0.45 },
    Rings { hz: 800.0, db: 13.1, octaves: 0.45 },
    Rings { hz: 1007.9, db: -9.0, octaves: 0.45 },
    Rings { hz: 1269.9, db: 12.4, octaves: 0.45 },
    Rings { hz: 1600.0, db: 6.3, octaves: 0.45 },
    Rings { hz: 2015.9, db: -1.0, octaves: 0.45 },
    Rings { hz: 2539.8, db: 4.0, octaves: 0.45 },
    Rings { hz: 3200.0, db: 4.1, octaves: 0.45 },
    Rings { hz: 4031.7, db: -4.8, octaves: 0.45 },
    Rings { hz: 5079.7, db: -1.2, octaves: 0.45 },
    Rings { hz: 6400.0, db: -6.3, octaves: 0.45 },
    Rings { hz: 8063.5, db: -1.6, octaves: 0.45 },
    Rings { hz: 10159.4, db: -9.4, octaves: 0.45 },
    Rings { hz: 12800.0, db: -7.9, octaves: 0.45 },
];
const CELLO_BODY: [Rings; 25] = [
    Rings { hz: 52.0, db: -6.7, octaves: 0.45 },
    Rings { hz: 65.5, db: -13.4, octaves: 0.45 },
    Rings { hz: 82.5, db: 1.6, octaves: 0.45 },
    Rings { hz: 104.0, db: 16.3, octaves: 0.45 },
    Rings { hz: 131.0, db: 1.1, octaves: 0.45 },
    Rings { hz: 165.1, db: 13.1, octaves: 0.45 },
    Rings { hz: 208.0, db: 12.4, octaves: 0.45 },
    Rings { hz: 262.1, db: 0.3, octaves: 0.45 },
    Rings { hz: 330.2, db: 9.6, octaves: 0.45 },
    Rings { hz: 416.0, db: 5.8, octaves: 0.45 },
    Rings { hz: 524.1, db: 5.1, octaves: 0.45 },
    Rings { hz: 660.4, db: 7.2, octaves: 0.45 },
    Rings { hz: 832.0, db: 4.2, octaves: 0.45 },
    Rings { hz: 1048.3, db: 5.7, octaves: 0.45 },
    Rings { hz: 1320.7, db: 4.9, octaves: 0.45 },
    Rings { hz: 1664.0, db: 3.1, octaves: 0.45 },
    Rings { hz: 2096.5, db: 2.4, octaves: 0.45 },
    Rings { hz: 2641.4, db: 4.3, octaves: 0.45 },
    Rings { hz: 3328.0, db: 3.2, octaves: 0.45 },
    Rings { hz: 4193.0, db: -4.0, octaves: 0.45 },
    Rings { hz: 5282.9, db: -1.3, octaves: 0.45 },
    Rings { hz: 6656.0, db: -6.1, octaves: 0.45 },
    Rings { hz: 8386.0, db: -1.7, octaves: 0.45 },
    Rings { hz: 10565.7, db: -2.8, octaves: 0.45 },
    Rings { hz: 13312.0, db: -8.5, octaves: 0.45 },
];
const BASS_BODY: [Rings; 26] = [
    Rings { hz: 33.0, db: -18.0, octaves: 0.45 },
    Rings { hz: 41.6, db: -7.9, octaves: 0.45 },
    Rings { hz: 52.4, db: 2.6, octaves: 0.45 },
    Rings { hz: 66.0, db: 18.0, octaves: 0.45 },
    Rings { hz: 83.2, db: 6.0, octaves: 0.45 },
    Rings { hz: 104.8, db: 4.2, octaves: 0.45 },
    Rings { hz: 132.0, db: 15.1, octaves: 0.45 },
    Rings { hz: 166.3, db: 9.2, octaves: 0.45 },
    Rings { hz: 209.5, db: 10.1, octaves: 0.45 },
    Rings { hz: 264.0, db: -0.2, octaves: 0.45 },
    Rings { hz: 332.6, db: 6.3, octaves: 0.45 },
    Rings { hz: 419.1, db: 9.6, octaves: 0.45 },
    Rings { hz: 528.0, db: 4.1, octaves: 0.45 },
    Rings { hz: 665.2, db: 4.3, octaves: 0.45 },
    Rings { hz: 838.1, db: 0.7, octaves: 0.45 },
    Rings { hz: 1056.0, db: 7.3, octaves: 0.45 },
    Rings { hz: 1330.5, db: 5.3, octaves: 0.45 },
    Rings { hz: 1676.3, db: 6.7, octaves: 0.45 },
    Rings { hz: 2112.0, db: 0.3, octaves: 0.45 },
    Rings { hz: 2661.0, db: 2.3, octaves: 0.45 },
    Rings { hz: 3352.6, db: -5.4, octaves: 0.45 },
    Rings { hz: 4224.0, db: -4.2, octaves: 0.45 },
    Rings { hz: 5321.9, db: -8.5, octaves: 0.45 },
    Rings { hz: 6705.2, db: -6.8, octaves: 0.45 },
    Rings { hz: 8448.0, db: -5.9, octaves: 0.45 },
    Rings { hz: 10643.8, db: -12.3, octaves: 0.45 },
];

pub const VIOLIN: Instrument = Instrument {
    open: [196.0, 293.66, 440.0, 659.26],
    loss_db: 16.0,
    high_db: 0.015,
    plucked_high_db: 0.16,
    finger_db: 0.07,
    rings_s: 0.25,
    level_db: -29.0,
    plucked_db: 21.0,
    body: &VIOLIN_BODY,
};
pub const VIOLA: Instrument = Instrument {
    open: [130.81, 196.0, 293.66, 440.0],
    loss_db: 14.0,
    high_db: 0.015,
    plucked_high_db: 0.16,
    finger_db: 0.07,
    rings_s: 0.3,
    level_db: -30.6,
    plucked_db: 16.0,
    body: &VIOLA_BODY,
};
pub const CELLO: Instrument = Instrument {
    open: [65.41, 98.0, 146.83, 220.0],
    loss_db: 14.0,
    high_db: 0.015,
    plucked_high_db: 0.16,
    finger_db: 0.07,
    rings_s: 0.4,
    level_db: -33.5,
    plucked_db: 12.0,
    body: &CELLO_BODY,
};
pub const BASS: Instrument = Instrument {
    open: [41.2, 55.0, 73.42, 98.0],
    loss_db: 8.0,
    high_db: 0.015,
    plucked_high_db: 0.16,
    finger_db: 0.07,
    rings_s: 0.5,
    level_db: -36.3,
    plucked_db: 9.0,
    body: &BASS_BODY,
};
pub const INSTRUMENTS: [&Instrument; 4] = [&VIOLIN, &VIOLA, &CELLO, &BASS];
