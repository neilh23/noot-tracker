//! The project document, the operations that change it, and the history of those changes.
//! A document is a value: an edit makes a new one that shares everything it did not touch.

use noot_core::{Step, TICKS_PER_BEAT, Tick};
use noot_music::{Chord, Key, Smart, shift};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;

mod edit;
mod join;
mod launcher;
pub use edit::{Edit, History, HistoryStep};
pub use launcher::{FollowOn, FollowTo, Launcher, Scene, Slot, Timing};

pub type Id = u64;

/// The kind of the module that is the output of a group. Every group has one, and it is the
/// only thing in the group that is linked to what is outside.
pub const GROUP_OUT: &str = "noot.group-out";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Document {
    pub name: String,
    /// Beats a minute.
    pub tempo: f64,
    pub modules: Vec<Arc<Module>>,
    pub links: Vec<Arc<Link>>,
    #[serde(serialize_with = "saved_patterns", deserialize_with = "opened_patterns")]
    pub patterns: Vec<Arc<Pattern>>,
    /// The song: a lane of blocks for each module that plays in it.
    #[serde(default)]
    pub lanes: Vec<Arc<Lane>>,
    /// The stretch of the song that plays round and round: where it starts and where it ends.
    #[serde(default)]
    pub loop_region: Option<(Tick, Tick)>,
    /// The time signature the song starts in, as (beats in a bar, the note that gets one beat).
    #[serde(default = "four_four")]
    pub time_signature: (u32, u32),
    /// Named places in the song, in order. A section runs from one to the next.
    #[serde(default)]
    pub markers: Vec<Marker>,
    /// Changes of tempo and time signature along the song, in order.
    #[serde(default)]
    pub changes: Vec<Change>,
    /// Samples are kept as files in a folder beside the project file, not inside it.
    #[serde(default)]
    pub samples_beside: bool,
    /// The swing of every pattern that has none of its own. See `Pattern::swing`.
    #[serde(default)]
    pub swing: u8,
    /// What is drawn inside the blocks of every lane that has no choice of its own.
    #[serde(default)]
    pub block_display: BlockDisplay,
    /// The settings tagged for the controller editor, in the order they were tagged.
    #[serde(default)]
    pub tagged: Vec<ParamRef>,
    /// The views of the controller editor.
    #[serde(default)]
    pub desks: Vec<Arc<Desk>>,
    /// The controls of MIDI hardware that were learned, and what each moves.
    #[serde(default)]
    pub midi: Vec<MidiLink>,
    /// The key the song starts in. A song with none shows no chord as inside or outside a key.
    #[serde(default)]
    pub key: Option<Key>,
    /// The chord track: the chords along the song, in the order they play. No two overlap.
    #[serde(default)]
    pub chords: Vec<SongChord>,
    /// Changes of key along the song, in order.
    #[serde(default)]
    pub key_changes: Vec<KeyChange>,
    /// The chord progressions that are kept with the project, in the order they were saved.
    #[serde(default)]
    pub progressions: Vec<Progression>,
    /// The groups of modules. A group may be inside another.
    #[serde(default)]
    pub groups: Vec<Group>,
    /// Patterns to be started by hand.
    #[serde(default)]
    pub launcher: Launcher,
    /// The automation tracks of the song: a line across the whole song for a setting.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub automation: Vec<Arc<Automation>>,
    /// What the keys play where they play several modules at once.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keyboard: Vec<KeyZone>,
    /// The words that were put right for the modules that sing: the word in small letters,
    /// and its sounds as they were typed, "m ee - k oo".
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub said: BTreeMap<String, String>,
    /// The letters, A to Z, that have a name, a setting to move or an order of owners.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub letters: BTreeMap<char, Letter>,
    /// While the song editor records, a knob that is turned by hand becomes an automation
    /// track of its setting.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub knobs_to_tracks: bool,
    /// The bench of the sample editor: the samples that are in no slot of a module.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bench: Vec<BenchSample>,
    /// The id the next new thing gets. Ids are never used twice, so undo does not wind this back.
    pub next_id: Id,
}

fn four_four() -> (u32, u32) {
    (4, 4)
}

/// What is drawn inside a block of the song, beside its name.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BlockDisplay {
    /// The name alone.
    #[default]
    Name,
    /// A tick for each note start, taller for a louder note.
    Rhythm,
    /// A row for each sound, with a dot for each hit.
    Hits,
    /// One line that follows the tune up and down.
    Contour,
    /// Every note, by pitch and length.
    Roll,
    /// Shading that is stronger where more is going on.
    Activity,
}

impl BlockDisplay {
    pub const ALL: [BlockDisplay; 6] =
        [Self::Name, Self::Rhythm, Self::Hits, Self::Contour, Self::Roll, Self::Activity];

    pub fn name(self) -> &'static str {
        match self {
            Self::Name => "Name",
            Self::Rhythm => "Rhythm strip",
            Self::Hits => "Hit grid",
            Self::Contour => "Contour",
            Self::Roll => "Mini piano roll",
            Self::Activity => "Activity bar",
        }
    }
}

/// A note of a pattern as a picture of the pattern shows it. Times are in rows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NoteSpan {
    pub track: usize,
    pub start: f32,
    pub length: f32,
    pub step: Step,
    /// 0 to `FULL_VOLUME`.
    pub volume: u8,
}

/// How long a bar of a time signature lasts.
pub fn bar_ticks((beats, unit): (u32, u32)) -> Tick {
    beats as Tick * TICKS_PER_BEAT * 4 / unit.max(1) as Tick
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Marker {
    pub id: Id,
    pub tick: Tick,
    pub name: String,
}

/// A change of tempo or of time signature part of the way through the song.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Change {
    pub id: Id,
    pub tick: Tick,
    pub to: ChangeTo,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum ChangeTo {
    /// Beats a minute.
    Tempo(f64),
    Signature(u32, u32),
}

impl ChangeTo {
    pub fn is_tempo(&self) -> bool {
        matches!(self, ChangeTo::Tempo(_))
    }
}

/// A chord of the chord track, and when it plays.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SongChord {
    pub id: Id,
    pub start: Tick,
    pub length: Tick,
    pub chord: Chord,
}

impl SongChord {
    pub fn end(&self) -> Tick {
        self.start + self.length
    }
}

/// A change of key part of the way through the song.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct KeyChange {
    pub id: Id,
    pub tick: Tick,
    pub key: Key,
}

/// A chord of a chord progression, and how long it lasts.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProgressionChord {
    pub chord: Chord,
    pub length: Tick,
}

/// A chord progression: a series of chords with a name, that is not at any place in the song.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Progression {
    pub name: String,
    pub chords: Vec<ProgressionChord>,
}

impl Progression {
    pub fn length(&self) -> Tick {
        self.chords.iter().map(|chord| chord.length).sum()
    }
}

/// A bar of the song.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bar {
    /// Counted from 0.
    pub number: u32,
    pub start: Tick,
    /// Shorter than its time signature says when a new time signature cuts it off.
    pub length: Tick,
    pub time_signature: (u32, u32),
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Module {
    pub id: Id,
    /// Which module it is, as its descriptor names it: `noot.synth`.
    pub kind: String,
    pub name: String,
    /// 0xRRGGBB.
    pub colour: u32,
    /// Where its box is on the module editor's floor.
    pub pos: [f32; 2],
    /// One value for each parameter of the descriptor.
    pub params: Vec<f32>,
    /// One entry for each sample slot.
    pub samples: Vec<Option<SampleRef>>,
    pub mute: bool,
    pub solo: bool,
    pub bypass: bool,
    /// The pattern this module loops while the song plays in pattern mode.
    pub pattern: Option<Id>,
    /// The parameters that have a knob on the module's box in the graph.
    #[serde(default)]
    pub small: Vec<usize>,
    /// The time settings that are held in beats, and how many beats each lasts. They follow
    /// the tempo, and their value in `params` is not used.
    #[serde(default)]
    pub beats: BTreeMap<usize, f32>,
    /// How loud everything it puts out is, in dB: its fader in the mixer view. At `SILENT`
    /// nothing is heard at all.
    #[serde(default)]
    pub volume: f32,
    /// Where its sound sits, from -1.0, all the way left, to 1.0.
    #[serde(default)]
    pub pan: f32,
    /// The group it is in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<Id>,
    /// Whose patterns it plays. The patterns it has of its own are kept while it plays those
    /// of another, and are not played.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub plays: Plays,
    /// The line of words in each text slot of a module that sings. A slot that is not
    /// listed has no words.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub text: Vec<String>,
    /// For a module that sings: the text slot that each track of its patterns sings. A
    /// track that is not listed sings the slot of its own number.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sings: Vec<usize>,
    /// For a module that sings: the text slots that are sung one syllable for each note of
    /// a track, and not as a line. In order, each once.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub by_note: Vec<usize>,
    /// For a module that records loops: what it has recorded into its slots, the oldest
    /// first. The sample that a slot plays is in `samples`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub takes: Vec<Take>,
    /// For a module that sings a recording again: the notes of the recording that were put on
    /// a pitch by hand, or silenced.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub by_hand: Vec<SungNote>,
    /// For the same module: the notes of the recording that were cut in two or joined by hand,
    /// in the order in which that was done.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cuts: Vec<NoteCut>,
    /// The file with a recording of it, while it is frozen: the file is played in its place.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frozen: Option<String>,
    /// For a plugin: what it keeps beside its settings, in the store that the samples are in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<SampleRef>,
    /// For a module that records into a sample slot of another module: that module, and
    /// which of its slots.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub records_into: Option<(Id, usize)>,
    /// For a module with slots of saved settings: what was saved to each slot, a value for
    /// each setting that a slot keeps, in the order of the module. None for an empty slot.
    /// A slot that is not listed is empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub saved: Vec<Option<Vec<f32>>>,
    /// For a module whose sound is drawn: how wide and how tall its box is on the floor. At
    /// 0 it is as large as a new box of its kind.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub size: [f32; 2],
}

impl Module {
    /// All that it has in the store of samples: those in its slots, the takes that are kept, and
    /// the state of a plugin.
    pub fn sounds(&self) -> impl Iterator<Item = &SampleRef> {
        let takes = self.takes.iter().map(|take| &take.sample);
        self.samples.iter().flatten().chain(takes).chain(&self.state)
    }
}

/// A note of a recording of a voice, as the user wants it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SungNote {
    /// A place in the middle of the note, in seconds from the start of the recording. The note
    /// that is found there is the one that is meant.
    pub at: f64,
    /// The step it is put on, or a pitch between two steps. None for as it is without.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pitch: Option<f32>,
    /// It is not heard.
    #[serde(default)]
    pub silent: bool,
    /// How much is kept of its vibrato, its drift and its slides, from 0 to 1. None for as much
    /// as the settings of the module say.
    #[serde(default)]
    pub keeps: [Option<f32>; 3],
    /// How much later than it was sung its start is heard, and its end, in seconds.
    #[serde(default)]
    pub moved: [f64; 2],
}

/// Where a note of a recording of a voice was cut in two, or joined to the next.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct NoteCut {
    /// In seconds from the start of the recording.
    pub at: f64,
    pub join: bool,
}

/// A loop that was recorded into a slot of a module.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Take {
    pub slot: usize,
    /// The takes of a slot are counted from 1.
    pub number: u32,
    pub sample: SampleRef,
    /// How many beats it lasts.
    pub beats: f32,
}

/// Whose part a module plays. A part is the patterns of one module or of one group, and
/// their lane in the song: the `module` of a pattern and of a lane is whose part it is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Plays {
    /// Its own.
    #[default]
    Own,
    /// That of a group, or of another module. If that module plays the part of another
    /// again, it is the part of that one.
    Part(Id),
    /// None: it is played only what comes along its note links.
    Nothing,
}

/// Several modules that are shown and handled as one. The engine knows nothing of groups but
/// that a group can have patterns, and how its own level and pan, its mute, its solo and its
/// bypass work on the links that leave it: the modules inside play and are linked as any others.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Group {
    pub id: Id,
    pub name: String,
    /// The group this one is inside.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<Id>,
    /// A group is one box in the module editor unless it, or something in it, is selected:
    /// then its modules are on the floor with a frame around them. Kept open, it is always
    /// drawn that way.
    #[serde(default)]
    pub kept_open: bool,
    /// Where the group was put. Its box is drawn where the modules in it are.
    pub pos: [f32; 2],
    /// The settings of the modules inside that have a knob on the box of the group.
    pub shown: Vec<ParamRef>,
    /// Split out, each module inside has a lane of its own in the song editor. If not, the
    /// group has one lane, on which the blocks of its modules are handled together.
    pub split: bool,
    /// The pattern of its own that the group loops while the song plays in pattern mode. It
    /// is played by the modules that play the part of the group.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pattern: Option<Id>,
    /// How loud everything that leaves the group is, in dB, as the volume of a module.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub volume: f32,
    /// From -1.0 to 1.0. It is added to the pan of whatever the sound leaves the group by.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub pan: f32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub mute: bool,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub solo: bool,
    /// What comes into the group goes on as it is, past the modules inside.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub bypass: bool,
}

/// A sample on the bench of the sample editor. It is in no slot of a module, and no module
/// plays it: it is there to be cut up, and its cuts are sent to slots.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BenchSample {
    pub id: Id,
    pub sample: SampleRef,
    /// It is saved with the project. One that is not kept is gone when the project is closed.
    #[serde(default)]
    pub keep: bool,
    /// The parts of the mix that the sample is, each a sound as long as the sample: the
    /// drums, the bass, the voice. The sample editor shows each as a lane under the sample.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stems: Vec<Stem>,
}

impl BenchSample {
    /// The hash of each sound that the sample needs: its own, the one it was loaded as, and
    /// those of its stems.
    pub fn sounds(&self) -> impl Iterator<Item = &str> {
        let own = [self.sample.hash.as_str(), self.sample.original.as_str()];
        own.into_iter().chain(self.stems.iter().map(|stem| stem.hash.as_str())).filter(|hash| !hash.is_empty())
    }
}

/// One part of a mix: a sound in the sample store that is as long as the sample it is a
/// stem of.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Stem {
    pub name: String,
    pub hash: String,
}

/// A sample in the project's sample store.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SampleRef {
    /// The hash of the file it came from.
    pub hash: String,
    pub name: String,
    /// The part that goes round when a module loops the sample: from this frame up to, not
    /// including, that one. With none, all of it goes round.
    #[serde(default)]
    pub loop_points: Option<(u32, u32)>,
    /// At the end of the loop the sound turns round and plays backwards to its start, and
    /// turns round again there.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub back_and_forth: bool,
    /// Where the sample is cut into slices, for a module that plays them: the frame at which
    /// each slice after the first starts, in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub slices: Vec<u32>,
    /// The hash of the sound as it was loaded, once an edit has made another sound of it.
    /// Empty while the sample is as it was loaded.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub original: String,
    /// The zones of a sample that holds many recorded sounds, such as the instrument of a
    /// SoundFont file: which part of it plays for which notes, and how. One zone after
    /// another, each as the numbers the module interface lists (`zone`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub zones: Vec<f64>,
    /// The file an instrument was taken out of: the SoundFont file, whose other instruments
    /// can be chosen in its place. Empty for a sample that is a file of its own.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub file: String,
    /// The tempo of the sample and where its beats are, once it was given or found.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grid: Option<Grid>,
}

/// The tempo of a sample and where its beats and bars are. The sample editor draws its grid
/// from it, snaps to it and splits by it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Grid {
    /// Beats a minute.
    pub tempo: f64,
    /// The frame of the first beat of bar 1.
    pub first: u32,
    /// How many beats a bar has.
    pub beats: u32,
    /// The frame of each beat that was found in the sound, in order, when the grid follows
    /// those beats: the tempo of a band moves. Empty for a steady grid, which has a beat every
    /// `60 / tempo` seconds, before `first` and after it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub found: Vec<u32>,
}

impl Grid {
    /// The frame of each beat from the start of a sample of this many frames to its end, at
    /// `rate` frames a second. With each is its number: 0 is the first beat of bar 1, and a
    /// beat before it has a number under 0. Before the first beat that was found, and after
    /// the last, the beats go on at the tempo.
    pub fn lines(&self, rate: f64, frames: usize) -> Vec<(i64, usize)> {
        let beat = rate * 60.0 / self.tempo.max(1.0);
        if let (Some(start), Some(end)) = (self.found.first(), self.found.last()) {
            // The beat that was found nearest to the first beat of bar 1 is that beat.
            let nearest = |(_, at): &(usize, &u32)| at.abs_diff(self.first);
            let zero = self.found.iter().enumerate().min_by_key(nearest).map_or(0, |(n, _)| n) as i64;
            let (start, end, last) = (*start as f64, *end as f64, self.found.len() as i64 - 1);
            let before = (1..=(start / beat).floor() as i64).rev().map(|n| (-n, start - n as f64 * beat));
            let found = self.found.iter().enumerate().map(|(n, at)| (n as i64, *at as f64));
            let after = (1..).map(|n| (last + n, end + n as f64 * beat));
            return before
                .chain(found)
                .chain(after)
                .map(|(n, at)| (n - zero, at.round()))
                .take_while(|(_, at)| *at <= frames as f64)
                .map(|(n, at)| (n, at as usize))
                .collect();
        }
        let before = (self.first as f64 / beat).floor() as i64;
        let at = |n: i64| (self.first as f64 + n as f64 * beat).round();
        (-before..)
            .map(|n| (n, at(n)))
            .take_while(|(_, at)| *at <= frames as f64)
            .map(|(n, at)| (n, at as usize))
            .collect()
    }

    /// The grid of a piece that is cut out of the sample: the frames from `from` up to `to`,
    /// at `rate` frames a second. The first bar line in the piece is its bar 1, or its first
    /// beat when it has no bar line. None for a piece with fewer than two beats: a single hit
    /// has no tempo.
    pub fn part(&self, rate: f64, from: usize, to: usize) -> Option<Grid> {
        let lines = self.lines(rate, to);
        let inside: Vec<&(i64, usize)> = lines.iter().filter(|(_, at)| *at >= from).collect();
        let beats = self.beats.max(1) as i64;
        let bar = inside.iter().find(|(number, _)| number.rem_euclid(beats) == 0);
        let first = (bar.or(inside.first())?.1 - from) as u32;
        let found = match self.found.is_empty() {
            true => Vec::new(),
            false => inside.iter().map(|(_, at)| (at - from) as u32).collect(),
        };
        (inside.len() >= 2).then_some(Grid { tempo: self.tempo, first, beats: self.beats, found })
    }

    /// How many beats there are from one frame of the sample to another, at `rate` frames a
    /// second: 4 for a bar of four beats. Where the grid follows beats that were found, a
    /// part of a beat is counted by where it is between two of them. Before the first of
    /// them and after the last, the beats are counted at the tempo, as `lines` draws them.
    pub fn beats_between(&self, rate: f64, from: usize, to: usize) -> f64 {
        let beat = rate * 60.0 / self.tempo.max(1.0);
        if self.found.len() < 2 {
            return (to as f64 - from as f64) / beat;
        }
        let last = self.found.len() - 1;
        let (start, end) = (self.found[0] as f64, self.found[last] as f64);
        let place = |frame: usize| {
            let frame = frame as f64;
            if frame <= start {
                return (frame - start) / beat;
            }
            if frame >= end {
                return last as f64 + (frame - end) / beat;
            }
            let after = self.found.partition_point(|at| (*at as f64) < frame);
            let (before, next) = (self.found[after - 1] as f64, self.found[after] as f64);
            (after - 1) as f64 + (frame - before) / (next - before).max(1.0)
        };
        place(to) - place(from)
    }

    /// The number of the beat that is at this frame, of the beats that `lines` gave. None when
    /// no beat is there.
    pub fn beat_at(lines: &[(i64, usize)], frame: usize) -> Option<i64> {
        let after = lines.partition_point(|(_, at)| *at < frame.saturating_sub(1));
        lines.get(after).filter(|(_, at)| at.abs_diff(frame) <= 1).map(|(number, _)| *number)
    }

    /// What a beat is called, by its number: "bar 17", or "bar 17 beat 3".
    pub fn name_of(&self, number: i64) -> String {
        match self.bar_and_beat(number) {
            (bar, 1) => format!("bar {bar}"),
            (bar, beat) => format!("bar {bar} beat {beat}"),
        }
    }

    /// The bar and the beat of a beat by its number, both counted from 1. The bar before
    /// bar 1 is bar 0.
    pub fn bar_and_beat(&self, number: i64) -> (i64, u32) {
        let beats = self.beats.max(1) as i64;
        (number.div_euclid(beats) + 1, number.rem_euclid(beats) as u32 + 1)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum LinkKind {
    Audio,
    Note,
    Control,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Link {
    pub id: Id,
    pub kind: LinkKind,
    pub from: Id,
    pub from_port: usize,
    pub to: Id,
    pub to_port: usize,
    /// In dB. `SILENT` and below is no sound at all.
    pub volume: f32,
    /// From -1, all of it on the left, to 1, all of it on the right.
    #[serde(default)]
    pub pan: f32,
    #[serde(default)]
    pub muted: bool,
    /// The gate, and the limiter or compressor, are off unless they are here: they cost
    /// processor time. The sound goes through them in this order, and then through the
    /// volume and the pan.
    #[serde(default)]
    pub gate: Option<Gate>,
    #[serde(default)]
    pub dynamics: Option<Dynamics>,
    /// How a control link moves its parameter, which is the one numbered `to_port`. A control
    /// link with none moves it over the whole of its range.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub control: Option<Control>,
}

/// How a control link moves the parameter it goes to. What the modulator puts out runs from
/// -1 to 1. At 0 the parameter is where it is set: its base value. At 1 it is at `max`, and
/// at -1 at `min`, when the multiplier is 1.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Control {
    /// The ends of the way, in the unit of the parameter.
    pub min: f32,
    pub max: f32,
    /// How much of the way the link goes: 0.5 is half of it. Below 0 it goes the other way.
    pub multiplier: f32,
    pub curve: Curve,
}

/// The shape of the way a control link follows its modulator.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Curve {
    #[default]
    Linear,
    /// Slow to start and fast at the end.
    Exp,
    /// Fast to start and slow at the end.
    Log,
    /// Slow at both ends.
    S,
}

impl Curve {
    pub const ALL: [Curve; 4] = [Self::Linear, Self::Exp, Self::Log, Self::S];

    pub fn name(self) -> &'static str {
        match self {
            Self::Linear => "Linear",
            Self::Exp => "Exp",
            Self::Log => "Log",
            Self::S => "S",
        }
    }

    /// Where a value from 0 to 1 comes out, also from 0 to 1.
    pub fn shape(self, x: f32) -> f32 {
        match self {
            Self::Linear => x,
            Self::Exp => x * x,
            Self::Log => x * (2.0 - x),
            Self::S => x * x * (3.0 - 2.0 * x),
        }
    }

    /// The other way round: the value from 0 to 1 that `shape` turns into `y`.
    pub fn unshape(self, y: f32) -> f32 {
        match self {
            Self::Linear => y,
            Self::Exp => y.sqrt(),
            Self::Log => 1.0 - (1.0 - y).sqrt(),
            Self::S => 0.5 - ((1.0 - 2.0 * y).asin() / 3.0).sin(),
        }
    }
}

/// A setting of a module: the one numbered `param` in the list its kind gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ParamRef {
    pub module: Id,
    pub param: usize,
}

/// What a control of MIDI hardware moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MidiTarget {
    /// A controller of the controller editor. `axis` 1 is the way down of a viewport.
    Controller { id: Id, axis: usize },
    /// A setting of a module, moved along the whole travel of its knob.
    Param(ParamRef),
}

/// A control of MIDI hardware that was learned: the controller of this number (a "CC") on
/// this channel, counted from 0, moves the target. A target has one control at most.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MidiLink {
    pub channel: u8,
    pub control: u8,
    pub target: MidiTarget,
}

/// A view of the controller editor: a desk with a name, and the controllers laid out on it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Desk {
    pub id: Id,
    pub name: String,
    pub controllers: Vec<Controller>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Controller {
    pub id: Id,
    pub name: String,
    /// Where its top left corner is on the desk, and how big it is, in points.
    pub pos: [f32; 2],
    pub size: [f32; 2],
    pub kind: ControllerKind,
}

/// How far a controller takes a setting: from `from` at one end of its travel to `to` at
/// the other, in the unit of the setting.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Way {
    pub target: ParamRef,
    pub from: f32,
    pub to: f32,
    pub curve: Curve,
}

/// A setting of a viewport, with the value it has at each corner: top left, top right,
/// bottom left, bottom right.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Corners {
    pub target: ParamRef,
    pub values: [f32; 4],
}

/// A position of a switch, and the values it gives to settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Position {
    pub name: String,
    pub sets: Vec<(ParamRef, f32)>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ControllerKind {
    /// A knob and a slider stand where their setting is, and keep no place of their own.
    Knob(Way),
    Slider(Way),
    /// Pressed, the setting is at the `to` of the way, and let go at its `from`. With
    /// `toggle` each press changes it over, and it stays.
    Button {
        way: Way,
        toggle: bool,
    },
    /// Two settings, one for each end. With the fader at the left (`at` 0) the first is at
    /// its `to` and the second at its `from`, and at the right the other way round.
    CrossFader {
        ends: [Option<Way>; 2],
        at: f32,
    },
    /// A box with a dot that is moved. `at` is where the dot is: across from the left, and
    /// down from the top, each from 0 to 1 and each shaped by its curve. The settings are
    /// blended between the values they have at the corners.
    Viewport {
        sets: Vec<Corners>,
        curves: [Curve; 2],
        at: [f32; 2],
    },
    /// A lever with two or three positions, the top one first. `at` is the one it is in.
    Switch {
        positions: Vec<Position>,
        at: usize,
    },
    /// A button that takes controllers of its view back to where they stood when the scene
    /// was stored: each controller with its place. They are there after `fade` seconds, or
    /// at once with a fade of 0.
    Scene {
        places: Vec<(Id, [f32; 2])>,
        fade: f32,
    },
    /// Shows how loud a module is.
    Meter(Id),
    /// A name and a rule, to tidy the desk.
    Label,
    /// The slots of a looper, as buttons.
    Loops(Id),
    /// The squares of a routing matrix.
    Grid(Id),
    /// Tap, faster and slower for a moment, and the tempo itself.
    Tempo,
    /// A button that starts a scene of the launcher, or only the slot it has for one part.
    Launch {
        scene: Id,
        part: Option<Id>,
    },
    /// A button that has the keys play a module or a group, or with none the split.
    Play(Option<Id>),
}

/// A stretch of the keys that plays a module, where the keys play several at once. Where
/// two stretches have the same key, it plays both.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyZone {
    /// The module, or the group, whose part it plays.
    pub plays: Id,
    /// The first and the last note.
    pub low: Step,
    pub high: Step,
    /// It is played this many semitones higher.
    pub up: Step,
}

impl ControllerKind {
    /// It stands somewhere along a travel, so it can be put there: by a scene, by the moves
    /// that were recorded, and by a learned control of MIDI hardware.
    pub fn has_a_place(&self) -> bool {
        use ControllerKind::*;
        !matches!(self, Scene { .. } | Meter(_) | Label | Loops(_) | Grid(_) | Tempo | Launch { .. } | Play(_))
    }

    /// The module that the whole of it is about.
    pub fn module(&self) -> Option<Id> {
        match self {
            Self::Meter(module) | Self::Loops(module) | Self::Grid(module) => Some(*module),
            Self::Launch { part, .. } | Self::Play(part) => *part,
            _ => None,
        }
    }

    /// The settings the controller sets.
    pub fn targets(&self) -> Vec<ParamRef> {
        match self {
            Self::Knob(way) | Self::Slider(way) | Self::Button { way, .. } => vec![way.target],
            Self::CrossFader { ends, .. } => ends.iter().flatten().map(|way| way.target).collect(),
            Self::Viewport { sets, .. } => sets.iter().map(|corners| corners.target).collect(),
            Self::Switch { positions, .. } => {
                positions.iter().flat_map(|position| position.sets.iter().map(|(target, _)| *target)).collect()
            }
            _ => Vec::new(),
        }
    }

    /// Where it stands, for the kinds that keep a place of their own. A switch is at the
    /// number of its position.
    pub fn place(&self) -> Option<[f32; 2]> {
        match self {
            Self::CrossFader { at, .. } => Some([*at, 0.0]),
            Self::Viewport { at, .. } => Some(*at),
            Self::Switch { at, .. } => Some([*at as f32, 0.0]),
            _ => None,
        }
    }

    /// Puts it at a place, kept inside its travel, and gives back where that is. The kinds
    /// that keep no place of their own are left as they are.
    pub fn put(&mut self, at: [f32; 2]) -> [f32; 2] {
        let unit = at.map(|along| along.clamp(0.0, 1.0));
        match self {
            Self::CrossFader { at: stands, .. } => *stands = unit[0],
            Self::Viewport { at: stands, .. } => *stands = unit,
            Self::Switch { at: stands, positions } => {
                *stands = (at[0].max(0.0) as usize).min(positions.len().saturating_sub(1));
                return [*stands as f32, 0.0];
            }
            _ => {}
        }
        unit
    }

    /// The controller without what it has to do with a module that is going away, or None
    /// if nothing would be left of it.
    pub fn without(self, module: Id) -> Option<Self> {
        match &self {
            Self::Meter(of) | Self::Loops(of) | Self::Grid(of) if *of == module => return None,
            Self::Launch { part: Some(part), .. } | Self::Play(Some(part)) if *part == module => return None,
            _ => {}
        }
        self.aimed(|target| (target.module != module).then_some(target))
    }

    /// The controller with each setting that it sets where `now` says the setting is. `now`
    /// gives None for a setting that is gone: the controller then sets it no longer. None if
    /// nothing would be left of the controller.
    pub fn aimed(mut self, now: impl Fn(ParamRef) -> Option<ParamRef>) -> Option<Self> {
        match &mut self {
            Self::Knob(way) | Self::Slider(way) | Self::Button { way, .. } => way.target = now(way.target)?,
            Self::CrossFader { ends, .. } => {
                let moved = |way: Way| Some(Way { target: now(way.target)?, ..way });
                ends.iter_mut().for_each(|end| *end = end.and_then(moved));
            }
            Self::Viewport { sets, .. } => {
                let moved = |corners: Corners| Some(Corners { target: now(corners.target)?, ..corners });
                *sets = std::mem::take(sets).into_iter().filter_map(moved).collect();
            }
            Self::Switch { positions, .. } => {
                let moved = |(target, value): (ParamRef, f32)| Some((now(target)?, value));
                for position in positions {
                    position.sets = std::mem::take(&mut position.sets).into_iter().filter_map(moved).collect();
                }
            }
            _ => {}
        }
        Some(self)
    }
}

/// The simple gate of a link. The link is silent while the sound is below a level.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Gate {
    /// In dB.
    pub level: f32,
    /// How long the gate takes to shut, in milliseconds.
    pub release: f32,
}

/// What holds the loud parts back on a link. Levels are in dB.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Dynamics {
    /// Nothing gets past the ceiling.
    Limiter { ceiling: f32 },
    /// What is over the threshold is `ratio` times less over it afterwards.
    /// Then everything is turned up by `makeup`.
    Compressor {
        threshold: f32,
        ratio: f32,
        #[serde(default)]
        makeup: f32,
    },
}

/// The most swing there can be.
pub const MOST_SWING: u8 = 25;
/// The pan of a cell that is the right. Half of it is the middle.
pub const PAN_RIGHT: u8 = 0x80;

/// The bottom of a volume control, in dB.
pub const SILENT: f32 = -60.0;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pattern {
    pub id: Id,
    /// The module or the group whose part it is in. A pattern of recorded moves belongs to a
    /// view of the controller editor, and has the id of that view here.
    pub module: Id,
    pub name: String,
    pub rows: u32,
    pub rows_per_beat: u32,
    /// The time signature, as (beats in a bar, the note that gets one beat): (7, 8) is 7/8.
    pub time_signature: (u32, u32),
    /// How late the second row of each pair of rows is played, in hundredths of the pair:
    /// 0 is straight time and `MOST_SWING` puts it half a row late. A pattern with none has
    /// the swing of the song.
    #[serde(default)]
    pub swing: Option<u8>,
    pub tracks: Vec<Arc<Track>>,
    /// The letter columns, after the tracks: the cells of each letter, by row. A cell is
    /// 0 to `KNOB_TOP`. A pattern and its variations have the same.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub letters: BTreeMap<char, BTreeMap<u32, u8>>,
    /// The parameter columns, after the letter columns: the recorded moves of controllers,
    /// and what a project from before the letters has more of than there are letters.
    #[serde(default)]
    pub columns: Vec<ParamColumn>,
    /// Lines drawn by hand, that settings of the pattern's module follow while it plays.
    #[serde(default)]
    pub lines: Vec<Line>,
    /// How the pattern follows the chords of the song.
    #[serde(default)]
    pub follow: Follow,
    /// The original this pattern is a variation of. A variation has the settings of its
    /// original, and its cells but for the parts it has overwritten (`Cell::over`): those
    /// are all that is saved of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<Id>,
    /// The number of a variation among those of its original, from 2 up: the original is
    /// number 1. A pattern that is not a variation has 0.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub number: u32,
    /// How the pattern is fitted to the song: this many of its own beats are played in the
    /// time of this many beats of the song. (3, 4) is three against four. With none, a beat
    /// of the pattern is a beat of the song.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fit: Option<(u32, u32)>,
    /// How many effect columns each track has after its first: 0 to `MORE_EFFECTS`.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub more_effects: u8,
}

fn is_zero<T: Default + PartialEq>(number: &T) -> bool {
    *number == T::default()
}

/// Patterns as they are saved: of a variation, only what it has overwritten.
fn saved_patterns<S: serde::Serializer>(patterns: &[Arc<Pattern>], to: S) -> Result<S::Ok, S::Error> {
    let saved = |pattern: &Arc<Pattern>| match pattern.base {
        Some(_) => Arc::new(pattern.overwrites()),
        None => pattern.clone(),
    };
    to.collect_seq(patterns.iter().map(saved))
}

/// Patterns as they are opened: each variation follows its original again.
fn opened_patterns<'de, D: serde::Deserializer<'de>>(from: D) -> Result<Vec<Arc<Pattern>>, D::Error> {
    let mut patterns = Vec::<Arc<Pattern>>::deserialize(from)?;
    for i in 0..patterns.len() {
        let original = patterns[i].base.and_then(|id| patterns.iter().find(|p| p.id == id)).cloned();
        if let Some(original) = original {
            patterns[i] = Arc::new(patterns[i].following(&original));
        }
    }
    Ok(patterns)
}

/// How a pattern follows the chords of the song.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum FollowMode {
    /// Not at all: it stays where it is and never changes pitch.
    #[default]
    Off,
    /// It moves in time with the chords, and never changes pitch.
    Lock,
    /// It moves with the chords, and all of it goes up or down as far as the root of the
    /// chord is from the root of the chord it was written against.
    Shift,
    /// It moves with the chords, and each note keeps its place in the chord.
    Smart,
}

impl FollowMode {
    pub const ALL: [FollowMode; 4] = [FollowMode::Off, FollowMode::Lock, FollowMode::Shift, FollowMode::Smart];

    pub fn name(self) -> &'static str {
        ["Off", "Lock", "Shift", "Smart"][self as usize]
    }

    /// Whether the notes of the pattern change with the chord.
    pub fn changes_pitch(self) -> bool {
        matches!(self, FollowMode::Shift | FollowMode::Smart)
    }
}

/// A mapping of the user's own: under this chord, one note of the pattern plays as another.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct OwnMapping {
    pub under: Chord,
    /// The note as it is written, and the note that plays in its place: 0 for C up to 11 for B.
    pub from: u8,
    pub to: u8,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Follow {
    pub mode: FollowMode,
    /// The reference chord, which the pattern was written against, and the reference key,
    /// which was in force there. None until they are chosen.
    pub reference: Option<(Chord, Key)>,
    /// Keep notes close: a note that changes is put in the octave nearest to where it was
    /// written.
    pub close: bool,
    pub own: Vec<OwnMapping>,
}

impl Default for Follow {
    fn default() -> Self {
        Self { mode: FollowMode::Off, reference: None, close: true, own: Vec::new() }
    }
}

impl Follow {
    /// The note that is heard for a note of the pattern as it is written, where this chord
    /// plays in this key. It is the note as written where there is no chord, for a pattern
    /// that does not change pitch, and for a pinned note.
    pub fn heard(&self, step: Step, pinned: bool, under: Option<(Chord, Key)>) -> Step {
        let (Some((from, from_key)), Some((to, to_key)), false) = (self.reference, under, pinned) else { return step };
        let note = step.rem_euclid(12);
        if !self.mode.changes_pitch() {
            step
        } else if let Some(own) = self.own.iter().find(|own| own.under == to && own.from as Step == note) {
            // The nearest note of that name: from 5 down to 6 up.
            step + (own.to as Step - note + 5).rem_euclid(12) - 5
        } else if self.mode == FollowMode::Shift {
            step + shift(from, to)
        } else {
            Smart { from, from_key, to, to_key, close: self.close }.heard(step)
        }
    }
}

/// A line drawn by hand in a pattern, for one setting of the module that plays the pattern.
/// While the pattern plays, the setting is where the line is.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Line {
    pub param: usize,
    /// The corners of the line, in order of time: how far into the pattern each is, and
    /// where the knob is there, from 0 at the bottom of its travel to 1 at the top.
    pub points: Vec<(Tick, f32)>,
}

impl Line {
    /// Where the knob is at a time: straight from each corner to the next, and level before
    /// the first corner and after the last. Nothing for a line with no corners.
    pub fn at(&self, tick: Tick) -> Option<f32> {
        let next = self.points.partition_point(|point| point.0 <= tick);
        match (next.checked_sub(1).map(|before| self.points[before]), self.points.get(next)) {
            (Some((from, a)), Some(&(to, b))) => Some(a + (b - a) * (tick - from) as f32 / (to - from) as f32),
            (Some((_, level)), None) | (None, Some(&(_, level))) => Some(level),
            (None, None) => None,
        }
    }

    /// The line from `from` to `to`, as corners counted from `from`: one at each end, and
    /// those that are between. Nothing for a line with no corners.
    pub fn part(&self, from: Tick, to: Tick) -> Vec<(Tick, f32)> {
        let (Some(first), Some(last)) = (self.at(from), self.at(to)) else { return Vec::new() };
        let between = self.points.iter().filter(|corner| corner.0 > from && corner.0 < to);
        let between = between.map(|corner| (corner.0 - from, corner.1));
        [(0, first)].into_iter().chain(between).chain([(to - from, last)]).collect()
    }

    /// Whether the line has a corner before `tick` and one after it: it is not level there
    /// by itself.
    fn runs_through(&self, tick: Tick) -> bool {
        self.points.first().is_some_and(|first| first.0 < tick) && self.points.last().is_some_and(|last| last.0 > tick)
    }
}

/// An automation track: a line across the whole song for one setting of a module. While the
/// song plays, the setting is where the line is. The corners of the line are places in the
/// song. A setting has one track at the most.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Automation {
    pub id: Id,
    pub module: Id,
    pub line: Line,
}

/// A column of a pattern that sets a parameter of a module, which need not be the module the
/// pattern plays. A cell says where the knob goes: 0 is the bottom of its travel and
/// `KNOB_TOP` is the top. The parameter stays there until something else sets it.
///
/// A column of recorded moves is for a controller: `module` is then the id of the controller
/// and a cell is where it stands, with `param` 1 for the way down of a viewport and 0
/// otherwise. A cell for a switch is the number of a position.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ParamColumn {
    pub module: Id,
    pub param: usize,
    pub cells: BTreeMap<u32, u8>,
}

/// The cell of a parameter column that puts the knob at the top of its travel.
pub const KNOB_TOP: u8 = 0xFF;

/// The letters that a project has.
pub const LETTERS: std::ops::RangeInclusive<char> = 'A'..='Z';

/// A letter of the project: it moves settings of modules from the cells of its column in a
/// pattern.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Letter {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// The settings it moves. A setting is here once at the most.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub moves: Vec<Assignment>,
    /// Owners of patterns, the highest first. While patterns of two owners play that both
    /// have a column of the letter, the cells of the higher one count. An owner that is not
    /// here comes after those that are: see `Document::owners_of`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub order: Vec<Id>,
}

/// A setting in the list of a letter, with how the letter moves it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Assignment {
    pub target: ParamRef,
    pub how: How,
}

/// How a letter moves a setting.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum How {
    /// For a setting with a knob. The cell 00 puts the knob at `min` and `KNOB_TOP` puts it
    /// at `max`: both are places along the travel of the knob, from 0 at its bottom to 1 at
    /// its top. With `inverse`, a cell does what its mirror does: 00 what `KNOB_TOP` did.
    Range { min: f32, max: f32, curve: Curve, inverse: bool },
    /// For a setting with positions. Each stretch of cell values, from its first value to
    /// its last, chooses a position. A value that is in no stretch chooses `default`.
    Positions { values: Vec<(u8, u8, usize)>, default: usize },
}

/// What a cell of a letter column does with a setting.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Moved {
    /// The knob goes here, from 0 at the bottom of its travel to 1 at the top.
    Knob(f32),
    /// The setting goes to this position.
    Position(usize),
}

impl How {
    /// The whole travel of a knob.
    pub const FULL: How = How::Range { min: 0.0, max: 1.0, curve: Curve::Linear, inverse: false };

    /// How a setting with this many positions is moved at first. With two, 00 chooses the
    /// first and every other value the second. With more, 00, 01, 02 and so on choose one
    /// each, and every other value the first.
    pub fn positions(count: usize) -> How {
        let values = (0..count.min(256)).map(|position| (position as u8, position as u8, position));
        match count {
            2 => How::Positions { values: vec![(0, 0, 0)], default: 1 },
            _ => How::Positions { values: values.collect(), default: 0 },
        }
    }

    /// What a cell does.
    pub fn at(&self, cell: u8) -> Moved {
        match self {
            How::Range { min, max, curve, inverse } => {
                let cell = if *inverse { KNOB_TOP - cell } else { cell };
                Moved::Knob(min + (max - min) * curve.shape(cell as f32 / KNOB_TOP as f32))
            }
            How::Positions { values, default } => {
                let holds = |stretch: &&(u8, u8, usize)| (stretch.0..=stretch.1).contains(&cell);
                Moved::Position(values.iter().find(holds).map_or(*default, |stretch| stretch.2))
            }
        }
    }

    /// The cell values that choose a position, as stretches in order. Nothing for a range.
    pub fn values_of(&self, position: usize) -> Vec<(u8, u8)> {
        let How::Positions { values, .. } = self else { return Vec::new() };
        let mut of: Vec<(u8, u8)> = values.iter().filter(|s| s.2 == position).map(|s| (s.0, s.1)).collect();
        of.sort();
        of
    }

    /// Gives a position these cell values, and no others. A value that another position
    /// had leaves it. Returns how many values left other positions.
    pub fn set_values(&mut self, position: usize, stretches: &[(u8, u8)]) -> usize {
        let How::Positions { values, .. } = self else { return 0 };
        let mut of = [None; 256];
        for &(first, last, at) in values.iter().rev() {
            (first..=last).filter(|_| at != position).for_each(|value| of[value as usize] = Some(at));
        }
        let mut taken = 0;
        for value in stretches.iter().flat_map(|&(first, last)| first..=last) {
            taken += of[value as usize].is_some() as usize;
            of[value as usize] = Some(position);
        }
        values.clear();
        for (value, at) in of.iter().enumerate().filter_map(|(value, at)| Some((value as u8, (*at)?))) {
            match values.last_mut() {
                Some(last) if last.2 == at && last.1 as usize + 1 == value as usize => last.1 = value,
                _ => values.push((value, value, at)),
            }
        }
        taken
    }
}

/// The volume of a cell that is as loud as a note can be.
pub const FULL_VOLUME: u8 = 0xFF;

/// The volume of a cell for a velocity of MIDI, which goes from 0 to 127.
pub fn volume_of(velocity: u8) -> u8 {
    ((velocity.min(127) as u32 * FULL_VOLUME as u32 + 63) / 127) as u8
}

impl Pattern {
    /// How many columns of values it has after its tracks: its letter columns, in the order
    /// of the alphabet, and then its parameter columns.
    pub fn value_columns(&self) -> usize {
        self.letters.len() + self.columns.len()
    }

    /// The letter of a column of values, counted from the first after the tracks. None for
    /// a parameter column.
    pub fn letter_at(&self, column: usize) -> Option<char> {
        self.letters.keys().nth(column).copied()
    }

    /// The cells of a column of values, counted from the first after the tracks.
    pub fn value_cells(&self, column: usize) -> Option<&BTreeMap<u32, u8>> {
        let of_letter = self.letters.values().nth(column);
        of_letter.or_else(|| Some(&self.columns.get(column.checked_sub(self.letters.len())?)?.cells))
    }

    pub fn value_cells_mut(&mut self, column: usize) -> Option<&mut BTreeMap<u32, u8>> {
        let letters = self.letters.len();
        match column < letters {
            true => self.letters.values_mut().nth(column),
            false => Some(&mut self.columns.get_mut(column - letters)?.cells),
        }
    }

    /// A variation with only the cells it has overwritten, and of each only the parts.
    pub fn overwrites(&self) -> Pattern {
        let own = |track: &Arc<Track>| {
            let cells = track.cells.iter().filter(|(_, cell)| cell.over != 0);
            Arc::new(Track {
                cells: cells.map(|(row, cell)| (*row, Cell::default().with_overwrites(*cell))).collect(),
                player: track.player,
            })
        };
        Pattern { tracks: self.tracks.iter().map(own).collect(), ..self.clone() }
    }

    /// This variation as it follows an original: it has the settings of the original, and
    /// its cells but for the parts this variation has overwritten.
    pub fn following(&self, original: &Pattern) -> Pattern {
        let followed = |(t, track): (usize, &Arc<Track>)| {
            let mut cells = track.cells.clone();
            let own = self.tracks.get(t).into_iter().flat_map(|own| &own.cells).filter(|(_, own)| own.over != 0);
            for (row, own) in own {
                let cell = cells.get(row).copied().unwrap_or_default().with_overwrites(*own);
                cells.insert(*row, cell);
            }
            Arc::new(Track { cells, player: track.player })
        };
        let tracks = original.tracks.iter().enumerate().map(followed).collect();
        Pattern { id: self.id, base: self.base, number: self.number, tracks, ..original.clone() }
    }

    /// The pattern with every cell its own: no part of one is marked as an overwrite, and
    /// a note that was left out is not there.
    pub fn made_real(&self) -> Pattern {
        let real = |track: &Arc<Track>| {
            let cells = track.cells.iter().map(|(row, cell)| (*row, Cell { over: 0, ..*cell }));
            Arc::new(Track { cells: cells.filter(|(_, cell)| !cell.is_empty()).collect(), player: track.player })
        };
        Pattern { base: None, number: 0, tracks: self.tracks.iter().map(real).collect(), ..self.clone() }
    }

    /// How long the pattern lasts.
    pub fn length(&self) -> Tick {
        self.row_start(self.rows)
    }

    /// Where a row starts in straight time, counted from the start of the pattern.
    pub fn row_start(&self, row: u32) -> Tick {
        let (own, song) = self.fit.unwrap_or((1, 1));
        let rows_in_the_beats_of_the_song = self.rows_per_beat.max(1) as Tick * own.max(1) as Tick;
        row as Tick * TICKS_PER_BEAT * song.max(1) as Tick / rows_in_the_beats_of_the_song
    }

    /// The row that is playing at a time counted from the start of the pattern.
    pub fn row_at(&self, tick: Tick) -> u32 {
        let (own, song) = self.fit.unwrap_or((1, 1));
        let rows = tick * self.rows_per_beat.max(1) as Tick * own.max(1) as Tick;
        rows.div_euclid(TICKS_PER_BEAT * song.max(1) as Tick) as u32
    }

    /// Fits the pattern to the song another way. The lines drawn in it last as much longer or
    /// shorter as the pattern does.
    pub fn set_fit(&mut self, fit: Option<(u32, u32)>) {
        let old = self.length().max(1) as i128;
        self.fit = fit;
        let new = self.length() as i128;
        for (tick, _) in self.lines.iter_mut().flat_map(|line| &mut line.points) {
            *tick = ((*tick as i128 * new + old / 2) / old) as Tick;
        }
    }

    /// How long a beat of the pattern lasts in the song.
    pub fn beat(&self) -> Tick {
        let (own, song) = self.fit.unwrap_or((1, 1));
        TICKS_PER_BEAT * song.max(1) as Tick / own.max(1) as Tick
    }

    /// How long a bar of the pattern lasts in the song, by the time signature of the pattern.
    pub fn bar(&self) -> Tick {
        let (beats, unit) = self.time_signature;
        self.beat() * beats as Tick * 4 / unit.max(1) as Tick
    }

    /// When what is at `share` 256ths of the way through a row is played, counted from the
    /// start of the pattern. The second row of each pair starts late by the swing, which is
    /// a share of the pair. `swing` is the swing of the song, for a pattern with none of its own.
    pub fn row_tick(&self, row: u32, share: u32, swing: u8) -> Tick {
        let start = |row: u32| self.row_start(row);
        let swing = self.swing.unwrap_or(swing).min(MOST_SWING) as Tick;
        let swung = if row % 2 == 1 { (start(row + 1) - start(row - 1)) * swing / 100 } else { 0 };
        start(row) + swung + (start(row + 1) - start(row)) * share as Tick / 256
    }

    /// When the note of a cell starts, counted from the start of the pattern: on its row,
    /// late by the swing, by its delay column and by its delay command, which add up.
    pub fn note_tick(&self, row: u32, cell: &Cell, swing: u8) -> Tick {
        let command = cell.effects().find(|effect| effect.command == DELAY).map_or(0, |effect| effect.value);
        self.row_tick(row, cell.delay.unwrap_or(0) as u32 + command as u32, swing)
    }

    /// Every note as it is written, in the order they start. A note starts on its row, later
    /// by its delay column and its delay command, and lasts until the next note, note off or
    /// cut of its track, which can be late in the same way, or the end of the pattern. One
    /// with no volume is at full volume.
    pub fn notes(&self) -> Vec<NoteSpan> {
        let mut notes = Vec::new();
        for (track, cells) in self.tracks.iter().enumerate() {
            let mut sounding: Option<NoteSpan> = None;
            let ends = |note: NoteSpan, at: f32| NoteSpan { length: at - note.start, ..note };
            for (&row, cell) in cells.cells.range(..self.rows).filter(|(_, cell)| cell.note != Note::None) {
                let command = cell.effects().find(|effect| effect.command == DELAY).map_or(0, |effect| effect.value);
                let at = row as f32 + (cell.delay.unwrap_or(0) as f32 + command as f32) / 256.0;
                notes.extend(sounding.take().map(|note| ends(note, at)));
                if let Note::On(step) = cell.note {
                    let volume = cell.volume.unwrap_or(FULL_VOLUME);
                    sounding = Some(NoteSpan { track, start: at, length: 0.0, step, volume });
                }
            }
            notes.extend(sounding.map(|note| ends(note, self.rows as f32)));
        }
        notes.sort_by(|a, b| a.start.total_cmp(&b.start));
        notes
    }

    /// This pattern with another number of rows to the beat: as long in beats as it was, to
    /// the next whole row, with each cell on the row nearest to its time. Also how many cells
    /// that moves off their time, and how many it loses because another cell has the row
    /// they would go to.
    pub fn with_rows_per_beat(&self, rows_per_beat: u32) -> (Pattern, usize, usize) {
        let (old, new) = (self.rows_per_beat.max(1) as u64, rows_per_beat.max(1) as u64);
        let (mut moved, mut lost) = (0, 0);
        fn rescaled<T: Copy>(
            of: &BTreeMap<u32, T>,
            old: u64,
            new: u64,
            counts: (&mut usize, &mut usize),
        ) -> BTreeMap<u32, T> {
            // The cells that stay in time have their rows first.
            let in_time = |row: &u32| (*row as u64 * new).is_multiple_of(old);
            let mut cells: BTreeMap<u32, T> = of
                .iter()
                .filter(|(row, _)| in_time(row))
                .map(|(row, cell)| ((*row as u64 * new / old) as u32, *cell))
                .collect();
            for (row, cell) in of.iter().filter(|(row, _)| !in_time(row)) {
                let nearest = ((*row as u64 * new + old / 2) / old) as u32;
                match cells.contains_key(&nearest) {
                    true => *counts.1 += 1,
                    false => {
                        cells.insert(nearest, *cell);
                        *counts.0 += 1;
                    }
                }
            }
            cells
        }
        let mut cells = |track: &Arc<Track>| rescaled(&track.cells, old, new, (&mut moved, &mut lost));
        let tracks =
            self.tracks.iter().map(|track| Arc::new(Track { cells: cells(track), player: track.player })).collect();
        let column = |column: &ParamColumn| ParamColumn {
            cells: rescaled(&column.cells, old, new, (&mut moved, &mut lost)),
            ..column.clone()
        };
        let columns = self.columns.iter().map(column).collect();
        let mut letter = |(letter, cells): (&char, &BTreeMap<u32, u8>)| {
            (*letter, rescaled(cells, old, new, (&mut moved, &mut lost)))
        };
        let letters = self.letters.iter().map(&mut letter).collect();
        let rows = ((self.rows as u64 * new).div_ceil(old) as u32).max(1);
        let rows_per_beat = rows_per_beat.max(1);
        (Pattern { rows, rows_per_beat, tracks, letters, columns, ..self.clone() }, moved, lost)
    }
}

/// The row in the song of a module, or of a group that has patterns of its own, or of a view
/// of the controller editor: `module` is then the id of the view, and the blocks play the
/// moves recorded on it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Lane {
    pub id: Id,
    pub module: Id,
    /// In the order they play. No two overlap.
    pub blocks: Vec<Block>,
    /// What is drawn inside the blocks of this lane, if it is not what the project draws.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display: Option<BlockDisplay>,
}

/// A stretch of the song in which a module plays a pattern, over and over if the block is
/// longer than the pattern.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Block {
    pub id: Id,
    pub pattern: Id,
    pub start: Tick,
    pub length: Tick,
    /// How far into the pattern the block begins.
    #[serde(default)]
    pub offset: Tick,
    /// The variations of its pattern that the block plays in turn, one each time round,
    /// by their numbers: 1 is the original. The list ends at the first 0 and then starts
    /// again. With none, the block plays its pattern every time.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub order: [u8; MOST_IN_ORDER],
    /// With a number, the pattern starts again from its top at every so many bars of the
    /// song, counted from the bar that the block starts in. With 0 it goes round at its
    /// own length, wherever the bars of the song are.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub restart: u8,
}

/// The most that either number of the fit of a pattern can be.
pub const MOST_FIT: u32 = 64;

/// The most variations a block can be told to play in turn.
pub const MOST_IN_ORDER: usize = 8;

impl Block {
    pub fn end(&self) -> Tick {
        self.start + self.length
    }

    /// The numbers of the variations the block plays in turn. Empty if it has no order.
    pub fn order(&self) -> &[u8] {
        &self.order[..self.order.iter().position(|number| *number == 0).unwrap_or(MOST_IN_ORDER)]
    }
}

/// One voice of a pattern. Only the rows that hold something are stored.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Track {
    pub cells: BTreeMap<u32, Cell>,
    /// The one module that plays it, of those that play the part the pattern is in. With
    /// none, all of them do.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<Id>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Cell {
    #[serde(default, skip_serializing_if = "Note::is_none")]
    pub note: Note,
    /// 0 to `FULL_VOLUME`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub volume: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effect: Option<Effect>,
    /// The effects in the effect columns after the first, for a row with several effects.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub more: [Option<Effect>; MORE_EFFECTS],
    /// Where the note is between left and right: 0x00 is the left, 0x40 the middle and
    /// 0x80 the right.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pan: Option<u8>,
    /// The note comes this many 256ths of a row late.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delay: Option<u8>,
    /// The note is this many cents above its pitch, or below: -99 to 99.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tune: Option<i8>,
    /// The note is pinned: it is never changed by the chords that its pattern follows.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pin: bool,
    /// What the cell holds plays only this often: 0 to 99 times in a hundred.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chance: Option<u8>,
    /// What the cell holds plays only on some of the times its pattern comes round.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub condition: Option<Condition>,
    /// In a variation: the parts of the cell that the variation has overwritten, as bits
    /// of `over`. The other parts are those of the original, which are not saved with the
    /// variation. The note with nothing in it is a note of the original that is left out.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub over: u8,
}

/// The parts of a cell that a variation can overwrite, as bits of `Cell::over`.
pub mod over {
    /// The note, and whether it is pinned.
    pub const NOTE: u8 = 1;
    pub const VOLUME: u8 = 2;
    /// The effects, in all the effect columns.
    pub const EFFECT: u8 = 4;
    pub const PAN: u8 = 8;
    pub const DELAY: u8 = 16;
    pub const TUNE: u8 = 32;
    pub const CHANCE: u8 = 64;
    pub const CONDITION: u8 = 128;
}

/// When a cell plays, counted in the times its pattern comes round.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Condition {
    /// Only the first time round.
    First,
    /// The `turn`th of every `of` times round: 2 of 2 is every second time.
    Every { turn: u8, of: u8 },
    /// Only while the fill button is held.
    Fill,
}

impl Condition {
    /// As a pattern shows it: "1ST", "3:4", "FIL".
    pub fn name(self) -> String {
        match self {
            Condition::First => "1ST".into(),
            Condition::Every { turn, of } => format!("{turn}:{of}"),
            Condition::Fill => "FIL".into(),
        }
    }

    /// Whether the cell plays the `round`th time its pattern comes round, counted from 0.
    pub fn plays(self, round: i64, fill: bool) -> bool {
        match self {
            Condition::First => round == 0,
            Condition::Every { turn, of } => round.rem_euclid(of.max(1) as i64) == turn as i64 - 1,
            Condition::Fill => fill,
        }
    }
}

impl Cell {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// The effects of the cell, in the order of their columns.
    pub fn effects(&self) -> impl Iterator<Item = Effect> {
        std::iter::once(self.effect).chain(self.more).flatten()
    }

    /// The effect in one of the effect columns, counted from 0.
    pub fn effect_at(&self, column: usize) -> Option<Effect> {
        std::iter::once(self.effect).chain(self.more).nth(column).flatten()
    }

    /// The same, to change it.
    pub fn effect_in(&mut self, column: usize) -> &mut Option<Effect> {
        match column.checked_sub(1) {
            Some(more) => &mut self.more[more],
            None => &mut self.effect,
        }
    }

    /// How many effect columns the cell has something in, counted up to the last of them.
    pub fn effect_columns(&self) -> usize {
        match self.more.iter().rposition(Option::is_some) {
            Some(last) => last + 2,
            None => self.effect.is_some() as usize,
        }
    }

    /// This cell of an original as a variation has it: the parts that `own` has
    /// overwritten are those of `own`, and the rest are these. A note that is left out
    /// takes the rest of the cell with it.
    pub fn with_overwrites(self, own: Cell) -> Cell {
        let has = |part: u8| own.over & part != 0;
        let rest = if has(over::NOTE) && own.note == Note::None { Cell::default() } else { self };
        Cell {
            note: if has(over::NOTE) { own.note } else { rest.note },
            pin: if has(over::NOTE) { own.pin } else { rest.pin },
            volume: if has(over::VOLUME) { own.volume } else { rest.volume },
            effect: if has(over::EFFECT) { own.effect } else { rest.effect },
            more: if has(over::EFFECT) { own.more } else { rest.more },
            pan: if has(over::PAN) { own.pan } else { rest.pan },
            delay: if has(over::DELAY) { own.delay } else { rest.delay },
            tune: if has(over::TUNE) { own.tune } else { rest.tune },
            chance: if has(over::CHANCE) { own.chance } else { rest.chance },
            condition: if has(over::CONDITION) { own.condition } else { rest.condition },
            over: own.over,
        }
    }

    /// This cell as a variation is to have it, where its original has `original`: each
    /// part that is not the original's is marked as an overwrite.
    pub fn overwriting(self, original: Cell) -> Cell {
        let parts = [
            ((self.note, self.pin) != (original.note, original.pin), over::NOTE),
            (self.volume != original.volume, over::VOLUME),
            ((self.effect, self.more) != (original.effect, original.more), over::EFFECT),
            (self.pan != original.pan, over::PAN),
            (self.delay != original.delay, over::DELAY),
            (self.tune != original.tune, over::TUNE),
            (self.chance != original.chance, over::CHANCE),
            (self.condition != original.condition, over::CONDITION),
        ];
        let over = parts.iter().filter(|(differs, _)| *differs).map(|(_, part)| part).sum();
        original.with_overwrites(Cell { over, ..self })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Note {
    #[default]
    None,
    On(Step),
    /// The note is let go, and dies away as the module decides.
    Off,
    /// The note stops at once.
    Cut,
}

impl Note {
    fn is_none(&self) -> bool {
        *self == Note::None
    }
}

/// How many effect columns a track can have after its first.
pub const MORE_EFFECTS: usize = 3;

/// An effect command: a letter and a value from 0 to 255.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Effect {
    pub command: char,
    pub value: u8,
}

/// The effects that the program acts on itself. What each is, is in the module interface.
pub use noot_module_api::effect::{CUT, DELAY, PAN, RETRIGGER};

/// The one way a document changes. Each kind has an opposite that is also an `Op`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Op {
    /// Puts a whole document in place of this one: going back to a snapshot.
    SetDocument(Box<Document>),
    SetProject {
        name: String,
        tempo: f64,
    },
    SetSamplesBeside(bool),
    SetSwing(u8),
    SetBlockDisplay(BlockDisplay),
    SetLoop(Option<(Tick, Tick)>),
    SetSignature(u32, u32),
    SetMarkers(Vec<Marker>),
    SetChanges(Vec<Change>),
    SetKey(Option<Key>),
    SetChords(Vec<SongChord>),
    SetKeyChanges(Vec<KeyChange>),
    SetProgressions(Vec<Progression>),
    SetLauncher(Launcher),
    SetKeyboard(Vec<KeyZone>),
    SetGroups(Vec<Group>),
    /// Puts a module in place of the one with the same id, or into the list at `at`.
    PutModule {
        module: Arc<Module>,
        at: usize,
    },
    RemoveModule(Id),
    PutLink {
        link: Arc<Link>,
        at: usize,
    },
    RemoveLink(Id),
    PutPattern {
        pattern: Arc<Pattern>,
        at: usize,
    },
    RemovePattern(Id),
    PutLane {
        lane: Arc<Lane>,
        at: usize,
    },
    RemoveLane(Id),
    SetTagged(Vec<ParamRef>),
    SetSaid(BTreeMap<String, String>),
    SetLetters(BTreeMap<char, Letter>),
    SetKnobsToTracks(bool),
    SetBench(Vec<BenchSample>),
    SetMidi(Vec<MidiLink>),
    /// Puts a view of the controller editor in place of the one with the same id, or into
    /// the list at `at`.
    PutDesk {
        desk: Arc<Desk>,
        at: usize,
    },
    RemoveDesk(Id),
    /// Sets rows of one track. An empty cell clears its row.
    SetCells {
        pattern: Id,
        track: usize,
        cells: Vec<(u32, Cell)>,
    },
    /// Puts an automation track in place of the one with the same id, or into the list at `at`.
    PutAutomation {
        track: Arc<Automation>,
        at: usize,
    },
    RemoveAutomation(Id),
}

trait Item {
    const WHAT: &'static str;
    fn id(&self) -> Id;
}

impl Item for Module {
    const WHAT: &'static str = "module";
    fn id(&self) -> Id {
        self.id
    }
}

impl Item for Link {
    const WHAT: &'static str = "link";
    fn id(&self) -> Id {
        self.id
    }
}

impl Item for Pattern {
    const WHAT: &'static str = "pattern";
    fn id(&self) -> Id {
        self.id
    }
}

impl Item for Lane {
    const WHAT: &'static str = "lane";
    fn id(&self) -> Id {
        self.id
    }
}

impl Item for Desk {
    const WHAT: &'static str = "view";
    fn id(&self) -> Id {
        self.id
    }
}

impl Item for Automation {
    const WHAT: &'static str = "automation track";
    fn id(&self) -> Id {
        self.id
    }
}

/// Replaces the item with the same id, or inserts at `at`. Returns what was there before.
fn put<T: Item>(list: &mut Vec<Arc<T>>, item: Arc<T>, at: usize) -> Option<Arc<T>> {
    match list.iter_mut().find(|old| old.id() == item.id()) {
        Some(old) => Some(std::mem::replace(old, item)),
        None => {
            list.insert(at.min(list.len()), item);
            None
        }
    }
}

fn remove<T: Item>(list: &mut Vec<Arc<T>>, id: Id) -> Result<(Arc<T>, usize), String> {
    let at = list.iter().position(|item| item.id() == id).ok_or(format!("there is no {} {id}", T::WHAT))?;
    Ok((list.remove(at), at))
}

impl Document {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.into(),
            tempo: 120.0,
            modules: Vec::new(),
            links: Vec::new(),
            patterns: Vec::new(),
            lanes: Vec::new(),
            loop_region: None,
            time_signature: (4, 4),
            markers: Vec::new(),
            changes: Vec::new(),
            samples_beside: false,
            swing: 0,
            block_display: BlockDisplay::Name,
            tagged: Vec::new(),
            midi: Vec::new(),
            desks: Vec::new(),
            key: None,
            chords: Vec::new(),
            key_changes: Vec::new(),
            progressions: Vec::new(),
            groups: Vec::new(),
            launcher: Launcher::default(),
            automation: Vec::new(),
            keyboard: Vec::new(),
            said: BTreeMap::new(),
            letters: BTreeMap::new(),
            knobs_to_tracks: false,
            bench: Vec::new(),
            next_id: 1,
        }
    }

    pub fn group(&self, id: Id) -> Option<&Group> {
        self.groups.iter().find(|group| group.id == id)
    }

    /// The output of a group: the one module in it that is linked to what is outside.
    pub fn out_of(&self, group: Id) -> Option<Id> {
        self.modules.iter().find(|m| m.kind == GROUP_OUT && m.group == Some(group)).map(|m| m.id)
    }

    /// True if a group holds a module besides its output, or another group.
    pub fn holds_more_than_its_out(&self, group: Id) -> bool {
        self.modules.iter().any(|m| m.group == Some(group) && m.kind != GROUP_OUT)
            || self.groups.iter().any(|inner| inner.parent == Some(group))
    }

    /// The group that a module is the output of.
    pub fn group_with_out(&self, id: Id) -> Option<Id> {
        self.module(id).filter(|module| module.kind == GROUP_OUT).and_then(|module| module.group)
    }

    /// The group that a module feeds nothing outside of: the one it is in. The output of a
    /// group stands for its group, so for it this is the group around that one.
    pub fn closed_in(&self, id: Id) -> Option<Id> {
        match self.group_with_out(id) {
            Some(group) => self.group(group).and_then(|group| group.parent),
            None => self.module(id).and_then(|module| module.group),
        }
    }

    /// Why one module may not be linked to another, if it may not: what is in a group feeds
    /// only what is in the group with it, and the output of the group. What comes into a
    /// group is free, but for its output: that takes only what is in the group.
    pub fn link_refused(&self, kind: LinkKind, from: Id, to: Id) -> Option<String> {
        let group = |id: Id| self.group(id).map_or(String::new(), |group| group.name.clone());
        let name = |id: Id| match self.group_with_out(id) {
            Some(of) => format!("The output of {}", group(of)),
            None => self.module(id).map_or(String::new(), |module| module.name.clone()),
        };
        if let Some(of) = self.group_with_out(to) {
            let fits = kind == LinkKind::Audio && from != to && self.closed_in(from) == Some(of);
            return (!fits).then(|| format!("Only the sound of what is in {} goes to its output", group(of)));
        }
        if let Some(of) = self.group_with_out(from).filter(|of| self.groups_of(to).contains(of)) {
            return Some(format!("The output of {} goes to what is outside the group", group(of)));
        }
        let inside = self.closed_in(from).filter(|inside| !self.groups_of(to).contains(inside))?;
        Some(match kind {
            LinkKind::Audio => format!(
                "{} is in {}: link it to the output of the group, and the output to {}",
                name(from),
                group(inside),
                name(to)
            ),
            _ => format!("{} is in {}: it plays and moves only what is in the group", name(from), group(inside)),
        })
    }

    /// The groups a group is inside, from the innermost out, after the group itself.
    pub fn groups_from(&self, group: Option<Id>) -> Vec<Id> {
        let (mut around, mut next) = (Vec::new(), group);
        while let Some(group) = next.and_then(|id| self.group(id)).filter(|_| around.len() < self.groups.len()) {
            around.push(group.id);
            next = group.parent;
        }
        around
    }

    /// The groups a module is in, from the innermost out. For a group they start with the
    /// group itself: its own patterns and its lane are in it.
    pub fn groups_of(&self, id: Id) -> Vec<Id> {
        self.groups_from(self.module(id).map_or(Some(id), |module| module.group))
    }

    /// The groups that a sound leaves on its way from one module to another, from the
    /// innermost out. With no `to` it goes to the sound card.
    pub fn groups_left(&self, from: Id, to: Option<Id>) -> Vec<&Group> {
        let stays = to.map_or(Vec::new(), |to| self.groups_of(to));
        let left = self.groups_of(from).into_iter().filter(|id| !stays.contains(id));
        left.filter_map(|id| self.group(id)).collect()
    }

    /// The modules that are soloed, by themselves or with a group they are in.
    pub fn soloed(&self) -> impl Iterator<Item = Id> {
        let with_group = |m: &Module| self.groups_of(m.id).iter().any(|id| self.group(*id).is_some_and(|g| g.solo));
        self.modules.iter().filter(move |m| m.solo || with_group(m)).map(|m| m.id)
    }

    /// The modules inside a group, and inside the groups inside it. The outputs of the groups
    /// are not counted: they are part of the groups, not something that was put into them.
    pub fn members(&self, group: Id) -> impl Iterator<Item = &Arc<Module>> {
        self.inside(group).filter(|module| module.kind != GROUP_OUT)
    }

    /// As `members`, with the outputs of the groups.
    pub fn inside(&self, group: Id) -> impl Iterator<Item = &Arc<Module>> {
        self.modules.iter().filter(move |module| self.groups_from(module.group).contains(&group))
    }

    /// The group whose lane the blocks of a module, or of a group, are on in the song editor:
    /// the outermost group around it that is not split out.
    pub fn lane_group(&self, id: Id) -> Option<Id> {
        let one_lane = |id: &Id| self.group(*id).is_some_and(|group| !group.split);
        self.groups_of(id).into_iter().rev().find(one_lane)
    }

    /// Puts right what the rest of the program takes for granted, in a document from a file
    /// that was damaged or changed by hand: a time signature that is none becomes 4/4.
    pub fn mend(&mut self) {
        let mend = |(beats, unit): (u32, u32)| {
            if (1..=32).contains(&beats) && [1, 2, 4, 8, 16, 32].contains(&unit) { (beats, unit) } else { (4, 4) }
        };
        self.time_signature = mend(self.time_signature);
        for change in &mut self.changes {
            if let ChangeTo::Signature(beats, unit) = change.to {
                let (beats, unit) = mend((beats, unit));
                change.to = ChangeTo::Signature(beats, unit);
            }
        }
    }

    /// The module or the group whose patterns play a module: the module itself, unless it
    /// plays the part of another. None for a module that plays no part. A group, and a view
    /// of the controller editor, has its own.
    pub fn part_of(&self, id: Id) -> Option<Id> {
        let Some(mut at) = self.module(id) else { return Some(id) };
        // A ring is refused when it is made. If there is one, it is given up after a round.
        for _ in &self.modules {
            match at.plays {
                Plays::Own => break,
                Plays::Nothing => return None,
                Plays::Part(next) => match self.module(next) {
                    Some(module) => at = module,
                    None if self.group(next).is_some() => return Some(next),
                    None => break,
                },
            }
        }
        Some(at.id)
    }

    /// True for a group with a part of its own: it has patterns, or a module plays its part.
    pub fn has_part(&self, group: Id) -> bool {
        self.players(group).next().is_some() || self.first_pattern(group).is_some()
    }

    /// The modules that play the part of a module or of a group, in the order of the project.
    pub fn players(&self, part: Id) -> impl Iterator<Item = &Arc<Module>> {
        self.modules.iter().filter(move |module| self.part_of(module.id) == Some(part))
    }

    /// The pattern that a module or a group loops while the song plays in pattern mode.
    pub fn looped(&self, part: Id) -> Option<Id> {
        self.module(part).map_or_else(|| self.group(part).and_then(|group| group.pattern), |module| module.pattern)
    }

    /// The first pattern of the part of a module or of a group.
    pub fn first_pattern(&self, part: Id) -> Option<Id> {
        self.patterns.iter().find(|pattern| pattern.module == part).map(|pattern| pattern.id)
    }

    pub fn desk(&self, id: Id) -> Option<&Arc<Desk>> {
        self.desks.iter().find(|desk| desk.id == id)
    }

    /// The owners of the patterns that have a column of a letter, the highest first: those
    /// that the order of the letter names, in that order, and then the others in the order
    /// of their first pattern.
    pub fn owners_of(&self, letter: char) -> Vec<Id> {
        let mut have: Vec<Id> = Vec::new();
        for pattern in self.patterns.iter().filter(|pattern| pattern.letters.contains_key(&letter)) {
            if !have.contains(&pattern.module) {
                have.push(pattern.module);
            }
        }
        let named = self.letters.get(&letter).map_or(&[][..], |letter| &letter.order);
        let place = |owner: &Id| named.iter().position(|id| id == owner).unwrap_or(usize::MAX);
        have.sort_by_key(place);
        have
    }

    /// The letters that move a setting, in the order of the alphabet.
    pub fn letters_of(&self, target: ParamRef) -> impl Iterator<Item = char> + '_ {
        let moves = move |letter: &Letter| letter.moves.iter().any(|assignment| assignment.target == target);
        self.letters.iter().filter(move |(_, letter)| moves(letter)).map(|(name, _)| *name)
    }

    /// The automation track of a setting, if it has one.
    pub fn automation_of(&self, module: Id, param: usize) -> Option<&Arc<Automation>> {
        self.automation.iter().find(|track| (track.module, track.line.param) == (module, param))
    }

    /// The view a controller is on, and the controller.
    pub fn controller(&self, id: Id) -> Option<(&Arc<Desk>, &Controller)> {
        self.desks.iter().find_map(|desk| Some((desk, desk.controllers.iter().find(|c| c.id == id)?)))
    }

    pub fn module(&self, id: Id) -> Option<&Arc<Module>> {
        self.modules.iter().find(|m| m.id == id)
    }

    pub fn link(&self, id: Id) -> Option<&Arc<Link>> {
        self.links.iter().find(|l| l.id == id)
    }

    /// What is drawn inside the blocks of a module's lane: the lane's own choice, or else
    /// the project's.
    pub fn display_of(&self, module: Id) -> BlockDisplay {
        let own = self.lanes.iter().find(|lane| lane.module == module).and_then(|lane| lane.display);
        own.unwrap_or(self.block_display)
    }

    pub fn pattern(&self, id: Id) -> Option<&Arc<Pattern>> {
        self.patterns.iter().find(|p| p.id == id)
    }

    /// The variations of an original.
    pub fn variations(&self, original: Id) -> impl Iterator<Item = &Arc<Pattern>> {
        self.patterns.iter().filter(move |p| p.base == Some(original))
    }

    /// The name a pattern is shown by. A pattern with variations is "Verse #1" and they
    /// are "Verse #2", "Verse #3": a number stays with its variation.
    pub fn pattern_name(&self, pattern: &Pattern) -> String {
        match pattern.base {
            Some(_) => format!("{} #{}", pattern.name, pattern.number),
            None if self.variations(pattern.id).next().is_some() => format!("{} #1", pattern.name),
            None => pattern.name.clone(),
        }
    }

    /// The pattern a block plays the `turn`th time round of its pattern, counted from 0:
    /// its own, or the one whose turn it is in the order of the block. A number that no
    /// variation has is the original.
    pub fn pattern_in_turn(&self, block: &Block, turn: usize) -> Id {
        let order = block.order();
        let Some(pattern) = self.pattern(block.pattern).filter(|_| !order.is_empty()) else { return block.pattern };
        let original = pattern.base.unwrap_or(pattern.id);
        let number = order[turn % order.len()] as u32;
        self.variations(original).find(|v| v.number == number).map_or(original, |v| v.id)
    }

    /// The stretches of a block in which its pattern goes round without being started
    /// again: the whole block, or, for a block that starts its pattern again on bars of the
    /// song, one stretch from each of those bars. Each is (where it starts, where it ends,
    /// its origin). The pattern goes round from the origin. The times round are counted
    /// from the origin too, and count every time the pattern has started in the block.
    pub fn runs(&self, block: &Block) -> Vec<(Tick, Tick, Tick)> {
        let length = self.pattern(block.pattern).map_or(0, |pattern| pattern.length());
        let (mut start, mut origin) = (block.start, block.start - block.offset);
        if block.restart == 0 || length <= 0 {
            return vec![(start, block.end(), origin)];
        }
        let mut runs = Vec::new();
        while start < block.end() {
            let mut next = start;
            for _ in 0..block.restart {
                let bar = self.bar_at(next);
                next = bar.start + bar.length;
            }
            let end = next.min(block.end());
            runs.push((start, end, origin));
            // The next stretch begins a new time round.
            let rounds = (end - origin + length - 1).div_euclid(length);
            (start, origin) = (end, end - rounds * length);
        }
        runs
    }

    /// After how many bars of the song the pattern of a block is at its top on a bar line
    /// again, for a pattern that drifts against the bars: one that is not a whole number of
    /// bars long, and does not fit a whole number of times into a bar. The bars are those
    /// of the time signature where the block starts.
    pub fn lines_up(&self, block: &Block) -> Option<u32> {
        let length = self.pattern(block.pattern).map_or(0, |pattern| pattern.length());
        let bar = bar_ticks(self.bar_at(block.start).time_signature);
        if block.restart != 0 || length <= 0 || bar <= 0 || length % bar == 0 || bar % length == 0 {
            return None;
        }
        let (mut a, mut b) = (length, bar);
        while b != 0 {
            (a, b) = (b, a % b);
        }
        Some((length / a) as u32)
    }

    /// The lane a block is on, and the block.
    pub fn block(&self, id: Id) -> Option<(&Arc<Lane>, &Block)> {
        self.lanes.iter().find_map(|lane| Some((lane, lane.blocks.iter().find(|b| b.id == id)?)))
    }

    /// Where the last block of the song ends.
    pub fn song_end(&self) -> Tick {
        self.lanes.iter().flat_map(|lane| &lane.blocks).map(Block::end).max().unwrap_or(0)
    }

    /// The tempo the song has at a place in it.
    pub fn tempo_at(&self, tick: Tick) -> f64 {
        let tempo = |change: &Change| match change.to {
            ChangeTo::Tempo(tempo) if change.tick <= tick => Some(tempo),
            _ => None,
        };
        self.changes.iter().rev().find_map(tempo).unwrap_or(self.tempo)
    }

    /// The chord of the chord track that plays at a place in the song, if one does.
    pub fn chord_at(&self, tick: Tick) -> Option<&SongChord> {
        self.chords.iter().find(|chord| chord.start <= tick && tick < chord.end())
    }

    /// The chord that plays at a place in the song, and the key in force there: C major in
    /// a song with no key.
    pub fn harmony_at(&self, tick: Tick) -> Option<(Chord, Key)> {
        self.chord_at(tick).map(|chord| (chord.chord, self.key_at(tick).unwrap_or(Key::C_MAJOR)))
    }

    /// The stretches of the song that have a chord, in order: where each starts and ends,
    /// its chord and the key in force. A chord that a change of key falls in is two.
    pub fn harmony(&self) -> Vec<(Tick, Tick, (Chord, Key))> {
        let mut stretches = Vec::new();
        for chord in &self.chords {
            let changes = self.key_changes.iter().map(|change| change.tick);
            let mut start = chord.start;
            for end in changes.filter(|at| chord.start < *at && *at < chord.end()).chain([chord.end()]) {
                let key = self.key_at(start).unwrap_or(Key::C_MAJOR);
                stretches.push((start, end, (chord.chord, key)));
                start = end;
            }
        }
        stretches
    }

    /// The key in force at a place in the song, if the song has a key.
    pub fn key_at(&self, tick: Tick) -> Option<Key> {
        let changed = self.key_changes.iter().rev().find(|change| change.tick <= tick);
        changed.map(|change| change.key).or(self.key)
    }

    /// Where the chords stop that a change of key at `tick` can take with it: at the next
    /// change of key or the end of the section, whichever comes first.
    pub fn key_reach(&self, tick: Tick) -> Tick {
        let next_key = self.key_changes.iter().map(|change| change.tick).find(|at| *at > tick);
        let next_section = self.markers.iter().map(|marker| marker.tick).find(|at| *at > tick);
        next_key.unwrap_or(Tick::MAX).min(next_section.unwrap_or(Tick::MAX))
    }

    /// The bar of the song that a place falls in. A new time signature starts a new bar.
    pub fn bar_at(&self, tick: Tick) -> Bar {
        let signatures = self.changes.iter().filter_map(|change| match change.to {
            ChangeTo::Signature(beats, unit) => Some((change.tick, (beats, unit))),
            ChangeTo::Tempo(_) => None,
        });
        let (mut number, mut from, mut time_signature) = (0, 0, self.time_signature);
        for (next, signature) in signatures.take_while(|(next, _)| *next <= tick) {
            // A bar that the new time signature cuts short still counts as one.
            number += ((next - from + bar_ticks(time_signature) - 1) / bar_ticks(time_signature)) as u32;
            (from, time_signature) = (next, signature);
        }
        let until = self.changes.iter().find(|c| c.tick > tick && !c.to.is_tempo()).map_or(Tick::MAX, |c| c.tick);
        let bar = bar_ticks(time_signature);
        let bars_in = (tick - from).div_euclid(bar);
        let start = from + bars_in * bar;
        Bar { number: number + bars_in as u32, start, length: bar.min(until - start), time_signature }
    }

    /// Makes the change and returns the `Op` that undoes it. On an error nothing has changed.
    pub fn apply(&mut self, op: Op) -> Result<Op, String> {
        Ok(match op {
            Op::SetDocument(mut document) => {
                // An id is never used twice, whichever way the project went since and
                // whichever way the history is walked: a step that is done again brings back
                // the ids it gave out.
                document.next_id = document.next_id.max(self.next_id);
                Op::SetDocument(Box::new(std::mem::replace(self, *document)))
            }
            Op::SetProject { name, tempo } => Op::SetProject {
                name: std::mem::replace(&mut self.name, name),
                tempo: std::mem::replace(&mut self.tempo, tempo),
            },
            Op::SetSamplesBeside(beside) => Op::SetSamplesBeside(std::mem::replace(&mut self.samples_beside, beside)),
            Op::SetSwing(swing) => Op::SetSwing(std::mem::replace(&mut self.swing, swing)),
            Op::SetBlockDisplay(display) => Op::SetBlockDisplay(std::mem::replace(&mut self.block_display, display)),
            Op::SetLoop(region) => Op::SetLoop(std::mem::replace(&mut self.loop_region, region)),
            Op::SetSignature(beats, unit) => {
                let (beats, unit) = std::mem::replace(&mut self.time_signature, (beats, unit));
                Op::SetSignature(beats, unit)
            }
            Op::SetMarkers(markers) => Op::SetMarkers(std::mem::replace(&mut self.markers, markers)),
            Op::SetChanges(changes) => Op::SetChanges(std::mem::replace(&mut self.changes, changes)),
            Op::SetKey(key) => Op::SetKey(std::mem::replace(&mut self.key, key)),
            Op::SetChords(chords) => Op::SetChords(std::mem::replace(&mut self.chords, chords)),
            Op::SetKeyChanges(changes) => Op::SetKeyChanges(std::mem::replace(&mut self.key_changes, changes)),
            Op::SetProgressions(all) => Op::SetProgressions(std::mem::replace(&mut self.progressions, all)),
            Op::SetKeyboard(zones) => Op::SetKeyboard(std::mem::replace(&mut self.keyboard, zones)),
            Op::SetLauncher(launcher) => Op::SetLauncher(std::mem::replace(&mut self.launcher, launcher)),
            Op::SetGroups(groups) => Op::SetGroups(std::mem::replace(&mut self.groups, groups)),
            Op::PutModule { module, at } => {
                let id = module.id;
                match put(&mut self.modules, module, at) {
                    Some(old) => Op::PutModule { module: old, at },
                    None => Op::RemoveModule(id),
                }
            }
            Op::RemoveModule(id) => {
                let (module, at) = remove(&mut self.modules, id)?;
                Op::PutModule { module, at }
            }
            Op::PutLink { link, at } => {
                let id = link.id;
                match put(&mut self.links, link, at) {
                    Some(old) => Op::PutLink { link: old, at },
                    None => Op::RemoveLink(id),
                }
            }
            Op::RemoveLink(id) => {
                let (link, at) = remove(&mut self.links, id)?;
                Op::PutLink { link, at }
            }
            Op::PutPattern { pattern, at } => {
                let id = pattern.id;
                match put(&mut self.patterns, pattern, at) {
                    Some(old) => Op::PutPattern { pattern: old, at },
                    None => Op::RemovePattern(id),
                }
            }
            Op::RemovePattern(id) => {
                let (pattern, at) = remove(&mut self.patterns, id)?;
                Op::PutPattern { pattern, at }
            }
            Op::PutLane { lane, at } => {
                let id = lane.id;
                match put(&mut self.lanes, lane, at) {
                    Some(old) => Op::PutLane { lane: old, at },
                    None => Op::RemoveLane(id),
                }
            }
            Op::RemoveLane(id) => {
                let (lane, at) = remove(&mut self.lanes, id)?;
                Op::PutLane { lane, at }
            }
            Op::SetTagged(tagged) => Op::SetTagged(std::mem::replace(&mut self.tagged, tagged)),
            Op::SetSaid(said) => Op::SetSaid(std::mem::replace(&mut self.said, said)),
            Op::SetLetters(letters) => Op::SetLetters(std::mem::replace(&mut self.letters, letters)),
            Op::SetKnobsToTracks(on) => Op::SetKnobsToTracks(std::mem::replace(&mut self.knobs_to_tracks, on)),
            Op::SetBench(bench) => Op::SetBench(std::mem::replace(&mut self.bench, bench)),
            Op::SetMidi(midi) => Op::SetMidi(std::mem::replace(&mut self.midi, midi)),
            Op::PutDesk { desk, at } => {
                let id = desk.id;
                match put(&mut self.desks, desk, at) {
                    Some(old) => Op::PutDesk { desk: old, at },
                    None => Op::RemoveDesk(id),
                }
            }
            Op::RemoveDesk(id) => {
                let (desk, at) = remove(&mut self.desks, id)?;
                Op::PutDesk { desk, at }
            }
            Op::SetCells { pattern: id, track: index, cells } => {
                let pattern =
                    self.patterns.iter_mut().find(|p| p.id == id).ok_or(format!("there is no pattern {id}"))?;
                if index >= pattern.tracks.len() {
                    return Err(format!("pattern {id} has no track {index}"));
                }
                let track = Arc::make_mut(&mut Arc::make_mut(pattern).tracks[index]);
                let mut before = Vec::with_capacity(cells.len());
                for (row, cell) in cells {
                    let old = if cell.is_empty() { track.cells.remove(&row) } else { track.cells.insert(row, cell) };
                    before.push((row, old.unwrap_or_default()));
                }
                // Undone last to first, so that a row set twice ends as it began.
                before.reverse();
                Op::SetCells { pattern: id, track: index, cells: before }
            }
            Op::PutAutomation { track, at } => {
                let id = track.id;
                match put(&mut self.automation, track, at) {
                    Some(old) => Op::PutAutomation { track: old, at },
                    None => Op::RemoveAutomation(id),
                }
            }
            Op::RemoveAutomation(id) => {
                let (track, at) = remove(&mut self.automation, id)?;
                Op::PutAutomation { track, at }
            }
        })
    }
}
