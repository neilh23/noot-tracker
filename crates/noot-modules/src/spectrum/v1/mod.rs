pub use noot_module_api::picture::spectrum::*;
use noot_module_api::*;

/// Draws how loud each frequency of the sound is that goes through it. The program draws
/// the picture: the module passes its sound on.
pub struct Spectrum;

impl Module for Spectrum {
    const DESCRIPTOR: Descriptor =
        Descriptor::new(KIND, "Spectrum").inputs(&[Port::stereo("in")]).outputs(&[Port::stereo("out")]).params(&[
            Param::switch("detail", &[Str::new("low"), Str::new("medium"), Str::new("high")], 1),
            Param::new("tilt", "dB", 0.0, 6.0, 4.5),
            Param::new("fall", "dB", 6.0, 120.0, 24.0).exponential(),
            Param::new("range", "dB", 30.0, 120.0, 90.0),
            Param::switch("peaks", &[Str::new("off"), Str::new("on")], 0),
            Param::switch("freeze", &[Str::new("off"), Str::new("on")], 0),
        ]);
    const HELP: Help = Help::new(
        "Draws how loud each frequency of the sound is, from 20 Hz at the left to 20 kHz at the right, and passes \
         the sound on as it came in. Use it to see the balance of low and high, a tone that rings, or what a \
         filter takes away. Point at the picture to read a frequency, its note and its level. Drag the corner of \
         the box to make the picture larger.",
        &[
            Str::new(
                "How much sound the picture is worked out from. High tells low notes apart, and follows fast \
                 changes less well. Low is the other way round.",
            ),
            Str::new(
                "Lifts the right side of the picture by this much for each octave above 1 kHz, and lowers the left \
                 side as much. Most music is then about level, so that a peak or a hole is easy to see. At 0 the \
                 picture shows the true levels.",
            ),
            Str::new("How fast the picture falls when the sound gets quieter, in dB for each second."),
            Str::new("How far down from full level the picture reaches."),
            Str::new(
                "On: a line stays at the highest level that each frequency had. Turn it off and on to start again.",
            ),
            Str::new("On: the picture stays as it is."),
        ],
    );

    const LISTING: Listing = Listing::new(group::VISUALIZER).no_patterns();
    const PARTS: &'static [Part] = &[
        Part::picture("picture"),
        Part::group("picture", &[DETAIL as u32, PEAKS as u32, FREEZE as u32, TILT as u32, FALL as u32, RANGE as u32]),
    ];

    fn new() -> Self {
        Self
    }

    fn activate(&mut self, _sample_rate: f64, _max_frames: usize) {}

    fn process(&mut self, p: &mut Process) {
        p.outputs.port(0).copy_from_slice(p.inputs.port(0));
    }
}
