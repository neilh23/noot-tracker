use crate::lfo;
use crate::pieces::{JOIN_MS, Pieces};
use noot_dsp::DelayLine;
use noot_module_api::*;

pub const BUFFER: usize = 0;
pub const PIECE: usize = 1;
pub const CHANCE: usize = 2;

const LONGEST_MS: f32 = 8000.0;

/// Keeps the last stretch of the sound and, by chance, plays small pieces of it again in
/// place of what comes in.
pub struct Glitch {
    rate: f64,
    pieces: Pieces,
    sides: [DelayLine; 2],
    /// How many frames have come in, up to all that there is room for.
    kept: usize,
    piece: Option<u64>,
    /// How many frames back the sound that is heard came in. 0 is what comes in now.
    back: usize,
    /// How far back it was before the last join, and how much of that is still heard.
    before: usize,
    left: f32,
    join: f32,
}

/// A number from 0 to 1 that is by chance, and the same each time the song gets to the
/// same piece. Each piece has two: whether it is moved, and which piece is played.
fn drawn(piece: u64, which: u64) -> f64 {
    (lfo::chance(piece.wrapping_mul(2).wrapping_add(which)) + 1.0) / 2.0
}

impl Module for Glitch {
    const DESCRIPTOR: Descriptor = Descriptor::new("noot.glitch", "Glitch")
        .inputs(&[Port::stereo("in")])
        .outputs(&[Port::stereo("out")])
        .params(&[
            Param::new("buffer", "ms", 50.0, LONGEST_MS, 2000.0).exponential(),
            Param::new("piece", "ms", 10.0, 2000.0, 125.0).exponential(),
            Param::new("chance", "", 0.0, 1.0, 0.3),
        ]);
    const HELP: Help = Help::new(
        "Keeps the last few beats of the sound and, by chance, plays small pieces of them again in place of the \
         sound as it comes in, so the pieces come in the wrong order. While the song plays, the choices are the \
         same each time it gets to the same place. Move the chance from a pattern, a modulator or a controller to \
         bring it in and out. To play one piece again and again, use the beat repeat.",
        &[
            Str::new("How far back it can reach for a piece. A new glitch holds this in beats: four of them."),
            Str::new(
                "How long each piece is. A new glitch holds this in beats: a quarter of one. The pieces then start on the beat.",
            ),
            Str::new(
                "How likely each piece is to be replaced. At the bottom the sound passes through untouched. At the top every piece is replaced.",
            ),
        ],
    );

    const LISTING: Listing = Listing::new(group::LIVE);

    fn new() -> Self {
        Self {
            rate: 48_000.0,
            pieces: Pieces::new(48_000.0),
            sides: Default::default(),
            kept: 0,
            piece: None,
            back: 0,
            before: 0,
            left: 0.0,
            join: 1.0,
        }
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.rate = sample_rate;
        self.pieces = Pieces::new(sample_rate);
        let frames = |ms: f32| (ms as f64 * 0.001 * sample_rate).ceil() as usize;
        self.sides = [0, 1].map(|_| DelayLine::new(frames(LONGEST_MS) + 1));
        self.join = 1.0 / frames(JOIN_MS) as f32;
    }

    fn process(&mut self, p: &mut Process) {
        self.pieces.follow(p.events);
        // The song has started, or has jumped: what was kept is from another place in it.
        if p.events.iter().any(|event| event.kind == SONG_AT) {
            self.kept = 0;
        }
        let frames = |ms: f32| ms as f64 * 0.001 * self.rate;
        let (buffer, length) = (frames(p.params[BUFFER]), frames(p.params[PIECE]));
        let (input, output) = (p.inputs.port(0), p.outputs.port(0));
        for i in 0..p.frames {
            let piece = self.pieces.at(p.params[PIECE]).0;
            if self.piece != Some(piece) {
                self.piece = Some(piece);
                // How many whole pieces there are to choose from.
                let choice = (buffer.min(self.kept as f64) / length + 1e-6).floor();
                let moved = choice >= 1.0 && drawn(piece, 0) < p.params[CHANCE] as f64;
                let back =
                    if moved { ((1.0 + (drawn(piece, 1) * choice).floor()) * length).round() as usize } else { 0 };
                if back != self.back {
                    (self.before, self.left) = (self.back, 1.0);
                    self.back = back;
                }
            }
            self.left = (self.left - self.join).max(0.0);
            for (side, line) in self.sides.iter_mut().enumerate() {
                let dry = input[side * p.frames + i];
                line.write(dry);
                // The newest frame of a line is 1 back.
                let heard = |back: usize| if back == 0 { dry } else { line.tap(back + 1) };
                let mut out = heard(self.back);
                if self.left > 0.0 {
                    out += (heard(self.before) - out) * self.left;
                }
                output[side * p.frames + i] = out;
            }
            self.kept = (self.kept + 1).min(frames(LONGEST_MS) as usize);
            self.pieces.step();
        }
    }
}
