//! A granular synth. A note is a cloud of many tiny pieces of the sample in its slot, taken
//! from around one place in it. The place can stay where it is, so that a moment of the
//! sample is held for as long as the key is, or move through it at any speed: the pitch is
//! that of the note either way.

use noot_dsp::{CUT_MS, PAN_MS};
use noot_dsp::{Envelope, Place, Shape, approach, between, db_to_gain, semitones};
use noot_module_api::*;
use std::f32::consts::TAU;

const VOICES: usize = 8;
/// The most pieces of one note that sound at once.
const PIECES: usize = 16;

pub const POSITION: usize = 0;
pub const TRAVEL: usize = 1;
pub const SIZE: usize = 2;
pub const DENSITY: usize = 3;
pub const SCATTER: usize = 4;
pub const DETUNE: usize = 5;
pub const SPREAD: usize = 6;
pub const BACKWARDS: usize = 7;
pub const ROOT: usize = 8;
pub const PITCH: usize = 9;
pub const ATTACK: usize = 10;
pub const DECAY: usize = 11;
pub const SUSTAIN: usize = 12;
pub const RELEASE: usize = 13;
pub const VOLUME: usize = 14;

/// One piece of the sample, which fades in and out again as it plays.
#[derive(Clone, Copy, Default)]
struct Piece {
    /// How many frames of it are still to play. 0 for a place with no piece in it.
    to_go: u32,
    /// Where in the sample it is read, and how far that moves in a frame: below 0 for a piece
    /// that plays backwards.
    at: f64,
    step: f64,
    /// A point that goes once round a circle while the piece plays, and how far it turns in a
    /// frame. The piece is as loud as the point is far from where it began.
    turn: [f32; 2],
    by: [f32; 2],
    sides: [f32; 2],
}

#[derive(Clone, Copy, Default)]
struct Voice {
    note: u32,
    held: bool,
    /// Counts up with every note, so the oldest voice can be found.
    started: u32,
    /// How many times faster than at the root note the sample is read.
    speed: f64,
    velocity: f32,
    place: Place,
    amp: Envelope,
    /// How far the place in the sample has moved since the note began, in seconds of it.
    travelled: f64,
    /// How many frames there are to the next piece. None until the first.
    wait: Option<f32>,
    pieces: [Piece; PIECES],
    /// Each note has chances of its own, so they do not hang on the notes beside it.
    luck: u32,
    fade: f32,
    cut: bool,
}

pub struct Granular {
    rate: f64,
    voices: [Voice; VOICES],
    notes: u32,
    /// The volume as it is now. None until the first sound, so that it is not faded in.
    gain: Option<f32>,
}

impl Module for Granular {
    const DESCRIPTOR: Descriptor =
        Descriptor::new("noot.granular", "Granular synth").outputs(&[Port::stereo("out")]).sample_slots(1).params(&[
            Param::new("position", "", 0.0, 1.0, 0.25),
            Param::new("travel", "", -2.0, 2.0, 0.0),
            Param::new("size", "ms", 5.0, 500.0, 90.0).exponential(),
            Param::new("density", "pieces", 1.0, PIECES as f32, 6.0),
            Param::new("scatter", "ms", 0.0, 1000.0, 40.0),
            Param::new("detune", "cents", 0.0, 1200.0, 8.0),
            Param::new("spread", "", 0.0, 1.0, 0.6),
            Param::new("backwards", "", 0.0, 1.0, 0.0),
            Param::new("root note", "note", 0.0, 127.0, 60.0),
            Param::new("pitch", "semitones", -24.0, 24.0, 0.0),
            Param::new("attack", "ms", 0.5, 5000.0, 20.0).exponential(),
            Param::new("decay", "ms", 1.0, 5000.0, 200.0).exponential(),
            Param::new("sustain", "", 0.0, 1.0, 1.0),
            Param::new("release", "ms", 1.0, 10_000.0, 400.0).exponential(),
            Param::new("volume", "dB", -60.0, 6.0, -9.0),
        ]);
    const HELP: Help = Help::new(
        "Each note is a cloud of many tiny pieces of the sample in its slot, taken from around one place in it. With \
travel at 0 the place stays still, and a moment of the sample is held for as long as the key is. Move the position \
with a modulator or a pattern to play the sample by hand. Where the sample has loop points, set in the sample editor, \
only the part between them is used.",
        &[
            Str::new("Where in the sample the pieces are taken from: 0 is its start and 1 its end."),
            Str::new(
                "How fast the place moves through the sample while a note is held: 0 stays, 1 goes as fast as it was recorded, and below 0 goes back. At the end it goes round to the start. The pitch stays that of the note.",
            ),
            Str::new("How long each piece is. Short ones buzz, and long ones keep more of the sample as it was."),
            Str::new("How many pieces of a note sound at once. With 1 there is a gap between them."),
            Str::new(
                "How far from the place each piece can be taken, at random. At 0 they all come from the same place.",
            ),
            Str::new("How far out of tune each piece can be, at random."),
            Str::new("How far to the left or the right each piece can be, at random."),
            Str::new("How many of the pieces are played backwards: 0 is none and 1 is all."),
            Str::new("The note that plays the sample at the pitch it was recorded at."),
            Str::new("Moves every note up or down in pitch."),
            Str::new("How long a note takes to reach full volume."),
            Str::new("How long it then takes to fall to the sustain level."),
            Str::new("The level a held note settles at."),
            Str::new("How long a note takes to die away after its key is let go."),
            Str::new("How loud the module is."),
        ],
    );
    const LISTING: Listing = Listing::new(group::SAMPLE_BASED);
    const PARTS: &'static [Part] = &[
        Part::place("where the pieces come from", &[POSITION as u32, SCATTER as u32]),
        Part::group(
            "where the pieces come from",
            &[POSITION as u32, SCATTER as u32, TRAVEL as u32, SIZE as u32, DENSITY as u32, BACKWARDS as u32],
        ),
        Part::envelope("volume envelope", &[ATTACK as u32, DECAY as u32, SUSTAIN as u32, RELEASE as u32]),
        Part::group("volume envelope", &[ATTACK as u32, DECAY as u32, SUSTAIN as u32, RELEASE as u32]),
    ];
    const PRESETS: &'static [Preset] = &[
        Preset::new(
            "Frozen moment",
            &[
                Set::new(SIZE, 200.0),
                Set::new(DENSITY, 12.0),
                Set::new(SCATTER, 60.0),
                Set::new(ATTACK, 400.0),
                Set::new(RELEASE, 1500.0),
            ],
        ),
        Preset::new(
            "Slow walk",
            &[
                Set::new(POSITION, 0.0),
                Set::new(TRAVEL, 0.2),
                Set::new(SIZE, 120.0),
                Set::new(DENSITY, 8.0),
                Set::new(SCATTER, 15.0),
                Set::new(DETUNE, 0.0),
                Set::new(RELEASE, 600.0),
            ],
        ),
        Preset::new(
            "Dust",
            &[
                Set::new(SIZE, 25.0),
                Set::new(DENSITY, 1.0),
                Set::new(SCATTER, 800.0),
                Set::new(DETUNE, 30.0),
                Set::new(SPREAD, 1.0),
                Set::new(BACKWARDS, 0.5),
            ],
        ),
        Preset::new(
            "Swarm",
            &[
                Set::new(SIZE, 150.0),
                Set::new(DENSITY, 16.0),
                Set::new(SCATTER, 250.0),
                Set::new(DETUNE, 60.0),
                Set::new(SPREAD, 1.0),
                Set::new(ATTACK, 800.0),
                Set::new(RELEASE, 2500.0),
            ],
        ),
    ];

    fn new() -> Self {
        Self { rate: 48_000.0, voices: [Voice::default(); VOICES], notes: 0, gain: None }
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.rate = sample_rate;
    }

    fn process(&mut self, p: &mut Process) {
        let frames = p.frames;
        let (left, right) = p.outputs.port(0).split_at_mut(frames);
        left.fill(0.0);
        right.fill(0.0);
        let sample = p.samples.slot(0);
        let mut from = 0;
        for e in p.events {
            let to = (e.offset as usize).min(frames);
            self.render(&mut left[from..to], &mut right[from..to], p.params, sample.as_ref());
            self.event(e, p.params);
            from = to;
        }
        self.render(&mut left[from..], &mut right[from..], p.params, sample.as_ref());

        let target = db_to_gain(p.params[VOLUME]);
        let glide = approach(20.0, self.rate as f32);
        let mut gain = self.gain.unwrap_or(target);
        for (l, r) in left.iter_mut().zip(right) {
            gain += (target - gain) * glide;
            *l *= gain;
            *r *= gain;
        }
        self.gain = Some(gain);
        // Where the newest note has got to in the sample, for the full view to show.
        if let Some((reads, sample)) = p.meters.first_mut().zip(sample) {
            let newest = self.voices.iter().filter(|voice| !voice.amp.idle()).max_by_key(|voice| voice.started);
            let cloud = Cloud::new(p.params, &sample, self.rate);
            *reads = cloud.place(newest.map_or(0.0, |voice| voice.travelled)) as f32;
        }
    }
}

/// A number from 0 up to 1.
fn chance(luck: &mut u32) -> f32 {
    *luck ^= *luck << 13;
    *luck ^= *luck >> 17;
    *luck ^= *luck << 5;
    (*luck >> 8) as f32 / (1 << 24) as f32
}

impl Granular {
    fn event(&mut self, e: &Event, params: &[f32]) {
        let theirs = |v: &&mut Voice| v.held && (v.note == e.note || e.kind == ALL_NOTES_OFF);
        match e.kind {
            NOTE_ON => {
                self.notes += 1;
                let root_hz = noot_dsp::found::hz_of(params[ROOT]);
                // A free voice, or else the one that has been sounding longest.
                let voice = self.voices.iter_mut().min_by_key(|v| if v.amp.idle() { 0 } else { v.started }).unwrap();
                *voice = Voice {
                    note: e.note,
                    held: true,
                    started: self.notes,
                    speed: e.pitch / root_hz,
                    velocity: e.velocity,
                    amp: voice.amp,
                    luck: self.notes.wrapping_mul(0x9E37_79B9) | 1,
                    fade: 1.0,
                    ..Voice::default()
                };
                voice.amp.on();
            }
            NOTE_OFF | ALL_NOTES_OFF => self.voices.iter_mut().filter(theirs).for_each(|voice| {
                voice.held = false;
                voice.amp.off();
            }),
            NOTE_CUT => self.voices.iter_mut().filter(|v| v.note == e.note).for_each(|v| v.cut = true),
            NOTE_VOLUME => self.voices.iter_mut().filter(theirs).for_each(|v| v.velocity = e.velocity),
            NOTE_PAN => self.voices.iter_mut().filter(theirs).for_each(|v| v.place.move_to(e.velocity)),
            _ => {}
        }
    }

    /// Adds every sounding voice into the two sides.
    fn render(&mut self, left: &mut [f32], right: &mut [f32], params: &[f32], sample: Option<&Sample>) {
        let Some(sample) = sample.filter(|sample| sample.frames > 0) else {
            self.voices.iter_mut().for_each(|voice| voice.amp = Envelope::default());
            return;
        };
        let rate = self.rate as f32;
        let cloud = Cloud::new(params, sample, self.rate);
        let amp = Shape::new(params[ATTACK], params[DECAY], params[SUSTAIN], params[RELEASE], rate);
        let travel = params[TRAVEL] as f64 / self.rate;
        let cut = 1.0 / (CUT_MS * 0.001 * rate);
        let pan = approach(PAN_MS, rate);
        for voice in self.voices.iter_mut().filter(|v| !v.amp.idle()) {
            for (left, right) in left.iter_mut().zip(right.iter_mut()) {
                cloud.start_pieces(voice);
                let mut out = [0.0; 2];
                for piece in voice.pieces.iter_mut().filter(|piece| piece.to_go > 0) {
                    let sound = cloud.play(piece);
                    out[0] += sound[0];
                    out[1] += sound[1];
                }
                voice.travelled += travel;
                if voice.cut {
                    voice.fade -= cut;
                }
                if voice.fade <= 0.0 {
                    voice.amp = Envelope::default();
                    break;
                }
                let gain = voice.amp.next(&amp) * voice.velocity * voice.fade * cloud.even;
                let placed = voice.place.next(pan);
                *left += out[0] * gain * placed[0];
                *right += out[1] * gain * placed[1];
            }
        }
    }
}

/// The settings as the pieces need them, for one run of frames.
struct Cloud<'a> {
    params: &'a [f32],
    /// The part of the sample that is used.
    sides: [&'a [f32]; 2],
    /// Frames of the sample for each frame played, at the root note.
    own: f64,
    /// How many seconds a frame played lasts, and a frame of the sample.
    frame: f64,
    of_sample: f64,
    /// How many frames a piece lasts, and how many there are from one to the next.
    lasts: u32,
    apart: f32,
    /// More pieces are not louder.
    even: f32,
}

impl<'a> Cloud<'a> {
    fn new(params: &'a [f32], sample: &'a Sample<'a>, rate: f64) -> Self {
        let (start, end) = sample.loop_points;
        let lasts = (params[SIZE] as f64 * 0.001 * rate).round().max(2.0) as u32;
        Self {
            params,
            sides: [0, sample.channels - 1].map(|side| &sample.channel(side)[start..end]),
            own: sample.rate / rate * semitones(params[PITCH]) as f64,
            frame: 1.0 / rate,
            of_sample: 1.0 / sample.rate,
            lasts,
            apart: lasts as f32 / params[DENSITY],
            // The squares of so many pieces, each of which fades in and out, add up to this.
            even: 1.0 / (params[DENSITY] * 0.375).max(1.0).sqrt(),
        }
    }

    /// Starts the pieces that are due. A note begins with its cloud already there: the pieces
    /// that would have started before it are part of the way through.
    fn start_pieces(&self, voice: &mut Voice) {
        let Some(wait) = voice.wait else {
            let before = self.params[DENSITY].ceil() as usize;
            for n in (0..before).rev() {
                self.start(voice, (n as f32 * self.apart) as u32);
            }
            voice.wait = Some(self.apart - 1.0);
            return;
        };
        voice.wait = Some(match wait {
            wait if wait > 0.0 => wait - 1.0,
            wait if self.start(voice, 0) => wait + self.apart - 1.0,
            // With no room for a piece it starts as soon as there is some.
            _ => 0.0,
        });
    }

    /// Starts a piece that began `ago` frames ago. False if there is no room for it.
    fn start(&self, voice: &mut Voice, ago: u32) -> bool {
        let Some(free) = voice.pieces.iter().position(|piece| piece.to_go == 0) else { return false };
        let mut either_way = || chance(&mut voice.luck) * 2.0 - 1.0;
        let (apart, tuned, across) = (either_way(), either_way(), either_way());
        let backwards = chance(&mut voice.luck) < self.params[BACKWARDS];
        if ago >= self.lasts {
            return true;
        }
        let length = self.sides[0].len() as f64;
        let step = self.own * voice.speed * semitones(tuned * self.params[DETUNE] / 100.0) as f64;
        let seconds = voice.travelled - ago as f64 * self.frame * self.params[TRAVEL] as f64;
        let scattered = self.place(seconds) * length + (apart * self.params[SCATTER]) as f64 * 0.001 / self.of_sample;
        // The whole piece is inside the sample, where the sample is long enough.
        let reach = step * self.lasts as f64;
        let first = scattered.min(length - reach).max(0.0);
        let (first, step) = if backwards { (first + reach, -step) } else { (first, step) };
        let turn = |frames: u32| (TAU * frames as f32 / self.lasts as f32).sin_cos();
        let ((sin, cos), (by_sin, by_cos)) = (turn(ago), turn(1));
        let to = across * self.params[SPREAD];
        voice.pieces[free] = Piece {
            to_go: self.lasts - ago,
            at: first + step * ago as f64,
            step,
            turn: [cos, sin],
            by: [by_cos, by_sin],
            sides: [(1.0 - to).min(1.0), (1.0 + to).min(1.0)],
        };
        true
    }

    /// Where in the sample a note takes its pieces from, from 0 to 1, once it has travelled
    /// this many seconds. Past the end it goes on from the start.
    fn place(&self, travelled: f64) -> f64 {
        let place = self.params[POSITION] as f64 + travelled / self.of_sample / self.sides[0].len() as f64;
        if (0.0..=1.0).contains(&place) { place } else { place.rem_euclid(1.0) }
    }

    /// The next frame of a piece.
    fn play(&self, piece: &mut Piece) -> [f32; 2] {
        let (whole, part) = (piece.at.floor() as i64, piece.at.fract() as f32);
        let level = 0.5 - 0.5 * piece.turn[0];
        let read = |side: &[f32]| {
            let frame = |n: i64| usize::try_from(whole + n).ok().and_then(|n| side.get(n)).copied().unwrap_or(0.0);
            between([frame(-1), frame(0), frame(1), frame(2)], part)
        };
        let out = [0, 1].map(|side| read(self.sides[side]) * level * piece.sides[side]);
        let ([x, y], [by_x, by_y]) = (piece.turn, piece.by);
        piece.turn = [x * by_x - y * by_y, x * by_y + y * by_x];
        piece.at += piece.step;
        piece.to_go -= 1;
        out
    }
}
