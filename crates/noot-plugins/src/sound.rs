//! The sound of the ports of a plugin, as CLAP and VST3 have it: a pointer for each channel.

use std::ptr::null_mut;

/// The ports of one side: those that a plugin takes, or those that it fills.
pub struct Sides {
    counts: Vec<u32>,
    /// Where the first channel of each port is among the pointers.
    first: Vec<usize>,
    channels: Vec<*mut f32>,
    /// What a mono port takes, and a place for channels that nobody hears.
    spare: Vec<f32>,
    max_frames: usize,
}

impl Sides {
    /// `counts` has the number of channels of each port.
    pub fn new(counts: Vec<u32>, max_frames: u32) -> Self {
        let first = counts.iter().scan(0, |next, count| Some(std::mem::replace(next, *next + *count as usize)));
        Self {
            first: first.collect(),
            channels: vec![null_mut(); counts.iter().sum::<u32>() as usize],
            spare: vec![0.0; (counts.len() + 1) * max_frames as usize],
            max_frames: max_frames as usize,
            counts,
        }
    }

    /// The number of channels of each port, and where the pointers to them are. They stay there.
    pub fn ports(&mut self) -> impl Iterator<Item = (u32, *mut *mut f32)> {
        let channels = self.channels.as_mut_ptr();
        self.counts.iter().zip(&self.first).map(move |(count, first)| (*count, unsafe { channels.add(*first) }))
    }

    /// Each port of the module is stereo. A mono port of the plugin is handed both sides
    /// together, and further channels are silent.
    pub unsafe fn take(&mut self, sound: *const *const f32, frames: usize) {
        for (at, count) in self.counts.iter().enumerate() {
            let sound = unsafe { *sound.add(at) };
            let channels = &mut self.channels[self.first[at]..][..*count as usize];
            let spare = &mut self.spare[(at + 1) * self.max_frames..][..frames];
            match channels {
                [one] => {
                    let (left, right) = unsafe {
                        (
                            std::slice::from_raw_parts(sound, frames),
                            std::slice::from_raw_parts(sound.add(frames), frames),
                        )
                    };
                    let both = left.iter().zip(right).map(|(left, right)| (left + right) / 2.0);
                    spare.iter_mut().zip(both).for_each(|(to, both)| *to = both);
                    *one = spare.as_mut_ptr();
                }
                channels => {
                    for (side, channel) in channels.iter_mut().enumerate() {
                        *channel = match side < 2 {
                            true => unsafe { sound.add(side * frames) }.cast_mut(),
                            false => self.spare.as_mut_ptr(),
                        };
                    }
                }
            }
        }
        // A plugin may have written into the silence.
        self.spare[..frames].fill(0.0);
    }

    pub unsafe fn lead_to(&mut self, sound: *const *mut f32, frames: usize) {
        for (at, count) in self.counts.iter().enumerate() {
            let sound = unsafe { *sound.add(at) };
            for side in 0..*count as usize {
                self.channels[self.first[at] + side] = match side < 2 {
                    true => unsafe { sound.add(side * frames) },
                    false => self.spare.as_mut_ptr(),
                };
            }
        }
    }

    /// Gives the one channel of a mono port to both sides. What a plugin that has failed left
    /// there is not heard.
    pub unsafe fn give(&mut self, sound: *const *mut f32, frames: usize, failed: bool) {
        for (at, count) in self.counts.iter().enumerate() {
            let sound = unsafe { *sound.add(at) };
            if failed || *count == 0 {
                unsafe { sound.write_bytes(0, frames * 2) };
            } else if *count == 1 {
                unsafe { sound.add(frames).copy_from_nonoverlapping(sound, frames) };
            }
        }
    }
}
