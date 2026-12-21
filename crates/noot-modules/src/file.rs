//! Plays a long sound file from the disk, in its place in the song. The program reads the
//! file ahead of the place that is playing and hands this module the sound of each chunk
//! (`part::FILE`). All that is done here is the volume and the place between left and right.

use noot_dsp::{approach, db_to_gain};
use noot_module_api::*;

pub const VOLUME: usize = 0;
pub const PAN: usize = 1;

pub struct LongFile {
    rate: f32,
    /// The level of each side. None until the first chunk, so that it starts at its level.
    gain: Option<[f32; 2]>,
}

impl Module for LongFile {
    const DESCRIPTOR: Descriptor = Descriptor::new("noot.file", "Long file player")
        .outputs(&[Port::stereo("out")])
        .sample_slots(1)
        .params(&[Param::new("volume", "dB", -60.0, 6.0, 0.0), Param::new("pan", "", -1.0, 1.0, 0.0)]);
    const HELP: Help = Help::new(
        "Plays a long recording straight from the disk, so that it does not have to fit in memory. Load a wav \
file into its slot. Then, in the Song tab, a double click on its lane puts the file there as a block. The block \
can be moved, made shorter from either end and copied, and the file is heard from the right place wherever the \
song is started. It is heard only while the song plays: not while a pattern plays by itself, and not from the \
note keys.",
        &[
            Str::new("How loud the file is."),
            Str::new("Where the file is between left and right: one of its two sides is turned down."),
        ],
    );
    const LISTING: Listing = Listing::new(group::SAMPLE_BASED);
    const PARTS: &'static [Part] = &[Part::file("file")];

    fn new() -> Self {
        Self { rate: 48_000.0, gain: None }
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.rate = sample_rate as f32;
    }

    fn process(&mut self, p: &mut Process) {
        let frames = p.frames;
        let (left, right) = p.outputs.port(0).split_at_mut(frames);
        let volume = db_to_gain(p.params[VOLUME]);
        let target = [volume * (1.0 - p.params[PAN]).min(1.0), volume * (1.0 + p.params[PAN]).min(1.0)];
        let glide = approach(20.0, self.rate);
        let gain = self.gain.get_or_insert(target);
        // The sound of this chunk, where the program has handed one over.
        let sound = p.samples.slot(0).filter(|sound| sound.frames == frames && sound.channels == 2);
        let silent = [0.0; 0];
        let (from_left, from_right) =
            sound.as_ref().map_or((&silent[..], &silent[..]), |s| (s.channel(0), s.channel(1)));
        for (i, (left, right)) in left.iter_mut().zip(right).enumerate() {
            gain[0] += (target[0] - gain[0]) * glide;
            gain[1] += (target[1] - gain[1]) * glide;
            *left = from_left.get(i).copied().unwrap_or(0.0) * gain[0];
            *right = from_right.get(i).copied().unwrap_or(0.0) * gain[1];
        }
    }
}
