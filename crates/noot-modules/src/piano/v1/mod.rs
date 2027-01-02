//! The first piano. It is no piano: it knows one sound, and plays it at the pitch of each
//! note. It is here to try out the versions of a module (`design/MODULE_VERSIONS.md`), and
//! for whoever finds it.

mod adpcm;

use crate::sample_voices::{Sound, Voices};
use noot_dsp::Shape;
use noot_module_api::*;
use std::sync::OnceLock;

/// The sound, as `build.rs` packed it from `noot.wav`: frames a second, how many frames, and
/// then the frames at four bits each.
static PACKED: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/noot.adpcm"));
/// The pitch of the sound at its own speed, in Hz: a little over the D above the middle C.
const OWN_HZ: f64 = 600.0;
/// How loud it is: 6 dB under what was recorded, so that a chord has room.
const GAIN: f32 = 0.5;
/// How long a note takes to come and to go, in ms.
const ATTACK_MS: f32 = 1.0;
const RELEASE_MS: f32 = 120.0;

/// Its knobs. None of them does anything.
pub const KNOBS: usize = 8;
const NOOT: Param = Param::new("noot", "", 0.0, 1.0, 0.5);
const NOOT_HELP: Str = Str::new("Noot.");

/// The sound, unpacked the first time it is asked for: frames a second, and the frames.
#[allow(clippy::disallowed_methods)]
fn noot() -> &'static (f64, Vec<f32>) {
    static NOOT: OnceLock<(f64, Vec<f32>)> = OnceLock::new();
    NOOT.get_or_init(|| {
        let number = |at: usize| u32::from_le_bytes([PACKED[at], PACKED[at + 1], PACKED[at + 2], PACKED[at + 3]]);
        let mut state = adpcm::State::default();
        let frame = |i: usize| state.next(PACKED[8 + i / 2] >> (4 * (i % 2)) & 15) as f32 / 32768.0;
        (number(0) as f64, (0..number(4) as usize).map(frame).collect())
    })
}

pub struct Piano {
    rate: f64,
    voices: Voices,
    sound: &'static (f64, Vec<f32>),
}

impl Module for Piano {
    const DESCRIPTOR: Descriptor =
        Descriptor::new("noot.piano.v1", "Piano").outputs(&[Port::stereo("out")]).params(&[NOOT; KNOBS]);
    const HELP: Help = Help::new(
        "The first piano of the program. It knows one sound, and plays it at the pitch of each note. Noot noot.",
        &[NOOT_HELP; KNOBS],
    );

    const LISTING: Listing = Listing::new(group::SYNTH);

    fn new() -> Self {
        Self { rate: 48_000.0, voices: Voices::default(), sound: noot() }
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.rate = sample_rate;
    }

    fn process(&mut self, p: &mut Process) {
        let frames = p.frames;
        let (left, right) = p.outputs.port(0).split_at_mut(frames);
        left.fill(0.0);
        right.fill(0.0);
        let mut from = 0;
        for e in p.events {
            let to = (e.offset as usize).min(frames);
            self.render(&mut left[from..to], &mut right[from..to]);
            match e.kind {
                NOTE_ON => self.voices.start(e, 0, self.sound.0 / self.rate * e.pitch / OWN_HZ, false),
                _ => self.voices.event(e, false),
            }
            from = to;
        }
        self.render(&mut left[from..], &mut right[from..]);
    }
}

impl Piano {
    fn render(&mut self, left: &mut [f32], right: &mut [f32]) {
        let rate = self.rate as f32;
        let shape = Shape::new(ATTACK_MS, 1.0, 1.0, RELEASE_MS, rate);
        let noot = &self.sound.1[..];
        let sound = |_| Some(Sound { left: noot, right: noot, round: (0, noot.len()), back_and_forth: false });
        self.voices.render((left, right), &shape, GAIN, false, rate, sound);
    }
}
