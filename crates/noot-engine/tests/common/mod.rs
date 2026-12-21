//! A small project and an engine playing it, for the tests.
#![allow(dead_code, clippy::disallowed_macros, clippy::disallowed_methods)]

use assert_no_alloc::assert_no_alloc;
use noot_core::Sample;
use noot_doc::{Cell, Document, Edit, Id, LinkKind, Note};
use noot_engine::{Controller, Engine, LiveClock, LiveControl, LiveIn, LiveNote, MidiMessage, OUT};
use noot_module_api::*;
use std::collections::HashMap;
use std::sync::Arc;

pub const RATE: f64 = 48_000.0;
/// At the 120 beats a minute of a new project.
pub const BEAT: usize = 24_000;

/// The velocity of each note on, at the frame it falls on, on both sides.
pub struct Clicks;

impl Module for Clicks {
    const DESCRIPTOR: Descriptor = Descriptor::new("test.clicks", "Clicks").outputs(&[Port::stereo("out")]);

    fn new() -> Self {
        Clicks
    }

    fn activate(&mut self, _sample_rate: f64, _max_frames: usize) {}

    fn process(&mut self, p: &mut Process) {
        let frames = p.frames;
        let out = p.outputs.port(0);
        out.fill(0.0);
        for e in p.events.iter().filter(|e| e.kind == NOTE_ON) {
            out[e.offset as usize] += e.velocity;
            out[frames + e.offset as usize] += e.velocity;
        }
    }
}

/// A note effect: it makes no sound, and sends each note it is played on an octave up.
pub struct OctaveUp;

impl Module for OctaveUp {
    const DESCRIPTOR: Descriptor = Descriptor::new("test.octave_up", "Octave up");
    const LISTING: Listing = Listing::new(group::NOTES);

    fn new() -> Self {
        OctaveUp
    }

    fn activate(&mut self, _sample_rate: f64, _max_frames: usize) {}

    fn process(&mut self, p: &mut Process) {
        for e in p.events {
            p.sent.send(Event { step: e.step + 12, pitch: e.pitch * 2.0, ..*e });
        }
    }
}

/// Says which notes it is played: at the frame a note starts, the left side is its step.
pub struct Heard;

impl Module for Heard {
    const DESCRIPTOR: Descriptor = Descriptor::new("test.heard", "Heard").outputs(&[Port::stereo("out")]);

    fn new() -> Self {
        Heard
    }

    fn activate(&mut self, _sample_rate: f64, _max_frames: usize) {}

    fn process(&mut self, p: &mut Process) {
        let out = p.outputs.port(0);
        out.fill(0.0);
        for e in p.events.iter().filter(|e| e.kind == NOTE_ON) {
            out[e.offset as usize] += e.step as f32;
        }
    }
}

/// Shows where notes are placed between left and right. A note that is placed while it
/// sounds is 10 + where to, on the left side at that frame.
pub struct Placed {
    sounding: bool,
}

impl Module for Placed {
    const DESCRIPTOR: Descriptor = Descriptor::new("test.placed", "Placed").outputs(&[Port::stereo("out")]);

    fn new() -> Self {
        Placed { sounding: false }
    }

    fn activate(&mut self, _sample_rate: f64, _max_frames: usize) {}

    fn process(&mut self, p: &mut Process) {
        let out = p.outputs.port(0);
        out.fill(0.0);
        for e in p.events {
            match e.kind {
                NOTE_ON => self.sounding = true,
                NOTE_OFF | NOTE_CUT | ALL_NOTES_OFF => self.sounding = false,
                NOTE_PAN if self.sounding => out[e.offset as usize] += 10.0 + e.velocity,
                _ => {}
            }
        }
    }
}

/// A steady level of 1, and for the one chunk in which a note starts something that is not a
/// number: a fault that a module from outside could have.
pub struct Breaks;

impl Module for Breaks {
    const DESCRIPTOR: Descriptor = Descriptor::new("test.breaks", "Breaks").outputs(&[Port::stereo("out")]);

    fn new() -> Self {
        Breaks
    }

    fn activate(&mut self, _sample_rate: f64, _max_frames: usize) {}

    fn process(&mut self, p: &mut Process) {
        let broken = p.events.iter().any(|e| e.kind == NOTE_ON);
        p.outputs.port(0).fill(if broken { f32::NAN } else { 1.0 });
    }
}

/// Shows which note an effect came with. A note of the first track clicks on the left and one
/// of the second track on the right: as high as 1, and the value of the effect that came just
/// before it. As the modules that take effects do, it keeps an effect for the next note.
pub struct Effected {
    waiting: f32,
}

impl Module for Effected {
    const DESCRIPTOR: Descriptor = Descriptor::new("test.effected", "Effected").outputs(&[Port::stereo("out")]);

    fn new() -> Self {
        Effected { waiting: 0.0 }
    }

    fn activate(&mut self, _sample_rate: f64, _max_frames: usize) {}

    fn process(&mut self, p: &mut Process) {
        let frames = p.frames;
        let out = p.outputs.port(0);
        out.fill(0.0);
        for e in p.events {
            match e.kind {
                NOTE_EFFECT => self.waiting = e.velocity,
                NOTE_ON => {
                    out[(e.note as usize & 1) * frames + e.offset as usize] = 1.0 + std::mem::take(&mut self.waiting)
                }
                _ => {}
            }
        }
    }
}

/// Shows what a module is told about where the song is. At the frame it is told, the left
/// side is 100 + the place in beats, and the right side is the tempo. Where the song only
/// goes on at another tempo, the left side is below zero.
pub struct Told;

impl Module for Told {
    const DESCRIPTOR: Descriptor = Descriptor::new("test.told", "Told").outputs(&[Port::stereo("out")]);

    fn new() -> Self {
        Told
    }

    fn activate(&mut self, _sample_rate: f64, _max_frames: usize) {}

    fn process(&mut self, p: &mut Process) {
        let frames = p.frames;
        let out = p.outputs.port(0);
        out.fill(0.0);
        for e in p.events.iter().filter(|e| e.kind == SONG_AT || e.kind == TEMPO_AT) {
            let way = if e.kind == SONG_AT { 1.0 } else { -1.0 };
            out[e.offset as usize] += way * (100.0 + e.pitch as f32);
            out[frames + e.offset as usize] += e.velocity;
        }
    }
}

/// Has four text slots. At the frame a note starts, the left side is the slot the note was
/// told to sing, counted from 1, and the right side is how many notes the line in it has.
pub struct Sings {
    slot: usize,
}

impl Module for Sings {
    const DESCRIPTOR: Descriptor = Descriptor::new("test.sings", "Sings").outputs(&[Port::stereo("out")]);
    const PARTS: &'static [Part] = &[Part::text("words", &[4])];

    fn new() -> Self {
        Sings { slot: 0 }
    }

    fn activate(&mut self, _sample_rate: f64, _max_frames: usize) {}

    fn process(&mut self, p: &mut Process) {
        let frames = p.frames;
        let out = p.outputs.port(0);
        out.fill(0.0);
        for e in p.events {
            match e.kind {
                NOTE_SLOT => self.slot = e.step as usize,
                NOTE_ON => {
                    out[e.offset as usize] += self.slot as f32 + 1.0;
                    out[frames + e.offset as usize] += p.text.slot(self.slot).map_or(0, |line| line.len()) as f32;
                }
                _ => {}
            }
        }
    }
}

/// Has two text slots. The left side is 1 at each frame where it is told that a pattern is
/// at its top. At the frame a note starts, the right side is 2 if each note is to sing one
/// syllable of its slot, and 1 if a note sings the line.
pub struct Tops {
    by_note: bool,
}

impl Module for Tops {
    const DESCRIPTOR: Descriptor = Descriptor::new("test.tops", "Tops").outputs(&[Port::stereo("out")]);
    const PARTS: &'static [Part] = &[Part::text("words", &[2])];

    fn new() -> Self {
        Tops { by_note: false }
    }

    fn activate(&mut self, _sample_rate: f64, _max_frames: usize) {}

    fn process(&mut self, p: &mut Process) {
        let frames = p.frames;
        let out = p.outputs.port(0);
        out.fill(0.0);
        for e in p.events {
            match e.kind {
                PATTERN_TOP => out[e.offset as usize] += 1.0,
                NOTE_SLOT => self.by_note = e.velocity == 1.0,
                NOTE_ON => out[frames + e.offset as usize] += if self.by_note { 2.0 } else { 1.0 },
                _ => {}
            }
        }
    }
}

/// The same level all the time: the "level" parameter. Its full view draws what it puts out.
pub struct Steady;

impl Module for Steady {
    const DESCRIPTOR: Descriptor = Descriptor::new("test.steady", "Steady")
        .outputs(&[Port::stereo("out")])
        .params(&[Param::new("level", "", -1.0, 1.0, 1.0)]);
    const PARTS: &'static [Part] = &[Part::wave("level")];

    fn new() -> Self {
        Steady
    }

    fn activate(&mut self, _sample_rate: f64, _max_frames: usize) {}

    fn process(&mut self, p: &mut Process) {
        let level = p.params[0];
        p.outputs.port(0).fill(level);
    }
}

/// How many frames late the output of `Late` is.
pub const LATE: usize = 100;

/// Stereo in, stereo out: the input, `LATE` frames late, as a module that looks ahead is.
pub struct Late {
    kept: Vec<[f32; 2]>,
    at: usize,
}

impl Module for Late {
    const DESCRIPTOR: Descriptor =
        Descriptor::new("test.late", "Late").inputs(&[Port::stereo("in")]).outputs(&[Port::stereo("out")]);

    fn new() -> Self {
        Late { kept: vec![[0.0; 2]; LATE], at: 0 }
    }

    fn activate(&mut self, _sample_rate: f64, _max_frames: usize) {}

    fn process(&mut self, p: &mut Process) {
        let (input, output) = (p.inputs.port(0), p.outputs.port(0));
        for i in 0..p.frames {
            let was = std::mem::replace(&mut self.kept[self.at], [input[i], input[p.frames + i]]);
            (output[i], output[p.frames + i]) = (was[0], was[1]);
            self.at = (self.at + 1) % LATE;
        }
    }

    fn latency(&self) -> usize {
        LATE
    }
}

/// Stereo in, stereo out: the input times the "gain" parameter. It has a meter, which reads
/// the gain.
pub struct Gain;

impl Module for Gain {
    const DESCRIPTOR: Descriptor = Descriptor::new("test.gain", "Gain")
        .inputs(&[Port::stereo("in")])
        .outputs(&[Port::stereo("out")])
        .params(&[Param::new("gain", "", 0.0, 2.0, 1.0)]);
    const PARTS: &'static [Part] = &[Part::meter("gain", "", 2.0)];

    fn new() -> Self {
        Gain
    }

    fn activate(&mut self, _sample_rate: f64, _max_frames: usize) {}

    fn process(&mut self, p: &mut Process) {
        p.meters[0] = p.params[0];
        for (out, x) in p.outputs.port(0).iter_mut().zip(p.inputs.port(0)) {
            *out = x * p.params[0];
        }
    }
}

/// A steady level of 1 on an output of one channel.
pub struct MonoOut;

impl Module for MonoOut {
    const DESCRIPTOR: Descriptor =
        Descriptor::new("test.mono", "Mono").outputs(&[Port { name: Str::new("out"), channels: 1 }]);

    fn new() -> Self {
        MonoOut
    }

    fn activate(&mut self, _sample_rate: f64, _max_frames: usize) {}

    fn process(&mut self, p: &mut Process) {
        p.outputs.port(0).fill(1.0);
    }
}

/// Fails the first time it is asked for sound.
pub struct Panics;

impl Module for Panics {
    const DESCRIPTOR: Descriptor = Descriptor::new("test.panics", "Panics").outputs(&[Port::stereo("out")]);

    fn new() -> Self {
        Panics
    }

    fn activate(&mut self, _sample_rate: f64, _max_frames: usize) {}

    fn process(&mut self, p: &mut Process) {
        p.outputs.port(0).fill(1.0);
        panic!("a bug in a module");
    }
}

pub fn note(step: i32) -> Cell {
    Cell { note: Note::On(step), ..Cell::default() }
}

pub struct Rig {
    pub doc: Document,
    pub controller: Controller,
    pub engine: Engine,
    pub notes: rtrb::Producer<LiveNote>,
    pub controls: rtrb::Producer<LiveControl>,
    pub clocks: rtrb::Producer<LiveClock>,
    /// What the MIDI out modules were played, as messages for the hardware.
    pub midi: rtrb::Consumer<MidiMessage>,
    pub samples: HashMap<String, Arc<Sample>>,
    /// The sound card output that `add` wires modules to.
    pub out: Id,
    /// How many frames the sound card asks for at a time.
    pub block: usize,
    /// Any allocation by the engine while it makes sound fails the test. Off only where a
    /// module is made to panic, because a panic allocates.
    pub trap: bool,
}

impl Rig {
    /// An empty project with a sound card output, and an engine that is not playing yet.
    pub fn new() -> Self {
        let mut modules = noot_modules::MODULES.to_vec();
        modules.extend([
            table::<Clicks>(),
            table::<Steady>(),
            table::<Gain>(),
            table::<MonoOut>(),
            table::<Panics>(),
            table::<Late>(),
            table::<Placed>(),
            table::<Told>(),
            table::<Heard>(),
            table::<OctaveUp>(),
            table::<Sings>(),
            table::<Tops>(),
            table::<Effected>(),
            table::<Breaks>(),
        ]);
        let (controller, engine, live, midi) = noot_engine::start(RATE, modules);
        let mut edit = Edit::new(&Document::new("Test"));
        let out = edit.add_module(OUT, "Out", vec![0.0], 0, [0.0; 2]);
        let (doc, samples, LiveIn { notes, controls, clocks }) = (edit.finish("").0, HashMap::new(), live);
        Self { doc, controller, engine, notes, controls, clocks, midi, samples, out, block: 256, trap: true }
    }

    pub fn edit<T>(&mut self, change: impl FnOnce(&mut Edit) -> T) -> T {
        let mut edit = Edit::new(&self.doc);
        let result = change(&mut edit);
        self.doc = edit.finish("").0;
        result
    }

    /// A module of this kind with its usual settings, not wired to anything.
    pub fn add_alone(&mut self, table: &'static ModuleTable) -> Id {
        let d = table.descriptor;
        let params = d.params.as_slice().iter().map(|p| p.default).collect();
        self.edit(|e| e.add_module(d.id.as_str(), d.name.as_str(), params, d.sample_slots as usize, [0.0; 2]))
    }

    /// A module of this kind with its usual settings, wired to the sound card output.
    pub fn add(&mut self, table: &'static ModuleTable) -> Id {
        let id = self.add_alone(table);
        self.link(id, self.out);
        id
    }

    pub fn link(&mut self, from: Id, to: Id) -> Id {
        self.edit(|e| e.add_link(LinkKind::Audio, (from, 0), (to, 0)).unwrap())
    }

    pub fn set(&mut self, module: Id, param: usize, value: f32) {
        self.edit(|e| e.change_module(module, |m| m.params[param] = value).unwrap());
    }

    /// Holds a time setting of a module at a number of beats.
    pub fn hold(&mut self, module: Id, param: usize, beats: f32) {
        let hold = |m: &mut noot_doc::Module| {
            m.beats.insert(param, beats);
        };
        self.edit(|e| e.change_module(module, hold).unwrap());
    }

    /// Writes a pattern for a module, which it then plays. `cells` are (track, row, cell).
    pub fn pattern(&mut self, module: Id, rows: u32, rows_per_beat: u32, cells: &[(usize, u32, Cell)]) -> Id {
        let tracks = cells.iter().map(|c| c.0 + 1).max().unwrap_or(1);
        self.edit(|e| {
            let pattern = e.add_pattern(module, "Pattern", rows, rows_per_beat, tracks).unwrap();
            for &(track, row, cell) in cells {
                e.set_cells(pattern, track, vec![(row, cell)]).unwrap();
            }
            e.change_module(module, |m| m.pattern = Some(pattern)).unwrap();
            pattern
        })
    }

    /// One note on each row of a single track, each lasting until the next.
    pub fn rows(&mut self, module: Id, rows_per_beat: u32, steps: &[i32]) -> Id {
        let cells: Vec<_> = steps.iter().enumerate().map(|(row, step)| (0, row as u32, note(*step))).collect();
        self.pattern(module, steps.len() as u32, rows_per_beat, &cells)
    }

    /// Hands the document to the engine. False if it is still busy with the one before.
    pub fn sync(&mut self) -> Result<bool, String> {
        let samples = &self.samples;
        self.controller.update(&self.doc, &|hash| samples.get(hash).cloned())
    }

    /// The next `frames` of sound, left and right in turn.
    pub fn stereo(&mut self, frames: usize) -> Vec<f32> {
        let mut out = vec![0.0; frames * 2];
        for block in out.chunks_mut(self.block * 2) {
            if self.trap {
                assert_no_alloc(|| self.engine.process(block));
            } else {
                // As a render runs it: a long file is read from the disk as it is needed.
                block.copy_from_slice(&noot_engine::offline::render(&mut self.engine, block.len() / 2, self.block));
            }
        }
        out
    }

    /// The left side of one block of `frames`, which the sound card says starts at `now`
    /// nanoseconds.
    pub fn block_at(&mut self, frames: usize, now: u64) -> Vec<f32> {
        let mut out = vec![0.0; frames * 2];
        self.engine.process_at(&[], &mut out, now);
        out.chunks(2).map(|frame| frame[0]).collect()
    }

    /// The next `frames` of the left side.
    pub fn run(&mut self, frames: usize) -> Vec<f32> {
        self.stereo(frames).chunks(2).map(|frame| frame[0]).collect()
    }

    /// Gives the engine the document, lets what is new fade in, and starts the song.
    pub fn play(&mut self) {
        assert!(self.sync().unwrap());
        self.run(1024);
        self.controller.play(0);
    }

    /// Puts a block that plays a pattern in the song. `start` and `length` are in beats.
    pub fn block(&mut self, pattern: Id, start: i64, length: i64) -> Id {
        let beat = noot_core::TICKS_PER_BEAT;
        self.edit(|e| e.add_block(pattern, start * beat, length * beat).unwrap())
    }

    /// As `play`, but the song and not each module's own pattern.
    pub fn play_song(&mut self) {
        assert!(self.sync().unwrap());
        self.run(1024);
        self.controller.play_song(0);
    }

    /// Gives the engine the edited document while it plays, and waits out the fades.
    pub fn settle(&mut self) {
        assert!(self.sync().unwrap());
        self.run(1024);
    }
}

pub fn peak(sound: &[f32]) -> f32 {
    sound.iter().fold(0.0, |peak, s| peak.max(s.abs()))
}

/// The frames that are not silent.
pub fn clicks(sound: &[f32]) -> Vec<usize> {
    sound.iter().enumerate().filter(|(_, s)| **s != 0.0).map(|(i, _)| i).collect()
}

/// The biggest step from one frame to the next. A click is a big one.
pub fn biggest_step(sound: &[f32]) -> f32 {
    sound.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max)
}

/// How many times the sound rises through zero.
pub fn cycles(sound: &[f32]) -> usize {
    sound.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count()
}
