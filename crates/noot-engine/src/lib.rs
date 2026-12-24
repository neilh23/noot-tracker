//! The sound engine. The `Controller` turns a document into a plan on a normal thread.
//! The `Engine` runs plans on the audio thread: no allocation, no locks, no system calls.

use noot_core::{ChunkTicks, Sample, SongClock, Step, TICKS_PER_BEAT, Tick, Tuning};
use noot_doc::{Curve, Effect, Id};
use noot_module_api::host::{Handle, Instance};
use noot_module_api::{
    ALL_NOTES_OFF, Event, ModuleTable, NOTE_CUT, NOTE_EFFECT, NOTE_OFF, NOTE_ON, NOTE_PAN, NOTE_SLOT, NOTE_VOLUME,
    PATTERN_AT, PATTERN_TOP, ROW_EFFECT, RawLoop, RawNotes, RawPieces, RawProcess, RawSample, RawSlices, RawSung,
    RawVoice, RawZones, SONG_AT, Scale, Song, TEMPO_AT, from_knob, part, sung, to_knob, voice,
};
use std::cell::UnsafeCell;
use std::ops::Range;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU32, Ordering::Relaxed};

pub use noot_dsp::found;

pub mod bank;
mod compile;
mod control;
mod crew;
pub mod disk;
mod launcher;
mod metronome;
mod midi;
pub mod offline;
mod outside;
mod preview;
mod recorder;
pub mod stream;

pub use compile::{
    Controller, IN, LOOP, LOOP_RETURN, LOOP_SEND, LOOPER, MOST_FASTER, OUT, SungAgain, find_notes, heard, leaves,
    notes_of, parts, run_order, start,
};
pub use control::{along, controller_sets, hardware_place};
pub use crew::Crew;
pub use launcher::Launched;
pub use midi::{MIDI_OUT, MidiMessage};
pub use outside::{Clock, LiveClock};
pub use recorder::{Held, Mark, RecordFrom, Turn};

/// The most frames a module is given at once. Blocks from the sound card are cut to this.
pub const MAX_CHUNK: usize = 64;
/// The most events one module is given in a chunk.
pub const MAX_EVENTS: usize = 256;
/// How long a link takes to fade all the way in or out, in frames. Anything added or taken
/// away while the music plays is faded over this, so that it does not click.
pub const FADE: usize = 256;

const CHANNELS: usize = 2;
/// How long the click lasts that is played to measure how late it comes back in.
const CLICK_SECONDS: f64 = 0.002;
/// Set in the note number of every note played by hand, to keep them apart from pattern notes.
const LIVE: u32 = 1 << 31;

/// A key going down or up, for the audio thread to act on in its next block.
#[derive(Clone, Copy)]
pub struct LiveNote {
    pub module: Id,
    pub on: bool,
    /// Pairs the key going up with the key going down.
    pub key: u32,
    pub step: i32,
    pub velocity: f32,
    /// When it happened, in nanoseconds on the clock that `Engine::process_at` is told the
    /// time by. One with no time is acted on at the start of the block.
    pub at: Option<u64>,
    /// For a module with text slots: the slot the note sings, counted from 0.
    pub slot: u32,
    /// For a module with text slots: an effect for the note, as one in its cell would be.
    pub effect: Option<Effect>,
}

/// The most notes played by hand that one block acts on.
pub(crate) const LIVE_NOTES: usize = 256;

/// A key that went down or up, as the audio thread acted on it: for whoever records what is
/// played.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Played {
    pub module: Id,
    pub on: bool,
    /// Pairs the key going up with the key going down.
    pub key: u32,
    pub step: i32,
    pub velocity: f32,
    /// The song or the patterns played.
    pub running: bool,
    /// Where the song was when it was heard, in ticks and parts of a tick. With nothing
    /// playing it is counted at the tempo of the project, from any place.
    pub at: f64,
    /// The note said when it was played, and was heard one block after that, to the frame.
    /// Any other note is heard at the start of the block after the one it was played in.
    pub timed: bool,
}

/// A control of MIDI hardware that was moved: the controller of this number (a "CC") on this
/// channel, counted from 0, and where it is now, from 0 to 127.
#[derive(Clone, Copy)]
pub struct LiveControl {
    pub channel: u8,
    pub number: u8,
    pub value: u8,
}

/// What reaches the audio thread from the keys and from MIDI hardware without waiting for
/// the screen.
pub struct LiveIn {
    pub notes: rtrb::Producer<LiveNote>,
    pub controls: rtrb::Producer<LiveControl>,
    pub clocks: rtrb::Producer<LiveClock>,
}

enum Command {
    /// Play from this tick: the song, or each module's own pattern round and round. With
    /// `count`, the beats in a bar and the note that gets a beat, the patterns are counted
    /// in from a tick before 0: a tone on each beat until they start.
    Play {
        from: Tick,
        song: bool,
        count: Option<(u32, u32)>,
    },
    Stop,
    /// Switches the metronome on, with the beats in a bar and the note that gets a beat for
    /// when the patterns play, or off.
    Metronome(Option<(u32, u32)>),
    /// Take a controller to a place, to be there in this many frames. A scene takes the
    /// controllers it has places for, in its own time.
    Control {
        id: Id,
        at: [f32; 2],
        frames: u32,
    },
    /// The user has taken hold of a controller and put it somewhere.
    Take {
        id: Id,
        at: [f32; 2],
    },
    /// Notes that say when they were played are heard one block after that, to the frame,
    /// or else at the start of the next block.
    Even(bool),
    /// The fill button is held, or let go: cells with the condition FIL play while it is.
    Fill(bool),
    /// A control of MIDI hardware has to catch up with a value before it moves it.
    SoftTakeover(bool),
    /// Everything plays this many times as fast as the tempo says.
    Nudge(f64),
    /// The outside clock starts and stops the song, or the patterns, and sets the tempo. With
    /// nothing here it is not listened to.
    FollowClock(Option<Follows>),
    /// The MIDI outputs are sent a clock while something plays.
    SendClock(bool),
    /// Every note stops.
    Panic,
    /// A sound that comes in from the sound card was played this many frames ago.
    Late(u32),
    /// What is recorded from now on, or nothing.
    Record(Option<RecordFrom>),
    /// A module is asked for one of the sounds it holds.
    Ask {
        module: Id,
        slot: u32,
    },
    /// One short click, to hear how late it comes back in.
    Click,
    /// The song plays from this tick with nothing in its lanes but what is launched.
    PlayLauncher(Tick),
    /// The song plays on past its end, or stops there again: it is being recorded into.
    PlayOn(bool),
    /// Plays the slots of a scene at once, or stops them: for an engine that follows another.
    Listen(Option<Id>),
    /// Starts the slot of a scene in a lane, or stops the lane.
    Launch {
        part: Id,
        scene: Option<Id>,
        timing: noot_doc::Timing,
    },
}

/// What an outside clock starts: the song or the patterns, with the blocks of the song or with
/// what is launched.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Follows {
    pub song: bool,
    pub launcher: bool,
}

/// What the audio thread tells everyone else.
#[derive(Default)]
pub struct Telemetry {
    /// The song position, in ticks, that the next block starts at.
    pub position: AtomicI64,
    pub playing: AtomicBool,
    /// Events left out because a module was sent more than `MAX_EVENTS` in one chunk.
    pub events_dropped: AtomicU32,
    /// Modules turned off because they failed.
    pub modules_failed: AtomicU32,
    /// How many plans the audio thread has taken up.
    pub plans: AtomicU32,
    /// How many times the song has stopped by itself at its end.
    pub song_ends: AtomicU32,
    /// How many times an outside clock has started or stopped it.
    pub clock_turns: AtomicU32,
    /// The tempo of the outside clock that is followed, as the bits of an `f32`, or 0.
    pub clock_tempo: AtomicU32,
    /// The number of the last preview the audio thread took up.
    pub(crate) preview: AtomicU32,
    /// The frame of its sample that the preview has got to, or -1 once it is over.
    pub(crate) preview_at: AtomicI64,
}

/// Memory for sound, taken once on a normal thread and used from the audio thread only.
struct Buffer {
    ptr: *mut f32,
    len: usize,
}

unsafe impl Send for Buffer {}
unsafe impl Sync for Buffer {}

impl Buffer {
    #[allow(clippy::disallowed_macros)]
    fn new(len: usize) -> Self {
        Self { ptr: Box::into_raw(vec![0f32; len].into_boxed_slice()) as *mut f32, len }
    }

    fn at(&self, offset: usize) -> *mut f32 {
        assert!(offset <= self.len);
        unsafe { self.ptr.add(offset) }
    }
}

impl Drop for Buffer {
    fn drop(&mut self) {
        unsafe { drop(Box::from_raw(std::ptr::slice_from_raw_parts_mut(self.ptr, self.len))) }
    }
}

/// One module while it is in the project. Plans come and go; the module, its buffers and its
/// sound carry on from one plan to the next.
struct Cell {
    table: &'static ModuleTable,
    instance: UnsafeCell<Instance>,
    /// The same instance, for the main thread.
    handle: Handle,
    /// One buffer per port, `channels * MAX_CHUNK` samples each: inputs first, then outputs.
    /// A port with several channels holds them one after another, `frames` samples each.
    buffer: Buffer,
    inputs: Box<[*const f32]>,
    outputs: Box<[*mut f32]>,
    /// How much of `buffer` is inputs.
    inputs_len: usize,
    events: UnsafeCell<Vec<Event>>,
    /// For a note effect: the notes it sent out in this chunk, with room for `MAX_EVENTS`.
    sent: Option<UnsafeCell<Vec<Event>>>,
    /// What a MIDI out module has sounding on the hardware.
    sounding: UnsafeCell<midi::Sounding>,
    /// From 0, the module's own sound, to 1, its input passed straight through.
    bypassed: UnsafeCell<f32>,
    failed: AtomicBool,
    /// The level of what it puts out: its volume, on the way to where it is set.
    level: UnsafeCell<f32>,
    /// The loudest sample of each side since it was last read, as the bits of an f32.
    peak: [AtomicU32; 2],
    /// How long the module took in the last chunk, in nanoseconds.
    took: AtomicU32,
    /// The longest `process` took since it was last read, in millionths of the chunk's time.
    load: AtomicU32,
    /// How many frames late the module says its output is.
    latency: u32,
    /// The first input of a late module, held back by as much as the module is late: what
    /// is passed through when the module is bypassed, so that it stays in time with the rest.
    dry: Option<UnsafeCell<Line>>,
    /// Its parameters. They outlive the plan, so that what a pattern wrote into one is still
    /// there when the project changes.
    slots: UnsafeCell<Slots>,
    /// What it was given for each parameter in the last chunk, as the bits of an f32. Not a
    /// number until the first chunk. For the screen.
    values: Box<[AtomicU32]>,
    /// One value for each meter among the parts of the module, which it writes in each chunk.
    read: UnsafeCell<Box<[f32]>>,
    /// The most each of those meters has read since it was last asked for, as the bits of an
    /// f32. For a table of wave shapes it is where the module was in its last chunk. For
    /// the screen.
    meters: Box<[AtomicU32]>,
    /// For a module that plays a long file: where it is in the file, and the sound of each
    /// chunk.
    player: Option<UnsafeCell<stream::Player>>,
    /// For a module whose wave is drawn: the lowest and the highest its first output has
    /// been since they were last asked for, as the bits of an f32. For the screen.
    swing: Option<[AtomicU32; 2]>,
}

/// The parameters of a module as the audio thread holds them: one of each for each parameter.
struct Slots {
    /// What the project had it set to when the audio thread last looked.
    set: Box<[f32]>,
    /// Its base value: what the project or a pattern wrote last.
    base: Box<[f32]>,
    /// What the module is given: the base value, moved by the control links.
    given: Box<[f32]>,
}

// Everything behind an UnsafeCell or a pointer is touched by the audio thread alone.
unsafe impl Send for Cell {}
unsafe impl Sync for Cell {}

/// What a link has got to. It outlives the plan, so that a link carries on from where it was
/// when the project changes.
struct LinkCell {
    state: UnsafeCell<LinkState>,
    /// The gate is shut. For the screen.
    shut: AtomicBool,
    /// Holds the sound back, where another way into the same module is later than this one.
    line: Option<UnsafeCell<Line>>,
}

/// Holds sound back by a number of frames.
struct Line {
    /// The frames that are being held, each side in a ring of its own.
    kept: Box<[f32]>,
    at: usize,
    /// The frames that come out in this chunk.
    out: Box<[f32]>,
}

impl Line {
    /// Holds sound of this many channels back by `held` frames.
    #[allow(clippy::disallowed_macros)]
    fn new(held: usize, channels: usize) -> Self {
        Self { kept: vec![0.0; held * channels].into(), at: 0, out: vec![0.0; MAX_CHUNK * channels].into() }
    }

    /// Takes in the next frames of a link and gives back the frames from as long ago as it
    /// holds them.
    fn through(&mut self, from: &[f32], frames: usize, channels: usize) -> &[f32] {
        let Line { kept, at, out } = self;
        let held = kept.len() / channels;
        for side in 0..channels {
            let (ring, mut at) = (&mut kept[side * held..(side + 1) * held], *at);
            for i in 0..frames {
                out[side * frames + i] = std::mem::replace(&mut ring[at], from[side * frames + i]);
                at = (at + 1) % held;
            }
        }
        *at = (*at + frames) % held;
        &out[..channels * frames]
    }

    /// Gives the frames from as long ago as it holds them, before the frames of now are
    /// there: `keep` takes those in afterwards. It holds no less than a chunk.
    fn earlier(&mut self, frames: usize, channels: usize) -> &[f32] {
        let Line { kept, at, out } = self;
        let held = kept.len() / channels;
        for side in 0..channels {
            for i in 0..frames {
                out[side * frames + i] = kept[side * held + (*at + i) % held];
            }
        }
        &out[..channels * frames]
    }

    /// Takes in the frames of a chunk whose place `earlier` has given away.
    fn keep(&mut self, from: &[f32], frames: usize, channels: usize) {
        let held = self.kept.len() / channels;
        for side in 0..channels {
            for i in 0..frames {
                self.kept[side * held + (self.at + i) % held] = from[side * frames + i];
            }
        }
        self.at = (self.at + frames) % held;
    }
}

struct LinkState {
    /// On its way to the level the plan asks for.
    level: Level,
    /// The loudest the sound has been lately. The gate goes by this, so that it does not
    /// shut each time a low note crosses zero.
    heard: f32,
    /// How far open the gate is, from 0 to 1.
    gate: f32,
    /// How far the limiter or compressor is turning the sound down, in dB.
    down: f32,
    /// How many frames a new link stays silent before it fades in: as long as its sound
    /// takes to get through what is late before it. Fading in sooner would bring the sound
    /// in part of the way up, with a click.
    wait: usize,
}

impl LinkCell {
    /// A link of this many channels whose sound is held back by `held` frames, and reaches
    /// the end of the link `late` frames late in all.
    fn new(held: usize, late: usize, channels: usize) -> Self {
        let state = LinkState { level: Level::NONE, heard: 0.0, gate: 1.0, down: 0.0, wait: late };
        let line = (held > 0).then(|| UnsafeCell::new(Line::new(held, channels)));
        Self { state: UnsafeCell::new(state), shut: AtomicBool::new(false), line }
    }
}

unsafe impl Send for LinkCell {}
unsafe impl Sync for LinkCell {}

struct Node {
    id: Id,
    cell: Arc<Cell>,
    /// The links that feed this node.
    links: Range<usize>,
    /// What the project has each parameter set to.
    params: Box<[f32]>,
    /// The settings that are held in beats.
    beats: Box<[InBeats]>,
    /// The parameters that control links move.
    moved: Box<[Moved]>,
    samples: Box<[RawSample]>,
    /// The loop of the sample in each slot.
    loops: Box<[RawLoop]>,
    /// The slices of the sample in each slot, and what they point at.
    slices: Box<[RawSlices]>,
    _slices: Box<[Box<[u32]>]>,
    /// The zones of the sample in each slot, and what they point at.
    zones: Box<[RawZones]>,
    _zones: Box<[Box<[f64]>]>,
    /// What was read from the text in each text slot, and what that points at. Empty for a
    /// module with no text slots.
    text: Box<[RawSung]>,
    _text: Box<[Box<[f64]>]>,
    /// The text slot that each track of its patterns sings.
    sings: Box<[u32]>,
    /// For each text slot: whether each note sings one syllable of it.
    by_note: Box<[bool]>,
    /// Keeps what `samples` points at.
    _samples: Box<[Arc<Sample>]>,
    /// The long file it plays, as far as it is in memory.
    file: Option<Arc<stream::Stream>>,
    /// What was found in the recording that it sings again.
    voice: Option<(RawVoice, Arc<compile::SungAgain>)>,
    /// The pieces of the voice bank of a module that sings with one, with what keeps them.
    pieces: Option<(RawPieces, Arc<crate::bank::Made>)>,
    /// It is told where in its pattern it is.
    placed: bool,
    /// What it plays in pattern mode.
    pattern: Option<Arc<Events>>,
    /// What it plays in song mode, in the order they play.
    blocks: Box<[SongBlock]>,
    bypass: bool,
    /// The level that what it puts out is set to.
    gain: f32,
    /// The level of each side by its pan: for its meter, and for a recording of it.
    sides: [f32; 2],
    /// The nodes that note links lead to from here: each is played what this one is played,
    /// or what this one sends out if it `sends`. They come later in the run order.
    notes_to: Box<[usize]>,
    /// The module or the group whose patterns it plays.
    part: Option<Id>,
    /// It is the first of the nodes that play that part.
    leads: bool,
    /// On the first of the nodes that play one part: the others. Each is played what the
    /// part has and what is played by hand, but not what comes along a note link. They come
    /// later in the run order.
    with: Box<[usize]>,
    /// It is a note effect that is not bypassed: the notes it sends out go along its note
    /// links, and the notes it is played do not.
    sends: bool,
    /// A note link leads here, or it is played along with the first that plays its part.
    takes_notes: bool,
    /// What it is played goes out to the MIDI hardware, on the channel of its first setting.
    midi_out: bool,
    /// What comes in at its first input has come in from the sound card.
    hears: bool,
    /// For an effects loop: see `RawProcess::behind`.
    behind: u32,
}

/// Has a module let go of every note.
const ALL_OFF: Event = Event { offset: 0, kind: ALL_NOTES_OFF, note: 0, step: 0, pitch: 0.0, velocity: 0.0 };

/// Comes just before a note of a pattern whose track was given another text slot: that slot is in
/// `step`. It is for the engine alone, and no module is sent it.
const OTHER_SLOT: u32 = u32::MAX;

/// Set in the number of a note that was passed on along a note link.
const PASSED_ON: u32 = 1 << 30;

/// The bits of a note number of a pattern that hold the number of the track.
const TRACK: u32 = 0xFFFF;
/// The lowest of the bits above those, which say which one module plays the track. With none
/// of them set, every module that plays the part does.
const ONLY: u32 = 1 << 16;

/// A track that this module plays alone, as a part of a note number. It is made of the id, so
/// that the notes of a track keep their numbers from one plan to the next.
fn only(module: Id) -> u32 {
    (module % 0x3FFF + 1) as u32 * ONLY
}

/// The number of a note that the module `from` passes on. It is made of the two together, so
/// that a module's own notes and the ones each other module passes on are kept apart, and so
/// that a note off finds its note on when the modules have changed in between.
fn passed_on(from: Id, note: u32) -> u32 {
    let mixed = (from as u32).wrapping_mul(0x9E37_79B1) ^ note.wrapping_mul(0x85EB_CA6B);
    PASSED_ON | (mixed ^ mixed >> 15) & (PASSED_ON - 1)
}

/// Puts events in the order of their frames, and leaves those at the same frame in the order
/// they were in. In place, so nothing is allocated.
fn in_order(events: &mut [Event]) {
    for i in 1..events.len() {
        let mut at = i;
        while at > 0 && events[at - 1].offset > events[at].offset {
            events.swap(at - 1, at);
            at -= 1;
        }
    }
}

/// A time setting that follows the tempo.
struct InBeats {
    param: usize,
    beats: f32,
    /// The least and the most the module takes for it, in milliseconds.
    range: (f32, f32),
}

/// A parameter that control links move.
struct Moved {
    param: usize,
    links: Box<[ControlLink]>,
}

/// A control link as the audio thread reads it.
struct ControlLink {
    /// The output it follows. The first frame of a chunk is its value for the chunk.
    from: *const f32,
    /// The ends of the way it can take the parameter, as places on the knob from 0 to 1.
    low: f32,
    high: f32,
    multiplier: f32,
    curve: Curve,
}

/// A block of the song as the audio thread plays it.
struct SongBlock {
    start: Tick,
    end: Tick,
    /// Where the pattern would begin if the block's start had not been trimmed.
    origin: Tick,
    events: Arc<Events>,
    /// No block follows straight on, so the notes are let go where this one ends.
    last: bool,
}

struct Link {
    from: *const f32,
    to: *mut f32,
    channels: usize,
    /// The level it is heading for: the volumes and the pans together.
    gain: Level,
    stages: Stages,
    cell: Arc<LinkCell>,
    /// It brings back to an effects loop what the loop sent out: its sound is that of the
    /// chunk before, which its line has kept.
    back: bool,
}

/// What becomes of the two sides of a sound on its way along a link.
#[derive(Clone, Copy, PartialEq)]
struct Level {
    /// How much of each side stays on its side.
    sides: [f32; 2],
    /// How much of the left is moved over to the right, and of the right to the left.
    over: [f32; 2],
}

impl Level {
    const NONE: Level = Level { sides: [0.0; 2], over: [0.0; 2] };

    /// This and then another, as one.
    fn then(self, next: Level) -> Level {
        let ([l, r], [lr, rl]) = (self.sides, self.over);
        let ([nl, nr], [nlr, nrl]) = (next.sides, next.over);
        Level { sides: [l * nl + lr * nrl, r * nr + rl * nlr], over: [l * nlr + lr * nr, r * nrl + rl * nl] }
    }

    /// This level moved towards another, by no more than `frames` of a fade allow.
    fn toward(self, to: Level, frames: usize) -> Level {
        let step = |from: [f32; 2], to: [f32; 2]| [0, 1].map(|side| toward(from[side], to[side], frames));
        Level { sides: step(self.sides, to.sides), over: step(self.over, to.over) }
    }
}

/// The gate and the limiter or compressor of a link, as the audio thread needs them. The
/// sound goes through them in that order, before the volume and the pan. One that is off
/// has the settings that leave the sound alone.
#[derive(Clone, Copy)]
struct Stages {
    /// The gate is shut while the sound is below this. 0 is no gate.
    gate_level: f32,
    /// The share of the way the gate moves in a frame as it opens, and as it shuts.
    open: f32,
    shut: f32,
    /// How much of the loudest sound lately is still counted a frame later.
    fall: f32,
    /// What is over this many dB is turned down by `slope` of what it is over. A slope of 0
    /// is no limiter or compressor.
    threshold: f32,
    slope: f32,
    attack: f32,
    release: f32,
    /// Nothing gets past this. Only a limiter has one.
    ceiling: f32,
    /// How much louder everything is made after that. Only a compressor does it.
    makeup: f32,
}

impl Stages {
    #[allow(clippy::disallowed_methods)]
    fn new(gate: Option<noot_doc::Gate>, dynamics: Option<noot_doc::Dynamics>, rate: f32) -> Self {
        use noot_dsp::{approach, db_to_gain};
        let (threshold, slope, attack, ceiling, makeup) = match dynamics {
            Some(noot_doc::Dynamics::Limiter { ceiling }) => (ceiling, 1.0, 0.05, 10f32.powf(ceiling / 20.0), 1.0),
            Some(noot_doc::Dynamics::Compressor { threshold, ratio, makeup }) => {
                (threshold, 1.0 - 1.0 / ratio.max(1.0), 10.0, f32::INFINITY, db_to_gain(makeup))
            }
            None => (0.0, 0.0, 10.0, f32::INFINITY, 1.0),
        };
        Self {
            gate_level: gate.map_or(0.0, |gate| db_to_gain(gate.level)),
            open: approach(1.0, rate),
            shut: approach(gate.map_or(1.0, |gate| gate.release), rate),
            fall: 1.0 - approach(100.0, rate),
            threshold,
            slope,
            attack: approach(attack, rate),
            release: approach(150.0, rate),
            ceiling,
            makeup,
        }
    }
}

/// A finished description of the graph. The audio thread runs it and never sees the document.
pub struct Plan {
    /// In the order they run.
    nodes: Box<[Node]>,
    /// Runs of nodes that do not depend on each other.
    levels: Box<[Range<usize>]>,
    /// Grouped by the node they feed. The links into the sound card come last.
    links: Box<[Link]>,
    /// The tempo the song starts at, and the tempo of pattern mode.
    tempo: f64,
    /// The changes of tempo along the song, in order: where, and the new tempo.
    tempos: Box<[(Tick, f64)]>,
    /// The time signatures of the song, in order, for the metronome.
    bars: Box<[metronome::Bars]>,
    /// The notes of the keys of the song, in order: where each starts, and `Scale::notes`.
    scales: Box<[(Tick, u32)]>,
    /// Where the last block of the song ends. Song mode stops there.
    song_end: Tick,
    /// The stretches of the song that have a chord, in order: where each starts and ends,
    /// and which of the chords of the song it is.
    chords: Box<[(Tick, Tick, usize)]>,
    /// The stretch of the song that plays round and round.
    loop_region: Option<(Tick, Tick)>,
    /// The control map: the controllers of the project.
    controls: Box<[control::Control]>,
    /// The controls of MIDI hardware that were learned.
    learned: Box<[control::Learned]>,
    /// The blocks of the lanes that belong to no module: the views of the controller editor,
    /// whose patterns move controllers.
    views: Box<[SongBlock]>,
    /// The automation tracks of the song: the node whose setting each moves, and its line.
    automation: Box<[(usize, noot_doc::Line)]>,
    /// What the launcher has for each lane.
    launcher: Box<[launcher::Lane]>,
    /// The links of the plan before this one that this plan does not have. They are faded
    /// out before this plan is taken up.
    fade: Box<[usize]>,
    /// The links that bring back to an effects loop what it sent out.
    back: Box<[usize]>,
}

unsafe impl Send for Plan {}

impl Plan {
    /// How many frames the song takes to reach a place, at the tempos it has on the way.
    /// Below 0 for a place before the start of the song.
    fn frames_at(&self, tick: Tick, rate: f64) -> f64 {
        let frames = |ticks: Tick, tempo: f64| ticks as f64 / TICKS_PER_BEAT as f64 * 60.0 / tempo * rate;
        let (mut total, mut from, mut tempo) = (0.0, 0, self.tempo);
        for &(at, next) in self.tempos.iter().filter(|(at, _)| *at < tick) {
            total += frames(at - from, tempo);
            (from, tempo) = (at, next);
        }
        total + frames(tick - from, tempo)
    }
}

/// A pattern as the audio thread plays it: a looping list of events, already in order.
struct Events {
    /// The module that plays it.
    module: Id,
    length: Tick,
    /// Each track sounds one note at a time, and this is the number of that note: that of the
    /// track, with `only` the module that plays it if one does.
    notes: Box<[u32]>,
    events: Box<[PatternEvent]>,
    /// What its parameter columns write, in order.
    writes: Box<[Write]>,
    /// The lines drawn in it, that settings of its module follow.
    lines: Box<[noot_doc::Line]>,
    /// An effect in it gives the notes of a track another text slot.
    words: bool,
    /// For a pattern whose notes change with the chords: what each of its notes becomes
    /// under each chord of the song, note after note. Empty for one that plays as written.
    heard: Box<[Step]>,
}

/// A cell of a parameter column: at this tick the knob of a parameter goes to a place.
struct Write {
    tick: Tick,
    module: Id,
    param: usize,
    /// From 0, the bottom of the knob's travel, to 1.
    knob: f32,
}

struct PatternEvent {
    tick: Tick,
    kind: u32,
    note: u32,
    step: i32,
    velocity: f32,
    /// What the fine tune of the cell does to the pitch of the step: 1 leaves it alone.
    bend: f64,
    /// Where in `Events::heard` the notes that this note becomes begin: one for each chord
    /// of the song.
    heard: usize,
    /// The row of its cell. Everything a cell holds plays, or does not, together.
    row: u32,
    /// How often its cell plays, in a hundred: 100 is every time.
    chance: u8,
    condition: Option<noot_doc::Condition>,
}

/// What decides whether a cell with a chance or a condition plays.
#[derive(Clone, Copy, Default)]
struct Luck {
    /// Other choices each time play starts and each time the loop of the song comes round,
    /// and the same in every pass of a render.
    seed: u64,
    /// The fill button is held.
    fill: bool,
}

impl Luck {
    /// Whether what a cell holds plays the `round`th time its pattern comes round, counted
    /// from 0. Every event of the cell gets the same answer.
    fn plays(self, module: Id, e: &PatternEvent, round: i64) -> bool {
        if e.condition.is_some_and(|condition| !condition.plays(round, self.fill)) {
            return false;
        }
        if e.chance >= 100 {
            return true;
        }
        // A number from which cell this is and which time round, well mixed.
        let cell = module.rotate_left(40) ^ ((e.note as u64) << 32) ^ e.row as u64;
        let mut x = self.seed.wrapping_mul(0xD6E8_FEB8_6659_FD93) ^ cell;
        x = (x ^ (round as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)).wrapping_add(0x9E37_79B9_7F4A_7C15);
        x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        (x ^ (x >> 31)) % 100 < e.chance as u64
    }
}

pub struct Engine {
    plan: Box<Plan>,
    /// The next plan, while the links it drops are fading out.
    next: Option<Box<Plan>>,
    /// The last plan, until there is room to hand it back.
    old: Option<Box<Plan>>,
    plans: rtrb::Consumer<Box<Plan>>,
    retired: rtrb::Producer<Box<Plan>>,
    commands: rtrb::Consumer<Command>,
    /// A sample to let the user hear, or nothing, to stop the one that is sounding.
    previews: rtrb::Consumer<Option<preview::Preview>>,
    preview: Option<preview::Voice>,
    metronome: Option<metronome::Metronome>,
    /// The tones that count the patterns in, where they were started from before 0.
    count: Option<metronome::Metronome>,
    notes: rtrb::Consumer<LiveNote>,
    /// The notes played by hand, with where the song was, on their way to whoever records them.
    played: rtrb::Producer<Played>,
    controls: rtrb::Consumer<LiveControl>,
    /// The notes played by hand that this block acts on, each with the frame of the block
    /// it is heard at.
    live: Vec<(usize, LiveNote)>,
    /// See `Command::Even`.
    even: bool,
    /// When this block starts, if the sound card said.
    now: Option<u64>,
    /// The frames of this block that have been made.
    made: usize,
    /// When the first frame of this block is heard, where blocks have a time.
    heard_at: Option<u64>,
    /// The messages for the MIDI outputs.
    midi: rtrb::Producer<MidiMessage>,
    /// What the sound card is sent, for the meters to look at.
    tap: rtrb::Producer<f32>,
    /// What every sound card output adds into.
    main: Arc<Buffer>,
    clock: SongClock,
    /// Where the last block started in the song.
    from: f64,
    /// The tempo the clock is running at.
    tempo: f64,
    playing: bool,
    /// The frames that have gone by with nothing playing.
    idle: u64,
    /// The song has started or jumped, and the modules have yet to be told where it is.
    moved: bool,
    /// The tempo has changed, and the modules have yet to be told.
    tempo_turned: bool,
    /// How many times as fast as the tempo says everything plays.
    nudge: f64,
    /// How fast the clock runs: the tempo, or a little more or less to stay with an outside clock.
    speed: f64,
    clocks: rtrb::Consumer<LiveClock>,
    /// The outside clock, and what it starts.
    follower: Option<(outside::Follower, Follows)>,
    pace: Option<outside::Pace>,
    sender: outside::Sender,
    /// The threads that help this one.
    crew: Option<Crew>,
    soft_takeover: bool,
    /// Playing the song, not each module's own pattern.
    song: bool,
    luck: Luck,
    rate: f64,
    tuning: Tuning,
    telemetry: Arc<Telemetry>,
    /// The long files that are read ahead. The audio thread uses it only where it `waits`.
    disk: disk::ReadAhead,
    /// No sound card runs: where a long file is not in memory, it is read on the spot.
    waits: bool,
    /// What comes in from the sound card in this chunk: the left side, then the right.
    ears: Box<[f32]>,
    /// How many frames ago it was played.
    late: u32,
    recorder: recorder::Recorder,
    /// How much of the click is still to come, in frames.
    click: usize,
    /// The song plays what is launched, and not its blocks.
    launcher: bool,
    /// The song does not stop at its end.
    plays_on: bool,
    /// The lanes that have had a pattern launched. There is room for `MOST_LANES`.
    lanes: Vec<launcher::State>,
    launched: rtrb::Producer<Launched>,
}

unsafe impl Send for Engine {}

impl Engine {
    /// As `process_with`, for a block that starts at `now`, in nanoseconds on the clock that
    /// the notes played by hand are timed by.
    pub fn process_at(&mut self, sound_in: &[f32], out: &mut [f32], now: u64) {
        self.now = Some(now);
        self.process_with(sound_in, out);
    }

    /// Fills `out` (left and right samples in turn) with the next block of sound.
    pub fn process(&mut self, out: &mut [f32]) {
        self.process_with(&[], out);
    }

    /// As `process`, with what has come in from the sound card: left and right samples in
    /// turn. Where there is less of it than of `out`, the rest is silence.
    pub fn process_with(&mut self, mut sound_in: &[f32], out: &mut [f32]) {
        // A plan that was sent before a command is taken up before it, where nothing has to
        // fade out first.
        self.change_plan();
        while let Ok(command) = self.commands.pop() {
            match command {
                Command::Play { from, song, count } => {
                    self.play(from, Follows { song, launcher: false });
                    self.count = count.map(|(beats, unit)| metronome::Metronome::count_in(from, beats, unit));
                    self.leave_clock(None);
                }
                Command::PlayLauncher(from) => {
                    self.play(from, Follows { song: true, launcher: true });
                    self.leave_clock(None);
                }
                Command::PlayOn(on) => self.plays_on = on,
                Command::FollowClock(follows) => {
                    let follower = self.follower.take().map(|(follower, _)| follower).unwrap_or_default();
                    self.follower = follows.map(|follows| (follower, follows));
                    if follows.is_none() {
                        self.pace = None;
                        self.telemetry.clock_tempo.store(0, Relaxed);
                    }
                }
                Command::SendClock(on) => self.sender.on = on,
                Command::Launch { part, scene, timing } => self.launch(part, scene, timing),
                Command::Listen(scene) => self.listen(scene),
                Command::Stop => {
                    self.playing = false;
                    self.all_notes_off();
                }
                Command::Metronome(None) => self.metronome = None,
                Command::Metronome(Some((beats, unit))) => match &mut self.metronome {
                    Some(metronome) => metronome.bars = (0, beats, unit),
                    None => self.metronome = Some(metronome::Metronome::new(beats, unit)),
                },
                Command::Control { id, at, frames } => control::start(&self.plan, id, at, frames, self.rate),
                Command::Take { id, at } => control::take(&self.plan, id, at),
                Command::Even(even) => self.even = even,
                Command::Fill(fill) => self.luck.fill = fill,
                Command::SoftTakeover(on) => self.soft_takeover = on,
                Command::Nudge(by) => self.nudge = by,
                Command::Panic => {
                    self.all_notes_off();
                    // "All notes off" on each channel of the hardware, whoever started them.
                    for channel in 0..16 {
                        let _ = self.midi.push(MidiMessage { at: 0, bytes: [0xB0 | channel, 123, 0] });
                    }
                }
                Command::Late(frames) => self.late = frames,
                Command::Record(from) => self.recorder.record(from),
                Command::Ask { module, slot } => self.recorder.ask(module, slot),
                Command::Click => self.click = (self.rate * CLICK_SECONDS) as usize,
            }
            self.telemetry.playing.store(self.playing, Relaxed);
        }
        while let Ok(next) = self.previews.pop() {
            match (next, &mut self.preview) {
                (Some(next), _) => {
                    let serial = next.serial;
                    self.telemetry.preview_at.store(next.frames.start as i64, Relaxed);
                    // The one before is let go of here, and never freed here: the controller
                    // holds on to it until it has been told of this one.
                    self.preview = Some(preview::Voice::new(next));
                    self.telemetry.preview.store(serial, Relaxed);
                }
                (None, Some(voice)) => voice.stop(),
                (None, None) => {}
            }
        }
        while let Ok(moved) = self.controls.pop() {
            control::hear(&self.plan, moved, self.soft_takeover, self.rate);
        }
        let (in_block, now) = (out.len() / CHANNELS, self.now.take());
        // The sound card plays a block about a block's length after it asks for it.
        self.heard_at = now.map(|now| now + (in_block as f64 / self.rate * 1e9) as u64);
        self.follow_clock(in_block);
        if !self.playing {
            let at = self.heard_at.unwrap_or(0);
            self.sender.stop(|bytes| {
                let _ = self.midi.push(MidiMessage { at, bytes });
            });
        }
        while let Ok(live) = self.notes.pop() {
            // The block before this one started a block's length before `now`. A note that
            // came so far into that block is heard as far into this one.
            let frame = match (live.at, now) {
                (Some(at), Some(now)) if self.even => {
                    let before = now.saturating_sub((in_block as f64 / self.rate * 1e9) as u64);
                    ((at.saturating_sub(before) as f64 * self.rate / 1e9) as usize).min(in_block.saturating_sub(1))
                }
                _ => 0,
            };
            let LiveNote { module, on, key, step, velocity, .. } = live;
            let at = match self.playing {
                true => self.clock.position_in(frame),
                false => (self.idle + frame as u64) as f64 / self.rate * self.plan.tempo / 60.0 * TICKS_PER_BEAT as f64,
            };
            let timed = self.even && live.at.is_some() && now.is_some();
            let _ = self.played.push(Played { module, on, key, step, velocity, running: self.playing, at, timed });
            hold(&mut self.live, (frame, live));
        }
        (self.made, self.from) = (0, self.clock.position_in(0));
        let mut out = out;
        while !out.is_empty() {
            self.change_plan();
            let frames = self.frames_to_the_next_turn().min(out.len() / CHANNELS);
            let (block, rest) = out.split_at_mut(frames * CHANNELS);
            let (heard, later) = sound_in.split_at(sound_in.len().min(frames * CHANNELS));
            sound_in = later;
            self.ears.fill(0.0);
            for (i, frame) in heard.as_chunks::<CHANNELS>().0.iter().enumerate() {
                (self.ears[i], self.ears[frames + i]) = (frame[0], frame[1]);
            }
            self.chunk(frames);
            self.made += frames;
            let main = unsafe { std::slice::from_raw_parts(self.main.ptr, frames * CHANNELS) };
            for (i, frame) in block.as_chunks_mut::<CHANNELS>().0.iter_mut().enumerate() {
                frame[0] = main[i];
                frame[1] = main[frames + i];
            }
            for frame in block.as_chunks_mut::<CHANNELS>().0.iter_mut().take(self.click) {
                *frame = frame.map(|x| x + 0.5);
            }
            self.click = self.click.saturating_sub(frames);
            // Where the meters have fallen behind and there is no room, they miss this much.
            if let Ok(tap) = self.tap.write_chunk_uninit(block.len()) {
                tap.fill_from_iter(block.iter().copied());
            }
            out = rest;
        }
        if let Some(crew) = &self.crew {
            crew.rest();
        }
        self.live.clear();
    }

    /// Has a lane of the launcher start the slot of a scene, or stop.
    #[allow(clippy::disallowed_methods)]
    fn launch(&mut self, part: Id, scene: Option<Id>, timing: noot_doc::Timing) {
        if !(self.playing && self.launcher) {
            return;
        }
        let here = self.clock.position_in(0).round() as Tick;
        let bar = launcher::next_bar(&self.plan.bars, here);
        let at = self.lanes.iter().position(|state| state.part == part);
        if at.is_none() && self.lanes.len() < launcher::MOST_LANES {
            // There is room for it, set aside when the engine was made.
            self.lanes.push(launcher::State::new(part));
        }
        let Some(state) = self.lanes.iter_mut().find(|state| state.part == part) else { return };
        let lane = self.plan.launcher.iter().find(|lane| lane.part == part);
        let _ = self.launched.push(state.launch(lane, scene, here, timing, bar));
    }

    /// Plays every slot of a scene at once, from where in it the bar has got to, or nothing.
    fn listen(&mut self, scene: Option<Id>) {
        self.all_notes_off();
        self.lanes.clear();
        if !self.playing {
            self.clock.set_position(0);
            (self.playing, self.moved) = (scene.is_some(), true);
        }
        (self.launcher, self.song) = (true, true);
        let bar = self.bar_at(self.clock.position());
        let lanes = self.plan.launcher.iter().take(launcher::MOST_LANES);
        self.lanes.extend(lanes.filter_map(|lane| launcher::State::since(lane, scene?, bar)));
    }

    /// Starts at a place in the song. While it plays already this is a jump: what was sounding
    /// belongs to the place it left.
    fn play(&mut self, from: Tick, what: Follows) {
        if self.playing {
            self.all_notes_off();
        }
        self.clock.set_position(from);
        (self.playing, self.moved) = (true, true);
        (self.song, self.launcher) = (what.song, what.launcher);
        if what.launcher {
            self.lanes.clear();
        }
        self.count = None;
        self.luck.seed = self.luck.seed.wrapping_add(1);
    }

    /// Goes on from another place, with everything that plays.
    fn jump(&mut self, to: Tick) {
        self.clock.set_position(to);
        self.moved = true;
        self.all_notes_off();
        let bar = self.bar_at(self.clock.position());
        self.lanes.iter_mut().for_each(|lane| lane.start_again(bar));
    }

    /// The song has gone somewhere without the outside clock: this far, or anywhere.
    fn leave_clock(&mut self, by: Option<Tick>) {
        if let Some((follower, _)) = &mut self.follower {
            follower.moved(by);
        }
    }

    /// Does what the outside clock says, and works out how fast to play the next block to be
    /// heard in time with it.
    fn follow_clock(&mut self, frames: usize) {
        while let Ok(heard) = self.clocks.pop() {
            let Some((follower, follows)) = &mut self.follower else { continue };
            let follows = *follows;
            match follower.hear(heard) {
                Some(outside::Order::Play(from)) => self.play(from, follows),
                Some(outside::Order::Stop) => {
                    self.playing = false;
                    self.all_notes_off();
                }
                None => continue,
            }
            self.telemetry.playing.store(self.playing, Relaxed);
            self.telemetry.clock_turns.fetch_add(1, Relaxed);
        }
        let (Some((follower, _)), Some(heard_at)) = (&mut self.follower, self.heard_at) else { return };
        if !self.playing {
            self.pace = follower.tempo().map(|tempo| outside::Pace { tempo, speed: tempo });
        } else {
            match follower.steer(heard_at, frames as f64 / self.rate * 1e9, self.clock.position_in(0)) {
                Some(Ok(pace)) => self.pace = Some(pace),
                Some(Err(place)) => self.jump(place),
                None => self.pace = None,
            }
        }
        let tempo = self.pace.map_or(0.0, |pace| pace.tempo as f32);
        self.telemetry.clock_tempo.store(tempo.to_bits(), Relaxed);
    }

    /// Has the modules that can run at the same time run on these threads as well as on the one
    /// that asks for the sound, where that saves time.
    pub fn set_crew(&mut self, crew: Crew) {
        self.crew = Some(crew);
    }

    /// Goes along with another engine that has just played a block, for what is heard on the
    /// headphones: the next block of this one is of the same place in the song. While the other
    /// plays nothing, what is listened to goes on by itself.
    pub fn follow(&mut self, other: &Engine) {
        (self.nudge, self.pace) = (other.nudge, other.pace);
        if !other.playing {
            self.playing &= !self.lanes.is_empty();
            return;
        }
        (self.launcher, self.song) = (true, other.song);
        let off = (other.from - self.clock.position_in(0)).abs();
        if self.playing && off <= 1.0 {
            return;
        }
        let jumps = !self.playing || off > TICKS_PER_BEAT as f64 / 8.0;
        let at = other.from.round() as Tick;
        self.playing = true;
        match jumps {
            true => self.jump(at),
            false => self.clock.set_position(at),
        }
    }

    /// Where the bar that a place in the song is in starts.
    fn bar_at(&self, at: Tick) -> Tick {
        let bar = self.where_the_song_is(Some(at)).bar;
        (bar * TICKS_PER_BEAT as f64).round() as Tick
    }

    fn all_notes_off(&self) {
        let off = Event { offset: 0, kind: ALL_NOTES_OFF, note: 0, step: 0, pitch: 0.0, velocity: 0.0 };
        for node in self.plan.nodes.iter() {
            self.send(&node.cell, off);
        }
    }

    /// How many frames can be played in one go: up to the end of the loop, or the next change
    /// of tempo. At the end of the loop this takes the song back to its start, and lets go of
    /// the notes of the blocks it leaves; notes held by hand carry on. It also sets the clock
    /// to the tempo of the place the song has got to.
    fn frames_to_the_next_turn(&mut self) -> usize {
        let song = self.playing && self.song;
        let region = self.plan.loop_region.filter(|_| song && !self.launcher);
        if let Some(region) = region {
            self.go_round(region);
        }
        // Pattern mode keeps to the tempo the song starts at.
        let now = self.clock.position();
        let tempos = if song { &self.plan.tempos[..] } else { &[] };
        let tempo = tempos.iter().rev().find(|(tick, _)| *tick <= now).map_or(self.plan.tempo, |(_, tempo)| *tempo);
        let next = tempos.iter().find(|(tick, _)| *tick > now).map(|(tick, _)| *tick);
        // An outside clock sets the tempo in place of the song. The modules are not told of
        // every small turn of it: an echo that is held in beats would waver.
        let (tempo, speed, turned) = match self.pace {
            Some(pace) => (pace.tempo, pace.speed, (pace.tempo / self.tempo - 1.0).abs() > 0.003),
            None => (tempo * self.nudge, tempo * self.nudge, tempo * self.nudge != self.tempo),
        };
        if turned {
            (self.tempo, self.tempo_turned) = (tempo, true);
        }
        if speed != self.speed {
            self.speed = speed;
            self.clock.set_tempo(speed, self.rate);
            // At a higher speed the end of the loop can be on this frame, where it was on the
            // next one a moment ago.
            if let Some(region) = region {
                self.go_round(region);
            }
        }
        let mut frames = MAX_CHUNK as i64;
        // Past the loop already, it plays on from where it is.
        if let Some(until) = region.map(|(_, end)| self.clock.frames_until(end)).filter(|until| *until > 0) {
            frames = frames.min(until);
        }
        if let Some(next) = next {
            frames = frames.min(self.clock.frames_to(next).max(1));
        }
        frames as usize
    }

    /// With the end of the loop on this frame, takes the song back to the start of the loop.
    fn go_round(&mut self, (start, end): (Tick, Tick)) {
        if self.clock.frames_until(end) != 0 {
            return;
        }
        for node in self.plan.nodes.iter() {
            for block in node.blocks.iter().filter(|block| block.start < end && end <= block.end) {
                self.let_go(&node.cell, &block.events, None, 0);
            }
        }
        self.clock.set_position(start);
        self.leave_clock(Some(start - end));
        self.moved = true;
        self.luck.seed = self.luck.seed.wrapping_add(1);
    }

    /// Lets go of the note each track of a pattern may be sounding. With a pattern that
    /// plays on from there, only the tracks that it does not have: on the others the note
    /// rings on until that pattern has another note or ends.
    fn let_go(&self, cell: &Cell, pattern: &Events, next: Option<&Events>, offset: u32) {
        let goes_on = |note: &u32| next.is_some_and(|next| next.notes.contains(note));
        for &note in pattern.notes.iter().filter(|note| !goes_on(note)) {
            self.send(cell, Event { offset, kind: NOTE_OFF, note, step: 0, pitch: 0.0, velocity: 0.0 });
        }
    }

    /// A module that was played along a note link that the new plan does not have, or that
    /// plays another part now, lets go of every note: the note offs would not reach it any more.
    fn let_go_of_passed_on(&self, old: &Plan) {
        let now = &self.plan.nodes;
        for from in old.nodes.iter() {
            for to in from.notes_to.iter().map(|&to| &old.nodes[to]) {
                // A note effect that was bypassed, or is no longer, plays other notes now.
                let mut still = now.iter().filter(|node| node.id == from.id && node.sends == from.sends);
                if !still.any(|node| node.notes_to.iter().any(|&at| now[at].id == to.id)) {
                    self.send(&to.cell, ALL_OFF);
                }
            }
            if from.part.is_some() && now.iter().any(|node| node.id == from.id && node.part != from.part) {
                self.send(&from.cell, ALL_OFF);
            }
        }
    }

    fn send(&self, cell: &Cell, event: Event) {
        if !add(unsafe { &mut *cell.events.get() }, event) {
            self.telemetry.events_dropped.fetch_add(1, Relaxed);
        }
    }

    /// Takes up the next plan once the links it drops have faded out, and hands the old one
    /// back to be freed on a normal thread.
    fn change_plan(&mut self) {
        if let Some(old) = self.old.take()
            && let Err(rtrb::PushError::Full(old)) = self.retired.push(old)
        {
            self.old = Some(old);
        }
        if self.next.is_none()
            && self.old.is_none()
            && let Ok(next) = self.plans.pop()
        {
            for &link in next.fade.iter() {
                self.plan.links[link].gain = Level::NONE;
            }
            self.next = Some(next);
        }
        let level = |link: &usize| unsafe { (*self.plan.links[*link].cell.state.get()).level };
        if self.next.as_ref().is_some_and(|next| next.fade.iter().all(|link| level(link) == Level::NONE)) {
            let next = self.next.take().unwrap();
            let old = std::mem::replace(&mut self.plan, next);
            self.let_go_of_passed_on(&old);
            // A MIDI out module that has gone leaves no note sounding on the hardware.
            let gone = |node: &&Node| node.midi_out && !self.plan.nodes.iter().any(|now| now.id == node.id);
            for node in old.nodes.iter().filter(gone) {
                let sounding = unsafe { &mut *node.cell.sounding.get() };
                sounding.play(&ALL_OFF, 0, |bytes| {
                    let _ = self.midi.push(MidiMessage { at: 0, bytes });
                });
            }
            self.old = Some(old);
            self.telemetry.plans.fetch_add(1, Relaxed);
        }
    }

    /// What the modules are told of the song at the start of a chunk.
    fn where_the_song_is(&self, at: Option<Tick>) -> Song {
        let here = at.unwrap_or_else(|| self.clock.position_in(0).round() as Tick);
        // The patterns go round in the bars that the song starts in.
        let until = if self.song { here.max(0) } else { 0 };
        let bar = self.plan.bars.iter().rfind(|(from, ..)| *from <= until);
        let (from, beats, unit) = bar.copied().unwrap_or((0, 4, 4));
        let length = TICKS_PER_BEAT * 4 * beats.max(1) as Tick / unit.max(1) as Tick;
        let bar = from + (here - from).div_euclid(length) * length;
        let beats = |ticks: Tick| ticks as f64 / TICKS_PER_BEAT as f64;
        Song {
            tempo: self.tempo,
            beat: beats(here),
            bar: beats(bar),
            bar_length: beats(length),
            playing: at.is_some() as u32,
        }
    }

    fn chunk(&mut self, frames: usize) {
        let at = self.playing.then(|| self.clock.position_in(0).round() as Tick);
        let song = self.where_the_song_is(at);
        self.recorder.song_at(at, self.moved);
        let ticks = self.playing.then(|| self.clock.advance(frames));
        self.idle += if self.playing { 0 } else { frames as u64 };
        if let Some(ticks) = &ticks {
            self.telemetry.position.store(ticks.end, Relaxed);
        }
        unsafe { std::slice::from_raw_parts_mut(self.main.ptr, CHANNELS * MAX_CHUNK) }.fill(0.0);
        self.recorder.hear(RecordFrom::SoundCard, &self.ears[..frames], &self.ears[frames..2 * frames], [1.0; 2]);
        self.recorder.not_there(|module| self.plan.nodes.iter().any(|node| node.id == module));
        // A song that has started or jumped tells every module where it now is, and one that
        // goes on at another tempo tells them that.
        let moved = ticks.is_some() && std::mem::take(&mut self.moved);
        if let Some(ticks) = &ticks {
            let turned = std::mem::take(&mut self.tempo_turned);
            self.sender.play(ticks.first..ticks.end, moved, |tick, bytes| {
                let frame = (self.made + ticks.offset(tick) as usize) as f64;
                let at = self.heard_at.map_or(0, |block| block + (frame / self.rate * 1e9) as u64);
                let _ = self.midi.push(MidiMessage { at, bytes });
            });
            let kind = if moved { Some(SONG_AT) } else { turned.then_some(TEMPO_AT) };
            let beats = ticks.first as f64 / TICKS_PER_BEAT as f64;
            for (kind, node) in kind.into_iter().flat_map(|kind| self.plan.nodes.iter().map(move |node| (kind, node))) {
                let at = Event { offset: 0, kind, note: 0, step: 0, pitch: beats, velocity: self.tempo as f32 };
                self.send(&node.cell, at);
            }
        }
        let plan = &*self.plan;
        // Whoever wrote last has the slot. A value that has changed in the project is the
        // user's doing, and what the patterns write in this chunk comes after it.
        for node in plan.nodes.iter() {
            let slots = unsafe { &mut *node.cell.slots.get() };
            for (i, set) in node.params.iter().enumerate() {
                if set.to_bits() != slots.set[i].to_bits() {
                    (slots.set[i], slots.base[i]) = (*set, *set);
                }
            }
        }
        control::step(plan, frames);
        // While the song plays, a setting with an automation track is where the line of its
        // track is in the middle of the chunk. What a pattern writes in this chunk comes after.
        if let Some(ticks) = ticks.as_ref().filter(|_| self.song) {
            let at = (ticks.first + (ticks.end - ticks.first) / 2).max(0);
            for (node, line) in plan.automation.iter() {
                let cell = &plan.nodes[*node].cell;
                if let (Some(knob), Some(param)) =
                    (line.at(at), cell.table.descriptor.params.as_slice().get(line.param))
                {
                    unsafe { (*cell.slots.get()).base[line.param] = value_at(param, knob) };
                }
            }
        }
        // What each lane of the launcher does in this chunk. A lane is nearly always one that
        // has a pattern started, so this is short.
        let mut turns: [launcher::Turn; launcher::MOST_LANES] = std::array::from_fn(|_| Default::default());
        if let Some(ticks) = ticks.as_ref().filter(|_| self.launcher) {
            for (n, (state, turn)) in self.lanes.iter_mut().zip(&mut turns).enumerate() {
                let lane = plan.launcher.iter().find(|lane| lane.part == state.part);
                // Another number for each lane and each place in the song, well mixed.
                let chance =
                    (self.luck.seed ^ ticks.first as u64 ^ (n as u64) << 48).wrapping_mul(0x9E37_79B9_7F4A_7C15);
                *turn = state.turn(lane, ticks.first..ticks.end, chance >> 33);
                if let Some(told) = turn.told {
                    let _ = self.launched.push(told);
                }
                let runs = turn.before.iter().chain(&turn.after);
                runs.for_each(|(events, origin, part)| write(plan, events, *origin, part.clone()));
            }
        }
        let launched = |part: Option<Id>| {
            let at = self.lanes.iter().position(|state| Some(state.part) == part).filter(|_| self.launcher);
            at.map(|at| &turns[at])
        };
        if let Some(ticks) = ticks.as_ref().filter(|_| !self.launcher) {
            for node in plan.nodes.iter() {
                if self.song {
                    for block in node.blocks.iter() {
                        let (from, to) = (block.start.max(ticks.first), block.end.min(ticks.end));
                        if from < to {
                            write(plan, &block.events, block.origin, from..to);
                        }
                    }
                } else if let Some(pattern) = node.pattern.as_ref().filter(|_| ticks.end > 0) {
                    // Before 0 the patterns are being counted in, and nothing of them plays.
                    write(plan, pattern, 0, ticks.first.max(0)..ticks.end);
                }
            }
            for block in plan.views.iter().filter(|_| self.song) {
                let (from, to) = (block.start.max(ticks.first), block.end.min(ticks.end));
                if from < to {
                    write(plan, &block.events, block.origin, from..to);
                }
            }
        }
        let fed = plan.nodes.last().map_or(0, |node| node.links.end);
        for level in plan.levels.iter() {
            // The sound of a module that the recorder asks for, and which module that is.
            let mut question = None;
            for (at, node) in plan.nodes[level.clone()].iter().enumerate() {
                let cell = &*node.cell;
                let events = unsafe { &mut *cell.events.get() };
                let mut dropped = 0;
                // A module that plays a recording along with its pattern is told where that is,
                // before the notes that start at the same place.
                let placed = node.with.iter().map(|to| &plan.nodes[*to]).chain([node]).filter(|node| node.placed);
                for (ticks, to) in ticks.iter().flat_map(|ticks| placed.clone().map(move |to| (ticks, to))) {
                    // `starts` says that the pattern was not playing it before.
                    let mut tell = |pattern: &Events, origin: Tick, from: Tick, starts: bool| {
                        let beats = |ticks: Tick| ticks as f64 / TICKS_PER_BEAT as f64;
                        let first = pattern.notes.iter().position(|n| *n < ONLY || n & !TRACK == only(to.id));
                        let event = Event {
                            offset: if from > ticks.first { ticks.offset(from) } else { 0 },
                            kind: PATTERN_AT,
                            note: first.unwrap_or(0) as u32,
                            step: (starts || moved) as i32,
                            pitch: beats(from - origin),
                            velocity: beats(pattern.length) as f32,
                        };
                        dropped += !add(unsafe { &mut *to.cell.events.get() }, event) as u32;
                        if event.step == 1
                            && let Some((jump, ago)) = jump_before(pattern, from - origin, to.id, self.luck)
                        {
                            let (step, velocity) = (jump.step, jump.velocity);
                            let jumped =
                                Event { kind: ROW_EFFECT, note: 0, step, pitch: beats(ago), velocity, ..event };
                            dropped += !add(unsafe { &mut *to.cell.events.get() }, jumped) as u32;
                        }
                    };
                    if self.launcher {
                        let turn = launched(node.part).filter(|_| node.leads);
                        for (run, starts) in
                            turn.into_iter().flat_map(|turn| [(&turn.before, false), (&turn.after, true)])
                        {
                            if let Some((pattern, origin, part)) = run {
                                tell(pattern, *origin, part.start, starts);
                            }
                        }
                    } else if self.song {
                        for block in node.blocks.iter() {
                            let from = block.start.max(ticks.first);
                            if from < block.end.min(ticks.end) {
                                tell(&block.events, block.origin, from, block.start >= ticks.first);
                            }
                        }
                    } else if let Some(pattern) = node.pattern.as_ref().filter(|_| ticks.end > 0) {
                        tell(pattern, 0, ticks.first.max(0), false);
                    }
                }
                match &ticks {
                    Some(ticks) if self.launcher => {
                        // The first of the modules that play a part is played its patterns.
                        if let Some(turn) = launched(node.part).filter(|_| node.leads) {
                            let mut play = |run: &Option<launcher::Run>, events: &mut Vec<Event>| {
                                let Some((pattern, origin, part)) = run else { return };
                                dropped += gather(
                                    pattern,
                                    *origin,
                                    part.clone(),
                                    ticks,
                                    &self.tuning,
                                    &plan.chords,
                                    self.luck,
                                    events,
                                );
                            };
                            play(&turn.before, events);
                            if let (Some(at), Some((pattern, ..))) = (turn.cut, &turn.before) {
                                for &note in pattern.notes.iter() {
                                    let offset = ticks.offset(at);
                                    add(events, Event { offset, kind: NOTE_OFF, note, ..ALL_OFF });
                                }
                            } else if turn.cut.is_some() {
                                add(events, ALL_OFF);
                            }
                            play(&turn.after, events);
                        }
                    }
                    Some(ticks) if self.song => {
                        for (n, block) in node.blocks.iter().enumerate() {
                            let (from, to) = (block.start.max(ticks.first), block.end.min(ticks.end));
                            if from < to {
                                dropped += gather(
                                    &block.events,
                                    block.origin,
                                    from..to,
                                    ticks,
                                    &self.tuning,
                                    &plan.chords,
                                    self.luck,
                                    events,
                                );
                            }
                            if (ticks.first..ticks.end).contains(&block.end) {
                                let next = node.blocks.get(n + 1).filter(|_| !block.last).map(|next| &*next.events);
                                self.let_go(cell, &block.events, next, ticks.offset(block.end));
                            }
                        }
                    }
                    Some(ticks) => {
                        if let Some(pattern) = node.pattern.as_ref().filter(|_| ticks.end > 0) {
                            // A pattern that plays on its own is under no chord.
                            let part = ticks.first.max(0)..ticks.end;
                            dropped = gather(pattern, 0, part, ticks, &self.tuning, &[], self.luck, events);
                        }
                    }
                    None => {}
                }
                // What other nodes passed on was put in before its own notes.
                if node.takes_notes || node.placed {
                    in_order(events);
                }
                // A module with text slots is told which slot each note of its patterns sings:
                // the one an effect in the pattern says, or the one its track was given, or else
                // the slot with the number of the track.
                if !node.text.is_empty() {
                    let mut at = 0;
                    while at < events.len() {
                        let event = events[at];
                        if event.kind == NOTE_ON && event.note & PASSED_ON == 0 {
                            let track = (event.note & TRACK) as usize;
                            // A note played by hand, that it plays along with, has its own slot.
                            let key = |(_, live): &&(usize, LiveNote)| live.on && LIVE | live.key == event.note;
                            let other = |e: &&Event| e.kind == OTHER_SLOT && e.note == event.note;
                            let mut with_it = events[..at].iter().rev().take_while(|e| e.offset == event.offset);
                            let slot = match event.note & LIVE {
                                0 => match with_it.find(other) {
                                    Some(other) => other.step as u32,
                                    None => node.sings.get(track).copied().unwrap_or(track as u32),
                                },
                                _ => self.live.iter().find(key).map_or(0, |(_, live)| live.slot),
                            };
                            let slot = slot.min(node.text.len() as u32 - 1) as usize;
                            let told = Event {
                                kind: NOTE_SLOT,
                                step: slot as i32,
                                velocity: node.by_note[slot].into(),
                                ..event
                            };
                            dropped += !insert(events, at, told) as u32;
                            at += 1;
                        }
                        at += 1;
                    }
                }
                // The notes played by hand that fall in this chunk, in the order they were played,
                // each before what the pattern has at the same frame.
                let in_chunk = self.made..self.made + frames;
                let here = |(frame, live): &&(usize, LiveNote)| live.module == node.id && in_chunk.contains(frame);
                for (frame, live) in self.live.iter().filter(here) {
                    let event = Event {
                        offset: (frame - self.made) as u32,
                        kind: if live.on { NOTE_ON } else { NOTE_OFF },
                        note: LIVE | live.key,
                        step: live.step,
                        pitch: self.tuning.hz(live.step),
                        velocity: live.velocity,
                    };
                    let later = |other: &Event| {
                        other.offset > event.offset || (other.offset == event.offset && other.note & LIVE == 0)
                    };
                    let before = events.iter().position(later).unwrap_or(events.len());
                    dropped += !insert(events, before, event) as u32;
                    // And a note played by hand, the slot and the effect it is played with.
                    if live.on && !node.text.is_empty() {
                        if let Some(Effect { command, value }) = live.effect {
                            let told =
                                Event { kind: NOTE_EFFECT, step: command as i32, velocity: value.into(), ..event };
                            dropped += !insert(events, before, told) as u32;
                        }
                        let slot = live.slot.min(node.text.len() as u32 - 1) as usize;
                        let told =
                            Event { kind: NOTE_SLOT, step: slot as i32, velocity: node.by_note[slot].into(), ..event };
                        dropped += !insert(events, before, told) as u32;
                    }
                }
                let notes = |e: &&Event| {
                    matches!(e.kind, NOTE_ON | NOTE_OFF | NOTE_CUT | NOTE_VOLUME | NOTE_PAN | NOTE_EFFECT | ROW_EFFECT)
                };
                // What only a module that plays the same pattern has a use for.
                let of_the_pattern = |e: &Event| matches!(e.kind, PATTERN_TOP | OTHER_SLOT);
                let plays = |id: Id, event: &Event| {
                    event.note & (LIVE | PASSED_ON) != 0 || event.note < ONLY || event.note & !TRACK == only(id)
                };
                for &to in node.with.iter() {
                    let (id, theirs) = (plan.nodes[to].id, unsafe { &mut *plan.nodes[to].cell.events.get() });
                    let played = |event: &&Event| event.note & PASSED_ON == 0 && plays(id, event);
                    for event in events.iter().filter(|e| notes(e) || of_the_pattern(e)).filter(played) {
                        dropped += !add(theirs, *event) as u32;
                    }
                }
                // A track that another module plays alone came this way only to be handed on.
                // Only a module with text slots is told of the top of a pattern.
                events.retain(|event| {
                    plays(node.id, event)
                        && event.kind != OTHER_SLOT
                        && (event.kind != PATTERN_TOP || !node.text.is_empty())
                });
                // Whoever plays a track, the module knows it by its number.
                for event in events.iter_mut().filter(|event| event.note & (LIVE | PASSED_ON) == 0) {
                    event.note &= TRACK;
                }
                for &to in node.notes_to.iter().filter(|_| !node.sends) {
                    let theirs = unsafe { &mut *plan.nodes[to].cell.events.get() };
                    for event in events.iter().filter(notes) {
                        dropped += !add(theirs, Event { note: passed_on(node.id, event.note), ..*event }) as u32;
                    }
                }
                if node.midi_out {
                    let sounding = unsafe { &mut *cell.sounding.get() };
                    let channel = node.params.first().map_or(0, |channel| (*channel as u8).min(15));
                    for event in events.iter() {
                        let frame = (self.made + event.offset as usize) as f64;
                        let at = self.heard_at.map_or(0, |block| block + (frame / self.rate * 1e9) as u64);
                        // Where nothing takes the messages, as in a render, they are lost.
                        sounding.play(event, channel, |bytes| {
                            let _ = self.midi.push(MidiMessage { at, bytes });
                        });
                    }
                }
                give(node, self.tempo);
                if let Some(player) = &cell.player {
                    // The stretches of this chunk in which a block of the song plays the file,
                    // and where in the file each starts: as far from the place where the block
                    // would start, had it not been trimmed, as the song has played since.
                    let song = ticks.as_ref().filter(|_| self.song && !self.launcher);
                    let (plan, rate) = (&*self.plan, self.rate);
                    let runs = song.into_iter().flat_map(|ticks| {
                        node.blocks.iter().filter_map(move |block| {
                            let (from, to) = (block.start.max(ticks.first), block.end.min(ticks.end));
                            let start = if from > ticks.first { ticks.offset(from) as usize } else { 0 };
                            let end = if to < ticks.end { ticks.offset(to) as usize } else { frames };
                            let into = plan.frames_at(from, rate) - plan.frames_at(block.origin, rate);
                            (from < to).then_some((start..end, into.round() as i64))
                        })
                    });
                    let wait = self.waits.then_some(&self.disk);
                    // A file plays at its own speed. While the tempo is nudged it falls behind the
                    // song or gets ahead of it, and it goes back to its place once, after that.
                    let near =
                        if self.nudge == 1.0 && self.pace.is_none() { stream::NEAR } else { (rate / 2.0) as u64 };
                    unsafe { &mut *player.get() }.play(node.file.as_deref(), runs, frames, rate, near, wait);
                }
                if let Some(asked) = self.recorder.question(node.id) {
                    question = Some((at, asked));
                }
                self.telemetry.events_dropped.fetch_add(dropped, Relaxed);
            }
            // The patterns that play by themselves are in the key that the song starts in.
            let here = ticks.as_ref().filter(|_| self.song).map_or(0, |ticks| ticks.first.max(0));
            let scale = plan.scales.partition_point(|(from, _)| *from <= here).checked_sub(1);
            let scale = Scale { notes: scale.map_or(0xFFF, |n| plan.scales[n].1), a: self.tuning.hz(69) };
            let work = Work {
                scale,
                nodes: &plan.nodes[level.clone()],
                links: &plan.links,
                frames,
                rate: self.rate,
                telemetry: &self.telemetry,
                song: &song,
                sound_in: self.ears.as_ptr(),
                late: self.late,
                asked: question.as_mut().map(|(at, asked)| (*at, asked as *mut _)),
            };
            match &mut self.crew {
                Some(crew) if work.is_worth_sharing() => {
                    crew.wake();
                    crew.run(level.len(), &|at| work.run(at));
                }
                _ => (0..level.len()).for_each(|at| work.run(at)),
            }
            if let Some((_, answer)) = question {
                self.recorder.answer(answer);
            }
            for node in plan.nodes[level.clone()].iter() {
                let cell = &*node.cell;
                let events = unsafe { &mut *cell.events.get() };
                let mut dropped = 0;
                if let Some(port) = cell.table.descriptor.outputs.as_slice().first().filter(|port| port.channels > 0) {
                    let sound = unsafe { std::slice::from_raw_parts(cell.outputs[0], port.channels as usize * frames) };
                    let (left, right) = (&sound[..frames], &sound[sound.len() - frames..]);
                    let sides = if port.channels == 2 { node.sides } else { [1.0; 2] };
                    self.recorder.hear(RecordFrom::Module(node.id), left, right, sides);
                }
                events.clear();
                // What a note effect sent out in this chunk is played to the far end of each of
                // its note links, in this chunk: those modules run after it.
                if let Some(sent) = &cell.sent {
                    let sent = unsafe { &mut *sent.get() };
                    for &to in node.notes_to.iter().filter(|_| node.sends) {
                        let theirs = unsafe { &mut *plan.nodes[to].cell.events.get() };
                        for event in sent.iter() {
                            let offset = event.offset.min(frames as u32 - 1);
                            dropped +=
                                !add(theirs, Event { offset, note: passed_on(node.id, event.note), ..*event }) as u32;
                        }
                    }
                    sent.clear();
                }
                self.telemetry.events_dropped.fetch_add(dropped, Relaxed);
            }
        }
        plan.links[fed..].iter().for_each(|link| mix(link, frames));
        // What goes back to an effects loop is kept for the next chunk.
        for link in plan.back.iter().map(|at| &plan.links[*at]) {
            let from = unsafe { std::slice::from_raw_parts(link.from, link.channels * frames) };
            let line = link.cell.line.as_ref().unwrap();
            unsafe { &mut *line.get() }.keep(from, frames, link.channels);
        }
        if let Some(voice) = &mut self.preview {
            let main = unsafe { std::slice::from_raw_parts_mut(self.main.ptr, CHANNELS * frames) };
            let (left, right) = main.split_at_mut(frames);
            let more = voice.render(left, right, ticks.as_ref(), self.rate);
            self.telemetry.preview_at.store(if more { voice.at() as i64 } else { -1 }, Relaxed);
            if !more {
                self.preview = None;
            }
        }
        if let Some(count) = &mut self.count {
            let main = unsafe { std::slice::from_raw_parts_mut(self.main.ptr, CHANNELS * frames) };
            let (left, right) = main.split_at_mut(frames);
            let bars = [count.bars];
            count.render(left, right, ticks.as_ref(), &bars, self.rate);
        }
        if let Some(metronome) = &mut self.metronome {
            let main = unsafe { std::slice::from_raw_parts_mut(self.main.ptr, CHANNELS * frames) };
            let (left, right) = main.split_at_mut(frames);
            // The song has bars of its own. The patterns are counted as the metronome was told.
            let of_patterns = [metronome.bars];
            let bars = if self.song { &plan.bars[..] } else { &of_patterns };
            metronome.render(left, right, ticks.as_ref(), bars, self.rate);
        }
        // The song stops by itself once everything in it has been played.
        let ends = !self.launcher && !self.plays_on;
        if self.song && ends && ticks.is_some_and(|ticks| ticks.first >= plan.song_end) {
            self.playing = false;
            self.telemetry.playing.store(false, Relaxed);
            self.telemetry.song_ends.fetch_add(1, Relaxed);
        }
    }
}

/// The value a setting has when its knob stands at `at`. A setting with named positions has
/// a whole one: the nearest, which is the position that the screen shows.
fn value_at(param: &noot_module_api::Param, at: f32) -> f32 {
    let value = from_knob(param, at);
    if param.labels.as_slice().is_empty() { value } else { value.round() }
}

/// Works out what a module is given for each parameter in this chunk: the base value of the
/// slot, or the milliseconds of one that is held in beats, moved by its control links.
fn give(node: &Node, tempo: f64) {
    let cell = &*node.cell;
    let slots = unsafe { &mut *cell.slots.get() };
    slots.given.copy_from_slice(&slots.base);
    for held in node.beats.iter() {
        // As many milliseconds as that many beats last at the tempo of now.
        let ms = (held.beats as f64 * 60_000.0 / tempo) as f32;
        slots.given[held.param] = ms.clamp(held.range.0, held.range.1);
    }
    for moved in node.moved.iter() {
        let param = &cell.table.descriptor.params.as_slice()[moved.param];
        let base = to_knob(param, slots.given[moved.param]);
        let mut knob = base;
        for link in moved.links.iter() {
            let value = unsafe { *link.from };
            let part = (link.curve.shape(value.abs().min(1.0)).copysign(value) * link.multiplier).clamp(-1.0, 1.0);
            // Up towards the top of the link's range, or down towards the bottom of it.
            knob += part * if part > 0.0 { (link.high - base).max(0.0) } else { (base - link.low).max(0.0) };
        }
        slots.given[moved.param] = value_at(param, knob);
    }
    for (shown, given) in cell.values.iter().zip(slots.given.iter()) {
        shown.store(given.to_bits(), Relaxed);
    }
}

/// Writes what the parameter columns of a pattern say, in the part of it that falls inside
/// `part` of a chunk, into the slots they are for. The pattern begins at `origin` and goes
/// round from there.
fn write(plan: &Plan, pattern: &Events, origin: Tick, part: Range<Tick>) {
    // A setting follows a line drawn in the pattern: for the whole chunk it is where the line
    // is in the middle of the chunk. A chunk starts half a frame before its first frame, so
    // its start may be just before the pattern's.
    if !pattern.lines.is_empty()
        && let Some(node) = plan.nodes.iter().find(|node| node.id == pattern.module)
    {
        let at = (part.start + (part.end - part.start) / 2 - origin).rem_euclid(pattern.length);
        let params = node.cell.table.descriptor.params.as_slice();
        for line in pattern.lines.iter() {
            if let (Some(knob), Some(param)) = (line.at(at), params.get(line.param)) {
                unsafe { (*node.cell.slots.get()).base[line.param] = value_at(param, knob) };
            }
        }
    }
    if pattern.writes.is_empty() {
        return;
    }
    let mut tick = part.start;
    while tick < part.end {
        let loop_start = origin + (tick - origin).div_euclid(pattern.length) * pattern.length;
        let end = (part.end - loop_start).min(pattern.length);
        let from = pattern.writes.partition_point(|w| w.tick < tick - loop_start);
        for write in pattern.writes[from..].iter().take_while(|w| w.tick < end) {
            // A column is for a setting of a module, or for a controller.
            let Some(node) = plan.nodes.iter().find(|node| node.id == write.module) else {
                control::drive(plan, write.module, write.param, write.knob);
                continue;
            };
            if let Some(param) = node.cell.table.descriptor.params.as_slice().get(write.param) {
                unsafe { (*node.cell.slots.get()).base[write.param] = value_at(param, write.knob) };
            }
        }
        tick = loop_start + end;
    }
}

/// How much work there has to be in a level, beside its longest module, for the threads of the
/// crew to be worth their while, in nanoseconds.
const WORTH_SHARING: u64 = 20_000;

/// The modules of a level, to be run for one chunk in any order or at the same time: each reads
/// only what the levels before this one have made, and writes only what is its own.
struct Work<'a> {
    scale: Scale,
    nodes: &'a [Node],
    links: &'a [Link],
    frames: usize,
    rate: f64,
    telemetry: &'a Telemetry,
    song: &'a Song,
    sound_in: *const f32,
    late: u32,
    /// The module that is asked for a sound it holds, by its place in the level.
    asked: Option<(usize, *mut noot_module_api::RawAsked)>,
}

unsafe impl Sync for Work<'_> {}

impl Work<'_> {
    fn is_worth_sharing(&self) -> bool {
        let times = || self.nodes.iter().map(|node| node.cell.took.load(Relaxed) as u64);
        self.nodes.len() > 1 && times().sum::<u64>() - times().max().unwrap_or(0) > WORTH_SHARING
    }

    /// Runs one module on the sound that its links bring it.
    fn run(&self, at: usize) {
        let node = &self.nodes[at];
        let cell = &*node.cell;
        unsafe { std::slice::from_raw_parts_mut(cell.buffer.ptr, cell.inputs_len) }.fill(0.0);
        self.links[node.links.clone()].iter().for_each(|link| mix(link, self.frames));
        let outside = Outside {
            scale: &self.scale,
            song: self.song,
            sound_in: self.sound_in,
            late: if node.hears { self.late } else { 0 },
            asked: self.asked.filter(|(asked, _)| *asked == at).map_or(std::ptr::null_mut(), |(_, question)| question),
        };
        run(node, unsafe { &*cell.events.get() }, self.frames, self.rate, self.telemetry, outside);
    }
}

/// What a module is handed from outside the project. See `RawProcess`.
struct Outside<'a> {
    scale: &'a Scale,
    song: &'a Song,
    sound_in: *const f32,
    late: u32,
    asked: *mut noot_module_api::RawAsked,
}

/// Runs one module for one chunk, and reads its meters.
fn run(node: &Node, events: &[Event], frames: usize, rate: f64, telemetry: &Telemetry, outside: Outside<'_>) {
    let cell = &*node.cell;
    let bypassed = unsafe { &mut *cell.bypassed.get() };
    let was = *bypassed;
    *bypassed = toward(was, node.bypass as u8 as f32, frames);
    let outputs =
        unsafe { std::slice::from_raw_parts_mut(cell.buffer.at(cell.inputs_len), cell.buffer.len - cell.inputs_len) };
    let first_input = |channels: usize| unsafe { std::slice::from_raw_parts(cell.buffer.ptr, channels * frames) };
    // Kept up to date whether the module is bypassed or not, so that it is right from the
    // moment the module is.
    let held = cell.dry.as_ref().map(|line| {
        let channels = cell.table.descriptor.inputs.as_slice()[0].channels as usize;
        unsafe { &mut *line.get() }.through(first_input(channels), frames, channels)
    });

    let read = unsafe { &mut *cell.read.get() };
    read.fill(0.0);
    // A module that is bypassed is run all the same: it hears what goes past it and the notes
    // that end, so that no old echo and no held note is left in it for when the bypass ends.
    let all_the_way = was >= 1.0 && *bypassed >= 1.0;
    if !cell.failed.load(Relaxed) {
        // A note effect writes the notes it sends out into the room its list has spare.
        let mut sent = cell.sent.as_ref().map(|sent| unsafe { &mut *sent.get() });
        let mut notes =
            sent.as_mut().map(|sent| RawNotes { events: sent.as_mut_ptr(), room: MAX_EVENTS as u32, count: 0 });
        let raw = RawProcess {
            frames: frames as u32,
            n_events: events.len() as u32,
            inputs: cell.inputs.as_ptr(),
            outputs: cell.outputs.as_ptr(),
            events: events.as_ptr(),
            params: unsafe { (*cell.slots.get()).given.as_ptr() },
            // A module that plays a long file is handed the sound of this chunk.
            samples: match &cell.player {
                Some(player) => unsafe { &*player.get() }.given.as_ptr(),
                None => node.samples.as_ptr(),
            },
            loops: node.loops.as_ptr(),
            slices: node.slices.as_ptr(),
            meters: read.as_mut_ptr(),
            zones: node.zones.as_ptr(),
            sent: notes.as_mut().map_or(std::ptr::null_mut(), |notes| notes),
            text: if node.text.is_empty() { std::ptr::null() } else { node.text.as_ptr() },
            sound_in: outside.sound_in,
            late: outside.late,
            asked: outside.asked,
            song: outside.song,
            voice: node.voice.as_ref().map_or(std::ptr::null(), |(raw, _)| raw),
            scale: outside.scale,
            pieces: node.pieces.as_ref().map_or(std::ptr::null(), |(raw, _)| raw),
            behind: node.behind,
        };
        let start = now();
        let ok = unsafe { &mut *cell.instance.get() }.process(&raw);
        if let (Some(sent), Some(notes)) = (sent, notes) {
            unsafe { sent.set_len(if ok { (notes.count as usize).min(MAX_EVENTS) } else { 0 }) };
        }
        let nanos = start.elapsed().as_nanos() as f64;
        cell.took.store(nanos as u32, Relaxed);
        cell.load.fetch_max((nanos * rate / (frames as f64 * 1e3)) as u32, Relaxed);
        if !ok {
            cell.failed.store(true, Relaxed);
            telemetry.modules_failed.fetch_add(1, Relaxed);
        }
        // One sample that is not a number would stay for good in every filter and every delay
        // line that comes after this module.
        if !outputs.iter().sum::<f32>().is_finite() {
            outputs.fill(0.0);
        }
        let parts = cell.table.parts.as_slice().iter().filter(|part| part::reads(part.kind));
        let parts = parts.flat_map(|part| std::iter::repeat_n(part, part.readings()));
        // Bypassed all the way, its meters read nothing: none of what it makes is heard.
        let meters = cell.meters.iter().filter(|_| !all_the_way);
        for ((most, now), part) in meters.zip(read.iter()).zip(parts) {
            match part.kind {
                // A meter reads from 0 up, so the bits of a higher reading are the higher number.
                part::METER => _ = most.fetch_max(now.max(0.0).to_bits(), Relaxed),
                // Where a module is in its table or its sample, and what its loops or its
                // recordings do, is kept as it is now.
                _ => most.store(now.to_bits(), Relaxed),
            }
        }
    }
    // Nothing of a module that is bypassed all the way is heard, and one that failed is not
    // run: what its outputs hold is the sound of an earlier chunk. The first output gets what
    // comes in, below, and the others are silent.
    if cell.failed.load(Relaxed) || all_the_way {
        outputs.fill(0.0);
    }
    if was > 0.0 || *bypassed > 0.0 {
        // The compiler only asks for bypass where the first input and output match.
        let width = cell.table.descriptor.outputs.as_slice()[0].channels as usize;
        let dry = held.unwrap_or_else(|| first_input(width));
        for (i, (wet, dry)) in outputs.iter_mut().zip(dry).enumerate() {
            let share = was + (*bypassed - was) * ((i % frames + 1) as f32 / frames as f32);
            *wet += (*dry - *wet) * share;
        }
    }
    // The module's own volume comes last of all. Its pan is a part of where each of its links
    // puts the sound.
    let level = unsafe { &mut *cell.level.get() };
    let was = *level;
    *level = toward(was, node.gain, frames);
    if was != 1.0 || *level != 1.0 {
        let mut at = 0;
        for port in cell.table.descriptor.outputs.as_slice() {
            let channels = port.channels as usize;
            for side in 0..channels {
                for (i, sample) in outputs[at + side * frames..at + (side + 1) * frames].iter_mut().enumerate() {
                    *sample *= was + (*level - was) * ((i + 1) as f32 / frames as f32);
                }
            }
            at += channels * MAX_CHUNK;
        }
    }
    if let Some(port) = cell.table.descriptor.outputs.as_slice().first() {
        let loudest = |side: &[f32]| side.iter().fold(0f32, |peak, s| peak.max(s.abs()));
        let left = loudest(&outputs[..frames]);
        let right = if port.channels == 2 { loudest(&outputs[frames..2 * frames]) } else { left };
        let sides = if port.channels == 2 { node.sides } else { [1.0; 2] };
        cell.peak[0].fetch_max((left * sides[0]).to_bits(), Relaxed);
        cell.peak[1].fetch_max((right * sides[1]).to_bits(), Relaxed);
    }
    if let Some([lowest, highest]) = &cell.swing {
        let first = &outputs[..frames];
        let low = first.iter().fold(f32::from_bits(lowest.load(Relaxed)), |low, s| low.min(*s));
        let high = first.iter().fold(f32::from_bits(highest.load(Relaxed)), |high, s| high.max(*s));
        lowest.store(low.to_bits(), Relaxed);
        highest.store(high.to_bits(), Relaxed);
    }
}

/// Reading the clock does not enter the system on Linux, so it is allowed here.
#[allow(clippy::disallowed_methods)]
fn now() -> std::time::Instant {
    std::time::Instant::now()
}

/// `level` moved towards `target`, by no more than `frames` of a fade allow.
fn toward(level: f32, target: f32, frames: usize) -> f32 {
    let most = frames as f32 / FADE as f32;
    level + (target - level).clamp(-most, most)
}

/// Adds what a link carries into the buffer it feeds: through its gate, then its limiter or
/// compressor, then at its volume and pan, with its level moving smoothly towards the level
/// it is set to.
#[allow(clippy::disallowed_methods)]
fn mix(link: &Link, frames: usize) {
    let len = link.channels * frames;
    let (from, to) =
        unsafe { (std::slice::from_raw_parts(link.from, len), std::slice::from_raw_parts_mut(link.to, len)) };
    // The sound is held back first, and while the link is silent too, so that nothing old is
    // left in the line to come out when the link is heard again.
    let from = match &link.cell.line {
        // What comes back to an effects loop is not made yet in this chunk.
        Some(line) if link.back => unsafe { &mut *line.get() }.earlier(frames, link.channels),
        Some(line) => unsafe { &mut *line.get() }.through(from, frames, link.channels),
        None => from,
    };
    let state = unsafe { &mut *link.cell.state.get() };
    if state.wait > 0 {
        state.wait = state.wait.saturating_sub(frames);
        return;
    }
    let was = state.level;
    state.level = was.toward(link.gain, frames);
    if was == Level::NONE && state.level == Level::NONE {
        return;
    }
    let now = state.level;
    // A link of one channel has no sides. It is as loud as the louder of them.
    let whole = |level: Level| level.sides[0].max(level.sides[1]).max(level.over[0]).max(level.over[1]);
    let (was, now) = match link.channels {
        2 => (was, now),
        _ => [was, now].map(|level| Level { sides: [whole(level); 2], over: [0.0; 2] }).into(),
    };
    let moves = was.over != [0.0; 2] || now.over != [0.0; 2];
    let between = |from: f32, to: f32, i: usize| from + (to - from) * ((i + 1) as f32 / frames as f32);
    let stages = &link.stages;
    // A stage that was switched off a moment ago still has to let go of the sound smoothly.
    if stages.gate_level == 0.0 && stages.slope == 0.0 && stages.makeup == 1.0 && state.gate == 1.0 && state.down == 0.0
    {
        for (side, (to, from)) in to.chunks_mut(frames).zip(from.chunks(frames)).enumerate() {
            for (i, (to, from)) in to.iter_mut().zip(from).enumerate() {
                *to += *from * between(was.sides[side], now.sides[side], i);
            }
        }
        if moves {
            for i in 0..frames {
                to[frames + i] += from[i] * between(was.over[0], now.over[0], i);
                to[i] += from[frames + i] * between(was.over[1], now.over[1], i);
            }
        }
        return;
    }
    let right = (link.channels - 1) * frames;
    for i in 0..frames {
        // Both sides go by the louder of the two, so that the sound does not lean to one side.
        let loud = from[i].abs().max(from[right + i].abs());
        state.heard = loud.max(state.heard * stages.fall);
        let open = state.heard >= stages.gate_level;
        state.gate += (open as u8 as f32 - state.gate) * if open { stages.open } else { stages.shut };
        let over = 20.0 * (loud * state.gate).max(1e-6).log10() - stages.threshold;
        let wanted = over.max(0.0) * stages.slope;
        state.down += (wanted - state.down) * if wanted > state.down { stages.attack } else { stages.release };
        let gain = state.gate * 10f32.powf(-state.down / 20.0);
        let through = |at: f32| (at * gain).clamp(-stages.ceiling, stages.ceiling) * stages.makeup;
        for side in 0..link.channels {
            let through = through(from[side * frames + i]);
            to[side * frames + i] += through * between(was.sides[side], now.sides[side], i);
            if moves {
                to[(1 - side) * frames + i] += through * between(was.over[side], now.over[side], i);
            }
        }
    }
    // Near enough is there. A gate that is shut lets nothing at all through, and one that is
    // open, with nothing turned down, lets the quick way above be taken again.
    if state.gate > 0.9999 {
        state.gate = 1.0;
    }
    if state.gate < 0.0001 {
        state.gate = 0.0;
    }
    if state.down < 0.001 {
        state.down = 0.0;
    }
    if state.heard < 1e-9 {
        state.heard = 0.0;
    }
    link.cell.shut.store(state.gate == 0.0, Relaxed);
}

/// Adds an event if there is room for it, and says whether there was. Room for `MAX_EVENTS`
/// was set aside when the module was made, so this never allocates.
#[allow(clippy::disallowed_methods)]
fn add(events: &mut Vec<Event>, event: Event) -> bool {
    let room = events.len() < MAX_EVENTS;
    if room {
        events.push(event);
    }
    room
}

/// As `add`, at a place in the list.
#[allow(clippy::disallowed_methods)]
fn insert(events: &mut Vec<Event>, at: usize, event: Event) -> bool {
    let room = events.len() < MAX_EVENTS;
    if room {
        events.insert(at, event);
    }
    room
}

/// Keeps a note played by hand for this block. There is room for `LIVE_NOTES`, set aside
/// when the engine was made, so this never allocates. A note there is no room for is lost.
#[allow(clippy::disallowed_methods)]
fn hold(live: &mut Vec<(usize, LiveNote)>, note: (usize, LiveNote)) {
    if live.len() < LIVE_NOTES {
        live.push(note);
    }
}

/// Turns the part of a looping pattern that falls inside `part` of a chunk into events. The
/// pattern begins at `origin` and goes round from there. Returns how many did not fit.
///
/// `chords` are the stretches of the song that have a chord, and which of the chords of the
/// song each has. A note of a pattern that follows the chords is the note it becomes under
/// the chord it starts under, and is as it was written where there is no chord.
///
/// A cell with a chance or a condition plays as `luck` says, for the time round it is in.
#[allow(clippy::too_many_arguments)]
fn gather(
    pattern: &Events,
    origin: Tick,
    part: Range<Tick>,
    ticks: &ChunkTicks,
    tuning: &Tuning,
    chords: &[(Tick, Tick, usize)],
    luck: Luck,
    events: &mut Vec<Event>,
) -> u32 {
    let mut dropped = 0;
    let mut tick = part.start;
    while tick < part.end {
        let loop_start = origin + (tick - origin).div_euclid(pattern.length) * pattern.length;
        let end = (part.end - loop_start).min(pattern.length);
        let from = pattern.events.partition_point(|e| e.tick < tick - loop_start);
        let round = (loop_start - origin).div_euclid(pattern.length);
        for (n, e) in pattern.events.iter().enumerate().skip(from).take_while(|(_, e)| e.tick < end) {
            if !luck.plays(pattern.module, e, round) {
                continue;
            }
            let at = loop_start + e.tick;
            let mut step = e.step;
            if e.kind == NOTE_ON && !pattern.heard.is_empty() {
                let next = chords.partition_point(|(start, ..)| *start <= at);
                if let Some((_, _, chord)) = next.checked_sub(1).map(|i| chords[i]).filter(|(_, end, _)| at < *end) {
                    step = pattern.heard[e.heard + chord];
                }
            }
            let event = Event {
                offset: ticks.offset(at),
                kind: e.kind,
                note: e.note,
                step,
                pitch: if e.kind == ROW_EFFECT { 0.0 } else { tuning.hz(step) * e.bend },
                velocity: e.velocity,
            };
            if e.kind == NOTE_ON && pattern.words {
                // The last effect of its track before it that changes the slot, if there is one.
                let mut before = pattern.events[..n].iter().rev().filter(|b| b.note == e.note && changes_slot(b));
                let last = before.find(|b| luck.plays(pattern.module, b, round)).map_or(0, |b| b.velocity as i32);
                if last > 0 {
                    dropped += !add(events, Event { kind: OTHER_SLOT, step: last - 1, ..event }) as u32;
                }
            }
            dropped += !add(events, event) as u32;
        }
        tick = loop_start + end;
    }
    dropped
}

/// An effect that gives the notes of its track another text slot.
fn changes_slot(e: &PatternEvent) -> bool {
    matches!(e.kind, NOTE_EFFECT | ROW_EFFECT) && e.step == sung::WORDS as i32
}

/// The last effect before a place in a pattern that takes the recording of this module
/// somewhere else, and how long before that place it is.
fn jump_before(pattern: &Events, since: Tick, module: Id, luck: Luck) -> Option<(&PatternEvent, Tick)> {
    let (round, at) = (since.div_euclid(pattern.length), since.rem_euclid(pattern.length));
    let before = &pattern.events[..pattern.events.partition_point(|e| e.tick < at)];
    let jumps = |e: &&PatternEvent| {
        matches!(e.kind, NOTE_EFFECT | ROW_EFFECT)
            && [voice::BAR as i32, voice::PLACE as i32].contains(&e.step)
            && (e.note < ONLY || e.note & !TRACK == only(module))
            && luck.plays(pattern.module, e, round)
    };
    before.iter().rev().find(jumps).map(|jump| (jump, at - jump.tick))
}
