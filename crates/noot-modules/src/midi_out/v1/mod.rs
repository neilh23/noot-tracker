use noot_module_api::*;

/// Plays MIDI hardware. It makes no sound: the program sends what it is played to the MIDI
/// outputs, on the channel set here.
pub struct MidiOut;

pub const CHANNEL: usize = 0;

const CHANNELS: &[Str] = &[
    Str::new("1"),
    Str::new("2"),
    Str::new("3"),
    Str::new("4"),
    Str::new("5"),
    Str::new("6"),
    Str::new("7"),
    Str::new("8"),
    Str::new("9"),
    Str::new("10"),
    Str::new("11"),
    Str::new("12"),
    Str::new("13"),
    Str::new("14"),
    Str::new("15"),
    Str::new("16"),
];

impl Module for MidiOut {
    const DESCRIPTOR: Descriptor =
        Descriptor::new("noot.midi_out", "MIDI out").params(&[Param::switch("channel", CHANNELS, 0)]);
    const HELP: Help = Help::new(
        "Plays a hardware synth: the notes it is played are sent to the MIDI outputs chosen in the settings. \
         It makes no sound of its own.",
        &[Str::new("The MIDI channel the notes are sent on.")],
    );

    const LISTING: noot_module_api::Listing = noot_module_api::Listing::new(noot_module_api::group::SOURCE);

    fn new() -> Self {
        Self
    }

    fn activate(&mut self, _sample_rate: f64, _max_frames: usize) {}

    fn process(&mut self, _: &mut Process) {}
}
