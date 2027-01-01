//! A drum machine that plays recorded drums. It has five kits inside it. Which drum a note
//! plays goes by the name of the note, as in the drum synth: C is the kick, C sharp the
//! rimshot, D the snare, D sharp the clap, F the low tom, F sharp the closed hat, G the
//! middle tom, G sharp the cowbell, A the high tom and A sharp the open hat. E is one more
//! piece of percussion and B is the cymbal. The notes from C-5 up play the second set of a
//! kit, where it has one.
//!
//! The sounds are in `kits/`, one file for a kit. `kits/README.md` says where each one is from.

use noot_dsp::{CUT_MS, PAN_MS};
use noot_dsp::{Place, approach, between, db_to_gain};
use noot_module_api::*;
use std::sync::OnceLock;

pub const KICK_PITCH: usize = 0;
pub const KICK_DECAY: usize = 1;
pub const KICK_LEVEL: usize = 2;
pub const SNARE_PITCH: usize = 3;
pub const SNARE_DECAY: usize = 4;
pub const SNARE_LEVEL: usize = 5;
pub const HAT_PITCH: usize = 6;
pub const HAT_DECAY: usize = 7;
pub const OPEN_HAT_DECAY: usize = 8;
pub const HAT_LEVEL: usize = 9;
pub const CLAP_PITCH: usize = 10;
pub const CLAP_DECAY: usize = 11;
pub const CLAP_LEVEL: usize = 12;
pub const TOM_PITCH: usize = 13;
pub const TOM_DECAY: usize = 14;
pub const TOM_LEVEL: usize = 15;
pub const RIM_PITCH: usize = 16;
pub const RIM_DECAY: usize = 17;
pub const RIM_LEVEL: usize = 18;
pub const COWBELL_PITCH: usize = 19;
pub const COWBELL_DECAY: usize = 20;
pub const COWBELL_LEVEL: usize = 21;
pub const PERCUSSION_PITCH: usize = 22;
pub const PERCUSSION_DECAY: usize = 23;
pub const PERCUSSION_LEVEL: usize = 24;
pub const CYMBAL_PITCH: usize = 25;
pub const CYMBAL_DECAY: usize = 26;
pub const CYMBAL_LEVEL: usize = 27;
pub const KIT: usize = 28;
pub const VOLUME: usize = 29;

pub const ANALOG_1980: f32 = 0.0;
pub const ANALOG_1981: f32 = 1.0;
pub const RHYTHM_BOX_1978: f32 = 2.0;
pub const MODERN_ANALOG: f32 = 3.0;
pub const ACOUSTIC: f32 = 4.0;
const KITS: [Str; 5] = [
    Str::new("analog 1980"),
    Str::new("analog 1981"),
    Str::new("rhythm box 1978"),
    Str::new("modern analog"),
    Str::new("acoustic"),
];

/// The steps, in an octave, of the note that names each drum.
pub const KICK: i32 = 0;
pub const RIMSHOT: i32 = 1;
pub const SNARE: i32 = 2;
pub const CLAP: i32 = 3;
pub const PERCUSSION: i32 = 4;
pub const LOW_TOM: i32 = 5;
pub const CLOSED_HAT: i32 = 6;
pub const MID_TOM: i32 = 7;
pub const COWBELL: i32 = 8;
pub const HIGH_TOM: i32 = 9;
pub const OPEN_HAT: i32 = 10;
pub const CYMBAL: i32 = 11;
/// The notes from this one up play the second set of a kit: C-5.
pub const SECOND_SET: i32 = 72;

/// The settings of the piece that each step plays: its pitch, how long it rings, and its level.
const SETTINGS: [[usize; 3]; 12] = [
    [KICK_PITCH, KICK_DECAY, KICK_LEVEL],
    [RIM_PITCH, RIM_DECAY, RIM_LEVEL],
    [SNARE_PITCH, SNARE_DECAY, SNARE_LEVEL],
    [CLAP_PITCH, CLAP_DECAY, CLAP_LEVEL],
    [PERCUSSION_PITCH, PERCUSSION_DECAY, PERCUSSION_LEVEL],
    [TOM_PITCH, TOM_DECAY, TOM_LEVEL],
    [HAT_PITCH, HAT_DECAY, HAT_LEVEL],
    [TOM_PITCH, TOM_DECAY, TOM_LEVEL],
    [COWBELL_PITCH, COWBELL_DECAY, COWBELL_LEVEL],
    [TOM_PITCH, TOM_DECAY, TOM_LEVEL],
    [HAT_PITCH, OPEN_HAT_DECAY, HAT_LEVEL],
    [CYMBAL_PITCH, CYMBAL_DECAY, CYMBAL_LEVEL],
];

/// The frames a second of every kit file, and the silence between two pieces in it, in
/// frames (`kits/make.py`).
const FILE_RATE: f64 = 44_100.0;
const GAP: usize = 2048;
/// A note that is played softer than this plays the soft recording of a piece, where the
/// kit has one.
const SOFT_BELOW: f32 = 0.5;
/// With "decay" at this, the top of its range, a piece rings as it was recorded.
const AS_RECORDED_MS: f32 = 4000.0;
/// How long a note takes to become as loud as its new volume, in ms.
const VOLUME_MS: f32 = 5.0;
const VOICES: usize = 24;

/// The file of a kit: its sound, and the name and the length in frames of each piece in it.
struct File {
    sound: &'static [u8],
    list: &'static str,
}

macro_rules! file {
    ($name:literal) => {
        File {
            sound: include_bytes!(concat!("../../../kits/", $name, ".ogg")),
            list: include_str!(concat!("../../../kits/", $name, ".txt")),
        }
    };
}

/// One note of a kit: the set and the step that play it, the name of its piece in the file,
/// and how many semitones above its recording it plays. A kit with no middle tom plays its
/// low tom higher.
type Note = (usize, i32, &'static str, f32);

const FILES: [(File, &[Note]); 5] = [
    (
        file!("analog-1980"),
        &[
            (0, KICK, "kick", 0.0),
            (0, RIMSHOT, "rimshot", 0.0),
            (0, SNARE, "snare", 0.0),
            (0, CLAP, "clap", 0.0),
            (0, PERCUSSION, "clave", 0.0),
            (0, LOW_TOM, "low-tom", 0.0),
            (0, CLOSED_HAT, "closed-hat", 0.0),
            (0, MID_TOM, "mid-tom", 0.0),
            (0, COWBELL, "cowbell", 0.0),
            (0, HIGH_TOM, "high-tom", 0.0),
            (0, OPEN_HAT, "open-hat", 0.0),
            (0, CYMBAL, "cymbal", 0.0),
            (1, PERCUSSION, "maracas", 0.0),
            (1, LOW_TOM, "low-conga", 0.0),
            (1, MID_TOM, "mid-conga", 0.0),
            (1, HIGH_TOM, "high-conga", 0.0),
        ],
    ),
    (
        file!("analog-1981"),
        &[
            (0, KICK, "kick", 0.0),
            (0, SNARE, "snare", 0.0),
            (0, CLAP, "clap", 0.0),
            // As in the drum synth, E plays the drum below it.
            (0, PERCUSSION, "clap", 0.0),
            (0, LOW_TOM, "low-tom", 0.0),
            (0, CLOSED_HAT, "closed-hat", 0.0),
            (0, MID_TOM, "low-tom", 4.0),
            (0, HIGH_TOM, "high-tom", 0.0),
            (0, OPEN_HAT, "open-hat", 0.0),
            (0, CYMBAL, "cymbal", 0.0),
        ],
    ),
    (
        file!("rhythm-box-1978"),
        &[
            (0, KICK, "kick", 0.0),
            (0, RIMSHOT, "rimshot", 0.0),
            (0, SNARE, "snare", 0.0),
            (0, PERCUSSION, "clave", 0.0),
            (0, LOW_TOM, "low-conga", 0.0),
            (0, CLOSED_HAT, "hat", 0.0),
            (0, MID_TOM, "low-bongo", 0.0),
            (0, HIGH_TOM, "high-bongo", 0.0),
            (0, OPEN_HAT, "hat", 0.0),
            (0, CYMBAL, "cymbal", 0.0),
            (1, PERCUSSION, "maracas", 0.0),
        ],
    ),
    (
        file!("modern-analog"),
        &[
            (0, KICK, "kick", 0.0),
            (0, RIMSHOT, "rimshot", 0.0),
            (0, SNARE, "snare", 0.0),
            (0, CLAP, "clap", 0.0),
            (0, PERCUSSION, "maracas", 0.0),
            (0, LOW_TOM, "low-tom", 0.0),
            (0, CLOSED_HAT, "closed-hat", 0.0),
            (0, MID_TOM, "low-tom", 4.0),
            (0, HIGH_TOM, "high-tom", 0.0),
            (0, OPEN_HAT, "open-hat", 0.0),
            (0, CYMBAL, "cymbal", 0.0),
            (1, KICK, "kick-2", 0.0),
            (1, SNARE, "snare-2", 0.0),
            (1, CLAP, "clap-2", 0.0),
            (1, PERCUSSION, "tambourine", 0.0),
            (1, LOW_TOM, "low-conga", 0.0),
            (1, CLOSED_HAT, "closed-hat-2", 0.0),
            (1, MID_TOM, "high-conga", 0.0),
            (1, COWBELL, "tambourine-2", 0.0),
            (1, HIGH_TOM, "zap", 0.0),
            (1, OPEN_HAT, "open-hat-2", 0.0),
            (1, CYMBAL, "reverse-cymbal", 0.0),
        ],
    ),
    (
        file!("acoustic"),
        &[
            (0, KICK, "kick", 0.0),
            (0, SNARE, "snare", 0.0),
            (0, PERCUSSION, "pedal-hat", 0.0),
            (0, LOW_TOM, "low-tom", 0.0),
            (0, CLOSED_HAT, "closed-hat", 0.0),
            (0, MID_TOM, "mid-tom", 0.0),
            (0, COWBELL, "cowbell", 0.0),
            (0, HIGH_TOM, "high-tom", 0.0),
            (0, OPEN_HAT, "open-hat", 0.0),
            (0, CYMBAL, "cymbal", 0.0),
            (1, KICK, "heavy-kick", 0.0),
            (1, CYMBAL, "splash", 0.0),
        ],
    ),
];

/// What a note of a kit plays.
#[derive(Clone, Copy)]
struct Piece {
    /// The recording of a hard hit and of a soft one. A kit with one recording of the piece
    /// has it as both.
    hard: &'static [f32],
    soft: &'static [f32],
    /// How many frames of the recording it plays for each frame of the file.
    speed: f64,
    /// It is a hat: a hit on it stops every hat that sounds, as closing the pedal does.
    hat: bool,
}

/// The pieces of a kit, by the set and the step that play them.
type Kit = [[Option<Piece>; 12]; 2];

/// The kits, unpacked the first time a drum machine is made.
#[allow(clippy::disallowed_methods)]
fn kits() -> &'static [Kit; 5] {
    static UNPACKED: OnceLock<[Kit; 5]> = OnceLock::new();
    UNPACKED.get_or_init(|| {
        FILES.each_ref().map(|(file, notes)| {
            let mut decoder = vorbis_rs::VorbisDecoder::<&[u8]>::new(file.sound).expect("a kit file is Ogg Vorbis");
            let mut sound = Vec::new();
            while let Some(block) = decoder.decode_audio_block().expect("a kit file is whole") {
                sound.extend_from_slice(block.samples()[0]);
            }
            let sound: &'static [f32] = sound.leak();
            // Where each piece is in the sound, from the list of the lengths.
            let mut next = 0;
            let pieces: Vec<(&str, &'static [f32])> = file
                .list
                .lines()
                .map(|line| {
                    let (name, frames) = line.split_once(' ').expect("a piece has a name and a length");
                    let from = next;
                    next += frames.parse::<usize>().expect("a length is a number") + GAP;
                    (name, &sound[from..next - GAP])
                })
                .collect();
            let find = |name: &str| pieces.iter().find(|(piece, _)| *piece == name).map(|(_, frames)| *frames);
            let mut kit: Kit = [[None; 12]; 2];
            for &(set, step, name, semitones) in *notes {
                let hard = find(name).expect("the file has every piece of the kit");
                let soft = find(&[name, "-soft"].concat()).unwrap_or(hard);
                let speed = 2f64.powf(semitones as f64 / 12.0);
                kit[set][step as usize] = Some(Piece { hard, soft, speed, hat: name.contains("hat") });
            }
            kit
        })
    })
}

/// One piece that sounds.
#[derive(Clone, Copy, Default)]
struct Voice {
    /// What is left to play is not empty while the voice sounds.
    sound: &'static [f32],
    /// Where it has got to in the sound, in frames of the sound.
    at: f64,
    speed: f64,
    /// How loud it is now, and how loud it is on its way to be.
    velocity: f32,
    played: f32,
    /// What its decay has left of it, from 1 when it is hit.
    amp: f32,
    /// What its cut has left of it.
    fade: f32,
    cut: bool,
    place: Place,
    note: u32,
    /// The set and the step that it was hit with.
    set: usize,
    step: usize,
    hat: bool,
    started: u32,
}

/// What a level is multiplied by each frame to be 60 dB down after `ms`.
fn fall(ms: f32, rate: f32) -> f32 {
    (-6.908 / (ms * 0.001 * rate)).exp()
}

pub struct DrumMachine {
    rate: f32,
    kits: &'static [Kit; 5],
    voices: [Voice; VOICES],
    hits: u32,
    /// The volume as it is now. None until the first sound, so that the first hit is not faded in.
    gain: Option<f32>,
}

/// The settings that every piece of the kit has: its pitch, how long it rings, and its level.
const fn pitch(name: &'static str) -> Param {
    Param::new(name, "semitones", -12.0, 12.0, 0.0)
}

const fn decay(name: &'static str) -> Param {
    Param::new(name, "ms", 10.0, AS_RECORDED_MS, AS_RECORDED_MS).exponential()
}

const fn level(name: &'static str, level: f32) -> Param {
    Param::new(name, "", 0.0, 1.0, level)
}

impl Module for DrumMachine {
    const DESCRIPTOR: Descriptor =
        Descriptor::new("noot.drum_machine", "Drum machine").outputs(&[Port::stereo("out")]).params(&[
            pitch("kick pitch"),
            decay("kick decay"),
            level("kick level", 0.9),
            pitch("snare pitch"),
            decay("snare decay"),
            level("snare level", 0.8),
            pitch("hat pitch"),
            decay("hat decay"),
            decay("open hat decay"),
            level("hat level", 0.5),
            pitch("clap pitch"),
            decay("clap decay"),
            level("clap level", 0.7),
            pitch("tom pitch"),
            decay("tom decay"),
            level("tom level", 0.7),
            pitch("rimshot pitch"),
            decay("rimshot decay"),
            level("rimshot level", 0.6),
            pitch("cowbell pitch"),
            decay("cowbell decay"),
            level("cowbell level", 0.5),
            pitch("percussion pitch"),
            decay("percussion decay"),
            level("percussion level", 0.6),
            pitch("cymbal pitch"),
            decay("cymbal decay"),
            level("cymbal level", 0.5),
            Param::switch("kit", &KITS, 0),
            Param::new("volume", "dB", -60.0, 6.0, -6.0),
        ]);
    const HELP: Help = Help::new(
        "Five kits of recorded drums. The notes are those of the drum synth: C plays the kick, C sharp the rimshot, D the snare and D sharp the clap. F, G and A play the low, the middle and the high tom. F sharp plays the closed hat, G sharp the cowbell and A sharp the open hat. E plays one more piece of percussion and B the cymbal. The notes below C-5 play the first set of the kit. The notes from C-5 up play its second set: more drums, where the kit has them. A note that the kit has no drum for is silent. A hit on a hat stops a hat that rings.",
        &[
            Str::new("How far the kick is from the pitch it was recorded at. Lower is also slower."),
            Str::new("How long the kick rings. At the top, it rings as it was recorded."),
            Str::new("How loud the kick is."),
            Str::new("How far the snare is from the pitch it was recorded at."),
            Str::new("How long the snare rings. At the top, it rings as it was recorded."),
            Str::new("How loud the snare is."),
            Str::new("How far the hats are from the pitch they were recorded at."),
            Str::new("How long the closed hat rings. At the top, it rings as it was recorded."),
            Str::new("How long the open hat rings. At the top, it rings as it was recorded."),
            Str::new("How loud the hats are."),
            Str::new("How far the clap is from the pitch it was recorded at."),
            Str::new("How long the clap rings. At the top, it rings as it was recorded."),
            Str::new("How loud the clap is."),
            Str::new(
                "How far the toms are from the pitch they were recorded at. The congas and the bongos of a kit go with them.",
            ),
            Str::new("How long the toms ring. At the top, they ring as they were recorded."),
            Str::new("How loud the toms are."),
            Str::new("How far the rimshot is from the pitch it was recorded at."),
            Str::new("How long the rimshot rings. At the top, it rings as it was recorded."),
            Str::new("How loud the rimshot is."),
            Str::new("How far the cowbell is from the pitch it was recorded at."),
            Str::new("How long the cowbell rings. At the top, it rings as it was recorded."),
            Str::new("How loud the cowbell is."),
            Str::new(
                "How far the piece on E is from the pitch it was recorded at. The piece is a clave, maracas, a tambourine or a hat closed with the foot: it goes by the kit.",
            ),
            Str::new("How long the piece on E rings. At the top, it rings as it was recorded."),
            Str::new("How loud the piece on E is."),
            Str::new("How far the cymbal is from the pitch it was recorded at."),
            Str::new("How long the cymbal rings. At the top, it rings as it was recorded."),
            Str::new("How loud the cymbal is."),
            Str::new(
                "Which drums play. \"analog 1980\", \"analog 1981\" and \"modern analog\" are drum machines that work their sounds out. \"rhythm box 1978\" is an early drum machine with bongos and a conga. \"acoustic\" is a kit of real drums: a note played softly plays a drum that was hit softly.",
            ),
            Str::new("How loud the whole kit is."),
        ],
    );

    const LISTING: Listing = Listing::new(group::DRUMS);
    const PARTS: &'static [Part] = &[
        Part::group("kit", &[KIT as u32]),
        Part::group("kick", &[KICK_PITCH as u32, KICK_DECAY as u32, KICK_LEVEL as u32]),
        Part::group("snare", &[SNARE_PITCH as u32, SNARE_DECAY as u32, SNARE_LEVEL as u32]),
        Part::group("hat", &[HAT_PITCH as u32, HAT_DECAY as u32, OPEN_HAT_DECAY as u32, HAT_LEVEL as u32]),
        Part::group("clap", &[CLAP_PITCH as u32, CLAP_DECAY as u32, CLAP_LEVEL as u32]),
        Part::group("tom", &[TOM_PITCH as u32, TOM_DECAY as u32, TOM_LEVEL as u32]),
        Part::group("rimshot", &[RIM_PITCH as u32, RIM_DECAY as u32, RIM_LEVEL as u32]),
        Part::group("cowbell", &[COWBELL_PITCH as u32, COWBELL_DECAY as u32, COWBELL_LEVEL as u32]),
        Part::group("percussion", &[PERCUSSION_PITCH as u32, PERCUSSION_DECAY as u32, PERCUSSION_LEVEL as u32]),
        Part::group("cymbal", &[CYMBAL_PITCH as u32, CYMBAL_DECAY as u32, CYMBAL_LEVEL as u32]),
    ];

    fn new() -> Self {
        Self { rate: 48_000.0, kits: kits(), voices: [Voice::default(); VOICES], hits: 0, gain: None }
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.rate = sample_rate as f32;
    }

    fn process(&mut self, p: &mut Process) {
        let frames = p.frames;
        let (left, right) = p.outputs.port(0).split_at_mut(frames);
        left.fill(0.0);
        right.fill(0.0);
        let kit = &self.kits[(p.params[KIT].round() as usize).min(KITS.len() - 1)];
        let mut from = 0;
        for e in p.events {
            let to = (e.offset as usize).min(frames);
            self.render(&mut left[from..to], &mut right[from..to], p.params);
            self.event(e, kit);
            from = to;
        }
        self.render(&mut left[from..], &mut right[from..], p.params);

        let target = db_to_gain(p.params[VOLUME]);
        let glide = approach(20.0, self.rate);
        let mut gain = self.gain.unwrap_or(target);
        for (l, r) in left.iter_mut().zip(right) {
            gain += (target - gain) * glide;
            *l *= gain;
            *r *= gain;
        }
        self.gain = Some(gain);
    }
}

impl DrumMachine {
    fn event(&mut self, e: &Event, kit: &Kit) {
        let sounding = self.voices.iter_mut().filter(|voice| !voice.sound.is_empty());
        match e.kind {
            NOTE_ON => {
                let (set, step) = (usize::from(e.step >= SECOND_SET), e.step.rem_euclid(12) as usize);
                // A note of the second set that the kit has no piece for plays the first set.
                let Some(piece) = kit[set][step].or(kit[0][step]) else { return };
                // A piece that is hit again starts again, and a hit on a hat stops every hat.
                let stops = |voice: &Voice| (voice.set, voice.step) == (set, step) || piece.hat && voice.hat;
                sounding.filter(|voice| stops(voice)).for_each(|voice| voice.cut = true);
                self.hits += 1;
                let free = |voice: &&mut Voice| if voice.sound.is_empty() { 0 } else { voice.started };
                *self.voices.iter_mut().min_by_key(free).unwrap() = Voice {
                    sound: if e.velocity < SOFT_BELOW { piece.soft } else { piece.hard },
                    speed: piece.speed,
                    velocity: e.velocity,
                    played: e.velocity,
                    amp: 1.0,
                    fade: 1.0,
                    note: e.note,
                    set,
                    step,
                    hat: piece.hat,
                    started: self.hits,
                    ..Voice::default()
                };
            }
            // A drum is hit and left to ring: letting go of the key does nothing.
            NOTE_CUT => sounding.filter(|voice| voice.note == e.note).for_each(|voice| voice.cut = true),
            ALL_NOTES_OFF => sounding.for_each(|voice| voice.cut = true),
            NOTE_VOLUME => sounding.filter(|voice| voice.note == e.note).for_each(|voice| voice.played = e.velocity),
            NOTE_PAN => sounding.filter(|voice| voice.note == e.note).for_each(|voice| voice.place.move_to(e.velocity)),
            _ => {}
        }
    }

    /// Adds every piece that sounds into the two sides.
    fn render(&mut self, left: &mut [f32], right: &mut [f32], params: &[f32]) {
        let rate = self.rate;
        let (cut, pan, louder) = (1.0 / (CUT_MS * 0.001 * rate), approach(PAN_MS, rate), approach(VOLUME_MS, rate));
        for voice in self.voices.iter_mut().filter(|voice| !voice.sound.is_empty()) {
            let [pitch, decay, level] = SETTINGS[voice.step].map(|setting| params[setting]);
            let speed = voice.speed * FILE_RATE / rate as f64 * 2f64.powf(pitch as f64 / 12.0);
            let decay = if decay < AS_RECORDED_MS { fall(decay, rate) } else { 1.0 };
            let last = voice.sound.len() as i64 - 1;
            for (left, right) in left.iter_mut().zip(right.iter_mut()) {
                let whole = voice.at as i64;
                if whole > last || voice.fade <= 0.0 {
                    voice.sound = &[];
                    break;
                }
                // The four frames around the place. There is silence before and after the sound.
                let around = [-1, 0, 1, 2].map(|d| voice.sound.get((whole + d) as usize).copied().unwrap_or(0.0));
                voice.velocity += (voice.played - voice.velocity) * louder;
                let sound = between(around, voice.at.fract() as f32) * voice.amp * voice.fade * voice.velocity * level;
                let sides = voice.place.next(pan);
                *left += sound * sides[0];
                *right += sound * sides[1];
                voice.at += speed;
                voice.amp *= decay;
                if voice.cut {
                    voice.fade -= cut;
                }
            }
        }
    }
}
