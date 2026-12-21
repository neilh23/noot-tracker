//! Sound that is recorded: what a module puts out, or what comes in from the sound card. The
//! audio thread puts it in a ring, and a normal thread takes it out and keeps it.

use crate::CHANNELS;
use noot_core::Tick;
use noot_doc::Id;
use noot_module_api::RawAsked;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

/// What is recorded.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RecordFrom {
    /// What comes in from the sound card, before any module.
    SoundCard,
    /// What this module puts out. Muting the module does not mute its recording.
    Module(Id),
}

/// What the song did at one frame of a recording.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Turn {
    /// It plays on from this place: where it started, where it jumped to, and where it was
    /// when the recording started.
    Plays(Tick),
    Stops,
    /// The recording is over: it was ended, or nobody took the sound away in time.
    Ended,
}

/// A frame of a recording, counted from its first, and what the song did there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    pub frame: u64,
    pub turn: Turn,
}

/// The sound that a module holds, as it was asked for: left and right samples in turn.
#[derive(Clone, Debug, PartialEq)]
pub struct Held {
    pub module: Id,
    pub slot: usize,
    pub sound: Vec<f32>,
    /// False where the module stopped part of the way: it went, or it holds another sound
    /// now. The rest of `sound` is silence then, and it is not a sound to keep.
    pub whole: bool,
}

/// What a module is being asked for.
struct Asking {
    module: Id,
    /// Which of its sounds.
    slot: u32,
    /// How much of the sound has been handed over, and how long the first answer said it is.
    from: u32,
    length: u32,
    /// The module has stopped part of the way. The rest is made up with silence, so that the
    /// answer is as long as was said and the next question can be asked.
    short: bool,
}

/// How long the normal thread may take to come for the sound, in seconds.
const SECONDS: usize = 10;
/// How many frames a module is asked for at once.
const ROOM: usize = 4096;
/// How many of those can wait to be taken away.
const ANSWERS: usize = 16;

/// The end of the rings that the audio thread has.
pub(crate) struct Recorder {
    from: Option<RecordFrom>,
    frame: u64,
    /// Where the song was last said to be does not hold any more.
    moved: bool,
    played: bool,
    sound: rtrb::Producer<f32>,
    marks: rtrb::Producer<Mark>,
    asking: Option<Asking>,
    /// An answer was made up with silence: for `Held::whole`.
    short: Arc<AtomicBool>,
    answers: rtrb::Producer<f32>,
    /// How long the sound is that the next answers are parts of, in frames.
    lengths: rtrb::Producer<u32>,
    /// Where a module puts its answer: `ROOM` frames of the left side, then of the right.
    room: Box<[f32]>,
}

/// The end that a normal thread has.
pub(crate) struct Recorded {
    sound: rtrb::Consumer<f32>,
    marks: rtrb::Consumer<Mark>,
    answers: rtrb::Consumer<f32>,
    lengths: rtrb::Consumer<u32>,
    /// What has been asked for, in order, and how much there is to come of the first of it.
    pub asked: std::collections::VecDeque<(Id, usize)>,
    length: Option<usize>,
    held: Vec<f32>,
    short: Arc<AtomicBool>,
}

#[allow(clippy::disallowed_macros)]
pub(crate) fn recorder(rate: f64) -> (Recorder, Recorded) {
    let (sound, sound_out) = rtrb::RingBuffer::new(SECONDS * rate as usize * CHANNELS);
    let (marks, marks_out) = rtrb::RingBuffer::new(256);
    let (answers, answers_out) = rtrb::RingBuffer::new(ANSWERS * ROOM * CHANNELS);
    let (lengths, lengths_out) = rtrb::RingBuffer::new(1);
    let short = Arc::new(AtomicBool::new(false));
    let recorder = Recorder {
        from: None,
        frame: 0,
        moved: false,
        played: false,
        sound,
        marks,
        asking: None,
        short: short.clone(),
        answers,
        lengths,
        room: vec![0.0; ROOM * CHANNELS].into(),
    };
    let recorded = Recorded {
        sound: sound_out,
        marks: marks_out,
        answers: answers_out,
        lengths: lengths_out,
        asked: Default::default(),
        length: None,
        held: Vec::new(),
        short,
    };
    (recorder, recorded)
}

impl Recorder {
    pub fn record(&mut self, from: Option<RecordFrom>) {
        if self.from.is_some() {
            self.mark(Turn::Ended);
        }
        (self.from, self.frame, self.moved, self.played) = (from, 0, true, false);
    }

    fn mark(&mut self, turn: Turn) {
        let _ = self.marks.push(Mark { frame: self.frame, turn });
    }

    /// Before each chunk: where the song is, if it plays, and whether it jumped there.
    pub fn song_at(&mut self, at: Option<Tick>, moved: bool) {
        if self.from.is_none() {
            return;
        }
        match at {
            Some(at) if moved || self.moved || !self.played => self.mark(Turn::Plays(at)),
            None if self.played => self.mark(Turn::Stops),
            _ => {}
        }
        (self.moved, self.played) = (false, at.is_some());
    }

    /// The sound of this chunk from one place, if that is what is recorded. `sides` is the
    /// level of each side.
    pub fn hear(&mut self, from: RecordFrom, left: &[f32], right: &[f32], sides: [f32; 2]) {
        if self.from != Some(from) {
            return;
        }
        match self.sound.write_chunk_uninit(left.len() * CHANNELS) {
            Ok(room) => {
                room.fill_from_iter(
                    left.iter().zip(right).flat_map(|(left, right)| [*left * sides[0], *right * sides[1]]),
                );
                self.frame += left.len() as u64;
            }
            Err(_) => self.record(None),
        }
    }

    pub fn ask(&mut self, module: Id, slot: u32) {
        self.asking = Some(Asking { module, slot, from: 0, length: 0, short: false });
    }

    /// What this module is asked in this chunk.
    pub fn question(&mut self, module: Id) -> Option<RawAsked> {
        let Asking { slot, from, .. } =
            *self.asking.as_ref().filter(|asking| asking.module == module && !asking.short)?;
        if self.answers.slots() < ROOM * CHANNELS || (from == 0 && self.lengths.slots() == 0) {
            return None;
        }
        let (left, right) = self.room.split_at_mut(ROOM);
        Some(RawAsked {
            slot,
            from,
            room: ROOM as u32,
            left: left.as_mut_ptr(),
            right: right.as_mut_ptr(),
            count: 0,
            length: 0,
        })
    }

    /// What it answered.
    pub fn answer(&mut self, answer: RawAsked) {
        let Some(asking) = &mut self.asking else { return };
        if asking.from == 0 {
            asking.length = answer.length;
            let _ = self.lengths.push(answer.length);
        }
        let count = (answer.count as usize).min(ROOM);
        // A sound that is another length now, or that has no more to give before its end, is
        // not the sound that the first answer was a part of.
        if answer.length != asking.length || (count == 0 && asking.from < asking.length) {
            asking.short = true;
            self.short.store(true, Relaxed);
            return;
        }
        if let Ok(room) = self.answers.write_chunk_uninit(count * CHANNELS) {
            let (left, right) = self.room.split_at(ROOM);
            room.fill_from_iter(left[..count].iter().zip(right).flat_map(|(left, right)| [*left, *right]));
        }
        asking.from += count as u32;
        if asking.from >= asking.length {
            self.asking = None;
        }
    }

    /// Before each chunk. A module that is asked and is not there has nothing. An answer that
    /// stopped part of the way is made as long as was said, with silence.
    pub fn not_there(&mut self, there: impl Fn(Id) -> bool) {
        let Some(asking) = &mut self.asking else { return };
        if !asking.short && !there(asking.module) {
            if asking.from == 0 {
                let _ = self.lengths.push(0);
                self.asking = None;
                return;
            }
            asking.short = true;
            self.short.store(true, Relaxed);
        }
        if asking.short {
            let owed = (asking.length - asking.from) as usize;
            let count = owed.min(self.answers.slots() / CHANNELS);
            if let Ok(room) = self.answers.write_chunk_uninit(count * CHANNELS) {
                room.fill_from_iter(std::iter::repeat_n(0.0, count * CHANNELS));
            }
            asking.from += count as u32;
            if asking.from >= asking.length {
                self.asking = None;
            }
        }
    }
}

impl Recorded {
    /// Adds what was recorded since this was last asked to `sound`, left and right samples in
    /// turn, and what the song did to `marks`.
    pub fn take(&mut self, sound: &mut Vec<f32>, marks: &mut Vec<Mark>) {
        // The marks first: the sound up to each of them is there when the mark is.
        marks.extend(std::iter::from_fn(|| self.marks.pop().ok()));
        drain(&mut self.sound, sound, usize::MAX);
    }

    /// A sound that a module was asked for, once all of it is here. The next question can be
    /// asked when this has answered.
    pub fn held(&mut self) -> Option<Held> {
        let length = match self.length {
            Some(length) => length,
            None => *self.length.insert(self.lengths.pop().ok()? as usize * CHANNELS),
        };
        let wanted = length - self.held.len();
        drain(&mut self.answers, &mut self.held, wanted);
        (self.held.len() == length).then(|| {
            self.length = None;
            let (module, slot) = self.asked.pop_front().expect("only what was asked for is answered");
            let whole = !self.short.swap(false, Relaxed);
            Held { module, slot, sound: std::mem::take(&mut self.held), whole }
        })
    }
}

/// On a normal thread.
#[allow(clippy::disallowed_methods)]
fn drain(ring: &mut rtrb::Consumer<f32>, to: &mut Vec<f32>, most: usize) {
    let chunk = ring.read_chunk(ring.slots().min(most)).expect("no more than there is");
    let (first, second) = chunk.as_slices();
    to.extend_from_slice(first);
    to.extend_from_slice(second);
    chunk.commit_all();
}
