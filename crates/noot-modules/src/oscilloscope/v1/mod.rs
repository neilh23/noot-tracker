pub use noot_module_api::picture::oscilloscope::*;
use noot_module_api::*;

/// Draws the wave of the sound that goes through it. The program draws the picture: the
/// module passes its sound on.
pub struct Oscilloscope;

impl Module for Oscilloscope {
    const DESCRIPTOR: Descriptor =
        Descriptor::new(KIND, "Oscilloscope").inputs(&[Port::stereo("in")]).outputs(&[Port::stereo("out")]).params(&[
            Param::new("time", "ms", 1.0, 1000.0, 20.0).exponential(),
            Param::switch("trigger", &[Str::new("off"), Str::new("rising"), Str::new("falling")], 1),
            Param::new("trigger level", "", -1.0, 1.0, 0.0),
            Param::switch("show", &[Str::new("left and right"), Str::new("sum")], 0),
            Param::new("zoom", "dB", 0.0, 48.0, 0.0),
            Param::switch("freeze", &[Str::new("off"), Str::new("on")], 0),
        ]);
    const HELP: Help = Help::new(
        "Draws the wave of the sound that goes through it, and passes the sound on as it came in. Use it to see \
         the shape of a wave, what an effect does to it, and whether it clips. Drag the corner of the box to make \
         the picture larger.",
        &[
            Str::new("How much time the picture shows, from its left edge to its right edge."),
            Str::new(
                "Off: the picture shows the newest sound. Rising or falling: the picture starts where the wave \
                 goes up or down through the trigger level, so that a steady tone stands still.",
            ),
            Str::new("The level that the wave goes through where the picture starts. A line marks it."),
            Str::new("Left and right: a wave for each side, the left over the right. Sum: one wave of both sides."),
            Str::new("Makes the wave taller in the picture. The sound does not change."),
            Str::new("On: the picture stays as it is."),
        ],
    );

    const LISTING: Listing = Listing::new(group::VISUALIZER).no_patterns();
    const PARTS: &'static [Part] = &[
        Part::picture("picture"),
        Part::group(
            "picture",
            &[TRIGGER as u32, SHOW as u32, FREEZE as u32, TIME as u32, TRIGGER_LEVEL as u32, ZOOM as u32],
        ),
    ];

    fn new() -> Self {
        Self
    }

    fn activate(&mut self, _sample_rate: f64, _max_frames: usize) {}

    fn process(&mut self, p: &mut Process) {
        p.outputs.port(0).copy_from_slice(p.inputs.port(0));
    }
}
