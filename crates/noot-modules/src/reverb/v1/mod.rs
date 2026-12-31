use noot_dsp::{BAND, DelayLine, Filter, HIGH, LOW, Shifter, approach};
use noot_module_api::*;
use std::f32::consts::TAU;

pub const DECAY: usize = 0;
pub const DAMP: usize = 1;
pub const PRE_DELAY: usize = 2;
pub const WIDTH: usize = 3;
pub const MIX: usize = 4;
pub const TYPE: usize = 5;
pub const SIZE: usize = 6;
pub const LOW_CUT: usize = 7;
pub const MOVEMENT: usize = 8;
pub const CHARACTER: usize = 9;

/// The types, as the type switch has them.
pub const ROOM: usize = 0;
pub const CHAMBER: usize = 1;
pub const HALL: usize = 2;
pub const PLATE: usize = 3;
pub const SPRING: usize = 4;
pub const CLOUD: usize = 5;
pub const SHIMMER: usize = 6;
pub const BLOOM: usize = 7;
pub const DUNGEON: usize = 8;
pub const CAVERN: usize = 9;

const TYPES: [Str; 10] = [
    Str::new("room"),
    Str::new("chamber"),
    Str::new("hall"),
    Str::new("plate"),
    Str::new("spring"),
    Str::new("cloud"),
    Str::new("shimmer"),
    Str::new("bloom"),
    Str::new("dungeon"),
    Str::new("cavern"),
];

/// What makes one type of space what it is.
struct Kind {
    /// How long its echoes are, against those of the hall.
    scale: f32,
    /// How much of the damping that is set it has: a plate is bright.
    damps: f32,
    /// The damping it has whatever is set: a chamber is warm.
    warm: f32,
    /// How much the sound is smeared on its way in, so that the space is dense from the
    /// start. 0 is not at all.
    dense: f32,
    /// How long the echoes that smear it are, against the usual.
    smear: f32,
    /// How much it moves with no movement set.
    moves: f32,
    /// Its first reflections: how long after the sound each one comes, in ms, and how loud.
    first: &'static [(f32, f32)],
    /// The level of its echoes falls this many times slower than the decay time says. The
    /// rest of the fall is the work of a low pass in each echo, which takes more off the top
    /// each time round. At 1 the level falls as the decay time says.
    slow: f32,
    /// Its sub-bass comes in again and again over this long, in ms, and with the character
    /// right up this many times over: the low end swells after the sound. A rumble swells
    /// with it, so that a sound with no low end swells too.
    swell_ms: f32,
    swells: f32,
    /// How far each echo wanders to the other side and back: 1 is all the way.
    swirl: f32,
}

/// What most types have of the things that only a dungeon and a cavern do.
const PLAIN: Kind = Kind {
    scale: 1.0,
    damps: 1.0,
    warm: 0.0,
    dense: 0.0,
    smear: 1.0,
    moves: 0.0,
    first: NO_FIRST,
    slow: 1.0,
    swell_ms: 0.0,
    swells: 0.0,
    swirl: 0.0,
};

const NO_FIRST: &[(f32, f32)] = &[];
const KINDS: [Kind; 10] = [
    // Room: short, with strong first reflections.
    Kind {
        scale: 0.45,
        damps: 1.0,
        warm: 0.0,
        dense: 0.0,
        smear: 1.0,
        moves: 0.0,
        first: &[(3.1, 0.9), (7.3, 0.8), (11.9, 0.7), (17.3, 0.55), (23.9, 0.45), (31.1, 0.35)],
        ..PLAIN
    },
    // Chamber: dense and warm, quick to build.
    Kind {
        scale: 0.75,
        damps: 1.0,
        warm: 0.15,
        dense: 0.6,
        smear: 1.0,
        moves: 0.0,
        first: &[(5.3, 0.5), (9.7, 0.45), (15.1, 0.4), (22.3, 0.3), (29.9, 0.25)],
        ..PLAIN
    },
    // Hall: large, with first reflections that are far apart. With none of them, this is
    // the reverb as it was before it had types.
    Kind {
        scale: 1.0,
        damps: 1.0,
        warm: 0.0,
        dense: 0.0,
        smear: 1.0,
        moves: 0.0,
        first: &[(13.1, 0.4), (27.7, 0.35), (41.3, 0.3), (59.9, 0.25), (78.1, 0.2)],
        ..PLAIN
    },
    // Plate: dense at once and bright. What it has for first reflections is one tight knot.
    Kind {
        scale: 0.62,
        damps: 0.5,
        warm: 0.0,
        dense: 0.7,
        smear: 0.6,
        moves: 0.0,
        first: &[(1.1, 0.4), (2.3, 0.4), (3.7, 0.3), (5.3, 0.3)],
        ..PLAIN
    },
    // Spring: narrow in tone, and it drips.
    Kind { scale: 1.1, warm: 0.1, ..PLAIN },
    // Cloud: huge, slow and smeared, and it moves.
    Kind { scale: 2.0, warm: 0.1, dense: 0.4, smear: 5.0, moves: 0.6, ..PLAIN },
    // Shimmer: the sound is fed back an octave higher, again and again, so the tail climbs.
    Kind { scale: 1.3, dense: 0.5, moves: 0.1, ..PLAIN },
    // Bloom: the tail swells up after the note.
    Kind { scale: 1.5, dense: 0.6, smear: 2.0, moves: 0.1, ..PLAIN },
    // Dungeon: stone and still air. The level of the tail hardly falls: its top goes, lower
    // and lower, until a rumble is left. The sub-bass swells a little after the sound.
    Kind { scale: 1.3, dense: 0.4, smear: 1.5, slow: 4.0, swell_ms: 600.0, swells: 2.0, ..PLAIN },
    // Cavern: twice as big as the biggest hall, and bright. Its echoes wander from side to
    // side, and the sub-bass swells a lot, and slowly.
    Kind {
        scale: 4.0,
        damps: 0.5,
        dense: 0.65,
        smear: 4.0,
        moves: 0.3,
        swell_ms: 1500.0,
        swells: 6.0,
        swirl: 1.0,
        ..PLAIN
    },
];
/// The longest the echoes of any type are, against those of the hall, at the largest size.
const LONGEST_SCALE: f32 = 8.0;

/// The lengths of the echoes that make the hall, in frames at 44.1 kHz. This is the tuning
/// of Freeverb, by Jezar at Dreampoint, which is in the public domain.
const ECHOES: [f32; 8] = [1116.0, 1188.0, 1277.0, 1356.0, 1422.0, 1491.0, 1557.0, 1617.0];
/// The lengths of the short echoes that smear the long ones into one another.
const SMEARS: [f32; 4] = [556.0, 441.0, 341.0, 225.0];
/// The right side's echoes are this much longer than the left's, so that the two sides differ.
const SPREAD: f32 = 23.0;
/// The lengths of the echoes that smear the sound on its way in, in ms.
const SPREADS_MS: [f32; 4] = [4.77, 3.6, 12.73, 9.31];
const LONGEST_PRE_DELAY_MS: f32 = 250.0;
/// The longest a bloom takes to swell, and the longest first reflection, are within this.
const LONGEST_AFTER_MS: f32 = 2100.0;
/// How loud the sound goes into the space. With this, a steady sound comes out about as loud
/// as it went in at the decay time the module starts with.
const INTO: f32 = 0.023;
/// How loud the first reflections are with the character right up, against what is written
/// for each of them.
const FIRST: f32 = 0.6;
/// How far the length of an echo moves with the movement right up, in ms.
const MOVES_MS: f32 = 0.4;
/// The stages of the chain that spreads a sound out into the drip of a spring, how much
/// each one holds back, and the frequency below which the drip is, in Hz.
const DRIP_STAGES: usize = 100;
const DRIP: f32 = 0.62;
const DRIP_BELOW_HZ: f32 = 4300.0;
/// A bloom swells in these steps. Each is how far through the swell the sound comes in
/// again, and how loud. The steps are not even, and some come in upside down: with even
/// steps, every frequency that fits the step a whole number of times came back 20 dB louder
/// than those between, and the bloom rang at those frequencies. With these, the ones that
/// come back loudest are not evenly spaced, so they make no pitch.
const SWELLS: [f32; 12] = [-0.052, 0.200, -0.279, 0.304, -0.436, -0.488, -0.565, -0.669, 0.719, 0.855, -0.951, -1.000];
/// The low end of the sound goes round long echoes of its own. An echo rings only at the
/// pitches that fit its length, and the short echoes of the space have few of those below
/// this frequency (in the hall at its usual size): a low note rang on at another pitch.
const LOWS_BELOW_HZ: f32 = 130.0;
/// The lengths of the long echoes, in ms, in the hall at its usual size. Together they are
/// 1.2 seconds, so the pitches they ring at are less than 1 Hz apart.
const LOWS_MS: [f32; 8] = [97.3, 113.9, 127.1, 139.7, 151.3, 167.9, 181.1, 199.3];
/// Which way up the low end goes into each long echo, and which way up each comes out to
/// the left and to the right. With all of them the same way up, some low notes came back
/// 15 dB quieter than the rest. With these it is 6 dB. They were found by trying them all.
const LOWS_IN: [f32; 8] = [1.0, 1.0, -1.0, -1.0, -1.0, 1.0, -1.0, 1.0];
const LOWS_OUT: [[f32; 8]; 2] =
    [[1.0, 1.0, -1.0, -1.0, -1.0, -1.0, -1.0, 1.0], [1.0, -1.0, 1.0, -1.0, -1.0, 1.0, 1.0, 1.0]];
/// The long echoes are at the least and at the most this long, against those of the hall.
const LOWS_SHORTEST: f32 = 0.6;
const LOWS_LONGEST: f32 = 2.0;
/// The short echoes that smear the others make them this much louder on the way out. The
/// long echoes do not go through those, so they are turned up by as much. With this, a low
/// sound comes out of the space as loud as a sound from the middle does.
const LOWS_LEVEL: f32 = 5.4;
/// What swells in a dungeon and in a cavern is the sound below this frequency.
const SUB_BASS_HZ: f32 = 80.0;
/// The rumble that swells with it is noise around this frequency. `RUMBLE` is how loud the
/// noise is against all of the sound that makes it, before the swell makes more of it. With
/// the character right up, the rumble of a cavern then comes out about 5 dB louder than the
/// sound went in, and that of a dungeon about 4 dB quieter.
const RUMBLE_HZ: f32 = 40.0;
const RUMBLE: f32 = 0.18;
/// How loud the filters leave the noise of the rumble at 48 kHz. At a higher rate, less of
/// the noise is that low, so they leave less of it.
const RUMBLE_LEFT: f32 = 0.0232;
/// With no damping set, the top of a dungeon is 60 dB down after the decay time from this
/// frequency up. With the damping right up it is so from four octaves lower.
const DUNGEON_TOP_HZ: f32 = 4000.0;
/// The echoes of a cavern go once to the other side and back in this many seconds with no
/// movement set, and with the movement right up in this many.
const SWIRL_SECONDS: (f32, f32) = (5.0, 1.5);
/// The resonance at which the filter that takes the low end out has no bump.
const FLAT: f32 = 0.308;
/// A shimmer feeds the sound back into the space an octave higher after this long, in ms,
/// and at the most this much of it each time.
const CLIMB_MS: f32 = 150.0;
const FED_BACK: f32 = 0.9;
/// One type fades to another over this long, in ms.
const TYPE_FADE_MS: f32 = 300.0;

/// One echo going round and round.
#[derive(Default)]
struct Echo {
    line: DelayLine,
    /// How long it is to be, in frames.
    length: f32,
    /// How long it is now: it slides to a new length, so that a change of size does not click.
    back: f32,
    /// How much of it comes back each time round.
    again: f32,
    /// The echo with its top taken off, and how much of the top is taken off each time round.
    dull: f32,
    damp: f32,
    /// Where it is in the slow turn that moves its length, and how fast that goes round.
    turn: f32,
    speed: f32,
}

#[derive(Default)]
struct Side {
    echoes: [Echo; 8],
    smears: [Echo; 4],
}

/// The chain that spreads a sound out in time, the low parts first: the drip of a spring.
#[derive(Default)]
struct Drip {
    /// What came out of each stage over the last few frames, and what went into the first.
    kept: Box<[f32]>,
    /// How many frames each stage looks back.
    stretch: usize,
    at: usize,
}

impl Drip {
    #[allow(clippy::disallowed_macros)]
    fn new(rate: f32) -> Self {
        let stretch = ((rate / (2.0 * DRIP_BELOW_HZ)).round() as usize).max(1);
        Self { kept: vec![0.0; (DRIP_STAGES + 1) * stretch].into(), stretch, at: 0 }
    }

    fn next(&mut self, x: f32) -> f32 {
        let (mut through, mut before) = (x, self.kept[self.at]);
        self.kept[self.at] = x;
        for stage in 1..=DRIP_STAGES {
            let slot = stage * self.stretch + self.at;
            let was = self.kept[slot];
            let out = DRIP * through + before - DRIP * was;
            self.kept[slot] = out;
            (through, before) = (out, was);
        }
        self.at = (self.at + 1) % self.stretch;
        through
    }
}

/// What a space is set to for one chunk, worked out from the settings.
#[derive(Clone, Copy, Default)]
struct Now {
    dense: f32,
    /// How far the length of each echo moves, in frames.
    moves: f32,
    /// What makes up for echoes of another length being louder or quieter than the hall's.
    level: f32,
    /// The same for the long echoes of the low end.
    low_level: f32,
    /// How loud the first reflections are.
    first: f32,
    character: f32,
    /// How long a bloom takes to swell, or the sub-bass of a dungeon or a cavern, in frames.
    swell: f32,
    /// How many times over the sub-bass comes in again.
    swells: f32,
    /// How fast the rumble follows the strength of the sound, and what makes its noise as
    /// loud as the sound.
    follows: f32,
    rumbles: f32,
    /// How far each echo wanders to the other side, and how far the wandering gets in a frame.
    swirl: f32,
    turns: f32,
    /// How much of what a shimmer moves up an octave is fed back.
    fed: f32,
    /// The two ends of the narrow tone of a spring, and the top of what a shimmer feeds back.
    low: f32,
    high: f32,
    slide: f32,
}

/// One space of one type. The reverb has two, so that one type can fade to another.
#[derive(Default)]
struct Space {
    kind: usize,
    sides: [Side; 2],
    /// The long echoes of the low end, and the filters that take the low end out for them:
    /// one that parts the two, and one more for each part to make the cut steep.
    long: [Echo; 8],
    split: [Filter; 3],
    /// The filters that keep only the sub-bass of what swells.
    sub: [Filter; 2],
    /// The rumble: what its noise is drawn from, the filter that keeps the noise around its
    /// frequency, and how strong the sound is that swells.
    luck: u32,
    rumble: Filter,
    strong: f32,
    /// Where the echoes of a cavern are on their way to the other side and back.
    round: f32,
    spreads: [Echo; 4],
    drip: Drip,
    shifter: Shifter,
    /// What a shimmer has moved up an octave, on its way back into the space.
    climb: DelayLine,
    /// What the narrow tone of a spring takes off at each end, in two steps.
    lows: f32,
    lower: f32,
    highs: f32,
    higher: f32,
    now: Now,
    /// Nothing has been played through it since it was cleared, so there is nothing to slide from.
    fresh: bool,
}

/// How much of the top a low pass in an echo must take off each time round, so that what
/// is at `hz` comes back `kept` times as loud from it.
fn closes(kept: f32, hz: f32, rate: f32) -> f32 {
    let (kept, turn) = (kept * kept, (TAU * hz / rate).cos());
    ((1.0 - kept * turn) - (kept * (1.0 - turn) * (2.0 - kept * (1.0 + turn))).sqrt()) / (1.0 - kept)
}

/// How much louder a steady sound comes out of an echo of this length than it went in, as power.
fn rings(length: f32, decay: f32) -> f32 {
    1.0 / (1.0 - 10f32.powf(-6.0 * length / decay))
}

impl Space {
    fn clear(&mut self) {
        let sides = self.sides.iter_mut().flat_map(|side| side.echoes.iter_mut().chain(&mut side.smears));
        for echo in sides.chain(&mut self.spreads).chain(&mut self.long) {
            echo.line.clear();
            echo.dull = 0.0;
        }
        self.split = Default::default();
        self.sub = Default::default();
        (self.rumble, self.strong) = Default::default();
        self.drip.kept.fill(0.0);
        self.shifter.clear();
        self.climb.clear();
        (self.lows, self.lower, self.highs, self.higher, self.fresh) = (0.0, 0.0, 0.0, 0.0, true);
    }

    /// Takes the settings in for one chunk.
    fn set(&mut self, set: &[f32], rate: f32) {
        let kind = &KINDS[self.kind];
        let longer = kind.scale * 2f32.powf(2.0 * set[SIZE] - 1.0);
        // The time over which the top is 60 dB down, and the time over which the level is.
        let top_decay = set[DECAY] * 0.001 * rate;
        let decay = top_decay * kind.slow;
        let hall = ECHOES[4] * rate / 44_100.0;
        let damp = ((set[DAMP] * kind.damps + kind.warm) * 0.7).min(0.9);
        for (side, spread) in self.sides.iter_mut().zip([0.0, SPREAD]) {
            for (echo, length) in side.echoes.iter_mut().zip(ECHOES) {
                echo.length = ((length + spread) * rate / 44_100.0 * longer) as usize as f32;
                // Quieter each time round by as much as takes it down 60 dB in the decay time.
                echo.again = 10f32.powf(-3.0 * echo.length / decay);
                echo.damp = if kind.slow > 1.0 {
                    // The low pass takes off what the level leaves on.
                    let left_on = 10f32.powf(-3.0 * echo.length * (1.0 / top_decay - 1.0 / decay));
                    closes(left_on, DUNGEON_TOP_HZ * 0.0625f32.powf(set[DAMP]), rate)
                } else {
                    damp
                };
            }
        }
        for (spread, ms) in self.spreads.iter_mut().zip(SPREADS_MS) {
            spread.length = (ms * kind.smear * 0.001 * rate) as usize as f32;
        }
        let low_longer = longer.clamp(LOWS_SHORTEST, LOWS_LONGEST);
        for (echo, ms) in self.long.iter_mut().zip(LOWS_MS) {
            echo.length = (ms * low_longer * 0.001 * rate) as usize as f32;
            echo.again = 10f32.powf(-3.0 * echo.length / decay);
        }
        // The shorter the echoes of the space, the higher the pitches they start to be few at.
        self.split.iter_mut().for_each(|filter| filter.set(LOWS_BELOW_HZ / longer, FLAT, rate));
        self.sub.iter_mut().for_each(|filter| filter.set(SUB_BASS_HZ, FLAT, rate));
        self.rumble.set(RUMBLE_HZ, FLAT, rate);
        let low_length = LOWS_MS.iter().sum::<f32>() / 8.0 * low_longer * 0.001 * rate;
        let keep = |hz: f32| 1.0 - (-TAU * hz / rate).exp();
        // A space whose level falls slowly holds more sound, so it is louder: by 6 dB in a
        // dungeon. It is turned down by two thirds of that. Then a sound from the middle comes
        // out of a dungeon as loud as out of a hall, and hiss 4 dB quieter than it went in.
        let held = kind.slow.powf(-1.0 / 3.0);
        let character = set[CHARACTER];
        self.now = Now {
            // A cloud is as smeared as its character says.
            dense: if self.kind == CLOUD { 0.3 + 0.5 * character } else { kind.dense },
            moves: (set[MOVEMENT] + kind.moves) * MOVES_MS * 0.001 * rate,
            level: held * (rings(hall, decay) / rings(hall * longer, decay)).sqrt(),
            low_level: held * LOWS_LEVEL * (rings(hall, decay) / rings(low_length, decay)).sqrt(),
            first: character * FIRST / (2.0 * INTO),
            character,
            // A bloom: from 50 ms to 2 seconds.
            swell: if kind.swells > 0.0 { kind.swell_ms * 0.001 } else { 0.05 * 40f32.powf(character) } * rate,
            swells: kind.swells * character,
            follows: approach(kind.swell_ms / 4.0, rate),
            rumbles: RUMBLE / RUMBLE_LEFT * (rate / 48_000.0).sqrt(),
            swirl: kind.swirl,
            turns: 1.0 / ((SWIRL_SECONDS.0 + (SWIRL_SECONDS.1 - SWIRL_SECONDS.0) * set[MOVEMENT]) * rate),
            // Each time round is quieter by as much as the space is over that time, at the least.
            fed: character * 10f32.powf(-3.0 * (CLIMB_MS + 25.0) * 0.001 * rate / decay).min(FED_BACK),
            low: keep(if self.kind == SPRING { 150.0 } else { 5.0 }),
            high: keep(if self.kind == SPRING { DRIP_BELOW_HZ } else { 6000.0 }),
            slide: approach(200.0, rate),
        };
        if self.fresh {
            let echoes = self.sides.iter_mut().flat_map(|side| &mut side.echoes).chain(&mut self.long);
            echoes.for_each(|echo| echo.back = echo.length);
            self.fresh = false;
        }
    }

    /// The next frame of each side. `before` is the sound on its way in, and `wait` how
    /// far back in it the space starts to answer.
    fn next(&mut self, before: &DelayLine, wait: f32, rate: f32) -> [f32; 2] {
        let (kind, now) = (&KINDS[self.kind], self.now);
        // The sound comes in again and again, louder each time, over the time of the swell.
        let steps = || SWELLS.iter().map(|step| before.read(wait + 1.0 + now.swell * step.abs()) * step);
        let all = SWELLS.iter().map(|step| step * step).sum::<f32>();
        let swelled = || steps().sum::<f32>() / all.sqrt();
        let mut goes_in = if self.kind == BLOOM { swelled() } else { before.read(wait + 1.0) };
        if self.kind == SPRING {
            self.lows += (goes_in - self.lows) * now.low;
            self.lower += (goes_in - self.lows - self.lower) * now.low;
            self.highs += (goes_in - self.lows - self.lower - self.highs) * now.high;
            self.higher += (self.highs - self.higher) * now.high;
            goes_in = 1.8 * (self.higher + (self.drip.next(self.higher) - self.higher) * now.character);
        }
        if now.dense > 0.0 {
            for spread in &mut self.spreads {
                let back = spread.line.tap(spread.length as usize);
                let kept = goes_in + back * now.dense;
                spread.line.write(kept);
                goes_in = back - kept * now.dense;
            }
        }
        if self.kind == SHIMMER {
            // What goes into the space comes round again an octave higher, and that again
            // an octave higher still. Nothing in this loop makes a sound louder, so it
            // cannot run away, whatever is set.
            goes_in += self.climb.tap(usize::MAX) * now.fed;
            self.highs += (goes_in - self.highs) * now.high;
            self.climb.write(self.shifter.next(self.highs, 2.0));
        }
        let [below, _, above] = self.split[0].next(goes_in);
        let (mut low, high) = (self.split[1].next(below)[LOW], self.split[2].next(above)[HIGH]);
        if now.swells > 0.0 {
            // In a dungeon and in a cavern, only the sub-bass swells. A rumble swells with
            // it: noise that is as strong as all of the sound that comes in.
            let power = steps().map(|step| step * step).sum::<f32>() / all;
            self.strong += (power - self.strong) * now.follows;
            self.luck = self.luck.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let noise = (self.luck >> 8) as f32 / (1 << 23) as f32 - 1.0;
            let rumble = self.rumble.next(noise)[BAND] * self.strong.sqrt() * now.rumbles;
            let sub = self.sub[0].next(swelled() + rumble)[LOW];
            low += self.sub[1].next(sub)[LOW] * now.swells;
        }
        self.round = (self.round + now.turns).fract();
        let round = self.round;
        let mut wet = [0.0; 2];
        for (here, side) in self.sides.iter_mut().enumerate() {
            for (k, echo) in side.echoes.iter_mut().enumerate() {
                echo.back += (echo.length - echo.back) * now.slide;
                let mut at = echo.back;
                if now.moves > 0.0 {
                    echo.turn = (echo.turn + echo.speed).fract();
                    let across = 2.0 * echo.turn - 1.0;
                    at += now.moves * (1.0 + 4.0 * across * (1.0 - across.abs()));
                }
                let back = echo.line.read(at);
                echo.dull = back + (echo.dull - back) * echo.damp;
                echo.line.write(high + echo.dull * echo.again);
                // In a cavern each echo wanders to the other side and back, each at a place
                // of its own on the way. The echoes of the two sides start at opposite ends.
                let across = 2.0 * (round + k as f32 / 8.0 + here as f32 / 2.0).fract() - 1.0;
                let over = now.swirl * (0.5 + 2.0 * across * (1.0 - across.abs()));
                wet[here] += back * (1.0 - over);
                wet[1 - here] += back * over;
            }
        }
        for (side, wet) in self.sides.iter_mut().zip(&mut wet) {
            for smear in &mut side.smears {
                let back = smear.line.tap(smear.length as usize);
                smear.line.write(*wet + back * 0.5);
                *wet = back - *wet;
            }
            *wet *= now.level;
        }
        // The long echoes of the low end. What comes out of each goes into all of them, so
        // that they ring at many pitches that are close together, and not each at its own.
        let mut round = [0.0; 8];
        for (k, (echo, round)) in self.long.iter_mut().zip(&mut round).enumerate() {
            echo.back += (echo.length - echo.back) * now.slide;
            let back = echo.line.read(echo.back);
            wet[0] += back * LOWS_OUT[0][k] * now.low_level;
            wet[1] += back * LOWS_OUT[1][k] * now.low_level;
            *round = back * echo.again;
        }
        for step in [1, 2, 4] {
            for k in (0..8).filter(|k| k & step == 0) {
                (round[k], round[k + step]) = (round[k] + round[k + step], round[k] - round[k + step]);
            }
        }
        for ((echo, round), way_up) in self.long.iter_mut().zip(round).zip(LOWS_IN) {
            echo.line.write(low * way_up + round * std::f32::consts::FRAC_1_SQRT_2 * 0.5);
        }
        for (wet, later) in wet.iter_mut().zip([1.0, 1.11]) {
            for (ms, level) in kind.first {
                *wet += before.read(wait + 1.0 + (ms * later * 0.001 * rate).round()) * level * now.first;
            }
        }
        wet
    }
}

/// A space: the sound rings on after it has stopped. It has ten types of space.
pub struct Reverb {
    rate: f32,
    before: DelayLine,
    /// The pre-delay now, in frames.
    wait: f32,
    spaces: [Space; 2],
    /// Which of the two spaces is the type that is set.
    using: usize,
    /// How far the fade to that space from the other has got: 1 is all the way.
    faded: f32,
    /// What the low cut takes off.
    low: f32,
    mix: f32,
    glide: f32,
    started: bool,
}

impl Module for Reverb {
    const DESCRIPTOR: Descriptor = Descriptor::new("noot.reverb", "Reverb")
        .inputs(&[Port::stereo("in")])
        .outputs(&[Port::stereo("out")])
        .params(&[
            Param::new("decay", "ms", 100.0, 20_000.0, 1800.0).exponential(),
            Param::new("damping", "", 0.0, 1.0, 0.4),
            Param::new("pre-delay", "ms", 0.0, LONGEST_PRE_DELAY_MS, 10.0),
            Param::new("width", "", 0.0, 1.0, 1.0),
            Param::new("mix", "", 0.0, 1.0, 0.25),
            Param::switch("type", &TYPES, HALL),
            Param::new("size", "", 0.0, 1.0, 0.5),
            Param::new("low cut", "Hz", 20.0, 1000.0, 20.0).exponential(),
            Param::new("movement", "", 0.0, 1.0, 0.0),
            Param::new("character", "", 0.0, 1.0, 0.5),
        ]);
    const HELP: Help = Help::new(
        "Puts the sound in a space. The type says what kind of space: a room, a chamber, a hall, a metal plate \
         or a spring. Three are not real places: a cloud is a huge slow wash, a shimmer climbs an octave as it \
         rings, and a bloom swells up after the note. A dungeon is dark: its top dies away and its low end rings \
         on. A cavern is far bigger than a hall, and its echoes wander from side to side.",
        &[
            Str::new(
                "How long the space rings. In a dungeon, how long the top takes to die away: the low end rings \
                 four times as long.",
            ),
            Str::new(
                "How quickly the high end dies away in the space. In a dungeon, how far down the top has died \
                 away after the decay time.",
            ),
            Str::new("How long after the sound the space starts to answer."),
            Str::new("How wide the space is from left to right: 0 is mono."),
            Str::new("The balance of the sound and the space: 0 is only the sound, 1 only the space."),
            Str::new("The kind of space. Changing it fades from one to the other."),
            Str::new("How big the space is, for its type: in the middle it is as big as such a space usually is."),
            Str::new("Keeps the low end of the sound out of the space. At the bottom, nothing is kept out."),
            Str::new(
                "How much the space moves: its echoes get a little longer and shorter all the time. In a cavern, \
                 also how fast its echoes wander from side to side.",
            ),
            Str::new(
                "The thing that belongs to the type. Spring: how much it drips. Shimmer: how much is fed back an \
                 octave higher. Bloom: how long it takes to swell. Cloud: how smeared it is. Dungeon and cavern: \
                 how much the sub-bass swells after the sound, and how loud the rumble is that swells with it \
                 for any sound. The others: how strong the first reflections are.",
            ),
        ],
    );

    const LISTING: noot_module_api::Listing = noot_module_api::Listing::new(noot_module_api::group::DELAY_AND_REVERB);

    fn new() -> Self {
        Self {
            rate: 0.0,
            before: DelayLine::default(),
            wait: 0.0,
            spaces: Default::default(),
            using: 0,
            faded: 1.0,
            low: 0.0,
            mix: 0.0,
            glide: 0.0,
            started: false,
        }
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.rate = sample_rate as f32;
        let frames = |at_44100: f32| (at_44100 * self.rate / 44_100.0) as usize;
        let ms = |ms: f32| (ms * 0.001 * self.rate) as usize;
        for space in &mut self.spaces {
            for (side, spread) in space.sides.iter_mut().zip([0.0, SPREAD]) {
                for (k, (echo, length)) in side.echoes.iter_mut().zip(ECHOES).enumerate() {
                    echo.line = DelayLine::new(frames((length + spread) * LONGEST_SCALE) + ms(4.0 * MOVES_MS) + 4);
                    // Each echo moves at a speed of its own, from a third of a turn a second.
                    echo.speed = (0.31 + 0.17 * k as f32 + spread * 0.003) / self.rate;
                    echo.turn = k as f32 / 8.0;
                }
                for (smear, length) in side.smears.iter_mut().zip(SMEARS) {
                    smear.length = frames(length + spread) as f32;
                    smear.line = DelayLine::new(frames(length + spread));
                }
            }
            for (spread, length) in space.spreads.iter_mut().zip(SPREADS_MS) {
                spread.line = DelayLine::new(ms(length * 5.0) + 2);
            }
            for (echo, length) in space.long.iter_mut().zip(LOWS_MS) {
                echo.line = DelayLine::new(ms(length * LOWS_LONGEST) + 4);
            }
            space.drip = Drip::new(self.rate);
            space.shifter = Shifter::new(ms(50.0));
            space.climb = DelayLine::new(ms(CLIMB_MS));
            space.fresh = true;
        }
        self.before = DelayLine::new(ms(LONGEST_PRE_DELAY_MS + LONGEST_AFTER_MS) + 3);
        self.glide = approach(20.0, self.rate);
    }

    fn process(&mut self, p: &mut Process) {
        let set = p.params;
        let wait = set[PRE_DELAY] * self.rate / 1000.0;
        let kind = (set[TYPE].round() as usize).min(CAVERN);
        if !self.started {
            // Nothing has been played yet, so there is nothing to glide or to fade from.
            (self.wait, self.mix, self.started) = (wait, set[MIX], true);
            self.spaces[self.using].kind = kind;
        } else if kind != self.spaces[self.using].kind && self.faded >= 1.0 {
            // Another type: the space that is not in use is made that type and faded to.
            (self.using, self.faded) = (1 - self.using, 0.0);
            self.spaces[self.using].clear();
            self.spaces[self.using].kind = kind;
        }
        self.spaces[self.using].set(set, self.rate);
        if self.faded < 1.0 {
            self.spaces[1 - self.using].set(set, self.rate);
        }
        let fade = 1.0 / (TYPE_FADE_MS * 0.001 * self.rate);
        // At the bottom of the low cut, nothing is cut.
        let low_cut = if set[LOW_CUT] > 20.5 { 1.0 - (-TAU * set[LOW_CUT] / self.rate).exp() } else { 0.0 };
        let (near, far) = ((1.0 + set[WIDTH]) / 2.0, (1.0 - set[WIDTH]) / 2.0);
        let (input, output) = (p.inputs.port(0), p.outputs.port(0));
        for i in 0..p.frames {
            self.mix += (set[MIX] - self.mix) * self.glide;
            self.wait += (wait - self.wait) * self.glide;
            let dry = [input[i], input[p.frames + i]];
            let goes_in = (dry[0] + dry[1]) * INTO;
            self.low += (goes_in - self.low) * low_cut;
            self.before.write(if low_cut > 0.0 { goes_in - self.low } else { goes_in });
            let mut wet = self.spaces[self.using].next(&self.before, self.wait, self.rate);
            if self.faded < 1.0 {
                let from = self.spaces[1 - self.using].next(&self.before, self.wait, self.rate);
                wet = [from[0] + (wet[0] - from[0]) * self.faded, from[1] + (wet[1] - from[1]) * self.faded];
                self.faded = (self.faded + fade).min(1.0);
            }
            output[i] = dry[0] + (wet[0] * near + wet[1] * far - dry[0]) * self.mix;
            output[p.frames + i] = dry[1] + (wet[1] * near + wet[0] * far - dry[1]) * self.mix;
        }
    }
}
