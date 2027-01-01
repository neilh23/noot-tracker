use crate::sampler::SLOT_NAMES;
use noot_dsp::PAN_MS;
use noot_dsp::stretch::{Stretch, read};
use noot_dsp::{Place, approach, between, db_to_gain};
use noot_module_api::clip::beats_of;
use noot_module_api::*;

pub const SLOTS: usize = crate::sampler::SLOTS;
const VOICES: usize = 8;
/// A slice fades in and out over this long, so that it never clicks.
const FADE_IN_MS: f32 = 0.5;
const FADE_OUT_MS: f32 = 2.0;
/// The first of a slice is its hit: it is never stretched. What comes after it is stretched
/// only where a grain of the stretch has room in it. A slice that is shorter than the two
/// plays once, and then there is silence to where the next slice starts.
const HIT_MS: f64 = 20.0;
const GRAIN_MS: f64 = 40.0;

pub const FIRST_NOTE: usize = 0;
pub const PITCH: usize = 1;
pub const PLAY: usize = 2;
pub const CUT: usize = 3;
pub const VOLUME: usize = 4;
pub const PLAY_ON: usize = 5;
pub const SLOT: usize = 6;
pub const SYNC: usize = 7;
pub const BEATS: usize = 8;
pub const PRESERVE_PITCH: usize = 9;
pub const QUANTIZE: usize = 10;
pub const GRID: usize = 11;
pub const SPEED: usize = 12;

pub const NORMAL: f32 = 0.0;
pub const HALF_TAPE: f32 = 1.0;
pub const DOUBLE_TAPE: f32 = 2.0;
pub const HALF_STRETCH: f32 = 3.0;
pub const DOUBLE_STRETCH: f32 = 4.0;

pub const ONE_SHOT: f32 = 0.0;
pub const WHILE_HELD: f32 = 1.0;

/// The effect commands of the pattern editor that the slicer acts on. Their values: how many
/// times the slice plays, nothing, and how far into the slice it starts, in 256ths.
pub const REPEAT: char = 'E';
pub const REVERSE: char = noot_module_api::effect::REVERSE;
pub const OFFSET: char = noot_module_api::effect::OFFSET;

/// What the effect column of a pattern can ask of a slice.
const EFFECTS: [noot_module_api::Effect; 3] = [
    noot_module_api::Effect::new(REPEAT, "Repeat", "Plays the slice this many times over, then stops"),
    noot_module_api::effect::shared(REVERSE, "Plays the slice backwards. The number is not used"),
    noot_module_api::effect::shared(OFFSET, "Starts the slice part of the way in: 80 is half way"),
];

const PLAYS: [Str; 2] = [Str::new("one shot"), Str::new("while held")];
const OFF_ON: [Str; 2] = [Str::new("off"), Str::new("on")];
/// The grids that slices can be moved to, as lengths of notes, and how many places of each a
/// beat has.
const GRIDS: [Str; 4] = [Str::new("1/4"), Str::new("1/8"), Str::new("1/16"), Str::new("1/32")];
const PLACES: [f64; 4] = [1.0, 2.0, 4.0, 8.0];
const SPEEDS: [Str; 5] = [
    Str::new("normal"),
    Str::new("half (tape)"),
    Str::new("double (tape)"),
    Str::new("half (stretch)"),
    Str::new("double (stretch)"),
];

/// What the "speed" setting asks for: how many times as fast a slice goes by, and how many
/// times as high it sounds. By tape the two go together. By stretch the pitch stays.
fn speed_of(set: f32) -> (f64, f64) {
    match set.round() {
        HALF_TAPE => (0.5, 0.5),
        DOUBLE_TAPE => (2.0, 2.0),
        HALF_STRETCH => (0.5, 1.0),
        DOUBLE_STRETCH => (2.0, 1.0),
        _ => (1.0, 1.0),
    }
}

#[derive(Clone, Copy, Default)]
struct Voice {
    sounding: bool,
    note: u32,
    started: u32,
    /// The slot whose sample it plays.
    slot: usize,
    /// The slice: from this frame of the sample up to, not including, that one.
    slice: (f64, f64),
    /// Where it has got to in the sample, in frames of the sample.
    at: f64,
    /// Frames of the sample for each frame played. Below zero, the slice plays backwards.
    speed: f64,
    /// How many more times the slice plays after this one.
    again: u32,
    /// The last time over, it does not stop at the marker: it plays on through the sample.
    on: bool,
    velocity: f32,
    place: Place,
    /// How many frames it has played this time through the slice.
    age: f32,
    /// 1 until it is cut, and then down to nothing.
    fade: f32,
    cut: bool,
    /// It is fitted to the tempo of the song or to the grid. Then `slice` and `at` are places
    /// of the sample as it is played, which only go up: backwards, they count from its end.
    /// `speed` is not used. A voice that started with the "speed" setting at a stretch is
    /// fitted too, also where its sample has no markers.
    fitted: bool,
    back: bool,
    /// Fitted, it keeps its pitch: it is stretched, and not played faster or slower.
    stretched: bool,
    /// How many times as high the note plays a sample with no markers. Fitted, the voice
    /// needs it apart from `speed`.
    higher: f64,
    stretch: Stretch,
    /// The stretch is where the voice is. It is not while the voice plays as a tape does.
    in_step: bool,
    /// The slice it is in now, and where it was when the stretch began there.
    part: (f64, f64),
    run: f64,
}

/// What the effect commands of a row ask of the note of the row, kept until the note comes.
#[derive(Clone, Copy, Default)]
struct Asked {
    waiting: bool,
    note: u32,
    reverse: bool,
    repeat: u32,
    offset: f64,
}

/// What fitting a voice needs to know of its sample and of the song.
struct Fit<'a> {
    cuts: &'a [u32],
    frames: f64,
    /// How many frames of the sample a beat of it has.
    beat: f64,
    /// How many places of the grid a beat has, where slices are moved to the grid.
    grid: Option<f64>,
    /// How many frames that are played a beat lasts: a beat of the song, or of the sample.
    lasts: f64,
}

impl Fit<'_> {
    /// The slice that holds a place of the sample as it is played, forwards or backwards:
    /// where it starts and ends there.
    fn part(&self, back: bool, at: f64) -> (f64, f64) {
        let mut part: (f64, f64) = (0.0, self.frames);
        for cut in self.cuts {
            let cut = (*cut as f64).min(self.frames);
            let cut = if back { self.frames - cut } else { cut };
            if cut <= at {
                part.0 = part.0.max(cut);
            } else {
                part.1 = part.1.min(cut);
            }
        }
        part
    }

    /// How many frames of the sample go by in a frame that is played, in that slice. On the
    /// grid, a slice lasts a whole number of places: the nearest to what it has, and at
    /// least one.
    fn pace(&self, back: bool, (start, end): (f64, f64)) -> f64 {
        let (from, to) = if back { (self.frames - end, self.frames - start) } else { (start, end) };
        let beats = match self.grid {
            Some(grid) => ((to / self.beat * grid).round() - (from / self.beat * grid).round()).max(1.0) / grid,
            None => (to - from) / self.beat,
        };
        (to - from) / (beats * self.lasts)
    }
}

/// Plays the slices of a drum loop as notes: each note from the first note up plays one
/// slice, from its marker to the next.
pub struct Slicer {
    rate: f64,
    voices: [Voice; VOICES],
    asked: [Asked; VOICES],
    notes: u32,
}

impl Module for Slicer {
    const DESCRIPTOR: Descriptor = Descriptor::new("noot.slicer", "Beat slicer")
        .outputs(&[Port::stereo("out")])
        .params(&[
            Param::new("first note", "note", 0.0, 127.0, 60.0),
            Param::new("pitch", "semitones", -24.0, 24.0, 0.0),
            Param::switch("play", &PLAYS, 0),
            Param::switch("cut", &OFF_ON, 1),
            Param::new("volume", "dB", -60.0, 6.0, -6.0),
            Param::switch("play on", &OFF_ON, 0),
            Param::switch("slot", &SLOT_NAMES, 0),
            Param::switch("sync to tempo", &OFF_ON, 0),
            Param::new("beats", "beats", 0.0, 256.0, 0.0),
            Param::switch("preserve pitch", &OFF_ON, 0),
            Param::switch("quantize", &OFF_ON, 0),
            Param::switch("quantize grid", &GRIDS, 2),
            Param::switch("speed", &SPEEDS, 0),
        ])
        .sample_slots(SLOTS as u32);
    const HELP: Help = Help::new(
        "Plays the slices of a drum loop as notes. Load a loop, open it in the sample editor and put in slice markers, by hand or found from the drum hits: each note from the first note up plays one slice. \"Sync to tempo\" keeps the slices to the tempo of the song, and \"quantize\" moves them to a grid. A sample with no slice markers is played as a sample player plays it: the first note plays it as it was recorded, and other notes play it higher or lower. In the sample editor, \"Extract\" puts each slice that is picked into a slot of its own. In the pattern editor the effect S0x plays the note x times in its row, and E0x plays the slice x times over. R00 plays it backwards, and Oxx starts it xx 256ths of the way in.",
        &[
            Str::new(
                "The note that plays the first slice. The next note up plays the second, and so on. It is also the note that plays a sample with no slice markers as it was recorded.",
            ),
            Str::new(
                "Plays every slice higher or lower, and so faster or slower. With \"preserve pitch\" on, a slice that is fitted to the tempo or to the grid lasts as long at any pitch.",
            ),
            Str::new(
                "One shot: a slice plays to its end whatever the key does. While held: it stops when the key is let go.",
            ),
            Str::new(
                "On: a new slice cuts off the one that is sounding, as in the loop itself. Off: slices ring over each other.",
            ),
            Str::new("How loud the module is."),
            Str::new(
                "On: a slice does not stop at the next marker. It plays on through the loop until another note starts, or to the end of the sample, so there is no silence between the notes. With \"cut\" off, or with \"play\" at \"while held\", it is the end of the sample or the key that stops it.",
            ),
            Str::new("The slot whose sample the notes play."),
            Str::new(
                "On: the slices keep to the tempo of the song, also while the tempo changes: a slice lasts as many beats of the song as it has beats of the loop. It does nothing to a sample with no slice markers.",
            ),
            Str::new(
                "How many beats the sample lasts: this says what its own tempo is. At 0 it is worked out from how long the sample is: 1, 2, 4, 8 beats and so on, whichever makes its tempo nearest to 120.",
            ),
            Str::new(
                "What fits a slice to the tempo or to the grid. Off: it is played faster or slower, and so higher or lower, as a tape is. On: it is stretched, and keeps its pitch. Each hit is played once as it is, and what comes after it in the slice is made longer. A slice that must be shorter is cut off.",
            ),
            Str::new(
                "On: every slice lasts a whole number of places of the grid, the nearest to what it has, so that every marker falls on the grid of the tempo of the sample. It does nothing to a sample with no slice markers.",
            ),
            Str::new("The grid that slices are moved to, as a length of a note: 1/16 is four places in a beat."),
            Str::new(
                "Plays every slice at half or at double its speed, on top of what the other settings do. Half (tape) and double (tape): as a tape does, so at half the speed a slice lasts twice as long and is an octave lower, and at double the speed it lasts half as long and is an octave higher. Half (stretch) and double (stretch): the pitch stays. At half the speed each hit is played once and what comes after it is made longer. At double the speed a slice of a loop is cut off where the next begins, and a sample with no slice markers is made shorter as a whole. A stretch starts with the next note.",
            ),
        ],
    );

    const LISTING: noot_module_api::Listing =
        noot_module_api::Listing::new(noot_module_api::group::SAMPLE_BASED).effects(&EFFECTS);

    const PARTS: &'static [Part] = &[
        Part::group("slices", &[SLOT as u32, FIRST_NOTE as u32, PITCH as u32, PLAY as u32, CUT as u32, PLAY_ON as u32]),
        Part::group("tempo", &[SYNC as u32, BEATS as u32, PRESERVE_PITCH as u32, SPEED as u32]),
        Part::group("quantize", &[QUANTIZE as u32, GRID as u32]),
    ];

    fn new() -> Self {
        Self { rate: 48_000.0, voices: [Voice::default(); VOICES], asked: [Asked::default(); VOICES], notes: 0 }
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.rate = sample_rate;
    }

    fn process(&mut self, p: &mut Process) {
        let frames = p.frames;
        let (left, right) = p.outputs.port(0).split_at_mut(frames);
        left.fill(0.0);
        right.fill(0.0);
        let mut from = 0;
        let tempo = p.song.tempo.max(1.0);
        for e in p.events {
            let to = (e.offset as usize).min(frames);
            self.render(&mut left[from..to], &mut right[from..to], p.params, &p.samples, tempo);
            self.event(e, p.params, &p.samples);
            from = to;
        }
        self.render(&mut left[from..], &mut right[from..], p.params, &p.samples, tempo);
    }
}

/// The stretch of the sample that a slice plays when it plays on: from where the slice
/// starts to the end of the sample or, backwards, from where it ends to the start.
fn played_on(slice: (f64, f64), speed: f64, frames: f64) -> (f64, f64) {
    if speed < 0.0 { (0.0, slice.1) } else { (slice.0, frames) }
}

impl Slicer {
    fn event(&mut self, e: &Event, params: &[f32], samples: &Samples) {
        let sounding = |v: &&mut Voice| v.sounding && !v.cut;
        match e.kind {
            NOTE_EFFECT => {
                // With the other commands of the same note, or in a place that is free.
                let theirs = self.asked.iter().position(|asked| asked.waiting && asked.note == e.note);
                let Some(place) = theirs.or_else(|| self.asked.iter().position(|asked| !asked.waiting)) else { return };
                let asked = &mut self.asked[place];
                (asked.waiting, asked.note) = (true, e.note);
                match char::from_u32(e.step as u32) {
                    Some(REVERSE) => asked.reverse = true,
                    Some(REPEAT) => asked.repeat = e.velocity as u32,
                    Some(OFFSET) => asked.offset = e.velocity as f64 / 256.0,
                    _ => {}
                }
            }
            NOTE_ON => {
                let asked = self.asked.iter_mut().find(|asked| asked.waiting && asked.note == e.note);
                let asked = asked.map(std::mem::take).unwrap_or_default();
                let slot = params[SLOT] as usize;
                let Some(sample) = samples.slot(slot) else { return };
                let cuts = sample.slices;
                let from_first = e.step - params[FIRST_NOTE].round() as i32;
                // A sample with no markers is one slice. Every note plays it: higher or lower
                // by as much as the note is above or below the first note.
                let (slice, higher) = match cuts.is_empty() {
                    true => (0, 2f64.powf(from_first as f64 / 12.0)),
                    false => match usize::try_from(from_first) {
                        Ok(slice) => (slice, 1.0),
                        Err(_) => return,
                    },
                };
                // The first slice starts where the sample does, and the last ends where it does.
                let start = if slice == 0 { 0 } else { cuts.get(slice - 1).map_or(sample.frames, |at| *at as usize) };
                let end = cuts.get(slice).map_or(sample.frames, |at| *at as usize).min(sample.frames);
                if start >= end {
                    return;
                }
                if params[CUT] > 0.5 {
                    self.voices.iter_mut().for_each(|voice| voice.cut = true);
                }
                let speed = sample.rate / self.rate * 2f64.powf(params[PITCH] as f64 / 12.0) * higher;
                let (start, end, frames) = (start as f64, end as f64, sample.frames as f64);
                let into = asked.offset * (end - start);
                let (speed, again) = (if asked.reverse { -speed } else { speed }, asked.repeat.saturating_sub(1));
                let on = params[PLAY_ON] > 0.5;
                let (faster, as_high) = speed_of(params[SPEED]);
                let fitted = !cuts.is_empty() && (params[SYNC] > 0.5 || params[QUANTIZE] > 0.5) || faster != as_high;
                // Fitted, its places are of the sample as it is played: backwards, from its end.
                let (plays, at) = match (fitted, asked.reverse) {
                    (true, true) => ((frames - end, frames - start), frames - end + into),
                    (true, false) => ((start, end), start + into),
                    (false, true) => ((start, end), end - 1.0 - into),
                    (false, false) => ((start, end), start + into),
                };
                let part = plays;
                let plays = match (on && again == 0, fitted) {
                    (true, true) => (plays.0, frames),
                    (true, false) => played_on(plays, speed, frames),
                    (false, _) => plays,
                };
                self.notes += 1;
                let voice = self.voices.iter_mut().min_by_key(|v| if v.sounding { v.started } else { 0 }).unwrap();
                *voice = Voice {
                    sounding: true,
                    note: e.note,
                    started: self.notes,
                    slot,
                    slice: plays,
                    at,
                    speed,
                    again,
                    on,
                    velocity: e.velocity,
                    place: Place::default(),
                    age: 0.0,
                    fade: 1.0,
                    cut: false,
                    fitted,
                    back: asked.reverse,
                    stretched: params[PRESERVE_PITCH] > 0.5 && !cuts.is_empty(),
                    higher,
                    stretch: Stretch::new(self.rate, 0.0),
                    in_step: true,
                    part,
                    run: at,
                };
            }
            NOTE_OFF if params[PLAY] == WHILE_HELD => {
                self.voices.iter_mut().filter(|v| v.note == e.note).for_each(|v| v.cut = true)
            }
            NOTE_CUT => self.voices.iter_mut().filter(|v| v.note == e.note).for_each(|v| v.cut = true),
            ALL_NOTES_OFF => self.voices.iter_mut().for_each(|v| v.cut = true),
            NOTE_VOLUME => self
                .voices
                .iter_mut()
                .filter(sounding)
                .filter(|v| v.note == e.note)
                .for_each(|v| v.velocity = e.velocity),
            NOTE_PAN => self
                .voices
                .iter_mut()
                .filter(sounding)
                .filter(|v| v.note == e.note)
                .for_each(|v| v.place.move_to(e.velocity)),
            _ => {}
        }
    }

    fn render(&mut self, left: &mut [f32], right: &mut [f32], params: &[f32], samples: &Samples, tempo: f64) {
        let rate = self.rate as f32;
        let gain = db_to_gain(params[VOLUME]);
        let (fade_in, fade_out) = (FADE_IN_MS * 0.001 * rate, FADE_OUT_MS * 0.001 * rate);
        let pan = approach(PAN_MS, rate);
        let higher = 2f64.powf(params[PITCH] as f64 / 12.0);
        let (faster, as_high) = speed_of(params[SPEED]);
        for voice in self.voices.iter_mut().filter(|v| v.sounding) {
            // The slot may have been emptied since the note began.
            let Some(sample) = samples.slot(voice.slot) else {
                voice.sounding = false;
                continue;
            };
            let (l, r) = (sample.channel(0), sample.channel(sample.channels - 1));
            let last = sample.frames as i64 - 1;
            let frames = sample.frames as f64;
            let beats = if params[BEATS] > 0.0 { params[BEATS] as f64 } else { beats_of(frames / sample.rate) };
            let beat = frames / beats;
            // A sample with no markers has no tempo that could be kept to.
            let whole = sample.slices.is_empty();
            let fit = Fit {
                cuts: sample.slices,
                frames,
                beat,
                grid: (!whole && params[QUANTIZE] > 0.5).then(|| PLACES[(params[GRID] as usize).min(PLACES.len() - 1)]),
                lasts: match !whole && params[SYNC] > 0.5 {
                    true => 60.0 / tempo * self.rate,
                    false => beat * self.rate / sample.rate,
                },
            };
            let high = higher * voice.higher;
            let hit = HIT_MS * 0.001 * sample.rate;
            let mut pace = fit.pace(voice.back, voice.part);
            for i in 0..left.len() {
                // The sample may be a shorter one than when the note began.
                let (mut start, mut end) = (voice.slice.0, voice.slice.1.min(frames));
                // Through the slice: it plays again, or it is over.
                if voice.at >= end || voice.at < start {
                    if voice.again == 0 || start >= end {
                        voice.sounding = false;
                        break;
                    }
                    voice.again -= 1;
                    (voice.at, voice.age) = (if !voice.fitted && voice.speed < 0.0 { end - 1.0 } else { start }, 0.0);
                    if voice.again == 0 && voice.on {
                        voice.slice = match voice.fitted {
                            true => (start, frames),
                            false => played_on(voice.slice, voice.speed, frames),
                        };
                        (start, end) = voice.slice;
                    }
                    if voice.fitted {
                        (voice.part, voice.run) = (fit.part(voice.back, voice.at), voice.at);
                        pace = fit.pace(voice.back, voice.part);
                        voice.stretch.jump(voice.at);
                    }
                } else if voice.fitted && voice.at >= voice.part.1 {
                    // The next slice of a voice that plays on: its hit is played from its marker.
                    voice.part = fit.part(voice.back, voice.at);
                    voice.run = voice.part.0;
                    pace = fit.pace(voice.back, voice.part);
                    voice.stretch.jump(voice.part.0);
                }
                if voice.cut {
                    voice.fade -= 1.0 / fade_out;
                }
                if voice.fade <= 0.0 {
                    voice.sounding = false;
                    break;
                }
                // How far it goes in a frame, and what is heard of the sample there.
                let (moves, heard) = match voice.fitted {
                    false => {
                        let (frame, part) = (voice.at as i64, voice.at.fract() as f32);
                        let around = [-1, 0, 1, 2].map(|d| (frame + d).clamp(0, last) as usize);
                        // A voice that plays as a tape does cannot start a stretch: the next note does.
                        let tape = if faster == as_high { faster } else { 1.0 };
                        (voice.speed * tape, [between(around.map(|j| l[j]), part), between(around.map(|j| r[j]), part)])
                    }
                    true => {
                        // How fast it goes through the slice, and at what pitch. What fits it
                        // to the tempo keeps its pitch or does not, and so does the speed
                        // that is set on top of that.
                        let (pace, step) = match voice.stretched {
                            true => (pace * faster, sample.rate / self.rate * high * as_high),
                            false => (pace * high * faster, pace * high * as_high),
                        };
                        let stretched = pace != step;
                        let short = hit + GRAIN_MS * 0.001 * self.rate * step;
                        let (bound, once) = (voice.part.1 as i64, voice.part.1 - voice.part.0 < short);
                        let back = voice.back;
                        // Stretched, nothing is heard of the slice after the one it is in: the
                        // hit of that slice comes when the voice gets there. A grain that runs
                        // past the end of its slice goes back from there, so that it does not
                        // click. A slice that plays once is silent after its end.
                        let sound = |frame: i64| {
                            let frame = match stretched && frame >= bound {
                                true if once => return [0.0; 2],
                                true => 2 * bound - 1 - frame,
                                false => frame,
                            };
                            let place = if back { last - frame } else { frame }.clamp(0, last) as usize;
                            [l[place], r[place]]
                        };
                        match stretched {
                            true => {
                                if !voice.in_step {
                                    (voice.in_step, voice.run) = (true, voice.at);
                                    voice.stretch.jump(voice.at);
                                }
                                // A slice of a loop that must be shorter is not squeezed: it
                                // plays as it is, and is cut off where the next begins. A
                                // sample with no markers has no next slice: it is squeezed.
                                let slow = match (once, whole) {
                                    (true, _) => step / pace,
                                    (false, true) => 1.0,
                                    (false, false) => (step / pace).min(1.0),
                                };
                                let at = voice.run + (voice.at - voice.run) * slow;
                                let within = (voice.part.0 + hit, voice.part.1);
                                (pace, voice.stretch.next_within(sound, step, at, pace * slow, within))
                            }
                            false => {
                                voice.in_step = false;
                                (pace, read(&sound, voice.at))
                            }
                        }
                    }
                };
                // It fades in from where it starts, and out towards the end it plays to.
                let to_go = if moves < 0.0 { voice.at - start } else { end - voice.at } / moves.abs();
                let edge = (voice.age / fade_in).min(to_go as f32 / fade_out).min(1.0);
                let level = voice.velocity * voice.fade * edge * gain;
                let sides = voice.place.next(pan);
                left[i] += heard[0] * level * sides[0];
                right[i] += heard[1] * level * sides[1];
                voice.at += moves;
                voice.age += 1.0;
            }
        }
    }
}
