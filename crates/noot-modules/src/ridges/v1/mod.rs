use crate::spectrogram::COLOUR_SETS;
pub use noot_module_api::picture::ridges::*;
use noot_module_api::*;

/// Draws the sound that goes through it as lines one behind the other, the newest in front,
/// like a row of hills. It is to look at. The program draws the picture: the module passes
/// its sound on.
pub struct Ridges;

impl Module for Ridges {
    const DESCRIPTOR: Descriptor =
        Descriptor::new(KIND, "Ridges").inputs(&[Port::stereo("in")]).outputs(&[Port::stereo("out")]).params(&[
            Param::new("lines", "", 8.0, 64.0, 32.0),
            Param::new("time", "ms", 500.0, 20_000.0, 4000.0).exponential(),
            Param::switch("show", &[Str::new("spectrum"), Str::new("wave")], 0),
            Param::new("height", "", 0.0, 1.0, 0.5),
            Param::switch("colours", &COLOUR_SETS, 1),
        ]);
    const HELP: Help = Help::new(
        "A picture to look at: lines one behind the other, like a row of hills. The newest line is in front, and \
         each line moves back as new ones come. The module passes the sound on as it came in. Drag the corner of \
         the box to make the picture larger.",
        &[
            Str::new("How many lines the picture has."),
            Str::new("How long a line takes from the front to the back."),
            Str::new(
                "Spectrum: a line is high where a frequency is loud, low frequencies at the left. Wave: a line is \
                 the shape of the sound in that moment.",
            ),
            Str::new("How high the hills are."),
            Str::new("The colours of the lines, from the front to the back."),
        ],
    );

    const LISTING: Listing = Listing::new(group::VISUALIZER).no_patterns();
    const PARTS: &'static [Part] = &[
        Part::picture("picture"),
        Part::group("picture", &[SHOW as u32, COLOURS as u32, LINES as u32, TIME as u32, HEIGHT as u32]),
    ];

    fn new() -> Self {
        Self
    }

    fn activate(&mut self, _sample_rate: f64, _max_frames: usize) {}

    fn process(&mut self, p: &mut Process) {
        p.outputs.port(0).copy_from_slice(p.inputs.port(0));
    }
}
