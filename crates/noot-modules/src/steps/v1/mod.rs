use noot_module_api::*;

/// The most steps a row can have.
pub const MOST: usize = 16;

/// A row of values that it steps along, one after another and round again, to move the
/// parameters of other modules. Its output is not sound: it runs from -1 to 1, and a
/// control link reads it.
pub struct Steps {
    rate: f64,
    /// Which step it is on, counted from the start of the song and never taken back to 0.
    step: u64,
    /// How far through the step it is, from 0 to 1.
    along: f64,
}

pub const STEP: usize = 0;
pub const STEPS: usize = 1;
pub const SMOOTH: usize = 2;
pub const DEPTH: usize = 3;
pub const PHASE: usize = 4;
/// The value of the first step. The values of the others come after it.
pub const FIRST: usize = 5;

pub const WITH_SONG: usize = 0;
pub const FREE: usize = 1;

const VALUES: [u32; MOST] = {
    let mut values = [0; MOST];
    let mut n = 0;
    while n < MOST {
        values[n] = (FIRST + n) as u32;
        n += 1;
    }
    values
};

impl Module for Steps {
    const DESCRIPTOR: Descriptor = Descriptor::new("noot.steps", "Step sequencer")
        .outputs(&[Port { name: Str::new("out"), channels: 1 }])
        .params(&[
            Param::new("step", "ms", 10.0, 10_000.0, 125.0).exponential(),
            Param::new("steps", "", 1.0, MOST as f32, 8.0),
            Param::new("smooth", "", 0.0, 1.0, 0.0),
            Param::new("depth", "", 0.0, 1.0, 1.0),
            Param::switch("phase", &[Str::new("song"), Str::new("free")], 0),
            Param::new("1", "", -1.0, 1.0, 0.0),
            Param::new("2", "", -1.0, 1.0, 0.0),
            Param::new("3", "", -1.0, 1.0, 0.0),
            Param::new("4", "", -1.0, 1.0, 0.0),
            Param::new("5", "", -1.0, 1.0, 0.0),
            Param::new("6", "", -1.0, 1.0, 0.0),
            Param::new("7", "", -1.0, 1.0, 0.0),
            Param::new("8", "", -1.0, 1.0, 0.0),
            Param::new("9", "", -1.0, 1.0, 0.0),
            Param::new("10", "", -1.0, 1.0, 0.0),
            Param::new("11", "", -1.0, 1.0, 0.0),
            Param::new("12", "", -1.0, 1.0, 0.0),
            Param::new("13", "", -1.0, 1.0, 0.0),
            Param::new("14", "", -1.0, 1.0, 0.0),
            Param::new("15", "", -1.0, 1.0, 0.0),
            Param::new("16", "", -1.0, 1.0, 0.0),
        ]);
    const HELP: Help = Help::new(
        "A row of values that it steps along, one after another and round again. Drag from its output to a knob, \
         and the knob goes to each value in turn. Set the values with the sliders of its full view: a value \
         above the middle moves the knob up, and one below it moves the knob down.",
        &[
            Str::new(
                "How long each step lasts. A new step sequencer holds this in beats, so it keeps time with the \
                 song: a quarter of a beat is a sixteenth note.",
            ),
            Str::new("How many of the values it uses before it goes round: the first so many."),
            Str::new("How much of each step is spent gliding from the value before. At the bottom it jumps."),
            Str::new("How far the values go. At the bottom it moves nothing."),
            Str::new(
                "Song: while the song plays, it is on the same step whenever the song is at the same place. \
                 Free: it runs on, whatever the song does.",
            ),
            Str::new("The value of step 1."),
            Str::new("The value of step 2."),
            Str::new("The value of step 3."),
            Str::new("The value of step 4."),
            Str::new("The value of step 5."),
            Str::new("The value of step 6."),
            Str::new("The value of step 7."),
            Str::new("The value of step 8."),
            Str::new("The value of step 9."),
            Str::new("The value of step 10."),
            Str::new("The value of step 11."),
            Str::new("The value of step 12."),
            Str::new("The value of step 13."),
            Str::new("The value of step 14."),
            Str::new("The value of step 15."),
            Str::new("The value of step 16."),
        ],
    );

    const LISTING: Listing = Listing::new(group::MODULATOR);
    const PARTS: &'static [Part] = &[
        Part::sliders("values", &VALUES),
        Part::wave("out"),
        Part::group("steps", &[PHASE as u32, STEP as u32, STEPS as u32, SMOOTH as u32, DEPTH as u32]),
        Part::group("values", &VALUES),
    ];

    fn new() -> Self {
        Self { rate: 48_000.0, step: 0, along: 0.0 }
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.rate = sample_rate;
    }

    fn process(&mut self, p: &mut Process) {
        let lasts = (p.params[STEP] as f64).max(1.0);
        if p.params[PHASE].round() as usize == WITH_SONG {
            for at in p.events.iter().filter(|event| event.kind == SONG_AT) {
                // The song has started or jumped: `pitch` is the place in beats and `velocity` the tempo.
                let steps = at.pitch * 60_000.0 / at.velocity as f64 / lasts;
                (self.step, self.along) = (steps as u64, steps.fract());
            }
        }
        let count = (p.params[STEPS].round() as u64).clamp(1, MOST as u64);
        let (smooth, depth) = (p.params[SMOOTH] as f64, p.params[DEPTH] as f64);
        let params = p.params;
        let value = |step: u64| params[FIRST + (step % count) as usize] as f64;
        let forward = 1.0 / (lasts * 0.001 * self.rate);
        for out in p.outputs.port(0) {
            let (from, to) = (value(self.step.wrapping_add(count - 1)), value(self.step));
            // It glides from the value before over the first part of the step, and then stays.
            let glide = if smooth > 0.0 { (self.along / smooth).min(1.0) } else { 1.0 };
            *out = ((from + (to - from) * glide) * depth) as f32;
            self.along += forward;
            if self.along >= 1.0 {
                (self.step, self.along) = (self.step.wrapping_add(1), self.along - 1.0);
            }
        }
    }
}
