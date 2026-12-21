use noot_dsp::approach;
use noot_module_api::*;

/// A value that follows a line drawn in its pattern, to move the parameters of other
/// modules. Its output is not sound: it runs from -1 to 1, and a control link reads it.
pub struct Curve {
    rate: f32,
    out: f32,
}

pub const VALUE: usize = 0;
pub const SMOOTH: usize = 1;

impl Module for Curve {
    const DESCRIPTOR: Descriptor = Descriptor::new("noot.curve", "Drawn curve")
        .outputs(&[Port { name: Str::new("out"), channels: 1 }])
        .params(&[Param::new("value", "", -1.0, 1.0, 0.0), Param::new("smooth", "ms", 0.1, 1000.0, 5.0).exponential()]);
    const HELP: Help = Help::new(
        "A line that you draw, which moves the knobs of other modules. Make a pattern for it and draw a line \
         for its value: the pattern goes round, or a block of it lies across a part of the song. Then drag \
         from its output to a knob. Where the line is above the middle the knob goes up, and where it is \
         below the middle the knob goes down. One curve can move many knobs, each by its own amount.",
        &[
            Str::new("What it puts out. The line drawn in its pattern moves this while the pattern plays."),
            Str::new("How long it takes to get to a new value, so that a step in the line does not click."),
        ],
    );

    const LISTING: Listing = Listing::new(group::MODULATOR);
    const PARTS: &'static [Part] = &[Part::wave("out")];

    fn new() -> Self {
        Self { rate: 48_000.0, out: 0.0 }
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.rate = sample_rate as f32;
    }

    fn process(&mut self, p: &mut Process) {
        let (to, smooth) = (p.params[VALUE], approach(p.params[SMOOTH], self.rate));
        for out in p.outputs.port(0) {
            self.out += (to - self.out) * smooth;
            *out = self.out;
        }
    }
}
