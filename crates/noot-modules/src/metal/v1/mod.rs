//! Metal drums: a kit of twelve pieces of metal that are hit, each worked out from a model
//! of how it rings. Which piece a note plays goes by the name of the note, in any octave,
//! and each piece stands where the drum of the drum synth stands that does the same work:
//! C is the barrel (the kick), C sharp the bar (the rimshot), D the lid (the snare), D sharp
//! the chain (the clap), E the can, F, G and A the three pipes (the toms), F sharp the tick
//! and A sharp the plate (the two hats), G sharp the anvil (the cowbell) and B the sheet.
//! The research, the reasons and the figures are in `design/DRUM_SYNTHS.md`.

use noot_dsp::{BAND, Filter, Place, approach, db_to_gain, semitones};
use noot_module_api::*;
use std::f32::consts::{PI, TAU};

pub const BARREL_PITCH: usize = 0;
pub const BARREL_RING: usize = 1;
pub const BARREL_LEVEL: usize = 2;
pub const BAR_PITCH: usize = 3;
pub const BAR_RING: usize = 4;
pub const BAR_LEVEL: usize = 5;
pub const LID_PITCH: usize = 6;
pub const LID_RING: usize = 7;
pub const LID_LEVEL: usize = 8;
pub const CHAIN_LENGTH: usize = 9;
pub const CHAIN_LEVEL: usize = 10;
pub const CAN_PITCH: usize = 11;
pub const CAN_RING: usize = 12;
pub const CAN_LEVEL: usize = 13;
pub const PIPE_PITCH: usize = 14;
pub const PIPE_RING: usize = 15;
pub const PIPE_LEVEL: usize = 16;
pub const PLATE_PITCH: usize = 17;
pub const TICK_RING: usize = 18;
pub const PLATE_RING: usize = 19;
pub const PLATE_LEVEL: usize = 20;
pub const ANVIL_PITCH: usize = 21;
pub const ANVIL_RING: usize = 22;
pub const ANVIL_LEVEL: usize = 23;
pub const SHEET_PITCH: usize = 24;
pub const SHEET_RING: usize = 25;
pub const SHEET_LEVEL: usize = 26;
pub const BEATER: usize = 27;
pub const DULL: usize = 28;
pub const BEND: usize = 29;
pub const RATTLE: usize = 30;
pub const VOLUME: usize = 31;

/// The steps, in any octave, of the note that names each piece.
pub const BARREL: i32 = 0;
pub const BAR: i32 = 1;
pub const LID: i32 = 2;
pub const CHAIN: i32 = 3;
pub const CAN: i32 = 4;
pub const LOW_PIPE: i32 = 5;
pub const TICK: i32 = 6;
pub const MID_PIPE: i32 = 7;
pub const ANVIL: i32 = 8;
pub const HIGH_PIPE: i32 = 9;
pub const PLATE: i32 = 10;
pub const SHEET: i32 = 11;

/// The most tones a piece has: fourteen overtones, each of which can be a pair.
const MOST: usize = 28;
/// How long the beater is on the metal, in turns of the lowest tone of the piece: a soft
/// mallet, which gives little but that tone, and a steel hammer, which gives every overtone.
const TOUCH: [f32; 2] = [0.6, 0.02];
/// A key that is hit more softly is a softer beater, by up to this much.
const SOFTER: f32 = 0.4;
/// How much sooner a higher overtone dies: its ring time goes down with its pitch to this
/// power. The first is a steel sheet that was measured, and the second is wood.
const STEEL: f32 = 0.4;
const WOOD: f32 = 2.0;
/// A piece that is round is never quite round, so each of its overtones is two tones a
/// little apart, which beat. How far apart goes by turns through these shares of what the
/// piece gives, so that no two pairs beat alike. And how loud the two are.
const APART: [f32; 7] = [1.0, 0.45, 0.8, 0.3, 0.65, 0.9, 0.5];
const PAIR: [f32; 2] = [0.8, 0.6];
/// How loud a piece is against the levels of its tones, taken as tones that do not fit.
const LOUD: f32 = 0.45;
/// The loose parts of a piece rattle while its lowest tone moves more than this share of
/// what a full hit gives it.
pub const RATTLE_FROM: f32 = 0.15;
/// The rattle is a band of noise around this, in Hz, and this loud.
const RATTLE_HZ: f32 = 4500.0;
const RATTLE_LEVEL: f32 = 1.8;
/// The shimmer of the sheet is a band of noise around this, in Hz, and this loud. It comes
/// up over this share of the ring time of the sheet.
const SHIMMER_HZ: f32 = 3500.0;
const SHIMMER_LEVEL: f32 = 0.5;
const BLOOMS_OVER: f32 = 0.1;
/// The pitch of the piece is worked out again once for this many frames while it is bent.
const STEP: usize = 16;
/// A piece that is cut fades out over this long, so that it does not click.
const CUT_MS: f32 = 5.0;
const PAN_MS: f32 = 5.0;
/// Below this a piece has stopped.
const QUIET: f32 = 1e-4;

/// The middle and the high pipe against the low one: a fifth and an octave, as the toms of
/// the drum synth.
pub const PIPES: [f32; 3] = [1.0, 1.5, 2.0];
/// The six tones of the links of the chain, in Hz. They are in the ratios of the six square
/// waves of the cymbal of the Roland TR-808, which do not fit each other.
pub const LINKS: [f32; 6] = [1000.0, 1483.0, 1800.0, 2546.0, 2630.0, 3897.0];
/// A link rings for this long, in ms.
const LINK_MS: f32 = 70.0;
/// The first two links fall this far apart, in ms, and each gap after it is this many times
/// the gap before.
const LINK_GAP_MS: f32 = 3.0;
const LINKS_SLOW: f32 = 1.12;

/// What a piece is.
pub struct Piece {
    /// Its overtones: how many times the pitch of the lowest each of them is, and how loud.
    pub overtones: &'static [(f32, f32)],
    /// How far apart the two tones of each of its overtones are, as a share of their pitch.
    /// 0 is for a piece whose overtones are single tones.
    pub pairs: f32,
    /// How much of "bend" a hard hit bends it by. A thin piece bends, and a stiff one does not.
    pub bends: f32,
    /// How much of "rattle" its loose parts make.
    pub rattles: f32,
    /// How much shimmer comes up after a hard hit.
    pub blooms: f32,
}

/// A round plate that is held at its edge: the top of an oil barrel.
pub const A_BARREL: Piece = Piece {
    overtones: &[
        (1.0, 1.0),
        (2.081, 0.7),
        (3.414, 0.5),
        (3.893, 0.45),
        (4.996, 0.35),
        (5.953, 0.3),
        (6.819, 0.25),
        (8.279, 0.2),
        (8.722, 0.18),
        (8.882, 0.15),
        (10.866, 0.12),
        (11.754, 0.1),
    ],
    pairs: 0.01,
    bends: 1.0,
    rattles: 0.4,
    blooms: 0.0,
};
/// A bar of steel that is free at both ends.
pub const A_BAR: Piece = Piece {
    overtones: &[(1.0, 1.0), (2.757, 0.6), (5.404, 0.4), (8.933, 0.25), (13.34, 0.15)],
    pairs: 0.0,
    bends: 0.0,
    rattles: 0.0,
    blooms: 0.0,
};
/// The lid of a pot or of a bin.
pub const A_LID: Piece = Piece {
    overtones: &[(1.0, 1.0), (3.2, 0.8), (6.23, 0.7), (6.27, 0.6), (9.92, 0.6), (14.15, 0.5)],
    pairs: 0.012,
    bends: 1.0,
    rattles: 1.0,
    blooms: 0.0,
};
/// A drinks can.
pub const A_CAN: Piece = Piece {
    overtones: &[(1.0, 1.0), (2.77, 0.8), (3.85, 0.8), (5.81, 0.7), (9.72, 0.6)],
    pairs: 0.015,
    bends: 0.5,
    rattles: 0.6,
    blooms: 0.0,
};
/// A tube of steel, as measured on tubular bells.
pub const A_PIPE: Piece = Piece {
    overtones: &[(1.0, 1.0), (2.71, 0.7), (5.19, 0.5), (8.32, 0.35), (11.98, 0.25), (16.06, 0.15)],
    pairs: 0.002,
    bends: 0.0,
    rattles: 0.0,
    blooms: 0.0,
};
/// A round plate that is free at its edge. Its high overtones are the loud ones: it is the
/// hat of the kit.
pub const A_PLATE: Piece = Piece {
    overtones: &[
        (1.0, 0.3),
        (1.729, 0.45),
        (2.328, 0.6),
        (3.906, 0.8),
        (4.11, 0.8),
        (6.30, 0.9),
        (6.71, 0.9),
        (7.34, 0.8),
        (8.80, 0.8),
        (10.07, 0.7),
        (11.40, 0.7),
        (13.92, 0.6),
    ],
    pairs: 0.008,
    bends: 1.0,
    rattles: 0.3,
    blooms: 0.0,
};
/// An anvil. No measured one was found: these are a choice. Two pairs of its overtones are
/// close together, which makes it sing.
pub const AN_ANVIL: Piece = Piece {
    overtones: &[
        (1.0, 1.0),
        (1.004, 0.8),
        (1.63, 0.6),
        (2.76, 0.7),
        (2.77, 0.6),
        (4.1, 0.5),
        (5.43, 0.4),
        (5.47, 0.35),
    ],
    pairs: 0.0,
    bends: 0.0,
    rattles: 0.0,
    blooms: 0.0,
};
/// A flat sheet twice as long as it is wide, that rests on its edges.
pub const A_SHEET: Piece = Piece {
    overtones: &[
        (1.0, 1.0),
        (1.6, 0.8),
        (2.6, 0.7),
        (3.4, 0.6),
        (4.0, 0.6),
        (5.0, 0.5),
        (5.8, 0.5),
        (6.4, 0.45),
        (7.4, 0.4),
        (8.0, 0.4),
        (8.2, 0.35),
        (9.0, 0.3),
        (10.4, 0.3),
        (10.6, 0.25),
    ],
    pairs: 0.0,
    bends: 1.0,
    rattles: 0.5,
    blooms: 1.0,
};

/// A piece of the kit that rings: what it is, which settings are its pitch, its ring and its
/// level, and how many times that pitch it sounds at.
struct Part {
    piece: &'static Piece,
    pitch: usize,
    ring: usize,
    level: usize,
    times: f32,
}

const fn part(piece: &'static Piece, pitch: usize, times: f32) -> Part {
    Part { piece, pitch, ring: pitch + 1, level: pitch + 2, times }
}

/// The pieces that ring, in the order that the module holds them. The tick is the plate,
/// held. The chain is not here: it is many small hits.
const KIT: [Part; 10] = [
    part(&A_BARREL, BARREL_PITCH, 1.0),
    part(&A_BAR, BAR_PITCH, 1.0),
    part(&A_LID, LID_PITCH, 1.0),
    part(&A_CAN, CAN_PITCH, 1.0),
    part(&A_PIPE, PIPE_PITCH, PIPES[0]),
    part(&A_PIPE, PIPE_PITCH, PIPES[1]),
    part(&A_PIPE, PIPE_PITCH, PIPES[2]),
    Part { piece: &A_PLATE, pitch: PLATE_PITCH, ring: PLATE_RING, level: PLATE_LEVEL, times: 1.0 },
    part(&AN_ANVIL, ANVIL_PITCH, 1.0),
    part(&A_SHEET, SHEET_PITCH, 1.0),
];
const THE_PLATE: usize = 7;

/// Which of `KIT` the note of a step plays. The chain has none.
fn part_of(step: i32) -> Option<usize> {
    Some(match step {
        BARREL => 0,
        BAR => 1,
        LID => 2,
        CAN => 3,
        LOW_PIPE => 4,
        MID_PIPE => 5,
        HIGH_PIPE => 6,
        TICK | PLATE => THE_PLATE,
        ANVIL => 8,
        SHEET => 9,
        _ => return None,
    })
}

/// How the kit is hit: the four settings that are for every piece.
struct How {
    beater: f32,
    dull: f32,
    bend: f32,
    rattle: f32,
}

/// A tone that turns and dies away by itself.
#[derive(Clone, Copy, Default)]
struct Tone {
    /// One frame turns it by an angle and makes it a little smaller.
    turn: [f32; 2],
    at: [f32; 2],
    /// How many times the pitch of the piece it sounds at, how loud it is, and what one
    /// frame makes of its size.
    ratio: f32,
    level: f32,
    smaller: f32,
}

/// A piece of metal that rings. A new hit adds to what it is doing.
#[derive(Clone, Copy)]
struct Body {
    tones: [Tone; MOST],
    count: usize,
    /// What its tones together are made softer by, so that the pieces are as loud as each other.
    even: f32,
    /// Its lowest tone, in Hz, and how far over that the hit has bent it, in semitones.
    hz: f32,
    lift: f32,
    /// The beater is on the metal for `touch` frames, and has been for `at` of them.
    touch: usize,
    at: usize,
    /// How hard the hit is that is on the metal now.
    push: f32,
    /// How much of the rattle and of the shimmer the piece has.
    rattles: f32,
    blooms: f32,
    /// What the shimmer follows: the square of how hard the piece was hit, dying away with
    /// its lowest tone. And the shimmer, which comes up to that slowly.
    glow: f32,
    bloom: f32,
    blooms_in: f32,
    /// Where its noise has got to. A hit from silence starts it at the same place, so every
    /// such hit is the same.
    noise: u32,
    rattle: Filter,
    shimmer: Filter,
    /// How loud it is against how it was hit: a volume that comes after the hit changes it.
    hit: f32,
    gain: f32,
    place: Place,
    /// The note that hit it last.
    note: u32,
    cut: bool,
    fade: f32,
}

impl Default for Body {
    fn default() -> Self {
        Self {
            tones: [Tone::default(); MOST],
            count: 0,
            even: 1.0,
            hz: 100.0,
            lift: 0.0,
            touch: 0,
            at: 0,
            push: 0.0,
            rattles: 0.0,
            blooms: 0.0,
            glow: 0.0,
            bloom: 0.0,
            blooms_in: 0.0,
            noise: 0x2545_F491,
            rattle: Filter::default(),
            shimmer: Filter::default(),
            hit: 1.0,
            gain: 1.0,
            place: Place::default(),
            note: 0,
            cut: false,
            fade: 1.0,
        }
    }
}

impl Body {
    /// The piece has stopped moving.
    fn quiet(&self) -> bool {
        let still = |tone: &Tone| tone.at[0].abs() + tone.at[1].abs() < QUIET;
        self.at >= self.touch && self.bloom < QUIET && self.glow < QUIET && self.tones[..self.count].iter().all(still)
    }

    /// Hits the piece, which sounds at `hz` and rings for `ring` ms. It goes on with what it
    /// was doing: the hit adds to that.
    fn strike(&mut self, piece: &Piece, hz: f32, ring: f32, e: &Event, how: &How, rate: f32) {
        if self.quiet() || self.cut {
            *self = Self::default();
        }
        self.place.move_to(0.0);
        (self.note, self.cut, self.fade, self.gain) = (e.note, false, 1.0, 1.0);
        let hard = e.velocity.clamp(0.0, 1.0);
        (self.hit, self.push) = (hard.max(0.01), hard);
        let beater = (how.beater - SOFTER * (1.0 - hard)).clamp(0.0, 1.0);
        let touch = TOUCH[0] * (TOUCH[1] / TOUCH[0]).powf(beater) / hz;
        (self.touch, self.at) = (((touch * rate) as usize).max(2), 0);

        self.set_tones(piece.overtones, piece.pairs, hz, ring, how.dull, rate);
        // A hard hit stretches a thin piece, which lifts its pitch.
        self.lift = self.lift.max(how.bend * piece.bends * hard * hard);
        (self.rattles, self.blooms) = (how.rattle * piece.rattles, piece.blooms);
        self.glow = self.glow.max(hard * hard);
        self.blooms_in = approach(BLOOMS_OVER * ring, rate);
        self.rattle.set(RATTLE_HZ, 0.3, rate);
        self.shimmer.set(SHIMMER_HZ, 0.4, rate);
        self.tune(rate);
    }

    /// Gives the piece its tones. The lowest rings for `ring` ms, and a higher one for less.
    /// With `pairs`, each overtone over the lowest is two tones that far apart.
    fn set_tones(&mut self, overtones: &[(f32, f32)], pairs: f32, hz: f32, ring: f32, dull: f32, rate: f32) {
        let sooner = STEEL + (WOOD - STEEL) * dull;
        let (mut count, mut loud) = (0, 0.0);
        for (which, (ratio, level)) in overtones.iter().enumerate() {
            let apart = pairs * APART[which % APART.len()];
            let pair = [(ratio * (1.0 - apart), level * PAIR[0]), (ratio * (1.0 + apart), level * PAIR[1])];
            let single = [(*ratio, *level)];
            for (ratio, level) in if which > 0 && pairs > 0.0 { &pair[..] } else { &single[..] } {
                let seconds = (ring * 0.001 * ratio.powf(-sooner)).max(0.001);
                let tone = &mut self.tones[count];
                (tone.ratio, tone.level, tone.smaller) = (*ratio, *level, (-6.908 / (seconds * rate)).exp());
                (count, loud) = (count + 1, loud + level * level);
            }
        }
        (self.hz, self.count, self.even) = (hz, count, LOUD / loud.sqrt());
    }

    /// Puts each tone at its pitch, with the bend that the piece has now.
    fn tune(&mut self, rate: f32) {
        let bent = self.hz * semitones(self.lift);
        for tone in &mut self.tones[..self.count] {
            let angle = TAU * bent * tone.ratio / rate;
            // What is too high for the sample rate is left out.
            let smaller = if angle < 0.9 * PI { tone.smaller } else { 0.0 };
            tone.turn = [smaller * angle.cos(), smaller * angle.sin()];
        }
    }

    /// The next value of its noise, from -1 to 1.
    fn hiss(&mut self) -> f32 {
        self.noise ^= self.noise << 13;
        self.noise ^= self.noise >> 17;
        self.noise ^= self.noise << 5;
        (self.noise >> 8) as f32 / (1 << 23) as f32 - 1.0
    }

    /// The next frame of the piece.
    fn next(&mut self) -> f32 {
        let push = if self.at < self.touch {
            self.at += 1;
            self.push * (1.0 - (TAU * (self.at as f32 - 0.5) / self.touch as f32).cos()) / self.touch as f32
        } else {
            0.0
        };
        let mut sound = 0.0;
        for tone in &mut self.tones[..self.count] {
            let [re, im] = tone.at;
            tone.at =
                [tone.turn[0] * re - tone.turn[1] * im + tone.level * push, tone.turn[1] * re + tone.turn[0] * im];
            sound += tone.at[1];
        }
        let mut sound = sound * self.even;
        if self.rattles > 0.0 {
            // The loose parts are thrown while the piece moves far enough, and not after.
            let thrown = (self.tones[0].at[1].abs() / self.tones[0].level - RATTLE_FROM).max(0.0);
            let noise = self.hiss() * thrown;
            sound += RATTLE_LEVEL * self.rattles * self.rattle.next(noise)[BAND];
        }
        if self.blooms > 0.0 {
            self.glow *= self.tones[0].smaller;
            self.bloom += (self.glow - self.bloom) * self.blooms_in;
            let noise = self.hiss() * self.bloom;
            sound += SHIMMER_LEVEL * self.blooms * self.shimmer.next(noise)[BAND];
        } else {
            self.glow = 0.0;
        }
        sound
    }

    /// Adds the piece into the two sides, at `level`.
    fn render(&mut self, left: &mut [f32], right: &mut [f32], level: f32, rate: f32) {
        if self.quiet() {
            return;
        }
        let (cut, pan) = (1.0 / (CUT_MS * 0.001 * rate), approach(PAN_MS, rate));
        // The pitch comes back as the piece gives up its energy, which is twice as fast as
        // its lowest tone dies away.
        let settles = self.tones[0].smaller.powi(2 * STEP as i32);
        let frames = left.len();
        for from in (0..frames).step_by(STEP) {
            let to = (from + STEP).min(frames);
            if self.lift > 0.0 {
                self.lift = if self.lift < 0.001 { 0.0 } else { self.lift * settles };
                self.tune(rate);
            }
            for (left, right) in left[from..to].iter_mut().zip(&mut right[from..to]) {
                let sound = self.next() * level * self.gain * self.fade;
                if self.cut {
                    self.fade -= cut;
                    if self.fade <= 0.0 {
                        *self = Self::default();
                        return;
                    }
                }
                let sides = self.place.next(pan);
                *left += sound * sides[0];
                *right += sound * sides[1];
            }
        }
    }

    /// A note event that is not a hit.
    fn event(&mut self, e: &Event) {
        match e.kind {
            NOTE_CUT if e.note == self.note => self.cut = true,
            ALL_NOTES_OFF => self.cut = true,
            NOTE_VOLUME if e.note == self.note => self.gain = e.velocity / self.hit,
            NOTE_PAN if e.note == self.note => self.place.move_to(e.velocity),
            _ => {}
        }
    }
}

/// A chain that is dropped: its links fall one after the other, fast at first and then
/// more and more slowly.
#[derive(Clone, Copy, Default)]
struct Chain {
    links: Body,
    /// How many frames it is until the next link falls, how far apart the links fall now,
    /// and for how many frames more the chain falls, of how many.
    wait: f32,
    gap: f32,
    left: f32,
    whole: f32,
    hard: f32,
}

impl Chain {
    fn drop(&mut self, e: &Event, length: f32, dull: f32, rate: f32) {
        if self.links.quiet() || self.links.cut {
            self.links = Body::default();
        }
        let links = &mut self.links;
        links.place.move_to(0.0);
        (links.note, links.cut, links.fade, links.gain) = (e.note, false, 1.0, 1.0);
        self.hard = e.velocity.clamp(0.0, 1.0);
        links.hit = self.hard.max(0.01);
        let tones: [(f32, f32); 6] = std::array::from_fn(|link| (LINKS[link] / LINKS[0], 1.0));
        links.set_tones(&tones, 0.0, LINKS[0], LINK_MS, dull, rate);
        // One link is heard at a time, or two: the six tones are never all there.
        links.even = LOUD;
        links.tune(rate);
        (self.whole, self.gap, self.wait) = (length * 0.001 * rate, LINK_GAP_MS * 0.001 * rate, 0.0);
        self.left = self.whole;
    }

    fn render(&mut self, left: &mut [f32], right: &mut [f32], level: f32, rate: f32) {
        let mut from = 0;
        while from < left.len() {
            if self.left > 0.0 && self.wait <= 0.0 {
                // A link falls: it hits two of the six tones, and the later links hit less hard.
                let (first, second, loud, late) =
                    (self.links.hiss(), self.links.hiss(), self.links.hiss(), self.links.hiss());
                let push = self.hard * (self.left / self.whole) * (0.7 + 0.3 * loud);
                let first = ((first + 1.0) * 3.0) as usize % 6;
                let second = (first + 1 + ((second + 1.0) * 2.5) as usize % 5) % 6;
                self.links.tones[first].at[0] += push;
                self.links.tones[second].at[0] += 0.6 * push;
                self.gap *= LINKS_SLOW;
                self.wait = self.gap * (1.0 + 0.4 * late);
            }
            // As far as the next link, if one is still to fall.
            let ahead = if self.left > 0.0 { (self.wait.ceil() as usize).max(1) } else { left.len() };
            let to = (from + ahead).min(left.len());
            self.links.render(&mut left[from..to], &mut right[from..to], level, rate);
            (self.wait, self.left) = (self.wait - (to - from) as f32, self.left - (to - from) as f32);
            from = to;
        }
    }
}

/// A kit of pieces of metal.
pub struct MetalDrums {
    rate: f32,
    bodies: [Body; 10],
    chain: Chain,
    /// The volume as it is now. None until the first sound, so that the first hit is not faded in.
    gain: Option<f32>,
}

/// A kit: what a preset changes of a new module.
const WORKSHOP: [Set; 24] = [
    Set::new(BARREL_PITCH, 95.0),
    Set::new(BARREL_RING, 250.0),
    Set::new(BAR_PITCH, 2200.0),
    Set::new(BAR_RING, 250.0),
    Set::new(LID_PITCH, 420.0),
    Set::new(LID_RING, 220.0),
    Set::new(CHAIN_LENGTH, 180.0),
    Set::new(CAN_PITCH, 700.0),
    Set::new(CAN_RING, 90.0),
    Set::new(PIPE_PITCH, 320.0),
    Set::new(PIPE_RING, 500.0),
    Set::new(PLATE_PITCH, 1400.0),
    Set::new(TICK_RING, 50.0),
    Set::new(PLATE_RING, 600.0),
    Set::new(ANVIL_PITCH, 1900.0),
    Set::new(ANVIL_RING, 900.0),
    Set::new(SHEET_PITCH, 180.0),
    Set::new(SHEET_RING, 1200.0),
    Set::new(BEATER, 0.9),
    Set::new(DULL, 0.2),
    Set::new(BEND, 0.0),
    Set::new(RATTLE, 0.25),
    Set::new(BARREL_LEVEL, 0.9),
    Set::new(VOLUME, -6.0),
];
const SHIPYARD: [Set; 23] = [
    Set::new(BARREL_PITCH, 42.0),
    Set::new(BARREL_RING, 900.0),
    Set::new(BAR_PITCH, 700.0),
    Set::new(BAR_RING, 900.0),
    Set::new(LID_PITCH, 150.0),
    Set::new(LID_RING, 900.0),
    Set::new(CHAIN_LENGTH, 600.0),
    Set::new(CAN_PITCH, 260.0),
    Set::new(CAN_RING, 400.0),
    Set::new(PIPE_PITCH, 85.0),
    Set::new(PIPE_RING, 2500.0),
    Set::new(PLATE_PITCH, 450.0),
    Set::new(TICK_RING, 150.0),
    Set::new(PLATE_RING, 3000.0),
    Set::new(ANVIL_PITCH, 620.0),
    Set::new(ANVIL_RING, 3500.0),
    Set::new(SHEET_PITCH, 55.0),
    Set::new(SHEET_RING, 6000.0),
    Set::new(BEATER, 0.6),
    Set::new(DULL, 0.05),
    Set::new(BEND, 2.0),
    Set::new(RATTLE, 0.3),
    Set::new(VOLUME, -6.0),
];
const TIN_CANS: [Set; 14] = [
    Set::new(BARREL_PITCH, 90.0),
    Set::new(BARREL_RING, 200.0),
    Set::new(BAR_RING, 120.0),
    Set::new(LID_RING, 150.0),
    Set::new(CAN_RING, 80.0),
    Set::new(PIPE_RING, 250.0),
    Set::new(PLATE_RING, 300.0),
    Set::new(ANVIL_RING, 300.0),
    Set::new(SHEET_RING, 600.0),
    Set::new(BEATER, 0.75),
    Set::new(DULL, 0.7),
    Set::new(BEND, 0.5),
    Set::new(RATTLE, 0.9),
    Set::new(VOLUME, -6.0),
];
const BELLS: [Set; 14] = [
    Set::new(BARREL_PITCH, 110.0),
    Set::new(BARREL_RING, 1500.0),
    Set::new(BAR_RING, 2500.0),
    Set::new(LID_RING, 2500.0),
    Set::new(CAN_RING, 1200.0),
    Set::new(PIPE_RING, 5000.0),
    Set::new(PLATE_RING, 5000.0),
    Set::new(ANVIL_RING, 5000.0),
    Set::new(SHEET_RING, 6000.0),
    Set::new(BEATER, 0.8),
    Set::new(DULL, 0.0),
    Set::new(BEND, 0.0),
    Set::new(RATTLE, 0.0),
    Set::new(VOLUME, -6.0),
];
const SOFT_MALLETS: [Set; 4] =
    [Set::new(BEATER, 0.15), Set::new(DULL, 0.3), Set::new(RATTLE, 0.15), Set::new(VOLUME, -3.0)];

/// A name over the settings of a piece, in the full view. `Part` is a piece of metal here.
type Group = noot_module_api::Part;

impl Module for MetalDrums {
    const DESCRIPTOR: Descriptor =
        Descriptor::new("noot.metal", "Metal drums").outputs(&[Port::stereo("out")]).params(&[
            Param::new("barrel pitch", "Hz", 30.0, 200.0, 62.0).exponential(),
            Param::new("barrel ring", "ms", 50.0, 4000.0, 450.0).exponential(),
            Param::new("barrel level", "", 0.0, 1.0, 0.9),
            Param::new("bar pitch", "Hz", 300.0, 4000.0, 1250.0).exponential(),
            Param::new("bar ring", "ms", 20.0, 4000.0, 350.0).exponential(),
            Param::new("bar level", "", 0.0, 1.0, 0.6),
            Param::new("lid pitch", "Hz", 100.0, 1000.0, 260.0).exponential(),
            Param::new("lid ring", "ms", 30.0, 4000.0, 400.0).exponential(),
            Param::new("lid level", "", 0.0, 1.0, 0.7),
            Param::new("chain length", "ms", 30.0, 2000.0, 280.0).exponential(),
            Param::new("chain level", "", 0.0, 1.0, 0.7),
            Param::new("can pitch", "Hz", 150.0, 2000.0, 420.0).exponential(),
            Param::new("can ring", "ms", 20.0, 2000.0, 160.0).exponential(),
            Param::new("can level", "", 0.0, 1.0, 0.6),
            Param::new("pipe pitch", "Hz", 60.0, 800.0, 150.0).exponential(),
            Param::new("pipe ring", "ms", 50.0, 8000.0, 900.0).exponential(),
            Param::new("pipe level", "", 0.0, 1.0, 0.7),
            Param::new("plate pitch", "Hz", 200.0, 3000.0, 800.0).exponential(),
            Param::new("tick ring", "ms", 5.0, 400.0, 80.0).exponential(),
            Param::new("plate ring", "ms", 100.0, 8000.0, 1200.0).exponential(),
            Param::new("plate level", "", 0.0, 1.0, 0.5),
            Param::new("anvil pitch", "Hz", 300.0, 4000.0, 1100.0).exponential(),
            Param::new("anvil ring", "ms", 50.0, 8000.0, 1400.0).exponential(),
            Param::new("anvil level", "", 0.0, 1.0, 0.5),
            Param::new("sheet pitch", "Hz", 40.0, 600.0, 95.0).exponential(),
            Param::new("sheet ring", "ms", 200.0, 10_000.0, 2500.0).exponential(),
            Param::new("sheet level", "", 0.0, 1.0, 0.6),
            Param::new("beater", "", 0.0, 1.0, 0.7),
            Param::new("dull", "", 0.0, 1.0, 0.1),
            Param::new("bend", "semitones", 0.0, 3.0, 1.0),
            Param::new("rattle", "", 0.0, 1.0, 0.4),
            Param::new("volume", "dB", -60.0, 6.0, -6.0),
        ]);
    const HELP: Help = Help::new(
        "Twelve pieces of metal that are hit, worked out and not recorded. In any octave, C plays the barrel, C \
         sharp the bar, D the lid, D sharp the chain and E the can. F, G and A play the low, the middle and the \
         high pipe. F sharp plays the tick, G sharp the anvil, A sharp the plate and B the sheet. Each piece \
         stands where the drum of the drum synth stands that does the same work: the barrel is the kick, the lid \
         the snare, the pipes the toms, and the tick and the plate the two hats. A hit on the tick stops the \
         plate. A key that is hit harder is louder and brighter.",
        &[
            Str::new("The lowest tone of the barrel: an oil barrel that is hit on its top."),
            Str::new("How long the barrel rings."),
            Str::new("How loud the barrel is."),
            Str::new("The lowest tone of the bar: a short bar of steel."),
            Str::new("How long the bar rings."),
            Str::new("How loud the bar is."),
            Str::new("The lowest tone of the lid: the lid of a bin."),
            Str::new("How long the lid rings."),
            Str::new("How loud the lid is."),
            Str::new(
                "How long the chain goes on falling. Its links fall fast at first, and then more and more slowly.",
            ),
            Str::new("How loud the chain is."),
            Str::new("The lowest tone of the can."),
            Str::new("How long the can rings."),
            Str::new("How loud the can is."),
            Str::new(
                "The lowest tone of the low pipe. The middle pipe is a fifth above it and the high pipe an octave.",
            ),
            Str::new("How long the pipes ring."),
            Str::new("How loud the pipes are."),
            Str::new("The lowest tone of the plate. The tick is the same plate, held with a hand."),
            Str::new("How long the tick rings."),
            Str::new("How long the plate rings."),
            Str::new("How loud the tick and the plate are."),
            Str::new("The lowest tone of the anvil."),
            Str::new("How long the anvil rings."),
            Str::new("How loud the anvil is."),
            Str::new("The lowest tone of the sheet: a large sheet of steel."),
            Str::new("How long the sheet rings. Its shimmer comes up after the hit and stays as long."),
            Str::new("How loud the sheet is."),
            Str::new(
                "What the kit is hit with: from a soft mallet, which gives the low tones of a piece, to a steel \
                 hammer, which gives all of them and a click.",
            ),
            Str::new(
                "How much sooner the high tones of a piece die than its low ones. At 0 the metal is clean steel, \
                 and the high tones ring nearly as long. All the way up it is dull, as rusty metal is, or metal \
                 that lies on the ground.",
            ),
            Str::new(
                "How far a hard hit lifts the pitch of a thin piece: the barrel, the lid, the can, the plate and \
                 the sheet. The pitch then falls back. The bar, the pipes and the anvil are stiff and do not bend.",
            ),
            Str::new(
                "The loose parts of the kit: they rattle while a piece moves far enough, and stop at once when it \
                 does not. The lid rattles most, then the can, the sheet, the barrel and the plate.",
            ),
            Str::new("How loud the whole kit is."),
        ],
    );
    const LISTING: Listing = Listing::new(group::SYNTH);
    const PARTS: &'static [Group] = &[
        Group::group("barrel", &[BARREL_PITCH as u32, BARREL_RING as u32, BARREL_LEVEL as u32]),
        Group::group("bar", &[BAR_PITCH as u32, BAR_RING as u32, BAR_LEVEL as u32]),
        Group::group("lid", &[LID_PITCH as u32, LID_RING as u32, LID_LEVEL as u32]),
        Group::group("chain", &[CHAIN_LENGTH as u32, CHAIN_LEVEL as u32]),
        Group::group("can", &[CAN_PITCH as u32, CAN_RING as u32, CAN_LEVEL as u32]),
        Group::group("pipe", &[PIPE_PITCH as u32, PIPE_RING as u32, PIPE_LEVEL as u32]),
        Group::group("plate", &[PLATE_PITCH as u32, TICK_RING as u32, PLATE_RING as u32, PLATE_LEVEL as u32]),
        Group::group("anvil", &[ANVIL_PITCH as u32, ANVIL_RING as u32, ANVIL_LEVEL as u32]),
        Group::group("sheet", &[SHEET_PITCH as u32, SHEET_RING as u32, SHEET_LEVEL as u32]),
    ];
    const PRESETS: &'static [Preset] = &[
        // A new module is this one.
        Preset::new("Scrapyard", &[]),
        Preset::new("Workshop", &WORKSHOP),
        Preset::new("Shipyard", &SHIPYARD),
        Preset::new("Tin cans", &TIN_CANS),
        Preset::new("Bells", &BELLS),
        Preset::new("Soft mallets", &SOFT_MALLETS),
    ];

    fn new() -> Self {
        Self { rate: 48_000.0, bodies: [Body::default(); 10], chain: Chain::default(), gain: None }
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.rate = sample_rate as f32;
    }

    fn process(&mut self, p: &mut Process) {
        let frames = p.frames;
        let (left, right) = p.outputs.port(0).split_at_mut(frames);
        left.fill(0.0);
        right.fill(0.0);
        let mut from = 0;
        for e in p.events {
            let to = (e.offset as usize).min(frames);
            self.render(&mut left[from..to], &mut right[from..to], p.params);
            self.event(e, p.params);
            from = to;
        }
        self.render(&mut left[from..], &mut right[from..], p.params);

        let target = db_to_gain(p.params[VOLUME]);
        let glide = approach(20.0, self.rate);
        let mut gain = self.gain.unwrap_or(target);
        for (l, r) in left.iter_mut().zip(right) {
            gain += (target - gain) * glide;
            *l *= gain;
            *r *= gain;
        }
        self.gain = Some(gain);
    }
}

impl MetalDrums {
    fn event(&mut self, e: &Event, params: &[f32]) {
        if e.kind != NOTE_ON {
            // A piece is hit and left to ring: letting go of the key does nothing.
            // A chain that is cut falls on with no sound: its links are gone.
            self.bodies.iter_mut().for_each(|body| body.event(e));
            return self.chain.links.event(e);
        }
        let step = e.step.rem_euclid(12);
        let Some(which) = part_of(step) else {
            return self.chain.drop(e, params[CHAIN_LENGTH], params[DULL], self.rate);
        };
        let part = &KIT[which];
        let how = How { beater: params[BEATER], dull: params[DULL], bend: params[BEND], rattle: params[RATTLE] };
        // The tick is the plate with a hand on it: it rings for a moment, and a plate that
        // was ringing stops with it.
        let ring = if step == TICK { params[TICK_RING] } else { params[part.ring] };
        self.bodies[which].strike(part.piece, part.times * params[part.pitch], ring, e, &how, self.rate);
    }

    /// Adds every piece that is ringing into the two sides.
    fn render(&mut self, left: &mut [f32], right: &mut [f32], params: &[f32]) {
        for (body, part) in self.bodies.iter_mut().zip(&KIT) {
            body.render(left, right, params[part.level], self.rate);
        }
        self.chain.render(left, right, params[CHAIN_LEVEL], self.rate);
    }
}
