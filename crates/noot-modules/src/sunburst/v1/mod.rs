use crate::spectrogram::COLOUR_SETS;
pub use noot_module_api::picture::sunburst::*;
use noot_module_api::*;

/// Draws the frequencies of the sound that goes through it as rays round a ring that beats
/// with the low end. It is to look at. The program draws the picture: the module passes its
/// sound on.
pub struct Sunburst;

impl Module for Sunburst {
    const DESCRIPTOR: Descriptor =
        Descriptor::new(KIND, "Sunburst").inputs(&[Port::stereo("in")]).outputs(&[Port::stereo("out")]).params(&[
            Param::new("rays", "", 12.0, 120.0, 60.0),
            Param::new("rate", "Hz", 0.0, 1.0, 0.03),
            Param::new("pulse", "", 0.0, 1.0, 0.5),
            Param::new("fall", "dB", 6.0, 120.0, 40.0).exponential(),
            Param::switch("colours", &COLOUR_SETS, 2),
        ]);
    const HELP: Help = Help::new(
        "A picture to look at: rays round a ring. Each ray is one band of frequencies, and is as long as the band \
         is loud. The low end is at the top, and the frequencies go up down both sides. The ring gets larger with \
         each low hit. The module passes the sound on as it came in. Drag the corner of the box to make the \
         picture larger.",
        &[
            Str::new("How many rays each half of the ring has."),
            Str::new("How many times a second the ring turns round. At 0 it stands still."),
            Str::new("How far the ring gets larger with the low end of the sound."),
            Str::new("How fast a ray gets shorter when its band gets quieter, in dB for each second."),
            Str::new("The colours of the rays, from the low end to the high end."),
        ],
    );

    const LISTING: Listing = Listing::new(group::VISUALIZER).no_patterns();
    const PARTS: &'static [Part] = &[
        Part::picture("picture"),
        Part::group("picture", &[COLOURS as u32, RAYS as u32, RATE as u32, PULSE as u32, FALL as u32]),
    ];

    fn new() -> Self {
        Self
    }

    fn activate(&mut self, _sample_rate: f64, _max_frames: usize) {}

    fn process(&mut self, p: &mut Process) {
        p.outputs.port(0).copy_from_slice(p.inputs.port(0));
    }
}
