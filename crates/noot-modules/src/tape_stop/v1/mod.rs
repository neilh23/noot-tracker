use crate::pieces::JOIN_MS;
use noot_dsp::DelayLine;
use noot_module_api::*;

pub const STOP: usize = 0;
pub const SLOW_DOWN: usize = 1;
pub const START_UP: usize = 2;

const LONGEST_MS: f32 = 4000.0;
const OFF_ON: [Str; 2] = [Str::new("off"), Str::new("on")];
/// Slower than this share of full speed, the sound is faded out as well: what is left of it
/// is too low to hear, and it would stop on a click.
const FADES_BELOW: f32 = 0.1;

/// Slows the sound down to a stop, as a tape machine or a turntable that is switched off.
pub struct TapeStop {
    rate: f32,
    sides: [DelayLine; 2],
    /// How fast the tape runs: 1 is full speed, and 0 is stopped.
    speed: f32,
    /// How loud the tape is: it fades out as it stops, and in as it starts.
    level: f32,
    /// How many frames the tape is behind the sound that comes in.
    behind: f32,
    /// How much of what is heard is the tape. The rest is the sound as it comes in.
    tape: f32,
}

impl Module for TapeStop {
    const DESCRIPTOR: Descriptor = Descriptor::new("noot.tape_stop", "Tape stop")
        .inputs(&[Port::stereo("in")])
        .outputs(&[Port::stereo("out")])
        .params(&[
            Param::switch("stop", &OFF_ON, 0),
            Param::new("slow down", "ms", 10.0, LONGEST_MS, 500.0).exponential(),
            Param::new("start up", "ms", 1.0, LONGEST_MS, 1.0).exponential(),
        ]);
    const HELP: Help = Help::new(
        "Slows the sound down until it stops, and its pitch falls with it, like a turntable that is switched off. \
         It stops while its button is held, and starts again when the button is let go. A click with Shift \
         leaves the button down. A button in the controller editor, a pad of the MIDI hardware or a column of a \
         pattern can hold it too. Put the module on the main output to stop the whole song.",
        &[
            Str::new("On while the button is held: the sound slows down and stops. Off: it starts again."),
            Str::new("How long it takes to stop. A new tape stop holds this in beats: one beat."),
            Str::new(
                "How long it takes to get back to full speed. At the bottom the sound is back at once. A slow start ends with a short jump forwards, to where the sound has got to.",
            ),
        ],
    );

    const LISTING: Listing = Listing::new(group::LIVE);

    const PARTS: &'static [Part] = &[Part::hold("hold to stop", &[STOP as u32])];

    fn new() -> Self {
        Self { rate: 48_000.0, sides: Default::default(), speed: 1.0, level: 1.0, behind: 0.0, tape: 0.0 }
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.rate = sample_rate as f32;
        // A tape that takes a time to stop, or to start, gets half that time behind.
        let frames = (LONGEST_MS * 0.001 * self.rate) as usize;
        self.sides = [0, 1].map(|_| DelayLine::new(frames + 4));
    }

    fn process(&mut self, p: &mut Process) {
        let per_frame = |ms: f32| 1.0 / (ms * 0.001 * self.rate).max(1.0);
        let (down, up, join) = (per_frame(p.params[SLOW_DOWN]), per_frame(p.params[START_UP]), per_frame(JOIN_MS));
        let stop = p.params[STOP] >= 0.5;
        let furthest = LONGEST_MS * 0.001 * self.rate;
        let (input, output) = (p.inputs.port(0), p.outputs.port(0));
        for i in 0..p.frames {
            if stop {
                if self.tape == 0.0 {
                    // The tape is where the sound is, so nothing is heard of the change.
                    (self.tape, self.behind) = (1.0, 0.0);
                }
                self.speed = (self.speed - down).max(0.0);
            } else {
                if self.speed == 0.0 {
                    // It has stopped, so nobody hears the tape move on to the sound of now.
                    self.behind = 0.0;
                }
                self.speed = (self.speed + up).min(1.0);
                if self.speed == 1.0 {
                    self.tape = (self.tape - join).max(0.0);
                }
            }
            self.behind = (self.behind + 1.0 - self.speed).min(furthest);
            self.level = (self.speed / FADES_BELOW).min(1.0).min(self.level + join);
            for (side, line) in self.sides.iter_mut().enumerate() {
                let dry = input[side * p.frames + i];
                line.write(dry);
                let mut out = dry;
                if self.tape > 0.0 {
                    // The newest frame of a line is 1 back.
                    out += (line.read(self.behind + 1.0) * self.level - dry) * self.tape;
                }
                output[side * p.frames + i] = out;
            }
        }
    }
}
