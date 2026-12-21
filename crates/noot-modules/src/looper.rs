//! Records what comes in into loops, and plays them in time with the song.

use noot_dsp::{between, db_to_gain};
use noot_module_api::looper::{EMPTY, OVERDUBBING, PLAYING, READINGS, RECORDING, STOPPED, WAITS};
use noot_module_api::*;

pub const SLOTS: usize = 8;
/// The longest loop, in seconds.
pub const LONGEST: usize = 60;

/// The setting of the first slot. Those of the others follow it.
pub const VOLUME: usize = 0;
pub const SPEED: usize = 8;
pub const BACKWARDS: usize = 16;
pub const BEATS: usize = 24;
pub const LENGTH: usize = 32;
pub const STARTS: usize = 33;
pub const PRESSES: usize = 34;
pub const TEMPO: usize = 35;

/// How long a loop takes to fade in and out where it is cut off, so that it does not click.
const FADE_MS: f64 = 3.0;
/// A loop that starts at its beginning comes in faster, so that its first note is not dulled.
const START_MS: f64 = 0.5;
/// The end of a loop fades into what was heard just before its start.
const SEAM_MS: f64 = 5.0;
/// A button that is pressed this much too late still counts for the beat before.
const TOO_LATE: f64 = 0.15;
/// Two presses that are closer than this are a double press.
const DOUBLE: f64 = 0.4;
/// A button that is held for this long clears its slot.
const HOLD: f64 = 1.0;
/// How many frames are copied in each chunk: many more than are played.
const COPIED: usize = 4096;

const OFF_ON: [Str; 2] = [Str::new("off"), Str::new("on")];
const SPEEDS: [Str; 3] = [Str::new("half"), Str::new("normal"), Str::new("double")];
const LENGTHS: [Str; 5] =
    [Str::new("as played"), Str::new("1 bar"), Str::new("2 bars"), Str::new("4 bars"), Str::new("8 bars")];
const ON: [Str; 3] = [Str::new("bar"), Str::new("beat"), Str::new("at once")];
const ORDERS: [Str; 2] = [Str::new("play first"), Str::new("overdub first")];

#[derive(Clone, Copy, PartialEq)]
enum Press {
    Record,
    Play,
    Overdub,
    Stop,
    Undo,
    Clear,
}

#[derive(Clone, Copy)]
enum When {
    /// At this frame of the chunk, where it should have been done `ago` frames earlier.
    Now { at: usize, ago: usize },
    /// At the next bar or beat.
    Next,
}

/// The time at the start of a chunk.
#[derive(Clone, Copy)]
struct Now {
    beat: f64,
    /// Where a bar started, and how long a bar is, in beats.
    bar: f64,
    bar_length: f64,
    /// Frames in a beat.
    per_beat: f64,
    /// Frames since the module was made.
    frame: i64,
    /// How long ago the sound was played that comes in now, in frames.
    late: i64,
    rate: f64,
}

/// What the module heard lately, by the frame it came in.
struct Past {
    sides: [Box<[f32]>; 2],
}

impl Past {
    fn at(&self, frame: i64) -> [f32; 2] {
        let i = frame.rem_euclid(self.sides[0].len() as i64) as usize;
        [self.sides[0][i], self.sides[1][i]]
    }
}

/// A loop without its sound. A length of 0 is no loop.
#[derive(Clone, Copy, Default)]
struct Loop {
    frames: usize,
    beats: f64,
    /// The sample rate it was recorded at.
    rate: f64,
    /// It was put in the slot as a sample.
    sample: bool,
}

impl Loop {
    /// How many frames it would have if a loop could end between two frames. That is what
    /// keeps it on the beat for hours.
    fn exact(&self, now: &Now) -> f64 {
        let exact = self.beats * now.per_beat * (self.rate / now.rate);
        if (exact - self.frames as f64).abs() <= 1.0 { exact } else { self.frames as f64 }
    }

    /// How many of its frames go by in a frame of the song. It is 1 at the tempo it was
    /// recorded at.
    fn step(&self, now: &Now) -> f64 {
        self.exact(now) / (self.beats * now.per_beat)
    }
}

/// A place in a loop that moves on with the time.
#[derive(Clone, Copy, Default)]
struct Place {
    /// In frames, as the loop goes at its normal speed and forwards.
    at: f64,
    /// It goes round for the second time. At half speed that is its second half.
    second: bool,
    /// How much later than now it should have gone round, in frames.
    owed: f64,
}

impl Place {
    fn go(&mut self, step: f64, frames: f64, exact: f64) {
        self.at += step;
        if self.at >= frames {
            self.at -= frames;
            self.second = !self.second;
            self.owed += exact - frames;
            let whole = self.owed.trunc();
            (self.at, self.owed) = (self.at - whole, self.owed - whole);
        }
    }

    /// Where it is `ago` frames earlier.
    fn before(mut self, ago: f64, frames: f64) -> Self {
        self.at -= ago;
        if self.at < 0.0 {
            self.at += frames;
            self.second = !self.second;
        }
        self
    }
}

/// How a loop is played: the position of its speed switch, and whether it goes backwards.
#[derive(Clone, Copy, PartialEq)]
struct How {
    speed: usize,
    backwards: bool,
}

impl How {
    /// Which frame of the loop is heard at a place in it. The first one past the end is the
    /// first one again.
    fn frame(&self, place: &Place, frames: f64) -> f64 {
        let frame = match self.speed {
            0 => (place.at + if place.second { frames } else { 0.0 }) / 2.0,
            1 => place.at,
            _ => place.at * 2.0,
        };
        if self.backwards { frames - 1.0 - frame } else { frame }
    }

    fn speed(&self) -> f64 {
        [0.5, 1.0, 2.0][self.speed.min(2)] * if self.backwards { -1.0 } else { 1.0 }
    }
}

/// A loop that is being recorded.
#[derive(Clone, Copy)]
struct Recording {
    /// When it started.
    from: i64,
    /// How many beats had gone by at the start of this chunk.
    beats: f64,
    /// How many bars it gets. Where it is 0, it goes on until the next press.
    bars: usize,
    /// It is the first one, and sets the tempo.
    sets_tempo: bool,
    /// How long it is, once that is known. The end of it is still to come in then.
    frames: Option<usize>,
}

/// A layer that is being added to a loop.
#[derive(Clone, Copy)]
struct Layer {
    place: Place,
    /// The frame of what came in that is added next.
    next: i64,
    /// It fades in and out.
    level: f32,
    until: Option<i64>,
}

struct Slot {
    sound: [Box<[f32]>; 2],
    /// How much of the sound is there. The rest is still being recorded, or copied from the
    /// sample.
    there: usize,
    holds: Loop,
    /// The loop as it was before the last thing that was done to it.
    before: [Box<[f32]>; 2],
    held: Loop,
    /// How much of the sound has been copied to `before`, and the frame that started with.
    copied: Option<(usize, usize)>,
    does: u32,
    waits: Option<(Press, When)>,
    recording: Option<Recording>,
    layer: Option<Layer>,
    place: Place,
    how: How,
    gate: f32,
    rise: f32,
    volume: f32,
    /// What was cut off, as it fades out.
    tail: [Box<[f32]>; 2],
    tail_at: usize,
    /// What was heard just before the loop started.
    lead: [Box<[f32]>; 2],
    /// It stopped because the song did, and starts again with the song.
    halted: bool,
    /// The sample in the slot of the module, by where it is and how long it is.
    sample: (usize, usize),
    /// The program has taken this many frames to keep, and puts them in the slot as a sample.
    taken: Option<usize>,
    /// The setting of how many beats it lasts, as it was last seen.
    beats: f32,
    /// Goes up when there is another sound to keep.
    changes: u32,
    /// The button of the slot: the note that holds it, and when it was last pressed.
    button: Option<u32>,
    pressed: i64,
}

#[allow(clippy::disallowed_macros)]
fn silence(frames: usize) -> [Box<[f32]>; 2] {
    // Memory that is all zeros is only handed out when it is first used.
    [vec![0.0; frames].into(), vec![0.0; frames].into()]
}

impl Slot {
    fn new(rate: f64) -> Self {
        let frames = |ms: f64| (ms * rate / 1000.0) as usize;
        Self {
            sound: silence(LONGEST * rate as usize),
            there: 0,
            holds: Loop::default(),
            before: silence(LONGEST * rate as usize),
            held: Loop::default(),
            copied: None,
            does: EMPTY,
            waits: None,
            recording: None,
            layer: None,
            place: Place::default(),
            how: How { speed: 1, backwards: false },
            gate: 0.0,
            rise: 1.0,
            volume: f32::NAN,
            tail: silence(frames(FADE_MS)),
            tail_at: frames(FADE_MS),
            lead: silence(frames(SEAM_MS)),
            halted: false,
            sample: (0, 0),
            taken: None,
            beats: 0.0,
            changes: 0,
            button: None,
            pressed: i64::MIN / 2,
        }
    }

    fn sounds(&self) -> bool {
        matches!(self.does, PLAYING | OVERDUBBING)
    }

    fn read(&self, side: usize, i: usize, sample: Option<&Sample>) -> f32 {
        match sample {
            _ if i < self.there => self.sound[side][i],
            Some(sample) if self.recording.is_none() => sample.channel(side.min(sample.channels - 1))[i],
            _ => 0.0,
        }
    }

    fn heard(&self, place: &Place, sample: Option<&Sample>) -> [f32; 2] {
        let frames = self.holds.frames;
        let frame = self.how.frame(place, frames as f64);
        let near = frame.round();
        let at = |frame: i64| frame.rem_euclid(frames as i64) as usize;
        std::array::from_fn(|side| {
            if (frame - near).abs() < 1e-3 {
                return self.read(side, at(near as i64), sample);
            }
            let first = frame.floor();
            let around = std::array::from_fn(|i| self.read(side, at(first as i64 + i as i64 - 1), sample));
            between(around, (frame - first) as f32)
        })
    }

    /// What is heard now fades out, whatever is done to the loop next. What comes after it
    /// fades in.
    fn cut_off(&mut self, now: &Now, sample: Option<&Sample>) {
        let long = self.tail[0].len();
        let (mut place, mut gate) = (self.place, self.gate);
        let (frames, exact, step) = (self.holds.frames as f64, self.holds.exact(now), self.holds.step(now));
        for i in 0..long {
            let left = self.tail_at + i;
            let mut tail = [0, 1].map(|side| if left < long { self.tail[side][left] } else { 0.0 });
            if self.sounds() && gate > 0.0 {
                let heard = self.heard(&place, sample);
                tail = [0, 1].map(|side| tail[side] + heard[side] * gate);
                place.go(step, frames, exact);
            }
            gate -= 1.0 / long as f32;
            for side in 0..2 {
                self.tail[side][i] = tail[side];
            }
        }
        self.tail_at = 0;
        (self.gate, self.rise) = (0.0, 1.0 / long as f32);
    }

    /// Plays from the place where the loop would be if it had started `ago` frames earlier.
    fn play(&mut self, ago: usize, now: &Now) {
        self.place = Place { at: ago as f64 * self.holds.step(now), ..Place::default() };
        self.start(now);
    }

    fn start(&mut self, now: &Now) {
        (self.gate, self.rise) = (0.0, (1000.0 / (START_MS * now.rate)) as f32);
        self.does = PLAYING;
    }

    /// Plays along with the song, as if the loop had started where the song does.
    fn join(&mut self, now: &Now, sample: Option<&Sample>) {
        self.cut_off(now, sample);
        let turns = now.beat / self.holds.beats;
        let at = (turns - turns.floor()) * self.holds.frames as f64;
        self.place = Place { at, second: turns.floor().rem_euclid(2.0) == 1.0, owed: 0.0 };
        if at == 0.0 {
            self.start(now);
        }
        self.does = PLAYING;
    }

    /// The loop that is there becomes the one to go back to.
    fn put_aside(&mut self) {
        // A sample that was still being copied is not worth going back to.
        if self.recording.is_none() && self.there < self.holds.frames {
            self.holds = Loop::default();
        }
        std::mem::swap(&mut self.sound, &mut self.before);
        std::mem::swap(&mut self.holds, &mut self.held);
        (self.there, self.copied, self.recording, self.layer) = (self.holds.frames, None, None, None);
    }

    /// It can go back: all of the loop is there, and a copy of how it was.
    fn settled(&self) -> bool {
        self.copied.is_none() && (self.there == self.holds.frames || self.recording.is_some())
    }

    fn record(&mut self, bars: usize, sets_tempo: bool, at: usize, ago: usize, now: &Now, sample: Option<&Sample>) {
        self.cut_off(now, sample);
        self.put_aside();
        (self.there, self.holds) = (0, Loop::default());
        let from = now.frame + at as i64 - ago as i64;
        let beats = (ago as f64 - at as f64) / now.per_beat;
        self.recording = Some(Recording { from, beats, bars, sets_tempo, frames: None });
        self.does = RECORDING;
    }

    /// Ends the recording, and plays it. Gives the tempo, if the loop sets it.
    fn close(&mut self, at: usize, ago: usize, on_the_beat: bool, now: &Now) -> Option<f64> {
        let recording = self.recording.as_mut()?;
        let frames = now.frame + at as i64 - ago as i64 - recording.from;
        // Too short to be meant.
        if frames < now.late + (0.1 * now.rate) as i64 {
            self.put_aside();
            self.does = if self.holds.frames > 0 { STOPPED } else { EMPTY };
            return None;
        }
        let (mut now, mut tempo) = (*now, None);
        let mut beats = recording.beats + (at as f64 - ago as f64) / now.per_beat;
        if recording.sets_tempo {
            beats = beats_at_a_usual_tempo(frames as f64 / now.rate, now.bar_length);
            now.per_beat = frames as f64 / beats;
            tempo = Some(60.0 * now.rate / now.per_beat);
        } else if on_the_beat {
            beats = (beats * 2.0).round() / 2.0;
        }
        let exact = beats * now.per_beat;
        // Where the tempo has changed meanwhile, the loop is as long as it took.
        let frames = if (exact - frames as f64).abs() <= 2.0 { exact.round() as usize } else { frames as usize };
        let frames = frames.min(self.sound[0].len());
        recording.frames = Some(frames);
        self.holds = Loop { frames, beats, rate: now.rate, sample: false };
        self.play(ago, &now);
        tempo
    }

    fn overdub(&mut self, at: usize, ago: usize, now: &Now) {
        let step = self.holds.step(now);
        let place = self.place.before(ago as f64 * step, self.holds.frames as f64);
        let next = now.frame + at as i64 - ago as i64 + now.late;
        self.layer = Some(Layer { place, next, level: 0.0, until: None });
        let first = self.how.frame(&place, self.holds.frames as f64);
        self.copied = Some((0, first.rem_euclid(self.holds.frames as f64) as usize));
        self.held = self.holds;
        self.does = OVERDUBBING;
    }

    /// Takes away the layer that is being added, with what it has put into the loop.
    fn drop_layer(&mut self) {
        let Some(layer) = self.layer.take() else { return };
        let Some((done, first)) = self.copied else {
            std::mem::swap(&mut self.sound, &mut self.before);
            return;
        };
        // The loop as it was is still being put aside. The layer is in the part that has been:
        // that part is put back.
        let frames = self.holds.frames;
        let now = self.how.frame(&layer.place, frames as f64).rem_euclid(frames as f64) as usize;
        let passed = if self.how.backwards { first + frames - now } else { now + frames - first } % frames;
        for i in 0..(passed + 2).min(done) {
            let i = if self.how.backwards { first + frames - i } else { first + i } % frames;
            for side in 0..2 {
                self.sound[side][i] = self.before[side][i];
            }
        }
    }

    /// Ends the layer. The last of it is still to come in.
    fn end_layer(&mut self, at: usize, ago: usize, now: &Now) {
        if let Some(layer) = &mut self.layer {
            layer.until = Some(now.frame + at as i64 - ago as i64 + now.late);
        }
        self.does = PLAYING;
    }

    /// The sound of the loop up to this chunk: what is copied, and what came in.
    fn follow(&mut self, past: &Past, until: i64, now: &Now, sample: Option<&Sample>) {
        if self.recording.is_none() && self.there < self.holds.frames {
            let Some(sample) = sample else { return };
            let to = (self.there + COPIED).min(self.holds.frames);
            for side in 0..2 {
                let from = &sample.channel(side.min(sample.channels - 1))[self.there..to];
                self.sound[side][self.there..to].copy_from_slice(from);
            }
            self.there = to;
            return;
        }
        if let Some(recording) = &mut self.recording {
            let room = recording.frames.unwrap_or(self.sound[0].len());
            let first = recording.from + now.late;
            if self.there == 0 && first < until {
                let lead = self.lead[0].len();
                for i in 0..lead {
                    let heard = past.at(first + i as i64 - lead as i64);
                    for side in 0..2 {
                        self.lead[side][i] = heard[side];
                    }
                }
            }
            while self.there < room && first + (self.there as i64) < until {
                let heard = past.at(first + self.there as i64);
                for side in 0..2 {
                    self.sound[side][self.there] = heard[side];
                }
                self.there += 1;
            }
            let Some(frames) = recording.frames.filter(|frames| self.there >= *frames) else { return };
            let lead = self.lead[0].len().min(frames);
            for i in 0..lead {
                let share = (i + 1) as f32 / lead as f32;
                for side in 0..2 {
                    let end = &mut self.sound[side][frames - lead + i];
                    *end += (self.lead[side][i] - *end) * share;
                }
            }
            (self.there, self.recording) = (frames, None);
            self.changes += 1;
        }
        if let Some((done, first)) = &mut self.copied {
            let frames = self.holds.frames;
            // What the layer writes over in this chunk is put aside first. After a press that
            // was a little late, that is all there was since the beat.
            let passes = (self.holds.step(now) * self.how.speed()).abs();
            let ahead = self.layer.as_ref().map_or(0.0, |layer| (until - layer.next).max(0) as f64 * passes);
            let to = (*done + COPIED.max(ahead as usize + 2)).min(frames);
            for i in *done..to {
                let i = if self.how.backwards { *first + frames - i } else { *first + i } % frames;
                for side in 0..2 {
                    self.before[side][i] = self.sound[side][i];
                }
            }
            *done = to;
            if to == frames {
                self.copied = None;
            }
        }
        let Some(layer) = &mut self.layer else { return };
        let frames = self.holds.frames as f64;
        let (step, exact) = (self.holds.step(now), self.holds.exact(now));
        let rise = 1.0 / self.tail[0].len() as f32;
        // One frame is left for the next time, because what is between two frames is needed.
        while layer.next + 1 < until {
            let ends = layer.until.is_some_and(|until| layer.next >= until);
            if ends && layer.level <= 0.0 {
                self.layer = None;
                self.changes += 1;
                return;
            }
            layer.level = (layer.level + if ends { -rise } else { rise }).clamp(0.0, 1.0);
            let (here, next) = (past.at(layer.next), past.at(layer.next + 1));
            let from = self.how.frame(&layer.place, frames);
            let along = step * self.how.speed();
            // Every frame of the loop that is passed on the way to the next one.
            let mut frame = if along > 0.0 { (from - 1e-6).ceil() } else { (from + 1e-6).floor() };
            while (frame - from) / along < 1.0 - 1e-6 {
                let share = ((frame - from) / along).max(0.0) as f32;
                let i = frame.rem_euclid(frames) as usize;
                for side in 0..2 {
                    self.sound[side][i] += (here[side] + (next[side] - here[side]) * share) * layer.level;
                }
                frame += along.signum();
            }
            layer.place.go(step, frames, exact);
            layer.next += 1;
        }
    }

    fn render(&mut self, left: &mut [f32], right: &mut [f32], to: f32, now: &Now, sample: Option<&Sample>) {
        if self.volume.is_nan() {
            self.volume = to;
        }
        let glide = 1.0 / self.tail[0].len() as f32;
        let (frames, exact, step) = (self.holds.frames as f64, self.holds.exact(now), self.holds.step(now));
        for (left, right) in left.iter_mut().zip(right) {
            self.volume += (to - self.volume) * glide;
            let mut heard = [0.0; 2];
            if self.sounds() {
                self.gate = (self.gate + self.rise).min(1.0);
                heard = self.heard(&self.place, sample).map(|x| x * self.gate);
                self.place.go(step, frames, exact);
            }
            if self.tail_at < self.tail[0].len() {
                heard = [0, 1].map(|side| heard[side] + self.tail[side][self.tail_at]);
                self.tail_at += 1;
            }
            [*left, *right] = heard.map(|x| x * self.volume);
        }
    }
}

/// How many beats a loop of this many seconds has if its tempo is a usual one: a number of
/// bars that can be halved until it is one bar, or a half or a quarter of a bar.
fn beats_at_a_usual_tempo(seconds: f64, bar: f64) -> f64 {
    let far = |beats: f64| (60.0 * beats / seconds / 110.0).log2().abs();
    let choices = (-2..=5).map(|n| bar * 2f64.powi(n)).filter(|beats| *beats >= bar || beats.fract() == 0.0);
    choices.min_by(|a, b| far(*a).total_cmp(&far(*b))).unwrap_or(bar)
}

/// Records what comes in into loops, and plays them in time with the song.
pub struct Looper {
    rate: f64,
    slots: Box<[Slot]>,
    past: Past,
    frame: i64,
    /// The beat while the song is stopped, and the tempo that the first loop set then.
    beat: f64,
    tempo: Option<f64>,
    song: Song,
}

impl Module for Looper {
    const DESCRIPTOR: Descriptor = Descriptor::new("noot.looper", "Looper")
        .inputs(&[Port::stereo("in")])
        .outputs(&[
            Port::stereo("slot 1"),
            Port::stereo("slot 2"),
            Port::stereo("slot 3"),
            Port::stereo("slot 4"),
            Port::stereo("slot 5"),
            Port::stereo("slot 6"),
            Port::stereo("slot 7"),
            Port::stereo("slot 8"),
        ])
        .params(&[
            Param::new("volume 1", "dB", -60.0, 6.0, 0.0),
            Param::new("volume 2", "dB", -60.0, 6.0, 0.0),
            Param::new("volume 3", "dB", -60.0, 6.0, 0.0),
            Param::new("volume 4", "dB", -60.0, 6.0, 0.0),
            Param::new("volume 5", "dB", -60.0, 6.0, 0.0),
            Param::new("volume 6", "dB", -60.0, 6.0, 0.0),
            Param::new("volume 7", "dB", -60.0, 6.0, 0.0),
            Param::new("volume 8", "dB", -60.0, 6.0, 0.0),
            Param::switch("speed 1", &SPEEDS, 1),
            Param::switch("speed 2", &SPEEDS, 1),
            Param::switch("speed 3", &SPEEDS, 1),
            Param::switch("speed 4", &SPEEDS, 1),
            Param::switch("speed 5", &SPEEDS, 1),
            Param::switch("speed 6", &SPEEDS, 1),
            Param::switch("speed 7", &SPEEDS, 1),
            Param::switch("speed 8", &SPEEDS, 1),
            Param::switch("backwards 1", &OFF_ON, 0),
            Param::switch("backwards 2", &OFF_ON, 0),
            Param::switch("backwards 3", &OFF_ON, 0),
            Param::switch("backwards 4", &OFF_ON, 0),
            Param::switch("backwards 5", &OFF_ON, 0),
            Param::switch("backwards 6", &OFF_ON, 0),
            Param::switch("backwards 7", &OFF_ON, 0),
            Param::switch("backwards 8", &OFF_ON, 0),
            Param::new("beats 1", "beats", 0.0, 256.0, 0.0),
            Param::new("beats 2", "beats", 0.0, 256.0, 0.0),
            Param::new("beats 3", "beats", 0.0, 256.0, 0.0),
            Param::new("beats 4", "beats", 0.0, 256.0, 0.0),
            Param::new("beats 5", "beats", 0.0, 256.0, 0.0),
            Param::new("beats 6", "beats", 0.0, 256.0, 0.0),
            Param::new("beats 7", "beats", 0.0, 256.0, 0.0),
            Param::new("beats 8", "beats", 0.0, 256.0, 0.0),
            Param::switch("length", &LENGTHS, 0),
            Param::switch("starts on", &ON, 0),
            Param::switch("button", &ORDERS, 0),
            Param::switch("sets tempo", &OFF_ON, 1),
        ])
        .sample_slots(SLOTS as u32);
    const HELP: Help = Help::new(
        "Records what comes in into eight loops, while the song plays or on their own, and plays them in time. Each slot has an output of its own. The button of a slot is one note, from C-4 up: press it to record, to play, and to add a layer. Press it twice to stop, and hold it to clear the slot. Other octaves do one thing each: C-5 records, C-6 plays, C-7 adds a layer, C-3 stops, C-2 undoes and C-1 clears.",
        &[
            Str::new("How loud the loop in slot 1 is."),
            Str::new("How loud the loop in slot 2 is."),
            Str::new("How loud the loop in slot 3 is."),
            Str::new("How loud the loop in slot 4 is."),
            Str::new("How loud the loop in slot 5 is."),
            Str::new("How loud the loop in slot 6 is."),
            Str::new("How loud the loop in slot 7 is."),
            Str::new("How loud the loop in slot 8 is."),
            Str::new(
                "Slot 1 plays at half its speed and an octave lower, or at double its speed and an octave higher.",
            ),
            Str::new(
                "Slot 2 plays at half its speed and an octave lower, or at double its speed and an octave higher.",
            ),
            Str::new(
                "Slot 3 plays at half its speed and an octave lower, or at double its speed and an octave higher.",
            ),
            Str::new(
                "Slot 4 plays at half its speed and an octave lower, or at double its speed and an octave higher.",
            ),
            Str::new(
                "Slot 5 plays at half its speed and an octave lower, or at double its speed and an octave higher.",
            ),
            Str::new(
                "Slot 6 plays at half its speed and an octave lower, or at double its speed and an octave higher.",
            ),
            Str::new(
                "Slot 7 plays at half its speed and an octave lower, or at double its speed and an octave higher.",
            ),
            Str::new(
                "Slot 8 plays at half its speed and an octave lower, or at double its speed and an octave higher.",
            ),
            Str::new("On: the loop in slot 1 plays from its end to its start."),
            Str::new("On: the loop in slot 2 plays from its end to its start."),
            Str::new("On: the loop in slot 3 plays from its end to its start."),
            Str::new("On: the loop in slot 4 plays from its end to its start."),
            Str::new("On: the loop in slot 5 plays from its end to its start."),
            Str::new("On: the loop in slot 6 plays from its end to its start."),
            Str::new("On: the loop in slot 7 plays from its end to its start."),
            Str::new("On: the loop in slot 8 plays from its end to its start."),
            Str::new(
                "How many beats the loop in slot 1 lasts. It is set when a loop is recorded. At 0, a sample that is put in the slot lasts the nearest whole number of beats.",
            ),
            Str::new(
                "How many beats the loop in slot 2 lasts. It is set when a loop is recorded. At 0, a sample that is put in the slot lasts the nearest whole number of beats.",
            ),
            Str::new(
                "How many beats the loop in slot 3 lasts. It is set when a loop is recorded. At 0, a sample that is put in the slot lasts the nearest whole number of beats.",
            ),
            Str::new(
                "How many beats the loop in slot 4 lasts. It is set when a loop is recorded. At 0, a sample that is put in the slot lasts the nearest whole number of beats.",
            ),
            Str::new(
                "How many beats the loop in slot 5 lasts. It is set when a loop is recorded. At 0, a sample that is put in the slot lasts the nearest whole number of beats.",
            ),
            Str::new(
                "How many beats the loop in slot 6 lasts. It is set when a loop is recorded. At 0, a sample that is put in the slot lasts the nearest whole number of beats.",
            ),
            Str::new(
                "How many beats the loop in slot 7 lasts. It is set when a loop is recorded. At 0, a sample that is put in the slot lasts the nearest whole number of beats.",
            ),
            Str::new(
                "How many beats the loop in slot 8 lasts. It is set when a loop is recorded. At 0, a sample that is put in the slot lasts the nearest whole number of beats.",
            ),
            Str::new(
                "As played: a recording goes on until you press again. Or it ends by itself after this many bars.",
            ),
            Str::new(
                "What you press is done on the next bar, on the next beat, or at once. A press that is a little late still counts for the bar or beat before.",
            ),
            Str::new("What the button of a slot does after it has recorded: play the loop, or add a layer to it."),
            Str::new("On: the first loop that is recorded while the song is stopped sets the tempo of the song."),
        ],
    );
    const PARTS: &'static [Part] = &[Part::loops("loops", &[0, 1, 2, 3, 4, 5, 6, 7])];
    const LISTING: Listing = Listing::new(group::SOURCE);

    fn new() -> Self {
        Self {
            rate: 48_000.0,
            slots: Default::default(),
            past: Past { sides: silence(1) },
            frame: 0,
            beat: 0.0,
            tempo: None,
            song: Song::STOPPED,
        }
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.rate = sample_rate;
        self.slots = (0..SLOTS).map(|_| Slot::new(sample_rate)).collect();
        self.past = Past { sides: silence(sample_rate as usize / 2) };
    }

    fn process(&mut self, p: &mut Process) {
        let (left, right) = p.inputs.port(0).split_at(p.frames);
        let long = self.past.sides[0].len() as i64;
        for i in 0..p.frames {
            let at = (self.frame + i as i64).rem_euclid(long) as usize;
            (self.past.sides[0][at], self.past.sides[1][at]) = (left[i], right[i]);
        }
        let now = self.time(p.song, p.late);
        self.with_the_song(&now, p);
        for event in p.events {
            if event.kind == ALL_NOTES_OFF {
                // No button is held any more: one that was is not held on until it clears.
                self.slots.iter_mut().for_each(|slot| slot.button = None);
            }
            let slot = (event.step.rem_euclid(12)) as usize;
            if slot < SLOTS {
                self.note(event, slot, &now, p);
            }
        }
        self.beat += p.frames as f64 / now.per_beat;
        for slot in 0..SLOTS {
            if let Some((tempo, at)) = self.slot(slot, &now, p) {
                // The end of that loop is the start of a bar.
                self.tempo = Some(tempo);
                self.beat = (p.frames - at) as f64 * tempo / 60.0 / self.rate;
            }
        }
        self.frame += p.frames as i64;
        if let Some(asked) = &mut p.asked
            && let Some(slot) = self.slots.get_mut(asked.slot())
        {
            let frames = if slot.there == slot.holds.frames { slot.there } else { 0 };
            if asked.answer(&slot.sound[0][..frames], &slot.sound[1][..frames]) {
                slot.taken = Some(frames);
            }
        }
        for (slot, meters) in self.slots.iter().zip(p.meters.as_chunks_mut::<READINGS>().0) {
            let waits = if slot.waits.is_some() { WAITS } else { 0 };
            let frames = slot.holds.frames.max(1) as f64;
            let frame = slot.how.frame(&slot.place, frames).rem_euclid(frames);
            let along = if slot.sounds() { (frame / frames).min(0.999) } else { 0.0 };
            meters[0] = (slot.does + waits) as f32 + along as f32;
            let recorded = slot.recording.filter(|recording| recording.frames.is_none());
            meters[1] = recorded.map_or(slot.holds.beats, |recording| recording.beats.max(0.0)) as f32;
            meters[2] = slot.changes as f32;
        }
    }
}

impl Looper {
    /// The time at the start of this chunk: the time of the song while it plays, and the time
    /// of the loops while it is stopped.
    fn time(&mut self, song: Song, late: usize) -> Now {
        let playing = song.playing == 1;
        if playing || song.tempo != self.song.tempo {
            self.tempo = None;
        }
        let tempo = self.tempo.unwrap_or(song.tempo);
        let (beat, bar) = if playing { (song.beat, song.bar) } else { (self.beat, 0.0) };
        Now {
            beat,
            bar,
            bar_length: song.bar_length,
            per_beat: 60.0 * self.rate / tempo,
            frame: self.frame,
            late: late as i64,
            rate: self.rate,
        }
    }

    /// Loops stop with the song, and start with it.
    fn with_the_song(&mut self, now: &Now, p: &Process) {
        let (played, plays) = (self.song.playing == 1, p.song.playing == 1);
        self.song = p.song;
        if played == plays {
            return;
        }
        for (i, slot) in self.slots.iter_mut().enumerate() {
            let sample = p.samples.slot(i);
            if let Some(recording) = slot.recording.as_mut().filter(|_| plays) {
                recording.sets_tempo = false;
            }
            if plays && (slot.halted || slot.sounds()) && slot.holds.frames > 0 {
                slot.join(now, sample.as_ref());
            }
            slot.halted = false;
            if !plays && slot.does != STOPPED && slot.does != EMPTY {
                if slot.does == RECORDING {
                    // Up to the last beat. The time of the song has gone, and that of the
                    // recording has not.
                    let beats = slot.recording.map_or(0.0, |recording| recording.beats.max(0.0).fract());
                    slot.close(0, (beats * now.per_beat).round() as usize, true, now);
                }
                if slot.layer.is_some() {
                    slot.end_layer(0, 0, now);
                }
                slot.halted = slot.sounds();
                if slot.halted {
                    slot.cut_off(now, sample.as_ref());
                    slot.does = STOPPED;
                }
                slot.waits = None;
            }
        }
        self.beat = 0.0;
    }

    fn note(&mut self, event: &Event, slot: usize, now: &Now, p: &Process) {
        let at = event.offset as usize;
        let octave = event.step - slot as i32;
        if event.kind == NOTE_OFF || event.kind == NOTE_CUT {
            let slot = &mut self.slots[slot];
            slot.button = slot.button.filter(|note| *note != event.note);
        }
        if event.kind != NOTE_ON {
            return;
        }
        let press = match octave {
            looper::RECORD => Press::Record,
            looper::PLAY => Press::Play,
            looper::OVERDUB => Press::Overdub,
            looper::STOP => Press::Stop,
            looper::UNDO => Press::Undo,
            looper::CLEAR => Press::Clear,
            looper::BUTTON => {
                let slot = &mut self.slots[slot];
                let frame = now.frame + at as i64;
                let double = frame - slot.pressed < (DOUBLE * self.rate) as i64;
                (slot.pressed, slot.button) = (frame, Some(event.note));
                match slot.does {
                    _ if double => {
                        let just = |recording: Recording| frame - recording.from < (2.0 * DOUBLE * self.rate) as i64;
                        // The first of the two presses has added a layer that nobody wanted,
                        // or has started a recording.
                        if slot.does == OVERDUBBING {
                            slot.drop_layer();
                            slot.does = PLAYING;
                        }
                        if slot.recording.is_some_and(just) { Press::Undo } else { Press::Stop }
                    }
                    RECORDING if p.params[PRESSES] == 1.0 => Press::Overdub,
                    EMPTY => Press::Record,
                    PLAYING => Press::Overdub,
                    _ => Press::Play,
                }
            }
            _ => return,
        };
        self.press(slot, press, at, now, p);
    }

    /// Finds out when it is time for what was pressed.
    fn press(&mut self, slot: usize, press: Press, at: usize, now: &Now, p: &Process) {
        let sounds = self.slots.iter().any(|slot| slot.sounds() || slot.does == RECORDING);
        let first = self.slots[slot].recording.is_some_and(|recording| recording.sets_tempo);
        let unit = match p.params[STARTS] as usize {
            0 => now.bar_length,
            _ => 1.0,
        };
        let once = matches!(press, Press::Undo | Press::Clear) || p.params[STARTS] == 2.0 || first;
        let when = if !sounds && p.song.playing == 0 && !once {
            // Nothing plays yet, so this is where the time starts.
            self.beat = -(at as f64) / now.per_beat;
            When::Now { at, ago: 0 }
        } else if once {
            When::Now { at, ago: 0 }
        } else {
            let into = now.beat + at as f64 / now.per_beat - now.bar;
            let ago = into.rem_euclid(unit) * now.per_beat;
            let most = (TOO_LATE * now.rate).min(unit * now.per_beat / 4.0);
            if ago <= most { When::Now { at, ago: ago.round() as usize } } else { When::Next }
        };
        let slot = &mut self.slots[slot];
        // The same press again takes back what waits.
        let again = matches!(slot.waits, Some((waits, When::Next)) if waits == press);
        slot.waits = (!again).then_some((press, when));
    }

    /// One slot for one chunk. Gives the tempo, if its loop sets it, and from which frame on.
    fn slot(&mut self, i: usize, now: &Now, p: &mut Process) -> Option<(f64, usize)> {
        let mut now = *now;
        let others = self.slots.iter().enumerate().any(|(other, slot)| other != i && slot.holds.frames > 0);
        let others = others || self.slots.iter().any(|slot| slot.recording.is_some());
        let sets_tempo = !others && p.song.playing == 0 && p.params[TEMPO] == 1.0 && p.params[LENGTH] == 0.0;
        let bars = [0, 1, 2, 4, 8][p.params[LENGTH] as usize];
        let (once, unit) = (p.params[STARTS] == 2.0, if p.params[STARTS] == 0.0 { now.bar_length } else { 1.0 });
        let volume = p.params[VOLUME + i];
        let volume = if volume <= -60.0 { 0.0 } else { db_to_gain(volume) };
        let sample = p.samples.slot(i);
        let frames = p.frames;
        let until = now.frame + frames as i64;

        let slot = &mut self.slots[i];
        slot.follow_sample(sample.as_ref(), p.params[BEATS + i], &now);
        let sample = sample.as_ref();
        let how = How { speed: p.params[SPEED + i] as usize, backwards: p.params[BACKWARDS + i] == 1.0 };
        if how != slot.how {
            slot.cut_off(&now, sample);
            if slot.layer.take().is_some() {
                slot.changes += 1;
                slot.does = PLAYING;
            }
            slot.how = how;
        }
        if slot.button.is_some() && until - slot.pressed >= (HOLD * now.rate) as i64 {
            slot.button = None;
            slot.waits = Some((Press::Clear, When::Now { at: 0, ago: 0 }));
        }
        if let Some(recording) = slot.recording.filter(|recording| recording.frames.is_none()) {
            let left = (recording.bars as f64 * now.bar_length - recording.beats) * now.per_beat;
            let room = slot.sound[0].len() as i64 - (until - recording.from);
            if recording.bars > 0 && left.round() < frames as f64 {
                slot.waits = Some((Press::Play, When::Now { at: left.round().max(0.0) as usize, ago: 0 }));
            } else if (once || recording.sets_tempo) && room < frames as i64 {
                slot.waits = Some((Press::Play, When::Now { at: 0, ago: 0 }));
            } else if slot.waits.is_none() && !once && room < (unit * now.per_beat) as i64 + now.late {
                slot.waits = Some((Press::Play, When::Next));
            }
        }

        let (mut from, mut tempo) = (0, None);
        let (left, right) = p.outputs.port(i).split_at_mut(frames);
        let due = slot.waits.and_then(|(press, when)| match when {
            // One that has waited comes from an earlier chunk, which can have been longer.
            When::Now { at, ago } => Some((press, at.min(frames), ago)),
            When::Next => {
                // The first one that is not more than half a frame ago.
                let half = 0.501 / now.per_beat;
                let next = now.bar + ((now.beat - half - now.bar) / unit).ceil() * unit;
                let at = ((next - now.beat) * now.per_beat).round().max(0.0);
                (at < frames as f64).then_some((press, at as usize, 0))
            }
        });
        let goes_back = |press| matches!(press, Press::Undo | Press::Clear);
        if let Some((press, at, ago)) = due.filter(|(press, ..)| !goes_back(*press) || slot.settled()) {
            slot.waits = None;
            slot.render(&mut left[..at], &mut right[..at], volume, &now, sample);
            from = at;
            if slot.does == RECORDING && !goes_back(press) {
                if let Some(set) = slot.close(at, ago, !once, &now) {
                    now.per_beat = 60.0 * now.rate / set;
                    tempo = Some((set, at));
                }
            } else if press == Press::Record || (press == Press::Overdub && slot.does == EMPTY) {
                slot.record(bars, sets_tempo, at, ago, &now, sample);
            } else if slot.does == OVERDUBBING && !goes_back(press) {
                slot.end_layer(at, ago, &now);
            } else if slot.does == STOPPED && matches!(press, Press::Play | Press::Overdub) {
                slot.play(ago, &now);
            }
            match press {
                Press::Overdub if slot.does == PLAYING && slot.layer.is_none() => slot.overdub(at, ago, &now),
                Press::Stop if slot.does == PLAYING => {
                    slot.cut_off(&now, sample);
                    slot.does = STOPPED;
                }
                Press::Undo => {
                    slot.cut_off(&now, sample);
                    let (same, sounded) = (slot.holds.frames == slot.held.frames, slot.sounds());
                    slot.put_aside();
                    slot.does = match slot.holds.frames {
                        0 => EMPTY,
                        _ if sounded => PLAYING,
                        _ => STOPPED,
                    };
                    if slot.sounds() && !same {
                        slot.join(&Now { beat: now.beat + at as f64 / now.per_beat, ..now }, sample);
                    }
                    slot.changes += 1;
                }
                Press::Clear => {
                    slot.cut_off(&now, sample);
                    if slot.does != RECORDING {
                        slot.put_aside();
                    }
                    (slot.holds, slot.there, slot.recording, slot.does) = (Loop::default(), 0, None, EMPTY);
                    slot.changes += 1;
                }
                _ => {}
            }
        }
        slot.render(&mut left[from..], &mut right[from..], volume, &now, sample);
        slot.follow(&self.past, until, &now, sample);
        if let Some(recording) = &mut slot.recording {
            recording.beats += frames as f64 / now.per_beat;
        }
        tempo
    }
}

impl Slot {
    /// Takes up the sample in the slot of the module when it is another one.
    fn follow_sample(&mut self, sample: Option<&Sample>, beats: f32, now: &Now) {
        let key = sample.map_or((0, 0), |sample| (sample.channel(0).as_ptr() as usize, sample.frames));
        let (other, mut joins) = (key != self.sample, false);
        self.sample = key;
        if other && self.recording.is_none() {
            match sample {
                // This is the loop that the program took to keep.
                Some(sample) if self.taken == Some(sample.frames) && self.holds.frames == sample.frames => {}
                Some(sample) => {
                    self.cut_off(now, None);
                    let frames = sample.frames.min(self.sound[0].len());
                    joins = self.sounds() && frames != self.holds.frames;
                    self.does = if self.sounds() { PLAYING } else { STOPPED };
                    self.put_aside();
                    (self.there, self.holds) = (0, Loop { frames, beats: 0.0, rate: sample.rate, sample: true });
                    self.beats = f32::NAN;
                }
                None if self.holds.frames > 0 => {
                    self.cut_off(now, None);
                    self.put_aside();
                    (self.there, self.holds, self.does) = (0, Loop::default(), EMPTY);
                }
                None => {}
            }
            self.taken = None;
        }
        if beats != self.beats && self.holds.frames > 0 {
            self.beats = beats;
            if beats > 0.0 {
                self.holds.beats = beats as f64;
            }
        }
        // A sample that nobody has said the length of lasts the nearest whole number of beats.
        if self.beats == 0.0 && self.holds.sample {
            let lasts = self.holds.frames as f64 / self.holds.rate * now.rate / now.per_beat;
            self.holds.beats = lasts.round().max(1.0);
        }
        if joins {
            self.join(now, None);
        }
    }
}
