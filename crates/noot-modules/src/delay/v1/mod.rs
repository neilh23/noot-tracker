use noot_dsp::{DelayLine, approach};
use noot_module_api::*;
use std::f32::consts::TAU;

pub const TIME: usize = 0;
pub const FEEDBACK: usize = 1;
pub const HIGH_CUT: usize = 2;
pub const PING_PONG: usize = 3;
pub const MIX: usize = 4;
pub const TAPE: usize = 5;
pub const WEAR: usize = 6;
pub const WOBBLE: usize = 7;
pub const DIGITAL: usize = 8;
pub const GLITCH: usize = 9;
pub const DUB: usize = 10;
pub const DULLER: usize = 11;
pub const WETTER: usize = 12;
pub const DUCK: usize = 13;
pub const DUCK_AMOUNT: usize = 14;
pub const DUCK_RELEASE: usize = 15;
pub const DUCK_TO: usize = 16;
pub const REVERSE: usize = 17;
pub const BACKWARDS: usize = 18;

/// The input that the ducking can listen to in place of the sound that is echoed.
pub const KEY: usize = 1;

/// The longest echo: the top of the time setting.
const LONGEST_MS: f32 = 4000.0;
const OFF_ON: [Str; 2] = [Str::new("off"), Str::new("on")];
const LISTENS_TO: [Str; 2] = [Str::new("in"), Str::new("key")];

/// The characters that are switched on and off, in the order of their switches.
const SWITCHES: [usize; 5] = [TAPE, DIGITAL, DUB, DUCK, REVERSE];
const IS_TAPE: usize = 0;
const IS_DIGITAL: usize = 1;
const IS_DUB: usize = 2;
const IS_DUCK: usize = 3;
const IS_REVERSE: usize = 4;

/// The digital character works on pieces of the sound this long, in ms.
const PIECE_MS: f32 = 60.0;
/// The start and the end of a piece that is not played as it came are faded over this
/// many frames.
const PIECE_FADE: f32 = 48.0;
/// The lengths of the two short echoes that smear the sound a little for the dub
/// character, in ms. The right side's are a little longer.
const SMEARS_MS: [f32; 2] = [13.7, 21.1];
/// A sound at this level or above ducks the echoes all the way.
const DUCKS_AT: f32 = 0.25;
/// A backwards echo is faded in and out over this share of its length.
const TURN_FADE: f32 = 0.05;

/// What the digital character does with one piece of the sound.
#[derive(Clone, Copy, PartialEq)]
enum Piece {
    /// Played as it came.
    Whole,
    /// Left out.
    Dropped,
    /// Its first quarter, four times over.
    Stuttered,
    /// The piece before it, once more.
    Swapped,
}

/// What one side keeps for the characters that work inside the loop of the echo.
#[derive(Default)]
struct Loop {
    line: DelayLine,
    /// The echo with its top taken off, as it goes round again.
    dull: f32,
    worn: f32,
    duller: f32,
    /// The reading of the sound that the digital character holds while it skips frames.
    held: f32,
    /// What came out of the digital character over the last piece and a little more.
    pieces: DelayLine,
    smears: [DelayLine; 2],
}

/// An echo: the sound comes back after a time, and again, quieter each time. It has
/// characters that are switched on one by one, and any of them can be on together.
pub struct Delay {
    rate: f32,
    sides: [Loop; 2],
    /// How far back the echo is read from, in frames. It slides to a new time as a tape
    /// would, so that a change of time bends the pitch and does not click.
    back: f32,
    mix: f32,
    slide: f32,
    glide: f32,
    /// How far each character is switched on, from 0 to 1. A switch fades it in or out.
    on: [f32; 5],
    /// Where the two wobbles of the tape are in their turns.
    wobbles: [f32; 2],
    /// The digital character: the piece it is in, where in it, and what it does with it.
    piece: Piece,
    piece_at: usize,
    /// How many more frames the held reading lasts.
    holds: usize,
    chance: u32,
    /// How loud the sound that the ducking listens to is now.
    heard: f32,
    /// How far through a backwards echo it is, in frames.
    turned: f32,
}

impl Module for Delay {
    const DESCRIPTOR: Descriptor = Descriptor::new("noot.delay", "Delay")
        .inputs(&[Port::stereo("in"), Port::stereo("key")])
        .outputs(&[Port::stereo("out")])
        .params(&[
            Param::new("time", "ms", 1.0, LONGEST_MS, 375.0).exponential(),
            Param::new("feedback", "", 0.0, 0.95, 0.4),
            Param::new("high cut", "Hz", 200.0, 20_000.0, 6000.0).exponential(),
            Param::switch("ping pong", &OFF_ON, 0),
            Param::new("mix", "", 0.0, 1.0, 0.3),
            Param::switch("tape", &OFF_ON, 0),
            Param::new("tape wear", "", 0.0, 1.0, 0.5),
            Param::new("tape wobble", "", 0.0, 1.0, 0.3),
            Param::switch("digital", &OFF_ON, 0),
            Param::new("digital glitch", "", 0.0, 1.0, 0.4),
            Param::switch("dub", &OFF_ON, 0),
            Param::new("dub duller", "", 0.0, 1.0, 0.5),
            Param::new("dub wetter", "", 0.0, 1.0, 0.4),
            Param::switch("duck", &OFF_ON, 0),
            Param::new("duck amount", "", 0.0, 1.0, 0.8),
            Param::new("duck release", "ms", 20.0, 2000.0, 250.0).exponential(),
            Param::switch("duck listens to", &LISTENS_TO, 0),
            Param::switch("reverse", &OFF_ON, 0),
            Param::new("reverse amount", "", 0.0, 1.0, 1.0),
        ]);
    const HELP: Help = Help::new(
        "Repeats the sound after a time, each repeat quieter than the last. It has five characters that are \
         switched on one by one, and any of them can be on together: tape, digital, dub, duck and reverse. Tape, \
         digital and dub work on the sound each time it goes round, so each repeat has more of them than the last.",
        &[
            Str::new("How long after the sound each repeat comes."),
            Str::new("How much of each repeat is fed back in to make the next. More gives more repeats."),
            Str::new("Takes the high end off the repeats, so that each is duller than the last."),
            Str::new("On: the repeats go from one side to the other."),
            Str::new("The balance of the sound and its repeats: 0 is only the sound, 1 only the repeats."),
            Str::new("On: the repeats are worn as tape wears a sound."),
            Str::new("How much each repeat is worn: the high end goes dull and the loud parts are squashed."),
            Str::new("How much the pitch of the repeats wobbles."),
            Str::new("On: the repeats break up as in a digital machine that is failing."),
            Str::new(
                "How much each repeat breaks up: fewer bits, a lower rate, and small pieces that stutter, drop out or come twice.",
            ),
            Str::new("On: each repeat is duller and wetter than the last, as in dub."),
            Str::new("How much duller each repeat is than the last."),
            Str::new("How much more each repeat is smeared than the last, as by a little reverb."),
            Str::new("On: the repeats are turned down while there is sound, and come up in the gaps."),
            Str::new("How far the repeats are turned down."),
            Str::new("How quickly the repeats come back up when the sound stops."),
            Str::new(
                "In: the repeats duck under the sound that is repeated. Key: under the sound at the key input (the small port on the left, marked KEY).",
            ),
            Str::new("On: each repeat is played backwards."),
            Str::new("The balance of the repeats played forwards and backwards: 1 is only backwards."),
        ],
    );

    const LISTING: noot_module_api::Listing = noot_module_api::Listing::new(noot_module_api::group::DELAY_AND_REVERB);
    // Each way of changing the repeats has its switch and its knobs together.
    const PARTS: &'static [Part] = &[
        Part::group("repeats", &[TIME as u32, FEEDBACK as u32, HIGH_CUT as u32, PING_PONG as u32, MIX as u32]),
        Part::group("tape", &[TAPE as u32, WEAR as u32, WOBBLE as u32]),
        Part::group("digital", &[DIGITAL as u32, GLITCH as u32]),
        Part::group("dub", &[DUB as u32, DULLER as u32, WETTER as u32]),
        Part::group("duck", &[DUCK as u32, DUCK_AMOUNT as u32, DUCK_RELEASE as u32, DUCK_TO as u32]),
        Part::group("reverse", &[REVERSE as u32, BACKWARDS as u32]),
    ];

    fn new() -> Self {
        Self {
            rate: 0.0,
            sides: Default::default(),
            back: 0.0,
            mix: 0.0,
            slide: 0.0,
            glide: 0.0,
            on: [0.0; 5],
            wobbles: [0.0; 2],
            piece: Piece::Whole,
            piece_at: 0,
            holds: 0,
            chance: 1,
            heard: 0.0,
            turned: 0.0,
        }
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.rate = sample_rate as f32;
        let frames = |ms: f32| (ms * 0.001 * self.rate) as usize;
        for (side, longer) in self.sides.iter_mut().zip([0.0, 1.3]) {
            // Twice the longest echo: a backwards echo reads that far back by its end.
            side.line = DelayLine::new(2 * frames(LONGEST_MS) + 4);
            side.pieces = DelayLine::new(frames(PIECE_MS) + 1);
            side.smears = SMEARS_MS.map(|ms| DelayLine::new(frames(ms + longer)));
        }
        (self.slide, self.glide) = (approach(150.0, self.rate), approach(20.0, self.rate));
    }

    fn process(&mut self, p: &mut Process) {
        let set = p.params;
        // Multiplied first, so that a whole number of milliseconds is a whole number of frames.
        let time = set[TIME] * self.rate / 1000.0;
        if self.back == 0.0 {
            // Nothing has been played yet, so there is nothing to bend or to fade.
            (self.back, self.mix) = (time, set[MIX]);
            self.on = SWITCHES.map(|switch| if set[switch] >= 0.5 { 1.0 } else { 0.0 });
        }
        let keep = |hz: f32| 1.0 - (-TAU * hz / self.rate).exp();
        let high_cut = keep(set[HIGH_CUT]);
        // Tape: from 14 kHz down to 1.5 kHz, and from no squash to a hard one.
        let (worn, squash) = (keep(14_000.0 * (1500f32 / 14_000.0).powf(set[WEAR])), 0.5 + 3.5 * set[WEAR]);
        // Digital: from 14 bits down to 5, from every frame to one in 8, and from no pieces
        // out of place to a half of them.
        let (steps, skip) = (2f32.powf(14.0 - 9.0 * set[GLITCH]), (set[GLITCH] * 7.0) as usize);
        let piece = (PIECE_MS * 0.001 * self.rate) as usize;
        // Dub: from 8 kHz down to 500 Hz.
        let duller = keep(8000.0 * (500f32 / 8000.0).powf(set[DULLER]));
        let wetter = 0.7 * set[WETTER];
        let (duck_in, duck_out) = (approach(5.0, self.rate), approach(set[DUCK_RELEASE], self.rate));
        let listens = p.inputs.port(if set[DUCK_TO] >= 0.5 { KEY } else { 0 });
        // Ping pong: the sound goes in on the left, and each echo comes back on the other side.
        let across = set[PING_PONG] >= 0.5;
        let (input, output) = (p.inputs.port(0), p.outputs.port(0));
        for i in 0..p.frames {
            self.back += (time - self.back) * self.slide;
            self.mix += (set[MIX] - self.mix) * self.glide;
            for (on, switch) in self.on.iter_mut().zip(SWITCHES) {
                let to = if set[switch] >= 0.5 { 1.0 } else { 0.0 };
                *on += (to - *on) * self.glide;
                // A character that is switched off gets there, and stops costing anything.
                if to == 0.0 && *on < 1e-4 {
                    *on = 0.0;
                }
            }
            let on = self.on;
            let dry = [input[i], input[p.frames + i]];

            // The wobble of a tape: a slow one and a quick one, on how far back the echo is read.
            let mut back = self.back;
            if on[IS_TAPE] > 0.0 {
                for (wobble, (hz, ms)) in self.wobbles.iter_mut().zip([(0.7, 2.0), (6.1, 0.15)]) {
                    *wobble = (*wobble + hz / self.rate).fract();
                    back += (*wobble * TAU).sin() * ms * 0.001 * self.rate * set[WOBBLE] * on[IS_TAPE];
                }
                back = back.max(1.0);
            }
            let echo = [self.sides[0].line.read(back), self.sides[1].line.read(back)];

            // A backwards echo: the stretch as long as the echo that has just gone by, read
            // from its end to its start, and then the next.
            let mut heard = echo;
            if on[IS_REVERSE] > 0.0 {
                let length = self.back.max(2.0);
                if self.turned >= length {
                    self.turned = 0.0;
                }
                let edge = (self.turned.min(length - self.turned) / (TURN_FADE * length)).min(1.0);
                for (heard, side) in heard.iter_mut().zip(&self.sides) {
                    let backwards = side.line.read(2.0 * self.turned + 1.0) * edge;
                    *heard += (backwards - *heard) * on[IS_REVERSE] * set[BACKWARDS];
                }
                self.turned += 1.0;
            }

            // Ducking: the echoes are turned down by how loud the sound that is listened to is.
            if on[IS_DUCK] > 0.0 {
                let loud = listens[i].abs().max(listens[p.frames + i].abs());
                self.heard += (loud - self.heard) * if loud > self.heard { duck_in } else { duck_out };
                let down = (self.heard / DUCKS_AT).min(1.0) * set[DUCK_AMOUNT] * on[IS_DUCK];
                heard = heard.map(|echo| echo * (1.0 - down));
            }

            // What the digital character does with the piece that starts here.
            if on[IS_DIGITAL] > 0.0 {
                if self.piece_at >= piece {
                    self.piece_at = 0;
                    self.chance = self.chance.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    let drawn = (self.chance >> 8) as f32 / (1 << 24) as f32;
                    self.piece = match drawn / (0.5 * set[GLITCH]).max(1e-6) {
                        x if x < 1.0 / 3.0 => Piece::Dropped,
                        x if x < 2.0 / 3.0 => Piece::Stuttered,
                        x if x < 1.0 => Piece::Swapped,
                        _ => Piece::Whole,
                    };
                }
                self.holds = if self.holds == 0 { skip } else { self.holds - 1 };
            }
            let in_piece = self.piece_at as f32;
            let piece_edge = (in_piece.min(piece as f32 - in_piece) / PIECE_FADE).min(1.0);

            let goes_in = if across { [(dry[0] + dry[1]) * 0.5, 0.0] } else { dry };
            for side in 0..2 {
                self.sides[side].dull += (echo[side] - self.sides[side].dull) * high_cut;
            }
            for side in 0..2 {
                let round = self.sides[if across { 1 - side } else { side }].dull;
                let kept = &mut self.sides[side];
                let mut x = goes_in[side] + round * set[FEEDBACK];
                if on[IS_TAPE] > 0.0 {
                    kept.worn += (x - kept.worn) * worn;
                    let squashed = (kept.worn * squash).tanh() / squash;
                    x += (squashed - x) * on[IS_TAPE];
                }
                if on[IS_DIGITAL] > 0.0 {
                    if self.holds == skip {
                        // Towards nothing, never away from it: rounded to the nearest step, a
                        // quiet echo would come back as loud each time and never die away.
                        kept.held = (x * steps).trunc() / steps;
                    }
                    let moved = match self.piece {
                        Piece::Whole => kept.held,
                        Piece::Dropped => 0.0,
                        Piece::Stuttered if self.piece_at < piece / 4 => kept.held,
                        Piece::Stuttered => kept.pieces.tap(piece / 4),
                        Piece::Swapped => kept.pieces.tap(piece),
                    };
                    let broken = kept.held + (moved - kept.held) * piece_edge;
                    kept.pieces.write(broken);
                    x += (broken - x) * on[IS_DIGITAL];
                }
                if on[IS_DUB] > 0.0 {
                    kept.duller += (x - kept.duller) * duller;
                    let mut smeared = kept.duller;
                    for smear in &mut kept.smears {
                        let back = smear.tap(usize::MAX);
                        let goes_in = smeared + back * 0.5;
                        smear.write(goes_in);
                        smeared = back - goes_in * 0.5;
                    }
                    let dubbed = kept.duller + (smeared - kept.duller) * wetter;
                    x += (dubbed - x) * on[IS_DUB];
                }
                kept.line.write(x);
                output[side * p.frames + i] = dry[side] + (heard[side] - dry[side]) * self.mix;
            }
            if on[IS_DIGITAL] > 0.0 {
                self.piece_at += 1;
            }
        }
    }
}
