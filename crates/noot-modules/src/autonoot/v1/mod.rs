//! Plays a recording of one voice with its notes put on new pitches. The program finds the notes
//! when the recording is loaded (`Process::voice`). What is done here is to say, for each moment,
//! which pitch each voice has, and to sing it (`noot_dsp::sing`).

use noot_dsp::found::note_of;
use noot_dsp::sing::{Singing, Want};
use noot_dsp::{Place, approach, db_to_gain};
use noot_module_api::voice::{self, PITCH, PUT_ON, SILENCED};
use noot_module_api::*;

pub const TUNED_BY: usize = 0;
pub const STARTS: usize = 1;
pub const HELD: usize = 2;
pub const CORRECT: usize = 3;
pub const SPEED: usize = 4;
pub const VIBRATO: usize = 5;
pub const DRIFT: usize = 6;
pub const SLIDES: usize = 7;
pub const SIZE: usize = 8;
pub const MOVE_ALL: usize = 9;
pub const BREATH: usize = 10;
pub const VOLUME: usize = 11;
pub const SUNG_AT: usize = 12;
pub const FOLLOW: usize = 13;
pub const FROM_BAR: usize = 14;
pub const SPLIT: usize = 15;

pub const BY_ITS_NOTES: f32 = 0.0;
pub const BY_A_PATTERN: f32 = 1.0;
pub const WITH_THE_PATTERN: f32 = 0.0;
pub const ON_A_NOTE: f32 = 1.0;
pub const NEAREST: f32 = 0.0;
pub const AS_SUNG: f32 = 1.0;
pub const SILENT: f32 = 2.0;

/// The effects of a note.
pub const GLIDE: char = noot_module_api::effect::SLIDE;
pub const JUMP: char = voice::BAR;
pub const PLACE: char = voice::PLACE;
pub const LET_GO: char = 'L';
const EFFECTS: [noot_module_api::Effect; 4] = [
    noot_module_api::effect::shared(GLIDE, "Slides to the note over xx 64ths of a beat: 40 is one beat"),
    noot_module_api::effect::shared(JUMP, "Goes on from bar xx of the recording: 01 is the first. It needs no note"),
    noot_module_api::Effect::new(
        PLACE,
        "Place",
        "Goes on from place xx, as marked on the page with the notes: 01 is the start. It needs no note",
    ),
    noot_module_api::Effect::new(LET_GO, "Let go", "From here on it is as it was sung, whatever the note is"),
];

/// The settings that the program draws the recording by: see `Part::voice`.
const SHOWN: [u32; 11] = [
    SPLIT as u32,
    SUNG_AT as u32,
    FROM_BAR as u32,
    FOLLOW as u32,
    TUNED_BY as u32,
    HELD as u32,
    CORRECT as u32,
    SPEED as u32,
    VIBRATO as u32,
    DRIFT as u32,
    SLIDES as u32,
];

const TUNED: [Str; 2] = [Str::new("its notes"), Str::new("a pattern")];
const START: [Str; 2] = [Str::new("with the pattern"), Str::new("on a note")];
const HOLDS: [Str; 3] = [Str::new("nearest in key"), Str::new("as sung"), Str::new("silent")];
const OFF_ON: [Str; 2] = [Str::new("off"), Str::new("on")];

const VOICES: usize = 8;
/// The notes of a pattern have the numbers of their tracks, which are below this.
const TRACKS: u32 = 1 << 16;
/// How often the pitch is worked out, in frames.
const STEP: usize = 16;
/// A voice comes in and goes out over this long.
const FADE_MS: f32 = 5.0;

/// The note a voice is held at.
#[derive(Clone, Copy)]
struct Held {
    note: u32,
    /// As the number of a note: 69 is 440 Hz.
    pitch: f32,
    let_go: bool,
}

#[derive(Clone, Copy, Default)]
struct Voicing {
    singing: Singing,
    held: Option<Held>,
    /// The pitch it is at on the way to its note. None before its first.
    now: Option<f32>,
    /// How long it takes to get to its note, in ms, where the note says so.
    glide: Option<f32>,
    velocity: f32,
    level: f32,
    place: Place,
    /// What the effects of its next note ask for.
    asked: Asked,
}

#[derive(Clone, Copy, Default)]
struct Asked {
    glide: Option<f32>,
    let_go: bool,
}

pub struct AutoNoot {
    rate: f32,
    voices: [Voicing; VOICES],
    /// Where in the recording it is, in frames of it.
    at: f64,
    /// How many beats ago the pattern started that plays it now, how long that is, and which
    /// of its tracks is the first for this module.
    pattern: Option<(f64, f64, u32)>,
    /// A note started the recording, and it plays on by itself.
    by_hand: bool,
    /// How far an effect has moved the place, in beats, and which time round of the pattern
    /// that was in.
    jumped: f64,
    round: i64,
    /// Where the next note has the recording go on from, in beats of it.
    jump: Option<f64>,
    /// The volume as it is now. None until the first sound, so that it is not faded in.
    gain: Option<f32>,
}

impl Module for AutoNoot {
    // Its first name was VocalNoot. Saved projects and presets go by the id, so that stays.
    const DESCRIPTOR: Descriptor = Descriptor::new("noot.vocalnoot", "AutoNoot")
        .outputs(&[Port::stereo("out")])
        .params(&[
            Param::switch("tuned by", &TUNED, 0),
            Param::switch("starts", &START, 0),
            Param::switch("no note", &HOLDS, 0),
            Param::new("correct", "", 0.0, 1.0, 0.0),
            Param::new("speed", "ms", 0.0, 500.0, 30.0),
            Param::new("vibrato", "", 0.0, 1.0, 1.0),
            Param::new("drift", "", 0.0, 1.0, 1.0),
            Param::new("slides", "", 0.0, 1.0, 1.0),
            Param::new("size", "", 0.0, 1.0, 0.5),
            Param::new("move all", "semitones", -24.0, 24.0, 0.0),
            Param::new("breath", "", 0.0, 1.0, 1.0),
            Param::new("volume", "dB", -60.0, 6.0, 0.0),
            Param::new("sung at", "bpm", 30.0, 300.0, 120.0),
            Param::switch("follow tempo", &OFF_ON, 1),
            Param::new("from bar", "", 1.0, 999.0, 1.0),
            Param::new("split notes", "", 0.0, 1.0, 0.5),
        ])
        .sample_slots(1);
    const HELP: Help = Help::new(
        "Plays a recording of one voice, or of one instrument that plays one note at a time, with its notes put on \
         new pitches. Load a recording and its notes are found. Then they can be moved to the nearest notes of the key (the knob correct), or one by one by hand (Edit notes, in the full view). Or a pattern can say what is sung: the recording plays along with the pattern, the words and their timing stay, \
         and each note is the pitch from there on. Each track is a voice of its own, so a second track sings the same \
         recording at another pitch, and so on: that gives a chord. The + Track button of the pattern editor adds one. The effect P goes on from a place that was marked \
         in the recording, and O from a bar of it. So a phrase can be sung again, or left out. The mouth keeps its size, so a voice that is moved still sounds like the same person. \
         Breath and sounds like s and t are never moved. Chords in a recording cannot be taken apart.",
        &[
            Str::new(
                "Its notes: the recording plays as it was sung, each note as far put right as Correct says, and the notes of the first track do nothing. A pattern: the notes of the first track, or the note keys, say which pitch it has. In both, each track after the first sings along at the pitch of its own notes.",
            ),
            Str::new(
                "With the pattern: row 00 is the start of the recording, and playing from any row plays the right place in it. On a note: the first note after a note off starts it from the top. While no pattern plays it, a note key starts it as well.",
            ),
            Str::new(
                "What is heard where the first track holds no note. Nearest: the nearest note of the key of the song, or the nearest of all twelve if no key is set. Or as it was sung, or nothing. The other tracks are heard only while they hold a note.",
            ),
            Str::new(
                "How far each note is moved to the nearest note of the key of the song, or of all twelve if no key is set. At 0 it is as it was sung. It is for a recording that is tuned by its notes.",
            ),
            Str::new(
                "How long the voice takes to get to a new note of the pattern. At 0 it is there at once, which is the hard, stepped sound. 80 ms or more sounds sung.",
            ),
            Str::new("How much of the vibrato is kept."),
            Str::new("How much is kept of the slow drift of the voice away from the middle of its note."),
            Str::new(
                "How much is kept of the slides between notes. A pattern that tunes it has slides of its own, by Speed, and leaves these out.",
            ),
            Str::new(
                "The size of the throat. The middle is as it was sung, lower is smaller. It does not change the pitch.",
            ),
            Str::new("Moves everything that is sung up or down."),
            Str::new("How loud the parts with no pitch are: breath, s, t and k."),
            Str::new("How loud the module is."),
            Str::new(
                "The tempo that the recording was sung at. It is set to the tempo of the song when a recording is loaded.",
            ),
            Str::new(
                "On: the recording is made faster or slower to keep to the tempo of the song, from the tempo it was sung at. Off: it plays at its own speed.",
            ),
            Str::new("The bar of the recording that it starts from."),
            Str::new("How readily a long sound is split into notes. Turn it up if two notes were taken for one."),
        ],
    );
    const LISTING: Listing = Listing::new(group::VOICE).effects(&EFFECTS);
    const PARTS: &'static [Part] = &[Part::voice("recording", &SHOWN)];
    const PRESETS: &'static [Preset] = &[
        Preset::new("As it was sung", &[]),
        Preset::new(
            "Put right, natural",
            &[Set::new(CORRECT, 1.0), Set::new(VIBRATO, 0.8), Set::new(DRIFT, 0.1), Set::new(SLIDES, 0.55)],
        ),
        Preset::new(
            "Put right, hard steps",
            &[
                Set::new(CORRECT, 1.0),
                Set::new(SPEED, 0.0),
                Set::new(VIBRATO, 0.0),
                Set::new(DRIFT, 0.0),
                Set::new(SLIDES, 0.0),
            ],
        ),
        Preset::new(
            "Tuned by a pattern, sung",
            &[Set::new(TUNED_BY, BY_A_PATTERN), Set::new(SPEED, 80.0), Set::new(VIBRATO, 0.8), Set::new(DRIFT, 0.2)],
        ),
        Preset::new(
            "Tuned by a pattern, hard steps",
            &[Set::new(TUNED_BY, BY_A_PATTERN), Set::new(SPEED, 0.0), Set::new(VIBRATO, 0.0), Set::new(DRIFT, 0.0)],
        ),
    ];

    fn new() -> Self {
        Self {
            rate: 48_000.0,
            voices: [Voicing::default(); VOICES],
            at: 0.0,
            pattern: None,
            by_hand: false,
            jumped: 0.0,
            round: 0,
            jump: None,
            gain: None,
        }
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.rate = sample_rate as f32;
    }

    fn process(&mut self, p: &mut Process) {
        let frames = p.frames;
        let (left, right) = p.outputs.port(0).split_at_mut(frames);
        left.fill(0.0);
        right.fill(0.0);
        let sample = p.samples.slot(0);
        let (Some(sample), Some(voice)) = (&sample, &p.voice) else {
            self.voices = [Voicing::default(); VOICES];
            return;
        };
        let own = sample.rate / self.rate as f64;
        let beats = p.song.tempo / (60.0 * self.rate as f64);
        let of_beat = match p.params[FOLLOW] > 0.5 {
            true => sample.rate * 60.0 / p.params[SUNG_AT] as f64,
            false => own / beats,
        };
        let set = Setting { p: p.params, sample, voice, scale: p.scale, own, of_beat, beats, bar: p.song.bar_length };
        // It is told again in each chunk for as long as a pattern plays it.
        let had_a_pattern = self.pattern.take().is_some();
        let mut from = 0;
        for e in p.events {
            let to = (e.offset as usize).min(frames);
            self.render(&mut left[from..to], &mut right[from..to], &set);
            self.event(e, &set);
            from = to;
        }
        self.render(&mut left[from..], &mut right[from..], &set);
        // The pattern is over. Its last notes ended while it still played.
        if had_a_pattern && self.pattern.is_none() {
            self.ended();
        }
        let (target, glide) = (db_to_gain(p.params[VOLUME]), approach(20.0, self.rate));
        let mut gain = self.gain.unwrap_or(target);
        for (left, right) in left.iter_mut().zip(right) {
            gain += (target - gain) * glide;
            *left *= gain;
            *right *= gain;
        }
        self.gain = Some(gain);
        if let Some(meter) = p.meters.first_mut() {
            let here = (self.at / sample.frames as f64) as f32;
            *meter = if self.is_playing(&set) && (0.0..1.0).contains(&here) { here } else { -1.0 };
        }
    }
}

/// What holds for a whole chunk.
struct Setting<'a> {
    p: &'a [f32],
    sample: &'a Sample<'a>,
    voice: &'a Voice<'a>,
    scale: Scale,
    /// How many frames of the recording make a frame at its own pitch, and how many a beat.
    own: f64,
    of_beat: f64,
    /// How many beats go by in a frame, and how many there are in a bar.
    beats: f64,
    bar: f64,
}

impl Setting<'_> {
    /// Where a bar of the recording is, in beats. The first is 1.
    fn bar(&self, number: f32) -> f64 {
        (number.round() as f64 - 1.0).max(0.0) * self.bar
    }

    /// Where an effect takes the recording, in beats of it: None if it has no such place.
    fn goes_to(&self, command: char, number: f32) -> Option<f64> {
        match command {
            JUMP => Some(self.bar(number)),
            PLACE => {
                let hop = voice::place(self.sample.slices, number as usize)? as f64 / self.voice.hop;
                Some(self.voice.heard(hop) * self.voice.hop / self.of_beat)
            }
            _ => None,
        }
    }

    /// The note of the key that is nearest to a pitch.
    fn nearest(&self, pitch: f32) -> f32 {
        let tuned = note_of(self.scale.a) - 69.0;
        self.scale.nearest(pitch - tuned).map_or(pitch, |step| step as f32 + tuned)
    }
}

impl AutoNoot {
    fn is_playing(&self, set: &Setting) -> bool {
        self.by_hand || (self.pattern.is_some() && set.p[STARTS] == WITH_THE_PATTERN)
    }

    /// Where the pattern has the recording, in frames of it.
    fn place(&mut self, (since, length, _): (f64, f64, u32), set: &Setting) -> f64 {
        let length = length.max(1e-3);
        let round = (since / length).floor() as i64;
        if round != self.round {
            (self.round, self.jumped) = (round, 0.0);
        }
        let from = set.bar(set.p[FROM_BAR]);
        // A recording that is tuned by its own notes plays on as its pattern goes round, and
        // starts again with the pattern once it is over.
        let lasts = set.sample.frames as f64 / set.of_beat - from;
        let rounds = if set.p[TUNED_BY] == BY_A_PATTERN { 1.0 } else { (lasts / length - 0.01).ceil().max(1.0) };
        (since.rem_euclid(length * rounds) + self.jumped + from) * set.of_beat
    }

    /// Goes on from somewhere else in the recording, in beats of it.
    fn jump(&mut self, to: f64, set: &Setting) {
        self.jumped += to - self.at / set.of_beat;
        self.at = to * set.of_beat;
    }

    /// The voice that a track of the pattern has.
    fn voice_of(&self, track: u32) -> usize {
        let first = self.pattern.map_or(0, |(.., first)| first);
        track.saturating_sub(first) as usize % VOICES
    }

    fn event(&mut self, e: &Event, set: &Setting) {
        let mine = |voice: &&mut Voicing| voice.held.is_some_and(|held| held.note == e.note);
        match e.kind {
            PATTERN_AT => {
                let now = (e.pitch, e.velocity as f64, e.note);
                self.pattern = Some(now);
                if e.step == 1 {
                    self.jumped = 0.0;
                }
                if set.p[STARTS] == WITH_THE_PATTERN {
                    self.by_hand = false;
                    self.at = self.place(now, set);
                }
            }
            SONG_AT => (self.by_hand, self.jumped) = (false, 0.0),
            NOTE_EFFECT => match char::from_u32(e.step as u32) {
                Some(GLIDE) => {
                    let glide = e.velocity as f64 / 64.0 / set.beats / self.rate as f64 * 1e3;
                    self.voices[self.voice_of(e.note)].asked.glide = Some(glide as f32);
                }
                Some(LET_GO) => self.voices[self.voice_of(e.note)].asked.let_go = true,
                Some(command) => self.jump = set.goes_to(command, e.velocity).or(self.jump),
                None => {}
            },
            ROW_EFFECT => {
                if let Some(to) = char::from_u32(e.step as u32).and_then(|command| set.goes_to(command, e.velocity)) {
                    self.jump(to + e.pitch, set);
                }
            }
            NOTE_ON => self.note_on(e, set),
            NOTE_OFF | NOTE_CUT => {
                self.voices.iter_mut().filter(mine).for_each(|voice| voice.held = None);
                self.ended();
            }
            ALL_NOTES_OFF => {
                self.voices.iter_mut().for_each(|voice| voice.held = None);
                self.ended();
            }
            NOTE_VOLUME => self.voices.iter_mut().filter(mine).for_each(|voice| voice.velocity = e.velocity),
            NOTE_PAN => self.voices.iter_mut().filter(mine).for_each(|voice| voice.place.move_to(e.velocity)),
            _ => {}
        }
    }

    /// What a key started ends with the last key, unless a pattern plays on.
    fn ended(&mut self) {
        if self.pattern.is_none() && self.voices.iter().all(|voice| voice.held.is_none()) {
            self.by_hand = false;
        }
    }

    fn note_on(&mut self, e: &Event, set: &Setting) {
        // Each track has a voice of its own. A key that is played takes the first voice over,
        // and the next key that is held with it has the next that is free. The first voice of a
        // recording that is tuned by its own notes is not for a key to move.
        let moves = set.p[TUNED_BY] == BY_A_PATTERN || self.pattern.is_none();
        let by_key = |voice: &Voicing| voice.held.is_some_and(|held| held.note >= TRACKS);
        let n = match e.note < TRACKS {
            true => self.voice_of(e.note),
            false if moves && !by_key(&self.voices[0]) => 0,
            false => (1..VOICES).rev().find(|n| self.voices[*n].held.is_none()).unwrap_or(0),
        };
        let silent = self.voices.iter().all(|voice| voice.held.is_none());
        if silent && (self.pattern.is_none() || set.p[STARTS] == ON_A_NOTE) {
            self.by_hand = true;
            self.at = set.bar(set.p[FROM_BAR]) * set.of_beat;
        }
        if let Some(to) = self.jump.take() {
            self.jump(to, set);
        }
        let voice = &mut self.voices[n];
        // A note that follows straight on from the one before goes on from its pitch.
        if n > 0 && voice.level <= 0.0 {
            voice.place = Place::default();
        }
        let Asked { glide, let_go } = std::mem::take(&mut voice.asked);
        voice.held = Some(Held { note: e.note, pitch: note_of(e.pitch), let_go });
        (voice.glide, voice.velocity) = (glide, e.velocity);
    }

    fn render(&mut self, left: &mut [f32], right: &mut [f32], set: &Setting) {
        if left.is_empty() {
            return;
        }
        let plays = self.is_playing(set);
        let speed = set.of_beat * set.beats;
        let (length, fade) = (set.sample.frames, 1.0 / (FADE_MS * 0.001 * self.rate));
        let sides = [0, set.sample.channels - 1].map(|side| set.sample.channel(side));
        let sound = |frame: i64| match usize::try_from(frame) {
            Ok(frame) if frame < length => sides.map(|side| side[frame]),
            _ => [0.0; 2],
        };
        let pan = approach(5.0, self.rate);
        let by_pattern = set.p[TUNED_BY] == BY_A_PATTERN;
        for (n, voice) in self.voices.iter_mut().enumerate() {
            let heard = plays
                && match voice.held {
                    Some(_) => true,
                    None => n == 0 && (!by_pattern || set.p[HELD] != SILENT),
                };
            if !heard && voice.level <= 0.0 {
                (voice.singing, voice.now) = (Singing::default(), None);
                continue;
            }
            let velocity = if voice.held.is_some() { voice.velocity } else { 1.0 };
            let mut want = Want { at: 0.0, speed, own: set.own, higher: None, smaller: 1.0, level: 0.0 };
            for (i, (left, right)) in left.iter_mut().zip(&mut *right).enumerate() {
                if i % STEP == 0 {
                    let (hop, faster) = set.voice.heard_at((self.at + i as f64 * speed) / set.voice.hop);
                    want = voice.wants(hop * set.voice.hop, speed * faster, n == 0, set, self.rate);
                }
                let out = voice.singing.next(sound, set.voice.marks, self.rate as f64, &want);
                want.at += want.speed;
                let target = if heard { velocity } else { 0.0 };
                voice.level += (target - voice.level).clamp(-fade, fade);
                let place = voice.place.next(pan);
                *left += out[0] * voice.level * place[0];
                *right += out[1] * voice.level * place[1];
            }
        }
        self.at += left.len() as f64 * speed;
    }
}

impl Voicing {
    /// How it is to sing at a place in the recording.
    fn wants(&mut self, at: f64, speed: f64, first: bool, set: &Setting, rate: f32) -> Want {
        let (p, voice) = (set.p, set.voice);
        let hop = (at / voice.hop).max(0.0) as usize;
        let smaller = 2f64.powf((0.5 - p[SIZE] as f64) * 1.3);
        let plain = Want { at, speed, own: set.own, higher: None, smaller, level: p[BREATH] };
        let Some(sung) = voice.pitch.get(hop).copied().filter(|pitch| *pitch > 0.0) else { return plain };
        // The pitch goes on smoothly to the next hop. It is that of the middle of a hop, so it
        // is read a little early here. A turn of the wave is heard a little after it is started,
        // which makes up for that.
        let (next, along) = (voice.pitch.get(hop + 1).copied().unwrap_or(0.0), (at / voice.hop).fract() as f32);
        let exact = if next > 0.0 { sung + (next - sung) * along } else { sung };
        let pitch = match voice.note_at(hop) {
            Some(note) if note[PUT_ON] == SILENCED => return Want { level: 0.0, ..plain },
            Some(note) => {
                let middle = note[PITCH] as f32;
                // Up to the last hop of the note, its lines go on smoothly too.
                let inside = next > 0.0 && ((hop + 1) as f64) < note[voice::END];
                let on =
                    |line: &[f32]| if inside { line[hop] + (line[hop + 1] - line[hop]) * along } else { line[hop] };
                let (sung, drift, slide) = (on(voice.pitch), on(voice.drift), on(voice.slide));
                // A note can have settings of its own.
                let keeps = |own: usize, setting: usize| if note[own] >= 0.0 { note[own] as f32 } else { p[setting] };
                let (vibrato, drifts) = (keeps(voice::VIBRATO, VIBRATO), keeps(voice::DRIFT, DRIFT));
                let vibrato = (sung - middle - drift - slide) * vibrato + drift * drifts;
                if p[TUNED_BY] == BY_A_PATTERN || !first {
                    let to = match self.held.filter(|held| !held.let_go) {
                        Some(held) => Some(held.pitch),
                        // One that was let go of dies away at its note.
                        None if !first && self.held.is_none() => self.now,
                        None if first && self.held.is_none() && p[HELD] != AS_SUNG => Some(set.nearest(middle)),
                        None => None,
                    };
                    match to {
                        Some(to) => {
                            let glide = approach(self.glide.unwrap_or(p[SPEED]), rate / STEP as f32);
                            let now = self.now.get_or_insert(to);
                            *now += (to - *now) * glide;
                            *now + vibrato
                        }
                        None => {
                            self.now = Some(sung);
                            exact
                        }
                    }
                } else {
                    let to = match note[PUT_ON] {
                        put_on if put_on >= 0.0 => put_on as f32,
                        _ => middle + (set.nearest(middle) - middle) * p[CORRECT],
                    };
                    // With all of it kept, it is the very pitch that was sung.
                    exact - sung + to + vibrato + slide * keeps(voice::SLIDES, SLIDES)
                }
            }
            None => exact,
        };
        let higher = 2f64.powf((pitch + p[MOVE_ALL] - exact) as f64 / 12.0).clamp(0.25, 4.0);
        Want { higher: Some(higher), level: 1.0, ..plain }
    }
}
