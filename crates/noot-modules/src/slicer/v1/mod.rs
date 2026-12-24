use noot_dsp::{Place, approach, between, db_to_gain};
use noot_module_api::*;

const VOICES: usize = 8;
/// A slice fades in and out over this long, so that it never clicks.
const FADE_IN_MS: f32 = 0.5;
const FADE_OUT_MS: f32 = 2.0;
/// A sounding slice that is moved between left and right takes this long to get there.
const PAN_MS: f32 = 5.0;

pub const FIRST_NOTE: usize = 0;
pub const PITCH: usize = 1;
pub const PLAY: usize = 2;
pub const CUT: usize = 3;
pub const VOLUME: usize = 4;
pub const PLAY_ON: usize = 5;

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

#[derive(Clone, Copy, Default)]
struct Voice {
    sounding: bool,
    note: u32,
    started: u32,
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
        ])
        .sample_slots(1);
    const HELP: Help = Help::new(
        "Plays the slices of a drum loop as notes. Load a loop, open it in the sample editor and put in slice markers, by hand or found from the drum hits: each note from the first note up plays one slice. In the pattern editor the effect S0x plays the note x times in its row, and E0x plays the slice x times over. R00 plays it backwards, and Oxx starts it xx 256ths of the way in.",
        &[
            Str::new("The note that plays the first slice. The next note up plays the second, and so on."),
            Str::new("Plays every slice higher or lower, and so faster or slower."),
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
        ],
    );

    const LISTING: noot_module_api::Listing =
        noot_module_api::Listing::new(noot_module_api::group::SAMPLE_BASED).effects(&EFFECTS);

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
        for e in p.events {
            let to = (e.offset as usize).min(frames);
            self.render(&mut left[from..to], &mut right[from..to], p.params, &p.samples);
            self.event(e, p.params, &p.samples);
            from = to;
        }
        self.render(&mut left[from..], &mut right[from..], p.params, &p.samples);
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
                let Some(sample) = samples.slot(0) else { return };
                // The first slice starts where the sample does, and the last ends where it does.
                let Ok(slice) = usize::try_from(e.step - params[FIRST_NOTE].round() as i32) else { return };
                let cuts = sample.slices;
                let start = if slice == 0 { 0 } else { cuts.get(slice - 1).map_or(sample.frames, |at| *at as usize) };
                let end = cuts.get(slice).map_or(sample.frames, |at| *at as usize).min(sample.frames);
                if start >= end {
                    return;
                }
                if params[CUT] > 0.5 {
                    self.voices.iter_mut().for_each(|voice| voice.cut = true);
                }
                let speed = sample.rate / self.rate * 2f64.powf(params[PITCH] as f64 / 12.0);
                let (start, end) = (start as f64, end as f64);
                let into = asked.offset * (end - start);
                let (speed, again) = (if asked.reverse { -speed } else { speed }, asked.repeat.saturating_sub(1));
                let on = params[PLAY_ON] > 0.5;
                let plays =
                    if on && again == 0 { played_on((start, end), speed, sample.frames as f64) } else { (start, end) };
                self.notes += 1;
                let voice = self.voices.iter_mut().min_by_key(|v| if v.sounding { v.started } else { 0 }).unwrap();
                *voice = Voice {
                    sounding: true,
                    note: e.note,
                    started: self.notes,
                    slice: plays,
                    at: if asked.reverse { end - 1.0 - into } else { start + into },
                    speed,
                    again,
                    on,
                    velocity: e.velocity,
                    place: Place::default(),
                    age: 0.0,
                    fade: 1.0,
                    cut: false,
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

    fn render(&mut self, left: &mut [f32], right: &mut [f32], params: &[f32], samples: &Samples) {
        // The slot may have been emptied since the notes began.
        let Some(sample) = samples.slot(0) else {
            self.voices.iter_mut().for_each(|voice| voice.sounding = false);
            return;
        };
        let rate = self.rate as f32;
        let gain = db_to_gain(params[VOLUME]);
        let (fade_in, fade_out) = (FADE_IN_MS * 0.001 * rate, FADE_OUT_MS * 0.001 * rate);
        let pan = approach(PAN_MS, rate);
        let (l, r) = (sample.channel(0), sample.channel(sample.channels - 1));
        let last = sample.frames as i64 - 1;
        for voice in self.voices.iter_mut().filter(|v| v.sounding) {
            for i in 0..left.len() {
                // The sample may be a shorter one than when the note began.
                let (mut start, mut end) = (voice.slice.0, voice.slice.1.min(sample.frames as f64));
                // Through the slice: it plays again, or it is over.
                if voice.at >= end || voice.at < start {
                    if voice.again == 0 || start >= end {
                        voice.sounding = false;
                        break;
                    }
                    voice.again -= 1;
                    (voice.at, voice.age) = (if voice.speed < 0.0 { end - 1.0 } else { start }, 0.0);
                    if voice.again == 0 && voice.on {
                        voice.slice = played_on(voice.slice, voice.speed, sample.frames as f64);
                        (start, end) = voice.slice;
                    }
                }
                if voice.cut {
                    voice.fade -= 1.0 / fade_out;
                }
                if voice.fade <= 0.0 {
                    voice.sounding = false;
                    break;
                }
                // It fades in from where it starts, and out towards the end it plays to.
                let to_go = if voice.speed < 0.0 { voice.at - start } else { end - voice.at } / voice.speed.abs();
                let edge = (voice.age / fade_in).min(to_go as f32 / fade_out).min(1.0);
                let (whole, part) = (voice.at as i64, voice.at.fract() as f32);
                let around = [-1, 0, 1, 2].map(|d| (whole + d).clamp(0, last) as usize);
                let level = voice.velocity * voice.fade * edge * gain;
                let sides = voice.place.next(pan);
                left[i] += between(around.map(|j| l[j]), part) * level * sides[0];
                right[i] += between(around.map(|j| r[j]), part) * level * sides[1];
                voice.at += voice.speed;
                voice.age += 1.0;
            }
        }
    }
}
