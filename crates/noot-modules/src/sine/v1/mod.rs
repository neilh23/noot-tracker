use noot_dsp::{CUT_MS, PAN_MS};
use noot_dsp::{Place, approach};
use noot_module_api::*;
use std::f64::consts::TAU;

/// One sine voice. The newest note takes over.
pub struct Sine {
    rate: f64,
    phase: f64,
    freq: f64,
    note: u32,
    target: f32,
    env: f32,
    /// The note was cut: it does not die away over the release time.
    cut: bool,
    place: Place,
}

pub const LEVEL: usize = 0;
pub const ATTACK: usize = 1;
pub const RELEASE: usize = 2;

impl Module for Sine {
    const DESCRIPTOR: Descriptor = Descriptor::new("noot.sine", "Sine").outputs(&[Port::stereo("out")]).params(&[
        Param::new("level", "", 0.0, 1.0, 0.5),
        Param::new("attack", "ms", 0.1, 1000.0, 18.4).exponential(),
        Param::new("release", "ms", 1.0, 5000.0, 552.0).exponential(),
    ]);
    const HELP: Help = Help::new(
        "A plain sine wave, one note at a time: a new note takes over from the one before it. The simplest sound \
         there is: for testing, and for sub bass.",
        &[
            Str::new("How loud each note is."),
            Str::new("How long a note takes to reach its level."),
            Str::new("How long a note takes to die away after its key is let go."),
        ],
    );

    const LISTING: noot_module_api::Listing = noot_module_api::Listing::new(noot_module_api::group::SYNTH);

    fn new() -> Self {
        Self {
            rate: 48_000.0,
            phase: 0.0,
            freq: 0.0,
            note: 0,
            target: 0.0,
            env: 0.0,
            cut: false,
            place: Place::default(),
        }
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.rate = sample_rate;
    }

    fn process(&mut self, p: &mut Process) {
        let level = p.params[LEVEL];
        let rate = self.rate as f32;
        let (rise, fall) = (approach(p.params[ATTACK], rate), approach(p.params[RELEASE], rate));
        let (cut, pan) = (approach(CUT_MS, rate), approach(PAN_MS, rate));
        let (left, right) = p.outputs.port(0).split_at_mut(p.frames);
        let mut events = p.events.iter().peekable();
        for i in 0..p.frames {
            while let Some(e) = events.next_if(|e| e.offset as usize <= i) {
                match e.kind {
                    NOTE_ON => {
                        (self.note, self.freq, self.target, self.cut) = (e.note, e.pitch, e.velocity, false);
                        // A new note starts in the middle. Over a note that still sounds, it moves there.
                        if self.env == 0.0 {
                            self.place = Place::default();
                        }
                        self.place.move_to(0.0);
                    }
                    NOTE_OFF if e.note == self.note => self.target = 0.0,
                    NOTE_CUT if e.note == self.note => (self.target, self.cut) = (0.0, true),
                    NOTE_VOLUME if e.note == self.note && self.target > 0.0 => self.target = e.velocity,
                    NOTE_PAN if e.note == self.note && self.target > 0.0 => self.place.move_to(e.velocity),
                    ALL_NOTES_OFF => self.target = 0.0,
                    _ => {}
                }
            }
            let fall = if self.cut { cut } else { fall };
            self.env += (self.target - self.env) * if self.target > self.env { rise } else { fall };
            // A note that has died away is silence, not a very small number for ever.
            if self.target == 0.0 && self.env < 1e-4 {
                self.env = 0.0;
            }
            let (wave, sides) = ((self.phase * TAU).sin() as f32 * self.env * level, self.place.next(pan));
            (left[i], right[i]) = (wave * sides[0], wave * sides[1]);
            self.phase = (self.phase + self.freq / self.rate).fract();
        }
    }
}
