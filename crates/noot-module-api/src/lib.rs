//! The module interface. Everything `#[repr(C)]` here is the fixed ABI between the program
//! and a module. `Module` and `export!` are the safe layer a module author writes against.

use std::ffi::c_void;
use std::marker::PhantomData;
use std::panic::{AssertUnwindSafe, catch_unwind};

pub mod host;

/// A module is refused unless its major version is this one. Minor versions only add.
pub const ABI_MAJOR: u32 = 0;
pub const ABI_MINOR: u32 = 41;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Str {
    ptr: *const u8,
    len: usize,
}

unsafe impl Sync for Str {}
unsafe impl Send for Str {}

impl Str {
    pub const fn new(s: &'static str) -> Self {
        Self { ptr: s.as_ptr(), len: s.len() }
    }

    pub fn as_str(&self) -> &'static str {
        std::str::from_utf8(unsafe { raw_slice(self.ptr, self.len) }).unwrap_or_default()
    }
}

#[repr(C)]
pub struct Slice<T: 'static> {
    ptr: *const T,
    len: usize,
}

unsafe impl<T: Sync> Sync for Slice<T> {}
unsafe impl<T: Sync> Send for Slice<T> {}

impl<T> Slice<T> {
    pub const fn new(s: &'static [T]) -> Self {
        Self { ptr: s.as_ptr(), len: s.len() }
    }

    pub fn as_slice(&self) -> &'static [T] {
        unsafe { raw_slice(self.ptr, self.len) }
    }
}

unsafe fn raw_slice<'a, T>(ptr: *const T, len: usize) -> &'a [T] {
    if len == 0 { &[] } else { unsafe { std::slice::from_raw_parts(ptr, len) } }
}

/// An audio port. Its buffer holds `channels` runs of `frames` samples, one channel after another.
#[repr(C)]
pub struct Port {
    pub name: Str,
    pub channels: u32,
}

impl Port {
    pub const fn stereo(name: &'static str) -> Self {
        Self { name: Str::new(name), channels: 2 }
    }
}

pub const LINEAR: u32 = 0;
pub const EXPONENTIAL: u32 = 1;

#[repr(C)]
pub struct Param {
    pub name: Str,
    pub unit: Str,
    pub min: f32,
    pub max: f32,
    pub default: f32,
    /// How a knob travels from `min` to `max`: `LINEAR` or `EXPONENTIAL`.
    pub curve: u32,
    /// Not empty for a switch: the name of each position. The value is the position, from 0.
    pub labels: Slice<Str>,
}

impl Param {
    /// A knob.
    pub const fn new(name: &'static str, unit: &'static str, min: f32, max: f32, default: f32) -> Self {
        Self { name: Str::new(name), unit: Str::new(unit), min, max, default, curve: LINEAR, labels: Slice::new(&[]) }
    }

    /// The knob covers equal ratios in equal turns, as suits a frequency or a time.
    pub const fn exponential(mut self) -> Self {
        self.curve = EXPONENTIAL;
        self
    }

    /// A switch with a named position for each label.
    pub const fn switch(name: &'static str, labels: &'static [Str], default: usize) -> Self {
        let max = (labels.len() - 1) as f32;
        Self { labels: Slice::new(labels), ..Self::new(name, "", 0.0, max, default as f32) }
    }
}

/// Where a knob stands for a value, from 0 to 1.
pub fn to_knob(param: &Param, value: f32) -> f32 {
    let at = match param.curve {
        EXPONENTIAL => (value / param.min).ln() / (param.max / param.min).ln(),
        _ => (value - param.min) / (param.max - param.min),
    };
    at.clamp(0.0, 1.0)
}

/// The value a knob gives when it stands at `at`, from 0 to 1.
pub fn from_knob(param: &Param, at: f32) -> f32 {
    let at = at.clamp(0.0, 1.0);
    match param.curve {
        EXPONENTIAL => param.min * (param.max / param.min).powf(at),
        _ => param.min + (param.max - param.min) * at,
    }
}

#[repr(C)]
pub struct Descriptor {
    pub id: Str,
    pub name: Str,
    pub inputs: Slice<Port>,
    pub outputs: Slice<Port>,
    pub params: Slice<Param>,
    /// How many samples the module can be given to play.
    pub sample_slots: u32,
}

impl Descriptor {
    /// A module with no ports, parameters or sample slots yet.
    pub const fn new(id: &'static str, name: &'static str) -> Self {
        let none = Slice::new(&[]);
        Self {
            id: Str::new(id),
            name: Str::new(name),
            inputs: none,
            outputs: Slice::new(&[]),
            params: Slice::new(&[]),
            sample_slots: 0,
        }
    }

    pub const fn inputs(mut self, ports: &'static [Port]) -> Self {
        self.inputs = Slice::new(ports);
        self
    }

    pub const fn outputs(mut self, ports: &'static [Port]) -> Self {
        self.outputs = Slice::new(ports);
        self
    }

    pub const fn params(mut self, params: &'static [Param]) -> Self {
        self.params = Slice::new(params);
        self
    }

    pub const fn sample_slots(mut self, slots: u32) -> Self {
        self.sample_slots = slots;
        self
    }
}

pub const NOTE_ON: u32 = 1;
/// The note is let go. The module decides how it dies away.
pub const NOTE_OFF: u32 = 2;
/// The note stops at once.
pub const NOTE_CUT: u32 = 3;
/// Every note is let go, whatever its number.
pub const ALL_NOTES_OFF: u32 = 4;
/// A sounding note takes a new `velocity`.
pub const NOTE_VOLUME: u32 = 5;
/// A sounding note moves between left and right. Where to is in `velocity`: -1 is the left,
/// 0 the middle and 1 the right. A new note starts in the middle. Since 0.4.
pub const NOTE_PAN: u32 = 6;
/// The song has started to play, or has jumped: this chunk starts at a new place. `pitch` is
/// the place, in beats from the start of the song, and `velocity` the tempo there, in beats
/// a minute. A module that keeps time with the song sets itself by it. Since 0.6.
pub const SONG_AT: u32 = 7;
/// The song plays on at another tempo from here. The numbers are as in `SONG_AT`. A module
/// that counts in beats goes by it. Since 0.19.
pub const TEMPO_AT: u32 = 11;
/// An effect command of the pattern, for the note that starts at the same frame: it comes
/// just before that note. The letter of the command is in `step`, and its value, 0 to 255,
/// in `velocity`. A module acts on the commands it knows and lets the others go by. Since 0.7.
pub const NOTE_EFFECT: u32 = 8;
/// Which text slot the note on that follows it sings: its number, from 0, is in `step`. A
/// module with text slots is sent one just before each note on that is from a pattern or
/// is played by hand. Since 0.13. Since 0.14, `velocity` says how the slot is sung: 1 where
/// each note sings one syllable of it, and 0 where a note sings the line.
pub const NOTE_SLOT: u32 = 9;
/// A pattern that plays the module is at its top: what is in its first row comes next. A
/// module that keeps a place from note to note, as in the words it sings, goes back to the
/// start. It is sent to a module with text slots. Since 0.14.
pub const PATTERN_TOP: u32 = 10;
/// A pattern plays the module from here. `pitch` is how many beats ago the pattern started, or
/// would have if its block had not been cut short at the front, `velocity` is how many beats
/// long the pattern is, and `note` is the number of the first of its tracks that plays the
/// module. A module that plays a recording along with its pattern (`part::VOICE`) is sent one
/// in each chunk for as long as a pattern plays it, and none while none does. Since 0.22.
/// `step` is 1 where the pattern starts to play the module, at its top or part of the way in:
/// a new block of the song, or a jump of the song. In all other chunks it is 0. Since 0.23.
pub const PATTERN_AT: u32 = 12;
/// An effect command in a row of the pattern that starts no note. The numbers are as in
/// `NOTE_EFFECT`, and `pitch` is how many beats ago its row was: 0 as it is met. Where a pattern
/// starts part of the way in, a module that plays a recording along with it is sent the last
/// command before that place which takes the recording somewhere else (`voice::BAR` and
/// `voice::PLACE`). Since 0.23.
pub const ROW_EFFECT: u32 = 13;

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Event {
    /// Frame inside the chunk.
    pub offset: u32,
    pub kind: u32,
    /// Pairs a note off with its note on.
    pub note: u32,
    pub step: i32,
    /// In Hz, already worked out from the step by the project tuning.
    pub pitch: f64,
    pub velocity: f32,
}

/// A sample for a module to play: `channels` runs of `frames` samples, one channel after
/// another. An empty slot has no frames.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct RawSample {
    pub data: *const f32,
    pub frames: u32,
    pub channels: u32,
    pub rate: f64,
}

impl RawSample {
    pub const EMPTY: Self = Self { data: std::ptr::null(), frames: 0, channels: 0, rate: 0.0 };
}

/// Where a sample goes round when a module loops it: from the frame `start` up to, not
/// including, the frame `end`. With `end` at 0 the sample has no loop of its own. Since
/// 0.41, a loop that goes back and forth has its two ends in the other order: `start` is
/// where it ends. A module from before sees no loop of its own in that.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RawLoop {
    pub start: u32,
    pub end: u32,
}

/// Where the sample in a slot is cut into slices: the frame at which each slice after the
/// first starts, in order. Since 0.7.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct RawSlices {
    pub starts: *const u32,
    pub count: u32,
}

impl RawSlices {
    pub const NONE: Self = Self { starts: std::ptr::null(), count: 0 };
}

/// The zones of the sample in a slot: `count` zones of `zone::FIELDS` numbers each, one zone
/// after another. Since 0.10.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct RawZones {
    pub numbers: *const f64,
    pub count: u32,
}

impl RawZones {
    pub const NONE: Self = Self { numbers: std::ptr::null(), count: 0 };
}

/// A sample can hold many recorded sounds, one after another: the instrument of a SoundFont
/// file is one. Its zones say which part of the sample plays for which notes, and how. A
/// zone is `FIELDS` numbers, and these are the places of the numbers in it. Since 0.10.
pub mod zone {
    pub const FIELDS: usize = 46;
    /// The lowest and the highest note the zone plays for, and the lowest and the highest
    /// velocity, each from 0 to 127.
    pub const KEY_LOW: usize = 0;
    pub const KEY_HIGH: usize = 1;
    pub const VELOCITY_LOW: usize = 2;
    pub const VELOCITY_HIGH: usize = 3;
    /// The part of the sample it plays: from this frame up to, not including, that one.
    pub const START: usize = 4;
    pub const END: usize = 5;
    /// The part that goes round, and whether it does: `PLAYS_ONCE`, `LOOPS` or
    /// `LOOPS_WHILE_HELD`.
    pub const LOOP_START: usize = 6;
    pub const LOOP_END: usize = 7;
    pub const LOOP: usize = 8;
    pub const PLAYS_ONCE: f64 = 0.0;
    pub const LOOPS: f64 = 1.0;
    /// It goes round until the key is let go, and then plays on to its end.
    pub const LOOPS_WHILE_HELD: f64 = 3.0;
    /// How many frames a second the sound was recorded at.
    pub const RATE: usize = 9;
    /// The note at which it plays as it was recorded, and how far it is tuned away from
    /// that, in cents.
    pub const ROOT: usize = 10;
    pub const TUNE: usize = 11;
    /// How far the pitch moves from one note to the next, in cents: 100, unless the sound
    /// keeps its pitch or is tuned in another way.
    pub const SCALE: usize = 12;
    /// The note and the velocity it always plays as, whatever the key: -1 for none.
    pub const FIXED_KEY: usize = 13;
    pub const FIXED_VELOCITY: usize = 14;
    /// How loud it is, as a gain, and where it is between the left (-1) and the right (1).
    pub const GAIN: usize = 15;
    pub const PAN: usize = 16;
    /// A note of a zone with a class other than 0 cuts off the notes of the zones with the
    /// same class: an open hi-hat that a closed one stops.
    pub const EXCLUSIVE: usize = 17;
    /// Where the two envelopes start: of the volume, and the one that sweeps the pitch and
    /// the filter. Each is the eight numbers from `DELAY` to `KEY_TO_DECAY`.
    pub const VOLUME: usize = 18;
    pub const SWEEP: usize = 26;
    /// The places inside an envelope. The times are in seconds. The decay and the release
    /// are the time to fall all the way: 100 dB for the volume. The level it is held at is
    /// from 0 to 1: for the volume, a gain.
    pub const DELAY: usize = 0;
    pub const ATTACK: usize = 1;
    pub const HOLD: usize = 2;
    pub const DECAY: usize = 3;
    pub const SUSTAIN: usize = 4;
    pub const RELEASE: usize = 5;
    /// How much shorter the hold and the decay are for each note above note 60, and longer
    /// for each note below it, in cents: 1200 is half as long.
    pub const KEY_TO_HOLD: usize = 6;
    pub const KEY_TO_DECAY: usize = 7;
    /// How far the sweep at its top moves the pitch and the cutoff of the filter, in cents.
    pub const SWEEP_TO_PITCH: usize = 34;
    pub const SWEEP_TO_CUTOFF: usize = 35;
    /// The low-pass filter: its cutoff in cents above 8.176 Hz, where 13500 is open, and
    /// how far it lifts the sound at the cutoff, in dB.
    pub const CUTOFF: usize = 36;
    pub const RESONANCE: usize = 37;
    /// The vibrato: how long before it starts, in seconds, how fast it is, in Hz, and how
    /// far it moves the pitch, in cents.
    pub const VIBRATO_DELAY: usize = 38;
    pub const VIBRATO_RATE: usize = 39;
    pub const VIBRATO_TO_PITCH: usize = 40;
    /// A second slow wave, which moves the pitch and the cutoff, in cents, and the volume,
    /// in dB.
    pub const LFO_DELAY: usize = 41;
    pub const LFO_RATE: usize = 42;
    pub const LFO_TO_PITCH: usize = 43;
    pub const LFO_TO_CUTOFF: usize = 44;
    pub const LFO_TO_VOLUME: usize = 45;
}

/// One chunk of work. The pointer arrays hold one entry per port, parameter or sample slot of
/// the descriptor.
#[repr(C)]
pub struct RawProcess {
    pub frames: u32,
    pub n_events: u32,
    pub inputs: *const *const f32,
    pub outputs: *const *mut f32,
    /// Sorted by offset.
    pub events: *const Event,
    /// One value per parameter, held for the chunk.
    pub params: *const f32,
    /// What is in each slot now. It can change from one chunk to the next, so a module keeps
    /// the number of a slot, never a pointer into it.
    pub samples: *const RawSample,
    /// The loop of the sample in each slot, or null for none. Since 0.4.
    pub loops: *const RawLoop,
    /// The slices of the sample in each slot, or null for none. Since 0.7.
    pub slices: *const RawSlices,
    /// One value for each meter among the parts of the module, in their order, for the module
    /// to write: what it reads now. Null from a program that shows no meters. Since 0.9.
    /// Since 0.16 a table part has a value here too, in its place among the meters.
    pub meters: *mut f32,
    /// The zones of the sample in each slot, or null for none. Since 0.10.
    pub zones: *const RawZones,
    /// Where a module that changes notes puts the notes it sends out, or null from a program
    /// that takes none from this module. Since 0.11.
    pub sent: *mut RawNotes,
    /// What the program read from the text in each text slot of the module, or null from a
    /// program that reads none. Since 0.13.
    pub text: *const RawSung,
    /// What comes in from the sound card, `frames` of the left side and then of the right, or
    /// null from a program that hears nothing. Since 0.20.
    pub sound_in: *const f32,
    /// How many frames ago the sound at the first input was played, if it came in from the
    /// sound card: what a module that records takes off, so that it lands on the beat it was
    /// played to. 0 for any other sound. Since 0.20.
    pub late: u32,
    /// Where the program asks for what the module has recorded, or null. Since 0.20.
    pub asked: *mut RawAsked,
    /// Where the song is at the first frame of this chunk, or null from a program that does
    /// not say. Since 0.20.
    pub song: *const Song,
    /// What was found in the recording in the first sample slot, for a module with a voice part
    /// (`part::VOICE`), or null. Since 0.22.
    pub voice: *const RawVoice,
    /// The notes of the key of the song, or null from a program that does not say. Since 0.22.
    pub scale: *const Scale,
    /// The pieces of the voice bank in the first sample slot, for a module with a bank part
    /// (`part::BANK`), or null. Since 0.27.
    pub pieces: *const RawPieces,
    /// For a module whose sound goes out to other modules and comes back to it, as the sound
    /// of an effects loop does: how many frames what comes back is behind what it was made
    /// from, above the latency of the module itself. It is more than 0 where a module on the
    /// way is late. The module holds its own sound back by as much, so that the two are in
    /// step. 0 for any other module. Since 0.34.
    pub behind: u32,
    /// Which inputs of the module a link leads to: bit 0 is its first input. A module with
    /// an input that takes the place of a sound when it is linked, as the dry return of the
    /// effects loop does, reads it here. 0 from a program that does not say. Since 0.37.
    pub linked: u32,
}

/// The pieces of a voice bank. Since 0.27.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct RawPieces {
    /// `count` pieces of `piece::FIELDS` numbers each.
    pub numbers: *const f64,
    pub count: u32,
    /// The frame of each turn of the wave in the sample, in order, wherever there is a pitch.
    pub marks: *const f64,
    pub n_marks: u32,
    /// The number of the piece that is a breath in, or `piece::NONE` for a bank with none.
    pub breath: u32,
}

/// A voice bank is short recordings of one singer, cut into pieces: a consonant with the
/// vowel after it, the join from one vowel to the next, and so on. A piece is `FIELDS`
/// numbers, and these are the places of the numbers in it. The frames are frames of the
/// sample in the first slot. Since 0.27.
///
/// The notes of a line that is read for a bank name pieces in place of sounds: the numbers
/// from `sung::FIRST` are the numbers of pieces, in the order they are sung, and
/// `sung::VOWEL` says which of them is held for the length of the note.
pub mod piece {
    /// In the place of the number of a piece: no piece.
    pub const NONE: u32 = u32::MAX;
    pub const FIELDS: usize = 8;
    /// The part of the sample that is the piece: from this frame up to, not including, that
    /// one.
    pub const START: usize = 0;
    pub const END: usize = 1;
    /// Up to this frame it is sung as it was recorded. From here to its end it is one held
    /// sound, which can be made as long as a note needs.
    pub const HELD_FROM: usize = 2;
    /// The frame that lands on the start of the note. What is before it is sung ahead of
    /// the note.
    pub const ON_THE_NOTE: usize = 3;
    /// How many frames of its start are faded into what is sung before it.
    pub const FADE: usize = 4;
    /// The lowest and the highest note it is sung for, where 60 is C4.
    pub const KEY_LOW: usize = 5;
    pub const KEY_HIGH: usize = 6;
    /// How many of the pieces after it are the same piece, recorded for other notes.
    pub const MORE: usize = 7;
}

/// The notes that a voice is put right to. Since 0.22.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scale {
    /// The key that is in force: bit 0 is set if C is in it, bit 1 for C#, and so on. All
    /// twelve are set where the song has no key.
    pub notes: u32,
    /// The pitch of step 69, the A above middle C, in Hz.
    pub a: f64,
}

/// What the program found in a recording of one voice. Since 0.22.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct RawVoice {
    /// How many frames of the recording there are to a hop, and how many hops.
    pub hop: f64,
    pub hops: u32,
    /// Three runs of `hops` numbers, in semitones. The first is the pitch, where 69 is 440 Hz
    /// and 0 is no pitch. The others are how far that is from the pitch of its note because the
    /// voice drifts, and because it slides in or out.
    pub lines: *const f32,
    /// The frame of each turn of the wave, in order, wherever there is a pitch.
    pub marks: *const f64,
    pub n_marks: u32,
    /// The notes, in order: `voice::FIELDS` numbers for each.
    pub notes: *const f64,
    pub n_notes: u32,
    /// Where the ends of the notes are heard: pairs of a hop where it is heard, and the hop of
    /// the recording that is heard there. Both go up. They differ where the user has moved the
    /// end of a note, and what is between two of them is sung faster or slower.
    pub ends: *const [f64; 2],
    pub n_ends: u32,
}

/// The numbers of a note of a recording. Since 0.22.
pub mod voice {
    pub const FIELDS: usize = 7;
    /// The hops it starts and ends at.
    pub const START: usize = 0;
    pub const END: usize = 1;
    /// The pitch it was sung at, as in the lines of `RawVoice`.
    pub const PITCH: usize = 2;
    /// The pitch it was put on by hand, or one of the two below.
    pub const PUT_ON: usize = 3;
    /// How much is kept of its vibrato, its drift and its slides, from 0 to 1, or below 0 for
    /// as much as the settings of the module say.
    pub const VIBRATO: usize = 4;
    pub const DRIFT: usize = 5;
    pub const SLIDES: usize = 6;
    /// The effect commands that take the recording somewhere else: to a bar of it, and to a
    /// place that is marked in it, which is the start of a slice. The first of each is 1.
    /// Since 0.23.
    pub const BAR: char = super::effect::OFFSET;
    pub const PLACE: char = 'P';

    /// The frame that a place of a recording is at, if there is a place with that number. These
    /// are the slices of the recording: see `RawSlices`.
    pub fn place(slices: &[u32], number: usize) -> Option<u32> {
        if number <= 1 { Some(0) } else { slices.get(number - 2).copied() }
    }

    /// The other way round to `between`: the hop where a hop of the recording is heard.
    pub fn heard(ends: &[[f64; 2]], sung: f64) -> f64 {
        let next = ends.partition_point(|end| end[1] <= sung);
        match (ends[..next].last(), ends.get(next)) {
            (Some(a), Some(b)) => a[0] + (sung - a[1]) * (b[0] - a[0]) / (b[1] - a[1]),
            (Some(last), None) => last[0] + sung - last[1],
            _ => sung,
        }
    }

    /// The hop of the recording that is heard at a hop: see `RawVoice::ends`. With it is how
    /// many hops of the recording go by in one from there on.
    pub fn between(ends: &[[f64; 2]], heard: f64) -> (f64, f64) {
        let next = ends.partition_point(|end| end[0] <= heard);
        match (ends[..next].last(), ends.get(next)) {
            (Some(a), Some(b)) => {
                let faster = (b[1] - a[1]) / (b[0] - a[0]);
                (a[1] + (heard - a[0]) * faster, faster)
            }
            (Some(last), None) => (last[1] + heard - last[0], 1.0),
            _ => (heard, 1.0),
        }
    }

    /// Nobody put it on a pitch.
    pub const AS_FOUND: f64 = -1.0;
    /// It is not to be heard.
    pub const SILENCED: f64 = -2.0;
}

/// Where the song is. A module that does things on the beat or on the bar goes by it. Since
/// 0.20.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Song {
    /// In beats a minute. The song may not be playing.
    pub tempo: f64,
    /// How far the song has got, in beats from its start.
    pub beat: f64,
    /// Where the bar it is in started, and how long that bar is, in beats.
    pub bar: f64,
    pub bar_length: f64,
    /// 1 while it plays, and 0 while it is stopped.
    pub playing: u32,
}

/// The program asks a module that records for what it holds, a part of it in each chunk.
/// Since 0.20.
#[repr(C)]
pub struct RawAsked {
    /// Which of the sounds it holds, counted from 0.
    pub slot: u32,
    /// The first frame that is wanted, and how many there is room for at `left` and `right`.
    pub from: u32,
    pub room: u32,
    pub left: *mut f32,
    pub right: *mut f32,
    /// The module writes here how many frames it put there, and how long the whole sound is:
    /// 0 for one that is not there.
    pub count: u32,
    pub length: u32,
}

/// The notes a module sends out in a chunk, for the modules its note links lead to. A
/// module that is listed as a note effect (`group::NOTES`) is given room for them: what it
/// sends goes along its note links, and what it is played does not. Since 0.11.
#[repr(C)]
pub struct RawNotes {
    /// Room for `room` events, for the module to write, in the order of their frames.
    pub events: *mut Event,
    pub room: u32,
    /// How many it wrote.
    pub count: u32,
}

/// What the program read from the line of text in a slot: the notes to sing, one after
/// another. Since 0.13.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct RawSung {
    /// `count` notes of `sung::FIELDS` numbers each.
    pub numbers: *const f64,
    pub count: u32,
    /// How many of them are sung before the key is let go. The rest are sung after it.
    pub before: u32,
}

impl RawSung {
    pub const NONE: Self = Self { numbers: std::ptr::null(), count: 0, before: 0 };
}

/// A line of text is read as notes to sing. A note is `FIELDS` numbers, and these are the
/// places of the numbers in it. Since 0.13.
pub mod sung {
    /// The sounds of speech, by the names they are shown and typed with. A sound is its
    /// place in this list. The first `VOWELS` of them are the vowels.
    pub const NAMES: [&str; 39] = [
        "ee", "i", "e", "a", "ah", "aw", "uu", "oo", "uh", "er", "ay", "eye", "oy", "ow", "oh", "p", "b", "t", "d",
        "k", "g", "f", "v", "th", "dh", "s", "z", "sh", "zh", "h", "ch", "j", "m", "n", "ng", "l", "r", "w", "y",
    ];
    pub const VOWELS: usize = 15;

    pub const FIELDS: usize = 13;
    /// How long the note lasts, in steps: `HELD` for one that lasts until the key is let go.
    pub const STEPS: usize = 0;
    pub const HELD: f64 = -1.0;
    /// The pitch it starts at and the pitch it ends at, as the numbers of notes, where 60
    /// is C4: `AT_THE_ROOT` for a note that was written with no pitch.
    pub const FROM: usize = 1;
    pub const TO: usize = 2;
    pub const AT_THE_ROOT: f64 = -1.0;
    /// How many sounds it has, at most `MOST`: none for a silence. `BREATH` for a silence in
    /// which the singer takes a breath, since 0.26: a module that knows no breaths reads it
    /// as a silence.
    pub const SOUNDS: usize = 3;
    pub const BREATH: f64 = -1.0;
    /// Which of its sounds is held for the length: the vowel of the syllable.
    pub const VOWEL: usize = 4;
    /// Its first sound. The others follow it.
    pub const FIRST: usize = 5;
    pub const MOST: usize = 8;

    /// The effect command that gives the notes of a track another slot, from its row to the
    /// end of the pattern: the number of the slot, from 1, or 0 for the slot that the track
    /// has. The host keeps count of it and says the slot of each note with `NOTE_SLOT`. Since 0.24.
    pub const WORDS: char = 'W';
}

/// What a module's help page says. Since 0.5.
#[repr(C)]
pub struct Help {
    /// What the module is for, in a sentence or two.
    pub about: Str,
    /// What each parameter does, in the order the descriptor lists them. A parameter that
    /// has no line here has nothing said about it.
    pub params: Slice<Str>,
}

impl Help {
    /// A module that says nothing about itself.
    pub const NONE: Help = Help { about: Str::new(""), params: Slice::new(&[]) };

    pub const fn new(about: &'static str, params: &'static [Str]) -> Self {
        Self { about: Str::new(about), params: Slice::new(params) }
    }
}

/// The groups that modules are listed in. Since 0.8.
pub mod group {
    /// Not said: the program goes by the ports of the module.
    pub const UNSAID: u32 = 0;
    /// A source that is neither a synth nor based on samples: it is listed as "Other Input".
    pub const SOURCE: u32 = 1;
    pub const DYNAMICS: u32 = 2;
    pub const EQ_AND_FILTER: u32 = 3;
    pub const DELAY_AND_REVERB: u32 = 4;
    pub const DRIVE: u32 = 5;
    pub const MODULATION: u32 = 6;
    /// Effects that change notes, not sound.
    pub const NOTES: u32 = 7;
    pub const UTILITY: u32 = 8;
    pub const MODULATOR: u32 = 9;
    pub const OUTPUT: u32 = 10;
    /// A modulator that is played notes, such as an envelope that each note starts. It is
    /// listed with the modulators, the note keys play it, and a pattern of its own has notes
    /// in it, where that of any other modulator has lines. Since 0.18.
    pub const NOTE_MODULATOR: u32 = 11;
    /// Effects to play with on stage: they take the sound apart while they are switched on.
    /// Since 0.19.
    pub const LIVE: u32 = 12;
    /// Sources that sing, or that change a recording of a voice. The note keys play them.
    /// Since 0.24.
    pub const VOICE: u32 = 13;
    /// Sources that work their sound out. Since 0.28.
    pub const SYNTH: u32 = 14;
    /// Sources that play samples that they load. Since 0.28.
    pub const SAMPLE_BASED: u32 = 15;
    /// Sources that are drums, worked out or recorded. Since 0.38.
    pub const DRUMS: u32 = 16;
    /// Modules that pass their sound on as it came in, and draw it. Since 0.39.
    pub const VISUALIZER: u32 = 17;
}

/// An effect command of the pattern that a module acts on when it is sent as `NOTE_EFFECT`.
/// Since 0.8.
#[repr(C)]
pub struct Effect {
    /// The letter that is typed for it.
    pub letter: u32,
    pub name: Str,
    /// What the effect does, and what its number means.
    pub about: Str,
}

impl Effect {
    pub const fn new(letter: char, name: &'static str, about: &'static str) -> Self {
        Self { letter: letter as u32, name: Str::new(name), about: Str::new(about) }
    }
}

/// How a module is listed: the group it is in, and the effects of a note that it understands.
/// Since 0.8.
#[repr(C)]
pub struct Listing {
    /// One of the numbers of `group`.
    pub group: u32,
    pub effects: Slice<Effect>,
    /// 1 for a module that has no use for patterns: the pattern editor lists it, and the
    /// song editor gives it a lane, only once it has one. 0 for any other. Since 0.40: a
    /// listing from a module file made before that ends at `effects`.
    pub no_patterns: u32,
}

impl Listing {
    /// A module that says nothing of where it belongs and understands no effects.
    pub const NONE: Listing = Listing::new(group::UNSAID);

    pub const fn new(group: u32) -> Self {
        Self { group, effects: Slice::new(&[]), no_patterns: 0 }
    }

    /// The module has no use for patterns: a visualizer, whose settings change a picture
    /// and never the sound.
    pub const fn no_patterns(mut self) -> Self {
        self.no_patterns = 1;
        self
    }

    pub const fn effects(mut self, effects: &'static [Effect]) -> Self {
        self.effects = Slice::new(effects);
        self
    }
}

/// The effect commands, written down once: the ones that the program acts on itself, and
/// the ones that more than one module has. A letter means the same thing wherever it works.
/// A module lists the shared ones it understands with `shared`, and adds its own with
/// `Effect::new`. A module file made for 0.31 or later is refused if `check` finds something
/// wrong with what it lists. Since 0.31.
pub mod effect {
    use super::Effect;

    /// The row is played this many 256ths of a row late: a note, a note off or a cut.
    pub const DELAY: char = 'Q';
    /// The note is cut this many 256ths of a row after its row starts.
    pub const CUT: char = 'C';
    /// The note is played again and again through its row: see `retrigger`.
    pub const RETRIGGER: char = 'S';
    /// The note is put between left and right: 00 is left, 80 the middle and FF right.
    pub const PAN: char = 'X';

    /// What the program does itself, for the notes of every module. No module is sent these,
    /// and no module may list their letters.
    pub const PROGRAM: [Effect; 4] = [
        Effect::new(
            DELAY,
            "Delay",
            "Plays the row late, by this many 256ths of a row: 80 is half a row. A note off or a cut is late too",
        ),
        Effect::new(CUT, "Cut", "Cuts the note off this many 256ths of a row after its row starts"),
        Effect::new(
            RETRIGGER,
            "Retrigger",
            "Plays the note several times in its row, evenly spaced. The second digit is how many times: 2 to F, \
             and 0 is 16. The first digit changes the volume each time: 0 keeps it, 1 to 5 make it softer, 6 is two \
             thirds, 7 is half, 9 to D make it louder, E is one and a half times, F is twice. So S04 plays the note \
             four times. Each time has the other effects of the row",
        ),
        Effect::new(PAN, "Set panning", "Puts the note between left and right: 00 is left, 80 the middle, FF right"),
    ];

    /// The pitch slides to the note from the note before.
    pub const SLIDE: char = 'G';
    /// The sound starts, or goes on, from another place in it.
    pub const OFFSET: char = 'O';
    /// The sound is played backwards.
    pub const REVERSE: char = 'R';

    /// What more than one module can have: the letter, the name, and whether it only makes
    /// sense for a module that plays samples.
    pub const SHARED: [(char, &str, bool); 3] =
        [(SLIDE, "Slide", false), (OFFSET, "Offset", true), (REVERSE, "Reverse", true)];

    /// One of the shared effects, as a module lists it. `about` says what it does in that
    /// module, and what its number means there.
    pub const fn shared(letter: char, about: &'static str) -> Effect {
        let mut at = 0;
        while at < SHARED.len() {
            if SHARED[at].0 == letter {
                return Effect::new(letter, SHARED[at].1, about);
            }
            at += 1;
        }
        panic!("not the letter of a shared effect")
    }

    /// How many times a retrigger with this number sounds its note in the row.
    pub fn times(value: u8) -> u32 {
        match value & 0x0f {
            0 => 16,
            times => times as u32,
        }
    }

    /// How hard a retrigger with this number plays its note the next time, from how hard it
    /// played it the last time. Both are from 0 to 1. The steps are those of Impulse Tracker.
    pub fn retrigger(value: u8, velocity: f32) -> f32 {
        let step = |sixty_fourths: i32| sixty_fourths as f32 / 64.0;
        let next = match value >> 4 {
            softer @ 1..=5 => velocity - step(1 << (softer - 1)),
            6 => velocity * 2.0 / 3.0,
            7 => velocity / 2.0,
            louder @ 9..=13 => velocity + step(1 << (louder - 9)),
            14 => velocity * 1.5,
            15 => velocity * 2.0,
            _ => velocity,
        };
        next.clamp(0.0, 1.0)
    }

    /// What is wrong with the effects that a module lists, if anything is. `plays_samples` is
    /// whether the module can be given samples to play.
    pub fn check(effects: &[Effect], plays_samples: bool) -> Result<(), String> {
        for (at, effect) in effects.iter().enumerate() {
            let name = effect.name.as_str();
            let Some(letter) = char::from_u32(effect.letter).filter(char::is_ascii_uppercase) else {
                return Err(format!("the letter of the effect {name} is not one of A to Z"));
            };
            if let Some(ours) = PROGRAM.iter().find(|ours| ours.letter == effect.letter) {
                return Err(format!(
                    "the letter {letter} of the effect {name} is {} in every module",
                    ours.name.as_str()
                ));
            }
            if effects[..at].iter().any(|other| other.letter == effect.letter) {
                return Err(format!("the letter {letter} is the letter of two effects"));
            }
            let Some((_, shared, samples)) = SHARED.iter().find(|shared| shared.0 == letter) else { continue };
            if name != *shared {
                return Err(format!(
                    "the letter {letter} of the effect {name} is {shared} in every module that has it"
                ));
            }
            if *samples && !plays_samples {
                return Err(format!("the effect {name} is for a module that plays samples"));
            }
        }
        Ok(())
    }
}

/// The ready-made parts that the full view of a module can be made of. Since 0.9.
pub mod part {
    /// An envelope, drawn as a shape whose corners are dragged.
    pub const ENVELOPE: u32 = 1;
    /// Upright sliders side by side, one for each band of an equaliser.
    pub const BANDS: u32 = 2;
    /// The output of the module, drawn as it moves.
    pub const WAVE: u32 = 3;
    /// A value that the module reads out while it works, shown as a bar.
    pub const METER: u32 = 4;
    /// Boxes joined by arrows, which change with the position of a switch: which operator
    /// of an FM synth bends which. Since 0.12.
    pub const ARRANGEMENT: u32 = 5;
    /// In the number of a box of an arrangement: the box is heard.
    pub const HEARD: u32 = 1 << 31;
    /// The text slots of the module: lines of words, which the program reads and hands to
    /// the module as notes to sing (`RawProcess::text`). A module has text slots by naming
    /// this part. Since 0.13.
    pub const TEXT: u32 = 6;
    /// A square in which a dot is dragged, for two settings at once. Since 0.13.
    pub const PAD: u32 = 7;
    /// The overtones of a note as lines, with the one that a setting picks out. Since 0.13.
    pub const OVERTONES: u32 = 8;
    /// Upright sliders side by side, one for each setting, as the drawbars of an organ are.
    /// Since 0.15.
    pub const SLIDERS: u32 = 9;
    /// A table of wave shapes, drawn with the shape that is playing lit. A module that names
    /// this part plays tables: the program cuts the sample in its first slot into shapes of
    /// 2048 frames, and hands the module in that slot, in place of the sample, ten copies of
    /// the whole table, one after another, each with half the overtones of the one before
    /// (512, 256 and so on down to 1). A high note is read from a copy that has no overtone
    /// too high to be played. Like a meter, the part has a value for the module to write
    /// (`RawProcess::meters`): where it is in the table now, from 0 to 1. Since 0.16.
    pub const TABLE: u32 = 10;
    /// A long sound file, which the program reads from the disk as the song plays, and never
    /// holds whole in memory. A module that names this part plays such a file: the file in
    /// its first sample slot is placed in the song by the blocks of the module, and in each
    /// chunk the module is handed, in that slot and in place of a sample, the sound of the
    /// file for that chunk: `frames` frames, two channels, at the rate of the engine. It is
    /// silent where no block plays, where the song does not play, and where the disk has not
    /// caught up after a jump. The part is drawn as the whole file, from end to end.
    /// Since 0.17.
    pub const FILE: u32 = 11;

    /// The slots of a module that records loops. See `looper`. Since 0.20.
    pub const LOOPS: u32 = 12;

    /// A grid of levels: the inputs of the module down the side, and its outputs across. Since
    /// 0.20.
    pub const GRID: u32 = 13;

    /// The sample in the first slot, drawn as its wave, with the place in it that the module
    /// plays from. A drag moves the place. Like a meter, the part has a value for the module
    /// to write: where the place is now, from 0 to 1. Since 0.21.
    pub const PLACE: u32 = 14;

    /// A recording of one voice, drawn with the notes that were found in it. A module that
    /// names this part is handed what was found (`RawProcess::voice`) in the sample in its first
    /// slot. Like a meter, the part has a value for the module to write: where it is in the
    /// recording now, from 0 to 1, and below 0 while it does not play. Since 0.22.
    pub const VOICE: u32 = 15;

    /// A voice bank: a folder or a zip file of short recordings of one singer, which the
    /// project names and does not hold. A module that names this part sings the lines in its
    /// text slots with the pieces of the bank. The program reads the lines for the bank, and
    /// hands the module, in its first sample slot, the sound of the pieces that the lines
    /// need, one after another, with what it knows of each (`RawProcess::pieces`). The first
    /// setting of the part chooses between the voices of the bank. Since 0.27.
    ///
    /// The second setting, if the part has one, is a switch for what the Latin letters of
    /// the lines are read as: 0 for the language of the bank, 1 for English words and 2 for
    /// Japanese syllables. The part shows it as a choice between the two. Since 0.29.
    pub const BANK: u32 = 16;

    /// For a module that records what comes into it, for the program to put into a sample
    /// slot of another module: the part shows which slot that is, and lets it be chosen.
    /// Its setting is the switch that is on while the module records. The module keeps the
    /// recording until the program asks for it (`RawProcess::asked`, the sound numbered 0),
    /// and writes the values of `recorder` among its meters. Since 0.30.
    pub const RECORDER: u32 = 17;

    /// A square that a sound moves about in. Across is one setting and up is another, both
    /// from 0 to 1. The settings are: the two of the place where the user puts the sound
    /// (home), the two of a second place (far), how far the sound goes from home by itself,
    /// as a share of the square, the switch that says how it moves (see `map::PATHS`), and
    /// one more that is drawn as a ring round the sound. Home and far are dragged. The
    /// module writes where the sound is now among its meters: across, then up. The names in
    /// `map` are written along the square. Since 0.32.
    pub const MAP: u32 = 18;

    /// The tones that sound now, each as a dot: its pitch across and its level up. Nothing
    /// is dragged. The module writes the values of `tones` among its meters. Since 0.32.
    pub const TONES: u32 = 19;

    /// A ruler of rates, from 0.001 Hz to 100 Hz. Each setting is a flag on it that is
    /// dragged: a setting in Hz stands at its rate, and a setting in beats at the rate of
    /// one turn that takes so many beats. The module writes `rates::SPREAD` rates, in Hz,
    /// for each of the first two settings: the rates it makes from that setting. Since
    /// 0.32.
    pub const RATES: u32 = 20;

    /// A button that is on while it is pressed. Its setting is a switch with two positions:
    /// the button puts it at 1 when it is pressed, and at 0 when it is let go. A click with
    /// Shift leaves it at 1, until the next click. The button has the name of the setting.
    /// Since 0.33.
    pub const HOLD: u32 = 21;

    /// A name over settings that belong together: the settings of one drum of a kit, or of
    /// one band of an equaliser. Its switches are shown first and then its knobs, each in the
    /// order given. A setting of a group is shown there only, and not under the parts. It
    /// does not say again the words that its name and the name of the group both start with:
    /// under "kick", the knob of "kick pitch" says "pitch". A group with the name of the part
    /// before it stands under the name of that part and has no name of its own: the knobs of
    /// an envelope under its shape. A group whose first setting is a switch with the name of
    /// the group has no name over it either: the row of that switch says it. Since 0.35.
    pub const GROUP: u32 = 22;

    /// Numbered slots, each of which keeps a saved copy of some settings of the module. The
    /// first setting of the part is a switch that selects a slot: its first position is for
    /// no slot, and each position after it is for one slot. The other settings are the ones
    /// that a slot keeps. The program holds what is saved. While the switch selects a slot
    /// that something was saved to, the program hands the module the saved values in the
    /// place of those settings: the module does nothing for it. Since 0.36.
    pub const SLOTS: u32 = 23;

    /// A picture of the sound of the module, which the program draws from what leaves the
    /// first output. The module does nothing for it but pass its sound on. Which picture it
    /// is goes by the kind of the module. The box of the module shows the picture in the
    /// place of knobs, and can be made larger. Since 0.39.
    pub const PICTURE: u32 = 24;

    /// True for a part that has values for the module to write: a meter, a table, loops, a
    /// place in a sample, a voice, a recorder, a map, tones or rates.
    pub const fn reads(kind: u32) -> bool {
        let shown = kind == MAP || kind == TONES || kind == RATES;
        shown || kind == METER || kind == TABLE || kind == LOOPS || kind == PLACE || kind == VOICE || kind == RECORDER
    }
    /// In the place of a setting that a band does not have.
    pub const NONE: u32 = u32::MAX;
}

/// A ready-made part of the full view of a module. Every setting it shows keeps its knob as
/// well. Since 0.9.
#[repr(C)]
pub struct Part {
    /// One of the numbers of `part`.
    pub kind: u32,
    pub name: Str,
    /// The settings the part shows, by their numbers in the descriptor.
    pub params: Slice<u32>,
    /// For a meter: the unit of what it reads, and the value at which its bar is full. It
    /// reads from 0 up. For a grid, `full` is the number of outputs.
    pub unit: Str,
    pub full: f32,
}

/// What is written along a map (`part::MAP`), and how the sound moves in it. Since 0.32.
pub mod map {
    /// Along the bottom, at equal steps from the left edge to the right edge.
    pub const ACROSS: [&str; 7] = ["one note", "fifths", "overtones", "minor", "tritone", "swarm", "metal"];
    /// Up the side, each over a quarter of the height, from the bottom.
    pub const UP: [&str; 4] = ["abyss", "body", "open", "air"];
    /// The positions of the switch for how the sound moves: it stays at home, it goes round
    /// home, it wanders round home, or it goes between home and far.
    pub const STILL: f32 = 0.0;
    pub const CIRCLE: f32 = 1.0;
    pub const WANDER: f32 = 2.0;
    pub const BETWEEN: f32 = 3.0;
    /// The module writes where the sound is now: across, then up.
    pub const READINGS: usize = 2;
}

/// What a module writes for `part::TONES`. Since 0.32.
pub mod tones {
    /// How many notes are shown at once, and how many tones each has. The last tone of a
    /// note is the low tone under it, which is drawn as a square.
    pub const NOTES: usize = 4;
    pub const TONES: usize = 9;
    /// For each tone of a note its pitch, in Hz, and its level, from 0 to 1. A tone with a
    /// level of 0 is not drawn. After the tones of a note come the place of its low-pass
    /// filter, in Hz, and the level of its noise, from 0 to 1.
    pub const FOR_A_NOTE: usize = 2 * TONES + 2;
    pub const READINGS: usize = NOTES * FOR_A_NOTE;
}

/// What a module writes for `part::RATES`. Since 0.32.
pub mod rates {
    /// How many rates the module makes from each of the first two settings.
    pub const SPREAD: usize = 8;
    pub const READINGS: usize = 2 * SPREAD;
    /// The ends of the ruler, in Hz.
    pub const SLOWEST: f32 = 0.001;
    pub const FASTEST: f32 = 100.0;
}

/// What the program knows of the modules whose sound it draws (`part::PICTURE`): the kind of
/// each, the numbers of its settings and the positions of its switches. Since 0.39.
pub mod picture {
    pub mod oscilloscope {
        pub const KIND: &str = "noot.oscilloscope";
        pub const TIME: usize = 0;
        pub const TRIGGER: usize = 1;
        pub const TRIGGER_LEVEL: usize = 2;
        pub const SHOW: usize = 3;
        pub const ZOOM: usize = 4;
        pub const FREEZE: usize = 5;
        /// The positions of the trigger.
        pub const OFF: f32 = 0.0;
        pub const RISING: f32 = 1.0;
        pub const FALLING: f32 = 2.0;
        /// The positions of "show".
        pub const LEFT_AND_RIGHT: f32 = 0.0;
        pub const SUM: f32 = 1.0;
    }
    pub mod spectrum {
        pub const KIND: &str = "noot.spectrum";
        pub const DETAIL: usize = 0;
        pub const TILT: usize = 1;
        pub const FALL: usize = 2;
        pub const RANGE: usize = 3;
        pub const PEAKS: usize = 4;
        pub const FREEZE: usize = 5;
    }
    pub mod spectrogram {
        pub const KIND: &str = "noot.spectrogram";
        pub const DETAIL: usize = 0;
        pub const TIME: usize = 1;
        pub const RANGE: usize = 2;
        pub const COLOURS: usize = 3;
        pub const FREEZE: usize = 4;
    }
    pub mod stereo_scope {
        pub const KIND: &str = "noot.stereo_scope";
        pub const SHOW: usize = 0;
        pub const GLOW: usize = 1;
        pub const ZOOM: usize = 2;
        pub const FREEZE: usize = 3;
        /// The positions of "show".
        pub const CENTRE_AND_SIDES: f32 = 0.0;
        pub const LEFT_AND_RIGHT: f32 = 1.0;
    }
    pub mod sunburst {
        pub const KIND: &str = "noot.sunburst";
        pub const RAYS: usize = 0;
        pub const RATE: usize = 1;
        pub const PULSE: usize = 2;
        pub const FALL: usize = 3;
        pub const COLOURS: usize = 4;
    }
    pub mod ridges {
        pub const KIND: &str = "noot.ridges";
        pub const LINES: usize = 0;
        pub const TIME: usize = 1;
        pub const SHOW: usize = 2;
        pub const HEIGHT: usize = 3;
        pub const COLOURS: usize = 4;
        /// The positions of "show".
        pub const SPECTRUM: f32 = 0.0;
        pub const WAVE: f32 = 1.0;
    }
    /// The sets of colours that a picture can have, in the order of the switch "colours".
    pub const FIRE: f32 = 0.0;
    pub const ICE: f32 = 1.0;
    pub const RAINBOW: f32 = 2.0;
    pub const GREY: f32 = 3.0;
}

/// What the program knows of the clip player (`noot.clip`), to show how long its clips last.
pub mod clip {
    /// The setting with the note that plays the first slot.
    pub const FIRST_NOTE: usize = 0;
    /// The setting with how many beats the clip in the first slot lasts. Those of the other
    /// slots come after it. At 0 it is worked out from the length of the clip.
    pub const BEATS: usize = 7;

    /// How many beats a clip of this length lasts, if nothing is said about it: a power of
    /// two, so that its tempo is between 85 and 170 beats a minute.
    pub fn beats_of(seconds: f64) -> f64 {
        2f64.powf((seconds * 2.0).log2().round())
    }
}

/// What a module that records into a sample slot of another module says of itself
/// (`part::RECORDER`). Since 0.30.
pub mod recorder {
    /// What the module writes among its meters: how many seconds long the recording is that
    /// it is making, and 0 while it makes none; and a number that goes up each time a
    /// recording is over and waits to be taken.
    pub const READINGS: usize = 2;
}

/// How a module that records loops is played, and what it says of its loops. Since 0.20.
pub mod looper {
    /// Notes tell it what to do. Each octave is something to be done, and the first eight
    /// notes of the octave are the slots. These are the steps for the first slot: the button
    /// of the slot is C-4.
    pub const BUTTON: i32 = 60;
    pub const RECORD: i32 = 72;
    pub const PLAY: i32 = 84;
    pub const OVERDUB: i32 = 96;
    pub const STOP: i32 = 48;
    pub const UNDO: i32 = 36;
    pub const CLEAR: i32 = 24;

    /// What the module writes for each slot among its meters: what the slot does (one of the
    /// numbers below) and, as the part after the point, how far through its loop it is; how
    /// long the loop is in beats, or how long it has been recorded for; and a number that
    /// goes up each time there is another sound to be kept.
    pub const READINGS: usize = 3;

    pub const EMPTY: u32 = 0;
    pub const RECORDING: u32 = 1;
    pub const PLAYING: u32 = 2;
    pub const OVERDUBBING: u32 = 3;
    pub const STOPPED: u32 = 4;
    /// Added to the number where the slot waits for the next bar or beat to do something else.
    pub const WAITS: u32 = 8;
}

impl Part {
    /// How many values the module writes for this part.
    pub const fn readings(&self) -> usize {
        match self.kind {
            part::METER | part::TABLE | part::PLACE | part::VOICE => 1,
            part::LOOPS => self.params.len * looper::READINGS,
            part::RECORDER => recorder::READINGS,
            part::MAP => map::READINGS,
            part::TONES => tones::READINGS,
            part::RATES => rates::READINGS,
            _ => 0,
        }
    }

    /// The slots of a module that records loops: the setting for the volume of each. The
    /// settings for the speed of each follow after those, in the same order, then those for
    /// whether it goes backwards, and then those for how many beats it lasts.
    pub const fn loops(name: &'static str, volumes: &'static [u32]) -> Self {
        Self::new(part::LOOPS, name, volumes)
    }

    /// See `part::MAP`. The numbers are the settings for: home across, home up, far across,
    /// far up, the reach, the path and the ring. Since 0.32.
    pub const fn map(name: &'static str, params: &'static [u32; 7]) -> Self {
        Self::new(part::MAP, name, params)
    }

    /// See `part::TONES`. Since 0.32.
    pub const fn tones(name: &'static str) -> Self {
        Self::new(part::TONES, name, &[])
    }

    /// See `part::RATES`. The numbers are the settings of the flags, each in Hz or in beats.
    /// Since 0.32.
    pub const fn rates(name: &'static str, params: &'static [u32]) -> Self {
        Self::new(part::RATES, name, params)
    }

    /// See `part::GRID`. The settings are the levels of the first input at each output, then
    /// those of the next input.
    pub const fn grid(name: &'static str, levels: &'static [u32], outputs: usize) -> Self {
        Self { full: outputs as f32, ..Self::new(part::GRID, name, levels) }
    }

    const fn new(kind: u32, name: &'static str, params: &'static [u32]) -> Self {
        Self { kind, name: Str::new(name), params: Slice::new(params), unit: Str::new(""), full: 0.0 }
    }

    /// The settings are its attack, decay, sustain and release, in that order.
    pub const fn envelope(name: &'static str, params: &'static [u32; 4]) -> Self {
        Self::new(part::ENVELOPE, name, params)
    }

    /// The settings are three for each band, in order of frequency: its level, its frequency
    /// and its width, with `part::NONE` for a band that has no width.
    pub const fn bands(name: &'static str, params: &'static [u32]) -> Self {
        Self::new(part::BANDS, name, params)
    }

    pub const fn wave(name: &'static str) -> Self {
        Self::new(part::WAVE, name, &[])
    }

    /// See `part::PICTURE`. Since 0.39.
    pub const fn picture(name: &'static str) -> Self {
        Self::new(part::PICTURE, name, &[])
    }

    /// The settings are the number of the switch, then how many boxes there are, then one
    /// number for each box for each position of the switch. In the number of a box, bit 0
    /// is set if the first box feeds it, bit 1 if the second does, and so on: its own bit
    /// means it feeds itself. `part::HEARD` is added if the box is heard. Since 0.12.
    pub const fn arrangement(name: &'static str, params: &'static [u32]) -> Self {
        Self::new(part::ARRANGEMENT, name, params)
    }

    /// The module writes what the meter reads into `Process::meters`, in every chunk.
    /// The one number is how many text slots the module has. Since 0.13.
    pub const fn text(name: &'static str, slots: &'static [u32; 1]) -> Self {
        Self::new(part::TEXT, name, slots)
    }

    /// The numbers are the setting that goes across and the setting that goes up. After
    /// them come three numbers for each mark in the square: a sound of speech, as its place
    /// in `sung::NAMES`, and how far across and how far up it sits, in hundredths. Since
    /// 0.13.
    pub const fn pad(name: &'static str, params: &'static [u32]) -> Self {
        Self::new(part::PAD, name, params)
    }

    /// The numbers are the setting that says which overtone is picked out, the setting that
    /// says how strongly, and the setting that has the note they are the overtones of.
    /// Since 0.13.
    pub const fn overtones(name: &'static str, params: &'static [u32; 3]) -> Self {
        Self::new(part::OVERTONES, name, params)
    }

    /// The numbers are the setting that picks the table and the setting for the position in
    /// it. The table is one of those that come with the program, by the position of the
    /// switch, and after the last of them the sample in the first slot. Since 0.16.
    pub const fn table(name: &'static str, params: &'static [u32; 2]) -> Self {
        Self::new(part::TABLE, name, params)
    }

    /// The numbers are the setting for the place, from 0 to 1 of the part of the sample that
    /// is between its loop points, and the setting for how far around the place the sound is
    /// taken from, in milliseconds. Since 0.21.
    pub const fn place(name: &'static str, params: &'static [u32; 2]) -> Self {
        Self::new(part::PLACE, name, params)
    }

    /// See `part::VOICE`. The numbers are the settings for: how readily a long sound is split
    /// into notes, from 0 to 1; the tempo it was sung at; the bar of the recording that it
    /// starts from, counted from 1; a switch that is 1 if it keeps to the tempo of the song;
    /// and a switch that is 1 if the notes of a pattern say what is sung. Then those that say
    /// how it is put right, for the line that is drawn of it: what is sung where the pattern
    /// holds no note (0 the nearest of the key, 1 as it was sung, 2 nothing); how far each note
    /// is moved to the nearest of the key; how long it takes to get to a new note, in ms; and
    /// how much is kept of the vibrato, the drift and the slides. Since 0.22.
    pub const fn voice(name: &'static str, params: &'static [u32; 11]) -> Self {
        Self::new(part::VOICE, name, params)
    }

    /// See `part::BANK`. The settings are the switch that chooses the voice of the bank and
    /// the switch for the language of the lines. Since 0.27, with the second since 0.29.
    pub const fn bank(name: &'static str, params: &'static [u32; 2]) -> Self {
        Self::new(part::BANK, name, params)
    }

    /// See `part::RECORDER`. The setting is the switch that is on while the module records.
    /// Since 0.30.
    pub const fn recorder(name: &'static str, switch: &'static [u32; 1]) -> Self {
        Self::new(part::RECORDER, name, switch)
    }

    /// See `part::HOLD`. The setting is the switch that is on while the button is pressed.
    /// Since 0.33.
    pub const fn hold(name: &'static str, switch: &'static [u32; 1]) -> Self {
        Self::new(part::HOLD, name, switch)
    }

    /// See `part::GROUP`. Since 0.35.
    pub const fn group(name: &'static str, params: &'static [u32]) -> Self {
        Self::new(part::GROUP, name, params)
    }

    /// See `part::SLOTS`: the switch that selects a slot, and then the settings that a slot
    /// keeps. Since 0.36.
    pub const fn slots(name: &'static str, params: &'static [u32]) -> Self {
        Self::new(part::SLOTS, name, params)
    }

    /// See `part::FILE`. It shows no settings. Since 0.17.
    pub const fn file(name: &'static str) -> Self {
        Self::new(part::FILE, name, &[])
    }

    /// The settings are shown in order, from the left. Since 0.15.
    pub const fn sliders(name: &'static str, params: &'static [u32]) -> Self {
        Self::new(part::SLIDERS, name, params)
    }

    pub const fn meter(name: &'static str, unit: &'static str, full: f32) -> Self {
        Self { unit: Str::new(unit), full, ..Self::new(part::METER, name, &[]) }
    }
}

/// A setting, by its number in the descriptor, and a value for it. Since 0.9.
#[repr(C)]
pub struct Set {
    pub param: u32,
    pub value: f32,
}

impl Set {
    pub const fn new(param: usize, value: f32) -> Self {
        Self { param: param as u32, value }
    }
}

/// Settings that come with a module, under a name. A setting that is not named is as it is
/// in a new module. Since 0.9.
#[repr(C)]
pub struct Preset {
    pub name: Str,
    pub sets: Slice<Set>,
}

impl Preset {
    pub const fn new(name: &'static str, sets: &'static [Set]) -> Self {
        Self { name: Str::new(name), sets: Slice::new(sets) }
    }
}

/// The calls return 0, or non-zero when the module failed and must not be called again.
#[repr(C)]
pub struct ModuleTable {
    pub descriptor: &'static Descriptor,
    pub create: unsafe extern "C" fn() -> *mut c_void,
    pub activate: unsafe extern "C" fn(*mut c_void, sample_rate: f64, max_frames: u32) -> i32,
    pub process: unsafe extern "C" fn(*mut c_void, *const RawProcess) -> i32,
    pub destroy: unsafe extern "C" fn(*mut c_void),
    /// How many frames late the output is, asked once the module is activated. Since 0.3: a
    /// table from a module file made before that ends at `destroy`.
    pub latency: unsafe extern "C" fn(*mut c_void) -> u32,
    /// Since 0.5: a table from a module file made before that ends at `latency`.
    pub help: &'static Help,
    /// Since 0.8: a table from a module file made before that ends at `help`.
    pub listing: &'static Listing,
    /// Since 0.9: a table from a module file made before that ends at `listing`.
    pub parts: Slice<Part>,
    pub presets: Slice<Preset>,
    /// None for a module that is nothing but what is said above. Since 0.25: a table from a
    /// module file made before that ends at `presets`.
    pub hosted: Option<&'static Hosted>,
}

/// What a module has besides, when it stands for something that is not written to this
/// interface: a plugin. These calls are made from the main thread of the program only, also
/// while another thread is in `process`. Since 0.25.
#[repr(C)]
pub struct Hosted {
    /// Called in place of `ModuleTable::create`, with the table that is wanted: the plugins
    /// of one format share their code, and differ by their tables.
    pub create: unsafe extern "C" fn(&'static ModuleTable) -> *mut c_void,
    /// Hands over, in one or more pieces, what the module has to keep beside the values of
    /// its parameters. Non-zero if it has nothing to keep or failed.
    pub save: unsafe extern "C" fn(*mut c_void, to: *mut c_void, take: Take) -> i32,
    /// Takes up what `save` once handed over. Non-zero if it failed.
    pub load: unsafe extern "C" fn(*mut c_void, bytes: *const u8, len: usize) -> i32,
}

/// Takes a piece of what a module keeps. `to` is what `Hosted::save` was called with.
pub type Take = unsafe extern "C" fn(to: *mut c_void, bytes: *const u8, len: usize);

/// What a module file returns from `noot_entry`. The two version fields never move.
#[repr(C)]
pub struct Entry {
    pub abi_major: u32,
    pub abi_minor: u32,
    pub modules: Slice<&'static ModuleTable>,
}

impl Entry {
    pub const fn new(modules: &'static [&'static ModuleTable]) -> Self {
        Self { abi_major: ABI_MAJOR, abi_minor: ABI_MINOR, modules: Slice::new(modules) }
    }
}

pub trait Module: Send + Sized + 'static {
    const DESCRIPTOR: Descriptor;
    /// What the module's help page says.
    const HELP: Help = Help::NONE;
    /// Where the module is listed, and the effects of a note it understands.
    const LISTING: Listing = Listing::NONE;
    /// The ready-made parts of its full view.
    const PARTS: &'static [Part] = &[];
    /// The settings that come with it.
    const PRESETS: &'static [Preset] = &[];

    fn new() -> Self;

    fn activate(&mut self, sample_rate: f64, max_frames: usize);

    /// Runs on the audio thread: no allocation, no locks, no system calls.
    fn process(&mut self, p: &mut Process);

    /// How many frames late the output is: what looking ahead costs. It is asked once, after
    /// `activate`, and the program holds every other path back by as much, so that all of
    /// them stay in time.
    fn latency(&self) -> usize {
        0
    }
}

pub struct Process<'a> {
    pub frames: usize,
    pub inputs: Inputs<'a>,
    pub outputs: Outputs<'a>,
    pub events: &'a [Event],
    pub params: &'a [f32],
    pub samples: Samples<'a>,
    /// What each meter among `PARTS` reads now, in their order, for the module to write.
    /// Empty where the program shows no meters.
    pub meters: &'a mut [f32],
    /// For a module that changes notes: where it puts the notes it sends out.
    pub sent: Sent<'a>,
    /// For a module with text slots: what the program read from the text in each.
    pub text: Text<'a>,
    /// What comes in from the sound card: the left side, then the right. Empty where nothing
    /// does.
    pub sound_in: &'a [f32],
    /// See `RawProcess::late`.
    pub late: usize,
    /// For a module that records: what the program asks it for. See `Asked::answer`.
    pub asked: Option<Asked<'a>>,
    /// Where the song is at the first frame.
    pub song: Song,
    /// What was found in the recording of a module with a voice part.
    pub voice: Option<Voice<'a>>,
    pub scale: Scale,
    /// The pieces of the voice bank of a module with a bank part.
    pub pieces: Pieces<'a>,
    /// See `RawProcess::behind`.
    pub behind: usize,
    /// See `RawProcess::linked`.
    pub linked: u32,
}

/// The pieces of a voice bank. Since 0.27.
#[derive(Clone, Copy)]
pub struct Pieces<'a> {
    numbers: &'a [f64],
    /// The frame of each turn of the wave in the sample.
    pub marks: &'a [f64],
    /// The number of the piece that is a breath in, if the bank has one.
    pub breath: Option<usize>,
}

impl<'a> Pieces<'a> {
    pub const NONE: Self = Self { numbers: &[], marks: &[], breath: None };

    /// One piece by its number: `piece::FIELDS` numbers.
    pub fn piece(&self, number: usize) -> Option<&'a [f64]> {
        self.numbers.get(number * piece::FIELDS..(number + 1) * piece::FIELDS)
    }
}

impl Scale {
    /// All twelve notes, at the usual tuning.
    pub const ALL: Self = Self { notes: 0xFFF, a: 440.0 };

    /// The step of the key that is nearest to a pitch between two steps.
    pub fn nearest(&self, step: f32) -> Option<i32> {
        let near = step.round() as i32;
        let of_key = (near - 6..=near + 6).filter(|step| self.notes >> step.rem_euclid(12) & 1 == 1);
        of_key.min_by(|a, b| (*a as f32 - step).abs().total_cmp(&(*b as f32 - step).abs()))
    }
}

/// What the program found in a recording of one voice. Since 0.22.
#[derive(Clone, Copy)]
pub struct Voice<'a> {
    /// How many frames of the recording there are to a hop.
    pub hop: f64,
    /// For each hop: the pitch, and how much of it is drift and how much is a slide. See
    /// `RawVoice::lines`.
    pub pitch: &'a [f32],
    pub drift: &'a [f32],
    pub slide: &'a [f32],
    /// The frame of each turn of the wave.
    pub marks: &'a [f64],
    notes: &'a [f64],
    ends: &'a [[f64; 2]],
}

impl<'a> Voice<'a> {
    unsafe fn new(raw: &RawVoice) -> Self {
        let hops = raw.hops as usize;
        let lines = unsafe { raw_slice(raw.lines, 3 * hops) };
        Self {
            hop: raw.hop,
            pitch: &lines[..hops],
            drift: &lines[hops..2 * hops],
            slide: &lines[2 * hops..],
            marks: unsafe { raw_slice(raw.marks, raw.n_marks as usize) },
            notes: unsafe { raw_slice(raw.notes, raw.n_notes as usize * voice::FIELDS) },
            ends: unsafe { raw_slice(raw.ends, raw.n_ends as usize) },
        }
    }

    /// The hop of the recording that is heard at a hop, and how many times faster than it was
    /// sung it goes on from there.
    pub fn heard_at(&self, hop: f64) -> (f64, f64) {
        voice::between(self.ends, hop)
    }

    /// The other way round: where a hop of the recording is heard.
    pub fn heard(&self, sung: f64) -> f64 {
        voice::heard(self.ends, sung)
    }

    /// The note that is sung at a hop.
    pub fn note_at(&self, hop: usize) -> Option<&'a [f64; voice::FIELDS]> {
        let notes = self.notes.as_chunks().0;
        let next = notes.partition_point(|note| note[voice::START] <= hop as f64);
        notes[..next].last().filter(|note| (hop as f64) < note[voice::END])
    }
}

impl Song {
    /// A song at 120 beats a minute, in bars of four beats, that is not playing.
    pub const STOPPED: Self = Self { tempo: 120.0, beat: 0.0, bar: 0.0, bar_length: 4.0, playing: 0 };
}

/// The program asks for a sound that the module has recorded. Since 0.20.
pub struct Asked<'a> {
    raw: &'a mut RawAsked,
}

impl Asked<'_> {
    /// Which of the sounds the module holds, counted from 0.
    pub fn slot(&self) -> usize {
        self.raw.slot as usize
    }

    /// Hands over the next part of the sound: its left and its right side, all of it. True
    /// when that was the last part. The sound is as long as the shorter of its sides.
    pub fn answer(&mut self, left: &[f32], right: &[f32]) -> bool {
        let length = left.len().min(right.len());
        let from = (self.raw.from as usize).min(length);
        let count = (length - from).min(self.raw.room as usize);
        (self.raw.count, self.raw.length) = (count as u32, length as u32);
        for (to, side) in [(self.raw.left, left), (self.raw.right, right)] {
            unsafe { std::ptr::copy_nonoverlapping(side[from..].as_ptr(), to, count) };
        }
        from + count == length
    }
}

/// What the program read from the text slots of a module. Since 0.13.
pub struct Text<'a> {
    slots: &'a [RawSung],
}

/// The line of text of one slot, as notes to sing.
#[derive(Clone, Copy)]
pub struct Line<'a> {
    numbers: &'a [f64],
    /// How many of the notes are sung before the key is let go.
    pub before: usize,
}

impl Text<'_> {
    /// The line in a slot. `None` for a slot that is not there, and from a program that
    /// reads no text.
    pub fn slot(&self, i: usize) -> Option<Line<'_>> {
        let raw = self.slots.get(i)?;
        let numbers = unsafe { raw_slice(raw.numbers, raw.count as usize * sung::FIELDS) };
        Some(Line { numbers, before: raw.before as usize })
    }
}

impl Line<'_> {
    /// How many notes it has.
    pub fn len(&self) -> usize {
        self.numbers.len() / sung::FIELDS
    }

    pub fn is_empty(&self) -> bool {
        self.numbers.is_empty()
    }

    /// One of its notes: `sung::FIELDS` numbers.
    pub fn note(&self, n: usize) -> Option<&[f64]> {
        self.numbers.get(n * sung::FIELDS..(n + 1) * sung::FIELDS)
    }
}

/// The notes a module sends out in a chunk. Since 0.11.
pub struct Sent<'a> {
    raw: Option<&'a mut RawNotes>,
}

impl Sent<'_> {
    /// Sends an event to every module that a note link leads to from this one. Events are
    /// sent in the order of their frames. False where there is no room left for it, or
    /// where the program takes no notes from this module.
    pub fn send(&mut self, event: Event) -> bool {
        let Some(raw) = self.raw.as_mut().filter(|raw| raw.count < raw.room) else {
            return false;
        };
        unsafe { raw.events.add(raw.count as usize).write(event) };
        raw.count += 1;
        true
    }
}

pub struct Samples<'a> {
    slots: &'a [RawSample],
    loops: &'a [RawLoop],
    slices: &'a [RawSlices],
    zones: &'a [RawZones],
}

/// One sample, for the length of a chunk.
#[derive(Clone, Copy)]
pub struct Sample<'a> {
    pub frames: usize,
    pub channels: usize,
    pub rate: f64,
    /// The part that goes round when the sample is looped: from this frame up to, not
    /// including, that one. All of it, unless the user has set loop points.
    pub loop_points: (usize, usize),
    /// At the end of the loop the sound turns round and plays backwards to its start, and
    /// turns round again there. A module that plays the loop in another way can leave this
    /// out. Since 0.41.
    pub back_and_forth: bool,
    /// Where the sample is cut into slices: the frame at which each slice after the first
    /// starts, in order. Empty for a sample that is all one slice.
    pub slices: &'a [u32],
    /// The numbers of its zones, one zone after another. Empty for a sample with none.
    zones: &'a [f64],
    data: &'a [f32],
}

impl Samples<'_> {
    /// The sample in a slot, or None if the slot is empty.
    pub fn slot(&self, i: usize) -> Option<Sample<'_>> {
        let raw = self.slots.get(i).filter(|raw| raw.frames > 0)?;
        let (frames, channels) = (raw.frames as usize, raw.channels as usize);
        // A loop that goes back and forth has its two ends in the other order.
        let (start, end) = self.loops.get(i).map_or((0, 0), |l| (l.start.min(l.end), l.start.max(l.end)));
        let set = start < end && end <= raw.frames;
        let back_and_forth = set && self.loops[i].start > self.loops[i].end;
        let loop_points = if set { (start as usize, end as usize) } else { (0, frames) };
        let data = unsafe { raw_slice(raw.data, frames * channels) };
        let slices = self.slices.get(i).map_or(&[][..], |s| unsafe { raw_slice(s.starts, s.count as usize) });
        let zones =
            self.zones.get(i).map_or(&[][..], |z| unsafe { raw_slice(z.numbers, z.count as usize * zone::FIELDS) });
        Some(Sample { frames, channels, rate: raw.rate, loop_points, back_and_forth, slices, zones, data })
    }
}

impl<'a> Sample<'a> {
    pub fn channel(&self, c: usize) -> &'a [f32] {
        &self.data[c * self.frames..][..self.frames]
    }

    /// The zones of the sample, each as its `zone::FIELDS` numbers.
    pub fn zones(&self) -> impl Iterator<Item = &[f64]> {
        self.zones.as_chunks::<{ zone::FIELDS }>().0.iter().map(|zone| &zone[..])
    }

    /// One zone by its number, counted from 0.
    pub fn zone(&self, number: usize) -> Option<&[f64]> {
        self.zones.get(number * zone::FIELDS..(number + 1) * zone::FIELDS)
    }
}

pub struct Inputs<'a> {
    ptrs: &'a [*const f32],
    ports: &'static [Port],
    frames: usize,
}

impl Inputs<'_> {
    pub fn port(&self, i: usize) -> &[f32] {
        unsafe { raw_slice(self.ptrs[i], self.ports[i].channels as usize * self.frames) }
    }
}

pub struct Outputs<'a> {
    ptrs: &'a [*mut f32],
    ports: &'static [Port],
    frames: usize,
}

impl Outputs<'_> {
    pub fn port(&mut self, i: usize) -> &mut [f32] {
        let len = self.ports[i].channels as usize * self.frames;
        if len == 0 { &mut [] } else { unsafe { std::slice::from_raw_parts_mut(self.ptrs[i], len) } }
    }
}

/// The C table for a module written against `Module`. A panic stops at this border.
pub const fn table<M: Module>() -> &'static ModuleTable {
    &Glue::<M>::TABLE
}

struct Glue<M>(PhantomData<M>);

impl<M: Module> Glue<M> {
    const TABLE: ModuleTable = ModuleTable {
        descriptor: &M::DESCRIPTOR,
        create: Self::create,
        activate: Self::activate,
        process: Self::process,
        destroy: Self::destroy,
        latency: Self::latency,
        help: &M::HELP,
        listing: &M::LISTING,
        parts: Slice::new(M::PARTS),
        presets: Slice::new(M::PRESETS),
        hosted: None,
    };

    unsafe extern "C" fn create() -> *mut c_void {
        catch_unwind(|| Box::into_raw(Box::new(M::new())) as *mut c_void).unwrap_or(std::ptr::null_mut())
    }

    unsafe extern "C" fn activate(this: *mut c_void, sample_rate: f64, max_frames: u32) -> i32 {
        let module = unsafe { &mut *(this as *mut M) };
        guard(|| module.activate(sample_rate, max_frames as usize))
    }

    unsafe extern "C" fn process(this: *mut c_void, raw: *const RawProcess) -> i32 {
        let (module, raw) = unsafe { (&mut *(this as *mut M), &*raw) };
        let (inputs, outputs) = (M::DESCRIPTOR.inputs.as_slice(), M::DESCRIPTOR.outputs.as_slice());
        let frames = raw.frames as usize;
        let meters = M::PARTS.iter().map(Part::readings).sum();
        let mut p = unsafe {
            Process {
                frames,
                inputs: Inputs { ptrs: raw_slice(raw.inputs, inputs.len()), ports: inputs, frames },
                outputs: Outputs { ptrs: raw_slice(raw.outputs, outputs.len()), ports: outputs, frames },
                events: raw_slice(raw.events, raw.n_events as usize),
                params: raw_slice(raw.params, M::DESCRIPTOR.params.as_slice().len()),
                samples: Samples {
                    slots: raw_slice(raw.samples, M::DESCRIPTOR.sample_slots as usize),
                    loops: raw_slice(
                        raw.loops,
                        if raw.loops.is_null() { 0 } else { M::DESCRIPTOR.sample_slots as usize },
                    ),
                    slices: raw_slice(
                        raw.slices,
                        if raw.slices.is_null() { 0 } else { M::DESCRIPTOR.sample_slots as usize },
                    ),
                    zones: raw_slice(
                        raw.zones,
                        if raw.zones.is_null() { 0 } else { M::DESCRIPTOR.sample_slots as usize },
                    ),
                },
                meters: if raw.meters.is_null() { &mut [] } else { std::slice::from_raw_parts_mut(raw.meters, meters) },
                sent: Sent { raw: raw.sent.as_mut() },
                text: Text { slots: raw_slice(raw.text, if raw.text.is_null() { 0 } else { text_slots(M::PARTS) }) },
                sound_in: raw_slice(raw.sound_in, if raw.sound_in.is_null() { 0 } else { 2 * frames }),
                late: raw.late as usize,
                asked: raw.asked.as_mut().map(|raw| Asked { raw }),
                song: raw.song.as_ref().copied().unwrap_or(Song::STOPPED),
                voice: raw.voice.as_ref().map(|raw| Voice::new(raw)),
                scale: raw.scale.as_ref().copied().unwrap_or(Scale::ALL),
                pieces: raw.pieces.as_ref().map_or(Pieces::NONE, |raw| Pieces {
                    numbers: raw_slice(raw.numbers, raw.count as usize * piece::FIELDS),
                    marks: raw_slice(raw.marks, raw.n_marks as usize),
                    breath: (raw.breath != piece::NONE).then_some(raw.breath as usize),
                }),
                behind: raw.behind as usize,
                linked: raw.linked,
            }
        };
        guard(|| module.process(&mut p))
    }

    unsafe extern "C" fn destroy(this: *mut c_void) {
        let module = unsafe { Box::from_raw(this as *mut M) };
        guard(|| drop(module));
    }

    unsafe extern "C" fn latency(this: *mut c_void) -> u32 {
        let module = unsafe { &*(this as *const M) };
        catch_unwind(AssertUnwindSafe(|| module.latency() as u32)).unwrap_or(0)
    }
}

/// How many text slots a module with these parts has.
pub fn text_slots(parts: &[Part]) -> usize {
    let text = parts.iter().find(|part| part.kind == part::TEXT);
    text.and_then(|part| part.params.as_slice().first()).map_or(0, |slots| *slots as usize)
}

fn guard(f: impl FnOnce()) -> i32 {
    catch_unwind(AssertUnwindSafe(f)).is_err() as i32
}

/// Makes a crate a drop-in module file: `noot_module_api::export!(MySynth, MyEffect);`
#[macro_export]
macro_rules! export {
    ($($module:ty),+ $(,)?) => {
        #[unsafe(no_mangle)]
        pub extern "C" fn noot_entry() -> *const $crate::Entry {
            static ENTRY: $crate::Entry = $crate::Entry::new(&[$($crate::table::<$module>()),+]);
            &ENTRY
        }
    };
}
