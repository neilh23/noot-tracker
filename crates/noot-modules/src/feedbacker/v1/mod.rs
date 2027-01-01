use noot_dsp::{Band, Filter, LOW, Oversampler, SoftClip, Strongest, approach, db_to_gain};
use noot_module_api::*;
use std::f32::consts::{FRAC_PI_2, TAU};

pub const RIDE: usize = 0;
pub const FEEDBACK: usize = 1;
pub const SWELL: usize = 2;
pub const ONSET: usize = 3;
pub const DAMPING: usize = 4;
pub const OVERTONE: usize = 5;
pub const VOICE: usize = 6;
pub const WIDTH: usize = 7;
pub const TONES: usize = 8;
pub const WARMTH: usize = 9;
pub const DRIVE: usize = 10;
pub const LEVEL: usize = 11;
pub const THRESHOLD: usize = 12;

/// The first position of the switch "overtone": the overtone that is nearest to the voice.
/// Each position after it is that many times the frequency of the tone.
pub const AUTO: usize = 0;

const OFF_ON: [Str; 2] = [Str::new("off"), Str::new("on")];
const OVERTONES: [Str; 6] = [
    Str::new("auto"),
    Str::new("note"),
    Str::new("octave"),
    Str::new("octave + fifth"),
    Str::new("2 octaves"),
    Str::new("2 octaves + 3rd"),
];
const COUNTS: [Str; 3] = [Str::new("1"), Str::new("2"), Str::new("3")];

/// The most tones that ring at once, and how many rings there are for them: one that was let
/// go dies away while the next one comes.
const MOST: usize = 3;
const RINGS: usize = 2 * MOST;
/// How many of the strongest tones of the input a look takes in.
const HEARD: usize = 8;
/// Where it listens for tones, and the highest that one can ring, in Hz.
const LOWEST_HZ: f32 = 60.0;
const HIGHEST_HZ: f32 = 2000.0;
const TOP_RING_HZ: f32 = 5000.0;
/// A tone that is this much quieter than the strongest one is not heard: 9 dB.
const FAINT: f32 = 0.35;
/// How many looks in a row can miss the tone of a ring before the ring is let go.
const MISSES: u32 = 2;
/// How wide a ring is, in Hz. A wider one follows a tone that moves more easily, and lets
/// more of what is beside the tone through.
const WIDE_HZ: f32 = 30.0;
/// How many frames late the sound is when it has come round the loop: one frame, and the
/// half frame that the soft clip takes.
const LOOP_LATE: f32 = 1.5;
/// How loud the input goes into the rings, whatever its own level is. The tube of the loop
/// starts to round a sound off at about ten times this.
const SEED: f32 = 0.05;
/// The gain of the loop while the button is held, where the setting is under it.
const SWELL_GAIN: f32 = 2.0;
/// How long the feedback takes to die away once the input has stopped, in seconds: with the
/// damping just over nothing, and with all of it.
const LONGEST_TAIL: f32 = 30.0;
const SHORTEST_TAIL: f32 = 0.3;
/// The feedback has died away when the tube of the loop gives this little: 100 dB under all of it.
const GONE: f32 = 1e-5;
/// How long a move of a setting takes to be heard in full, and of a ring to a new tuning, in ms.
const GLIDE_MS: f32 = 20.0;

/// The lock: a ring is kept in step with its tone in the input, so that it moves when the
/// tone moves, sooner than a look can say. How wide the band is that hears the tone, in Hz.
const HEARS_HZ: f32 = 120.0;
/// How long the step between the tone and the ring is taken over, in ms.
const STEP_MS: f32 = 9.0;
/// A ring is kept in step once it rings this loud by itself. Before that it only passes on
/// what it is given, and is in step with anything.
const RINGING: f32 = 0.1;
/// The tone is there where it is at least this loud against the whole input, and where its
/// step with the ring holds this steady. A tone that is not there turns round and round.
const CLEAR: f32 = 0.02;
const STEADY: f32 = 0.9;
/// How far a step of one radian moves the ring at once, in Hz, and how fast it goes on
/// moving it, in Hz a second. Together they catch a tone in about a fiftieth of a second.
const LOCK_HZ: f32 = 21.0;
const LOCK_HZ_A_SECOND: f32 = 1400.0;

/// The tube stage. How far the drive pushes the sound into it at the most, in dB.
const DRIVE_DB: f32 = 30.0;
/// How far the curve of the tube leans with all the warmth: the lean of the overdrive.
const LEAN: f32 = 0.35;
/// The share of its height that the curve loses while the stage works hard (sag): 6 dB.
const SAG: f32 = 0.5;
/// How fast the stage tires when it is pushed, and how fast it comes back, in ms.
const TIRES_MS: f32 = 50.0;
const RESTS_MS: f32 = 200.0;
/// Where the top of the sound is taken off: with no warmth, and with all of it, in Hz.
const TOP_HZ: f32 = 20_000.0;
const WARM_TOP_HZ: f32 = 3000.0;
/// The lift that the warmth gives the body of the sound, as a speaker in its box does.
const BODY_HZ: f32 = 110.0;
const BODY_DB: f32 = 3.0;

/// One tone of the feedback: a narrow band that rings at an overtone of a tone of the input,
/// in a loop with a tube of its own.
#[derive(Clone, Copy, Default)]
struct Ring {
    band: Filter,
    clip: SoftClip,
    /// What came out of its tube one frame ago.
    back: f32,
    /// Where the looks say it rings, and where it rings now, in Hz.
    hz: f32,
    at: f32,
    /// Its tone is in the input, or was when the input stopped.
    wanted: bool,
    /// How many looks in a row have not heard its tone.
    missed: u32,
    /// The look in which it was let go.
    let_go: u32,
    /// How much of the onset is over, from 0 to 1.
    grown: f32,
    /// The share of the gain of the loop that the voice gives it.
    share: f32,
    /// What makes up for the gain that the loop loses by being late, and how far over its
    /// tone the band is tuned for the same reason, in Hz.
    makes_up: f32,
    over: f32,
    /// Its gain round the loop now.
    gain: f32,
    /// The part of the input that is around its tone.
    hears: Filter,
    /// How far that part is ahead of the ring, as the two sides of the angle, and how loud
    /// the two are together.
    ahead: [f32; 2],
    around: f32,
    /// How far the lock moves the ring for now, in Hz.
    pull: f32,
}

impl Ring {
    /// Works out what the voice gives the ring, and what the late loop takes from it.
    fn settle(&mut self, voice: f32, octaves: f32, rate: f32) {
        // What comes round the loop is late, which turns it a little. Left alone, the ring
        // would sound under its tone and get less of the gain. So the band is tuned a little
        // over the tone, and the gain is made up.
        let turn = TAU * self.at * LOOP_LATE / rate;
        (self.over, self.makes_up) = (WIDE_HZ / 2.0 * turn.tan(), 1.0 / turn.cos());
        // All of the gain at the middle of the voice, and half of it half the width away.
        self.share = 0.5f32.powf((2.0 * (self.at / voice).log2() / octaves).powi(2));
    }

    /// Keeps the ring in step with its tone in the input. `even` is the input at one level,
    /// and `band` and `low` are what the band of the ring gave this frame. `step` and `glide`
    /// are the shares of a frame for `STEP_MS` and `GLIDE_MS`.
    fn follow(&mut self, even: f32, band: f32, low: f32, rate: f32, step: f32, glide: f32) {
        // Each sound, and the same sound a quarter of a turn later.
        let [their_low, theirs, _] = self.hears.next(even);
        let (their_late, our_late) = (their_low * HEARS_HZ / self.at, low * WIDE_HZ / self.at);
        // The angle by which the tone is ahead of the ring, as its two sides, taken over a
        // few turns.
        let sides = [theirs * band + their_late * our_late, their_late * band - theirs * our_late];
        self.ahead[0] += (sides[0] - self.ahead[0]) * step;
        self.ahead[1] += (sides[1] - self.ahead[1]) * step;
        self.around += (sides[0].hypot(sides[1]) - self.around) * step;
        let (held, ours) = (self.ahead[0].hypot(self.ahead[1]), band.hypot(our_late));
        if ours > RINGING && held > STEADY * self.around && self.around > CLEAR * ours {
            // The ring is moved by how far the tone is ahead of it. Where it then is counts
            // for more than what the looks say, which is older.
            let angle = self.ahead[1].atan2(self.ahead[0]);
            self.at += LOCK_HZ_A_SECOND / rate * angle;
            (self.hz, self.pull) = (self.at, LOCK_HZ * angle);
        } else {
            // No such tone is in the input: the ring goes to where the looks say.
            self.at += (self.hz - self.at) * glide;
            self.pull = 0.0;
        }
        self.band.narrow(self.at + self.pull + self.over, WIDE_HZ, rate);
        self.hears.narrow(self.at + self.pull, HEARS_HZ, rate);
    }
}

/// One side of the tube stage.
#[derive(Default)]
struct Side {
    over: Oversampler,
    clip: SoftClip,
    /// What is steady in the sound: an uneven clip moves the middle of the wave.
    steady: f32,
    top: Filter,
    body: Band,
}

/// The feedback of a guitar amplifier that is turned up. Nothing is fed back from the output
/// of the program: narrow bands ring at overtones of the tones of the input, in a loop with
/// a tube of their own, as a string does in front of a loud speaker.
pub struct Feedbacker {
    rate: f32,
    listens: Strongest,
    rings: [Ring; RINGS],
    /// How many looks there were.
    looks: u32,
    /// How loud the input is.
    loud: f32,
    /// There is enough input to feed on.
    awake: bool,
    /// How high the curves of the tubes of the rings are. The feedback is as loud as this
    /// lets it be, so it dies away as this comes down.
    height: f32,
    sides: [Side; 2],
    /// How hard the tube stage works, from 0 to 1.
    load: f32,
    /// Where the ride, the push of the drive and the level are now. Not numbers until the
    /// first sound.
    now: [f32; 3],
}

/// Two frequencies are within a semitone of each other. Never so where one of them is 0.
fn near(a: f32, b: f32) -> bool {
    (a / b).log2().abs() < 1.0 / 12.0
}

/// How many times the frequency of a tone its feedback rings at.
fn times(overtone: usize, hz: f32, voice: f32) -> f32 {
    if overtone != AUTO {
        return overtone as f32;
    }
    // The overtone that is nearest to the middle of the voice, as the ear counts distance.
    let under = (voice / hz).floor().max(1.0);
    if (under + 1.0) * hz / voice < voice / (under * hz) { under + 1.0 } else { under }
}

/// What is left of the feedback one frame later, once the input has stopped: it falls by
/// 60 dB in the time that the damping asks for. With no damping all of it is left.
fn fall(damping: f32, rate: f32) -> f32 {
    if damping <= 0.0 {
        return 1.0;
    }
    let seconds = LONGEST_TAIL * (SHORTEST_TAIL / LONGEST_TAIL).powf(damping);
    0.001f32.powf(1.0 / (seconds * rate))
}

impl Feedbacker {
    /// Chooses what rings, from the strongest tones of the input.
    fn look(&mut self, set: &[f32]) {
        let mut found = [(0.0, 0.0); HEARD];
        let count = self.listens.some(LOWEST_HZ, HIGHEST_HZ, &mut found);
        // Where the input has just stopped there is nothing to hear, and what rings is left
        // to ring.
        if count == 0 {
            return;
        }
        let overtone = set[OVERTONE].round() as usize;
        // Where each tone rings. Two tones that ring at the same place ring once.
        let mut heard = [0.0; HEARD];
        for n in 0..count {
            let (hz, level) = found[n];
            let rings = hz * times(overtone, hz, set[VOICE]);
            if level >= found[0].1 * FAINT && rings < TOP_RING_HZ && !heard.iter().any(|other| near(*other, rings)) {
                heard[n] = rings;
            }
        }
        self.looks += 1;
        let most = 1 + set[TONES].round() as usize;
        let mut kept = 0;
        // A ring keeps its tone for as long as the tone is there, and moves with it.
        for ring in self.rings.iter_mut().filter(|ring| ring.wanted) {
            match heard.iter_mut().find(|hz| near(**hz, ring.hz)) {
                Some(hz) => (ring.hz, ring.missed, *hz) = (*hz, 0, 0.0),
                None => ring.missed += 1,
            }
            if ring.missed > MISSES || kept == most {
                (ring.wanted, ring.let_go) = (false, self.looks);
            } else {
                kept += 1;
            }
        }
        // The places that are left go to the strongest of the other tones.
        for hz in heard.into_iter().filter(|hz| *hz > 0.0).take(most - kept) {
            // The ring that was let go the longest ago has died away by now.
            let free = self.rings.iter_mut().filter(|ring| !ring.wanted).min_by_key(|ring| ring.let_go);
            if let Some(ring) = free {
                *ring = Ring { hz, at: hz, wanted: true, ..Ring::default() };
                ring.settle(set[VOICE], set[WIDTH], self.rate);
            }
        }
    }
}

impl Module for Feedbacker {
    const DESCRIPTOR: Descriptor = Descriptor::new("noot.feedbacker", "Feedbacker")
        .inputs(&[Port::stereo("in")])
        .outputs(&[Port::stereo("out")])
        .params(&[
            Param::new("ride", "", 0.0, 1.0, 0.5),
            Param::new("feedback", "", 0.0, 1.0, 0.6),
            Param::switch("swell", &OFF_ON, 0),
            Param::new("onset", "ms", 20.0, 8000.0, 600.0).exponential(),
            Param::new("damping", "", 0.0, 1.0, 0.5),
            Param::switch("overtone", &OVERTONES, AUTO),
            Param::new("voice", "Hz", 150.0, 4000.0, 700.0).exponential(),
            Param::new("width", "octaves", 0.5, 4.0, 2.0),
            Param::switch("tones", &COUNTS, 0),
            Param::new("warmth", "", 0.0, 1.0, 0.5),
            Param::new("drive", "", 0.0, 1.0, 0.2),
            Param::new("volume", "dB", -36.0, 6.0, -6.0),
            Param::new("threshold", "dB", -60.0, -12.0, -40.0),
        ]);
    const HELP: Help = Help::new(
        "The feedback of a guitar amplifier that is turned up loud. It does not feed its output back. It \
         listens for the strongest tones of the input, and a tone of its own starts to ring at an overtone of \
         each: the feedback tone. That tone grows, holds at one level however loud the input is, and dies away \
         when the input has stopped. The input and the feedback tone then go through a tube stage together. \
         Drag the dot in the pad: across goes from the input alone to the feedback tone alone, and up is how \
         strong the feedback is. Hold the button for feedback at once. It works best straight after the \
         source, and before a delay or a reverb.",
        &[
            Str::new(
                "What is heard: the input alone at 0 %, the feedback tone alone at 100 %, and both in between. In the pad this is left to right. The feedback goes on ringing while it is not heard.",
            ),
            Str::new(
                "How strong the feedback is. Under 50 % a tone of the input is only held for longer. Over 50 % the feedback tone holds itself for as long as the input goes on, and is louder and has more edge the further up this is. In the pad this is bottom to top.",
            ),
            Str::new(
                "On while the button is held: the feedback is strong whatever its setting is, and it does not die away. Let go, it is as its settings say.",
            ),
            Str::new("How long the feedback takes to come once a tone is heard."),
            Str::new(
                "How fast the feedback dies away once the input has stopped. At 100 % it is gone in a third of a second, and at 50 % in about three seconds. At 0 % it does not die away: with the feedback over 50 % the tone goes on until a new sound comes in, or this is turned up.",
            ),
            Str::new(
                "Which overtone of a tone rings. Auto takes the one that is nearest to the voice: a low note then rings on an overtone and a high note on itself. The others are the note itself and the overtones above it.",
            ),
            Str::new(
                "The frequency that the feedback likes best. A tone rings strongest here, and less the further from here it is.",
            ),
            Str::new(
                "How wide the voice is. Narrow, only tones close to the voice ring. Wide, tones far from it ring too.",
            ),
            Str::new(
                "How many tones of the input can ring at once. With more than one, a chord gives a chord of feedback. With one, one note of the chord rings.",
            ),
            Str::new(
                "How warm the tube stage is: its curve leans so that it adds the octave, it gives way under a loud sound and comes back, the top of the sound is taken off and its body is lifted.",
            ),
            Str::new(
                "How hard the input and the feedback tone are pushed into the tube stage. At 0 % a quiet sound comes through as it was.",
            ),
            Str::new("How loud what comes out is."),
            Str::new(
                "How loud the input must be for feedback to start. Under this the input feeds nothing, and what rings starts to die away.",
            ),
        ],
    );

    const LISTING: Listing = Listing::new(group::DRIVE);

    const PARTS: &'static [Part] = &[
        Part::pad("input and feedback", &[RIDE as u32, FEEDBACK as u32]),
        Part::group("input and feedback", &[RIDE as u32, FEEDBACK as u32, ONSET as u32, DAMPING as u32]),
        Part::hold("hold to swell", &[SWELL as u32]),
        Part::meter("feedback tone", "%", 100.0),
        Part::group("voice", &[OVERTONE as u32, TONES as u32, VOICE as u32, WIDTH as u32]),
    ];

    const PRESETS: &'static [Preset] = &[
        Preset::new("Warm stack", &[Set::new(WARMTH, 0.6)]),
        Preset::new(
            "Singing",
            &[
                Set::new(OVERTONE, 1.0),
                Set::new(VOICE, 500.0),
                Set::new(WIDTH, 3.0),
                Set::new(ONSET, 1000.0),
                Set::new(DAMPING, 0.3),
                Set::new(WARMTH, 0.7),
            ],
        ),
        Preset::new(
            "Octave bloom",
            &[Set::new(OVERTONE, 2.0), Set::new(VOICE, 900.0), Set::new(WIDTH, 1.5), Set::new(ONSET, 800.0)],
        ),
        Preset::new(
            "Scream",
            &[
                Set::new(OVERTONE, 3.0),
                Set::new(VOICE, 1500.0),
                Set::new(WIDTH, 1.5),
                Set::new(ONSET, 250.0),
                Set::new(DAMPING, 0.6),
                Set::new(FEEDBACK, 0.75),
                Set::new(WARMTH, 0.25),
                Set::new(DRIVE, 0.4),
            ],
        ),
        Preset::new(
            "Squeal",
            &[
                Set::new(OVERTONE, 5.0),
                Set::new(VOICE, 2500.0),
                Set::new(WIDTH, 1.5),
                Set::new(ONSET, 150.0),
                Set::new(DAMPING, 0.75),
                Set::new(FEEDBACK, 0.8),
                Set::new(WARMTH, 0.1),
            ],
        ),
        Preset::new(
            "Hollow body",
            &[
                Set::new(OVERTONE, 1.0),
                Set::new(VOICE, 220.0),
                Set::new(WIDTH, 1.5),
                Set::new(ONSET, 1500.0),
                Set::new(DAMPING, 0.25),
                Set::new(WARMTH, 0.8),
            ],
        ),
        Preset::new(
            "Edge of feedback",
            &[Set::new(FEEDBACK, 0.45), Set::new(WIDTH, 3.0), Set::new(ONSET, 300.0), Set::new(DAMPING, 0.6)],
        ),
        Preset::new(
            "Chord glow",
            &[
                Set::new(TONES, 2.0),
                Set::new(VOICE, 600.0),
                Set::new(WIDTH, 3.0),
                Set::new(ONSET, 1200.0),
                Set::new(DAMPING, 0.35),
                Set::new(WARMTH, 0.7),
            ],
        ),
        Preset::new(
            "For ever",
            &[Set::new(DAMPING, 0.0), Set::new(FEEDBACK, 0.65), Set::new(ONSET, 2000.0), Set::new(RIDE, 0.7)],
        ),
    ];

    fn new() -> Self {
        Self {
            rate: 48_000.0,
            listens: Strongest::new(48_000.0),
            rings: [Ring::default(); RINGS],
            looks: 0,
            loud: 0.0,
            awake: false,
            height: 0.0,
            sides: Default::default(),
            load: 0.0,
            now: [f32::NAN; 3],
        }
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.rate = sample_rate as f32;
        self.listens = Strongest::new(self.rate);
    }

    fn process(&mut self, p: &mut Process) {
        let set = p.params;
        let to = [set[RIDE], db_to_gain(DRIVE_DB * set[DRIVE]), db_to_gain(set[LEVEL])];
        if self.now[0].is_nan() {
            self.now = to;
        }
        let swell = set[SWELL] >= 0.5;
        // 50 % is a gain of 1, the edge: under it a tone dies away, and over it the tone stays.
        let gain = (4.0 * set[FEEDBACK] * set[FEEDBACK]).max(if swell { SWELL_GAIN } else { 0.0 });
        let onset = 1.0 / (set[ONSET] * 0.001 * self.rate);
        let fall = fall(set[DAMPING], self.rate);
        let wake = db_to_gain(set[THRESHOLD]);
        let warmth = set[WARMTH];
        let (glide, step) = (approach(GLIDE_MS, self.rate), approach(STEP_MS, self.rate));
        let (quick, slow) = (approach(1.0, self.rate), approach(100.0, self.rate));
        let (tires, rests) = (approach(TIRES_MS, self.rate), approach(RESTS_MS, self.rate));
        let steady = 1.0 - (-TAU * 10.0 / self.rate).exp();
        for ring in self.rings.iter_mut().filter(|ring| ring.wanted) {
            ring.settle(set[VOICE], set[WIDTH], self.rate);
        }
        for side in &mut self.sides {
            side.top.set(TOP_HZ * (WARM_TOP_HZ / TOP_HZ).powf(warmth), 0.0, self.rate);
            side.body.bell(BODY_HZ, BODY_DB * warmth, 2.0, self.rate);
        }
        let (input, output) = (p.inputs.port(0), p.outputs.port(0));
        let mut most = 0f32;
        for i in 0..p.frames {
            let heard = (input[i] + input[p.frames + i]) * 0.5;
            self.loud += (heard.abs() - self.loud) * if heard.abs() > self.loud { quick } else { slow };
            // It falls asleep at half the level that wakes it, so that it does not flutter.
            self.awake = self.loud > if self.awake { wake * 0.5 } else { wake };
            if self.listens.hear(heard) && self.awake {
                self.look(set);
            }
            // The input goes into the rings at one level, however loud it is, so that a quiet
            // note and a loud note start their feedback alike.
            let even = heard / self.loud.max(wake);
            // Once the input has stopped, the tubes of the rings give less and less, and the
            // feedback dies away with them.
            if self.awake || swell {
                self.height += (1.0 - self.height) * glide;
            } else {
                self.height *= fall;
            }
            let gone = self.height <= GONE;
            let mut sum = 0.0;
            for ring in &mut self.rings {
                // What has died away starts from nothing the next time.
                ring.wanted &= !gone;
                let mut to = 0.0;
                if ring.wanted {
                    if self.awake || swell {
                        ring.grown = (ring.grown + onset).min(1.0);
                    }
                    to = gain * ring.grown * ring.share;
                }
                ring.gain += (to - ring.gain) * glide;
                // A ring that was let go and has died away is left alone.
                if gone || !ring.wanted && ring.gain < 1e-4 {
                    ring.back = 0.0;
                    continue;
                }
                let fed = even * SEED * ring.gain.min(1.0) + ring.back * ring.gain * ring.makes_up;
                let [low, band, _] = ring.band.next(fed);
                // The tube of a ring is its limit: it gives less gain the louder the ring is,
                // and the ring settles where the gain that is left is 1.
                ring.back = ring.clip.next(band / self.height, 0.0) * self.height;
                sum += ring.back;
                if ring.wanted {
                    ring.follow(even, band, low, self.rate, step, glide);
                }
            }
            most = most.max(sum.abs());

            for (now, to) in self.now.iter_mut().zip(to) {
                *now += (to - *now) * glide;
            }
            let [ride, push, level] = self.now;
            // As loud in the middle as at either end, for two sounds that are not alike.
            let (dry, wet) = ((ride * FRAC_PI_2).cos(), (ride * FRAC_PI_2).sin() * sum);
            // A stage that works hard gives way: its curve is lower, and it leans further.
            let (height, lean) = (1.0 - SAG * warmth * self.load, LEAN * warmth * self.load);
            let mut pushed = 0f32;
            for (side, at) in self.sides.iter_mut().zip([i, p.frames + i]) {
                let x = (input[at] * dry + wet) * push;
                pushed = pushed.max(x.abs());
                let clip = &mut side.clip;
                let driven = side.over.next(x, |x| clip.next(x / height, lean) * height);
                side.steady += (driven - side.steady) * steady;
                output[at] = side.body.next(side.top.next(driven - side.steady)[LOW]) * level;
            }
            let pushed = pushed.min(1.0);
            self.load += (pushed - self.load) * if pushed > self.load { tires } else { rests };
        }
        // The meter reads the loudest the feedback tone was in this chunk.
        if let Some(meter) = p.meters.first_mut() {
            *meter = 100.0 * most.min(1.0);
        }
    }

    fn latency(&self) -> usize {
        Oversampler::LATE
    }
}
