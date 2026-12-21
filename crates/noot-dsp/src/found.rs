//! Finds the notes in a recording of one voice, or of one instrument that plays one note at a
//! time: where each starts and ends, its pitch, and how the pitch moves inside it.
//!
//! This is not real-time code. It is run when a recording is loaded.
#![allow(clippy::disallowed_methods, clippy::disallowed_macros)]

/// The pitch is looked for this many times a second.
pub const HOPS: f64 = 200.0;
const LOWEST: f64 = 45.0;
const HIGHEST: f64 = 1200.0;
/// The pitch is looked for in a rougher copy of the sound first, at about this rate.
const ROUGH_RATE: f64 = 12_000.0;
/// How many pitches are weighed against each other at each place.
const CHOICES: usize = 6;
/// How alike two turns of the wave have to be, from 0 to 1, for the sound to have a pitch.
const PITCHED: f32 = 0.5;
/// A sound that is this much quieter than the loudest has no pitch.
const QUIET: f32 = 0.01;
/// What a jump of an octave, and a start or an end of the pitch, count against a line.
const JUMP: f32 = 0.7;
const TURN: f32 = 0.28;
/// How long a note is at least, in hops.
pub const SHORTEST: usize = 10;

/// What was found in a recording, before it is split into notes.
#[derive(Debug, Default, PartialEq)]
pub struct Found {
    /// How many frames of the recording there are to a hop.
    pub hop: f64,
    /// The pitch at each hop, as the number of a note: 69 is 440 Hz. 0 where there is none.
    pub pitch: Vec<f32>,
    /// How loud each hop is, in dB.
    pub loud: Vec<f32>,
    /// Where each turn of the wave is, in frames, wherever there is a pitch.
    pub marks: Vec<f64>,
}

/// A note of a recording. `start` and `end` are in hops.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Note {
    pub start: usize,
    pub end: usize,
    /// The middle of the pitches it was sung at.
    pub pitch: f32,
}

/// The notes of a recording, and how the pitch moves inside them.
#[derive(Debug, Default, PartialEq)]
pub struct Notes {
    pub notes: Vec<Note>,
    /// For each hop, how far the pitch is from that of the note because the voice drifts, and
    /// because it slides in from the note before or out to the next. What is left is vibrato.
    pub drift: Vec<f32>,
    pub slide: Vec<f32>,
}

pub fn note_of(hz: f64) -> f32 {
    (69.0 + 12.0 * (hz / 440.0).log2()) as f32
}

pub fn hz_of(note: f32) -> f64 {
    440.0 * 2f64.powf((note as f64 - 69.0) / 12.0)
}

/// The sum of the products. In eight runs side by side, which the machine does at once.
fn dot(a: &[f32], b: &[f32]) -> f32 {
    let (a, b) = (a.as_chunks::<8>(), b.as_chunks::<8>());
    let mut sums = [0.0; 8];
    for (a, b) in a.0.iter().zip(b.0) {
        for n in 0..8 {
            sums[n] += a[n] * b[n];
        }
    }
    sums.iter().sum::<f32>() + a.1.iter().zip(b.1).map(|(a, b)| a * b).sum::<f32>()
}

/// Where the top of a hill is, from three points on it: how far from the middle one.
fn top([before, at, after]: [f32; 3]) -> f32 {
    let bend = before - 2.0 * at + after;
    if bend < 0.0 { (0.5 * (before - after) / bend).clamp(-0.5, 0.5) } else { 0.0 }
}

/// A sound with the sum of its squares up to each frame, so that any part is soon measured.
struct Heard {
    sound: Vec<f32>,
    squares: Vec<f64>,
}

impl Heard {
    fn new(sound: Vec<f32>) -> Self {
        let mut sum = 0.0;
        let add = |x: &f32| {
            sum += (x * x) as f64;
            sum
        };
        let squares = std::iter::once(0.0).chain(sound.iter().map(add)).collect();
        Self { sound, squares }
    }

    fn power(&self, from: usize, length: usize) -> f32 {
        (self.squares[from + length] - self.squares[from]) as f32
    }

    /// How alike the sound is to itself `lag` frames later, around a place, from -1 to 1.
    /// `floor` is the power of a frame that is as good as silent.
    fn alike(&self, middle: f64, lag: usize, window: usize, floor: f32) -> f32 {
        let from = middle - (window + lag) as f64 / 2.0;
        if from < 0.0 || from as usize + lag + window > self.sound.len() {
            return 0.0;
        }
        let (a, b) = (from as usize, from as usize + lag);
        let both = dot(&self.sound[a..a + window], &self.sound[b..b + window]);
        let quiet = floor * window as f32;
        both / ((self.power(a, window) + quiet) * (self.power(b, window) + quiet)).sqrt().max(1e-12)
    }
}

/// Listens through a recording.
pub fn find(sound: &[f32], rate: f64) -> Found {
    let hop = rate / HOPS;
    let hops = (sound.len() as f64 / hop) as usize;
    let whole = Heard::new(sound.to_vec());
    let loudness = |at: usize| {
        let from = ((at as f64 - 0.5) * hop).max(0.0) as usize;
        let length = ((2.0 * hop) as usize).min(sound.len() - from);
        whole.power(from, length) / length.max(1) as f32
    };
    let power: Vec<f32> = (0..hops).map(loudness).collect();
    let loudest = power.iter().fold(0f32, |most, power| most.max(*power));
    let floor = loudest * QUIET * QUIET;

    let less = (rate / ROUGH_RATE).round().max(1.0) as usize;
    let rough = Heard::new(sound.chunks(less).map(|part| part.iter().sum::<f32>() / less as f32).collect());
    let rough_rate = rate / less as f64;
    let choices: Vec<Vec<(f32, f32)>> = (0..hops)
        .map(|at| match power[at] > floor {
            true => lags(&rough, (at as f64 + 0.5) * hop / less as f64, rough_rate, floor),
            false => Vec::new(),
        })
        .collect();
    let pitch: Vec<f32> = best_line(&choices)
        .into_iter()
        .enumerate()
        .map(|(at, lag)| {
            lag.map_or(0.0, |lag| refined(&whole, (at as f64 + 0.5) * hop, lag as f64 * less as f64, rate))
        })
        .collect();
    let pitch = without_the_short(pitch);
    let marks = marks(&whole, &pitch, hop, rate);
    let loud = power.iter().map(|power| 10.0 * (power + 1e-12).log10()).collect();
    Found { hop, pitch, loud, marks }
}

/// A pitch that lasts for less than the shortest note is chance, and so is a gap of a moment
/// in one.
fn without_the_short(mut pitch: Vec<f32>) -> Vec<f32> {
    const GAP: usize = 4;
    let mut at = 0;
    while at < pitch.len() {
        let pitched = pitch[at] > 0.0;
        let same = pitch[at..].iter().take_while(|x| (**x > 0.0) == pitched).count();
        let end = at + same;
        if !pitched && same <= GAP && at > 0 && end < pitch.len() && (pitch[end] - pitch[at - 1]).abs() < 2.0 {
            let (from, by) = (pitch[at - 1], (pitch[end] - pitch[at - 1]) / (same + 1) as f32);
            (at..end).for_each(|n| pitch[n] = from + by * (n + 1 - at) as f32);
        }
        at = end;
    }
    let mut at = 0;
    while at < pitch.len() {
        let same = pitch[at..].iter().take_while(|x| (**x > 0.0) == (pitch[at] > 0.0)).count();
        if same < SHORTEST {
            pitch[at..at + same].fill(0.0);
        }
        at += same;
    }
    pitch
}

/// The lags at which the sound is most like itself, with how much each is worth.
fn lags(rough: &Heard, middle: f64, rate: f64, floor: f32) -> Vec<(f32, f32)> {
    let (shortest, longest) = ((rate / HIGHEST) as usize, (rate / LOWEST) as usize);
    // Long enough to hold a whole turn of the wave, and at least 12 ms of it.
    let window = |lag: usize| lag.max((rate * 0.012) as usize);
    let like: Vec<f32> = (shortest - 1..=longest + 1).map(|lag| rough.alike(middle, lag, window(lag), floor)).collect();
    let mut found: Vec<(f32, f32)> = like
        .windows(3)
        .enumerate()
        .filter(|(_, like)| like[1] > 0.3 && like[1] >= like[0] && like[1] > like[2])
        .map(|(n, like)| {
            let by = top([like[0], like[1], like[2]]);
            let lag = (n + shortest) as f32 + by;
            // The sound is as much like itself two turns later: the shorter is the right one.
            (lag, like[1] - 0.25 * (like[0] - like[2]) * by - 0.02 * (lag / shortest as f32).log2())
        })
        .collect();
    found.sort_by(|a, b| b.1.total_cmp(&a.1));
    found.truncate(CHOICES);
    found
}

/// The line through the choices at each hop that is worth most, where a jump costs something.
/// None where it is better to say that there is no pitch.
fn best_line(choices: &[Vec<(f32, f32)>]) -> Vec<Option<f32>> {
    let with_none = |at: &[(f32, f32)]| -> Vec<(Option<f32>, f32)> {
        std::iter::once((None, PITCHED)).chain(at.iter().map(|(lag, worth)| (Some(*lag), *worth))).collect()
    };
    let cost = |from: Option<f32>, to: Option<f32>| match (from, to) {
        (Some(from), Some(to)) => JUMP * (from / to).log2().abs(),
        (None, None) => 0.0,
        _ => TURN,
    };
    let all: Vec<_> = choices.iter().map(|at| with_none(at)).collect();
    let mut worth: Vec<f32> = all.first().map_or(Vec::new(), |first| first.iter().map(|(_, worth)| *worth).collect());
    let mut back: Vec<Vec<usize>> = Vec::with_capacity(all.len());
    for pair in all.windows(2) {
        let (from, to) = (&pair[0], &pair[1]);
        let best = |lag: Option<f32>| {
            let each = from.iter().zip(&worth).map(|((from, _), worth)| worth - cost(*from, lag));
            each.enumerate().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap()
        };
        let (ways, sums) = to.iter().map(|(lag, own)| (best(*lag), own)).map(|((n, sum), own)| (n, sum + own)).unzip();
        worth = sums;
        back.push(ways);
    }
    let Some(mut at) = (0..worth.len()).max_by(|a, b| worth[*a].total_cmp(&worth[*b])) else { return Vec::new() };
    let mut line = vec![None; all.len()];
    for hop in (0..all.len()).rev() {
        line[hop] = all[hop][at].0;
        if hop > 0 {
            at = back[hop - 1][at];
        }
    }
    line
}

/// The pitch to a hundredth of a semitone, from the sound itself, near a lag that is known.
fn refined(whole: &Heard, middle: f64, lag: f64, rate: f64) -> f32 {
    let near = (0.04 * lag).max(3.0) as usize;
    let first = (lag.round() as usize).saturating_sub(near).max(2);
    let window = (2.0 * lag) as usize;
    let like: Vec<f32> = (first - 1..=first + 2 * near + 1).map(|lag| whole.alike(middle, lag, window, 0.0)).collect();
    let best = (1..like.len() - 1).max_by(|a, b| like[*a].total_cmp(&like[*b])).unwrap();
    let lag = match like[best] > 0.0 {
        true => (first - 1 + best) as f64 + top([like[best - 1], like[best], like[best + 1]]) as f64,
        false => lag,
    };
    note_of(rate / lag)
}

/// A mark on each turn of the wave, all at the same place in the turn: where it is loudest.
fn marks(whole: &Heard, pitch: &[f32], hop: f64, rate: f64) -> Vec<f64> {
    let sound = &whole.sound;
    let period = |at: f64| {
        let here = pitch.get((at / hop) as usize).copied().unwrap_or(0.0);
        (here > 0.0).then(|| rate / hz_of(here))
    };
    let mut marks: Vec<f64> = Vec::new();
    let mut start = 0;
    while let Some(first) = (start..pitch.len()).find(|n| pitch[*n] > 0.0) {
        let end = (first..pitch.len()).find(|n| pitch[*n] == 0.0).unwrap_or(pitch.len());
        start = end;
        let (from, to) = (first as f64 * hop, (end as f64 * hop).min(sound.len() as f64));
        // The loudest turn of the stretch is the clearest, and the marks go out from it.
        let loudest = (from as usize..to as usize).max_by(|a, b| sound[*a].abs().total_cmp(&sound[*b].abs()));
        let Some(loudest) = loudest.map(|at| at as f64) else { continue };
        let walk = |way: f64| {
            let mut found = Vec::new();
            let mut at = loudest;
            while let Some(turn) = period(at) {
                let next = next_mark(sound, at, way * turn, turn);
                if !(from..to).contains(&next) {
                    break;
                }
                found.push(next);
                at = next;
            }
            found
        };
        let mut before = walk(-1.0);
        before.reverse();
        marks.append(&mut before);
        marks.push(loudest);
        marks.append(&mut walk(1.0));
    }
    marks
}

/// The mark a turn on from this one, or back: where the sound is most like it is here.
fn next_mark(sound: &[f32], at: f64, by: f64, turn: f64) -> f64 {
    let (half, reach) = ((turn / 2.0) as i64, (0.15 * turn).max(1.0) as i64);
    let (here, middle) = (at.round() as i64, (at + by).round() as i64);
    let piece = |at: i64| {
        let from = at - half;
        (from >= 0 && from + 2 * half <= sound.len() as i64).then(|| &sound[from as usize..(from + 2 * half) as usize])
    };
    let Some(like) = piece(here) else { return at + by };
    let score = |off: i64| {
        piece(middle + off).map_or(-1.0, |there| {
            let alike = dot(like, there) / (dot(like, like) * dot(there, there)).sqrt().max(1e-12);
            alike - 0.1 * (off as f32 / reach as f32).powi(2)
        })
    };
    let best = (-reach..=reach).map(|off| (score(off), off)).max_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
    if best.0 <= 0.0 {
        return at + by;
    }
    let by = top([score(best.1 - 1), best.0, score(best.1 + 1)]);
    (middle + best.1) as f64 + by as f64 + (at - here as f64)
}

/// What was done by hand to the notes that were found, at a hop of the recording.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cut {
    /// The note that is sung there is cut in two.
    InTwo(usize),
    /// The two notes that meet there are one.
    Join(usize),
}

impl Found {
    /// Splits the recording into notes. `split` is how readily a long sound is split, from 0
    /// to 1.
    pub fn notes(&self, split: f32) -> Notes {
        self.notes_cut(split, &[])
    }

    /// As `notes`, and then these notes are cut in two or joined, one after the other.
    pub fn notes_cut(&self, split: f32, cuts: &[Cut]) -> Notes {
        let mut notes = Vec::new();
        let mut start = 0;
        while let Some(first) = (start..self.pitch.len()).find(|n| self.pitch[*n] > 0.0) {
            let end = (first..self.pitch.len()).find(|n| self.pitch[*n] == 0.0).unwrap_or(self.pitch.len());
            start = end;
            if end - first >= SHORTEST {
                let mut from = first;
                for to in self.splits(first, end, split) {
                    notes.push(Note { start: from, end: to, pitch: middle(&self.pitch[from..to]) });
                    from = to;
                }
            }
        }
        for cut in cuts {
            match *cut {
                Cut::InTwo(at) => {
                    let long = |note: &Note| note.start + SHORTEST <= at && at + SHORTEST <= note.end;
                    let Some(n) = notes.iter().position(long) else { continue };
                    let (start, end) = (notes[n].start, notes[n].end);
                    let half =
                        |from: usize, to: usize| Note { start: from, end: to, pitch: middle(&self.pitch[from..to]) };
                    notes.splice(n..=n, [half(start, at), half(at, end)]);
                }
                // The notes may have been split a little differently since.
                Cut::Join(at) => {
                    let here = |pair: &[Note]| pair[0].end == pair[1].start && pair[0].end.abs_diff(at) <= SHORTEST;
                    let Some(n) = notes.windows(2).position(here) else { continue };
                    let (start, end) = (notes[n].start, notes[n + 1].end);
                    notes.splice(n..=n + 1, [Note { start, end, pitch: middle(&self.pitch[start..end]) }]);
                }
            }
        }
        self.moves(notes)
    }

    /// Where each of the notes in a stretch with a pitch ends.
    ///
    /// Of all the ways to split it, this is the one whose notes are nearest to the pitch, where
    /// each note more counts as much against it as `split` says.
    fn splits(&self, first: usize, end: usize, split: f32) -> Vec<usize> {
        const LONGEST: usize = 2000;
        let each = 4.0 * 4f32.powf(1.0 - 2.0 * split) as f64;
        // Evened out over most of a turn of vibrato, which is not a run of short notes.
        let pitch = evened(&self.pitch[first..end], 12);
        let sums = |by: fn(f64) -> f64| {
            let mut sum = 0.0;
            let add = |x: &f32| {
                sum += by(*x as f64);
                sum
            };
            std::iter::once(0.0).chain(pitch.iter().map(add)).collect::<Vec<f64>>()
        };
        let (ones, squares) = (sums(|x| x), sums(|x| x * x));
        let off = |from: usize, to: usize| {
            let (sum, length) = (ones[to] - ones[from], (to - from) as f64);
            squares[to] - squares[from] - sum * sum / length
        };
        let length = pitch.len();
        // The least cost of the stretch up to each hop, and where the last note in it starts.
        let mut least = vec![(f64::INFINITY, 0); length + 1];
        least[0] = (0.0, 0);
        for to in SHORTEST..=length {
            let from = to.saturating_sub(LONGEST)..=to - SHORTEST;
            let costs = from.map(|from| (least[from].0 + off(from, to) + each, from));
            least[to] = costs.min_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
        }
        let mut ends = vec![length];
        while least[ends[ends.len() - 1]].1 > 0 {
            ends.push(least[ends[ends.len() - 1]].1);
        }
        ends.reverse();
        self.without_the_slides(first, &mut ends, 0.5 * 2f32.powf(1.0 - 2.0 * split));
        // The same note sung twice: the voice dips between the two.
        let dip = 6.0 * 2f32.powf(1.0 - 2.0 * split);
        let loud = &self.loud[first..end];
        for at in SHORTEST..length.saturating_sub(SHORTEST) {
            let around = |range: std::ops::Range<usize>| loud[range].iter().fold(f32::MIN, |most, x| most.max(*x));
            let lowest = loud[at - 4..=at + 4].iter().all(|x| *x >= loud[at]);
            let deep = around(at.saturating_sub(24)..at).min(around(at + 1..(at + 25).min(length))) - loud[at] > dip;
            if lowest && deep && ends.iter().chain([&0]).all(|end| end.abs_diff(at) >= SHORTEST) {
                ends.push(at);
            }
        }
        ends.sort();
        ends.iter().map(|end| first + end).collect()
    }

    /// Joins what is too short and moves too much to be a note with the notes beside it, and
    /// what is short and as `near` as that to a note beside it.
    fn without_the_slides(&self, first: usize, ends: &mut Vec<usize>, near: f32) {
        let mut n = 0;
        while ends.len() > 1 && n < ends.len() {
            let from = if n == 0 { 0 } else { ends[n - 1] };
            let pitch = &self.pitch[first + from..first + ends[n]];
            let centre = |n: usize| middle(&self.pitch[first + if n == 0 { 0 } else { ends[n - 1] }..first + ends[n]]);
            let mut sorted = pitch.to_vec();
            sorted.sort_by(f32::total_cmp);
            let moves = sorted[sorted.len() * 9 / 10] - sorted[sorted.len() / 10];
            let beside = [n.checked_sub(1), (n + 1 < ends.len()).then_some(n + 1)].into_iter().flatten();
            let off = beside.map(|m| (centre(m) - centre(n)).abs()).fold(f32::MAX, f32::min);
            if pitch.len() >= 30 || (moves < 0.8 && (off > near || pitch.len() >= 20)) {
                n += 1;
                continue;
            }
            match (n > 0, n + 1 < ends.len()) {
                // It is shared out where the pitch is half way.
                (true, true) => {
                    let (before, after) = (centre(n - 1), centre(n + 1));
                    let past = |x: &f32| (x - before).abs() > (x - after).abs();
                    ends[n - 1] = from + pitch.iter().position(past).unwrap_or(pitch.len());
                    ends.remove(n);
                }
                (true, false) => _ = ends.remove(n - 1),
                _ => _ = ends.remove(n),
            }
            n = n.saturating_sub(1);
        }
    }

    /// How the pitch moves inside each note.
    fn moves(&self, notes: Vec<Note>) -> Notes {
        let (mut drift, mut slide) = (vec![0.0; self.pitch.len()], vec![0.0; self.pitch.len()]);
        for note in &notes {
            let off: Vec<f32> = self.pitch[note.start..note.end].iter().map(|pitch| pitch - note.pitch).collect();
            // A slide lasts until the voice first gets to the note, and for a third of the
            // note at most.
            let most = off.len() / 3;
            let there = |off: &&f32| off.abs() < 0.3;
            let reaches = |mut off: std::slice::Iter<f32>| match off.next() {
                Some(first) => off.position(|x| there(&x) || x.signum() != first.signum()).map_or(0, |n| n + 1),
                None => 0,
            };
            let into = if off.first().filter(there).is_some() { 0 } else { reaches(off.iter()).min(most) };
            let backwards: Vec<f32> = off.iter().rev().copied().collect();
            let out = if off.last().filter(there).is_some() { 0 } else { reaches(backwards.iter()).min(most) };
            let held = into..off.len() - out;
            slide[note.start..note.end].copy_from_slice(&off);
            slide[note.start + held.start..note.start + held.end].fill(0.0);
            drift[note.start + held.start..note.start + held.end].copy_from_slice(&evened(&evened(&off[held], 17), 17));
        }
        Notes { notes, drift, slide }
    }
}

/// Each value as the mean of those up to `reach` before and after it.
fn evened(values: &[f32], reach: usize) -> Vec<f32> {
    let around = |at: usize| {
        // As many on both sides, so that the ends are not pulled in.
        let reach = reach.min(at).min(values.len() - 1 - at);
        let near = &values[at - reach..=at + reach];
        near.iter().sum::<f32>() / near.len() as f32
    };
    (0..values.len()).map(around).collect()
}

fn middle(values: &[f32]) -> f32 {
    let mut values = values.to_vec();
    values.sort_by(f32::total_cmp);
    values[values.len() / 2]
}
