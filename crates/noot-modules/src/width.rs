use noot_dsp::approach;
use noot_module_api::*;

pub const WIDTH: usize = 0;
pub const PAN: usize = 1;

/// Makes a stereo sound narrower or wider, and moves it between left and right.
pub struct Width {
    /// The width and the pan now. Not numbers until the first sound.
    now: [f32; 2],
    glide: f32,
}

impl Module for Width {
    const DESCRIPTOR: Descriptor = Descriptor::new("noot.width", "Stereo width")
        .inputs(&[Port::stereo("in")])
        .outputs(&[Port::stereo("out")])
        .params(&[Param::new("width", "", 0.0, 2.0, 1.0), Param::new("pan", "", -1.0, 1.0, 0.0)]);
    const HELP: Help = Help::new(
        "Makes a stereo sound narrower or wider, and moves it between left and right.",
        &[
            Str::new(
                "0 is mono: both sides the same. 1 leaves the sound as it is. Above 1, what differs between the \
                 sides is made louder.",
            ),
            Str::new("Turns one side down: -1 leaves only the left, 1 only the right."),
        ],
    );

    const LISTING: noot_module_api::Listing = noot_module_api::Listing::new(noot_module_api::group::UTILITY);

    fn new() -> Self {
        Self { now: [f32::NAN; 2], glide: 0.0 }
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.glide = approach(20.0, sample_rate as f32);
    }

    fn process(&mut self, p: &mut Process) {
        if self.now[0].is_nan() {
            self.now = [p.params[WIDTH], p.params[PAN]];
        }
        let (input, output) = (p.inputs.port(0), p.outputs.port(0));
        for i in 0..p.frames {
            self.now[0] += (p.params[WIDTH] - self.now[0]) * self.glide;
            self.now[1] += (p.params[PAN] - self.now[1]) * self.glide;
            let (left, right) = (input[i], input[p.frames + i]);
            // What the sides share, and what differs between them.
            let (middle, side) = ((left + right) * 0.5, (left - right) * 0.5 * self.now[0]);
            output[i] = (middle + side) * (1.0 - self.now[1]).min(1.0);
            output[p.frames + i] = (middle - side) * (1.0 + self.now[1]).min(1.0);
        }
    }
}
