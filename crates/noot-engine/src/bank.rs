//! Voice banks: the pieces of a bank that the lines of a module need are read from the disk
//! and made ready for the module that sings them (`part::BANK`).
//!
//! This is not real-time code. It runs where the engine takes a project, on the thread that
//! edits it. A piece is read the first time a line needs it, and kept for as long as the
//! program runs.
#![allow(clippy::disallowed_methods, clippy::disallowed_macros, clippy::disallowed_types)]

use noot_core::Sample;
use noot_dsp::found;
use noot_module_api::{RawPieces, piece};
use noot_storage::utau::Bank;
use noot_sung::bank::Names;
use std::collections::{BTreeSet, HashMap};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

/// How much of the recording around a piece is kept with it, and how much silence there is
/// between two pieces in what the module is handed, in seconds. The silence is longer than
/// any turn of a wave, so that no turn is taken to go from one piece to the next.
const AROUND: f64 = 0.03;
const BETWEEN: f64 = 0.05;
/// How loud each piece is made: the loudest 20 ms of it are brought to this level. The
/// recordings of one bank can differ ten times in level, and so can two banks. A piece with
/// nothing in it that a note is held on (consonants, a breath) is made a quarter as loud:
/// that is what it is next to the vowels in banks that were recorded evenly. At this level
/// UtaNoot is about as loud as VocalNoot is with the same volume.
const LEVEL: f32 = 0.2;
const QUIET_LEVEL: f32 = 0.05;
const LOUDEST_OVER: f64 = 0.02;
/// No piece is made more than this many times louder. A recording that is nearly silent is
/// mostly noise.
const LOUDER_AT_MOST: f32 = 8.0;

/// A piece of a bank, as it is in memory.
struct Read {
    /// Its sound, with a little of what is around it in the recording.
    sound: Vec<f32>,
    rate: f64,
    /// Where its parts are in that sound, in frames: its start, its end, where its held part
    /// starts, the frame that lands on the note, and how much of its start is faded in.
    frames: [usize; 5],
    /// The turns of its wave.
    marks: Vec<f64>,
    /// The pitch of its held part, as the number of a note. 0 where none was found.
    pitch: f32,
}

/// A bank that is open.
pub struct Open {
    pub bank: Bank,
    pub names: Names,
    read: Mutex<HashMap<usize, Option<Arc<Read>>>>,
    /// The recording that was read last. A bank can have many pieces in one recording.
    last: Mutex<Option<(String, Recording)>>,
}

/// The sound of a recording of a bank, and its rate.
type Recording = Arc<(Vec<f32>, f64)>;

type Opened = (String, Option<SystemTime>, Result<Arc<Open>, String>);
/// The banks that have been opened, each with when its file or folder was last changed.
static OPENED: Mutex<Vec<Opened>> = Mutex::new(Vec::new());

/// Opens a bank: a folder or a zip file. A bank that was opened before is not read again
/// unless it has changed.
pub fn open(path: &str) -> Result<Arc<Open>, String> {
    let changed = std::fs::metadata(path).and_then(|data| data.modified()).ok();
    let mut opened = OPENED.lock().unwrap();
    if let Some((.., bank)) = opened.iter().find(|(of, at, _)| of == path && *at == changed) {
        return bank.clone();
    }
    let bank = Bank::open(Path::new(path)).map(|bank| {
        let named: Vec<(&str, usize)> = bank.groups.iter().map(|group| (group.name.as_str(), group.voice)).collect();
        let names = Names::new(&named);
        Arc::new(Open { bank, names, read: Default::default(), last: Default::default() })
    });
    opened.retain(|(of, ..)| of != path);
    opened.push((path.to_owned(), changed, bank.clone()));
    bank
}

impl Open {
    /// The sound of a recording of the bank.
    fn sound(&self, file: &str) -> Option<Recording> {
        let mut last = self.last.lock().unwrap();
        if let Some((_, sound)) = last.as_ref().filter(|(of, _)| of == file) {
            return Some(sound.clone());
        }
        let sound = Arc::new(self.bank.sound(file).ok()?);
        *last = Some((file.to_owned(), sound.clone()));
        Some(sound)
    }

    /// A piece of the bank. `None` for one whose recording cannot be read. `quiet` is for a
    /// piece that is known to have nothing in it that a note is held on.
    fn piece(&self, number: usize, quiet: bool) -> Option<Arc<Read>> {
        if let Some(read) = self.read.lock().unwrap().get(&number) {
            return read.clone();
        }
        let read = self.bank.pieces.get(number).and_then(|piece| {
            let whole = self.sound(&piece.file)?;
            let (whole, rate) = (&whole.0, whole.1);
            let at = piece.frames(rate, whole.len());
            let around = (AROUND * rate) as usize;
            let (from, to) = (at.start.saturating_sub(around), (at.end + around).min(whole.len()));
            let mut sound = whole[from..to].to_vec();
            let found = found::find(&sound, rate);
            let rms = |part: &[f32]| (part.iter().map(|x| x * x).sum::<f32>() / part.len() as f32).sqrt();
            let loudest = whole[at.start..at.end].chunks((LOUDEST_OVER * rate) as usize).map(rms).fold(0.0, f32::max);
            // A piece in which no turn of a wave was found has nothing that is sung at a pitch.
            let level = if quiet || found.marks.is_empty() { QUIET_LEVEL } else { LEVEL };
            let gain = (level / loudest.max(f32::MIN_POSITIVE)).min(LOUDER_AT_MOST);
            sound.iter_mut().for_each(|x| *x *= gain);
            // The pitch that is in the middle of those of its held part.
            let hop = |frame: usize| ((frame - from) as f64 / found.hop) as usize;
            let held = hop(at.held_from).min(found.pitch.len())..hop(at.end).min(found.pitch.len());
            let mut pitches: Vec<f32> = found.pitch[held].iter().copied().filter(|pitch| *pitch > 0.0).collect();
            pitches.sort_by(f32::total_cmp);
            let pitch = pitches.get(pitches.len() / 2).copied().unwrap_or(0.0);
            let frames = [at.start, at.end, at.held_from, at.on_the_note, at.start + at.fade].map(|frame| frame - from);
            Some(Arc::new(Read { sound, rate, frames, marks: found.marks, pitch }))
        });
        self.read.lock().unwrap().insert(number, read.clone());
        read
    }

    /// The notes that each of the pieces of one thing is sung for. The map of the bank says
    /// so, or else each is sung for the notes that are nearest to the pitch it was sung at.
    fn sung_for(&self, pieces: &[(usize, Arc<Read>)]) -> Vec<(u8, u8)> {
        let mapped: Vec<Option<(u8, u8)>> = pieces.iter().map(|(number, _)| self.bank.sung_for[*number]).collect();
        if pieces.len() == 1 {
            return vec![(0, 127)];
        }
        if mapped.iter().all(Option::is_some) {
            return mapped.into_iter().flatten().collect();
        }
        if pieces.iter().any(|(_, read)| read.pitch <= 0.0) {
            // Nothing says which is for which note: the first is sung for all of them.
            return (0..pieces.len()).map(|n| if n == 0 { (0, 127) } else { (127, 0) }).collect();
        }
        let mut order: Vec<usize> = (0..pieces.len()).collect();
        order.sort_by(|a, b| pieces[*a].1.pitch.total_cmp(&pieces[*b].1.pitch));
        let between = |a: usize, b: usize| ((pieces[a].1.pitch + pieces[b].1.pitch) / 2.0).clamp(0.0, 126.0) as u8;
        let mut sung_for = vec![(0, 127); pieces.len()];
        for pair in order.windows(2) {
            let top = between(pair[0], pair[1]);
            (sung_for[pair[0]].1, sung_for[pair[1]].0) = (top, top + 1);
        }
        sung_for
    }

    /// What a module is handed that sings these things of the bank: the numbers of groups of
    /// its pieces (`Bank::groups`).
    pub fn made(self: &Arc<Self>, groups: &BTreeSet<u32>) -> Made {
        let mut made = Made {
            of: self.clone(),
            groups: groups.clone(),
            sample: Arc::new(Sample { channels: 1, rate: 44_100.0, bits: 16, data: Vec::new(), state: Vec::new() }),
            numbers: Vec::new(),
            marks: Vec::new(),
            first: HashMap::new(),
            breath: piece::NONE,
        };
        let mut data: Vec<f32> = Vec::new();
        let mut rate = None;
        let mut add = |made: &mut Made, pieces: &[usize], quiet: bool| {
            let read: Vec<(usize, Arc<Read>)> =
                pieces.iter().filter_map(|n| Some((*n, self.piece(*n, quiet)?))).collect();
            // The module is handed one sample at one rate: a recording at another is left out.
            let read: Vec<_> =
                read.into_iter().filter(|(_, read)| *rate.get_or_insert(read.rate) == read.rate).collect();
            let first = made.numbers.len() / piece::FIELDS;
            for (n, ((_, piece), (low, high))) in read.iter().zip(self.sung_for(&read)).enumerate() {
                let from = data.len();
                let [start, end, held_from, on_the_note, faded] = piece.frames.map(|frame| (from + frame) as f64);
                let mut numbers = [0.0; piece::FIELDS];
                (numbers[piece::START], numbers[piece::END]) = (start, end);
                (numbers[piece::HELD_FROM], numbers[piece::ON_THE_NOTE]) = (held_from, on_the_note);
                numbers[piece::FADE] = faded - start;
                (numbers[piece::KEY_LOW], numbers[piece::KEY_HIGH]) = (low as f64, high as f64);
                numbers[piece::MORE] = (read.len() - 1 - n) as f64;
                made.numbers.extend(numbers);
                made.marks.extend(piece.marks.iter().map(|mark| from as f64 + mark));
                data.extend(&piece.sound);
                data.extend(std::iter::repeat_n(0.0, (BETWEEN * piece.rate) as usize));
            }
            (!read.is_empty()).then_some(first as u32)
        };
        for group in groups {
            let pieces = self.bank.groups.get(*group as usize).map_or(&[][..], |group| &group.pieces);
            if let Some(first) = add(&mut made, pieces, self.names.has_no_vowel(*group)) {
                made.first.insert(*group, first);
            }
        }
        if let Some(first) = self.bank.breath.and_then(|breath| add(&mut made, &[breath], true)) {
            made.breath = first;
        }
        made.sample =
            Arc::new(Sample { channels: 1, rate: rate.unwrap_or(44_100.0), bits: 16, data, state: Vec::new() });
        made
    }
}

/// What a module that sings with a bank is handed: the sound of the pieces that its lines
/// need, one after another, and what is known of each.
pub struct Made {
    pub of: Arc<Open>,
    /// The things of the bank it was made for.
    pub groups: BTreeSet<u32>,
    pub sample: Arc<Sample>,
    numbers: Vec<f64>,
    marks: Vec<f64>,
    /// For each thing of the bank, the number that the module knows the first of its pieces by.
    first: HashMap<u32, u32>,
    breath: u32,
}

impl Made {
    /// The number that the module knows a thing of the bank by. One that could not be read
    /// has the number of no piece.
    pub fn number(&self, group: u32) -> f64 {
        self.first.get(&group).map_or(piece::NONE, |first| *first) as f64
    }

    pub(crate) fn raw(&self) -> RawPieces {
        RawPieces {
            numbers: self.numbers.as_ptr(),
            count: (self.numbers.len() / piece::FIELDS) as u32,
            marks: self.marks.as_ptr(),
            n_marks: self.marks.len() as u32,
            breath: self.breath,
        }
    }
}
