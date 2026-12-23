use noot_dsp::approach;
use noot_module_api::*;

/// A value that a knob of a MIDI device sets, to move the parameters of other modules. Its
/// output is not sound: it runs from 0 to 1, and a control link reads it.
pub struct MidiCc {
    rate: f32,
    out: f32,
}

pub const VALUE: usize = 0;
pub const SMOOTH: usize = 1;

impl Module for MidiCc {
    const DESCRIPTOR: Descriptor = Descriptor::new("noot.midi_cc", "MIDI CC")
        .outputs(&[Port { name: Str::new("out"), channels: 1 }])
        .params(&[Param::new("value", "", 0.0, 1.0, 0.0), Param::new("smooth", "ms", 0.1, 1000.0, 20.0).exponential()]);
    const HELP: Help = Help::new(
        "Turns a knob of a MIDI device into a value that moves the knobs of other modules. Right click its \
         value and choose \"MIDI learn\", then move the knob of the device: from then on the value follows \
         it. Drag from the output to each knob that it is to move. Each link has a range and a curve of its \
         own, so one knob of the device can open a filter and turn a reverb down at once.",
        &[
            Str::new("What it puts out: where the knob of the MIDI device is, from the bottom to the top."),
            Str::new("How long it takes to get to a new value, so that the steps of the device are not heard."),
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
