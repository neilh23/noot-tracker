//! Sends each of eight sounds to any of four places.

use noot_dsp::approach;
use noot_module_api::*;

pub const INPUTS: usize = 8;
pub const OUTPUTS: usize = 4;
/// The level of the first input at the first output. The levels of that input at the other
/// outputs follow it, and then those of the next input.
pub const LEVEL: usize = 0;

/// Sends each of eight sounds to any of four places.
pub struct Matrix {
    /// How loud each square is now. Not numbers until the first sound.
    now: [[f32; OUTPUTS]; INPUTS],
    glide: f32,
}

const SQUARES: [u32; INPUTS * OUTPUTS] = {
    let mut squares = [0; INPUTS * OUTPUTS];
    let mut i = 0;
    while i < squares.len() {
        squares[i] = i as u32;
        i += 1;
    }
    squares
};

impl Module for Matrix {
    const DESCRIPTOR: Descriptor = Descriptor::new("noot.matrix", "Routing matrix")
        .inputs(&[
            Port::stereo("in 1"),
            Port::stereo("in 2"),
            Port::stereo("in 3"),
            Port::stereo("in 4"),
            Port::stereo("in 5"),
            Port::stereo("in 6"),
            Port::stereo("in 7"),
            Port::stereo("in 8"),
        ])
        .outputs(&[Port::stereo("out A"), Port::stereo("out B"), Port::stereo("out C"), Port::stereo("out D")])
        .params(&[
            Param::new("1 to A", "%", 0.0, 100.0, 100.0),
            Param::new("1 to B", "%", 0.0, 100.0, 0.0),
            Param::new("1 to C", "%", 0.0, 100.0, 0.0),
            Param::new("1 to D", "%", 0.0, 100.0, 0.0),
            Param::new("2 to A", "%", 0.0, 100.0, 100.0),
            Param::new("2 to B", "%", 0.0, 100.0, 0.0),
            Param::new("2 to C", "%", 0.0, 100.0, 0.0),
            Param::new("2 to D", "%", 0.0, 100.0, 0.0),
            Param::new("3 to A", "%", 0.0, 100.0, 100.0),
            Param::new("3 to B", "%", 0.0, 100.0, 0.0),
            Param::new("3 to C", "%", 0.0, 100.0, 0.0),
            Param::new("3 to D", "%", 0.0, 100.0, 0.0),
            Param::new("4 to A", "%", 0.0, 100.0, 100.0),
            Param::new("4 to B", "%", 0.0, 100.0, 0.0),
            Param::new("4 to C", "%", 0.0, 100.0, 0.0),
            Param::new("4 to D", "%", 0.0, 100.0, 0.0),
            Param::new("5 to A", "%", 0.0, 100.0, 100.0),
            Param::new("5 to B", "%", 0.0, 100.0, 0.0),
            Param::new("5 to C", "%", 0.0, 100.0, 0.0),
            Param::new("5 to D", "%", 0.0, 100.0, 0.0),
            Param::new("6 to A", "%", 0.0, 100.0, 100.0),
            Param::new("6 to B", "%", 0.0, 100.0, 0.0),
            Param::new("6 to C", "%", 0.0, 100.0, 0.0),
            Param::new("6 to D", "%", 0.0, 100.0, 0.0),
            Param::new("7 to A", "%", 0.0, 100.0, 100.0),
            Param::new("7 to B", "%", 0.0, 100.0, 0.0),
            Param::new("7 to C", "%", 0.0, 100.0, 0.0),
            Param::new("7 to D", "%", 0.0, 100.0, 0.0),
            Param::new("8 to A", "%", 0.0, 100.0, 100.0),
            Param::new("8 to B", "%", 0.0, 100.0, 0.0),
            Param::new("8 to C", "%", 0.0, 100.0, 0.0),
            Param::new("8 to D", "%", 0.0, 100.0, 0.0),
        ]);
    const HELP: Help = Help::new(
        "Sends each of eight sounds to any of four places, each at its own level. A change fades in a moment. When a sound is moved away from an effect, the echoes of the effect ring on.",
        &[
            Str::new("How much of input 1 goes to output A."),
            Str::new("How much of input 1 goes to output B."),
            Str::new("How much of input 1 goes to output C."),
            Str::new("How much of input 1 goes to output D."),
            Str::new("How much of input 2 goes to output A."),
            Str::new("How much of input 2 goes to output B."),
            Str::new("How much of input 2 goes to output C."),
            Str::new("How much of input 2 goes to output D."),
            Str::new("How much of input 3 goes to output A."),
            Str::new("How much of input 3 goes to output B."),
            Str::new("How much of input 3 goes to output C."),
            Str::new("How much of input 3 goes to output D."),
            Str::new("How much of input 4 goes to output A."),
            Str::new("How much of input 4 goes to output B."),
            Str::new("How much of input 4 goes to output C."),
            Str::new("How much of input 4 goes to output D."),
            Str::new("How much of input 5 goes to output A."),
            Str::new("How much of input 5 goes to output B."),
            Str::new("How much of input 5 goes to output C."),
            Str::new("How much of input 5 goes to output D."),
            Str::new("How much of input 6 goes to output A."),
            Str::new("How much of input 6 goes to output B."),
            Str::new("How much of input 6 goes to output C."),
            Str::new("How much of input 6 goes to output D."),
            Str::new("How much of input 7 goes to output A."),
            Str::new("How much of input 7 goes to output B."),
            Str::new("How much of input 7 goes to output C."),
            Str::new("How much of input 7 goes to output D."),
            Str::new("How much of input 8 goes to output A."),
            Str::new("How much of input 8 goes to output B."),
            Str::new("How much of input 8 goes to output C."),
            Str::new("How much of input 8 goes to output D."),
        ],
    );
    const PARTS: &'static [Part] = &[Part::grid("where each sound goes", &SQUARES, OUTPUTS)];
    const LISTING: Listing = Listing::new(group::UTILITY);

    fn new() -> Self {
        Self { now: [[f32::NAN; OUTPUTS]; INPUTS], glide: 0.0 }
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.glide = approach(10.0, sample_rate as f32);
    }

    fn process(&mut self, p: &mut Process) {
        for to in 0..OUTPUTS {
            let output = p.outputs.port(to);
            output.fill(0.0);
            for from in 0..INPUTS {
                let (level, now) = (p.params[LEVEL + from * OUTPUTS + to] / 100.0, &mut self.now[from][to]);
                if now.is_nan() {
                    *now = level;
                }
                if level == 0.0 && *now == 0.0 {
                    continue;
                }
                let input = p.inputs.port(from);
                for i in 0..p.frames {
                    *now += (level - *now) * self.glide;
                    // A level that goes to nothing gets there.
                    if level == 0.0 && *now < 1e-6 {
                        *now = 0.0;
                    }
                    output[i] += input[i] * *now;
                    output[p.frames + i] += input[p.frames + i] * *now;
                }
            }
        }
    }
}
