use noot_dsp::approach;
use noot_module_api::*;

/// Turns the pitch of the notes it hears, or how hard they are played, into a value that
/// moves the parameters of other modules. Its output is not sound: it runs from 0 to 1, and
/// a control link reads it.
pub struct NoteValue {
    rate: f32,
    /// Where the newest note puts it. It stays there after the note has ended.
    to: f32,
    out: f32,
}

pub const READS: usize = 0;
pub const LOW: usize = 1;
pub const HIGH: usize = 2;
pub const GLIDE: usize = 3;

pub const PITCH: f32 = 0.0;
pub const VELOCITY: f32 = 1.0;

impl Module for NoteValue {
    const DESCRIPTOR: Descriptor = Descriptor::new("noot.note_value", "Note to value")
        .outputs(&[Port { name: Str::new("out"), channels: 1 }])
        .params(&[
            Param::switch("reads", &[Str::new("pitch"), Str::new("velocity")], 0),
            Param::new("low note", "note", 0.0, 127.0, 36.0),
            Param::new("high note", "note", 0.0, 127.0, 96.0),
            Param::new("glide", "ms", 0.1, 2000.0, 1.0).exponential(),
        ]);
    const HELP: Help = Help::new(
        "Turns notes into a value: how high each note is, or how hard it is played. Drag from its output to a \
         knob. With a link to the cutoff of a filter, higher notes open the filter more. To have it read the \
         notes of another module, draw a note link to it from that module. It can have a pattern of its own \
         too, and the note keys play it. The value stays where the last note put it.",
        &[
            Str::new("What it reads from a note: its pitch, or how hard it is played."),
            Str::new("For pitch: the note that puts the value at the bottom."),
            Str::new("For pitch: the note that puts the value at the top."),
            Str::new("How long it takes to get from the value of one note to the value of the next."),
        ],
    );

    const LISTING: Listing = Listing::new(group::NOTE_MODULATOR);
    const PARTS: &'static [Part] = &[Part::wave("out")];

    fn new() -> Self {
        Self { rate: 48_000.0, to: 0.0, out: 0.0 }
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.rate = sample_rate as f32;
    }

    fn process(&mut self, p: &mut Process) {
        let (low, high) = (p.params[LOW], p.params[HIGH]);
        let (velocity, glide) = (p.params[READS].round() == VELOCITY, approach(p.params[GLIDE], self.rate));
        let mut events = p.events.iter().peekable();
        for (frame, out) in p.outputs.port(0).iter_mut().enumerate() {
            while let Some(e) = events.next_if(|e| e.offset as usize <= frame) {
                if e.kind == NOTE_ON {
                    let pitch = (e.step as f32 - low) / (high - low).max(1.0);
                    self.to = if velocity { e.velocity } else { pitch }.clamp(0.0, 1.0);
                }
            }
            self.out += (self.to - self.out) * glide;
            *out = self.out;
        }
    }
}
