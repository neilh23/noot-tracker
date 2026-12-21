//! A long sound file is not held in memory. It is read from the disk a little ahead of the
//! place that is playing (ARCHITECTURE 4.6). A `Stream` is the part of one file that is in
//! memory. The disk reader (`disk.rs`) fills it on a thread of its own. The audio thread
//! takes sound out of it and never waits: what is not there yet is silence.
//!
//! Everything in this file is real-time code.

use crate::MAX_CHUNK;
use crate::disk::ReadAhead;
use noot_module_api::RawSample;
use std::cell::UnsafeCell;
use std::ops::Range;
use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering::{Acquire, Release};

/// How many frames of a file are in memory at once: 5.4 s at 48 kHz.
pub(crate) const KEPT: u64 = 1 << 18;
/// How many of them are behind the place that is playing, so that a short jump back, as at
/// the end of a short loop, needs nothing from the disk.
const BEHIND: u64 = KEPT / 2;
/// A place further ahead than this of what has been read is asked for. Up to this, the disk
/// reader gets there by itself.
const AHEAD: u64 = 1 << 15;
/// How many frames the sound takes to fade in after a jump, and to fade out when it stops.
pub const FADE: usize = 256;
/// A block is taken to play on without a break if the frame it asks for is this near to the
/// one that was to come next. The places are worked out from the place in the song, to the
/// nearest frame.
pub(crate) const NEAR: u64 = 8;

/// A jump and a frame as one number, so that the two are always read together. The number
/// of the jump is in the top 16 bits. It goes up by one with each jump, and round.
pub(crate) fn word(jump: u64, frame: u64) -> u64 {
    (jump & 0xffff) << 48 | frame
}

pub(crate) fn jump_of(word: u64) -> u64 {
    word >> 48
}

pub(crate) fn frame_of(word: u64) -> u64 {
    word & ((1 << 48) - 1)
}

/// The part of a long file that is in memory, at the rate of the engine and with two sides.
pub struct Stream {
    /// The two sides of each frame in turn. Frame `n` of the file is kept at `n % KEPT`.
    pub(crate) kept: Box<[UnsafeCell<f32>]>,
    /// How long the file is, in frames at the rate of the engine.
    pub frames: u64,
    /// What the audio thread last asked for: the number of the jump, and the frame to read
    /// from.
    pub(crate) asked: AtomicU64,
    /// The frames before this one are not needed any more. Only the audio thread writes it.
    pub(crate) from: AtomicU64,
    /// What the disk reader has done: the number of the jump it is answering, and the frame
    /// it has read up to.
    pub(crate) read: AtomicU64,
}

// The audio thread reads only frames the disk reader has finished with, and the disk reader
// writes only where the audio thread has said it will not read.
unsafe impl Send for Stream {}
unsafe impl Sync for Stream {}

impl Stream {
    /// Frames `from..from + left.len()`, if all of them are in memory. If they are not,
    /// nothing is copied.
    fn peek(&self, from: u64, left: &mut [f32], right: &mut [f32]) -> bool {
        let (asked, read) = (self.asked.load(Acquire), self.read.load(Acquire));
        let there = from..from + left.len() as u64;
        if jump_of(asked) != jump_of(read) || there.start < self.from.load(Acquire) || there.end > frame_of(read) {
            return false;
        }
        for ((frame, left), right) in there.zip(left).zip(right) {
            let at = (frame % KEPT) as usize * 2;
            unsafe { (*left, *right) = (*self.kept[at].get(), *self.kept[at + 1].get()) };
        }
        true
    }

    /// As `peek`, for sound that is played. The disk reader is told how far the file has got.
    /// Where the frames are not in memory, it is asked for them, unless it is on its way.
    fn take(&self, from: u64, left: &mut [f32], right: &mut [f32]) -> bool {
        if self.peek(from, left, right) {
            self.from.fetch_max((from + left.len() as u64).saturating_sub(BEHIND), Release);
            return true;
        }
        let (asked, read) = (self.asked.load(Acquire), self.read.load(Acquire));
        let answered = jump_of(asked) == jump_of(read);
        if answered && (from < self.from.load(Acquire) || from > frame_of(read) + AHEAD) {
            self.from.store(from, Release);
            self.asked.store(word(jump_of(asked) + 1, from), Release);
        } else if answered {
            // The disk reader gets there by itself. It has room to once it is told that what
            // is far behind this place is done with.
            self.from.fetch_max(from.saturating_sub(BEHIND), Release);
        }
        false
    }
}

/// What came after the place where a file last stopped. It fades out, so that the stop is
/// not heard as a click.
struct Tail {
    /// `FADE` frames of the left side and then of the right.
    sound: Box<[f32]>,
    /// How many of the frames have been played.
    faded: usize,
}

impl Tail {
    /// Takes the `count` frames that `read` gives, at the level the sound had.
    fn start(&mut self, count: usize, level: f32, read: impl FnOnce(&mut [f32], &mut [f32]) -> bool) {
        let (left, right) = self.sound.split_at_mut(FADE);
        left[count..].fill(0.0);
        right[count..].fill(0.0);
        if count > 0 && read(&mut left[..count], &mut right[..count]) {
            self.sound.iter_mut().for_each(|x| *x *= level);
            self.faded = 0;
        }
    }

    /// Adds what is left of it to the sound.
    fn add_to(&mut self, left: &mut [f32], right: &mut [f32]) {
        let (from_left, from_right) = self.sound.split_at(FADE);
        let from = from_left[self.faded..].iter().zip(&from_right[self.faded..]);
        let mut played = 0;
        for ((from_left, from_right), (left, right)) in from.zip(left.iter_mut().zip(right)) {
            let level = 1.0 - (self.faded + played) as f32 / FADE as f32;
            *left += from_left * level;
            *right += from_right * level;
            played += 1;
        }
        self.faded += played;
    }
}

/// What the audio thread keeps for a module that plays a long file: where in the file it is,
/// and the sound it hands the module in each chunk.
pub(crate) struct Player {
    /// The file it last played, to see when the module has been given another.
    file: *const Stream,
    /// The frame of the file that comes next, while it plays on without a break.
    next: Option<u64>,
    /// The last frame of sound came out of the file, so there is something to fade out.
    sounding: bool,
    /// How many frames it has played since it started or jumped. It fades in over the first
    /// `FADE`.
    since: usize,
    tail: Tail,
    /// The sound of the chunk: the left side, then the right.
    chunk: Box<[f32]>,
    /// What the module is handed in the place of its samples: `chunk` in the first slot.
    pub(crate) given: Box<[RawSample]>,
}

impl Player {
    #[allow(clippy::disallowed_macros)]
    pub(crate) fn new(sample_slots: usize) -> Self {
        Self {
            file: std::ptr::null(),
            next: None,
            sounding: false,
            since: 0,
            tail: Tail { sound: vec![0.0; 2 * FADE].into(), faded: FADE },
            chunk: vec![0.0; 2 * MAX_CHUNK].into(),
            given: vec![RawSample::EMPTY; sample_slots.max(1)].into(),
        }
    }

    /// Makes the sound of one chunk of `frames`. `runs` are the stretches of the chunk in
    /// which a block plays the file, in order: the frames of the chunk, and the frame of the
    /// file that the first of them is. That is below 0 where the file has yet to start.
    /// A file that is no more than `near` frames from where it should be plays on and does not
    /// jump. `wait` is for where no sound card runs: there, what is not in memory is read on the
    /// spot, so that nothing is ever missing from a render.
    pub(crate) fn play(
        &mut self,
        stream: Option<&Stream>,
        runs: impl Iterator<Item = (Range<usize>, i64)>,
        frames: usize,
        rate: f64,
        near: u64,
        wait: Option<&ReadAhead>,
    ) {
        let Self { file, next, sounding, since, tail, chunk, given } = self;
        given[0] = RawSample { data: chunk.as_ptr(), frames: frames as u32, channels: 2, rate };
        let (left, right) = chunk.split_at_mut(MAX_CHUNK);
        let (left, right) = (&mut left[..frames], &mut right[..frames]);
        left.fill(0.0);
        right.fill(0.0);
        // Another file: nothing of the last one plays on or fades out.
        let now = stream.map_or(std::ptr::null(), |stream| stream as *const Stream);
        if now != *file {
            (*file, *next, *sounding, tail.faded) = (now, None, false, FADE);
        }
        tail.add_to(left, right);
        let Some(stream) = stream else { return };
        let read = |from: u64, left: &mut [f32], right: &mut [f32], played: bool| {
            let get = |left: &mut [f32], right: &mut [f32]| match played {
                true => stream.take(from, left, right),
                false => stream.peek(from, left, right),
            };
            let mut there = get(left, right);
            while let Some(disk) = wait.filter(|_| !there) {
                // The thread of the disk reader may have read it in the meantime, so it is
                // looked for once more even where there was nothing left to read.
                let read = disk.fill();
                there = get(left, right);
                if !read {
                    break;
                }
            }
            there
        };
        // What is playing stops, and what came next in the file is kept to fade out. True
        // if there is something new to fade out.
        let halt = |next: &mut Option<u64>, sounding: &mut bool, since: usize, tail: &mut Tail| {
            let stopped = next.take().filter(|_| std::mem::take(sounding));
            if let Some(from) = stopped {
                let count = FADE.min(stream.frames.saturating_sub(from) as usize);
                let level = (since as f32 / FADE as f32).min(1.0);
                tail.start(count, level, |left, right| read(from, left, right, false));
            }
            stopped.is_some()
        };
        let mut done = 0usize;
        for (run, first) in runs {
            // Not before the block ahead of it has ended, and not before the file starts.
            let late = done.saturating_sub(run.start) as i64;
            let early = (-(first + late)).clamp(0, run.len() as i64);
            let (from, first) = (run.start + (late + early) as usize, first + late + early);
            if from >= run.end || first < 0 {
                continue;
            }
            let first = first as u64;
            // It plays on if this is the frame that was to come next. If not, it jumps.
            let on = next.filter(|next| from == done && next.abs_diff(first) <= near);
            if on.is_none() {
                if halt(next, sounding, *since, tail) {
                    tail.add_to(&mut left[done..], &mut right[done..]);
                }
                // The start of the file is played as it is. Any other place fades in.
                *since = if first == 0 { FADE } else { 0 };
            }
            let at = on.unwrap_or(first);
            let count = (run.end - from).min(stream.frames.saturating_sub(at) as usize);
            // It is added to what is there: the sound that fades out may be under it.
            let mut sound = [[0.0; MAX_CHUNK]; 2];
            let [from_left, from_right] = &mut sound;
            let there = count > 0 && read(at, &mut from_left[..count], &mut from_right[..count], true);
            let into = left[from..].iter_mut().zip(right[from..].iter_mut());
            for ((left, right), (from_left, from_right)) in
                into.zip(from_left.iter().zip(from_right.iter())).take(count)
            {
                if there {
                    let level = (*since as f32 / FADE as f32).min(1.0);
                    (*left, *right) = (*left + from_left * level, *right + from_right * level);
                    *since = (*since + 1).min(FADE);
                }
            }
            // Where the disk reader has not caught up it is silent, and then it fades in.
            if !there {
                *since = 0;
            }
            // The file moves on with the song, heard or not.
            *next = Some(at + (run.end - from) as u64);
            *sounding = there && count == run.end - from;
            done = run.end;
        }
        // No block plays the rest of the chunk.
        if done < frames && halt(next, sounding, *since, tail) {
            tail.add_to(&mut left[done..], &mut right[done..]);
        }
    }
}
