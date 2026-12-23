use noot_dsp::stretch::{Stretch, read};
use noot_dsp::{Place, approach, db_to_gain};
pub use noot_module_api::clip::{BEATS, FIRST_NOTE, beats_of};
use noot_module_api::*;

pub const SLOTS: usize = 8;
const VOICES: usize = 8;
/// A clip that is cut, or that starts part of the way in, is faded over this long, so that it
/// never clicks.
const FADE_MS: f32 = 5.0;
/// A clip that is moved between left and right takes this long to get there.
const PAN_MS: f32 = 5.0;

pub const FIT: usize = 1;
pub const PLAY: usize = 2;
pub const START: usize = 3;
pub const CUT: usize = 4;
pub const PITCH: usize = 5;
pub const VOLUME: usize = 6;

pub const STRETCHED: f32 = 0.0;
pub const LIKE_A_TAPE: f32 = 1.0;
pub const NOT_FITTED: f32 = 2.0;
pub const ROUND: f32 = 0.0;
pub const ONCE: f32 = 1.0;
pub const FROM_ITS_START: f32 = 0.0;
pub const WITH_THE_SONG: f32 = 1.0;

/// The effect command of the pattern editor that starts a clip this many 256ths of the way in.
pub const OFFSET: char = noot_module_api::effect::OFFSET;
const EFFECTS: [noot_module_api::Effect; 1] =
    [noot_module_api::effect::shared(OFFSET, "Starts the clip part of the way in: 80 is half way")];

const FITS: [Str; 3] = [Str::new("stretch"), Str::new("tape"), Str::new("off")];
const PLAYS: [Str; 2] = [Str::new("round"), Str::new("once")];
const STARTS: [Str; 2] = [Str::new("from its start"), Str::new("with the song")];
const OFF_ON: [Str; 2] = [Str::new("off"), Str::new("on")];

const LASTS: &str = "How many beats the clip in this slot lasts. At 0 it is worked out from how long the clip is: 1, 2, \
4, 8 beats and so on, whichever makes its own tempo nearest to 120.";

#[derive(Clone, Copy, Default)]
struct Voice {
    sounding: bool,
    note: u32,
    started: u32,
    slot: usize,
    /// How far it has got, as times round: 1.5 is half way through the second.
    turns: f64,
    stretch: Stretch,
    velocity: f32,
    place: Place,
    /// The level that its fades have brought it to.
    fade: f32,
    cut: bool,
}

/// Plays clips in time with the song: each note from the first note up plays one slot.
pub struct Clip {
    rate: f64,
    voices: [Voice; VOICES],
    /// How far into its clip the next note starts, as a command of its row asks, and the note.
    offset: Option<(u32, f64)>,
    notes: u32,
}

impl Module for Clip {
    const DESCRIPTOR: Descriptor = Descriptor::new("noot.clip", "Clip player")
        .outputs(&[Port::stereo("out")])
        .params(&[
            Param::new("first note", "note", 0.0, 127.0, 60.0),
            Param::switch("fit", &FITS, 0),
            Param::switch("play", &PLAYS, 0),
            Param::switch("start", &STARTS, 0),
            Param::switch("cut", &OFF_ON, 1),
            Param::new("pitch", "semitones", -24.0, 24.0, 0.0),
            Param::new("volume", "dB", -60.0, 6.0, -6.0),
            Param::new("beats 1", "beats", 0.0, 256.0, 0.0),
            Param::new("beats 2", "beats", 0.0, 256.0, 0.0),
            Param::new("beats 3", "beats", 0.0, 256.0, 0.0),
            Param::new("beats 4", "beats", 0.0, 256.0, 0.0),
            Param::new("beats 5", "beats", 0.0, 256.0, 0.0),
            Param::new("beats 6", "beats", 0.0, 256.0, 0.0),
            Param::new("beats 7", "beats", 0.0, 256.0, 0.0),
            Param::new("beats 8", "beats", 0.0, 256.0, 0.0),
        ])
        .sample_slots(SLOTS as u32);
    const HELP: Help = Help::new(
        "Plays recorded loops and clips in time with the song, at its own pitch whatever the tempo is. Each note from \
         the first note up plays the clip of one slot. Each clip lasts a set number of beats. The number is worked out from the length of the clip, and can be changed beside its slot. Where a clip has loop points, set in the sample editor, the part \
         between them is the clip. In the pattern editor the effect Oxx starts a clip xx 256ths of the way in.",
        &[
            Str::new("The note that plays the first slot. The next note up plays the second, and so on."),
            Str::new(
                "Stretch: the clip keeps to the tempo of the song and keeps its pitch. Tape: it keeps to the tempo by being played faster or slower, and so higher or lower. Off: it plays as it was recorded, whatever the tempo is.",
            ),
            Str::new(
                "Round: the clip goes round and round until the note ends. Once: it plays to its end whatever the key does.",
            ),
            Str::new(
                "From its start: a note starts the clip from the beginning. With the song: the clip keeps its place in the song, as a loop that goes round from the start of the song. So a note that is played late is still in time.",
            ),
            Str::new("On: a new clip ends the one that is sounding. Off: they sound together."),
            Str::new(
                "Moves the clips up or down in pitch. They last as long. It does nothing to a clip that is fitted like a tape.",
            ),
            Str::new("How loud the module is."),
            Str::new(LASTS),
            Str::new(LASTS),
            Str::new(LASTS),
            Str::new(LASTS),
            Str::new(LASTS),
            Str::new(LASTS),
            Str::new(LASTS),
            Str::new(LASTS),
        ],
    );

    const LISTING: noot_module_api::Listing =
        noot_module_api::Listing::new(noot_module_api::group::SAMPLE_BASED).effects(&EFFECTS);

    fn new() -> Self {
        Self { rate: 48_000.0, voices: [Voice::default(); VOICES], offset: None, notes: 0 }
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
            self.render(&mut left[from..to], &mut right[from..to], p.params, &p.samples, p.song.tempo);
            let beat = p.song.beat + to as f64 * p.song.tempo / (60.0 * self.rate);
            self.event(e, p.params, &p.samples, beat);
            from = to;
        }
        self.render(&mut left[from..], &mut right[from..], p.params, &p.samples, p.song.tempo);
    }
}

/// How many beats the clip in a slot lasts.
fn lasts(sample: &Sample, set: f32) -> f64 {
    let (start, end) = sample.loop_points;
    if set > 0.0 { set as f64 } else { beats_of((end - start) as f64 / sample.rate) }
}

impl Clip {
    fn event(&mut self, e: &Event, params: &[f32], samples: &Samples, beat: f64) {
        let theirs = |v: &&mut Voice| v.sounding && !v.cut && v.note == e.note;
        match e.kind {
            NOTE_EFFECT if char::from_u32(e.step as u32) == Some(OFFSET) => {
                self.offset = Some((e.note, e.velocity as f64 / 256.0));
            }
            NOTE_ON => {
                let offset = self.offset.take().filter(|(note, _)| *note == e.note).map_or(0.0, |(_, share)| share);
                let slot = usize::try_from(e.step - params[FIRST_NOTE].round() as i32).ok().filter(|n| *n < SLOTS);
                let Some((slot, sample)) = slot.and_then(|slot| Some((slot, samples.slot(slot)?))) else { return };
                if params[CUT] > 0.5 {
                    self.voices.iter_mut().for_each(|voice| voice.cut = true);
                }
                let turns = match params[START] {
                    WITH_THE_SONG => (beat / lasts(&sample, params[BEATS + slot]) + offset).rem_euclid(1.0),
                    _ => offset,
                };
                self.notes += 1;
                let voice = self.voices.iter_mut().min_by_key(|v| if v.sounding { v.started } else { 0 }).unwrap();
                *voice = Voice {
                    sounding: true,
                    note: e.note,
                    started: self.notes,
                    slot,
                    turns,
                    stretch: Stretch::new(self.rate, (self.notes as usize % VOICES) as f64 / VOICES as f64),
                    velocity: e.velocity,
                    place: Place::default(),
                    // A clip that starts with a hit has all of it.
                    fade: if turns == 0.0 { 1.0 } else { 0.0 },
                    cut: false,
                };
            }
            NOTE_OFF if params[PLAY] == ROUND => self.voices.iter_mut().filter(theirs).for_each(|v| v.cut = true),
            NOTE_CUT => self.voices.iter_mut().filter(theirs).for_each(|v| v.cut = true),
            ALL_NOTES_OFF => self.voices.iter_mut().for_each(|v| v.cut = true),
            NOTE_VOLUME => self.voices.iter_mut().filter(theirs).for_each(|v| v.velocity = e.velocity),
            NOTE_PAN => self.voices.iter_mut().filter(theirs).for_each(|v| v.place.move_to(e.velocity)),
            _ => {}
        }
    }

    fn render(&mut self, left: &mut [f32], right: &mut [f32], params: &[f32], samples: &Samples, tempo: f64) {
        let gain = db_to_gain(params[VOLUME]);
        let fade = 1.0 / (FADE_MS * 0.001 * self.rate as f32);
        let pan = approach(PAN_MS, self.rate as f32);
        let (round, higher) = (params[PLAY] == ROUND, 2f64.powf(params[PITCH] as f64 / 12.0));
        for voice in self.voices.iter_mut().filter(|v| v.sounding) {
            // The slot may have been emptied since the note began.
            let Some(sample) = samples.slot(voice.slot) else {
                voice.sounding = false;
                continue;
            };
            let (start, end) = sample.loop_points;
            let length = (end - start) as i64;
            let sides = [0, sample.channels - 1].map(|side| &sample.channel(side)[start..end]);
            let sound = |frame: i64| {
                let frame = match (0..length).contains(&frame) {
                    true => frame,
                    false if round => frame.rem_euclid(length),
                    false => return [0.0; 2],
                };
                sides.map(|side| side[frame as usize])
            };
            // How much of the clip goes by in a frame, at the tempo of the song or at its own.
            let own = sample.rate / self.rate;
            let speed = match params[FIT] {
                NOT_FITTED => own * higher,
                _ => tempo / (60.0 * self.rate * lasts(&sample, params[BEATS + voice.slot])) * length as f64,
            };
            let stretched = params[FIT] == STRETCHED;
            for (left, right) in left.iter_mut().zip(&mut *right) {
                // It is over: faded out, or at its end.
                let to_go = (1.0 - voice.turns) * length as f64 / speed;
                voice.fade = if voice.cut { voice.fade - fade } else { (voice.fade + fade).min(1.0) };
                if voice.fade <= 0.0 && voice.cut || !round && to_go <= 0.0 {
                    voice.sounding = false;
                    break;
                }
                let edge = if round { 1.0 } else { (to_go as f32 * fade).min(1.0) };
                let at = voice.turns * length as f64;
                let out = match stretched {
                    true => voice.stretch.next(sound, own * higher, at, speed),
                    false => read(&sound, at),
                };
                let level = voice.velocity * voice.fade * edge * gain;
                let place = voice.place.next(pan);
                *left += out[0] * level * place[0];
                *right += out[1] * level * place[1];
                voice.turns += speed / length as f64;
            }
        }
    }
}
