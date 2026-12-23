use crate::pieces::{JOIN_MS, Pieces};
use noot_module_api::*;

pub const REPEAT: usize = 0;
pub const PIECE: usize = 1;
pub const FADE: usize = 2;

const LONGEST_MS: f32 = 4000.0;
const OFF_ON: [Str; 2] = [Str::new("off"), Str::new("on")];

/// Sound that is played in place of what comes in: from where in what was heard, and how loud.
#[derive(Clone, Copy, PartialEq)]
struct Again {
    frame: i64,
    level: f32,
}

/// Repeats a short piece of the sound in time with the beat while its button is held.
pub struct Repeat {
    pieces: Pieces,
    /// The newest sound that came in, left and right: frame `n` is at `n` in its length.
    kept: Box<[[f32; 2]]>,
    /// The number of this frame, counted from when the module started.
    now: i64,
    /// Everything that came in since this frame is kept.
    whole_from: i64,
    /// The frame that the piece that is repeated starts at.
    held: Option<i64>,
    /// The piece of time this frame is in, how long it is in ms, and the frame it starts at.
    turn: u64,
    length: f32,
    line: i64,
    /// How many times the piece of sound has come round.
    times: i32,
    playing: Option<Again>,
    /// What was played before the last join, and how much of it is still heard.
    before: Option<Again>,
    left: f32,
    join: f32,
}

impl Module for Repeat {
    const DESCRIPTOR: Descriptor = Descriptor::new("noot.repeat", "Beat repeat")
        .inputs(&[Port::stereo("in")])
        .outputs(&[Port::stereo("out")])
        .params(&[
            Param::switch("repeat", &OFF_ON, 0),
            Param::new("piece", "ms", 10.0, LONGEST_MS, 125.0).exponential(),
            Param::new("fade", "", 0.0, 1.0, 0.0),
        ]);
    const HELP: Help = Help::new(
        "Repeats a short piece of the sound, in time with the beat, for as long as its button is held. The piece \
         is the one that is playing when the button is pressed: it plays to its end, and then it comes again and \
         again. When the button is let go, it passes the sound on as it comes in. A button in the controller \
         editor, a pad of the MIDI hardware or a column of a pattern can hold it too. Change the length of the \
         piece while it repeats for a roll that gets faster.",
        &[
            Str::new("On while the button is held: the piece is repeated. Off: the sound passes through untouched."),
            Str::new(
                "How long the piece is. Hold it in beats to keep it in time with the song: a new beat repeat does, with a quarter of a beat.",
            ),
            Str::new("How much quieter each repeat is than the last. At the bottom they are all as loud."),
        ],
    );

    const LISTING: Listing = Listing::new(group::LIVE);

    const PARTS: &'static [Part] = &[Part::hold("hold to repeat", &[REPEAT as u32])];

    fn new() -> Self {
        Self {
            pieces: Pieces::new(48_000.0),
            kept: Default::default(),
            now: 0,
            whole_from: 0,
            held: None,
            turn: 0,
            length: 0.0,
            line: 0,
            times: 0,
            playing: None,
            before: None,
            left: 0.0,
            join: 1.0,
        }
    }

    #[allow(clippy::disallowed_macros)]
    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        let frames = |ms: f32| (ms as f64 * 0.001 * sample_rate).ceil() as usize;
        self.pieces = Pieces::new(sample_rate);
        self.kept = vec![[0.0; 2]; frames(LONGEST_MS) + frames(JOIN_MS) + 1].into();
        self.join = 1.0 / frames(JOIN_MS) as f32;
    }

    fn process(&mut self, p: &mut Process) {
        let mut new_lines = self.pieces.follow(p.events) || self.length != p.params[PIECE];
        self.length = p.params[PIECE];
        let on = p.params[REPEAT] >= 0.5;
        let (input, output) = (p.inputs.port(0), p.outputs.port(0));
        let room = self.kept.len() as i64;
        for i in 0..p.frames {
            let dry = [input[i], input[p.frames + i]];
            let (turn, into) = self.pieces.at(self.length);
            if turn != self.turn || std::mem::take(&mut new_lines) {
                self.times += (turn == self.turn + 1) as i32;
                (self.turn, self.line) = (turn, self.now - into as i64);
            }
            if !on {
                self.held = None;
            } else if self.held.is_none() && self.line >= self.whole_from {
                (self.held, self.times) = (Some(self.line), 0);
            }
            // The piece that is held stays: once there is no more room after it, what comes
            // in is not kept.
            if self.held.is_none_or(|from| self.now - from < room) {
                self.kept[(self.now % room) as usize] = dry;
            } else {
                self.whole_from = self.now + 1;
            }
            // The first time round, the piece is the sound that is coming in.
            let playing = self.held.filter(|from| self.line > *from).map(|from| Again {
                frame: from + (self.now - self.line),
                level: (1.0 - p.params[FADE]).powi(self.times),
            });
            let next = self.playing.map(|again| Again { frame: again.frame + 1, ..again });
            if playing != next {
                (self.before, self.left) = (next, 1.0);
            }
            self.playing = playing;
            let heard = |again: Option<Again>| {
                again.map_or(dry, |again| self.kept[(again.frame % room) as usize].map(|x| x * again.level))
            };
            let mut out = heard(playing);
            self.left = (self.left - self.join).max(0.0);
            if self.left > 0.0 {
                let before = heard(self.before);
                out = [0, 1].map(|side| out[side] + (before[side] - out[side]) * self.left);
                self.before = self.before.map(|again| Again { frame: again.frame + 1, ..again });
            }
            (output[i], output[p.frames + i]) = (out[0], out[1]);
            self.now += 1;
            self.pieces.step();
        }
    }
}
