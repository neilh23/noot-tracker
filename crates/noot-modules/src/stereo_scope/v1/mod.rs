pub use noot_module_api::picture::stereo_scope::*;
use noot_module_api::*;

/// Draws how the left and the right of the sound that goes through it stand to each other.
/// The program draws the picture: the module passes its sound on.
pub struct StereoScope;

impl Module for StereoScope {
    const DESCRIPTOR: Descriptor =
        Descriptor::new(KIND, "Stereo scope").inputs(&[Port::stereo("in")]).outputs(&[Port::stereo("out")]).params(&[
            Param::switch("show", &[Str::new("centre and sides"), Str::new("left and right")], 0),
            Param::new("glow", "ms", 20.0, 2000.0, 300.0).exponential(),
            Param::new("zoom", "dB", 0.0, 48.0, 0.0),
            Param::switch("freeze", &[Str::new("off"), Str::new("on")], 0),
        ]);
    const HELP: Help = Help::new(
        "Draws a dot for each moment of the sound: where it is between left and right. It passes the sound on as \
         it came in. A mono sound is one upright line. A wide sound is a cloud. A line that lies flat is a sound \
         that goes silent in mono. The bar under the picture says how alike the two sides are: 1 is the same on \
         both, 0 is nothing in common, and under 0 the sides work against each other. The second bar says which \
         side is louder. Drag the corner of the box to make the picture larger.",
        &[
            Str::new(
                "Centre and sides: what both sides share goes up and down, and what differs between them goes left \
                 and right. Left and right: the left side goes across and the right side goes up.",
            ),
            Str::new("How long a dot stays in the picture."),
            Str::new("Makes the picture larger from its middle. The sound does not change."),
            Str::new("On: the picture stays as it is."),
        ],
    );

    const LISTING: Listing = Listing::new(group::VISUALIZER).no_patterns();
    const PARTS: &'static [Part] =
        &[Part::picture("picture"), Part::group("picture", &[SHOW as u32, FREEZE as u32, GLOW as u32, ZOOM as u32])];

    fn new() -> Self {
        Self
    }

    fn activate(&mut self, _sample_rate: f64, _max_frames: usize) {}

    fn process(&mut self, p: &mut Process) {
        p.outputs.port(0).copy_from_slice(p.inputs.port(0));
    }
}
