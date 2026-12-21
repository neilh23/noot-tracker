use noot_module_api::*;

/// The longest recording, in seconds. One that gets this long ends by itself.
pub const LONGEST: usize = 120;

pub const RECORD: usize = 0;
pub const OFF: f32 = 0.0;
pub const ON: f32 = 1.0;

const SWITCH: [Str; 2] = [Str::new("off"), Str::new("on")];

/// An output that records what comes into it while its switch is on. When the switch goes
/// off, the program takes the recording and puts it into a sample slot of another module.
pub struct SampleRecorder {
    rate: f64,
    /// Two recordings, each its left side and its right: the one that is being made, and the
    /// one before it, which the program comes for.
    sound: [[Box<[f32]>; 2]; 2],
    /// Which of the two is being made.
    making: usize,
    /// How many frames of it there are, while it is being recorded.
    recording: Option<usize>,
    /// How long it is, once it is over and until the program has taken the one before it.
    made: Option<usize>,
    /// How long the other one is, until the program has taken it.
    held: Option<usize>,
    /// How many recordings have been handed over to be taken.
    ended: u32,
    /// The recording got as long as it can. The next one starts when the switch has been off.
    full: bool,
}

impl Module for SampleRecorder {
    const DESCRIPTOR: Descriptor = Descriptor::new("noot.sample_recorder", "Sample recorder")
        .inputs(&[Port::stereo("in")])
        .params(&[Param::switch("record", &SWITCH, 0)]);
    const HELP: Help = Help::new(
        "Records what comes into it, into a sample slot of another module. While the switch is on it \
records. When the switch goes off, the sample in the slot that was chosen is the recording. Link a sound to \
it, choose the slot under \"Records into\", and flick the switch: by hand, from a column of a pattern, or \
with a controller. A recording can be two minutes long.",
        &[Str::new("On: it records from here. Off: the recording ends, and the sample slot is overwritten with it.")],
    );
    const LISTING: Listing = Listing::new(group::OUTPUT);
    const PARTS: &'static [Part] = &[Part::recorder("records into", &[RECORD as u32])];

    fn new() -> Self {
        let empty = || [Vec::new().into(), Vec::new().into()];
        Self {
            rate: 48_000.0,
            sound: [empty(), empty()],
            making: 0,
            recording: None,
            made: None,
            held: None,
            ended: 0,
            full: false,
        }
    }

    // Not on the audio thread: the room for the recordings is made here.
    #[allow(clippy::disallowed_macros)]
    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.rate = sample_rate;
        let silence = || vec![0.0; LONGEST * sample_rate as usize].into();
        self.sound = [[silence(), silence()], [silence(), silence()]];
        (self.recording, self.made, self.held, self.full) = (None, None, None, false);
    }

    fn process(&mut self, p: &mut Process) {
        let on = p.params[RECORD] >= 0.5;
        self.full &= on;
        let room = self.sound[self.making][0].len();
        // A new recording starts once the last one that was made here has been handed over.
        if on && !self.full && self.recording.is_none() && self.made.is_none() {
            self.recording = Some(0);
        }
        if let Some(frames) = self.recording {
            let input = p.inputs.port(0);
            let more = if on { p.frames.min(room - frames) } else { 0 };
            for (side, sound) in self.sound[self.making].iter_mut().enumerate() {
                sound[frames..frames + more].copy_from_slice(&input[side * p.frames..side * p.frames + more]);
            }
            self.recording = Some(frames + more);
            if !on || frames + more == room {
                (self.recording, self.made, self.full) = (None, Some(frames + more), on);
            }
        }
        // It is handed over when the program has taken the one before it.
        if self.held.is_none()
            && let Some(frames) = self.made.take()
        {
            (self.held, self.making) = (Some(frames), 1 - self.making);
            self.ended += 1;
        }
        if let (Some(asked), Some(frames)) = (&mut p.asked, self.held) {
            let [left, right] = &self.sound[1 - self.making];
            if asked.answer(&left[..frames], &right[..frames]) {
                self.held = None;
            }
        }
        if let [seconds, ended, ..] = &mut p.meters[..] {
            *seconds = self.recording.map_or(0.0, |frames| (frames as f64 / self.rate) as f32);
            *ended = self.ended as f32;
        }
    }
}
