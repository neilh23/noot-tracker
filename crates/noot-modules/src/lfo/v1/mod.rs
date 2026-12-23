use noot_module_api::*;
use std::f64::consts::TAU;

/// A slow wave that goes round and round, to move the parameters of other modules. Its
/// output is not sound: it runs from -1 to 1, and a control link reads it.
pub struct Lfo {
    rate: f64,
    /// How far round the wave is, from 0 to 1.
    phase: f64,
    /// Which turn it is on, counted from the start of the song: the random shape has a value
    /// for each.
    turn: u64,
}

pub const CYCLE: usize = 0;
pub const SHAPE: usize = 1;
pub const DEPTH: usize = 2;
pub const PHASE: usize = 3;
pub const WIDTH: usize = 4;
pub const SMOOTH: usize = 5;

pub const SINE: usize = 0;
pub const TRIANGLE: usize = 1;
pub const SAW: usize = 2;
pub const SQUARE: usize = 3;
pub const PULSE: usize = 4;
pub const RANDOM: usize = 5;

pub const WITH_SONG: usize = 0;
pub const FREE: usize = 1;

const SHAPES: [Str; 6] = [
    Str::new("Sine"),
    Str::new("Triangle"),
    Str::new("Saw"),
    Str::new("Square"),
    Str::new("Pulse"),
    Str::new("Random"),
];

/// The value of a turn of the random shape, from -1 to 1. It is by chance, and the same each
/// time the song gets to the same place, so that a render is what was heard.
pub fn chance(turn: u64) -> f64 {
    let mut x = turn.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^= x >> 31;
    (x >> 11) as f64 / (1u64 << 52) as f64 - 1.0
}

/// Where a wave is, from -1 to 1, when it is `at` of the way round its turn, from 0 to 1.
fn wave(shape: usize, at: f64, turn: u64, width: f64, smooth: f64) -> f64 {
    match shape {
        TRIANGLE => 1.0 - 4.0 * (((at + 0.25) % 1.0) - 0.5).abs(),
        SAW => 2.0 * ((at + 0.5) % 1.0) - 1.0,
        SQUARE => {
            if at < 0.5 {
                1.0
            } else {
                -1.0
            }
        }
        PULSE => {
            if at < width {
                1.0
            } else {
                -1.0
            }
        }
        RANDOM => {
            let (from, to) = (chance(turn.wrapping_sub(1)), chance(turn));
            // It glides from the value before over the first part of the turn, and then stays.
            let along = if smooth > 0.0 { (at / smooth).min(1.0) } else { 1.0 };
            from + (to - from) * along
        }
        _ => (at * TAU).sin(),
    }
}

impl Module for Lfo {
    const DESCRIPTOR: Descriptor =
        Descriptor::new("noot.lfo", "LFO").outputs(&[Port { name: Str::new("out"), channels: 1 }]).params(&[
            Param::new("cycle", "ms", 1.0, 60_000.0, 1000.0).exponential(),
            Param::switch("shape", &SHAPES, 0),
            Param::new("depth", "", 0.0, 1.0, 1.0),
            Param::switch("phase", &[Str::new("Song"), Str::new("Free")], 0),
            Param::new("width", "", 0.02, 0.98, 0.5),
            Param::new("smooth", "", 0.0, 1.0, 0.0),
        ]);
    const HELP: Help = Help::new(
        "A slow wave that goes round and round. Drag from its output to a knob of another module, and the knob \
         moves with the wave. One LFO can move many knobs, each by its own amount. In a pattern \
         of its own, lines can be drawn for its settings: they follow the lines while the pattern plays.",
        &[
            Str::new("How long one turn of the wave takes. Hold it in beats to keep it in time with the song."),
            Str::new(
                "The shape of the wave. Sine, triangle and saw start in the middle and go up first. Square and \
                 pulse are at the top and then at the bottom. Random is a new value by chance each turn.",
            ),
            Str::new("How far the wave swings. At the bottom it moves nothing."),
            Str::new(
                "Song: while the song plays, the wave is at the same place whenever the song is, so it sounds \
                 the same each time. Free: it runs on, whatever the song does.",
            ),
            Str::new(
                "For the pulse: how much of each turn it spends at the top, from a short blip to nearly all of it.",
            ),
            Str::new(
                "For the random shape: how much of each turn is spent gliding to the new value. At the bottom it jumps.",
            ),
        ],
    );

    const LISTING: noot_module_api::Listing = noot_module_api::Listing::new(noot_module_api::group::MODULATOR);
    const PARTS: &'static [Part] = &[Part::wave("wave")];

    fn new() -> Self {
        Self { rate: 48_000.0, phase: 0.0, turn: 0 }
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.rate = sample_rate;
    }

    fn process(&mut self, p: &mut Process) {
        let cycle = p.params[CYCLE] as f64;
        if p.params[PHASE].round() as usize == WITH_SONG {
            for at in p.events.iter().filter(|event| event.kind == SONG_AT) {
                // The song has started or jumped: `pitch` is the place in beats and `velocity` the tempo.
                let turns = at.pitch * 60_000.0 / at.velocity as f64 / cycle;
                (self.turn, self.phase) = (turns as u64, turns.fract());
            }
        }
        let step = 1.0 / (cycle * 0.001 * self.rate);
        let (shape, depth) = (p.params[SHAPE].round() as usize, p.params[DEPTH] as f64);
        let (width, smooth) = (p.params[WIDTH] as f64, p.params[SMOOTH] as f64);
        for out in p.outputs.port(0) {
            *out = (wave(shape, self.phase, self.turn, width, smooth) * depth) as f32;
            self.phase += step;
            if self.phase >= 1.0 {
                (self.turn, self.phase) = (self.turn.wrapping_add(1), self.phase - 1.0);
            }
        }
    }
}
