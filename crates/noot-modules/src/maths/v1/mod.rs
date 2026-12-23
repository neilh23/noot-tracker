use noot_module_api::*;

/// Makes one value out of two, to move the parameters of other modules. Other modulators
/// move its two values. Its output is not sound: it runs from -1 to 1, and a control link
/// reads it.
pub struct Maths;

pub const A: usize = 0;
pub const B: usize = 1;
pub const DOES: usize = 2;

pub const ADD: f32 = 0.0;
pub const MULTIPLY: f32 = 1.0;
pub const SMALLEST: f32 = 2.0;
pub const LARGEST: f32 = 3.0;

impl Module for Maths {
    const DESCRIPTOR: Descriptor =
        Descriptor::new("noot.maths", "Maths").outputs(&[Port { name: Str::new("out"), channels: 1 }]).params(&[
            Param::new("a", "", -1.0, 1.0, 0.0),
            Param::new("b", "", -1.0, 1.0, 0.0),
            Param::switch(
                "does",
                &[Str::new("add"), Str::new("multiply"), Str::new("smallest"), Str::new("largest")],
                0,
            ),
        ]);
    const HELP: Help = Help::new(
        "Makes one value out of the values of two modulators. Drag from the output of one modulator to its a, \
         and from another to its b. Then drag from its own output to a knob. Multiply lets one modulator set \
         how far the other goes: an LFO times an envelope is a wobble that dies away.",
        &[
            Str::new("The first value. Leave it in the middle and have a modulator move it."),
            Str::new("The second value. Leave it in the middle and have a modulator move it."),
            Str::new(
                "What it does with the two: adds them, multiplies them, or puts out the smallest or the largest \
                 of them. What they add up to stops at the top and at the bottom.",
            ),
        ],
    );

    const LISTING: Listing = Listing::new(group::MODULATOR);
    const PARTS: &'static [Part] = &[Part::wave("out")];

    fn new() -> Self {
        Self
    }

    fn activate(&mut self, _sample_rate: f64, _max_frames: usize) {}

    fn process(&mut self, p: &mut Process) {
        let (a, b, does) = (p.params[A], p.params[B], p.params[DOES].round());
        let value = if does == MULTIPLY {
            a * b
        } else if does == SMALLEST {
            a.min(b)
        } else if does == LARGEST {
            a.max(b)
        } else {
            (a + b).clamp(-1.0, 1.0)
        };
        p.outputs.port(0).fill(value);
    }
}
