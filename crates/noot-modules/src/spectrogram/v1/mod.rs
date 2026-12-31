pub use noot_module_api::picture::spectrogram::*;
use noot_module_api::*;

/// The sets of colours that a picture can have, in the order of the switch.
pub const COLOUR_SETS: [Str; 4] = [Str::new("fire"), Str::new("ice"), Str::new("rainbow"), Str::new("grey")];

/// Draws the frequencies of the sound that goes through it over time, loud ones bright.
/// The program draws the picture: the module passes its sound on.
pub struct Spectrogram;

impl Module for Spectrogram {
    const DESCRIPTOR: Descriptor =
        Descriptor::new(KIND, "Spectrogram").inputs(&[Port::stereo("in")]).outputs(&[Port::stereo("out")]).params(&[
            Param::switch("detail", &[Str::new("low"), Str::new("medium"), Str::new("high")], 1),
            Param::new("time", "ms", 1000.0, 60_000.0, 8000.0).exponential(),
            Param::new("range", "dB", 30.0, 120.0, 80.0),
            Param::switch("colours", &COLOUR_SETS, 0),
            Param::switch("freeze", &[Str::new("off"), Str::new("on")], 0),
        ]);
    const HELP: Help = Help::new(
        "Draws the frequencies of the sound over time, and passes the sound on as it came in. Low frequencies are \
         at the bottom and high ones at the top. The newest sound is at the right. A loud frequency is bright. Use \
         it to see a sweep, the tail of a reverb, a hum, or where a sound rings. Drag the corner of the box to \
         make the picture larger.",
        &[
            Str::new(
                "How much sound each column is worked out from. High tells low notes apart, and smears fast \
                 changes. Low is the other way round.",
            ),
            Str::new("How much time the picture shows, from its left edge to its right edge."),
            Str::new("How far down from full level a frequency is still shown."),
            Str::new("The colours from quiet to loud."),
            Str::new("On: the picture stays as it is."),
        ],
    );

    const LISTING: Listing = Listing::new(group::VISUALIZER).no_patterns();
    const PARTS: &'static [Part] = &[
        Part::picture("picture"),
        Part::group("picture", &[DETAIL as u32, COLOURS as u32, FREEZE as u32, TIME as u32, RANGE as u32]),
    ];

    fn new() -> Self {
        Self
    }

    fn activate(&mut self, _sample_rate: f64, _max_frames: usize) {}

    fn process(&mut self, p: &mut Process) {
        p.outputs.port(0).copy_from_slice(p.inputs.port(0));
    }
}
